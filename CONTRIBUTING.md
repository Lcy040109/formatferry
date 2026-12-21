# 贡献指南 · Contributing to FormatFerry

感谢你愿意让格舟变得更好。本项目遵循自定义许可证 [LicenseRef-MIT-No-Claude](LICENSE)，贡献即表示你同意以同一许可证发布你的代码。

## 开始之前

1. 先读 [`docs/architecture.md`](docs/architecture.md)，理解"引擎是插件"这条硬约束。
2. 搜一下已有 [Issues](../../issues) 与 [`ROADMAP.md`](ROADMAP.md)，避免重复劳动。
3. 讨论先行：新增引擎、改动能力矩阵语义、改动许可证，请先开 Issue 说明动机。

## 开发环境

```bash
# Rust（1.80+）
cargo build --workspace
cargo test --workspace

# Flutter（3.24+）
cd ui && flutter pub get && flutter analyze && flutter test

# 真实转换回归（需要 ffmpeg / libreoffice / imagemagick / tesseract 等）
bash scripts/make_fixtures.sh .fixtures
bash scripts/real_tests.sh
```

不想装这些外部程序也能开发界面与核心层，`formatferry probe` 会列出本机缺哪几个引擎。

## 代码规范

- **不允许空函数、假进度、假结果。** 做不到就实现 `planned()` 并在 UI 上写明原因。
- 新增能力 = 在 `crates/engines` 实现 `Engine` trait 并注册；不要在 CLI/HTTP/UI 里另写支持列表。
- 所有外部进程调用走 `util::run_capture`（带超时、取消、输出上限），不要直接 `Command::new`。
- 输出路径必须经 `ensure_within` 校验；不得覆盖或删除用户输入。
- Dart 侧不写死能力清单，一律读后端回报的能力矩阵。
- 提交前跑 `cargo fmt`、`cargo clippy -- -D warnings`、`flutter analyze`。

## 提交信息

Conventional Commits：`feat(engines): add heic encode via libheif`、`fix(guard): reject nested zip bombs`、
`docs(readme): clarify license scope`。

## Pull Request

- 一个 PR 只做一件事，说明**改了什么、怎么验证的、有什么限制**。
- 涉及转换行为的改动，必须附上真实文件测试证据（`docs/test-report.md` 的更新或 CI 日志）。
- CI 全绿才合并；`main` 由 PR 合并进入，不直接 push。

## 报告问题

- 功能异常 / 转换结果不对：用 Bug 模板，附**输入文件特征（格式、大小、是否加密）**与完整错误日志，不要上传含隐私的文件。
- 安全漏洞：**不要开公开 Issue**，见 [`SECURITY.md`](SECURITY.md)。
