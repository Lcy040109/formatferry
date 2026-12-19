# 格舟 FormatFerry · 自包含网页包（本地回退包）

这是混合方案 Phase 1 的交付物：**内置后端 + 网页静态产物 + 启动脚本**，
解压后在本机起一个只监听回环地址的后端，浏览器打开即用，**不连接任何远程服务器**。

## 目录结构

```
formatferry-web-selfhost/
├─ bin/
│  ├─ formatferry-server        # Linux / macOS 后端程序
│  └─ formatferry-server.exe    # Windows 后端程序（仅 Windows 包内含）
├─ pwa/                         # 网页静态产物（首页、脚本、图标、PWA 清单）
├─ data/                        # 运行时历史 / 临时数据（首次启动自动创建）
├─ start.sh                     # Linux / macOS 启动脚本
├─ start.cmd                    # Windows 启动脚本
└─ README.md
```

## 启动方式

- **Linux / macOS**：在解压目录运行 `./start.sh`，脚本会启动后端并尝试打开浏览器。
- **Windows**：双击 `start.cmd`，或在命令行运行；后端启动后自动打开浏览器。

默认地址：`http://127.0.0.1:8787/`。关闭启动脚本窗口 / 按 `Ctrl+C` 即停止后端。

## 环境变量（可选）

| 变量 | 默认 | 说明 |
|---|---|---|
| `FORMATFERRY_BIND` | `127.0.0.1:8787` | 监听地址。只允许本机访问用回环；开放局域网需显式设 `0.0.0.0:8787` |
| `FORMATFERRY_DATA` | `./data` | 历史记录与临时文件目录 |
| `FORMATFERRY_TOKEN` | 空 | 设置后所有 `/api/*` 请求需带 `Authorization: Bearer <token>` |

## 能力边界（如实说明）

后端仍然会调用操作系统上的外部命令行工具（FFmpeg、LibreOffice、pandoc、
ImageMagick、Tesseract、Ghostscript、poppler、7z/unar 等）。

- 在未安装对应工具的机器上，相关操作会在界面能力矩阵里如实标注「工具缺失」，
  **不会报错冒充成功，也不会静默降级**。
- 不依赖外部 CLI 的纯 Rust 操作（ZIP/TAR 归档、部分 PDF 结构操作）可直接运行。
- 完整转换能力：在本机安装对应工具，或改用局域网 / Docker 自托管后端。

浏览器内离线完成的 WASM 引擎子集属于 Phase 2 规划，尚未落地；
详见仓库 `docs/web-standalone.md`。
