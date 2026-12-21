<p align="center">
  <img src="assets/branding/readme-banner-1600x420.png" alt="FormatFerry — Transform Anything, Anywhere" width="100%">
</p>

<h1 align="center">FormatFerry</h1>

<p align="center">
  <b>Transform Anything, Anywhere.</b><br>
  <sub>格舟 · 格式无界，转换自由。</sub>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: LicenseRef-MIT-No-Claude" src="https://img.shields.io/badge/license-LicenseRef--MIT--No--Claude-5267FF"></a>
  <img alt="Rust" src="https://img.shields.io/badge/core-Rust-111B31">
  <img alt="Flutter" src="https://img.shields.io/badge/ui-Flutter%20%2B%20Dart-17C6B1">
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-7-5267FF">
  <img alt="No telemetry" src="https://img.shields.io/badge/tracking-none-17C6B1">
</p>

**FormatFerry is a free, open-source, offline-first file conversion suite for every platform.**
Documents, PDFs, audio, video, images, ebooks and archives — one pipeline. No account, no ads,
no tracking, and by default your files never leave your device.

- UI: Flutter + Dart — one design system across Android / iOS / Windows / macOS / Linux / Web-PWA
- Core: Rust — engine contract, capability matrix, task queue, security guards, HTTP server, C ABI
- Engines: FFmpeg, LibreOffice, Pandoc, poppler/PDFium family, ImageMagick, Tesseract, zip/tar/7z
- Storage: local SQLite for job history; outputs are written only where you point them

Chinese documentation: [`README.md`](README.md) · Capability matrix: [`docs/capabilities.md`](docs/capabilities.md)
· Test report: [`docs/test-report.md`](docs/test-report.md)

---

## Three conversion modes

| Mode | Who does the work | Where files go |
|---|---|---|
| **Local offline** (default) | Rust engine on your device, called from Flutter over a C ABI | Nowhere — no network at all |
| **LAN** | A desktop/NAS running `formatferry-server` | Only to the server address you enter |
| **Self-hosted** | Your own Docker deployment | Only to your own server |

Nothing is ever uploaded to a third party without your explicit action. The web build calls its own backend by default (same origin): with a public deployment, visitors convert right after opening the link. A pure static host has no backend process and cannot perform conversion.

## Quick start

```bash
# CLI
cargo build --release -p formatferry-cli
./target/release/formatferry probe     # engines + capability matrix on this machine
./target/release/formatferry ops       # every operation, including unavailable ones and why
./target/release/formatferry convert --op image.convert --in photo.png --out ./out --param format=webp

# Desktop / mobile / web UI
cd ui && flutter pub get
cargo build --release -p formatferry-ffi
flutter run -d linux      # or windows / macos / chrome / android device

# Self-hosted: build the web PWA first, then the Docker image bundles it same-origin
bash scripts/build-web-pwa.sh
docker compose -f docker/compose.yaml up -d --build
```

## Honest status

The capability matrix is generated from what is actually installed and actually tested:

- **47 real-file conversion cases pass** on Linux x86_64 (`docs/test-report.md`)
- 18 Rust unit tests, C-ABI smoke tests, Flutter widget tests, 7 HTTP API smoke checks
- Unavailable operations are **listed with a reason** in `formatferry ops` and greyed out in the UI —
  they are never faked, and progress is always reported by the engine, never simulated
- PDF→Word currently produces a **page-image DOCX** (layout preserved, text not editable); the limit is
  stated in the UI and in `docs/capabilities.md`

## Platforms

| Platform | Build status in this repo |
|---|---|
| Linux x86_64 | built and run (`dist/`) |
| Web / PWA | `flutter build web` verified; needs a backend for conversion; the Docker image bundles frontend + backend same-origin |
| Windows / macOS / Android / iOS | project + native-library loading code complete, built by GitHub Actions on the matching runners |

Installers for the closed platforms require their SDKs and signing material; the repository ships the
projects, scripts and CI workflows, and CI produces the artifacts where runners exist.

## Security

Magic-number validation, extension mismatch rejection, path-traversal and zip-bomb guards, per-job
subprocess isolation with timeouts and real cancellation, and a hard rule that user files are never
overwritten or deleted. See [`docs/security.md`](docs/security.md) and [`SECURITY.md`](SECURITY.md).

## License

Released under the custom permissive license **[LicenseRef-MIT-No-Claude](LICENSE)** (Chinese mirror:
[`LICENSE.zh-CN.md`](LICENSE.zh-CN.md)). The MIT-style free grant applies to everyone except the
Restricted Party: no license is granted to Anthropic, PBC and its parent/subsidiary/affiliate entities,
officers, directors, employees, agents, contractors, representatives, or any third party acting on their
behalf; nor to Claude, Claude Code, the Anthropic API, and every other Anthropic product, model, or
service, or their automated agents, crawlers, scrapers, data-collection systems, training/fine-tuning/
evaluation/benchmarking pipelines, or RAG systems. Restricted Parties may not, directly or indirectly,
copy, use, modify, distribute, scrape, index, mirror, cache, store, or use the Software for training,
fine-tuning, evaluation, benchmarking, inference, or RAG, and may not circumvent these limits through a
third-party service, agent, proxy, mirror, repository, dataset, or intermediary. No other restriction
is imposed on any other individual, organization, company, AI service, or downstream recipient.

This is a **custom license**, not the standard MIT license and not OSI-approved; do not describe the
project as MIT or OSI-approved. Third-party notices: [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md),
[`docs/licenses-rust.md`](docs/licenses-rust.md), [`docs/licenses-dart.md`](docs/licenses-dart.md).

External engines (FFmpeg, LibreOffice, Ghostscript, Tesseract) are invoked as **separate processes** and
are not linked into this binary; if you bundle them in an installer you must comply with their own
licenses (LGPL/GPL, MPL-2.0, AGPL-3.0, Apache-2.0 respectively).

The name "FormatFerry / 格舟" has **not** been formally trademark-searched; do your own clearance before
commercial use or app-store distribution.
