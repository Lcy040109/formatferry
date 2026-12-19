#!/usr/bin/env python3
"""FormatFerry / 格舟 全平台图标生成器（官方 Logo 版）。

唯一视觉源：assets/branding/logo-original.png（用户提供的正式品牌 Logo）。
本脚本不做任何再设计，只做「同一张官方图」在各平台规范下的裁切、缩放与分层：

  * 保留原始图案、帆船、文件折角与双向转换箭头，保留蓝→青绿渐变。
  * 保留圆角外部透明背景（rounded 变体）。iOS / maskable 这类要求不透明的平台，
    用从原图反推出来的同一套渐变铺满画布，图案本身不变。
  * 不添加文字、水印、阴影或装饰。
  * 不拉伸：所有输出都是等比缩放 + 居中裁切/留白。

产出：
  assets/branding/         logo.svg（矢量重绘）、logo-dark.svg、logo-light.svg、
                           logo-original.png、logo-1024.png、社交封面、README 横幅
  assets/logo/             多尺寸透明 PNG
  assets/icons/android/    mipmap 五档 + 自适应前景/背景/单色（432）
  assets/icons/ios/        AppIcon.appiconset + Contents.json
  assets/icons/windows/    formatferry.ico + 多尺寸 PNG
  assets/icons/macos/      formatferry.icns + iconset
  assets/icons/linux/      16..512 PNG（hicolor 结构）
  assets/icons/web/        favicon / apple-touch / PWA / maskable
  assets/icons/tray/       浅色、深色、模板（单色）托盘图标

用法：
  python3 assets/branding/generate_icons.py           # 生成全部资源
  python3 assets/branding/generate_icons.py --check   # 只校验，不写文件
"""
from __future__ import annotations

import json
import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = pathlib.Path(__file__).resolve().parents[2]
BRAND = ROOT / "assets" / "branding"
LOGO = ROOT / "assets" / "logo"
ICONS = ROOT / "assets" / "icons"

SRC = BRAND / "logo-original.png"

FERRY = (0x52, 0x67, 0xFF)
TEAL = (0x17, 0xC6, 0xB1)
MIDNIGHT = (0x11, 0x1B, 0x31)
PAPER = (0xF4, 0xF6, 0xFA)

RADIUS_RATIO = 0.22   # 与原图圆角实测一致（约 245/1116）
WORK = 2048           # 内部工作分辨率，保证小尺寸下采样干净

CHECK_ONLY = "--check" in sys.argv


# ----------------------------------------------------------------- 读原图
def load_source() -> tuple[Image.Image, np.ndarray]:
    """裁到图形本身（去掉四周空白），返回正方形 RGBA 图与对应数组。

    后续的图案层与渐变都基于这个正方形建立坐标系，保证与原图逐像素对齐。
    """
    raw = Image.open(SRC).convert("RGBA")
    arr = np.array(raw)
    ys, xs = np.where(arr[..., 3] > 8)
    x0, x1, y0, y1 = xs.min(), xs.max(), ys.min(), ys.max()
    side = max(x1 - x0 + 1, y1 - y0 + 1)
    cx, cy = (x0 + x1) // 2, (y0 + y1) // 2
    left = max(0, cx - side // 2)
    top = max(0, cy - side // 2)
    square = raw.crop((left, top, left + side, top + side))
    if square.size != (side, side):  # 边缘被画布裁到时补透明
        canvas = Image.new("RGBA", (side, side), (0, 0, 0, 0))
        canvas.alpha_composite(square, (0, 0))
        square = canvas
    return square, np.array(square)


def build_gradient_lut(arr: np.ndarray) -> list[tuple[int, int, int]]:
    """从正方形的彩色背景像素里，按对角线位置分箱统计出渐变色带（64 段）。

    好处：不需要猜渐变端点或方向，直接沿用官方图的实际配色。
    """
    h, w = arr.shape[:2]
    a = arr.astype(np.float32)
    alpha, rgb = a[..., 3], a[..., :3]
    sel = (alpha > 250) & (rgb.min(axis=2) < 150)  # 彩色底，排除白色图案
    Y, X = np.nonzero(sel)
    t = ((X / (w - 1)) + (Y / (h - 1))) / 2.0
    bins = 64
    idx = np.clip((t * (bins - 1)).round().astype(int), 0, bins - 1)
    lut = np.zeros((bins, 3), dtype=np.float32)
    known = np.zeros(bins, dtype=bool)
    for b in range(bins):
        m = idx == b
        if m.any():
            lut[b] = rgb[sel][m].mean(axis=0)
            known[b] = True
    for b in range(bins):
        if not known[b]:
            lo = next((i for i in range(b, -1, -1) if known[i]), None)
            hi = next((i for i in range(b, bins) if known[i]), None)
            if lo is None:
                lut[b] = lut[hi]
            elif hi is None:
                lut[b] = lut[lo]
            else:
                ww = (b - lo) / (hi - lo)
                lut[b] = lut[lo] * (1 - ww) + lut[hi] * ww
    k = np.array([1, 2, 1], dtype=np.float32) / 4.0
    pad = np.vstack([lut[:1], lut, lut[-1:]])
    lut = np.stack([np.convolve(pad[:, c], k, mode="valid") for c in range(3)], axis=1)
    return [tuple(int(round(v)) for v in row) for row in lut]


def make_background(lut: list[tuple[int, int, int]], size: int) -> Image.Image:
    """按对角线渐变填满正方形画布（不透明）。"""
    t = (np.add.outer(np.arange(size) / (size - 1), np.arange(size) / (size - 1))) / 2.0
    pos = t * (len(lut) - 1)
    lo = np.floor(pos).astype(int)
    hi = np.clip(lo + 1, 0, len(lut) - 1)
    w = (pos - lo)[..., None]
    colors = np.array(lut, dtype=np.float32)
    out = colors[lo] * (1 - w) + colors[hi] * w
    return Image.fromarray(out.round().clip(0, 255).astype(np.uint8), "RGB").convert("RGBA")


def make_glyph_mask(arr: np.ndarray) -> Image.Image:
    """提取白色图案的 alpha（0..255），坐标系与原图正方形完全一致。"""
    a = arr.astype(np.float32)
    alpha = a[..., 3] / 255.0
    mn = a[..., :3].min(axis=2)
    # 原图图案是纯白；底色蓝/青绿的通道最小值都远低于 150
    w = np.clip((mn - 96.0) / (255.0 - 96.0), 0.0, 1.0)
    mask = (w * alpha * 255.0).round().clip(0, 255).astype(np.uint8)
    return Image.fromarray(mask, "L").resize((WORK, WORK), Image.LANCZOS)


# ----------------------------------------------------------------- 合成
class Mark:
    """官方 Logo 的运行时模型：渐变底 + 图案层。"""

    def __init__(self) -> None:
        square, arr = load_source()
        self.lut = build_gradient_lut(arr)
        self.glyph = make_glyph_mask(arr)
        self.rounded_src = square  # 原图本身（含圆角与透明），用做像素级对照

    def glyph_layer(self, size: int, color=(255, 255, 255)) -> Image.Image:
        m = self.glyph.resize((size, size), Image.LANCZOS)
        layer = Image.new("RGBA", (size, size), color + (0,))
        layer.putalpha(m)
        return layer

    def square(self, size: int) -> Image.Image:
        """铺满画布、不透明：iOS AppIcon、maskable、apple-touch-icon。"""
        img = make_background(self.lut, size)
        img.alpha_composite(self.glyph_layer(size))
        return img

    def rounded(self, size: int, radius_ratio: float = RADIUS_RATIO) -> Image.Image:
        """圆角 + 圆角外部透明：桌面、Web favicon、托盘彩色版。"""
        img = self.square(size)
        mask = Image.new("L", (size, size), 0)
        ImageDraw.Draw(mask).rounded_rectangle(
            [0, 0, size - 1, size - 1], radius=int(size * radius_ratio), fill=255)
        img.putalpha(mask)
        return img

    def maskable(self, size: int, inset: float = 0.10) -> Image.Image:
        """Maskable 图标：底色铺满画布（必须不透明），图案缩进安全区。"""
        img = make_background(self.lut, size)
        inner = max(1, int(round(size * (1 - 2 * inset))))
        glyph = self.glyph_layer(inner).resize((inner, inner), Image.LANCZOS)
        off = (size - inner) // 2
        img.alpha_composite(glyph, (off, off))
        return img

    def mono(self, size: int, color=(255, 255, 255)) -> Image.Image:
        """单色图案（自适应图标单色层 / macOS 模板 / 深色托盘）。"""
        return self.glyph_layer(size, color)


def pad(icon: Image.Image, size: int, ratio: float) -> Image.Image:
    """把图标等比缩小到 (1-2*ratio) 后居中放到透明画布上（不拉伸）。"""
    inner = max(1, int(round(size * (1 - 2 * ratio))))
    canvas = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    resized = icon.resize((inner, inner), Image.LANCZOS)
    off = (size - inner) // 2
    canvas.alpha_composite(resized, (off, off))
    return canvas


# ----------------------------------------------------------------- 字体
def font(size: int, bold: bool = True) -> ImageFont.FreeTypeFont:
    candidates = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc" if bold
        else "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf" if bold
        else "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    for path in candidates:
        if pathlib.Path(path).exists():
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


# ----------------------------------------------------------------- 矢量重绘
def trace_svg(mark: Mark, view: int = 1000, mono: str | None = None) -> str:
    """用 potrace 把图案层描成矢量路径，再套上圆角裁切与同一套渐变。

    结果是与官方图同源的矢量版本（不是另画一套几何），供印刷、超大体和网页使用。
    """
    import potrace

    mask = mark.glyph.resize((1024, 1024), Image.LANCZOS)
    # potracer 以 0 为前景（与 potrace C 版相反），这里取反，让白色图案成为前景
    bits = ~(np.array(mask) > 127)
    bmp = potrace.Bitmap(bits)
    path = bmp.trace(turdsize=4, alphamax=1.0, opticurve=True, opttolerance=0.2)

    def pt(p) -> str:
        return f"{p.x / 1024 * view:.2f},{p.y / 1024 * view:.2f}"

    def curve_d(curve) -> str:
        d = [f"M{pt(curve.start_point)}"]
        for seg in curve.segments:
            if seg.is_corner:
                d.append(f"L{pt(seg.c)}L{pt(seg.end_point)}")
            else:
                d.append(f"C{pt(seg.c1)} {pt(seg.c2)} {pt(seg.end_point)}")
        d.append("Z")
        return " ".join(d)

    parts = []

    def walk(curve) -> None:
        parts.append(curve_d(curve))
        for child in curve.children or []:
            walk(child)

    for curve in path:
        walk(curve)

    # 用 9 个取样点多段还原官方图的实际色带，比两点线性更接近原图
    stops = []
    n = 8
    for i in range(n + 1):
        pos = round(i / n, 4)
        c = mark.lut[int(round(pos * (len(mark.lut) - 1)))]
        stops.append(f'      <stop offset="{pos}" stop-color="#{c[0]:02X}{c[1]:02X}{c[2]:02X}"/>')
    stops = "\n".join(stops)
    r = view * RADIUS_RATIO
    if mono is not None:
        # 单色版：只保留图案轮廓，背景透明，用于单色印刷/深色界面/托盘
        return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {view} {view}" width="{view}" height="{view}" role="img" aria-label="FormatFerry">
  <title>FormatFerry mark</title>
  <path fill="{mono}" fill-rule="evenodd" d="{' '.join(parts)}"/>
</svg>
"""
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {view} {view}" width="{view}" height="{view}" role="img" aria-label="格舟 FormatFerry">
  <title>格舟 FormatFerry</title>
  <defs>
    <linearGradient id="ffGradient" x1="0" y1="0" x2="1" y2="1">
{stops}
    </linearGradient>
    <clipPath id="ffClip">
      <rect x="0" y="0" width="{view}" height="{view}" rx="{r:.1f}" ry="{r:.1f}"/>
    </clipPath>
  </defs>
  <g clip-path="url(#ffClip)">
    <rect x="0" y="0" width="{view}" height="{view}" fill="url(#ffGradient)"/>
    <path fill="#FFFFFF" fill-rule="evenodd" d="{' '.join(parts)}"/>
  </g>
</svg>
"""


# ----------------------------------------------------------------- 写盘
def save(img: Image.Image, path: pathlib.Path, **kw) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if CHECK_ONLY:
        return
    img.save(path, **kw)


def social_card(mark: Mark, w: int, h: int, path: pathlib.Path,
                title="格舟 FormatFerry", sub="格式无界，转换自由",
                sub_en="Transform Anything, Anywhere.", dark=True) -> None:
    bg = MIDNIGHT if dark else PAPER
    fg = PAPER if dark else MIDNIGHT
    img = Image.new("RGB", (w, h), bg)
    d = ImageDraw.Draw(img, "RGBA")
    d.ellipse([w * 0.62, -h * 0.35, w * 1.15, h * 0.85], fill=FERRY + (46,))
    d.ellipse([w * 0.75, h * 0.45, w * 1.2, h * 1.25], fill=TEAL + (38,))
    icon_px = int(h * 0.52)
    icon = mark.rounded(icon_px)
    img.paste(icon, (int(w * 0.055), int(h * 0.24)), icon)
    tx = int(w * 0.055) + icon_px + int(h * 0.06)
    d.text((tx, h * 0.26), title, font=font(int(h * 0.115)), fill=fg)
    d.text((tx, h * 0.44), sub, font=font(int(h * 0.062), bold=False), fill=TEAL)
    d.text((tx, h * 0.55), sub_en, font=font(int(h * 0.045), bold=False), fill=fg + (190,))
    d.text((tx, h * 0.68), "Free · Open source · Offline first · 7 platforms",
           font=font(int(h * 0.036), bold=False), fill=fg + (140,))
    save(img, path)


# ----------------------------------------------------------------- 分发到各平台工程
UI = ROOT / "ui"


def distribute(mark: Mark) -> list[tuple[str, int]]:
    """把生成的图标放进各平台工程实际引用的位置。

    Flutter 的 asset 只能位于 package 根目录内，因此 ui/assets/branding/
    存的是 assets/branding 的打包副本（同一张图，不做二次设计）。
    """
    done: list[tuple[str, int]] = []
    if CHECK_ONLY:
        return done

    def put(img: Image.Image, rel: str, **kw) -> None:
        path = UI / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        if kw.get("format") == "ICO":
            img.save(path, format="ICO", sizes=kw["sizes"])
        else:
            img.save(path)
        done.append((rel, 1))

    # Flutter 运行时资源
    put(mark.rounded(1024), "assets/branding/logo-1024.png")
    put(mark.rounded(256), "assets/branding/logo-256.png")
    put(mark.mono(1024), "assets/branding/logo-mono-1024.png")
    put(mark.mono(1024, MIDNIGHT), "assets/branding/logo-mono-dark-1024.png")

    # Android
    android = {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}
    adaptive = {"mdpi": 108, "hdpi": 162, "xhdpi": 216, "xxhdpi": 324, "xxxhdpi": 432}
    for dens, px in android.items():
        base = f"android/app/src/main/res/mipmap-{dens}"
        put(mark.rounded(px), f"{base}/ic_launcher.png")
        put(pad(mark.rounded(px), px, 0.06), f"{base}/ic_launcher_round.png")
        layer = adaptive[dens]
        put(pad(mark.mono(layer), layer, 0.17), f"{base}/ic_launcher_foreground.png")
        put(pad(mark.mono(layer), layer, 0.17), f"{base}/ic_launcher_monochrome.png")
        # 自适应图标的背景层：官方渐变，铺满画布（与启动器图标同一套配色）
        put(make_background(mark.lut, layer), f"{base}/ic_launcher_background.png")

    # iOS（沿用 Runner 既有命名，Contents.json 已按该命名配置）
    ios = UI / "ios/Runner/Assets.xcassets/AppIcon.appiconset"
    for size, scales in {20: (1, 2, 3), 29: (1, 2, 3), 40: (1, 2, 3),
                         60: (2, 3), 76: (1, 2), 83.5: (2,), 1024: (1,)}.items():
        for sc in scales:
            px = int(round(size * sc))
            name = f"Icon-App-{size}x{size}@{sc}x.png"
            put(mark.square(px).convert("RGB"), f"ios/Runner/Assets.xcassets/AppIcon.appiconset/{name}")

    # macOS（图标四周留白，符合 macOS 视觉规范）
    for px in (16, 32, 64, 128, 256, 512, 1024):
        put(pad(mark.rounded(px), px, 0.08),
            f"macos/Runner/Assets.xcassets/AppIcon.appiconset/app_icon_{px}.png")

    # Windows
    put(mark.rounded(256), "windows/runner/resources/app_icon.ico",
        format="ICO", sizes=[(s, s) for s in (16, 32, 48, 64, 128, 256)])
    for px in (16, 32, 48, 64, 128, 256):
        put(mark.rounded(px), f"windows/runner/resources/app_icon_{px}.png")

    # Linux
    for px in (16, 24, 32, 48, 64, 128, 256, 512):
        put(mark.rounded(px), f"linux/icons/formatferry-{px}.png")

    # Web / PWA
    put(mark.rounded(192), "web/icons/Icon-192.png")
    put(mark.rounded(512), "web/icons/Icon-512.png")
    put(mark.maskable(192), "web/icons/Icon-maskable-192.png")
    put(mark.maskable(512), "web/icons/Icon-maskable-512.png")
    put(mark.rounded(64), "web/favicon.png")
    put(mark.rounded(64), "web/favicon.ico", format="ICO",
        sizes=[(16, 16), (32, 32), (48, 48)])
    # 启动页使用的矢量 Logo（与 assets/branding/logo.svg 同一文件）
    if not CHECK_ONLY:
        (UI / "web").mkdir(parents=True, exist_ok=True)
        (UI / "web/logo.svg").write_text((BRAND / "logo.svg").read_text(encoding="utf-8"),
                                         encoding="utf-8")
    return done


def main() -> int:
    if not SRC.exists():
        print(f"缺少官方 Logo 源文件：{SRC}", file=sys.stderr)
        return 1
    mark = Mark()

    # —— 品牌目录 ——
    save(Image.open(SRC).convert("RGBA").resize((1024, 1024), Image.LANCZOS),
         BRAND / "logo-1024.png")
    svg = trace_svg(mark)
    svg_mono_light = trace_svg(mark, mono="#FFFFFF")
    svg_mono_dark = trace_svg(mark, mono="#111B31")
    outputs = {
        "logo.svg": svg,
        "logo-dark.svg": svg,       # 官方渐变底在深色背景同样成立，内容保持一致
        "logo-light.svg": svg,      # 同上
        "logo-mono.svg": svg_mono_light,   # 白色单色图案（深色底）
        "logo-mono-dark.svg": svg_mono_dark,  # 深色单色图案（浅色底）
    }
    if not CHECK_ONLY:
        for name, text in outputs.items():
            (BRAND / name).write_text(text, encoding="utf-8")
    # 官方标志自带渐变底色，深/浅背景都能直接用，按规范不再作配色变体，
    # 因此 logo-dark.svg / logo-light.svg 与 logo.svg 内容一致。
    social_card(mark, 1280, 640, BRAND / "social-preview-1280x640.png")
    social_card(mark, 1280, 640, BRAND / "social-preview-light-1280x640.png", dark=False)
    social_card(mark, 1600, 420, BRAND / "readme-banner-1600x420.png")

    # —— 透明 PNG ——
    for s in (1024, 512, 256, 128, 64):
        save(mark.rounded(s), LOGO / f"mark-{s}.png")
    save(mark.mono(1024), LOGO / "mark-mono-1024.png")
    save(mark.mono(1024, MIDNIGHT), LOGO / "mark-mono-dark-1024.png")

    # —— 应用主图标 ——
    save(mark.rounded(1024), ICONS / "app-icon-1024.png")
    save(mark.square(1024), ICONS / "app-icon-square-1024.png")

    # —— Android：五档启动器图标 + 自适应三层 ——
    # 自适应图标规范：108dp 画布，72dp 安全区，图案占约 66%
    android_dens = {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}
    for dens, px in android_dens.items():
        save(mark.rounded(px), ICONS / "android" / f"mipmap-{dens}" / "ic_launcher.png")
        save(pad(mark.rounded(px), px, 0.06),
             ICONS / "android" / f"mipmap-{dens}" / "ic_launcher_round.png")
    fg = Image.new("RGBA", (432, 432), (0, 0, 0, 0))
    fg.alpha_composite(pad(mark.mono(432), 432, 0.17))
    save(fg, ICONS / "android" / "ic_launcher_foreground-432.png")
    save(make_background(mark.lut, 432), ICONS / "android" / "ic_launcher_background-432.png")
    save(pad(mark.mono(432), 432, 0.17), ICONS / "android" / "ic_launcher_monochrome-432.png")

    # —— iOS：不透明方形，圆角由系统裁切 ——
    ios_dir = ICONS / "ios" / "AppIcon.appiconset"
    ios_specs = [
        ("iphone", "20x20", "2x", 40), ("iphone", "20x20", "3x", 60),
        ("iphone", "29x29", "2x", 58), ("iphone", "29x29", "3x", 87),
        ("iphone", "40x40", "2x", 80), ("iphone", "40x40", "3x", 120),
        ("iphone", "60x60", "2x", 120), ("iphone", "60x60", "3x", 180),
        ("ipad", "20x20", "1x", 20), ("ipad", "20x20", "2x", 40),
        ("ipad", "29x29", "1x", 29), ("ipad", "29x29", "2x", 58),
        ("ipad", "40x40", "1x", 40), ("ipad", "40x40", "2x", 80),
        ("ipad", "76x76", "1x", 76), ("ipad", "76x76", "2x", 152),
        ("ipad", "83.5x83.5", "2x", 167),
        ("ios-marketing", "1024x1024", "1x", 1024),
    ]
    images, seen = [], set()
    for idiom, size_str, scale, px in ios_specs:
        name = f"Icon-{size_str.split('x')[0].replace('.', '_')}@{scale}.png"
        if name not in seen:  # 同一文件名只写一次（多个条目可共用一张图）
            save(mark.square(px).convert("RGB"), ios_dir / name)
            seen.add(name)
        images.append({"filename": name, "idiom": idiom, "scale": scale, "size": size_str})
    if not CHECK_ONLY:
        ios_dir.mkdir(parents=True, exist_ok=True)
        (ios_dir / "Contents.json").write_text(json.dumps(
            {"images": images, "info": {"author": "formatferry", "version": 1}},
            indent=2), encoding="utf-8")

    # —— Windows：ICO（含 16..256 各尺寸）——
    save(mark.rounded(256), ICONS / "windows" / "formatferry.ico",
         sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
    for s in (16, 32, 48, 256):
        save(mark.rounded(s), ICONS / "windows" / f"formatferry-{s}.png")

    # —— macOS：ICNS + iconset（四周留白 8%，符合 macOS 图标观感）——
    mac_dir = ICONS / "macos" / "formatferry.iconset"
    for s in (16, 32, 64, 128, 256, 512, 1024):
        save(pad(mark.rounded(s), s, 0.08), mac_dir / f"icon_{s}x{s}.png")
        save(pad(mark.rounded(s * 2), s * 2, 0.08), mac_dir / f"icon_{s}x{s}@2x.png")
    try:
        save(pad(mark.rounded(1024), 1024, 0.08), ICONS / "macos" / "formatferry.icns",
             format="ICNS")
        icns_ok = True
    except Exception as exc:  # pragma: no cover - 取决于 Pillow 版本
        icns_ok = False
        print("ICNS 写入失败，保留 iconset：", exc)

    # —— Linux：hicolor 结构 ——
    for s in (16, 24, 32, 48, 64, 128, 256, 512):
        save(mark.rounded(s),
             ICONS / "linux" / "hicolor" / f"{s}x{s}" / "apps" / "formatferry.png")

    # —— Web / PWA ——
    web = ICONS / "web"
    save(mark.rounded(16), web / "favicon-16.png")
    save(mark.rounded(32), web / "favicon-32.png")
    save(mark.rounded(64), web / "favicon.ico", sizes=[(16, 16), (32, 32), (48, 48)])
    save(mark.square(180).convert("RGB"), web / "apple-touch-icon-180.png")
    save(mark.rounded(192), web / "icon-192.png")
    save(mark.rounded(512), web / "icon-512.png")
    save(mark.maskable(192), web / "maskable-192.png")
    save(mark.maskable(512), web / "maskable-512.png")

    # —— 系统托盘 ——
    tray = ICONS / "tray"
    for s in (16, 32, 64):
        save(mark.rounded(s), tray / f"tray-{s}.png")          # 通用彩色
        save(mark.mono(s, PAPER), tray / f"tray-dark-{s}.png")  # 深色托盘用亮色
        save(mark.mono(s, MIDNIGHT), tray / f"tray-light-{s}.png")  # 浅色托盘用深色
    save(mark.mono(64, (0, 0, 0)), tray / "trayTemplate.png")

    placed = distribute(mark)
    print("图标生成完成")
    if CHECK_ONLY:
        print("（--check 模式：只计算，不写文件）")
    else:
        for d in (BRAND, LOGO, ICONS):
            print(f"  {d.relative_to(ROOT)}: {sum(1 for p in d.rglob('*') if p.is_file())} 个文件")
        print("  ICNS:", "已生成" if icns_ok else "未生成（见 iconset）")
        print(f"  分发到 ui/: {len(placed)} 个文件")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
