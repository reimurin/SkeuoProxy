# SkeuoProxy (iOS 6 Jailbreak)

[简体中文](README.md) | **English**

A native skeuomorphic proxy client (`.deb`) built for **jailbroken iOS 6** (32-bit `armv7`, hardware-verified on iPad mini 1 / iOS 6.1.3).

- **UI Layer**: Pure native **Objective-C + UIKit** (iOS 6.0+), honoring classic iOS 6 skeuomorphic visual design (pixel-symmetric rounded glossy icon, linen/pinstripe textures, metallic power button) with responsive layout for iPhone (3.5"/4") and iPad (`@1x` / `@2x`).
- **Core Layer**: Lightweight **pure-Rust** daemon `skeuoproxy-core` (no OpenSSL/ring dependency, ~`644 KB` binary, ~`401 KB` `.deb`), tuned for 256MB–512MB RAM devices.
- **Supported Protocols**:
  1. **VLESS** (plain TCP)
  2. **VLESS + Reality (`xtls-rprx-vision`)**: pure-Rust `X25519MLKEM768` (`0x11ec`) + `X25519` (`0x001d`) + `AES-256-GCM` authentication, verified end-to-end against official `Xray 26.12.22` (HTTP & TLS 1.3 splice)
  3. **Shadowsocks (SS)** (AEAD and legacy stream ciphers)
  4. **ShadowsocksR (SSR)** (`origin + plain` live-wired; protocol frame builders covered by unit tests)
- **QR Scanning & Photo Import**: Bundled pure-C [`quirc`](https://github.com/dlbeer/quirc) decoder supporting live camera scanning (1280×720, continuous & tap-to-focus) plus Photo Library image import.
- **Lightweight Region/IP Routing Engine**:
  - Only 3 generic default groups out of the box: **`Selected Node`**, **`DIRECT`**, and **`Others`** (no pre-baked app/personal groups)
  - Bundled merged China IPv4 CIDR table (`core/assets/cn_ipv4.txt` → collapsed at startup into **4,744 disjoint ranges**, ~**37 KB** RAM, **O(log N)** binary search)
  - Import any Clash YAML `rules:` block, inspect per-group rules, and add/edit/delete individual rules or switch group outbounds at runtime (persisted immediately)
- **System HTTP Proxy & Latency Probes**:
  - Automatically enables iOS 6 system HTTP proxy via `SCPreferences` (`dlopen`/`dlsym`) on connect and disables it on disconnect/uninstall
  - Switchable latency probe mode in Settings: **End-to-end proxy chain URL delay** (default `http://www.gstatic.com/generate_204`, editable) or **TCP RTT**

## Download & Install

Grab the latest release package (`com.skeuoproxy.app_2.1.3_iphoneos-arm.deb`, built with the minimal region/IP default rules) from **[Releases](../../releases)** and install via SSH / iFile / Filza:

```bash
dpkg -i com.skeuoproxy.app_2.1.3_iphoneos-arm.deb
killall SpringBoard
```

See [docs/INSTALL_DEB.md](docs/INSTALL_DEB.md) for detailed instructions.

## UI Previews

| Home | Nodes |
| :---: | :---: |
| ![Home Preview](docs/previews/preview_home.jpg) | ![Nodes Preview](docs/previews/preview_nodes.jpg) |

## Repository Layout

```text
SkeuoProxy/
├── Makefile                    # Build & packaging entry point
├── LICENSE                     # MIT + NO CLAUDE License (MITNC-1.0)
├── README.md                   # Chinese README (default)
├── README_EN.md                # English README
├── core/                       # Rust proxy daemon + iOS 6 C compatibility shims
│   ├── Cargo.toml
│   ├── assets/
│   │   ├── default_rules.txt   # Minimal region/IP rules (Selected Node / DIRECT / Others)
│   │   └── cn_ipv4.txt         # Collapsed China IPv4 CIDR list
│   ├── targets/                # armv7-apple-ios6 custom target spec
│   ├── shim/                   # iOS 6 missing-symbol shims & SCPreferences helper
│   └── src/                    # daemon / control / rules / uri / proxy modules
├── app/                        # Native Obj-C UIKit app
│   ├── Info.plist
│   ├── Theme/                  # Skeuomorphic styling helpers
│   ├── Models/                 # Node models & Preferences-backed persistence
│   ├── Services/               # Direct POSIX-socket local control client
│   ├── Controllers/            # Home, Nodes, Editor, Groups/Rules, QR Scanner, Settings
│   └── Resources/              # @1x / @2x icons, launch screens, and control textures
├── package/                    # .deb metadata (control / postinst / prerm / LaunchDaemon)
├── scripts/
│   ├── generate_assets.py      # Zero-dependency symmetric iOS 6 icon & UI asset generator
│   └── update_cn_ip.py         # Fetch & collapse latest China IPv4 CIDR table
└── docs/                       # Design system, protocol notes, install guide & previews
```

## Build & Test

### 1. Host Unit Tests

```bash
cd core
cargo test
```

### 2. Refresh China IPv4 Table / Regenerate Icons

```bash
python3 scripts/update_cn_ip.py
python3 scripts/generate_assets.py
```

### 3. Cross-Compile iOS 6 ARMv7 `.deb`

Requires Linux (or macOS) with:
- Rust `nightly` + `rust-src`
- [Theos](https://theos.dev/) + `ldid` + `clang` targeting `armv7-apple-ios6.0`
- `iPhoneOS9.3.sdk` (or compatible 32-bit iOS SDK)
- `quirc` source (`lib/` directory)
- `dpkg-deb`

## Known Limitations

- **iOS 6 Safari TLS ceiling**: Built-in Safari on iOS 6 only supports up to **TLS 1.2**. Modern TLS 1.3-only sites won't render natively in Safari even when the proxy tunnel is healthy — use **Settings → Chain URL Latency** (or plain HTTP endpoints) to verify connectivity.
- **REALITY compatibility**: Current builds send `X25519MLKEM768` + `X25519` to match modern `XTLS/REALITY` servers (verified against `Xray 26.12.22`); older servers without `X25519MLKEM768` support (e.g., `Xray 1.8.24`) have not passed interop testing.
- **Domain routing**: Default rules only include private LAN CIDRs, `.cn`, and the merged China IPv4 table to avoid DNS leaks/poisoning on unknown foreign domains. Import custom Clash rules inside the **Groups** tab as needed.
- **Persistence paths**: Nodes and rules are stored under `/var/mobile/Library/Preferences/com.skeuoproxy.{nodes.json,rules.txt,groups.txt}`.

## License

Licensed under the **[MIT + NO CLAUDE License (MITNC-1.0)](LICENSE)** (`SPDX-License-Identifier: LicenseRef-MITNC-1.0`): permissive MIT-style rights for everyone except Anthropic / Claude (Excluded Parties). Note that this is a **source-available** license rather than an OSI-approved open-source license.
