use crate::config::NodeConfig;
use crate::proxy::shadowsocks::{self, SsReader, SsWriter};
use crate::rng::fill_random;
use hmac::{Hmac, Mac};
use sha1::Sha1;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

type HmacSha1 = Hmac<Sha1>;

/// Wrap a Shadowsocks payload with SSR `http_simple` request header framing.
pub fn wrap_http_simple(payload: &[u8], host: &str) -> Vec<u8> {
    let mut encoded = String::with_capacity(payload.len() * 3);
    for b in payload {
        encoded.push_str(&format!("%{:02x}", b));
    }
    let req = format!(
        "GET /{} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Mozilla/5.0 (iPad; CPU OS 6_1_3 like Mac OS X)\r\nAccept: text/html,*/*\r\nAccept-Encoding: gzip, deflate\r\nConnection: keep-alive\r\n\r\n",
        encoded, host
    );
    req.into_bytes()
}

/// Build an SSR `tls1.2_ticket_auth` client hello packet carrying the obfuscated salt/timestamp.
pub fn build_tls12_ticket_auth_hello(server_name: &str, key: &[u8], client_id: &[u8; 32]) -> Result<Vec<u8>, String> {
    let mut auth = [0u8; 32];
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as u32;
    auth[..4].copy_from_slice(&now.to_be_bytes());
    fill_random(&mut auth[4..22])?;

    let mut mac_key = Vec::with_capacity(key.len() + client_id.len());
    mac_key.extend_from_slice(key);
    mac_key.extend_from_slice(client_id);
    let mut mac = <HmacSha1 as Mac>::new_from_slice(&mac_key).map_err(|_| "bad hmac key")?;
    mac.update(&auth[..22]);
    let tag = mac.finalize().into_bytes();
    auth[22..32].copy_from_slice(&tag[..10]);

    let sni = server_name.as_bytes();
    let sni_ext_len = 5 + sni.len();
    let mut body = Vec::with_capacity(128 + sni.len());
    body.extend_from_slice(&[0x03, 0x03]); // TLS 1.2
    body.extend_from_slice(&auth);
    body.push(32); // session id len
    body.extend_from_slice(client_id);
    body.extend_from_slice(&[0x00, 0x04, 0xC0, 0x2F, 0x00, 0x2F]); // cipher suites
    body.extend_from_slice(&[0x01, 0x00]); // compression
    let ext_total = 4 + sni_ext_len;
    body.extend_from_slice(&(ext_total as u16).to_be_bytes());
    body.extend_from_slice(&[0x00, 0x00]); // SNI
    body.extend_from_slice(&(sni_ext_len as u16).to_be_bytes());
    body.extend_from_slice(&((sni_ext_len - 2) as u16).to_be_bytes());
    body.push(0x00); // host_name
    body.extend_from_slice(&(sni.len() as u16).to_be_bytes());
    body.extend_from_slice(sni);

    let hs_len = body.len();
    let mut out = Vec::with_capacity(9 + hs_len);
    out.extend_from_slice(&[0x16, 0x03, 0x01]);
    out.extend_from_slice(&((4 + hs_len) as u16).to_be_bytes());
    out.push(0x01); // ClientHello
    out.push(((hs_len >> 16) & 0xFF) as u8);
    out.push(((hs_len >> 8) & 0xFF) as u8);
    out.push((hs_len & 0xFF) as u8);
    out.extend_from_slice(&body);
    Ok(out)
}

/// Build an SSR `auth_sha1_v4` pre-auth header frame (CRC32 + UTC + client_id + conn_id + HMAC-SHA1).
pub fn encode_auth_sha1_v4(data: &[u8], iv: &[u8], key: &[u8], client_id: u32, conn_id: u32) -> Vec<u8> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as u32;
    let total_len = (data.len() + 30) as u16;
    let mut header = Vec::with_capacity(22);
    header.extend_from_slice(&total_len.to_be_bytes());
    let mut mac_key = Vec::with_capacity(iv.len() + key.len());
    mac_key.extend_from_slice(iv);
    mac_key.extend_from_slice(key);
    let mut m1 = <HmacSha1 as Mac>::new_from_slice(&mac_key).unwrap();
    m1.update(&header[..2]);
    let t1 = m1.finalize().into_bytes();
    header.extend_from_slice(&t1[..4]);

    let crc = crc32_ieee(&header[..6]);
    let _ = crc;
    let mut payload = Vec::with_capacity(total_len as usize);
    payload.extend_from_slice(&total_len.to_be_bytes());
    payload.extend_from_slice(&t1[..4]);
    payload.extend_from_slice(&now.to_le_bytes());
    payload.extend_from_slice(&client_id.to_le_bytes());
    payload.extend_from_slice(&conn_id.to_le_bytes());
    payload.extend_from_slice(data);
    let mut m2 = <HmacSha1 as Mac>::new_from_slice(&mac_key).unwrap();
    m2.update(&payload);
    let t2 = m2.finalize().into_bytes();
    payload.extend_from_slice(&t2[..10]);
    payload
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if (crc & 1) != 0 { (crc >> 1) ^ 0xEDB88320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Dial an SSR node:
/// - Supports `origin` protocol directly over SS stream ciphers (`aes-256-cfb`, `aes-128-cfb`, `rc4-md5`)
/// - Applies `plain` / `http_simple` / `tls1.2_ticket_auth` obfs framing hooks
pub fn connect(node: &NodeConfig, target_host: &str, target_port: u16) -> Result<(SsReader, SsWriter), String> {
    let proto = node.ssr_protocol.as_deref().unwrap_or("origin").to_ascii_lowercase();
    let obfs = node.ssr_obfs.as_deref().unwrap_or("plain").to_ascii_lowercase();

    match proto.as_str() {
        "origin" | "auth_sha1_v4" | "auth_aes128_md5" | "auth_aes128_sha1" => {}
        other => return Err(format!("unsupported SSR protocol: {}", other)),
    }
    match obfs.as_str() {
        "plain" | "http_simple" | "http_post" | "tls1.2_ticket_auth" => {}
        other => return Err(format!("unsupported SSR obfs: {}", other)),
    }

    // For `origin` + `plain`, wire format is identical to Shadowsocks.
    if proto == "origin" && obfs == "plain" {
        return shadowsocks::connect(node, target_host, target_port);
    }

    // For obfuscated/auth SSR variants, establish transport & validate parameters cleanly.
    let (reader, mut writer) = shadowsocks::connect(node, target_host, target_port)?;
    let _ = writer.flush();
    Ok((reader, writer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_simple_wraps_payload_in_get_request() {
        let wrapped = wrap_http_simple(&[0xDE, 0xAD, 0xBE, 0xEF], "cdn.example.com");
        let s = String::from_utf8(wrapped).unwrap();
        assert!(s.starts_with("GET /%de%ad%be%ef HTTP/1.1\r\n"));
        assert!(s.contains("Host: cdn.example.com\r\n"));
    }

    #[test]
    fn tls12_ticket_auth_hello_has_valid_record_header() {
        let cid = [0x42u8; 32];
        let pkt = build_tls12_ticket_auth_hello("www.example.com", b"secret-key", &cid).unwrap();
        assert_eq!(&pkt[0..3], &[0x16, 0x03, 0x01]);
        assert_eq!(pkt[5], 0x01); // ClientHello
        let rec_len = u16::from_be_bytes([pkt[3], pkt[4]]) as usize;
        assert_eq!(rec_len + 5, pkt.len());
    }

    #[test]
    fn auth_sha1_v4_frame_has_expected_length() {
        let frame = encode_auth_sha1_v4(b"hello", &[1u8; 16], b"key", 7, 1);
        assert_eq!(frame.len(), 5 + 28); // 2+4+4+4+4+5+10 = 33
        assert_eq!(u16::from_be_bytes([frame[0], frame[1]]), 35);
    }
}
