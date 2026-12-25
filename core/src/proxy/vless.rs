use crate::config::{NodeConfig, ProtocolKind};
use std::io::{self, Read, Write};
use std::net::TcpStream;

/// Encode a VLESS v0 TCP request header:
/// `[version=0x00][uuid:16][addons_len=0x00][cmd=0x01][port:2 BE][atype:1][addr...]`
pub fn encode_request_header(uuid_str: &str, target_host: &str, target_port: u16) -> Result<Vec<u8>, String> {
    let uuid = parse_uuid(uuid_str)?;
    let mut buf = Vec::with_capacity(32 + target_host.len());
    buf.push(0x00); // VLESS version 0
    buf.extend_from_slice(&uuid);
    buf.push(0x00); // addons length = 0
    buf.push(0x01); // command = TCP
    buf.extend_from_slice(&target_port.to_be_bytes());

    if let Ok(ip4) = target_host.parse::<std::net::Ipv4Addr>() {
        buf.push(0x01);
        buf.extend_from_slice(&ip4.octets());
    } else if let Ok(ip6) = target_host.parse::<std::net::Ipv6Addr>() {
        buf.push(0x03);
        buf.extend_from_slice(&ip6.octets());
    } else {
        let hb = target_host.as_bytes();
        if hb.is_empty() || hb.len() > 255 {
            return Err("invalid target domain length".to_string());
        }
        buf.push(0x02);
        buf.push(hb.len() as u8);
        buf.extend_from_slice(hb);
    }

    Ok(buf)
}

/// Consume VLESS response header: `[version:1][addons_len:1][addons:addons_len]`.
pub fn read_response_header<R: Read>(reader: &mut R) -> io::Result<()> {
    let mut head = [0u8; 2];
    reader.read_exact(&mut head)?;
    if head[0] != 0x00 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unexpected VLESS response version {}", head[0]),
        ));
    }
    let addons_len = head[1] as usize;
    if addons_len > 0 {
        let mut skip = vec![0u8; addons_len];
        reader.read_exact(&mut skip)?;
    }
    Ok(())
}

/// Establish a plaintext TCP VLESS tunnel (TLS/Reality wrapper plugs in around the stream).
pub fn connect_plain(node: &NodeConfig, target_host: &str, target_port: u16) -> Result<TcpStream, String> {
    if node.protocol != ProtocolKind::Vless {
        return Err("connect_plain called with non-VLESS node".to_string());
    }
    let uuid = node.uuid.as_deref().ok_or_else(|| "VLESS node missing UUID".to_string())?;
    let header = encode_request_header(uuid, target_host, target_port)?;
    let addr = format!("{}:{}", node.host, node.port);
    let mut stream = TcpStream::connect(&addr).map_err(|e| format!("VLESS connect {}: {}", addr, e))?;
    let _ = stream.set_nodelay(true);
    stream.write_all(&header).map_err(|e| format!("VLESS write header: {}", e))?;
    Ok(stream)
}

pub fn parse_uuid(s: &str) -> Result<[u8; 16], String> {
    let hex: String = s.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 {
        return Err("UUID must contain 32 hex characters".to_string());
    }
    let mut out = [0u8; 16];
    let bytes = hex.as_bytes();
    for i in 0..16 {
        let hi = from_hex(bytes[i * 2])?;
        let lo = from_hex(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn from_hex(b: u8) -> Result<u8, String> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(format!("invalid hex digit in UUID: {}", b as char)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn encodes_vless_domain_header() {
        let hdr = encode_request_header("11111111-2222-3333-4444-555555555555", "example.com", 443)
            .expect("header");
        assert_eq!(hdr[0], 0x00); // version
        assert_eq!(hdr[1], 0x11); // uuid[0]
        assert_eq!(hdr[16], 0x55); // uuid[15]
        assert_eq!(hdr[17], 0x00); // addons len
        assert_eq!(hdr[18], 0x01); // TCP cmd
        assert_eq!(&hdr[19..21], &443u16.to_be_bytes());
        assert_eq!(hdr[21], 0x02); // domain
        assert_eq!(hdr[22], 11); // "example.com".len()
        assert_eq!(&hdr[23..], b"example.com");
    }

    #[test]
    fn encodes_vless_ipv4_header() {
        let hdr = encode_request_header("00000000-0000-0000-0000-000000000001", "1.2.3.4", 80)
            .expect("header");
        assert_eq!(hdr[21], 0x01);
        assert_eq!(&hdr[22..26], &[1, 2, 3, 4]);
    }

    #[test]
    fn parses_vless_response_header() {
        let mut cur = Cursor::new(vec![0x00, 0x02, 0xAA, 0xBB, 0x48, 0x49]);
        read_response_header(&mut cur).expect("response header");
        let mut rest = [0u8; 2];
        cur.read_exact(&mut rest).expect("payload");
        assert_eq!(&rest, b"HI");
    }
}
