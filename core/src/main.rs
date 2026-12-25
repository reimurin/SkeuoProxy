mod base64;
mod config;
mod control;
mod proxy;
mod rng;
mod rules;
mod sys_proxy;
mod uri;

use config::{AppConfig, ProxyMode};
use proxy::DaemonState;
use rules::RuleEngine;
use std::env;

const DEFAULT_RULES_PATH: &str = "/var/mobile/Library/Preferences/com.skeuoproxy.rules.txt";
const DEFAULT_GROUPS_PATH: &str = "/var/mobile/Library/Preferences/com.skeuoproxy.groups.txt";

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.iter().any(|a| a == "--disable-system-proxy") {
        let _ = sys_proxy::disable_system_proxy();
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--parse-uri") {
        if let Some(raw) = args.get(pos + 1) {
            match uri::parse_node_uri(raw) {
                Ok(node) => {
                    println!("{:#?}", node);
                    return;
                }
                Err(err) => {
                    eprintln!("parse error: {}", err);
                    std::process::exit(2);
                }
            }
        }
    }

    let mut cfg = AppConfig::default();
    if let Some(pos) = args.iter().position(|a| a == "--listen-control") {
        if let Some(addr) = args.get(pos + 1) {
            cfg.control_listen = addr.clone();
        }
    }
    if let Some(pos) = args.iter().position(|a| a == "--listen-http") {
        if let Some(addr) = args.get(pos + 1) {
            cfg.http_listen = addr.clone();
        }
    }
    if let Some(pos) = args.iter().position(|a| a == "--listen-socks") {
        if let Some(addr) = args.get(pos + 1) {
            cfg.socks_listen = addr.clone();
        }
    }

    let rule_engine = RuleEngine::load_default(DEFAULT_RULES_PATH, DEFAULT_GROUPS_PATH);
    println!(
        "skeuoproxy-core v2.1.3 starting (http={} socks={} control={} rules={} cn_ip={} groups={})",
        cfg.http_listen,
        cfg.socks_listen,
        cfg.control_listen,
        rule_engine.total_rules(),
        rule_engine.cn_ip_count(),
        rule_engine.group_order.len()
    );

    let state = DaemonState::new(cfg.active_node.clone(), rule_engine);
    if let Err(err) = proxy::spawn_listeners(&cfg, state.clone()) {
        eprintln!("listener error: {}", err);
        std::process::exit(1);
    }

    if let Err(err) = control::serve_control(&cfg.control_listen, &cfg.http_listen, state) {
        eprintln!("control error: {}", err);
        std::process::exit(1);
    }

    if matches!(cfg.mode, ProxyMode::SystemHttp | ProxyMode::Pac) {
        let _ = sys_proxy::disable_system_proxy();
    }
}
