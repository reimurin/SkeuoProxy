use crate::base64::{decode_base64_utf8, percent_decode};
use crate::config::{NodeConfig, ProtocolKind};

/// Parse `vless://`, `ss://`, or `ssr://` URIs into a unified `NodeConfig`.
pub fn parse_node_uri(raw: &str) -> Result<NodeConfig, String> {
    let trimmed = raw.trim();
    if let Some(rest) = strip_scheme_ci(trimmed, "vless://") {
        parse_vless_uri(rest)
    } else if let Some(rest) = strip_scheme_ci(trimmed, "ss://") {
        parse_ss_uri(rest)
    } else if let Some(rest) = strip_scheme_ci(trimmed, "ssr://") {
        parse_ssr_uri(rest)
    } else {
        Err("unsupported URI scheme (expected vless://, ss://, or ssr://)".to_string())
    }
}

fn strip_scheme_ci<'a>(input: &'a str, scheme: &str) -> Option<&'a str> {
    if input.len() >= scheme.len() && input[..scheme.len()].eq_ignore_ascii_case(scheme) {
        Some(&input[scheme.len()..])
    } else {
        None
    }
}

fn parse_vless_uri(rest: &str) -> Result<NodeConfig, String> {
    let (main, name) = split_fragment(rest);
    let (authority, query) = split_query(main);
    let (uuid, host_port) = authority
        .split_once('@')
        .ok_or_else(|| "missing UUID in vless:// URI".to_string())?;
    let (host, port) = parse_host_port(host_port)?;

    let security = query_param(query, "security").unwrap_or_else(|| "none".to_string());
    let protocol = if security.eq_ignore_ascii_case("reality") {
        ProtocolKind::Reality
    } else {
        ProtocolKind::Vless
    };

    Ok(NodeConfig {
        id: String::new(),
        name: name.unwrap_or_else(|| format!("{}:{}", host, port)),
        protocol,
        host,
        port,
        uuid: Some(uuid.to_string()),
        flow: query_param(query, "flow"),
        security: Some(security),
        sni: query_param(query, "sni"),
        fingerprint: query_param(query, "fp"),
        public_key: query_param(query, "pbk"),
        short_id: query_param(query, "sid"),
        network: query_param(query, "type"),
        method: None,
        password: None,
        ssr_protocol: None,
        ssr_protocol_param: None,
        ssr_obfs: None,
        ssr_obfs_param: None,
    })
}

/// Supports both:
/// - SIP002: `ss://base64(method:password)@host:port/?plugin=...#tag`
/// - SIP002 plaintext userinfo: `ss://method:password@host:port#tag`
/// - Legacy: `ss://base64(method:password@host:port)#tag`
fn parse_ss_uri(rest: &str) -> Result<NodeConfig, String> {
    let (main, name) = split_fragment(rest);
    let (before_query, _query) = split_query(main);
    let before_query = before_query.trim_end_matches('/');

    let (method, password, host, port) = if let Some((userinfo, host_port)) = before_query.rsplit_once('@') {
        let (host, port) = parse_host_port(host_port)?;
        let decoded_userinfo = if userinfo.contains(':') {
            percent_decode(userinfo)
        } else {
            decode_base64_utf8(userinfo)?
        };
        let (method, password) = decoded_userinfo
            .split_once(':')
            .ok_or_else(|| "invalid SS userinfo (expected method:password)".to_string())?;
        (method.to_string(), password.to_string(), host, port)
    } else {
        let decoded = decode_base64_utf8(before_query)?;
        let (creds, host_port) = decoded
            .rsplit_once('@')
            .ok_or_else(|| "invalid legacy ss:// payload".to_string())?;
        let (method, password) = creds
            .split_once(':')
            .ok_or_else(|| "invalid legacy SS credentials".to_string())?;
        let (host, port) = parse_host_port(host_port)?;
        (method.to_string(), password.to_string(), host, port)
    };

    Ok(NodeConfig {
        id: String::new(),
        name: name.unwrap_or_else(|| format!("{}:{}", host, port)),
        protocol: ProtocolKind::Shadowsocks,
        host,
        port,
        uuid: None,
        flow: None,
        security: None,
        sni: None,
        fingerprint: None,
        public_key: None,
        short_id: None,
        network: None,
        method: Some(method),
        password: Some(password),
        ssr_protocol: None,
        ssr_protocol_param: None,
        ssr_obfs: None,
        ssr_obfs_param: None,
    })
}

/// Format: `ssr://base64(host:port:protocol:method:obfs:base64(password)/?params)`
fn parse_ssr_uri(rest: &str) -> Result<NodeConfig, String> {
    let decoded = decode_base64_utf8(rest)?;
    let (main, query) = match decoded.split_once("/?") {
        Some((l, r)) => (l, r),
        None => match decoded.split_once('?') {
            Some((l, r)) => (l, r),
            None => (decoded.as_str(), ""),
        },
    };

    // Split from the right because IPv6 hosts contain ':'
    let parts: Vec<&str> = main.rsplitn(6, ':').collect();
    if parts.len() != 6 {
        return Err("invalid ssr:// payload (expected 6 colon-separated fields)".to_string());
    }
    let password_b64 = parts[0];
    let obfs = parts[1];
    let method = parts[2];
    let ssr_protocol = parts[3];
    let port_str = parts[4];
    let host_raw = parts[5];

    let host = host_raw.trim_matches(['[', ']']).to_string();
    let port = port_str
        .parse::<u16>()
        .map_err(|_| "invalid SSR port number".to_string())?;
    let password = decode_base64_utf8(password_b64)?;

    let remarks = query_param_raw(query, "remarks")
        .and_then(|v| decode_base64_utf8(v).ok())
        .filter(|s| !s.is_empty());
    let obfs_param = query_param_raw(query, "obfsparam")
        .and_then(|v| decode_base64_utf8(v).ok())
        .filter(|s| !s.is_empty());
    let proto_param = query_param_raw(query, "protoparam")
        .and_then(|v| decode_base64_utf8(v).ok())
        .filter(|s| !s.is_empty());

    Ok(NodeConfig {
        id: String::new(),
        name: remarks.unwrap_or_else(|| format!("{}:{}", host, port)),
        protocol: ProtocolKind::ShadowsocksR,
        host,
        port,
        uuid: None,
        flow: None,
        security: None,
        sni: None,
        fingerprint: None,
        public_key: None,
        short_id: None,
        network: None,
        method: Some(method.to_string()),
        password: Some(password),
        ssr_protocol: Some(ssr_protocol.to_string()),
        ssr_protocol_param: proto_param,
        ssr_obfs: Some(obfs.to_string()),
        ssr_obfs_param: obfs_param,
    })
}

fn split_fragment(s: &str) -> (&str, Option<String>) {
    match s.split_once('#') {
        Some((left, right)) => (left, Some(percent_decode(right))),
        None => (s, None),
    }
}

fn split_query(s: &str) -> (&str, &str) {
    match s.split_once('?') {
        Some((left, right)) => (left, right),
        None => (s, ""),
    }
}

fn query_param(query: &str, key: &str) -> Option<String> {
    query_param_raw(query, key).map(percent_decode)
}

fn query_param_raw<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v);
            }
        }
    }
    None
}

fn parse_host_port(hp: &str) -> Result<(String, u16), String> {
    let (host, port_str) = hp
        .rsplit_once(':')
        .ok_or_else(|| "missing port".to_string())?;
    let port = port_str
        .parse::<u16>()
        .map_err(|_| "invalid port number".to_string())?;
    Ok((host.trim_matches(['[', ']']).to_string(), port))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_vless_reality_uri() {
        let raw = "vless://11111111-2222-3333-4444-555555555555@example.com:443?encryption=none&security=reality&sni=www.apple.com&fp=chrome&pbk=AbCdEf123456&sid=a1b2&type=tcp#US%20Reality";
        let node = parse_node_uri(raw).expect("reality uri should parse");
        assert_eq!(node.protocol, ProtocolKind::Reality);
        assert_eq!(node.name, "US Reality");
        assert_eq!(node.host, "example.com");
        assert_eq!(node.port, 443);
        assert_eq!(node.sni.as_deref(), Some("www.apple.com"));
        assert_eq!(node.public_key.as_deref(), Some("AbCdEf123456"));
        assert_eq!(node.short_id.as_deref(), Some("a1b2"));
    }

    #[test]
    fn parse_vless_plain_uri() {
        let raw = "vless://11111111-2222-3333-4444-555555555555@[2001:db8::1]:8443?type=ws&security=tls#IPv6";
        let node = parse_node_uri(raw).expect("vless uri should parse");
        assert_eq!(node.protocol, ProtocolKind::Vless);
        assert_eq!(node.host, "2001:db8::1");
        assert_eq!(node.port, 8443);
        assert_eq!(node.network.as_deref(), Some("ws"));
    }

    #[test]
    fn parse_ss_sip002_uri() {
        // base64("chacha20-ietf-poly1305:secret") = "Y2hhY2hhMjAtaWV0Zi1wb2x5MTMwNTpzZWNyZXQ="
        let raw = "ss://Y2hhY2hhMjAtaWV0Zi1wb2x5MTMwNTpzZWNyZXQ=@ss.example.com:8388#Tokyo%20SS";
        let node = parse_node_uri(raw).expect("ss sip002 uri should parse");
        assert_eq!(node.protocol, ProtocolKind::Shadowsocks);
        assert_eq!(node.method.as_deref(), Some("chacha20-ietf-poly1305"));
        assert_eq!(node.password.as_deref(), Some("secret"));
        assert_eq!(node.host, "ss.example.com");
        assert_eq!(node.port, 8388);
        assert_eq!(node.name, "Tokyo SS");
    }

    #[test]
    fn parse_ss_legacy_uri() {
        // base64("aes-256-cfb:pass123@legacy.example.com:9000") = "YWVzLTI1Ni1jZmI6cGFzczEyM0BsZWdhY3kuZXhhbXBsZS5jb206OTAwMA"
        let raw = "ss://YWVzLTI1Ni1jZmI6cGFzczEyM0BsZWdhY3kuZXhhbXBsZS5jb206OTAwMA#Legacy";
        let node = parse_node_uri(raw).expect("ss legacy uri should parse");
        assert_eq!(node.protocol, ProtocolKind::Shadowsocks);
        assert_eq!(node.method.as_deref(), Some("aes-256-cfb"));
        assert_eq!(node.password.as_deref(), Some("pass123"));
        assert_eq!(node.host, "legacy.example.com");
        assert_eq!(node.port, 9000);
    }

    #[test]
    fn parse_ssr_uri() {
        // password "pass" -> "cGFzcw", remarks "HK SSR" -> "SEsgU1NS", obfsparam "cdn.test" -> "Y2RuLnRlc3Q"
        // payload: "ssr.example.com:443:auth_aes128_sha1:aes-256-cfb:tls1.2_ticket_auth:cGFzcw/?remarks=SEsgU1NS&obfsparam=Y2RuLnRlc3Q"
        // encoded in URL-safe base64 without padding:
        let raw = "ssr://c3NyLmV4YW1wbGUuY29tOjQ0MzphdXRoX2FlczEyOF9zaGExOmFlcy0yNTYtY2ZiOnRsczEuMl90aWNrZXRfYXV0aDpjR0Z6Y3cvP3JlbWFya3M9U0VzZ1UxTlMmb2Jmc3BhcmFtPVkyUnVMblJsYzNR";
        let node = parse_node_uri(raw).expect("ssr uri should parse");
        assert_eq!(node.protocol, ProtocolKind::ShadowsocksR);
        assert_eq!(node.host, "ssr.example.com");
        assert_eq!(node.port, 443);
        assert_eq!(node.ssr_protocol.as_deref(), Some("auth_aes128_sha1"));
        assert_eq!(node.method.as_deref(), Some("aes-256-cfb"));
        assert_eq!(node.ssr_obfs.as_deref(), Some("tls1.2_ticket_auth"));
        assert_eq!(node.password.as_deref(), Some("pass"));
        assert_eq!(node.ssr_obfs_param.as_deref(), Some("cdn.test"));
    }

    #[test]
    fn reject_invalid_scheme() {
        assert!(parse_node_uri("http://example.com").is_err());
    }
}
