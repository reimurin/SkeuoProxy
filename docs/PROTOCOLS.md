# 协议支持规范 (VLESS / Reality / SS / SSR)

本应用计划统一支持四类节点类型，所有配置在 App 层 (`SPNode`) 与 Rust 核心层 (`NodeConfig`) 之间通过 JSON 交换。

## 1. 协议一览

| 协议 | URI 前缀 | 传输与安全要点 | iOS 6 ARMv7 性能建议 |
| :--- | :--- | :--- | :--- |
| **VLESS** | `vless://` | 精简无状态帧格式（version + UUID + addons + cmd + addr/port + payload）；可选明文 TCP / TLS / WS | 开销极低 |
| **VLESS + Reality** | `vless://...?security=reality&...` | 内置 TLS 1.3 + X25519 + HKDF-SHA256 + AEAD + 自定义 `ClientHello` 指纹伪装（不依赖 iOS 6 过期系统 CA） | 优先 `ChaCha20-Poly1305`（无硬件 AES 指令） |
| **Shadowsocks (SS)** | `ss://` | 支持 SIP002 与传统 Base64 格式；优先支持 `chacha20-ietf-poly1305`、`aes-128-gcm`、`aes-256-gcm` 及常见传统流加密（如 `aes-256-cfb`、`rc4-md5`） | 优先 `chacha20-ietf-poly1305` |
| **ShadowsocksR (SSR)** | `ssr://` | `host:port:protocol:method:obfs:base64(password)/?params`；重点支持常见 `protocol`（`origin`、`auth_aes128_md5`、`auth_aes128_sha1`、`auth_sha1_v4`）与 `obfs`（`plain`、`http_simple`、`tls1.2_ticket_auth`） | 注意老式 SSR 节点仅用于兼容存量服务 |

## 2. 字段映射

### VLESS / VLESS + Reality
- `uuid`: 36 位 UUID 字符串（发送时编码为 16 字节）
- `flow`: 可选（如 `xtls-rprx-vision`）
- `security`: `none` / `tls` / `reality`
- `sni`: 目标域名（SNI）
- `fingerprint` (`fp`): uTLS 指纹标识（如 `chrome`、`safari`、`firefox`）
- `public_key` (`pbk`): Reality X25519 公钥（URL-safe Base64）
- `short_id` (`sid`): Reality Short ID（hex）
- `network` (`type`): `tcp` / `ws` 等（首版优先 `tcp`）

### Shadowsocks (SS)
- `method`: 加密方法
- `password`: 密码
- `plugin` / `plugin_opts`: 可选 SIP003 插件参数

### ShadowsocksR (SSR)
- `method`: 加密方法
- `password`: 密码
- `protocol`: SSR 协议插件名（如 `origin`、`auth_aes128_sha1`）
- `protocol_param`: 协议参数
- `obfs`: 混淆插件名（如 `plain`、`http_simple`、`tls1.2_ticket_auth`）
- `obfs_param`: 混淆参数

## 3. 安全与实现提醒

- **Reality 与系统证书无关**：iOS 6 自带的根证书绝大多数已过期，而 Reality 使用服务端公钥 + X25519 派生密钥验证，天然绕过系统 CA 过期问题。
- **传统流加密与 SSR**：仅出于兼容性支持；在界面上建议为 AEAD / Reality 提供清晰的协议徽章标识。
- **内存预算**：禁止加载动辄数十 MB 的全量 GeoIP/GeoSite 规则库；首版采用轻量域名列表 / 全局 / 直连模式，保证 256MB–512MB 设备不被 Jetsam 杀死。
- **控制接口安全**：本地 daemon 控制接口仅监听 `127.0.0.1`（或 Unix Domain Socket `/var/run/skeuoproxy.sock`），不暴露到局域网。
