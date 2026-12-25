# 双轨构建环境指南（Windows 便携 + VMware Ubuntu 22.04）

## 分工总览

| 环境 | 职责 | 位置 |
| :--- | :--- | :--- |
| **Windows 本机（可选便携版）** | 写代码、跑 **Rust 主机端单元测试**（`uri.rs` / 协议编解码 / 加密向量）、生成 `@1x`/`@2x` 拟物切图 | `E:\ios6\SkeuoProxy\.tools\`（完全隔离，不改全局 PATH / 用户目录） |
| **VMware Ubuntu 22.04** | **ARMv7 / ARMv7s 交叉编译**（Rust nightly + Theos / Objective-C）、`ldid` 签名、`dpkg-deb` 打 `.deb`、SSH 推真机 | `E:\VirtualMachines\Ubuntu2204\Ubuntu2204.vmx`（构建目录放在 VM 内 ext4 `~/skeuo-build/`） |

> 注意：`E:\VirtualMachines\Ubuntu2204\Start-Ubuntu2204.cmd` 用于启动虚拟机；SSH 登录信息存放在你本机的私有文件中（**不要把密码或私钥放进本项目仓库**）。

---

## 轨道 A：Windows 项目内便携 Rust（不动全局）

在 PowerShell 中进入 `E:\ios6\SkeuoProxy`：

```powershell
# 首次安装便携版 Rust 到 .tools\（仅需一次）
. .\scripts\win-portable-rust.ps1 -Install

# 以后新开终端只需激活（不改全局环境）
. .\scripts\win-portable-rust.ps1

# 跑主机端单元测试
cd core
cargo test
```

不用时直接删除 `E:\ios6\SkeuoProxy\.tools\` 即可彻底清理。

---

## 轨道 B：VMware Ubuntu 22.04（真机 `.deb` 编译打包）

1. 双击 `E:\VirtualMachines\Ubuntu2204\Start-Ubuntu2204.cmd` 启动虚拟机。
2. 从 Windows 使用系统自带的 OpenSSH（`ssh.exe` / `scp.exe`）连入 Ubuntu，先把检查脚本传过去：
   ```powershell
   scp scripts\ubuntu-check.sh <user>@<vm-ip>:/tmp/
   ssh <user>@<vm-ip> "chmod +x /tmp/ubuntu-check.sh && /tmp/ubuntu-check.sh"
   ```
3. **避坑规则**：不要直接在 VMware 共享文件夹（`/mnt/hgfs/...`）里跑 `cargo build` 或 `dpkg-deb -b`（符号链接与 Unix 权限会异常）。在 Ubuntu 本地 ext4 分区 `~/skeuo-build/` 里编译，最后再把 `.deb` 传回 Windows `build/` 或直接 `scp` 推送到越狱 iOS 6 设备。

---

## 目标测试机型备忘

根据 `E:\VirtualMachines\Ubuntu2204\olsn0w-ipad25-kit\README.md`，你手头已验证的 iOS 6.1.3 机型包含：
- **iPad mini 1（`iPad2,5` / A5）**：`armv7`（32 位）、**512MB RAM**、**非 Retina `@1x`（768×1024）**
  - 编译 Rust 核心时优先使用 `targets/armv7-apple-ios6.json`
  - UI 必须重点照顾 `@1x` 切图清晰度与 iPad 宽屏布局
  - 内存预算保持严格精简，避免加载大型规则库触发 Jetsam

如果后续也适配 iPhone 5（A6 / `armv7s` / 640×1136 `@2x`），可再编 `targets/armv7s-apple-ios6.json` 并用 `lipo` 合成 fat binary。
