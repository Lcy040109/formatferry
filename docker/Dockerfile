# syntax=docker/dockerfile:1.7
#
# FormatFerry 自托管镜像。
# 两段式构建：Rust 侧编译 server + CLI，运行镜像只装转换引擎所需的系统工具。
#
# 构建：
#   docker build -t formatferry:0.1.0 .
#   docker build --build-arg WITH_OFFICE=false -t formatferry:slim .   # 去掉 LibreOffice，体积小很多
#
# 运行：
#   docker run -p 8787:8787 -v formatferry-data:/data -e FORMATFERRY_TOKEN=change-me formatferry:0.1.0

# 1.90+ 才能解析 time 0.3.55 的 Cargo.toml（manifest 里用到了较新的 cargo 语法），
# 也是 rusqlite 0.41 / libsqlite3-sys 0.39 要求的最低版本。
ARG RUST_IMAGE=rust:1.90-bookworm
FROM ${RUST_IMAGE} AS builder

WORKDIR /src
COPY Cargo.toml ./
COPY crates ./crates
COPY ui/pubspec.yaml ./ui/pubspec.yaml
# 只编译服务端与 CLI（Flutter 端在 CI 里单独构建，产物由 COPY 进来）
RUN cargo build --release -p formatferry-server -p formatferry-cli \
    && strip target/release/formatferry-server target/release/formatferry || true

FROM debian:bookworm-slim AS runtime

ARG WITH_OFFICE=true
ENV DEBIAN_FRONTEND=noninteractive \
    FORMATFERRY_BIND=0.0.0.0:8787 \
    FORMATFERRY_DATA=/data \
    FORMATFERRY_PWA_DIR=/app/pwa \
    LANG=C.UTF-8

RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates tini \
      ffmpeg \
      imagemagick \
      ghostscript \
      poppler-utils \
      pandoc \
      tesseract-ocr tesseract-ocr-eng tesseract-ocr-chi-sim \
      p7zip-full \
      unar \
      fonts-dejavu-core fonts-noto-cjk \
      libgomp1 \
    && rm -rf /var/lib/apt/lists/*

# LibreOffice 体积很大，允许通过 build-arg 关掉；关掉后 office_to_pdf 会如实报 missing tool。
RUN if [ "$WITH_OFFICE" = "true" ]; then \
      apt-get update && apt-get install -y --no-install-recommends \
        libreoffice-writer libreoffice-calc libreoffice-impress \
      && rm -rf /var/lib/apt/lists/* ; \
    fi

# ImageMagick 默认禁止写 PDF（安全策略），这里只放开 PDF 写出，其余策略保持收紧。
RUN if [ -f /etc/ImageMagick-6/policy.xml ]; then \
      sed -i 's#<policy domain="coder" rights="none" pattern="PDF" />#<policy domain="coder" rights="read|write" pattern="PDF" />#' /etc/ImageMagick-6/policy.xml || true; \
    fi

WORKDIR /app
COPY --from=builder /src/target/release/formatferry-server /usr/local/bin/formatferry-server
COPY --from=builder /src/target/release/formatferry /usr/local/bin/formatferry
# PWA 产物：CI 里 `flutter build web` 后把 build/web 复制到 docker/pwa
COPY docker/pwa /app/pwa

RUN useradd --system --uid 10001 --create-home formatferry \
    && mkdir -p /data/inbox /data/outbox \
    && chown -R formatferry:formatferry /data /app

USER formatferry
EXPOSE 8787
VOLUME ["/data"]
# 自检：CLI 探测本机引擎，能跑说明二进制与依赖都正常。
HEALTHCHECK --interval=30s --timeout=10s --start-period=20s \
  CMD formatferry probe >/dev/null 2>&1 || exit 1

ENTRYPOINT ["/usr/bin/tini", "--", "formatferry-server"]
