use crate::config::ProtocolKind;
use crate::proxy::DaemonState;
use crate::sys_proxy;
use crate::uri::parse_node_uri;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

pub fn serve_control(listen_addr: &str, http_listen: &str, state: DaemonState) -> Result<(), String> {
    let listener = TcpListener::bind(listen_addr)
        .map_err(|e| format!("bind control {}: {}", listen_addr, e))?;
    println!("[control] listening on http://{}", listen_addr);

    let proxy_addr = http_listen.to_string();
    for conn in listener.incoming().flatten() {
        let st = state.clone();
        let pa = proxy_addr.clone();
        let _ = thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || {
                let _ = handle_control(conn, st, &pa);
            });
    }
    Ok(())
}

fn handle_control(mut stream: TcpStream, state: DaemonState, proxy_addr: &str) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line)? == 0 {
        return Ok(());
    }
    let parts: Vec<&str> = req_line.trim().split_whitespace().collect();
    if parts.len() < 2 {
        return Ok(());
    }
    let method = parts[0];
    let raw_path = parts[1];
    let (path, query) = raw_path.split_once('?').unwrap_or((raw_path, ""));

    let mut content_len: usize = 0;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0).min(512 * 1024);
            }
        }
    }

    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        reader.read_exact(&mut body)?;
    }
    let body_str = String::from_utf8_lossy(&body).trim().to_string();

    let (status, json) = match (method, path) {
        ("GET", "/health") => ("200 OK", "{\"ok\":true,\"version\":\"2.1.3\"}".to_string()),
        ("GET", "/status") => {
            let running = state.running.load(Ordering::Relaxed);
            let sys_p = state.system_proxy_enabled.load(Ordering::Relaxed);
            let rx = state.rx_bytes.load(Ordering::Relaxed);
            let tx = state.tx_bytes.load(Ordering::Relaxed);
            let conns = state.active_conns.load(Ordering::Relaxed);
            let (rule_count, cn_ip_count) = state
                .rules
                .lock()
                .map(|r| (r.total_rules(), r.cn_ip_count()))
                .unwrap_or((0, 0));
            let (proto, name) = match state.active_node.lock().ok().and_then(|g| g.clone()) {
                Some(n) => (proto_name(&n.protocol), json_escape(&n.name)),
                None => ("direct", String::new()),
            };
            (
                "200 OK",
                format!(
                    "{{\"ok\":true,\"running\":{},\"system_proxy\":{},\"protocol\":\"{}\",\"node_name\":\"{}\",\"rules\":{},\"cn_ip_ranges\":{},\"rx_bytes\":{},\"tx_bytes\":{},\"connections\":{}}}",
                    running, sys_p, proto, name, rule_count, cn_ip_count, rx, tx, conns
                ),
            )
        }
        ("GET", "/groups") => {
            let json = state
                .rules
                .lock()
                .map(|r| r.groups_json())
                .unwrap_or_else(|_| "{\"ok\":false,\"error\":\"lock error\"}".to_string());
            ("200 OK", json)
        }
        ("POST", "/groups/select") => {
            if let Some((group, target)) = body_str.split_once('=') {
                if let Ok(mut eng) = state.rules.lock() {
                    eng.set_binding(group.trim(), target.trim());
                    ("200 OK", "{\"ok\":true}".to_string())
                } else {
                    ("500 Internal Server Error", "{\"ok\":false,\"error\":\"lock error\"}".to_string())
                }
            } else {
                ("400 Bad Request", "{\"ok\":false,\"error\":\"expected group=target\"}".to_string())
            }
        }
        ("GET", "/match") => {
            let host = query
                .split('&')
                .find_map(|p| p.strip_prefix("host="))
                .unwrap_or("");
            if let Ok(eng) = state.rules.lock() {
                let grp = eng.match_group(host);
                let act = eng.resolve_action(grp);
                (
                    "200 OK",
                    format!(
                        "{{\"ok\":true,\"host\":\"{}\",\"group\":\"{}\",\"action\":\"{}\"}}",
                        json_escape(host),
                        json_escape(grp),
                        json_escape(&act)
                    ),
                )
            } else {
                ("500 Internal Server Error", "{\"ok\":false}".to_string())
            }
        }
        ("GET", "/rules") => {
            let group_raw = query
                .split('&')
                .find_map(|p| p.strip_prefix("group="))
                .unwrap_or("");
            let group = crate::base64::percent_decode(group_raw);
            if let Ok(eng) = state.rules.lock() {
                let all = eng.rules_for_group(&group);
                let total = all.len();
                let limit = 500usize;
                let truncated = total > limit;
                let items: Vec<String> = all
                    .into_iter()
                    .take(limit)
                    .map(|r| format!("\"{}\"", json_escape(&r)))
                    .collect();
                (
                    "200 OK",
                    format!(
                        "{{\"ok\":true,\"group\":\"{}\",\"total\":{},\"truncated\":{},\"rules\":[{}]}}",
                        json_escape(&group),
                        total,
                        truncated,
                        items.join(",")
                    ),
                )
            } else {
                ("500 Internal Server Error", "{\"ok\":false,\"error\":\"lock error\"}".to_string())
            }
        }
        ("POST", "/rules/delete") => {
            if let Ok(mut eng) = state.rules.lock() {
                if eng.delete_rule_line(&body_str) {
                    ("200 OK", format!("{{\"ok\":true,\"total\":{}}}", eng.total_rules()))
                } else {
                    ("404 Not Found", "{\"ok\":false,\"error\":\"rule not found\"}".to_string())
                }
            } else {
                ("500 Internal Server Error", "{\"ok\":false,\"error\":\"lock error\"}".to_string())
            }
        }
        ("POST", "/rules/add") => {
            if let Ok(mut eng) = state.rules.lock() {
                let added = eng.ingest_text(&body_str, true);
                if added > 0 {
                    ("200 OK", format!("{{\"ok\":true,\"added\":{},\"total\":{}}}", added, eng.total_rules()))
                } else {
                    ("400 Bad Request", "{\"ok\":false,\"error\":\"invalid rule format\"}".to_string())
                }
            } else {
                ("500 Internal Server Error", "{\"ok\":false}".to_string())
            }
        }
        ("POST", "/rules/import") => {
            if let Ok(mut eng) = state.rules.lock() {
                match eng.replace_with_imported(&body_str) {
                    Ok(cnt) => ("200 OK", format!("{{\"ok\":true,\"imported\":{},\"total\":{}}}", cnt, eng.total_rules())),
                    Err(e) => ("400 Bad Request", format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e))),
                }
            } else {
                ("500 Internal Server Error", "{\"ok\":false}".to_string())
            }
        }
        ("POST", "/nodes/sync") => {
            // Line-separated URIs pushed from iOS app so group bindings can resolve by node name.
            let mut count = 0usize;
            if let Ok(mut pool) = state.node_pool.lock() {
                pool.clear();
                for ln in body_str.lines() {
                    if let Ok(n) = parse_node_uri(ln) {
                        pool.insert(n.name.clone(), n);
                        count += 1;
                    }
                }
            }
            ("200 OK", format!("{{\"ok\":true,\"synced\":{}}}", count))
        }
        ("POST", "/parse") => match parse_node_uri(&body_str) {
            Ok(n) => ("200 OK", node_to_json(&n)),
            Err(e) => ("400 Bad Request", format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e))),
        },
        ("POST", "/ping") => {
            let target = if body_str.contains("://") {
                parse_node_uri(&body_str).map(|n| (n.host, n.port))
            } else if let Some((h, p)) = body_str.rsplit_once(':') {
                p.parse::<u16>()
                    .map(|port| (h.trim_matches(['[', ']']).to_string(), port))
                    .map_err(|_| "invalid port".to_string())
            } else {
                Err("expected URI or host:port".to_string())
            };
            match target.and_then(|(h, p)| tcp_ping(&h, p)) {
                Ok(ms) => ("200 OK", format!("{{\"ok\":true,\"rtt_ms\":{}}}", ms)),
                Err(e) => ("502 Bad Gateway", format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e))),
            }
        }
        ("POST", "/ping_url") => {
            let url = if body_str.is_empty() {
                "http://www.gstatic.com/generate_204"
            } else {
                body_str.as_str()
            };
            match proxy_url_ping(url, proxy_addr) {
                Ok((ms, code)) => ("200 OK", format!("{{\"ok\":true,\"rtt_ms\":{},\"status\":{}}}", ms, code)),
                Err(e) => ("502 Bad Gateway", format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e))),
            }
        }
        ("POST", "/mode") => {
            let enable = body_str.eq_ignore_ascii_case("system_http") || body_str == "on";
            let res = if enable {
                sys_proxy::enable_http_proxy("127.0.0.1", 7890)
            } else {
                sys_proxy::disable_system_proxy()
            };
            match res {
                Ok(()) => {
                    state.system_proxy_enabled.store(enable, Ordering::Relaxed);
                    ("200 OK", format!("{{\"ok\":true,\"system_proxy\":{}}}", enable))
                }
                Err(e) => ("500 Internal Server Error", format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e))),
            }
        }
        ("POST", "/start") => {
            if body_str.is_empty() {
                state.running.store(true, Ordering::Relaxed);
                ("200 OK", "{\"ok\":true,\"running\":true}".to_string())
            } else {
                match parse_node_uri(&body_str) {
                    Ok(n) => {
                        let proto = proto_name(&n.protocol);
                        let name = json_escape(&n.name);
                        if let Ok(mut pool) = state.node_pool.lock() {
                            pool.insert(n.name.clone(), n.clone());
                        }
                        if let Ok(mut guard) = state.active_node.lock() {
                            *guard = Some(n);
                        }
                        state.running.store(true, Ordering::Relaxed);
                        (
                            "200 OK",
                            format!("{{\"ok\":true,\"running\":true,\"protocol\":\"{}\",\"name\":\"{}\"}}", proto, name),
                        )
                    }
                    Err(e) => ("400 Bad Request", format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e))),
                }
            }
        }
        ("POST", "/stop") => {
            state.running.store(false, Ordering::Relaxed);
            if state.system_proxy_enabled.load(Ordering::Relaxed) {
                let _ = sys_proxy::disable_system_proxy();
                state.system_proxy_enabled.store(false, Ordering::Relaxed);
            }
            ("200 OK", "{\"ok\":true,\"running\":false}".to_string())
        }
        _ => ("404 Not Found", "{\"ok\":false,\"error\":\"not found\"}".to_string()),
    };

    write!(
        stream,
        "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        json.len(),
        json
    )
}

fn tcp_ping(host: &str, port: u16) -> Result<u64, String> {
    let addr = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("resolve {}: {}", host, e))?
        .next()
        .ok_or_else(|| "no address found".to_string())?;
    let start = Instant::now();
    let _stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
        .map_err(|e| format!("connect timeout: {}", e))?;
    Ok(start.elapsed().as_millis() as u64)
}

/// Real end-to-end HTTP delay test through our own local proxy chain (`127.0.0.1:7890`).
fn proxy_url_ping(raw_url: &str, proxy_addr: &str) -> Result<(u64, u16), String> {
    let stripped = raw_url
        .strip_prefix("http://")
        .or_else(|| raw_url.strip_prefix("https://"))
        .unwrap_or(raw_url);
    let host_part = stripped.split('/').next().unwrap_or(stripped);
    let host = host_part.split(':').next().unwrap_or(host_part);
    let target_url = if raw_url.starts_with("http://") {
        raw_url.to_string()
    } else {
        format!("http://{}", stripped)
    };

    let start = Instant::now();
    let mut stream = TcpStream::connect(proxy_addr)
        .map_err(|e| format!("connect local proxy: {}", e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(8)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    write!(
        stream,
        "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: SkeuoProxy/2.1\r\nConnection: close\r\n\r\n",
        target_url, host
    )
    .map_err(|e| format!("write request: {}", e))?;

    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    let n = reader
        .read_line(&mut status_line)
        .map_err(|e| format!("read response: {}", e))?;
    if n == 0 {
        return Err("empty response from proxy chain".to_string());
    }
    let code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    if code == 0 || code >= 500 {
        return Err(format!("HTTP {} ({})", code, status_line.trim()));
    }
    Ok((start.elapsed().as_millis() as u64, code))
}

fn node_to_json(n: &crate::config::NodeConfig) -> String {
    format!(
        "{{\"ok\":true,\"protocol\":\"{}\",\"name\":\"{}\",\"host\":\"{}\",\"port\":{},\"uuid\":\"{}\",\"flow\":\"{}\",\"sni\":\"{}\",\"pbk\":\"{}\",\"sid\":\"{}\",\"fp\":\"{}\",\"method\":\"{}\",\"password\":\"{}\",\"ssr_protocol\":\"{}\",\"ssr_obfs\":\"{}\"}}",
        proto_name(&n.protocol),
        json_escape(&n.name),
        json_escape(&n.host),
        n.port,
        json_escape(n.uuid.as_deref().unwrap_or("")),
        json_escape(n.flow.as_deref().unwrap_or("")),
        json_escape(n.sni.as_deref().unwrap_or("")),
        json_escape(n.public_key.as_deref().unwrap_or("")),
        json_escape(n.short_id.as_deref().unwrap_or("")),
        json_escape(n.fingerprint.as_deref().unwrap_or("")),
        json_escape(n.method.as_deref().unwrap_or("")),
        json_escape(n.password.as_deref().unwrap_or("")),
        json_escape(n.ssr_protocol.as_deref().unwrap_or("")),
        json_escape(n.ssr_obfs.as_deref().unwrap_or("")),
    )
}

fn proto_name(p: &ProtocolKind) -> &'static str {
    match p {
        ProtocolKind::Vless => "vless",
        ProtocolKind::Reality => "reality",
        ProtocolKind::Shadowsocks => "shadowsocks",
        ProtocolKind::ShadowsocksR => "ssr",
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}
