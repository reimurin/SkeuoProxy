# iOS 6 拟物风 UI 完整性规范 (Design System)

> 目标：在 iOS 6.0–6.1.6 真机（3.5" 320×480 与 4" 320×568，iPhone 3GS `@1x` 与 iPhone 4/4S/5 `@2x`）上做到**像素级统一、无穿帮、无扁平化混搭、无布局截断**。

## 1. 核心视觉原则（UI Integrity Checklist）

1. **绝不混入 iOS 7+ 扁平元素**：不使用细线空心图标、纯白无质感导航栏、平铺纯色按钮或无阴影文字。
2. **光源统一（Top-Left / Top-Down）**：
   - 顶部高光（Bevel highlight）：`1px` 白色低透明度描边（浅色表面 `rgba(255,255,255,0.65)`，深色表面 `rgba(255,255,255,0.18)`）。
   - 文字压纹（Emboss / Letterpress）：浅色背景文字用 `shadowOffset = (0, 1)` 白色阴影；深色导航栏/按钮文字用 `shadowOffset = (0, -1)` 黑色阴影。
   - 凹槽（Inset well）：状态仪表盘、输入框、二维码扫描框均采用「上暗下亮」的立体内凹感。
3. **字体严格一致**：统一使用 iOS 6 原生 `Helvetica Neue`（常规 / Bold），避免引入与系统割裂的现代字体。
4. **状态反馈明确且可感知**：
   - 断开（Disconnected）：冷灰金属灯 + 灰蓝凹槽文字
   - 连接中（Connecting）：琥珀黄灯脉动 + 禁用重复点击
   - 已连接（Connected）：翠绿发光 LED + 外发光晕（`CALayer shadow`）+ 实时延迟与流量数字
   - 错误（Error）：暗红警示灯 + 经典 `UIAlertView` 深蓝玻璃弹窗提示具体原因
5. **屏幕与缩放适配**：
   - 所有页面必须同时在 **320×480 (iPhone 4/4S/3GS)** 与 **320×568 (iPhone 5)** 下完整显示，无遮挡、无溢出。
   - 所有核心控件使用 `autoresizingMask`（兼容 iOS 6 零 AutoLayout 性能开销）+ `@1x` / `@2x` 双倍切图。
   - 对长节点名/地址使用 `NSLineBreakByTruncatingTail` 防止撑爆表格行。
6. **帧率与内存纪律**：
   - 禁止在滚动列表的 `cellForRowAtIndexPath:` 里动态绘制复杂离屏圆角阴影；阴影/纹理优先使用预渲染平铺 PNG 或 `shadowPath`。
   - 控制主界面纹理内存占用，照顾 256MB（3GS）/ 512MB（4/4S）机型。

## 2. 色彩系统（对应 `SPTheme`）

| 语义名 | 十六进制 | 用途 |
| :--- | :--- | :--- |
| Pinstripe Base | `#CBD2D8` | `UITableViewStyleGrouped` 经典蓝灰条纹底色 |
| Pinstripe Stripe | `#D6DCE1` | 条纹间隔浅线 |
| Leather / Linen Dark | `#2B3036` | 主面板顶部状态舱背景（深色拉丝/亚麻布质感） |
| Nav Bar Gloss Top | `#6F87A6` | iOS 6 经典钢蓝导航栏渐变顶部 |
| Nav Bar Gloss Bottom | `#425A78` | iOS 6 经典钢蓝导航栏渐变底部 |
| Card Surface | `#F7F8FA` | 拟物圆角卡片表面 |
| Card Border | `#ABAEB3` | 卡片立体外描边 |
| Text Primary | `#1F242B` | 主标题 / 节点名 |
| Text Secondary | `#5B6673` | 协议标签 / 地址摘要 / 延迟 |
| LED Green (Connected) | `#4CD964` | 已连接指示灯 |
| LED Amber (Connecting) | `#F5A623` | 连接中指示灯 |
| LED Gray (Idle) | `#8A929A` | 未连接指示灯 |
| LED Red (Error) | `#D93B30` | 错误/断开告警灯 |

## 3. 页面与信息架构

底层使用原生 **`UITabBarController`**（经典黑曜石拉丝底部栏 + 蓝光选中态），共 3 个标签页：

1. **连接（Connection）** — 主控制台
   - 上部：深色仪表盘舱（大号拟物电源开关 + LED 状态灯 + 当前状态 + 延迟/上下行字节统计）
   - 中部：当前选中节点卡片（协议徽章 `VLESS` / `REALITY` / `SS` / `SSR` + 备注 + `host:port`）
   - 下部：快捷操作（一键扫码导入、节点切换、测试延迟）
2. **节点（Nodes）** — `UITableViewStyleGrouped` 经典条纹分组列表
   - 右上角 `+` 按钮弹出 `UIActionSheet`：`扫描二维码` / `从剪贴板导入` / `手动添加`
   - 每行显示：立体协议徽章、节点名称、地址摘要、延迟、选中蓝勾（`UITableViewCellAccessoryCheckmark`）
   - 支持左滑删除与点击编辑
3. **设置（Settings）** — `UITableViewStyleGrouped`
   - 代理模式：系统 HTTP 代理 / PAC 分流 /（后续规划）`utun` 全局模式
   - 本地端口配置（默认 HTTP `7890` / SOCKS5 `7891` / 控制口 `19090`）
   - 诊断工具：守护进程状态、重启内核、导出日志
   - 关于页面：版本信息与协议支持清单

## 4. 协议徽章配色（保持可读且不刺眼）

- `VLESS`：钢蓝金属牌 `#3B6FA0`
- `REALITY`：祖母绿金属牌 `#2E8555`
- `SS`：石板紫金属牌 `#645A8E`
- `SSR`：赤铜琥珀牌 `#B5652A`
