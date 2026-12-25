use crate::base64::decode_base64;
use crate::config::NodeConfig;
use crate::proxy::vless::{self, parse_uuid};
use crate::rng::fill_random;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes128Gcm, Aes256Gcm, Nonce};
use chacha20poly1305::ChaCha20Poly1305;
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use ml_kem::{kem::Decapsulate, Ciphertext, EncodedSizeUser, KemCore, MlKem768};
use sha2::{Digest, Sha256, Sha384};
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::{SystemTime, UNIX_EPOCH};
use x25519_dalek::{PublicKey, StaticSecret};

const TLS_AES_128_GCM_SHA256: u16 = 0x1301;
const TLS_AES_256_GCM_SHA384: u16 = 0x1302;
const TLS_CHACHA20_POLY1305_SHA256: u16 = 0x1303;

/// Derive Reality X25519 shared secret + 32-byte `authKey` (matching Xray-core spec:
/// HKDF-SHA256(`salt = client_random[0..20]`, `ikm = ecdh_shared`, `info = "REALITY"`, len = 32)).
pub fn derive_auth_key(
    client_secret: &[u8; 32],
    server_public_b64: &str,
    client_random: &[u8; 32],
) -> Result<([u8; 32], [u8; 32]), String> {
    let pub_bytes = decode_base64(server_public_b64)?;
    if pub_bytes.len() != 32 {
        return Err(format!("Reality pbk must decode to 32 bytes, got {}", pub_bytes.len()));
    }
    let mut pub_arr = [0u8; 32];
    pub_arr.copy_from_slice(&pub_bytes);

    let secret = StaticSecret::from(*client_secret);
    let client_pub = PublicKey::from(&secret).to_bytes();
    let shared = secret.diffie_hellman(&PublicKey::from(pub_arr));

    let hk = Hkdf::<Sha256>::new(Some(&client_random[..20]), shared.as_bytes());
    let mut auth_key = [0u8; 32];
    hk.expand(b"REALITY", &mut auth_key)
        .map_err(|_| "Reality HKDF expand failed".to_string())?;
    Ok((client_pub, auth_key))
}

/// Encrypt Reality authentication payload into TLS 1.3 `SessionID` (32 bytes)
/// using `AES-256-GCM` (matching `Xray-core`: `crypto.NewAesGcm(authKey)` with 32-byte key).
pub fn build_session_id(
    auth_key: &[u8; 32],
    client_random: &[u8; 32],
    short_id_hex: &str,
    aad_hello_zeroed: &[u8],
) -> Result<[u8; 32], String> {
    let mut pt = [0u8; 16];
    // Report modern Xray-compatible client version bytes (passes minClientVer checks).
    pt[0] = 26;
    pt[1] = 1;
    pt[2] = 0;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as u32;
    pt[4..8].copy_from_slice(&now.to_be_bytes());
    let sid = decode_hex_padded8(short_id_hex)?;
    pt[8..16].copy_from_slice(&sid);

    let cipher = Aes256Gcm::new_from_slice(auth_key).map_err(|_| "bad Reality auth key")?;
    let nonce = Nonce::from_slice(&client_random[20..32]);
    let ct = cipher
        .encrypt(nonce, Payload { msg: &pt, aad: aad_hello_zeroed })
        .map_err(|_| "Reality SessionID AES-256-GCM encrypt failed")?;
    let mut out = [0u8; 32];
    out.copy_from_slice(&ct);
    Ok(out)
}

pub struct RealityHelloKeys {
    pub x25519_priv: [u8; 32],
    pub mlkem_dk: Box<<MlKem768 as KemCore>::DecapsulationKey>,
}

/// Build an authenticated TLS 1.3 ClientHello with `X25519MLKEM768` + `X25519` key shares
/// (required by modern `XTLS/REALITY` servers while staying compatible with older Xray servers).
pub fn build_reality_client_hello(node: &NodeConfig) -> Result<(Vec<u8>, RealityHelloKeys), String> {
    let sni = node.sni.as_deref().unwrap_or(&node.host);
    let pbk = node.public_key.as_deref().ok_or_else(|| "Reality node missing public_key (pbk)")?;
    let sid_hex = node.short_id.as_deref().unwrap_or("");

    let mut client_random = [0u8; 32];
    fill_random(&mut client_random)?;
    let mut secret_bytes = [0u8; 32];
    fill_random(&mut secret_bytes)?;
    let mut d_bytes = [0u8; 32];
    fill_random(&mut d_bytes)?;
    let mut z_bytes = [0u8; 32];
    fill_random(&mut z_bytes)?;

    let (mlkem_dk, mlkem_ek) = MlKem768::generate_deterministic(&d_bytes.into(), &z_bytes.into());
    let mlkem_ek_bytes = mlkem_ek.as_bytes();

    let (client_pub, auth_key) = derive_auth_key(&secret_bytes, pbk, &client_random)?;

    let build_hs = |session_id: &[u8; 32]| -> Vec<u8> {
        let mut exts = Vec::with_capacity(1440);
        // 0. renegotiation_info (0xff01)
        exts.extend_from_slice(&[0xff, 0x01, 0x00, 0x01, 0x00]);
        // 1. SNI (0x0000)
        let sni_b = sni.as_bytes();
        let sni_list_len = 3 + sni_b.len();
        exts.extend_from_slice(&[0x00, 0x00]);
        exts.extend_from_slice(&((sni_list_len + 2) as u16).to_be_bytes());
        exts.extend_from_slice(&(sni_list_len as u16).to_be_bytes());
        exts.push(0x00);
        exts.extend_from_slice(&(sni_b.len() as u16).to_be_bytes());
        exts.extend_from_slice(sni_b);
        // 2. extended_master_secret (0x0017)
        exts.extend_from_slice(&[0x00, 0x17, 0x00, 0x00]);
        // 3. supported_groups (0x000a): X25519MLKEM768 (0x11ec), X25519 (0x001d), P-256 (0x0017)
        exts.extend_from_slice(&[0x00, 0x0a, 0x00, 0x08, 0x00, 0x06, 0x11, 0xec, 0x00, 0x1d, 0x00, 0x17]);
        // 4. ec_point_formats (0x000b)
        exts.extend_from_slice(&[0x00, 0x0b, 0x00, 0x02, 0x01, 0x00]);
        // 5. ALPN (0x0010): http/1.1
        exts.extend_from_slice(&[
            0x00, 0x10, 0x00, 0x0b, 0x00, 0x09,
            0x08, b'h', b't', b't', b'p', b'/', b'1', b'.', b'1',
        ]);
        // 6. signature_algorithms (0x000d)
        exts.extend_from_slice(&[
            0x00, 0x0d, 0x00, 0x12, 0x00, 0x10,
            0x04, 0x03, 0x08, 0x04, 0x04, 0x01, 0x05, 0x03,
            0x08, 0x05, 0x05, 0x01, 0x08, 0x06, 0x06, 0x01,
        ]);
        // 7. psk_key_exchange_modes (0x002d): psk_dhe_ke
        exts.extend_from_slice(&[0x00, 0x2d, 0x00, 0x02, 0x01, 0x01]);
        // 8. supported_versions (0x002b): TLS 1.3, TLS 1.2
        exts.extend_from_slice(&[0x00, 0x2b, 0x00, 0x05, 0x04, 0x03, 0x04, 0x03, 0x03]);
        // 9. key_share (0x0033): X25519MLKEM768 (1184+32B) FIRST, then X25519 (32B)
        let mut ks = Vec::with_capacity(4 + 1216 + 4 + 32);
        ks.extend_from_slice(&[0x11, 0xec]);
        ks.extend_from_slice(&(1216u16).to_be_bytes());
        ks.extend_from_slice(mlkem_ek_bytes.as_slice());
        ks.extend_from_slice(&client_pub);
        ks.extend_from_slice(&[0x00, 0x1d, 0x00, 0x20]);
        ks.extend_from_slice(&client_pub);
        exts.extend_from_slice(&[0x00, 0x33]);
        exts.extend_from_slice(&((ks.len() + 2) as u16).to_be_bytes());
        exts.extend_from_slice(&(ks.len() as u16).to_be_bytes());
        exts.extend_from_slice(&ks);

        let mut hs = Vec::with_capacity(80 + exts.len());
        hs.push(0x01); // ClientHello
        hs.extend_from_slice(&[0x00, 0x00, 0x00]);
        hs.extend_from_slice(&[0x03, 0x03]);
        hs.extend_from_slice(&client_random);
        hs.push(32);
        hs.extend_from_slice(session_id);
        // TLS 1.3 suites (Chrome-ordered) + TLS 1.2 compat suites
        hs.extend_from_slice(&[
            0x00, 0x0c,
            0x13, 0x01, 0x13, 0x02, 0x13, 0x03,
            0xc0, 0x2f, 0xc0, 0x30, 0x00, 0x2f,
        ]);
        hs.extend_from_slice(&[0x01, 0x00]);
        hs.extend_from_slice(&(exts.len() as u16).to_be_bytes());
        hs.extend_from_slice(&exts);
        let body_len = hs.len() - 4;
        hs[1] = ((body_len >> 16) & 0xFF) as u8;
        hs[2] = ((body_len >> 8) & 0xFF) as u8;
        hs[3] = (body_len & 0xFF) as u8;
        hs
    };

    let aad = build_hs(&[0u8; 32]);
    let auth_sid = build_session_id(&auth_key, &client_random, sid_hex, &aad)?;
    let hs = build_hs(&auth_sid);

    let mut rec = Vec::with_capacity(5 + hs.len());
    rec.extend_from_slice(&[0x16, 0x03, 0x01]);
    rec.extend_from_slice(&(hs.len() as u16).to_be_bytes());
    rec.extend_from_slice(&hs);
    Ok((
        rec,
        RealityHelloKeys {
            x25519_priv: secret_bytes,
            mlkem_dk: Box::new(mlkem_dk),
        },
    ))
}

// =========================================================================
// RFC 8446 TLS 1.3 Record Cipher & Key Schedule (SHA-256 / SHA-384)
// =========================================================================

#[derive(Clone, Copy)]
enum HashAlg {
    Sha256,
    Sha384,
}

impl HashAlg {
    fn from_suite(suite: u16) -> Result<Self, String> {
        match suite {
            TLS_AES_128_GCM_SHA256 | TLS_CHACHA20_POLY1305_SHA256 => Ok(Self::Sha256),
            TLS_AES_256_GCM_SHA384 => Ok(Self::Sha384),
            other => Err(format!("unsupported TLS 1.3 cipher suite 0x{:04x}", other)),
        }
    }

    fn key_len(suite: u16) -> usize {
        match suite {
            TLS_AES_128_GCM_SHA256 => 16,
            _ => 32,
        }
    }

    fn hash(self, data: &[u8]) -> Vec<u8> {
        match self {
            Self::Sha256 => Sha256::digest(data).to_vec(),
            Self::Sha384 => Sha384::digest(data).to_vec(),
        }
    }

    fn hkdf_extract(self, salt: &[u8], ikm: &[u8]) -> Vec<u8> {
        match self {
            Self::Sha256 => {
                let (prk, _) = Hkdf::<Sha256>::extract(Some(salt), ikm);
                prk.to_vec()
            }
            Self::Sha384 => {
                let (prk, _) = Hkdf::<Sha384>::extract(Some(salt), ikm);
                prk.to_vec()
            }
        }
    }

    fn hkdf_expand_label(self, secret: &[u8], label: &[u8], context: &[u8], out_len: usize) -> Vec<u8> {
        let mut full_label = Vec::with_capacity(6 + label.len());
        full_label.extend_from_slice(b"tls13 ");
        full_label.extend_from_slice(label);
        let mut info = Vec::with_capacity(4 + full_label.len() + context.len());
        info.extend_from_slice(&(out_len as u16).to_be_bytes());
        info.push(full_label.len() as u8);
        info.extend_from_slice(&full_label);
        info.push(context.len() as u8);
        info.extend_from_slice(context);

        let mut okm = vec![0u8; out_len];
        match self {
            Self::Sha256 => {
                let hk = Hkdf::<Sha256>::from_prk(secret).expect("prk");
                hk.expand(&info, &mut okm).expect("expand");
            }
            Self::Sha384 => {
                let hk = Hkdf::<Sha384>::from_prk(secret).expect("prk");
                hk.expand(&info, &mut okm).expect("expand");
            }
        }
        okm
    }

    fn hmac(self, key: &[u8], data: &[u8]) -> Vec<u8> {
        match self {
            Self::Sha256 => {
                let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).unwrap();
                m.update(data);
                m.finalize().into_bytes().to_vec()
            }
            Self::Sha384 => {
                let mut m = <Hmac<Sha384> as Mac>::new_from_slice(key).unwrap();
                m.update(data);
                m.finalize().into_bytes().to_vec()
            }
        }
    }

    fn derive_secret(self, secret: &[u8], label: &[u8], transcript_hash: &[u8]) -> Vec<u8> {
        let len = match self { Self::Sha256 => 32, Self::Sha384 => 48 };
        self.hkdf_expand_label(secret, label, transcript_hash, len)
    }
}

enum RecCipherInner {
    Aes128(Aes128Gcm),
    Aes256(Aes256Gcm),
    ChaCha(ChaCha20Poly1305),
}

struct Tls13Cipher {
    inner: RecCipherInner,
    iv: [u8; 12],
    seq: u64,
}

impl Tls13Cipher {
    fn new(suite: u16, key: &[u8], iv: &[u8]) -> Result<Self, String> {
        let inner = match suite {
            TLS_AES_128_GCM_SHA256 => RecCipherInner::Aes128(
                Aes128Gcm::new_from_slice(key).map_err(|_| "bad TLS AES-128 key")?,
            ),
            TLS_AES_256_GCM_SHA384 => RecCipherInner::Aes256(
                Aes256Gcm::new_from_slice(key).map_err(|_| "bad TLS AES-256 key")?,
            ),
            TLS_CHACHA20_POLY1305_SHA256 => RecCipherInner::ChaCha(
                ChaCha20Poly1305::new_from_slice(key).map_err(|_| "bad TLS ChaCha20 key")?,
            ),
            _ => return Err("unsupported TLS suite".to_string()),
        };
        let mut iv_arr = [0u8; 12];
        iv_arr.copy_from_slice(&iv[..12]);
        Ok(Self { inner, iv: iv_arr, seq: 0 })
    }

    fn next_nonce(&mut self) -> [u8; 12] {
        let mut n = self.iv;
        let sq = self.seq.to_be_bytes();
        for i in 0..8 {
            n[4 + i] ^= sq[i];
        }
        self.seq = self.seq.wrapping_add(1);
        n
    }

    fn seal_record(&mut self, inner_type: u8, content: &[u8]) -> io::Result<Vec<u8>> {
        let mut pt = Vec::with_capacity(content.len() + 1);
        pt.extend_from_slice(content);
        pt.push(inner_type);
        let ct_len = pt.len() + 16;
        let hdr = [0x17u8, 0x03, 0x03, ((ct_len >> 8) & 0xFF) as u8, (ct_len & 0xFF) as u8];
        let nonce_bytes = self.next_nonce();
        let n = Nonce::from_slice(&nonce_bytes);
        let ct = match &self.inner {
            RecCipherInner::Aes128(c) => c.encrypt(n, Payload { msg: &pt, aad: &hdr }),
            RecCipherInner::Aes256(c) => c.encrypt(n, Payload { msg: &pt, aad: &hdr }),
            RecCipherInner::ChaCha(c) => c.encrypt(n, Payload { msg: &pt, aad: &hdr }),
        }
        .map_err(|_| io::Error::new(io::ErrorKind::Other, "TLS 1.3 encrypt failed"))?;
        let mut out = Vec::with_capacity(5 + ct.len());
        out.extend_from_slice(&hdr);
        out.extend_from_slice(&ct);
        Ok(out)
    }

    fn open_record(&mut self, hdr: &[u8; 5], ct: &[u8]) -> io::Result<(u8, Vec<u8>)> {
        let nonce_bytes = self.next_nonce();
        let n = Nonce::from_slice(&nonce_bytes);
        let mut pt = match &self.inner {
            RecCipherInner::Aes128(c) => c.decrypt(n, Payload { msg: ct, aad: hdr }),
            RecCipherInner::Aes256(c) => c.decrypt(n, Payload { msg: ct, aad: hdr }),
            RecCipherInner::ChaCha(c) => c.decrypt(n, Payload { msg: ct, aad: hdr }),
        }
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "TLS 1.3 decrypt failed"))?;
        while let Some(&last) = pt.last() {
            pt.pop();
            if last != 0 {
                return Ok((last, pt));
            }
        }
        Err(io::Error::new(io::ErrorKind::InvalidData, "empty TLS 1.3 inner plaintext"))
    }
}

/// Real TLS 1.3 + Reality + optional `xtls-rprx-vision` reader.
pub struct RealityReader {
    tcp: TcpStream,
    cipher: Tls13Cipher,
    pending: Vec<u8>,
    pos: usize,
    vless_resp_done: bool,
    vless_hdr_buf: Vec<u8>,
    vision_enabled: bool,
    vision_direct: bool,
    raw_direct: bool,
    vision_first: bool,
    vision_buf: Vec<u8>,
}

/// Real TLS 1.3 + Reality + optional `xtls-rprx-vision` writer.
pub struct RealityWriter {
    tcp: TcpStream,
    cipher: Tls13Cipher,
    vision_enabled: bool,
    vision_first: bool,
    vision_done_pad: bool,
    uuid: [u8; 16],
}

impl RealityReader {
    fn read_raw_app_data(&mut self) -> io::Result<Option<Vec<u8>>> {
        loop {
            let mut hdr = [0u8; 5];
            match self.tcp.read_exact(&mut hdr) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
                Err(e) => return Err(e),
            }
            let rlen = u16::from_be_bytes([hdr[3], hdr[4]]) as usize;
            let mut body = vec![0u8; rlen];
            self.tcp.read_exact(&mut body)?;
            if hdr[0] == 0x14 {
                continue; // ignore CCS
            }
            if hdr[0] == 0x15 {
                return Ok(None); // alert
            }
            if hdr[0] != 0x17 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "expected TLS 1.3 app data"));
            }
            let (ctype, pt) = self.cipher.open_record(&hdr, &body)?;
            if ctype == 0x17 {
                return Ok(Some(pt));
            }
            if ctype == 0x15 {
                return Ok(None); // encrypted close_notify/alert
            }
            // Skip post-handshake NewSessionTicket (0x16) etc.
        }
    }
}

impl Read for RealityReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.pos < self.pending.len() {
                let n = (self.pending.len() - self.pos).min(buf.len());
                buf[..n].copy_from_slice(&self.pending[self.pos..self.pos + n]);
                self.pos += n;
                return Ok(n);
            }
            self.pending.clear();
            self.pos = 0;

            if self.raw_direct {
                return self.tcp.read(buf);
            }

            let Some(chunk) = self.read_raw_app_data()? else {
                return Ok(0);
            };
            let mut slice = chunk.as_slice();
            if !self.vless_resp_done {
                self.vless_hdr_buf.extend_from_slice(slice);
                if self.vless_hdr_buf.len() < 2 {
                    continue;
                }
                let addons_len = self.vless_hdr_buf[1] as usize;
                let need = 2 + addons_len;
                if self.vless_hdr_buf.len() < need {
                    continue;
                }
                let rest = self.vless_hdr_buf.split_off(need);
                self.vless_hdr_buf.clear();
                self.vless_resp_done = true;
                if rest.is_empty() {
                    continue;
                }
                if self.vision_enabled && !self.vision_direct {
                    self.vision_buf.extend_from_slice(&rest);
                    slice = &[];
                } else {
                    self.pending.extend_from_slice(&rest);
                    continue;
                }
            }

            if self.vision_enabled && !self.vision_direct {
                if !slice.is_empty() {
                    self.vision_buf.extend_from_slice(slice);
                }
                if self.vision_first {
                    if self.vision_buf.len() < 16 {
                        continue;
                    }
                    self.vision_buf.drain(0..16);
                    self.vision_first = false;
                }
                while self.vision_buf.len() >= 5 {
                    let cmd = self.vision_buf[0];
                    let content_len = u16::from_be_bytes([self.vision_buf[1], self.vision_buf[2]]) as usize;
                    let pad_len = u16::from_be_bytes([self.vision_buf[3], self.vision_buf[4]]) as usize;
                    let total = 5 + content_len + pad_len;
                    if self.vision_buf.len() < total {
                        break;
                    }
                    self.pending.extend_from_slice(&self.vision_buf[5..5 + content_len]);
                    self.vision_buf.drain(0..total);
                    if cmd == 0x01 || cmd == 0x02 {
                        self.vision_direct = true;
                        if cmd == 0x02 {
                            self.raw_direct = true;
                        }
                        if !self.vision_buf.is_empty() {
                            self.pending.append(&mut self.vision_buf);
                        }
                        break;
                    }
                }
            } else {
                self.pending.extend_from_slice(slice);
            }
        }
    }
}

impl Write for RealityWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        for chunk in buf.chunks(16000) {
            let payload: Vec<u8> = if self.vision_enabled && !self.vision_done_pad {
                let mut pkt = Vec::with_capacity(21 + chunk.len());
                if self.vision_first {
                    pkt.extend_from_slice(&self.uuid);
                    self.vision_first = false;
                }
                pkt.push(0x01); // CommandPaddingEnd (transition to raw stream after initial frame)
                pkt.extend_from_slice(&(chunk.len() as u16).to_be_bytes());
                pkt.extend_from_slice(&0u16.to_be_bytes()); // pad_len = 0
                pkt.extend_from_slice(chunk);
                self.vision_done_pad = true;
                pkt
            } else {
                chunk.to_vec()
            };
            let rec = self.cipher.seal_record(0x17, &payload)?;
            self.tcp.write_all(&rec)?;
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.tcp.flush()
    }
}

impl RealityWriter {
    pub fn shutdown_write(&self) -> io::Result<()> {
        self.tcp.shutdown(std::net::Shutdown::Write)
    }
}

/// Complete real TLS 1.3 + Reality handshake and send the VLESS (optional Vision) header.
pub fn connect(
    node: &NodeConfig,
    target_host: &str,
    target_port: u16,
) -> Result<(RealityReader, RealityWriter), String> {
    let uuid_str = node.uuid.as_deref().ok_or_else(|| "Reality node missing UUID")?;
    let uuid = parse_uuid(uuid_str)?;
    let use_vision = node
        .flow
        .as_deref()
        .map(|f| f.eq_ignore_ascii_case("xtls-rprx-vision"))
        .unwrap_or(false);

    let (hello_rec, hello_keys) = build_reality_client_hello(node)?;
    let server_addr = format!("{}:{}", node.host, node.port);
    let mut tcp = TcpStream::connect(&server_addr)
        .map_err(|e| format!("Reality connect {}: {}", server_addr, e))?;
    let _ = tcp.set_nodelay(true);
    let _ = tcp.set_read_timeout(Some(std::time::Duration::from_secs(10)));
    let _ = tcp.set_write_timeout(Some(std::time::Duration::from_secs(10)));

    tcp.write_all(&hello_rec).map_err(|e| format!("Reality send ClientHello: {}", e))?;

    // Transcript starts with ClientHello handshake message (skip 5-byte TLS record header)
    let mut transcript = Vec::with_capacity(2048);
    transcript.extend_from_slice(&hello_rec[5..]);

    // Read ServerHello (skip optional ChangeCipherSpec)
    let (sh_body, suite, server_group, server_share) = loop {
        let mut hdr = [0u8; 5];
        tcp.read_exact(&mut hdr).map_err(|e| format!("Reality read ServerHello hdr: {}", e))?;
        let rlen = u16::from_be_bytes([hdr[3], hdr[4]]) as usize;
        let mut body = vec![0u8; rlen];
        tcp.read_exact(&mut body).map_err(|e| format!("Reality read ServerHello body: {}", e))?;
        if hdr[0] == 0x14 {
            continue;
        }
        if hdr[0] == 0x15 {
            return Err("Reality server returned TLS alert during handshake".to_string());
        }
        if hdr[0] != 0x16 || body.is_empty() || body[0] != 0x02 {
            return Err("Reality expected ServerHello".to_string());
        }
        let (suite, grp, share) = parse_server_hello(&body)?;
        break (body, suite, grp, share);
    };
    transcript.extend_from_slice(&sh_body);

    let alg = HashAlg::from_suite(suite)?;
    let key_len = HashAlg::key_len(suite);
    let zero_hash_len = match alg { HashAlg::Sha256 => 32, HashAlg::Sha384 => 48 };
    let zeros = vec![0u8; zero_hash_len];

    // Derive TLS 1.3 handshake shared secret from X25519MLKEM768 (0x11ec) or X25519 (0x001d).
    let client_sec = StaticSecret::from(hello_keys.x25519_priv);
    let shared_bytes: Vec<u8> = if server_group == 0x11ec && server_share.len() == 1088 + 32 {
        let ct = Ciphertext::<MlKem768>::try_from(&server_share[..1088])
            .map_err(|_| "invalid ML-KEM-768 ciphertext".to_string())?;
        let ml_ss = hello_keys
            .mlkem_dk
            .decapsulate(&ct)
            .map_err(|_| "ML-KEM-768 decapsulate failed".to_string())?;
        let mut spub = [0u8; 32];
        spub.copy_from_slice(&server_share[1088..1120]);
        let x_ss = client_sec.diffie_hellman(&PublicKey::from(spub));
        let mut combined = Vec::with_capacity(64);
        combined.extend_from_slice(ml_ss.as_slice());
        combined.extend_from_slice(x_ss.as_bytes());
        combined
    } else if server_group == 0x001d && server_share.len() == 32 {
        let mut spub = [0u8; 32];
        spub.copy_from_slice(&server_share);
        client_sec.diffie_hellman(&PublicKey::from(spub)).as_bytes().to_vec()
    } else {
        return Err(format!(
            "unsupported ServerHello key_share group=0x{:04x} len={}",
            server_group,
            server_share.len()
        ));
    };

    // RFC 8446 Key Schedule: early -> handshake
    let early_secret = alg.hkdf_extract(&zeros, &zeros);
    let empty_hash = alg.hash(&[]);
    let derived_early = alg.derive_secret(&early_secret, b"derived", &empty_hash);
    let handshake_secret = alg.hkdf_extract(&derived_early, &shared_bytes);
    let th_ch_sh = alg.hash(&transcript);
    let c_hs_traffic = alg.derive_secret(&handshake_secret, b"c hs traffic", &th_ch_sh);
    let s_hs_traffic = alg.derive_secret(&handshake_secret, b"s hs traffic", &th_ch_sh);

    let s_hs_key = alg.hkdf_expand_label(&s_hs_traffic, b"key", &[], key_len);
    let s_hs_iv = alg.hkdf_expand_label(&s_hs_traffic, b"iv", &[], 12);
    let c_hs_key = alg.hkdf_expand_label(&c_hs_traffic, b"key", &[], key_len);
    let c_hs_iv = alg.hkdf_expand_label(&c_hs_traffic, b"iv", &[], 12);

    let mut s_hs_cipher = Tls13Cipher::new(suite, &s_hs_key, &s_hs_iv)?;
    let mut c_hs_cipher = Tls13Cipher::new(suite, &c_hs_key, &c_hs_iv)?;

    // Read encrypted server handshake flight until Finished (0x14)
    let mut hs_buf = Vec::new();
    let mut server_finished_ok = false;
    while !server_finished_ok {
        let mut hdr = [0u8; 5];
        tcp.read_exact(&mut hdr).map_err(|e| format!("Reality read enc HS hdr: {}", e))?;
        let rlen = u16::from_be_bytes([hdr[3], hdr[4]]) as usize;
        let mut body = vec![0u8; rlen];
        tcp.read_exact(&mut body).map_err(|e| format!("Reality read enc HS body: {}", e))?;
        if hdr[0] == 0x14 {
            continue;
        }
        if hdr[0] != 0x17 {
            return Err("Reality expected encrypted handshake record".to_string());
        }
        let (ctype, pt) = s_hs_cipher.open_record(&hdr, &body).map_err(|e| e.to_string())?;
        if ctype != 0x16 {
            continue;
        }
        hs_buf.extend_from_slice(&pt);
        while hs_buf.len() >= 4 {
            let msg_type = hs_buf[0];
            let mlen = ((hs_buf[1] as usize) << 16) | ((hs_buf[2] as usize) << 8) | (hs_buf[3] as usize);
            if hs_buf.len() < 4 + mlen {
                break;
            }
            let msg = hs_buf[..4 + mlen].to_vec();
            hs_buf.drain(0..4 + mlen);
            if msg_type == 0x14 {
                // Verify server Finished HMAC
                let th_before_fin = alg.hash(&transcript);
                let fin_key = alg.hkdf_expand_label(&s_hs_traffic, b"finished", &[], zero_hash_len);
                let expected = alg.hmac(&fin_key, &th_before_fin);
                if expected != msg[4..] {
                    return Err("Reality server Finished verification failed".to_string());
                }
                transcript.extend_from_slice(&msg);
                server_finished_ok = true;
                break;
            } else {
                transcript.extend_from_slice(&msg);
            }
        }
    }

    // Derive Application Traffic Keys
    let th_after_sfin = alg.hash(&transcript);
    let derived_hs = alg.derive_secret(&handshake_secret, b"derived", &empty_hash);
    let master_secret = alg.hkdf_extract(&derived_hs, &zeros);
    let c_ap_traffic = alg.derive_secret(&master_secret, b"c ap traffic", &th_after_sfin);
    let s_ap_traffic = alg.derive_secret(&master_secret, b"s ap traffic", &th_after_sfin);

    let c_ap_key = alg.hkdf_expand_label(&c_ap_traffic, b"key", &[], key_len);
    let c_ap_iv = alg.hkdf_expand_label(&c_ap_traffic, b"iv", &[], 12);
    let s_ap_key = alg.hkdf_expand_label(&s_ap_traffic, b"key", &[], key_len);
    let s_ap_iv = alg.hkdf_expand_label(&s_ap_traffic, b"iv", &[], 12);

    // Send dummy CCS + encrypted client Finished
    let c_fin_key = alg.hkdf_expand_label(&c_hs_traffic, b"finished", &[], zero_hash_len);
    let verify_data = alg.hmac(&c_fin_key, &th_after_sfin);
    let mut c_fin = Vec::with_capacity(4 + verify_data.len());
    c_fin.push(0x14);
    c_fin.push(0);
    c_fin.push(0);
    c_fin.push(verify_data.len() as u8);
    c_fin.extend_from_slice(&verify_data);
    let c_fin_rec = c_hs_cipher.seal_record(0x16, &c_fin).map_err(|e| e.to_string())?;
    tcp.write_all(&[0x14, 0x03, 0x03, 0x00, 0x01, 0x01]).map_err(|e| e.to_string())?;
    tcp.write_all(&c_fin_rec).map_err(|e| e.to_string())?;

    // Send VLESS request header (with Vision addons protobuf when flow=xtls-rprx-vision!)
    let mut c_ap_cipher = Tls13Cipher::new(suite, &c_ap_key, &c_ap_iv)?;
    let s_ap_cipher = Tls13Cipher::new(suite, &s_ap_key, &s_ap_iv)?;
    let mut vless_hdr = Vec::with_capacity(64 + target_host.len());
    vless_hdr.push(0x00); // VLESS v0
    vless_hdr.extend_from_slice(&uuid);
    if use_vision {
        // Protobuf Addons { string Flow = 1; } -> 0x0a, len(16), "xtls-rprx-vision"
        let flow = b"xtls-rprx-vision";
        vless_hdr.push((2 + flow.len()) as u8);
        vless_hdr.push(0x0a);
        vless_hdr.push(flow.len() as u8);
        vless_hdr.extend_from_slice(flow);
    } else {
        vless_hdr.push(0x00);
    }
    vless_hdr.push(0x01); // TCP
    vless_hdr.extend_from_slice(&target_port.to_be_bytes());
    if let Ok(ip4) = target_host.parse::<std::net::Ipv4Addr>() {
        vless_hdr.push(0x01);
        vless_hdr.extend_from_slice(&ip4.octets());
    } else if let Ok(ip6) = target_host.parse::<std::net::Ipv6Addr>() {
        vless_hdr.push(0x03);
        vless_hdr.extend_from_slice(&ip6.octets());
    } else {
        let hb = target_host.as_bytes();
        vless_hdr.push(0x02);
        vless_hdr.push(hb.len() as u8);
        vless_hdr.extend_from_slice(hb);
    }
    let _ = vless::encode_request_header; // keep helper used in unit tests

    let hdr_rec = c_ap_cipher.seal_record(0x17, &vless_hdr).map_err(|e| e.to_string())?;
    tcp.write_all(&hdr_rec).map_err(|e| format!("Reality write VLESS header: {}", e))?;

    let _ = tcp.set_read_timeout(None);
    let _ = tcp.set_write_timeout(None);

    let reader_tcp = tcp.try_clone().map_err(|e| e.to_string())?;
    Ok((
        RealityReader {
            tcp: reader_tcp,
            cipher: s_ap_cipher,
            pending: Vec::new(),
            pos: 0,
            vless_resp_done: false,
            vless_hdr_buf: Vec::new(),
            vision_enabled: use_vision,
            vision_direct: false,
            raw_direct: false,
            vision_first: true,
            vision_buf: Vec::new(),
        },
        RealityWriter {
            tcp,
            cipher: c_ap_cipher,
            vision_enabled: use_vision,
            vision_first: true,
            vision_done_pad: false,
            uuid,
        },
    ))
}

fn parse_server_hello(body: &[u8]) -> Result<(u16, u16, Vec<u8>), String> {
    if body.len() < 42 {
        return Err("ServerHello too short".to_string());
    }
    // 4B HS hdr + 2B version + 32B random = 38
    let mut off = 38;
    let sid_len = body[off] as usize;
    off += 1 + sid_len;
    if off + 3 > body.len() {
        return Err("ServerHello truncated at cipher suite".to_string());
    }
    let suite = u16::from_be_bytes([body[off], body[off + 1]]);
    off += 3; // suite + compression
    if off + 2 > body.len() {
        return Err("ServerHello missing extensions".to_string());
    }
    let ext_total = u16::from_be_bytes([body[off], body[off + 1]]) as usize;
    off += 2;
    let end = (off + ext_total).min(body.len());

    let mut share_out: Option<(u16, Vec<u8>)> = None;
    while off + 4 <= end {
        let etype = u16::from_be_bytes([body[off], body[off + 1]]);
        let elen = u16::from_be_bytes([body[off + 2], body[off + 3]]) as usize;
        off += 4;
        if off + elen > end {
            break;
        }
        if etype == 0x0033 && elen >= 4 {
            let group = u16::from_be_bytes([body[off], body[off + 1]]);
            let klen = u16::from_be_bytes([body[off + 2], body[off + 3]]) as usize;
            if elen >= 4 + klen && (group == 0x001d || group == 0x11ec) {
                share_out = Some((group, body[off + 4..off + 4 + klen].to_vec()));
            }
        }
        off += elen;
    }

    let (group, share) =
        share_out.ok_or_else(|| "ServerHello missing supported key_share".to_string())?;
    Ok((suite, group, share))
}

fn decode_hex_padded8(hex: &str) -> Result<[u8; 8], String> {
    let mut out = [0u8; 8];
    let s = hex.trim();
    if s.is_empty() {
        return Ok(out);
    }
    if s.len() > 16 || s.len() % 2 != 0 {
        return Err("Reality short_id must be even-length hex up to 16 chars".to_string());
    }
    let b = s.as_bytes();
    for i in 0..(b.len() / 2) {
        let hi = from_hex(b[i * 2])?;
        let lo = from_hex(b[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn from_hex(b: u8) -> Result<u8, String> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(format!("invalid hex in short_id: {}", b as char)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ProtocolKind;

    #[test]
    fn builds_authenticated_reality_client_hello() {
        let srv_secret = StaticSecret::from([7u8; 32]);
        let srv_pub = PublicKey::from(&srv_secret).to_bytes();
        let pbk = b64url(&srv_pub);

        let node = NodeConfig {
            id: "r1".into(),
            name: "Reality Test".into(),
            protocol: ProtocolKind::Reality,
            host: "1.2.3.4".into(),
            port: 443,
            uuid: Some("11111111-2222-3333-4444-555555555555".into()),
            flow: Some("xtls-rprx-vision".into()),
            security: Some("reality".into()),
            sni: Some("www.apple.com".into()),
            fingerprint: Some("chrome".into()),
            public_key: Some(pbk),
            short_id: Some("a1b2c3d4".into()),
            network: Some("tcp".into()),
            method: None,
            password: None,
            ssr_protocol: None,
            ssr_protocol_param: None,
            ssr_obfs: None,
            ssr_obfs_param: None,
        };

        let (hello, hello_keys) = build_reality_client_hello(&node).expect("reality hello");
        assert_eq!(&hello[0..3], &[0x16, 0x03, 0x01]);
        let hs = &hello[5..];
        let client_random = &hs[6..38];
        let sid_ct = &hs[39..71];
        let client_pub = PublicKey::from(&StaticSecret::from(hello_keys.x25519_priv));
        let shared = srv_secret.diffie_hellman(&client_pub);
        let hk = Hkdf::<Sha256>::new(Some(&client_random[..20]), shared.as_bytes());
        let mut auth_key = [0u8; 32];
        hk.expand(b"REALITY", &mut auth_key).unwrap();

        let mut aad = hs.to_vec();
        aad[39..71].fill(0);
        let pt = Aes256Gcm::new_from_slice(&auth_key)
            .unwrap()
            .decrypt(Nonce::from_slice(&client_random[20..32]), Payload { msg: sid_ct, aad: &aad })
            .expect("server must verify Reality SessionID");
        assert_eq!(&pt[0..3], &[26, 1, 0]);
        assert_eq!(&pt[8..12], &[0xa1, 0xb2, 0xc3, 0xd4]);
    }

    #[test]
    fn tls13_record_cipher_roundtrip() {
        let key = [0x11u8; 16];
        let iv = [0x22u8; 12];
        let mut enc = Tls13Cipher::new(TLS_AES_128_GCM_SHA256, &key, &iv).unwrap();
        let mut dec = Tls13Cipher::new(TLS_AES_128_GCM_SHA256, &key, &iv).unwrap();
        let rec = enc.seal_record(0x17, b"hello tls13 reality").unwrap();
        let mut hdr = [0u8; 5];
        hdr.copy_from_slice(&rec[..5]);
        let (ct, pt) = dec.open_record(&hdr, &rec[5..]).unwrap();
        assert_eq!(ct, 0x17);
        assert_eq!(&pt, b"hello tls13 reality");
    }

    fn b64url(bytes: &[u8]) -> String {
        const TBL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
            let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
            let n = (b0 << 16) | (b1 << 8) | b2;
            out.push(TBL[((n >> 18) & 63) as usize] as char);
            out.push(TBL[((n >> 12) & 63) as usize] as char);
            if chunk.len() > 1 { out.push(TBL[((n >> 6) & 63) as usize] as char); }
            if chunk.len() > 2 { out.push(TBL[(n & 63) as usize] as char); }
        }
        out
    }
}
