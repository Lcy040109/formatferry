#!/usr/bin/env python3
"""FormatFerry / 格舟 品牌资源生成器。

一次定义几何形状，同时导出：
  assets/branding  — SVG 源文件、社交封面、README 横幅
  assets/logo      — 多尺寸透明 PNG
  assets/icons     — App 图标 / 安卓 / iOS / Windows / macOS / Linux / Web / 托盘 / 功能模块图标

设计：折纸帆船 = 两张错落的帆 + 船身 + 一对反向箭头（双向转换），主帆顶端有折角（文件折角）。
颜色：Ferry Blue #5267FF · Mint Teal #17C6B1 · Midnight #111B31 · Paper #F4F6FA
用法：python3 assets/branding/generate_branding.py
"""
from __future__ import annotations

import json
import os
import pathlib

from PIL import Image, ImageDraw, ImageFont

ROOT = pathlib.Path(__file__).resolve().parents[2]
BRAND = ROOT / "assets" / "branding"
LOGO = ROOT / "assets" / "logo"
ICONS = ROOT / "assets" / "icons"
for d in (BRAND, LOGO, ICONS):
    d.mkdir(parents=True, exist_ok=True)

FERRY = (0x52, 0x67, 0xFF)
TEAL = (0x17, 0xC6, 0xB1)
MIDNIGHT = (0x11, 0x1B, 0x31)
PAPER = (0xF4, 0xF6, 0xFA)

# ---------------------------------------------------------------- 几何定义
# 单位坐标 0..100，与 ui/lib/design/logo.dart 中的 CustomPainter 完全一致。
# 主帆 = 一张带折角的文件（页）
MAIN_SAIL = [(10.5, 9.5), (32.5, 9.5), (45.5, 22.5), (45.5, 57.5), (10.5, 57.5)]
FOLD = [(32.5, 9.5), (45.5, 22.5), (32.5, 22.5)]
JIB_SAIL = [(52.5, 19.5), (52.5, 57.5), (87.0, 57.5)]
HULL = [(6.5, 63.5), (93.5, 63.5), (81.0, 78.0), (19.0, 78.0)]
ARROW_L = [(10.0, 87.0), (25.0, 80.5), (25.0, 84.0), (40.0, 84.0),
           (40.0, 90.0), (25.0, 90.0), (25.0, 93.5)]
ARROW_R = [(90.0, 87.0), (75.0, 80.5), (75.0, 84.0), (60.0, 84.0),
           (60.0, 90.0), (75.0, 90.0), (75.0, 93.5)]


def hexc(rgb, alpha=None):
    r, g, b = rgb
    if alpha is None:
        return f"#{r:02X}{g:02X}{b:02X}"
    return f"rgba({r},{g},{b},{alpha})"


FOLD_LIGHT = (0xC6, 0xCD, 0xFF)


def svg_mark(primary=FERRY, secondary=TEAL, hull=MIDNIGHT, fold=FOLD_LIGHT,
             fold_alpha=1.0, size=100):
    """返回 <g> 形式的标记，可嵌入任意 SVG。"""
    def pts(p):
        return " ".join(f"{x:.1f},{y:.1f}" for x, y in p)

    return f"""  <g id="ff-mark">
    <polygon points="{pts(MAIN_SAIL)}" fill="{hexc(primary)}"/>
    <polygon points="{pts(JIB_SAIL)}" fill="{hexc(secondary)}"/>
    <polygon points="{pts(FOLD)}" fill="{hexc(fold)}" opacity="{fold_alpha}"/>
    <polygon points="{pts(HULL)}" fill="{hexc(hull)}"/>
    <polygon points="{pts(ARROW_L)}" fill="{hexc(secondary)}"/>
    <polygon points="{pts(ARROW_R)}" fill="{hexc(secondary)}"/>
  </g>"""


def write_svg(path: pathlib.Path, body: str, w=100, h=100, bg=None, title=""):
    back = f'  <rect width="{w}" height="{h}" fill="{bg}"/>\n' if bg else ""
    head = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" '
            f'width="{w}" height="{h}" role="img" aria-label="{title or "FormatFerry"}">\n'
            f'  <title>{title or "FormatFerry"}</title>\n')
    path.write_text(head + back + body + "\n</svg>\n", encoding="utf-8")


# ---------------------------------------------------------------- 位图渲染
def render_mark(px, primary=FERRY, secondary=TEAL, hull=MIDNIGHT,
                fold=FOLD_LIGHT, fold_alpha=1.0, margin=0.0, ss=4):
    """渲染标记为 RGBA 图；margin 为四周留白比例（0..1）。"""
    canvas_px = int(px)
    big = canvas_px * ss
    img = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)
    scale = big / 100.0 * (1 - 2 * margin)
    off = big * margin

    def pts(p):
        return [(off + x * scale, off + y * scale) for x, y in p]

    draw.polygon(pts(MAIN_SAIL), fill=primary + (255,))
    draw.polygon(pts(JIB_SAIL), fill=secondary + (255,))
    draw.polygon(pts(FOLD), fill=fold + (int(255 * fold_alpha),))
    draw.polygon(pts(HULL), fill=hull + (255,))
    draw.polygon(pts(ARROW_L), fill=secondary + (255,))
    draw.polygon(pts(ARROW_R), fill=secondary + (255,))
    return img.resize((canvas_px, canvas_px), Image.LANCZOS)


def rounded_bg(px, color, radius_ratio=0.22, ss=4):
    big = px * ss
    img = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, big - 1, big - 1], radius=int(big * radius_ratio),
                        fill=color + (255,))
    return img.resize((px, px), Image.LANCZOS)


def app_icon(px, bg=MIDNIGHT, margin=0.19, radius=0.22):
    """主应用图标：圆角深底 + 居中标记。"""
    base = rounded_bg(px, bg, radius)
    mark = render_mark(int(px * (1 - 2 * margin)), margin=0.0)
    base.alpha_composite(mark, (int(px * margin), int(px * margin)))
    return base


def font(size, bold=True):
    path = ("/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc" if bold
            else "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc")
    if os.path.exists(path):
        return ImageFont.truetype(path, size)
    return ImageFont.load_default()


# ---------------------------------------------------------------- SVG 资源
write_svg(BRAND / "logo-primary.svg", svg_mark(), title="FormatFerry logo")
write_svg(BRAND / "logo-reverse.svg",
          svg_mark(hull=PAPER),
          title="FormatFerry logo for dark backgrounds")
write_svg(BRAND / "logo-mono-dark.svg",
          svg_mark(primary=MIDNIGHT, secondary=MIDNIGHT, hull=MIDNIGHT,
                   fold=(255, 255, 255), fold_alpha=0.0),
          title="FormatFerry monochrome dark")
write_svg(BRAND / "logo-mono-light.svg",
          svg_mark(primary=PAPER, secondary=PAPER, hull=PAPER,
                   fold=MIDNIGHT, fold_alpha=0.0),
          title="FormatFerry monochrome light")
write_svg(BRAND / "mark-transparent.svg", svg_mark(), title="FormatFerry mark")

# 横版 / 竖版组合标识（文字用系统无衬线，另提供 PNG 版本保证一致性）
lockup_h = f"""{svg_mark(size=64)}
  <g transform="translate(76,0)">
    <text x="0" y="42" font-family="Noto Sans CJK SC, Inter, Segoe UI, sans-serif"
          font-size="30" font-weight="700" fill="{hexc(MIDNIGHT)}">FormatFerry</text>
    <text x="1" y="66" font-family="Noto Sans CJK SC, Inter, Segoe UI, sans-serif"
          font-size="15" fill="{hexc(FERRY)}">格舟 · 格式无界，转换自由</text>
  </g>"""
write_svg(BRAND / "lockup-horizontal.svg", lockup_h, w=340, h=100,
          title="FormatFerry horizontal lockup")

lockup_v = f"""  <g transform="translate(50,0) scale(2.2)">{svg_mark()}</g>
  <text x="110" y="255" text-anchor="middle"
        font-family="Noto Sans CJK SC, Inter, Segoe UI, sans-serif"
        font-size="34" font-weight="700" fill="{hexc(MIDNIGHT)}">FormatFerry</text>
  <text x="110" y="285" text-anchor="middle"
        font-family="Noto Sans CJK SC, Inter, Segoe UI, sans-serif"
        font-size="15" fill="{hexc(FERRY)}">格舟</text>"""
write_svg(BRAND / "lockup-vertical.svg", lockup_v, w=220, h=300,
          title="FormatFerry vertical lockup")

# ---------------------------------------------------------------- 透明 PNG
render_mark(1024).save(LOGO / "mark-1024.png")
render_mark(512).save(LOGO / "mark-512.png")
render_mark(256).save(LOGO / "mark-256.png")
render_mark(1024, hull=PAPER).save(
    LOGO / "mark-dark-bg-1024.png")
render_mark(1024, primary=MIDNIGHT, secondary=MIDNIGHT, hull=MIDNIGHT,
            fold=(255, 255, 255), fold_alpha=0.0).save(LOGO / "mark-mono-1024.png")

# ---------------------------------------------------------------- App 图标
app_icon(1024).save(ICONS / "app-icon-1024.png")
app_icon(1024, bg=PAPER).save(ICONS / "app-icon-light-1024.png")

# Android 自适应图标：前景/背景分开，前景留 33% 安全区
fg = Image.new("RGBA", (432, 432), (0, 0, 0, 0))
mark = render_mark(432, margin=0.285)
fg.alpha_composite(mark)
fg.save(ICONS / "android-ic-launcher-foreground-432.png")
Image.new("RGBA", (432, 432), MIDNIGHT + (255,)).save(
    ICONS / "android-ic-launcher-background-432.png")
mono = Image.new("RGBA", (432, 432), (0, 0, 0, 0))
mono.alpha_composite(render_mark(432, primary=PAPER, secondary=PAPER,
                                 hull=PAPER, fold=PAPER, fold_alpha=0.0,
                                 margin=0.285))
mono.save(ICONS / "android-ic-launcher-monochrome-432.png")

# iOS AppIcon（Pillow 直接写各尺寸 + Contents.json）
ios_dir = ICONS / "ios-AppIcon.appiconset"
ios_dir.mkdir(exist_ok=True)
IOS_SIZES = [20, 29, 40, 58, 60, 76, 80, 87, 120, 152, 167, 180, 1024]
ios_images = []
for s in IOS_SIZES:
    icon = app_icon(s, radius=0.0)  # iOS 自己裁圆角
    name = f"Icon-{s}.png"
    icon.save(ios_dir / name)
    ios_images.append({
        "filename": name, "idiom": "universal",
        "scale": "1x", "size": f"{s}x{s}",
    })
(ios_dir / "Contents.json").write_text(json.dumps(
    {"images": ios_images, "info": {"author": "formatferry", "version": 1}},
    indent=2), encoding="utf-8")

# Windows ICO
ico_sizes = [16, 24, 32, 48, 64, 128, 256]
base = app_icon(256)
base.save(ICONS / "windows-formatferry.ico",
          sizes=[(s, s) for s in ico_sizes])

# macOS ICNS
icns_set = ICONS / "macos-formatferry.iconset"
icns_set.mkdir(exist_ok=True)
for s in [16, 32, 64, 128, 256, 512, 1024]:
    app_icon(s, radius=0.22).save(icns_set / f"icon_{s}x{s}.png")
try:
    app_icon(1024).save(ICONS / "macos-formatferry.icns", format="ICNS")
    icns_ok = True
except Exception as exc:  # pragma: no cover - 取决于 Pillow 版本
    icns_ok = False
    print("ICNS 写入失败，保留 iconset 目录：", exc)

# Linux hicolor
for s in [16, 24, 32, 48, 64, 128, 256, 512]:
    d = ICONS / "linux-hicolor" / f"{s}x{s}" / "apps"
    d.mkdir(parents=True, exist_ok=True)
    app_icon(s).save(d / "formatferry.png")

# Web / PWA
web = ICONS / "web"
web.mkdir(exist_ok=True)
app_icon(32).save(web / "favicon-32.png")
app_icon(16).save(web / "favicon-16.png")
app_icon(180).save(web / "apple-touch-icon-180.png")
app_icon(192).save(web / "icon-192.png")
app_icon(512).save(web / "icon-512.png")
# maskable：安全区 10%，整体铺满
app_icon(192, margin=0.28).save(web / "maskable-192.png")
app_icon(512, margin=0.28).save(web / "maskable-512.png")
app_icon(64).save(web / "favicon.ico", sizes=[(16, 16), (32, 32), (48, 48)])

# 托盘 / 菜单栏（macOS template 需要纯黑 + alpha）
tray = ICONS / "tray"
tray.mkdir(exist_ok=True)
for s in (16, 32, 64):
    m = render_mark(s * 4, margin=0.04)
    m.resize((s, s), Image.LANCZOS).save(tray / f"tray-{s}.png")
tpl = render_mark(64, primary=(0, 0, 0), secondary=(0, 0, 0), hull=(0, 0, 0),
                  fold=(0, 0, 0), fold_alpha=0.0, margin=0.04)
tpl.save(tray / "trayTemplate.png")

# ---------------------------------------------------------------- 社交媒体 / README
def social_card(w, h, path, big_title="格舟 FormatFerry", sub="格式无界，转换自由",
                sub_en="Transform Anything, Anywhere.", dark=True):
    bg = MIDNIGHT if dark else PAPER
    fg = PAPER if dark else MIDNIGHT
    img = Image.new("RGB", (w, h), bg)
    d = ImageDraw.Draw(img, "RGBA")
    # 背景光斑
    d.ellipse([w * 0.62, -h * 0.35, w * 1.15, h * 0.85], fill=FERRY + (46,))
    d.ellipse([w * 0.75, h * 0.45, w * 1.2, h * 1.25], fill=TEAL + (38,))
    icon_px = int(h * 0.52)
    icon = render_mark(icon_px, hull=(PAPER if dark else MIDNIGHT))
    img.paste(icon, (int(w * 0.055), int(h * 0.24)), icon)
    tx = int(w * 0.055) + icon_px + int(h * 0.06)
    d.text((tx, h * 0.26), big_title, font=font(int(h * 0.115)), fill=fg)
    d.text((tx, h * 0.44), sub, font=font(int(h * 0.062), bold=False), fill=TEAL)
    d.text((tx, h * 0.55), sub_en, font=font(int(h * 0.045), bold=False),
           fill=fg + (190,))
    d.text((tx, h * 0.68), "Free · Open source · Offline first · 7 platforms",
           font=font(int(h * 0.036), bold=False), fill=fg + (140,))
    img.save(path)


social_card(1280, 640, BRAND / "social-preview-1280x640.png")
social_card(1600, 420, BRAND / "readme-banner-1600x420.png")
social_card(1280, 640, BRAND / "social-preview-light-1280x640.png", dark=False)

# ---------------------------------------------------------------- 功能模块图标
FEATURE_ICONS = {
    "video": '<rect x="3" y="5" width="18" height="14" rx="3"/><path d="M10 9.5l5 2.5-5 2.5z"/>',
    "audio": '<path d="M5 14V10M9 17V7M13 19V5M17 15V9M21 13v-2"/>',
    "image": '<rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="8.5" cy="9.5" r="1.6"/><path d="M4 17l5-5 4 4 3-3 4 4"/>',
    "pdf": '<path d="M7 3h7l4 4v14H7z"/><path d="M14 3v4h4"/><path d="M10 12h4M10 15h5"/>',
    "document": '<path d="M6 3h8l4 4v14H6z"/><path d="M14 3v4h4"/><path d="M9 11h6M9 14h6M9 17h4"/>',
    "ebook": '<path d="M4 5.5A2.5 2.5 0 016.5 3H20v15H6.5A2.5 2.5 0 004 20.5z"/><path d="M4 5.5v15"/><path d="M9 7h7M9 10h5"/>',
    "archive": '<rect x="3" y="4" width="18" height="5" rx="1.5"/><path d="M5 9v10a1 1 0 001 1h12a1 1 0 001-1V9"/><path d="M10 13h4"/>',
    "ocr": '<path d="M4 8V5h3M20 8V5h-3M4 16v3h3M20 16v3h-3"/><path d="M8 12h8M8 15h5"/>',
    "queue": '<path d="M4 7h10M4 12h10M4 17h6"/><path d="M17 12l4 3-4 3z"/>',
    "settings": '<circle cx="12" cy="12" r="3"/><path d="M12 3v2.5M12 18.5V21M3 12h2.5M18.5 12H21M5.6 5.6l1.8 1.8M16.6 16.6l1.8 1.8M18.4 5.6l-1.8 1.8M7.4 16.6l-1.8 1.8"/>',
}
fdir = ICONS / "features"
fdir.mkdir(exist_ok=True)
for name, body in FEATURE_ICONS.items():
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" '
           f'width="24" height="24" fill="none" stroke="{hexc(FERRY)}" '
           f'stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">'
           f'{body}</svg>')
    (fdir / f"{name}.svg").write_text(svg, encoding="utf-8")
    svg2 = svg.replace(hexc(FERRY), hexc(TEAL))
    (fdir / f"{name}-teal.svg").write_text(svg2, encoding="utf-8")

print("品牌资源生成完成")
print("  branding:", len(list(BRAND.glob('*'))), "个文件")
print("  logo    :", len(list(LOGO.glob('*'))), "个文件")
print("  icons   :", sum(1 for _ in ICONS.rglob('*') if _.is_file()), "个文件")
print("  ICNS    :", "已生成" if icns_ok else "未生成（见 iconset 目录）")
