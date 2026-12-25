# SkeuoProxy (iOS 6 Jailbreak)

**简体中文** | [English](README_EN.md)

面向**越狱 iOS 6**（32 位 `armv7`，已在 iPad mini 1 / iOS 6.1.3 真机验证）的原生拟物风代理桌面应用（`.deb`）。

- **UI 层**：纯原生 **Objective-C + UIKit**（iOS 6.0+），还原经典 iOS 6 拟物视觉风格（像素级对称圆角玻璃高光图标、亚麻布/条纹质感、金属电源键），自适应 iPhone（3.5"/4"）与 iPad（`@1x` / `@2x`）。
- **核心层**：**纯 Rust** 交叉编译轻量守护进程 `skeuoproxy-core`（无 OpenSSL/ring 依赖，二进制约 `644 KB`，完整 `.deb` 约 `401 KB`），适合 256MB–512MB 内存的老设备。
- **支持协议**：
  1. **VLESS**（TCP）
  2. **VLESS + Reality (`xtls-rprx-vision`)**：纯 Rust `X25519MLKEM768` (`0x11ec`) + `X25519` (`0x001d`) + `AES-256-GCM` 认证，已对官方 `Xray 26.12.22` 完成 HTTP/HTTPS 双向互通实测
  3. **Shadowsocks (SS)**（AEAD 与传统流加密）
  4. **ShadowsocksR (SSR)**（`origin + plain` 已接入运行链路；协议帧构造器已含单元测试）
- **扫码与相册导入**：内置纯 C [`quirc`](https://github.com/dlbeer/quirc) 二维码解码器，支持实时摄像头扫码（1280×720 / 自动与点击对焦）及从系统相册选择图片识别。
- **轻量地区/IP 分流引擎**：
  - 默认仅保留 3 个通用分组：**`Selected Node`** / **`DIRECT`** / **`Others`**（无预置私人/应用分组）
  - 内置合并后的中国大陆 IPv4 CIDR 表（`core/assets/cn_ipv4.txt` → 运行时二次合并为 **4,744 段互不相交区间**，仅占 **~37 KB** 内存，**O(log N)** 二分查找）
  - 支持在 App 内导入任意 Clash YAML `rules:`、查看分组规则、新增/编辑/删除单条规则及自定义分组出口（立即持久化）
- **系统 HTTP 代理与测速**：
  - 通过 `SCPreferences`（`dlopen`/`dlsym`）连接时自动开启系统 HTTP 代理，断开/卸载自动关闭
  - 设置页支持在 **链路真实延迟**（经本地代理访问自定义测速 URL，默认 `http://www.gstatic.com/generate_204`）与 **TCP RTT** 之间切换

## 下载与安装

前往本仓库 **[Releases](../../releases)** 下载最新打包好的 `com.skeuoproxy.app_2.1.3_iphoneos-arm.deb`（基于纯地区/IP 默认规则构建），通过 SSH / iFile / Filza 安装即可：

```bash
dpkg -i com.skeuoproxy.app_2.1.3_iphoneos-arm.deb
killall SpringBoard
```

详细说明见 [docs/INSTALL_DEB.md](docs/INSTALL_DEB.md)。

## UI 预览

| 首页 | 节点列表 |
| :---: | :---: |
| ![Home Preview](docs/previews/preview_home.jpg) | ![Nodes Preview](docs/previews/preview_nodes.jpg) |

## 目录结构

```text
SkeuoProxy/
├── Makefile                    # 构建与打包入口
├── LICENSE                     # MIT + NO CLAUDE License (MITNC-1.0)
├── README.md                   # 中文说明（默认）
├── README_EN.md                # English README
├── core/                       # Rust 代理内核 + iOS 6 C 兼容垫片
│   ├── Cargo.toml
│   ├── assets/
│   │   ├── default_rules.txt   # 极简地区/IP 默认规则（Selected Node / DIRECT / Others）
│   │   └── cn_ipv4.txt         # 合并后的中国大陆 IPv4 CIDR 表
│   ├── targets/                # armv7-apple-ios6 自定义 target JSON
│   ├── shim/                   # iOS 6 缺失符号垫片与 SCPreferences 系统代理封装
│   └── src/                    # daemon / control / rules / uri / proxy modules
├── app/                        # 原生 Obj-C UIKit 桌面应用
│   ├── Info.plist
│   ├── Theme/                  # 全局拟物样式工具类
│   ├── Models/                 # 节点模型与 Preferences 持久化存储
│   ├── Services/               # POSIX Socket 本地控制客户端
│   ├── Controllers/            # 首页、节点、编辑、分组/规则管理、扫码、设置
│   └── Resources/              # @1x / @2x 图标、启动图与控件切图
├── package/                    # .deb 打包元数据（control / postinst / prerm / LaunchDaemon）
├── scripts/
│   ├── generate_assets.py      # 零依赖生成对称圆角 iOS 6 图标与 UI 切图
│   └── update_cn_ip.py         # 拉取并合并最新中国大陆 IPv4 CIDR 列表
└── docs/                       # 设计规范、协议说明、安装指南与预览图
```

## 快速构建与测试

### 1. 运行核心单元测试（主机环境）

```bash
cd core
cargo test
```

### 2. 更新中国大陆 IPv4 段 / 重新生成图标资源

```bash
python3 scripts/update_cn_ip.py
python3 scripts/generate_assets.py
```

### 3. 交叉编译 iOS 6 ARMv7 `.deb`

需要 Linux（或 macOS）环境安装：
- Rust `nightly` + `rust-src`
- [Theos](https://theos.dev/) + `ldid` + `clang`（支持 `armv7-apple-ios6.0`）
- `iPhoneOS9.3.sdk`（或兼容的 32 位 iOS SDK）
- `quirc` 源码（`lib/` 目录）
- `dpkg-deb`

## 已知限制与说明

- **iOS 6 Safari TLS 版本**：iOS 6 自带 Safari 最高仅支持 **TLS 1.2**，仅接受 TLS 1.3 的现代网站在 Safari 中仍无法直接打开，可通过「设置 → 链路真实延迟」或 HTTP 页面验证代理连通性。
- **REALITY 兼容性**：当前版本发送 `X25519MLKEM768` + `X25519` 以适配最新版 `XTLS/REALITY`（已在 `Xray 26.12.22` 实测通过）；早期不支持 `X25519MLKEM768` 的旧版服务端（如 `Xray 1.8.24`）暂未通过互通测试。
- **域名分流**：默认规则仅内置局域网段、`.cn` 后缀与中国大陆 IPv4 段表，避免对未知境外域名做本地 DNS 解析造成污染或超时；如有需要可在 App 内「分组」页导入自定义 Clash 规则。
- **数据路径**：节点与规则持久化保存在 `/var/mobile/Library/Preferences/com.skeuoproxy.{nodes.json,rules.txt,groups.txt}`。

## License

本项目采用 **[MIT + NO CLAUDE License (MITNC-1.0)](LICENSE)**（`SPDX-License-Identifier: LicenseRef-MITNC-1.0`）：除 Anthropic / Claude 等排除方外，所有人均可自由使用、修改、分发与商用。注意该协议属于 Source-Available 许可证（非 OSI 定义的严格开源协议）。
