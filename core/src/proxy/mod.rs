pub mod reality;
pub mod shadowsocks;
pub mod ssr;
pub mod vless;

use crate::config::{AppConfig, NodeConfig, ProtocolKind};
use crate::rules::RuleEngine;
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Clone)]
pub struct DaemonState {
    pub running: Arc<AtomicBool>,
    pub active_node: Arc<Mutex<Option<NodeConfig>>>,
    pub node_pool: Arc<Mutex<HashMap<String, NodeConfig>>>,
    pub rules: Arc<Mutex<RuleEngine>>,
    pub system_proxy_enabled: Arc<AtomicBool>,
    pub rx_bytes: Arc<AtomicU64>,
    pub tx_bytes: Arc<AtomicU64>,
    pub active_conns: Arc<AtomicU64>,
}

impl DaemonState {
    pub fn new(initial: Option<NodeConfig>, rules: RuleEngine) -> Self {
        let has_node = initial.is_some();
        Self {
            running: Arc::new(AtomicBool::new(has_node)),
            active_node: Arc::new(Mutex::new(initial)),
            node_pool: Arc::new(Mutex::new(HashMap::new())),
            rules: Arc::new(Mutex::new(rules)),
            system_proxy_enabled: Arc::new(AtomicBool::new(false)),
            rx_bytes: Arc::new(AtomicU64::new(0)),
            tx_bytes: Arc::new(AtomicU64::new(0)),
            active_conns: Arc::new(AtomicU64::new(0)),
        }
    }
}

enum OutboundPair {
    Plain {
        reader: TcpStream,
        writer: TcpStream,
        strip_vless_resp: bool,
    },
    Shadowsocks {
        reader: shadowsocks::SsReader,
        writer: shadowsocks::SsWriter,
    },
    Reality {
        reader: reality::RealityReader,
        writer: reality::RealityWriter,
    },
}

pub fn spawn_listeners(cfg: &AppConfig, state: DaemonState) -> Result<(), String> {
    let http_listener = TcpListener::bind(&cfg.http_listen)
        .map_err(|e| format!("bind HTTP {}: {}", cfg.http_listen, e))?;
    let socks_listener = TcpListener::bind(&cfg.socks_listen)
        .map_err(|e| format!("bind SOCKS5 {}: {}", cfg.socks_listen, e))?;

    let st_http = state.clone();
    thread::Builder::new()
        .name("http-proxy".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            for conn in http_listener.incoming().flatten() {
                let s = st_http.clone();
                let _ = thread::Builder::new()
                    .stack_size(512 * 1024)
                    .spawn(move || {
                        let _ = handle_http_client(conn, s);
                    });
            }
        })
        .map_err(|e| format!("spawn http listener: {}", e))?;

    let st_socks = state;
    thread::Builder::new()
        .name("socks5-proxy".into())
        .stack_size(256 * 1024)
        .spawn(move || {
            for conn in socks_listener.incoming().flatten() {
                let s = st_socks.clone();
                let _ = thread::Builder::new()
                    .stack_size(512 * 1024)
                    .spawn(move || {
                        let _ = handle_socks5_client(conn, s);
                    });
            }
        })
        .map_err(|e| format!("spawn socks5 listener: {}", e))?;

    Ok(())
}

fn handle_http_client(stream: TcpStream, state: DaemonState) -> io::Result<()> {
    let _ = stream.set_nodelay(true);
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
    let target = parts[1];

    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if !line.to_ascii_lowercase().starts_with("proxy-connection:") {
            headers.push(line);
        }
    }

    let mut client = stream;
    if method.eq_ignore_ascii_case("CONNECT") {
        let (host, port) = split_target(target, 443)?;
        let pair = match dial_outbound(&state, &host, port) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("[http-connect] {}:{} -> {}", host, port, e);
                let _ = write!(client, "HTTP/1.1 502 Bad Gateway\r\nContent-Length: {}\r\n\r\n{}", e.len(), e);
                return Ok(());
            }
        };
        client.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")?;
        relay_pair(client, pair, state, None)?;
    } else {
        let (host, port, path) = parse_absolute_http_url(target)?;
        let pair = match dial_outbound(&state, &host, port) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("[http] {}:{} -> {}", host, port, e);
                let _ = write!(client, "HTTP/1.1 502 Bad Gateway\r\nContent-Length: {}\r\n\r\n{}", e.len(), e);
                return Ok(());
            }
        };
        let proto = parts.get(2).copied().unwrap_or("HTTP/1.1");
        let mut prelude = Vec::new();
        let _ = write!(prelude, "{} {} {}\r\n", method, path, proto);
        for h in headers {
            prelude.extend_from_slice(h.as_bytes());
        }
        prelude.extend_from_slice(b"\r\n");
        let buffered = reader.buffer();
        if !buffered.is_empty() {
            prelude.extend_from_slice(buffered);
        }
        relay_pair(client, pair, state, Some(prelude))?;
    }
    Ok(())
}

fn handle_socks5_client(mut client: TcpStream, state: DaemonState) -> io::Result<()> {
    let _ = client.set_nodelay(true);
    let mut greet = [0u8; 2];
    client.read_exact(&mut greet)?;
    if greet[0] != 0x05 {
        return Ok(());
    }
    let mut methods = vec![0u8; greet[1] as usize];
    client.read_exact(&mut methods)?;
    client.write_all(&[0x05, 0x00])?;

    let mut req = [0u8; 4];
    client.read_exact(&mut req)?;
    if req[0] != 0x05 || req[1] != 0x01 {
        let _ = client.write_all(&[0x05, 0x07, 0x00, 0x01, 0, 0, 0, 0, 0, 0]);
        return Ok(());
    }
    let host = match req[3] {
        0x01 => {
            let mut ip = [0u8; 4];
            client.read_exact(&mut ip)?;
            std::net::Ipv4Addr::from(ip).to_string()
        }
        0x03 => {
            let mut len = [0u8; 1];
            client.read_exact(&mut len)?;
            let mut dom = vec![0u8; len[0] as usize];
            client.read_exact(&mut dom)?;
            String::from_utf8_lossy(&dom).into_owned()
        }
        0x04 => {
            let mut ip = [0u8; 16];
            client.read_exact(&mut ip)?;
            std::net::Ipv6Addr::from(ip).to_string()
        }
        _ => return Ok(()),
    };
    let mut pb = [0u8; 2];
    client.read_exact(&mut pb)?;
    let port = u16::from_be_bytes(pb);

    let pair = match dial_outbound(&state, &host, port) {
        Ok(p) => p,
        Err(_) => {
            let _ = client.write_all(&[0x05, 0x05, 0x00, 0x01, 0, 0, 0, 0, 0, 0]);
            return Ok(());
        }
    };
    client.write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0])?;
    relay_pair(client, pair, state, None)?;
    Ok(())
}

fn dial_direct(host: &str, port: u16) -> Result<OutboundPair, String> {
    let s = TcpStream::connect((host, port)).map_err(|e| format!("direct {}: {}", host, e))?;
    let _ = s.set_nodelay(true);
    let r = s.try_clone().map_err(|e| e.to_string())?;
    Ok(OutboundPair::Plain {
        reader: r,
        writer: s,
        strip_vless_resp: false,
    })
}

fn dial_outbound(state: &DaemonState, host: &str, port: u16) -> Result<OutboundPair, String> {
    if !state.running.load(Ordering::Relaxed) {
        return dial_direct(host, port);
    }

    // Consult dynamic Clash-style rule engine & group bindings
    let action = if let Ok(eng) = state.rules.lock() {
        let group = eng.match_group(host);
        eng.resolve_action(group)
    } else {
        "".to_string()
    };

    if action == "DIRECT" {
        return dial_direct(host, port);
    }
    if action == "REJECT" {
        return Err("blocked by policy group (REJECT)".to_string());
    }

    let node_opt = if !action.is_empty() {
        state
            .node_pool
            .lock()
            .ok()
            .and_then(|pool| pool.get(&action).cloned())
            .or_else(|| state.active_node.lock().ok().and_then(|g| g.clone()))
    } else {
        state.active_node.lock().ok().and_then(|g| g.clone())
    };

    let Some(node) = node_opt else {
        return dial_direct(host, port);
    };

    match node.protocol {
        ProtocolKind::Vless if node.security.as_deref().unwrap_or("none") == "none" => {
            let s = vless::connect_plain(&node, host, port)?;
            let r = s.try_clone().map_err(|e| e.to_string())?;
            Ok(OutboundPair::Plain {
                reader: r,
                writer: s,
                strip_vless_resp: true,
            })
        }
        ProtocolKind::Vless => {
            Err("VLESS over plain TLS/WS not enabled; use Reality or TCP VLESS".to_string())
        }
        ProtocolKind::Reality => {
            let (reader, writer) = reality::connect(&node, host, port)?;
            Ok(OutboundPair::Reality { reader, writer })
        }
        ProtocolKind::Shadowsocks => {
            let (reader, writer) = shadowsocks::connect(&node, host, port)?;
            Ok(OutboundPair::Shadowsocks { reader, writer })
        }
        ProtocolKind::ShadowsocksR => {
            let (reader, writer) = ssr::connect(&node, host, port)?;
            Ok(OutboundPair::Shadowsocks { reader, writer })
        }
    }
}

fn relay_pair(
    mut client: TcpStream,
    pair: OutboundPair,
    state: DaemonState,
    prelude: Option<Vec<u8>>,
) -> io::Result<()> {
    state.active_conns.fetch_add(1, Ordering::Relaxed);
    let mut cl_writer = client.try_clone()?;
    let rx_ctr = state.rx_bytes.clone();
    let tx_ctr = state.tx_bytes.clone();

    macro_rules! pump {
        ($reader:expr, $writer:expr, $strip_vless:expr, $shutdown:expr) => {{
            if let Some(p) = prelude {
                $writer.write_all(&p)?;
                tx_ctr.fetch_add(p.len() as u64, Ordering::Relaxed);
            }
            let rx_thread = thread::Builder::new()
                .stack_size(256 * 1024)
                .spawn(move || -> io::Result<()> {
                    if $strip_vless {
                        vless::read_response_header(&mut $reader)?;
                    }
                    let mut buf = [0u8; 8192];
                    loop {
                        let n = $reader.read(&mut buf)?;
                        if n == 0 {
                            break;
                        }
                        cl_writer.write_all(&buf[..n])?;
                        rx_ctr.fetch_add(n as u64, Ordering::Relaxed);
                    }
                    let _ = cl_writer.shutdown(std::net::Shutdown::Write);
                    Ok(())
                })?;

            let mut buf = [0u8; 8192];
            loop {
                match client.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        if $writer.write_all(&buf[..n]).is_err() {
                            break;
                        }
                        tx_ctr.fetch_add(n as u64, Ordering::Relaxed);
                    }
                    Err(_) => break,
                }
            }
            let _ = $shutdown(&$writer);
            if let Ok(Err(e)) = rx_thread.join() {
                eprintln!("[relay-rx] {}", e);
            }
        }};
    }

    match pair {
        OutboundPair::Plain { mut reader, mut writer, strip_vless_resp } => {
            pump!(reader, writer, strip_vless_resp, |w: &TcpStream| w.shutdown(std::net::Shutdown::Write));
        }
        OutboundPair::Shadowsocks { mut reader, mut writer } => {
            pump!(reader, writer, false, |w: &shadowsocks::SsWriter| w.shutdown_write());
        }
        OutboundPair::Reality { mut reader, mut writer } => {
            pump!(reader, writer, false, |w: &reality::RealityWriter| w.shutdown_write());
        }
    }

    state.active_conns.fetch_sub(1, Ordering::Relaxed);
    Ok(())
}

fn split_target(target: &str, default_port: u16) -> io::Result<(String, u16)> {
    if let Some((h, p)) = target.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return Ok((h.trim_matches(['[', ']']).to_string(), port));
        }
    }
    Ok((target.trim_matches(['[', ']']).to_string(), default_port))
}

fn parse_absolute_http_url(url: &str) -> io::Result<(String, u16, String)> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("HTTP://"))
        .unwrap_or(url);
    let (host_port, path) = match rest.split_once('/') {
        Some((hp, p)) => (hp, format!("/{}", p)),
        None => (rest, "/".to_string()),
    };
    let (host, port) = split_target(host_port, 80)?;
    Ok((host, port, path))
}
