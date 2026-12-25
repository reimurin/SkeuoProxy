/// Minimal zero-dependency Base64 decoder (standard & URL-safe, optional padding).
/// Keeps `skeuoproxy-core` tiny for 256MB-512MB iOS 6 devices.

pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut cleaned: Vec<u8> = Vec::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b' ' | b'\t' | b'\r' | b'\n' => continue,
            b'=' => break,
            b'-' => cleaned.push(b'+'),
            b'_' => cleaned.push(b'/'),
            _ => cleaned.push(b),
        }
    }

    if cleaned.is_empty() {
        return Ok(Vec::new());
    }

    let mut out = Vec::with_capacity((cleaned.len() * 3) / 4);
    let mut i = 0;
    while i < cleaned.len() {
        let a = val(cleaned[i])?;
        if i + 1 >= cleaned.len() {
            return Err("invalid base64 length".to_string());
        }
        let b = val(cleaned[i + 1])?;
        out.push((a << 2) | (b >> 4));

        if i + 2 < cleaned.len() {
            let c = val(cleaned[i + 2])?;
            out.push(((b & 0x0f) << 4) | (c >> 2));
            if i + 3 < cleaned.len() {
                let d = val(cleaned[i + 3])?;
                out.push(((c & 0x03) << 6) | d);
            }
        }
        i += 4;
    }

    Ok(out)
}

pub fn decode_base64_utf8(input: &str) -> Result<String, String> {
    let bytes = decode_base64(input)?;
    String::from_utf8(bytes).map_err(|_| "base64 payload is not valid UTF-8".to_string())
}

pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn val(b: u8) -> Result<u8, String> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(format!("invalid base64 character: {}", b as char)),
    }
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
