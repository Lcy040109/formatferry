# 格舟 FormatFerry 品牌视觉规范

> 版本 1.0 · 2026-12-19
> 唯一图形源：`assets/branding/logo-original.png`（正式品牌 Logo，用户提供）
> 所有位图/矢量资源由 `assets/branding/generate_icons.py` 从这一张图自动派生，**不允许手改派生文件**。

---

## 1. 品牌基础

| 项目 | 内容 |
| --- | --- |
| 中文名 | 格舟 |
| 英文名 | FormatFerry |
| 中文宣传语 | 格式无界，转换自由。 |
| 英文宣传语 | Transform Anything, Anywhere. |
| 应用标识 | `app.formatferry.formatferry` |
| 项目定位 | 免费、开源、离线优先的一站式文件格式转换工具 |

## 2. 图形构成（不可改动）

官方标志是一个圆角方形徽记，由四层语义叠成：

1. **蓝色→青绿（约 135°）渐变圆角底**：左上一角偏品牌蓝，右下一角偏品牌青绿。
2. **左侧三角前帆**：纸面折起的第一折。
3. **右侧带折角的方形主帆**：折角处露出底色，指代“文件折角”。
4. **底部梯形船身 + 上下两条圆弧双向箭头**：船与“双向格式转换”同时成立。

以上图案、比例、配色、圆角半径（约为边长的 22%）均属品牌资产本体。

## 3. 颜色

| 角色 | 色值 | 用途 |
| --- | --- | --- |
| 品牌蓝（主色） | `#5267FF` | 主按钮、选中态、链接、图表主序列 |
| 品牌青绿（辅色） | `#17C6B1` | 强调、成功态、次级图表、渐变右端 |
| 深夜蓝（深色底） | `#111B31` | 深色主题背景、封面底色、文字 |
| 浅雾白（浅色底） | `#F4F6FA` | 浅色主题背景、卡片分隔 |

渐变实测取自官方图（沿对角线取样 9 段，见 `logo.svg` 的 `ffGradient`）：
`#3931FC → #3733FC → #1F3FF3 → #0554E4 → #0275D6 → #0294CC → #03BAC4 → #02DDC1 → #01E7BF`。

主题强调色的 6 套可选值（`ui/lib/design/tokens.dart`）：ferry（默认，品牌蓝）、teal、iris、amber、coral、graphite。
强调色只影响交互控件的强调色，**不改变 Logo 自身的配色**。

## 4. 用法规范

### 4.1 必须

- 直接使用 `assets/branding/logo.svg` / `assets/logo/mark-*.png` / `assets/icons/**`，等比缩放。
- 保留圆角外部的透明背景；放在深色或浅色底上都直接使用同一枚彩版标志。
- 最小尺寸：界面内 24 px；印刷 8 mm；favicon 16 px 使用专用 `favicon-16.png`（已做小尺寸优化）。
- 留白（clear space）：标志四周至少留出标志宽度的 1/8。

### 4.2 禁止

- 不得重新绘制、替换、简化或“优化”图案（包括把渐变改成纯色）。
- 不得添加文字、水印、描边、投影、发光或任何装饰。
- 不得拉伸、压扁、旋转、倾斜；不得裁掉圆角。
- 不得改配色；单色场景请改用官方单色版 `logo-mono.svg`（白）/ `logo-mono-dark.svg`（深蓝）。
- 不得把 Logo 作为按钮背景或在其上叠加其他图形。
- 主 App 图标内不得放文字（各平台图标已是纯图形）。

## 5. 资源清单与映射

| 资源 | 路径 |
| --- | --- |
| 原始图（唯一样本源） | `assets/branding/logo-original.png` |
| 彩版矢量 | `assets/branding/logo.svg` |
| 深色/浅色背景用彩版 | `assets/branding/logo-dark.svg`、`logo-light.svg`（同一图形，官方渐变底在两种底色上均成立） |
| 单色矢量 | `assets/branding/logo-mono.svg`（白）、`logo-mono-dark.svg`（深蓝） |
| 1024 彩版 PNG | `assets/branding/logo-1024.png` |
| 透明 PNG 多尺寸 | `assets/logo/mark-{1024,512,256,128,64}.png`、`mark-mono-1024.png`、`mark-mono-dark-1024.png` |
| 主应用图标 | `assets/icons/app-icon-1024.png`（圆角透明）、`app-icon-square-1024.png`（不透明方形） |
| Android | `assets/icons/android/`（mipmap 五档 + 自适应前景/背景/单色 432） |
| iOS | `assets/icons/ios/AppIcon.appiconset/`（含 Contents.json） |
| Windows | `assets/icons/windows/formatferry.ico` + 多尺寸 PNG |
| macOS | `assets/icons/macos/formatferry.icns` + `formatferry.iconset/` |
| Linux | `assets/icons/linux/hicolor/{16..512}/apps/formatferry.png` |
| Web / PWA | `assets/icons/web/`（favicon 16/32/ico、apple-touch 180、icon 192/512、maskable 192/512） |
| 系统托盘 | `assets/icons/tray/tray-{16,32,64}.png`（彩）、`tray-light-*`（浅底用深色）、`tray-dark-*`（深底用浅色）、`trayTemplate.png`（macOS 模板） |
| 社交封面 | `assets/branding/social-preview-1280x640.png`、`social-preview-light-1280x640.png` |
| README 横幅 | `assets/branding/readme-banner-1600x420.png` |
| 功能模块图标 | `assets/icons/features/*.svg`（UI 线性图标，与品牌标志无关） |

平台工程内的图标位置由脚本自动分发（`ui/android/.../mipmap-*`、`ui/ios/Runner/Assets.xcassets`、
`ui/macos/Runner/Assets.xcassets`、`ui/windows/runner/resources`、`ui/linux/icons`、`ui/web/icons`、`ui/assets/branding`）。

## 6. 重新生成

```bash
python3 assets/branding/generate_icons.py          # 重新生成 + 分发到各平台工程
python3 assets/branding/generate_icons.py --check  # 只做计算，不落盘（CI 可用）
```

脚本行为：裁到图形本身 → 从原图反推渐变色带与图案 alpha → 按各平台规范缩放/留白/圆角 →
用 potrace 重描出矢量 → 写出资源并分发到 Flutter 与原生工程。**任何一步都不引入新图形。**

## 7. 在界面中的使用

- 启动页：`FormatFerrySplash`（`ui/lib/design/logo.dart`），官方 Logo + 不确定进度条，不显示伪造百分比。
- 侧边导航 / 底部导航：`BrandLockup`（Logo + 字标）或单独 `FormatFerryLogo`。
- 关于页：`FormatFerryLogo(size: 44)` + 版本号 + 宣传语。
- Web 启动页：`ui/web/index.html` 的 `#boot` 引用 `logo.svg`。
- 图标：由 `pubspec.yaml` 的 `assets/branding/` 声明（`ui/assets/branding/` 是打包副本）。
- 更新提示：沿用同一 Logo 与品牌色，不另造图标。

## 8. 语言与文案

- 中文界面优先，英文完整对等；两者都不得改动品牌名的写法（`格舟` / `FormatFerry`，`FormatFerry` 中间不加空格、不写成 `Format Ferry`）。
- 宣传语固定为「格式无界，转换自由。」与「Transform Anything, Anywhere.」，句末标点保留。
