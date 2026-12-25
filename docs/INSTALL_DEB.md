# `.deb` 安装与卸载指南（越狱 iOS 6）

> 常见误区：`.deb` **不是**只有命令行工具才能用的包。装完后，**`SkeuoProxy` 会和其他 App 一样直接出现在 iPhone 主屏桌面上**，只是额外携带了后台守护进程和 root 权限配置。

---

## 方法一：用 Filza / iFile 直接在手机上点装（最简单）

1. 把编译好的 `com.skeuoproxy.app_0.1.0_iphoneos-arm.deb` 传到手机上（如通过爱思助手、WinSCP、局域网网页上传、邮件附件等）。
2. 在手机上打开 **iFile** 或 **Filza**（iOS 6 常用 **iFile**）。
3. 找到这个 `.deb` 文件，点击它。
4. 弹窗里选择 **「安装程序 (Installer)」**。
5. 等黑底白字日志显示返回码 `0`（成功），按提示刷新桌面或 **注销（Respring）**，桌面上就会出现 **SkeuoProxy** 图标。

---

## 方法二：通过电脑 SSH 命令行安装（开发调试最方便）

前提：手机在 Cydia 里安装了 **OpenSSH**，且手机与电脑在同一 Wi-Fi 下。

1. 将 `.deb` 上传到手机 `/tmp/`：
   ```bash
   scp com.skeuoproxy.app_0.1.0_iphoneos-arm.deb root@<手机IP>:/tmp/
   ```
   （越狱 iOS 6 的默认 SSH 密码通常是 `alpine`，建议后续自行修改。）

2. 登录手机并安装：
   ```bash
   ssh root@<手机IP>
   dpkg -i /tmp/com.skeuoproxy.app_0.1.0_iphoneos-arm.deb
   ```
   安装脚本 `postinst` 会自动执行：
   - 设置正确的文件权限
   - 注册并启动后台 `LaunchDaemon`
   - 执行 `uicache` 刷新主屏幕图标

3. 若桌面上还没看到图标，手动运行：
   ```bash
   uicache
   killall SpringBoard
   ```

---

## 方法三：放进 Cydia 源安装（适合长期更新/分享）

把 `.deb` 放到你的静态 HTTP 服务器或个人源仓库，生成 `Packages` 索引文件后，在手机 **Cydia -> 软件源 -> 编辑 -> 添加** 你的源地址，就能像普通插件一样一键搜索、安装、升级和卸载。

---

## 如何卸载？

* **Cydia 里**：打开 `已安装` -> 找到 `SkeuoProxy` -> `更改` -> `卸载`。
* **命令行**：
  ```bash
  dpkg -r com.skeuoproxy.app
  ```
* 卸载时会触发 `prerm` 脚本，自动停止后台守护进程并**恢复系统代理设置**，避免手机卸载后上不了网。

> **不要直接从桌面长按删除 `.deb` 装的 App！** 因为它装在 `/Applications/` 而不是普通沙盒目录，必须通过 Cydia 或 `dpkg -r` 干净卸载。
