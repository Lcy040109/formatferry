# 各平台构建说明

Flutter 端代码是同一份，差异只有三件事：**原生库怎么编**、**打包时放哪**、**系统权限怎么写**。
下面给出每个平台的实际命令。

状态说明（不夸大）：
- **Linux x86_64 / Web-PWA**：已在本机真实构建并运行（截图见 `docs/screenshots/`）。
- **Windows / macOS / Android / iOS / Docker**：工程、原生库加载、权限声明与构建脚本齐备，
  由 `.github/workflows/ci.yml` 在对应 GitHub Actions runner（windows-latest / macos-14 / ubuntu + Android SDK）上构建；
  需要在 Apple/微软账号下签名的正式包，仍要你自己提供证书。

---

## Linux（已验证）

依赖（Ubuntu/Debian）：

```bash
sudo apt-get install -y clang cmake ninja-build pkg-config libgtk-3-dev \
  ffmpeg imagemagick ghostscript poppler-utils pandoc tesseract-ocr p7zip-full unar
```

构建：

```bash
cargo build --release -p formatferry-ffi        # target/release/libformatferry.so
cd ui && flutter build linux --release        # build/linux/x64/release/bundle
cp ../target/release/libformatferry.so build/linux/x64/release/bundle/lib/
```

运行：`./build/linux/x64/release/bundle/formatferry`。
应用启动时按 `$FORMATFERRY_LIB` → 可执行文件目录 → `lib/` → `../lib/` → 仓库 `target/` 的顺序查找原生库。

打包：`scripts/package.sh linux` 会生成 `dist/formatferry-0.1.1-linux-x86_64.tar.gz`。

---

## Windows（需 Windows 构建机）

1. 安装 Visual Studio 2022（Desktop development with C++）、Rust `x86_64-pc-windows-msvc`、Flutter。
2. 编译原生库：

```powershell
cargo build --release -p formatferry-ffi --target x86_64-pc-windows-msvc
# 产物 target\x86_64-pc-windows-msvc\release\formatferry.dll
```

3. 构建并打包：

```powershell
cd ui
flutter build windows --release
copy ..\target\x86_64-pc-windows-msvc\release\formatferry.dll build\windows\x64\runner\Release\
```

4. 外部工具：建议随包分发 FFmpeg（`ffmpeg.exe` + `ffprobe.exe`），其余（LibreOffice、Tesseract、7-Zip）
   通过官方安装包安装，`util::find_tool` 会搜索开始菜单常见安装路径与 `FORMATFERRY_TOOLS_DIR`。
5. 安装包：`scripts/package.ps1` 使用 Inno Setup 生成 `.exe`（脚本已提供，需本机装 Inno Setup 6）。

> 说明：普通用户目录下的程序清单不需要管理员权限；若要写 `Program Files`，安装器会请求提权。

---

## macOS（需 macOS 构建机）

```bash
cargo build --release -p formatferry-ffi --target aarch64-apple-darwin
cd ui && flutter build macos --release
cp ../target/aarch64-apple-darwin/release/libformatferry.dylib \
   build/macos/Build/Products/Release/formatferry.app/Contents/Frameworks/
```

- 需要对 `.app` 与内嵌 dylib 一起签名：`codesign --deep --force --options runtime --sign "Developer ID" ...`
- 公证：`xcrun notarytool submit ... --wait`，然后 `xcrun stapler staple`。
- App Sandbox 下若要读用户任意目录，需要在 `*.entitlements` 打开 `com.apple.security.files.user-selected.read-write`；
  当前工程使用文件选择器授权模型（用户选中的文件与目录可读写）。
- 外部工具推荐 Homebrew 安装：`brew install ffmpeg imagemagick ghostscript poppler pandoc tesseract tesseract-lang p7zip`；
  LibreOffice 用官方 dmg。`find_tool` 会搜索 `/opt/homebrew/bin`、`/usr/local/bin` 与 `/Applications/LibreOffice.app/Contents/MacOS`。

---

## Android（需 Android SDK/NDK）

1. 安装 NDK 与 Rust 目标：

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk
cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -o ui/android/app/src/main/jniLibs build --release -p formatferry-ffi
```

2. `flutter build apk --release`（`ui/android/app/src/main/jniLibs/<abi>/libformatferry.so` 会被自动打包）。

3. **官方产物（推荐普通用户）**：不用自己编译。`release.yml` 的 `android` job 会在每个版本 tag 上
   编出通用 APK 与 AAB，直接挂到 GitHub Release 资产里：

   - `formatferry-android-universal-<版本>.apk`：含 arm64-v8a / armeabi-v7a / x86_64 三套原生库，
     一个包适配所有机型，下载后允许「安装未知来源应用」即可安装。
   - `formatferry-android-<版本>.aab`：Google Play 上架格式。

   签名现状：release 构建会**优先读正式签名**，读不到密钥时才回退 debug keystore（Flutter 模板默认行为），
   回退状态下**可安装、不可上架**。

   本地正式签名：在 `ui/android/` 放 `android-signing.properties`（已在 `.gitignore`，不入库），内容：

   ```properties
   FF_KEYSTORE_FILE=release.keystore
   FF_STORE_PASSWORD=<store 密码>
   FF_KEY_ALIAS=<别名>
   FF_KEY_PASSWORD=<key 密码，留空则与 store 密码相同>
   ```

   生成 keystore：运行 `scripts/gen-android-keystore.sh`（或用 JDK 自带 `keytool -genkeypair ...`）。

   CI 正式签名：在仓库 Secrets 配置 `FF_KEYSTORE_BASE64`（keystore 的 base64）、
   `FF_STORE_PASSWORD`、`FF_KEY_ALIAS`、`FF_KEY_PASSWORD`；`ci.yml` / `release.yml` 的 android job
   检测到 `FF_KEYSTORE_BASE64` 非空时解码还原 keystore 并注入 release 签名，缺 Secret 时保持 debug 签名。

移动端引擎的现实问题：FFmpeg 可以在 Android 上跑；**LibreOffice 没有官方 Android 版**，
因此 `doc.office_to_pdf` 在移动端会显示 `platform_unsupported`（这是如实的能力矩阵，而不是假装可用）。
PDF（lopdf/poppler）、图片（ImageMagick 需按 NDK 交叉编译，或用系统 `libjpeg`/`libpng` 方案）、
音视频（ffmpeg-kit 或自编 ffmpeg）是移动端的主力能力。

3. 权限（已写入 `android/app/src/main/AndroidManifest.xml`）：`INTERNET` + `ACCESS_NETWORK_STATE`（仅局域网模式需要）、
   `ACCESS_WIFI_STATE` + `CHANGE_WIFI_MULTICAST_STATE`（mDNS 发现服务）、`CAMERA`（拍文档）、
   `POST_NOTIFICATIONS`（Android 13+ 转换完成通知）。
   读写用户文件走系统文件选择器（SAF），因此**不申请** `READ_EXTERNAL_STORAGE` / `READ_MEDIA_*` 这类宽泛存储权限。
4. 系统分享接收：已在 `AndroidManifest.xml` 注册 `ACTION_SEND` / `ACTION_SEND_MULTIPLE`（`*/*`）的 intent-filter。

---

## iOS（需 macOS + Xcode + 签名）

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
bash scripts/ios_link_engine.sh    # 编静态库 + 生成 ui/ios/Engine.xcconfig
cd ui && flutter build ios --release --no-codesign   # 先确认能编通
```

`scripts/ios_link_engine.sh` 会生成 `ui/ios/engine/libformatferry-ios-arm64.a` 与 `libformatferry-ios-simulator.a`，
并写出 `ui/ios/Engine.xcconfig`；在 Xcode 里把 Runner target 的配置指向该 xcconfig，静态库就会链进 App。

- iOS 禁止动态加载未签名 dylib，必须用**静态库**并把 `ff_*` 符号链进 Runner；
  `LocalEngine` 在 iOS 上用 `DynamicLibrary.process()` 查找（代码已处理）。
- 文档扫描：`image_picker` 调系统相机；若要真正的边缘检测扫描，需要接 VisionKit（未实现，界面用相机拍照替代）。
- 后台转换：iOS 后台执行时间有限，长任务建议走“局域网服务器”模式。

---

## Web / PWA（已验证）

```bash
cd ui && flutter build web --release     # build/web
```

- 已包含 `manifest.json`、maskable 图标、离线首屏、安装提示所需的 meta。
- 浏览器不能跑本地引擎，页面会引导到“局域网 / 自托管”。设置里填 `http://<host>:8787` 与 token。
- 用服务端同源托管最省事（`FORMATFERRY_PWA_DIR` 指向 `build/web`），也可放到任意静态托管 + CORS（服务端已开）。
- 自包含回退包由 `scripts/package-selfhost.sh` 组装：`bin/formatferry-server(.exe)` + `pwa/` + `start.sh`/`start.cmd`，
  默认监听 `127.0.0.1:8787`，不连远程；详见 `packaging/web-selfhost/README.md` 与 `docs/web-standalone.md`。

---

## Docker（CI 中构建 + 冒烟，本开发机无 daemon）

`docker/Dockerfile` 两段式：Rust builder + Debian runtime，`docker/compose.yaml` 带健康检查与 token。
本开发机没有 Docker daemon，所以镜像**在本机没有构建过**；CI 的 `docker` job 会真正构建镜像并用
`/api/health` + `/api/capabilities` 做冒烟，发布时由 `release.yml` 推送到 GHCR（linux/amd64 + linux/arm64）。Dockerfile 的依赖列表与本地 Ubuntu
实测环境一致（ffmpeg / imagemagick / ghostscript / poppler / pandoc / tesseract / p7zip / unar / LibreOffice），
首次构建请预留 ~2 GB 磁盘与较长拉取时间。若不需要 Office，可用 `--build-arg WITH_OFFICE=false` 显著瘦身。
