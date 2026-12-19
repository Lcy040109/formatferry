# FormatFerry — 常用开发命令
SHELL := /bin/bash
CARGO_HOME ?= $(CURDIR)/../.tools/cargo
export CARGO_HOME
export RUSTUP_HOME ?= $(CURDIR)/../.tools/rustup

.PHONY: help build release test real-test ffi api web linux windows macos android ios branding docs licenses audit package clean

help:
	@echo "make build      调试构建全部 Rust crate"
	@echo "make release    release 构建（LTO/strip）"
	@echo "make test       Rust 单元测试"
	@echo "make real-test  真实文件转换回归（44 用例）"
	@echo "make ffi        Dart/FFI 冒烟"
	@echo "make api        HTTP 接口冒烟"
	@echo "make web        Flutter Web/PWA 构建"
	@echo "make linux      Flutter Linux 桌面构建"
	@echo "make docs       重新生成能力矩阵与许可证清单"
	@echo "make branding   重新生成 Logo / 图标 / 社交封面"
	@echo "make licenses   重新生成依赖许可证清单"
	@echo "make audit      cargo clippy -D warnings + 许可证清单一致性"
	@echo "make package    Linux + Web 打包到 dist/"

build:
	cargo build --workspace

release:
	cargo build --release -p formatferry-ffi -p formatferry-cli -p formatferry-server

test:
	cargo test --workspace

real-test: build
	bash scripts/make_fixtures.sh
	bash scripts/real_tests.sh

ffi: build
	python3 scripts/ffi_smoke.py

api: build
	bash scripts/api_smoke.sh

web:
	cd ui && flutter build web --release

linux: release
	cd ui && flutter build linux --release
	cp target/release/libformatferry.so ui/build/linux/x64/release/bundle/lib/

fmt:
	cargo fmt --all
	cd ui && dart format lib test

clippy:
	cargo clippy --workspace -- -D warnings

docs:
	bash scripts/gen_docs.sh

package-linux:
	bash scripts/package.sh linux

package-web:
	bash scripts/package.sh web

branding:
	python3 assets/branding/generate_icons.py
	python3 scripts/verify_icons.py

licenses:
	python3 scripts/gen_licenses.py

audit: clippy licenses
	python3 scripts/gen_licenses.py --check

clean:
	cargo clean
	cd ui && flutter clean
