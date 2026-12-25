/// Unified node configuration matching Objective-C `SPNode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolKind {
    Vless,
    Reality,
    Shadowsocks,
    ShadowsocksR,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyMode {
    SystemHttp,
    Pac,
    Tun,
}

#[derive(Debug, Clone)]
pub struct NodeConfig {
    pub id: String,
    pub name: String,
    pub protocol: ProtocolKind,
    pub host: String,
    pub port: u16,

    // VLESS / Reality fields
    pub uuid: Option<String>,
    pub flow: Option<String>,
    pub security: Option<String>,
    pub sni: Option<String>,
    pub fingerprint: Option<String>,
    pub public_key: Option<String>,
    pub short_id: Option<String>,
    pub network: Option<String>,

    // Shadowsocks / ShadowsocksR fields
    pub method: Option<String>,
    pub password: Option<String>,
    pub ssr_protocol: Option<String>,
    pub ssr_protocol_param: Option<String>,
    pub ssr_obfs: Option<String>,
    pub ssr_obfs_param: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub http_listen: String,
    pub socks_listen: String,
    pub control_listen: String,
    pub mode: ProxyMode,
    pub active_node: Option<NodeConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            http_listen: "127.0.0.1:7890".to_string(),
            socks_listen: "127.0.0.1:7891".to_string(),
            control_listen: "127.0.0.1:19090".to_string(),
            mode: ProxyMode::SystemHttp,
            active_node: None,
        }
    }
}
