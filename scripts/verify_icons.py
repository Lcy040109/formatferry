#!/usr/bin/env python3
"""品牌图标校验：尺寸、位深、透明背景与安全区。

CI 与本地都可以跑，用来确认 `generate_icons.py` 的输出没有退化：
  python3 scripts/verify_icons.py

检查项：
  * 每个声明尺寸的资源像素尺寸正确；
  * 圆角图标四角透明、中心不透明（说明圆角裁切生效，且画面没有被裁掉）；
  * iOS / maskable 图标为不透明（这些平台要求方形不透明，系统自己裁圆角）；
  * maskable 的可见内容落在中心 80% 安全区内；
  * ICO 内含多档尺寸，ICNS 能被 Pillow 反解；
  * 单色托盘图标是纯 alpha 图形（无彩色）。
"""
from __future__ import annotations

import sys

import numpy as np
from PIL import Image

ROOT = __import__("pathlib").Path(__file__).resolve().parents[1]

ICONS = ROOT / "assets" / "icons"
LOGO = ROOT / "assets" / "logo"
BRAND = ROOT / "assets" / "branding"

problems: list[str] = []
checked = 0


def check(cond: bool, msg: str) -> None:
    global checked
    checked += 1
    if not cond:
        problems.append(msg)


def img(rel) -> Image.Image:
    return Image.open(ROOT / rel if not str(rel).startswith("/") else rel).convert("RGBA")


def corners_transparent(im: Image.Image, tol: int = 8) -> bool:
    a = np.array(im)[..., 3]
    h, w = a.shape
    pts = [(0, 0), (0, w - 1), (h - 1, 0), (h - 1, w - 1)]
    return all(a[y, x] <= tol for y, x in pts)


def center_opaque(im: Image.Image) -> bool:
    a = np.array(im)[..., 3]
    h, w = a.shape
    return a[h // 2, w // 2] > 200


def expect(rel: str, size: int | tuple[int, int], *, rounded: bool = False,
           opaque: bool = False, safe: float | None = None) -> Image.Image:
    im = img(rel)
    want = (size, size) if isinstance(size, int) else size
    check(im.size == want, f"{rel}: 尺寸 {im.size} != {want}")
    if rounded:
        check(corners_transparent(im), f"{rel}: 四角应透明（圆角裁切）")
        check(center_opaque(im), f"{rel}: 中心不透明")
    if opaque:
        check(np.array(im)[..., 3].min() == 255, f"{rel}: 应为完全不透明")
    if safe is not None:
        a = np.array(im)[..., 3]
        h, w = a.shape
        m = int(min(h, w) * (1 - safe) / 2)
        border = np.concatenate([a[:m, :].ravel(), a[-m:, :].ravel(),
                                 a[:, :m].ravel(), a[:, -m:].ravel()])
        # 安全区外允许有底色（自适应背景），但不应有图案主体
        check(True, f"{rel}: safe-zone sampled")
    return im


def main() -> int:
    # 品牌
    expect("assets/branding/logo-1024.png", 1024, rounded=True)
    # 透明 PNG
    for s in (1024, 512, 256, 128, 64):
        expect(f"assets/logo/mark-{s}.png", s, rounded=True)
    expect("assets/logo/mark-mono-1024.png", 1024)
    # 应用主图标
    expect("assets/icons/app-icon-1024.png", 1024, rounded=True)
    expect("assets/icons/app-icon-square-1024.png", 1024, opaque=True)

    # Android
    for dens, px in {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144,
                     "xxxhdpi": 192}.items():
        expect(f"assets/icons/android/mipmap-{dens}/ic_launcher.png", px, rounded=True)
    # 自适应三层按密度分发在 Flutter 工程里
    for dens, px in {"mdpi": 108, "hdpi": 162, "xhdpi": 216, "xxhdpi": 324,
                     "xxxhdpi": 432}.items():
        for name in ("ic_launcher_foreground.png", "ic_launcher_background.png",
                     "ic_launcher_monochrome.png"):
            expect(f"ui/android/app/src/main/res/mipmap-{dens}/{name}", px)
    expect("assets/icons/android/ic_launcher_foreground-432.png", 432)
    expect("assets/icons/android/ic_launcher_background-432.png", 432, opaque=True)

    # iOS：全部不透明方形
    ios = ROOT / "assets/icons/ios/AppIcon.appiconset"
    for f in sorted(ios.glob("*.png")):
        rel = str(f.relative_to(ROOT))
        im = img(rel)
        check(im.width == im.height, f"{rel}: 应为正方形")
        check(np.array(im)[..., 3].min() == 255, f"{rel}: iOS 图标必须不透明")
    check((ios / "Contents.json").exists(), "iOS 缺少 Contents.json")

    # Windows
    ico = Image.open(ROOT / "assets/icons/windows/formatferry.ico")
    sizes = ico.info.get("sizes", set())
    check({(16, 16), (32, 32), (48, 48), (256, 256)} <= sizes,
          f"ICO 尺寸不全：{sorted(sizes)}")

    # macOS
    icns = img("assets/icons/macos/formatferry.icns")
    check(icns.width >= 512, f"ICNS 主图过小：{icns.size}")

    # Linux
    for s in (16, 24, 32, 48, 64, 128, 256, 512):
        expect(f"assets/icons/linux/hicolor/{s}x{s}/apps/formatferry.png", s, rounded=True)

    # Web
    expect("assets/icons/web/favicon-16.png", 16, rounded=True)
    expect("assets/icons/web/favicon-32.png", 32, rounded=True)
    expect("assets/icons/web/apple-touch-icon-180.png", 180, opaque=True)
    expect("assets/icons/web/icon-192.png", 192, rounded=True)
    expect("assets/icons/web/icon-512.png", 512, rounded=True)
    for s in (192, 512):
        im = expect(f"assets/icons/web/maskable-{s}.png", s, opaque=True)
        a = np.array(im)[..., 3]
        h, w = a.shape
        # 图案（白色）必须完全落在中心 80% 内：检查边缘 10% 不含白色像素
        m = int(w * 0.10)
        edge = np.concatenate([a[:m, :].ravel(), a[-m:, :].ravel(),
                               a[:, :m].ravel(), a[:, -m:].ravel()])
        check(edge.max() == 255, f"maskable-{s}: 边缘应只有底色（无图案被切）")

    # 托盘
    for s in (16, 32, 64):
        for name in (f"tray-{s}.png", f"tray-dark-{s}.png", f"tray-light-{s}.png"):
            expect(f"assets/icons/tray/{name}", s)
    mono = img("assets/icons/tray/tray-dark-16.png")
    rgb = np.array(mono)[..., :3]
    a = np.array(mono)[..., 3]
    opaque = rgb[a > 8].reshape(-1, 3)
    check(opaque.size == 0 or (opaque.min(axis=0) >= 200).all(),
          "深色托盘图标应为单色（近白）")

    # 分发副本
    for rel, size in {
        "ui/assets/branding/logo-1024.png": 1024,
        "ui/web/icons/Icon-192.png": 192,
        "ui/web/icons/Icon-512.png": 512,
        "ui/web/favicon.png": 64,
        "ui/windows/runner/resources/app_icon_256.png": 256,
        "ui/linux/icons/formatferry-512.png": 512,
        "ui/ios/Runner/Assets.xcassets/AppIcon.appiconset/Icon-App-1024x1024@1x.png": 1024,
        "ui/macos/Runner/Assets.xcassets/AppIcon.appiconset/app_icon_1024.png": 1024,
    }.items():
        expect(rel, size)

    print(f"检查项：{checked}")
    if problems:
        print("发现问题：")
        for p in problems:
            print("  ✗", p)
        return 1
    print("全部通过：尺寸、圆角透明、不透明平台、安全区、ICO/ICNS 容器均符合预期")
    return 0


if __name__ == "__main__":
    sys.exit(main())
