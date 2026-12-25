use crate::config::NodeConfig;
use crate::rng::fill_random;
use aes::cipher::consts::U16;
use aes::cipher::{BlockEncrypt, BlockSizeUser, KeyInit};
use aes::{Aes128, Aes256};
use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes128Gcm, Aes256Gcm, Nonce as GcmNonce};
use chacha20poly1305::{ChaCha20Poly1305, Nonce as ChaNonce};
use hkdf::Hkdf;
use md5::{Digest as Md5Digest, Md5};
use sha1::Sha1;
use std::io::{self, Read, Write};
use std::net::TcpStream;

const MAX_AEAD_CHUNK: usize = 0x3FFF;
const TAG_LEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SsCipher {
    ChaCha20IetfPoly1305,
    Aes128Gcm,
    Aes256Gcm,
    Aes128Cfb,
    Aes256Cfb,
    Rc4Md5,
}

impl SsCipher {
    pub fn parse(method: &str) -> Result<Self, String> {
        match method.trim().to_ascii_lowercase().as_str() {
            "chacha20-ietf-poly1305" => Ok(Self::ChaCha20IetfPoly1305),
            "aes-128-gcm" => Ok(Self::Aes128Gcm),
            "aes-256-gcm" => Ok(Self::Aes256Gcm),
            "aes-128-cfb" => Ok(Self::Aes128Cfb),
            "aes-256-cfb" => Ok(Self::Aes256Cfb),
            "rc4-md5" => Ok(Self::Rc4Md5),
            other => Err(format!("unsupported Shadowsocks cipher: {}", other)),
        }
    }

    pub fn key_len(self) -> usize {
        match self {
            Self::Aes128Gcm | Self::Aes128Cfb | Self::Rc4Md5 => 16,
            Self::ChaCha20IetfPoly1305 | Self::Aes256Gcm | Self::Aes256Cfb => 32,
        }
    }

    pub fn salt_or_iv_len(self) -> usize {
        match self {
            Self::Aes128Gcm => 16,
            Self::ChaCha20IetfPoly1305 | Self::Aes256Gcm => 32,
            Self::Aes128Cfb | Self::Aes256Cfb | Self::Rc4Md5 => 16,
        }
    }

    pub fn is_aead(self) -> bool {
        matches!(self, Self::ChaCha20IetfPoly1305 | Self::Aes128Gcm | Self::Aes256Gcm)
    }
}

/// Classic Shadowsocks `EVP_BytesToKey` (MD5) master key derivation.
pub fn evp_bytes_to_key(password: &[u8], key_len: usize) -> Vec<u8> {
    let mut derived = Vec::with_capacity(key_len + 16);
    let mut prev: Vec<u8> = Vec::new();
    while derived.len() < key_len {
        let mut hasher = Md5::new();
        if !prev.is_empty() {
            hasher.update(&prev);
        }
        hasher.update(password);
        let block = hasher.finalize();
        prev = block.to_vec();
        derived.extend_from_slice(&prev);
    }
    derived.truncate(key_len);
    derived
}

/// SIP004 HKDF-SHA1 subkey derivation (`info = "ss-subkey"`).
pub fn derive_subkey(master_key: &[u8], salt: &[u8], out_len: usize) -> Result<Vec<u8>, String> {
    let hk = Hkdf::<Sha1>::new(Some(salt), master_key);
    let mut okm = vec![0u8; out_len];
    hk.expand(b"ss-subkey", &mut okm)
        .map_err(|_| "HKDF-SHA1 expand failed".to_string())?;
    Ok(okm)
}

/// Encode SOCKS-style Shadowsocks target address (`[atype][addr][port BE]`).
pub fn encode_target_addr(host: &str, port: u16) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(4 + host.len());
    if let Ok(ip4) = host.parse::<std::net::Ipv4Addr>() {
        out.push(0x01);
        out.extend_from_slice(&ip4.octets());
    } else if let Ok(ip6) = host.parse::<std::net::Ipv6Addr>() {
        out.push(0x04);
        out.extend_from_slice(&ip6.octets());
    } else {
        let b = host.as_bytes();
        if b.is_empty() || b.len() > 255 {
            return Err("invalid target domain length".to_string());
        }
        out.push(0x03);
        out.push(b.len() as u8);
        out.extend_from_slice(b);
    }
    out.extend_from_slice(&port.to_be_bytes());
    Ok(out)
}

fn inc_nonce(nonce: &mut [u8; 12]) {
    for b in nonce.iter_mut() {
        let (v, carry) = b.overflowing_add(1);
        *b = v;
        if !carry {
            break;
        }
    }
}

/// Minimal stateful RC4 cipher for legacy `rc4-md5`.
#[derive(Clone)]
pub struct Rc4 {
    s: [u8; 256],
    i: u8,
    j: u8,
}

impl Rc4 {
    pub fn new(key: &[u8]) -> Self {
        let mut s = [0u8; 256];
        for (idx, v) in s.iter_mut().enumerate() {
            *v = idx as u8;
        }
        let mut j: u8 = 0;
        for i in 0..256 {
            j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
            s.swap(i, j as usize);
        }
        Self { s, i: 0, j: 0 }
    }

    pub fn apply(&mut self, data: &mut [u8]) {
        for b in data.iter_mut() {
            self.i = self.i.wrapping_add(1);
            self.j = self.j.wrapping_add(self.s[self.i as usize]);
            self.s.swap(self.i as usize, self.j as usize);
            let k = self.s[self.s[self.i as usize].wrapping_add(self.s[self.j as usize]) as usize];
            *b ^= k;
        }
    }
}

enum AeadState {
    ChaCha(ChaCha20Poly1305, [u8; 12]),
    Aes128(Aes128Gcm, [u8; 12]),
    Aes256(Aes256Gcm, [u8; 12]),
}

impl AeadState {
    fn new(cipher: SsCipher, subkey: &[u8]) -> Result<Self, String> {
        let n = [0u8; 12];
        match cipher {
            SsCipher::ChaCha20IetfPoly1305 => Ok(Self::ChaCha(
                ChaCha20Poly1305::new_from_slice(subkey).map_err(|_| "bad chacha key")?,
                n,
            )),
            SsCipher::Aes128Gcm => Ok(Self::Aes128(
                Aes128Gcm::new_from_slice(subkey).map_err(|_| "bad aes128 key")?,
                n,
            )),
            SsCipher::Aes256Gcm => Ok(Self::Aes256(
                Aes256Gcm::new_from_slice(subkey).map_err(|_| "bad aes256 key")?,
                n,
            )),
            _ => Err("not an AEAD cipher".to_string()),
        }
    }

    fn seal(&mut self, plaintext: &[u8]) -> io::Result<Vec<u8>> {
        let res = match self {
            Self::ChaCha(c, n) => {
                let r = c.encrypt(ChaNonce::from_slice(n), Payload::from(plaintext));
                inc_nonce(n);
                r
            }
            Self::Aes128(c, n) => {
                let r = c.encrypt(GcmNonce::from_slice(n), Payload::from(plaintext));
                inc_nonce(n);
                r
            }
            Self::Aes256(c, n) => {
                let r = c.encrypt(GcmNonce::from_slice(n), Payload::from(plaintext));
                inc_nonce(n);
                r
            }
        };
        res.map_err(|_| io::Error::new(io::ErrorKind::Other, "AEAD encrypt failed"))
    }

    fn open(&mut self, ciphertext: &[u8]) -> io::Result<Vec<u8>> {
        let res = match self {
            Self::ChaCha(c, n) => {
                let r = c.decrypt(ChaNonce::from_slice(n), Payload::from(ciphertext));
                inc_nonce(n);
                r
            }
            Self::Aes128(c, n) => {
                let r = c.decrypt(GcmNonce::from_slice(n), Payload::from(ciphertext));
                inc_nonce(n);
                r
            }
            Self::Aes256(c, n) => {
                let r = c.decrypt(GcmNonce::from_slice(n), Payload::from(ciphertext));
                inc_nonce(n);
                r
            }
        };
        res.map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "AEAD decrypt failed"))
    }
}

/// Byte-exact CFB-128 stream cipher matching OpenSSL / Shadowsocks `aes-*-cfb`.
struct Cfb128<B: BlockEncrypt> {
    block: B,
    iv: [u8; 16],
    pos: usize,
}

impl<B: BlockEncrypt + BlockSizeUser<BlockSize = U16> + KeyInit> Cfb128<B> {
    fn new(key: &[u8], iv: &[u8]) -> Result<Self, String> {
        let block = B::new_from_slice(key).map_err(|_| "bad AES key length")?;
        if iv.len() != 16 {
            return Err("AES-CFB IV must be 16 bytes".to_string());
        }
        let mut iv_arr = [0u8; 16];
        iv_arr.copy_from_slice(iv);
        Ok(Self { block, iv: iv_arr, pos: 0 })
    }

    fn encrypt(&mut self, data: &mut [u8]) {
        for b in data.iter_mut() {
            if self.pos == 0 {
                let blk = aes::Block::from_mut_slice(&mut self.iv);
                self.block.encrypt_block(blk);
            }
            let c = *b ^ self.iv[self.pos];
            self.iv[self.pos] = c;
            *b = c;
            self.pos = (self.pos + 1) & 15;
        }
    }

    fn decrypt(&mut self, data: &mut [u8]) {
        for b in data.iter_mut() {
            if self.pos == 0 {
                let blk = aes::Block::from_mut_slice(&mut self.iv);
                self.block.encrypt_block(blk);
            }
            let c = *b;
            let p = c ^ self.iv[self.pos];
            self.iv[self.pos] = c;
            *b = p;
            self.pos = (self.pos + 1) & 15;
        }
    }
}

enum StreamEncState {
    Aes128Cfb(Cfb128<Aes128>),
    Aes256Cfb(Cfb128<Aes256>),
    Rc4Md5(Rc4),
}

enum StreamDecState {
    Aes128Cfb(Cfb128<Aes128>),
    Aes256Cfb(Cfb128<Aes256>),
    Rc4Md5(Rc4),
}

impl StreamEncState {
    fn new(cipher: SsCipher, key: &[u8], iv: &[u8]) -> Result<Self, String> {
        match cipher {
            SsCipher::Aes128Cfb => Ok(Self::Aes128Cfb(Cfb128::<Aes128>::new(key, iv)?)),
            SsCipher::Aes256Cfb => Ok(Self::Aes256Cfb(Cfb128::<Aes256>::new(key, iv)?)),
            SsCipher::Rc4Md5 => {
                let mut h = Md5::new();
                h.update(key);
                h.update(iv);
                Ok(Self::Rc4Md5(Rc4::new(&h.finalize())))
            }
            _ => Err("not a stream cipher".to_string()),
        }
    }

    fn encrypt(&mut self, data: &mut [u8]) {
        match self {
            Self::Aes128Cfb(c) => c.encrypt(data),
            Self::Aes256Cfb(c) => c.encrypt(data),
            Self::Rc4Md5(c) => c.apply(data),
        }
    }
}

impl StreamDecState {
    fn new(cipher: SsCipher, key: &[u8], iv: &[u8]) -> Result<Self, String> {
        match cipher {
            SsCipher::Aes128Cfb => Ok(Self::Aes128Cfb(Cfb128::<Aes128>::new(key, iv)?)),
            SsCipher::Aes256Cfb => Ok(Self::Aes256Cfb(Cfb128::<Aes256>::new(key, iv)?)),
            SsCipher::Rc4Md5 => {
                let mut h = Md5::new();
                h.update(key);
                h.update(iv);
                Ok(Self::Rc4Md5(Rc4::new(&h.finalize())))
            }
            _ => Err("not a stream cipher".to_string()),
        }
    }

    fn decrypt(&mut self, data: &mut [u8]) {
        match self {
            Self::Aes128Cfb(c) => c.decrypt(data),
            Self::Aes256Cfb(c) => c.decrypt(data),
            Self::Rc4Md5(c) => c.apply(data),
        }
    }
}

/// Read half of a Shadowsocks TCP tunnel.
pub struct SsReader {
    inner: TcpStream,
    cipher: SsCipher,
    master_key: Vec<u8>,
    aead: Option<AeadState>,
    stream: Option<StreamDecState>,
    pending: Vec<u8>,
    pending_pos: usize,
}

/// Write half of a Shadowsocks TCP tunnel.
pub struct SsWriter {
    inner: TcpStream,
    aead: Option<AeadState>,
    stream: Option<StreamEncState>,
}

impl SsReader {
    fn ensure_init(&mut self) -> io::Result<()> {
        if self.aead.is_some() || self.stream.is_some() {
            return Ok(());
        }
        let mut salt = vec![0u8; self.cipher.salt_or_iv_len()];
        self.inner.read_exact(&mut salt)?;
        if self.cipher.is_aead() {
            let subkey = derive_subkey(&self.master_key, &salt, self.cipher.key_len())
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
            self.aead = Some(
                AeadState::new(self.cipher, &subkey)
                    .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?,
            );
        } else {
            self.stream = Some(
                StreamDecState::new(self.cipher, &self.master_key, &salt)
                    .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?,
            );
        }
        Ok(())
    }
}

impl Read for SsReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pending_pos < self.pending.len() {
            let avail = self.pending.len() - self.pending_pos;
            let n = avail.min(buf.len());
            buf[..n].copy_from_slice(&self.pending[self.pending_pos..self.pending_pos + n]);
            self.pending_pos += n;
            return Ok(n);
        }

        self.ensure_init()?;
        if let Some(aead) = self.aead.as_mut() {
            let mut len_ct = [0u8; 2 + TAG_LEN];
            match self.inner.read_exact(&mut len_ct) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(0),
                Err(e) => return Err(e),
            }
            let len_pt = aead.open(&len_ct)?;
            let payload_len = (u16::from_be_bytes([len_pt[0], len_pt[1]]) as usize) & MAX_AEAD_CHUNK;
            let mut ct = vec![0u8; payload_len + TAG_LEN];
            self.inner.read_exact(&mut ct)?;
            let pt = aead.open(&ct)?;
            let n = pt.len().min(buf.len());
            buf[..n].copy_from_slice(&pt[..n]);
            if n < pt.len() {
                self.pending = pt;
                self.pending_pos = n;
            }
            Ok(n)
        } else if let Some(stream) = self.stream.as_mut() {
            let n = self.inner.read(buf)?;
            if n > 0 {
                stream.decrypt(&mut buf[..n]);
            }
            Ok(n)
        } else {
            Ok(0)
        }
    }
}

impl Write for SsWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if let Some(aead) = self.aead.as_mut() {
            for chunk in buf.chunks(MAX_AEAD_CHUNK) {
                let len_bytes = (chunk.len() as u16).to_be_bytes();
                let len_ct = aead.seal(&len_bytes)?;
                let data_ct = aead.seal(chunk)?;
                self.inner.write_all(&len_ct)?;
                self.inner.write_all(&data_ct)?;
            }
            Ok(buf.len())
        } else if let Some(stream) = self.stream.as_mut() {
            let mut tmp = buf.to_vec();
            stream.encrypt(&mut tmp);
            self.inner.write_all(&tmp)?;
            Ok(buf.len())
        } else {
            Err(io::Error::new(io::ErrorKind::NotConnected, "SS writer uninitialized"))
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl SsWriter {
    pub fn shutdown_write(&self) -> io::Result<()> {
        self.inner.shutdown(std::net::Shutdown::Write)
    }
}

/// Dial a Shadowsocks server (AEAD or legacy stream) and send the target address header.
pub fn connect(node: &NodeConfig, target_host: &str, target_port: u16) -> Result<(SsReader, SsWriter), String> {
    let method = node.method.as_deref().ok_or_else(|| "SS node missing method")?;
    let password = node.password.as_deref().ok_or_else(|| "SS node missing password")?;
    let cipher = SsCipher::parse(method)?;
    let master_key = evp_bytes_to_key(password.as_bytes(), cipher.key_len());
    let addr_hdr = encode_target_addr(target_host, target_port)?;

    let server_addr = format!("{}:{}", node.host, node.port);
    let mut tcp = TcpStream::connect(&server_addr).map_err(|e| format!("SS connect {}: {}", server_addr, e))?;
    let _ = tcp.set_nodelay(true);

    let mut salt = vec![0u8; cipher.salt_or_iv_len()];
    fill_random(&mut salt)?;
    tcp.write_all(&salt).map_err(|e| format!("SS write salt/iv: {}", e))?;

    let mut writer = if cipher.is_aead() {
        let subkey = derive_subkey(&master_key, &salt, cipher.key_len())?;
        SsWriter {
            inner: tcp.try_clone().map_err(|e| e.to_string())?,
            aead: Some(AeadState::new(cipher, &subkey)?),
            stream: None,
        }
    } else {
        SsWriter {
            inner: tcp.try_clone().map_err(|e| e.to_string())?,
            aead: None,
            stream: Some(StreamEncState::new(cipher, &master_key, &salt)?),
        }
    };

    writer
        .write_all(&addr_hdr)
        .map_err(|e| format!("SS write target header: {}", e))?;

    let reader = SsReader {
        inner: tcp,
        cipher,
        master_key,
        aead: None,
        stream: None,
        pending: Vec::new(),
        pending_pos: 0,
    };
    Ok((reader, writer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn evp_and_hkdf_subkey_lengths() {
        let mk = evp_bytes_to_key(b"test-password", 32);
        assert_eq!(mk.len(), 32);
        let sk = derive_subkey(&mk, &[0x42u8; 32], 32).expect("subkey");
        assert_eq!(sk.len(), 32);
        assert_ne!(sk, mk);
    }

    #[test]
    fn aead_chacha20_roundtrip_over_loopback() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let method = "chacha20-ietf-poly1305";
        let password = "correct-horse-battery-staple";

        let srv = thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mk = evp_bytes_to_key(password.as_bytes(), 32);
            let mut client_salt = [0u8; 32];
            sock.read_exact(&mut client_salt).unwrap();
            let dec_sk = derive_subkey(&mk, &client_salt, 32).unwrap();
            let mut dec = AeadState::new(SsCipher::ChaCha20IetfPoly1305, &dec_sk).unwrap();

            // Read target header chunk
            let mut lct = [0u8; 2 + TAG_LEN];
            sock.read_exact(&mut lct).unwrap();
            let lpt = dec.open(&lct).unwrap();
            let plen = u16::from_be_bytes([lpt[0], lpt[1]]) as usize;
            let mut pct = vec![0u8; plen + TAG_LEN];
            sock.read_exact(&mut pct).unwrap();
            let target = dec.open(&pct).unwrap();
            assert_eq!(target[0], 0x03); // domain

            // Read message chunk
            sock.read_exact(&mut lct).unwrap();
            let lpt = dec.open(&lct).unwrap();
            let plen = u16::from_be_bytes([lpt[0], lpt[1]]) as usize;
            let mut pct = vec![0u8; plen + TAG_LEN];
            sock.read_exact(&mut pct).unwrap();
            let msg = dec.open(&pct).unwrap();
            assert_eq!(&msg, b"PING-AEAD");

            // Echo encrypted response
            let s_salt = [0x99u8; 32];
            sock.write_all(&s_salt).unwrap();
            let enc_sk = derive_subkey(&mk, &s_salt, 32).unwrap();
            let mut enc = AeadState::new(SsCipher::ChaCha20IetfPoly1305, &enc_sk).unwrap();
            let reply = b"PONG-AEAD";
            sock.write_all(&enc.seal(&(reply.len() as u16).to_be_bytes()).unwrap()).unwrap();
            sock.write_all(&enc.seal(reply).unwrap()).unwrap();
        });

        let node = NodeConfig {
            id: "1".into(),
            name: "test-ss".into(),
            protocol: crate::config::ProtocolKind::Shadowsocks,
            host: "127.0.0.1".into(),
            port,
            uuid: None,
            flow: None,
            security: None,
            sni: None,
            fingerprint: None,
            public_key: None,
            short_id: None,
            network: None,
            method: Some(method.into()),
            password: Some(password.into()),
            ssr_protocol: None,
            ssr_protocol_param: None,
            ssr_obfs: None,
            ssr_obfs_param: None,
        };

        let (mut r, mut w) = connect(&node, "example.com", 443).expect("ss connect");
        w.write_all(b"PING-AEAD").unwrap();
        let mut out = [0u8; 9];
        r.read_exact(&mut out).unwrap();
        assert_eq!(&out, b"PONG-AEAD");
        srv.join().unwrap();
    }

    #[test]
    fn legacy_aes256_cfb_roundtrip() {
        let key = evp_bytes_to_key(b"legacy-pass", 32);
        let iv = [0x12u8; 16];
        let mut enc = StreamEncState::new(SsCipher::Aes256Cfb, &key, &iv).unwrap();
        let mut dec = StreamDecState::new(SsCipher::Aes256Cfb, &key, &iv).unwrap();
        let mut data = b"hello legacy shadowsocks".to_vec();
        enc.encrypt(&mut data);
        assert_ne!(&data, b"hello legacy shadowsocks");
        dec.decrypt(&mut data);
        assert_eq!(&data, b"hello legacy shadowsocks");
    }
}
