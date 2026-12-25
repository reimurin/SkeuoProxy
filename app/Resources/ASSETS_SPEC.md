# iOS 6 拟物切图规格清单 (`@1x` / `@2x`)

> 为保证 UI Integrity，所有核心图标与大按钮均需同时提供 `@1x`（iPhone 3GS / 非 Retina iPad）与 `@2x`（iPhone 4/4S/5 / Retina iPad）PNG 资源，使用 `UIEdgeInsets` 九宫格拉伸避免变形。

| 文件名 | `@1x` 尺寸 | `@2x` 尺寸 | 用途 |
| :--- | :---: | :---: | :--- |
| `Icon.png` / `Icon@2x.png` | 57×57 | 114×114 | iPhone 主屏图标（拟物玻璃高光） |
| `Icon-72.png` / `Icon-72@2x.png` | 72×72 | 144×144 | iPad 主屏图标 |
| `Default.png` / `Default@2x.png` | 320×480 | 640×960 | 3.5" 启动图 |
| `Default-568h@2x.png` | — | 640×1136 | 4" (iPhone 5) 启动图 |
| `Default-Portrait~ipad.png` / `@2x` | 768×1024 | 1536×2048 | iPad 竖屏启动图（iPad mini 1 使用 `@1x` 768×1024） |
| `tab_connect.png` / `@2x` | 30×30 | 60×60 | 底部栏「连接」压印图标 |
| `tab_nodes.png` / `@2x` | 30×30 | 60×60 | 底部栏「节点」压印图标 |
| `tab_settings.png` / `@2x` | 30×30 | 60×60 | 底部栏「设置」压印图标 |
| `btn_power_idle.png` / `@2x` | 104×104 | 208×208 | 拟物电源圆钮（断开态） |
| `btn_power_pressed.png` / `@2x` | 104×104 | 208×208 | 拟物电源圆钮（按下凹陷态） |
| `btn_power_on.png` / `@2x` | 104×104 | 208×208 | 拟物电源圆钮（发光连接态） |
| `nav_bar_bg.png` / `@2x` | 1×44 | 2×88 | 钢蓝拉丝导航栏平铺纹理 |
