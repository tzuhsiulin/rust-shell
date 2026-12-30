#!/usr/bin/env python3
"""Render host previews of the taskbar from dump_scene JSON.

This is the cloud screenshot lever. It uses the same layout math as GDI.
Windows CI can replace these with PrintWindow captures later.
"""

from __future__ import annotations

import json
import subprocess
import sys
from datetime import datetime
from pathlib import Path
from zoneinfo import ZoneInfo

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[1]
FONT_CANDIDATES = [
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
]


def colorref(value: int) -> tuple[int, int, int]:
    return (value & 255, (value >> 8) & 255, (value >> 16) & 255)


def font(size: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for path in FONT_CANDIDATES:
        if Path(path).exists():
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def dump_scene(width: int, dpi: int, windows: int, dark: bool) -> dict:
    cmd = [
        "cargo",
        "run",
        "-q",
        "-p",
        "rust-shell-core",
        "--example",
        "dump_scene",
        "--",
        str(width),
        str(dpi),
        str(windows),
        "dark" if dark else "light",
    ]
    raw = subprocess.check_output(cmd, cwd=ROOT, text=True)
    return json.loads(raw)


def rounded(draw: ImageDraw.ImageDraw, rect: dict, fill: tuple[int, int, int], radius: int) -> None:
    draw.rounded_rectangle(
        [rect["left"], rect["top"], rect["right"] - 1, rect["bottom"] - 1],
        radius=radius,
        fill=fill,
    )


def draw_aa_glyph(image: Image.Image, rect: dict, painter, color: tuple[int, int, int], scale: float) -> None:
    factor = 4
    width = max(1, rect["right"] - rect["left"])
    height = max(1, rect["bottom"] - rect["top"])
    layer = Image.new("RGBA", (width * factor, height * factor), (0, 0, 0, 0))
    local = {"left": 0, "top": 0, "right": width * factor, "bottom": height * factor}
    painter(ImageDraw.Draw(layer), local, color, scale * factor)
    glyph = layer.resize((width, height), Image.Resampling.LANCZOS)
    image.paste(glyph, (rect["left"], rect["top"]), glyph)


def draw_overflow_glyph(draw: ImageDraw.ImageDraw, rect: dict, color: tuple[int, int, int], scale: float, open: bool = False) -> None:
    cx = (rect["left"] + rect["right"]) / 2
    cy = (rect["top"] + rect["bottom"]) / 2
    arm = 5 * scale
    width = max(1, int(round(1.5 * scale)))
    if open:
        draw.line([(cx - arm, cy - arm / 2), (cx, cy + arm / 2), (cx + arm, cy - arm / 2)], fill=color, width=width)
    else:
        draw.line([(cx - arm, cy + arm / 2), (cx, cy - arm / 2), (cx + arm, cy + arm / 2)], fill=color, width=width)


def draw_network_glyph(draw: ImageDraw.ImageDraw, rect: dict, color: tuple[int, int, int], scale: float) -> None:
    stroke = max(1, int(round(1.5 * scale)))
    cx = (rect["left"] + rect["right"]) / 2
    dot = max(2, int(round(1.15 * scale)))
    dot_cy = rect["bottom"] - 0.55 * scale - dot
    cy = dot_cy - dot - 1.0 * scale - stroke / 2
    outer = min((rect["right"] - rect["left"]) / 2 - stroke / 2 - 0.25, cy - rect["top"] - stroke / 2 - 0.25)
    spacing = stroke + max(1.0, 1.0 * scale)
    for radius in (outer - 2.0 * spacing, outer - spacing, outer):
        draw.arc(
            [cx - radius, cy - radius, cx + radius, cy + radius],
            start=180,
            end=360,
            fill=color,
            width=stroke,
        )
    draw.ellipse([cx - dot, dot_cy - dot, cx + dot, dot_cy + dot], fill=color)


def draw_volume_glyph(draw: ImageDraw.ImageDraw, rect: dict, color: tuple[int, int, int], scale: float) -> None:
    cx = (rect["left"] + rect["right"]) / 2 - 1 * scale
    cy = (rect["top"] + rect["bottom"]) / 2
    stroke = max(1, int(round(1.5 * scale)))
    draw.polygon(
        [
            (cx - 5 * scale, cy - 2 * scale),
            (cx - 2 * scale, cy - 2 * scale),
            (cx + 1 * scale, cy - 5 * scale),
            (cx + 1 * scale, cy + 5 * scale),
            (cx - 2 * scale, cy + 2 * scale),
            (cx - 5 * scale, cy + 2 * scale),
        ],
        outline=color,
    )
    draw.arc(
        [cx + 1 * scale, cy - 4 * scale, cx + 7 * scale, cy + 4 * scale],
        start=300,
        end=60,
        fill=color,
        width=stroke,
    )


def draw_battery_glyph(draw: ImageDraw.ImageDraw, rect: dict, color: tuple[int, int, int], scale: float) -> None:
    stroke = max(1, int(round(1.5 * scale)))
    body = [
        rect["left"] + 1 * scale,
        rect["top"] + 4 * scale,
        rect["right"] - 3 * scale,
        rect["bottom"] - 4 * scale,
    ]
    draw.rounded_rectangle(body, radius=max(1, int(2 * scale)), outline=color, width=stroke)
    inset = stroke / 2 + 1.75 * scale
    fill_right = body[0] + inset + (body[2] - body[0] - inset * 2) * 0.7
    fill = (110, 110, 110) if color[0] < 80 else color
    draw.rectangle(
        [body[0] + inset, body[1] + inset, fill_right, body[3] - inset],
        fill=fill,
    )
    draw.rectangle(
        [body[2], body[1] + 3 * scale, body[2] + 2 * scale, body[3] - 3 * scale],
        fill=color,
    )


def render(scene: dict, titles: list[str], hover: str | None, out: Path) -> None:
    scale = scene["dpi"] / 96
    image = Image.new("RGB", (scene["width"], scene["height"]), colorref(scene["background"]))
    render_bar(scene, titles, hover, image)
    desktop = Image.new("RGB", (scene["width"], scene["height"] + int(220 * scale)), (18, 18, 20) if scene["dark"] else (232, 236, 240))
    desktop.paste(image, (0, desktop.height - scene["height"]))
    desktop.save(out)


def render_bar(scene: dict, titles: list[str], hover: str | None, image: Image.Image) -> None:
    scale = scene["dpi"] / 96
    draw = ImageDraw.Draw(image)
    bg = colorref(scene["background"])
    subtle = colorref(scene.get("subtle", scene["foreground"]))
    hair = tuple((b * 207 + s * 48) // 255 for b, s in zip(bg, subtle))
    draw.line([(0, 0), (scene["width"], 0)], fill=hair)
    body = font(max(12, int(14 * scale)))
    caption = font(max(10, int(12 * scale)))
    radius = max(3, int(4 * scale))
    start = scene["start"]
    if hover == "start":
        rounded(draw, start, colorref(scene["hover"]), radius)
    block = max(14, int(20 * scale))
    gap = max(2, int(2 * scale))
    mark = (block - gap) // 2
    left = start["left"] + (start["right"] - start["left"] - block) / 2
    top = start["top"] + (start["bottom"] - start["top"] - block) / 2
    accent = colorref(scene["accent"])
    for row in range(2):
        for col in range(2):
            x = left + col * (mark + gap)
            y = top + row * (mark + gap)
            draw.rounded_rectangle([x, y, x + mark, y + mark], radius=1, fill=accent)
    search = scene.get("search")
    if search:
        if hover == "search":
            rounded(draw, search, colorref(scene["hover"]), radius)
        cx = (search["left"] + search["right"]) / 2 - scale
        cy = (search["top"] + search["bottom"]) / 2 - scale
        radius_s = max(6, int(7 * scale))
        stroke = max(1, int(round(1.5 * scale)))
        draw.ellipse(
            [cx - radius_s, cy - radius_s, cx + radius_s, cy + radius_s],
            outline=colorref(scene["foreground"]),
            width=stroke,
        )
        draw.line(
            [(cx + radius_s - stroke, cy + radius_s - stroke), (cx + radius_s + 4 * scale, cy + radius_s + 4 * scale)],
            fill=colorref(scene["foreground"]),
            width=stroke,
        )
    task_view = scene.get("task_view")
    if task_view:
        if hover == "task-view":
            rounded(draw, task_view, colorref(scene["hover"]), radius)
        cx = (task_view["left"] + task_view["right"]) / 2
        cy = (task_view["top"] + task_view["bottom"]) / 2
        w = 12 * scale
        h = 10 * scale
        shift = 3 * scale
        stroke = max(1, int(round(1.5 * scale)))
        color = colorref(scene["foreground"])
        draw.rounded_rectangle(
            [cx - w / 2 - shift, cy - h / 2 - shift, cx + w / 2 - shift, cy + h / 2 - shift],
            radius=2,
            outline=color,
            width=stroke,
        )
        draw.rounded_rectangle(
            [cx - w / 2 + shift, cy - h / 2 + shift, cx + w / 2 + shift, cy + h / 2 + shift],
            radius=2,
            outline=color,
            width=stroke,
        )
    for index, rect in enumerate(scene["windows"]):
        title = titles[index] if index < len(titles) else f"Window {index + 1}"
        hovered = hover == f"window-{index}"
        active = index == 0
        if hovered or active:
            rounded(draw, rect, colorref(scene["hover"] if hovered else scene["muted"]), radius)
        icon = max(16, int(24 * scale))
        ix = rect["left"] + (rect["right"] - rect["left"] - icon) / 2
        iy = (rect["top"] + rect["bottom"] - icon) / 2
        draw.rounded_rectangle([ix, iy, ix + icon, iy + icon], radius=3, fill=colorref(scene["muted"]))
        draw.text((ix + icon / 2, iy + icon / 2), title[0], fill=colorref(scene["foreground"]), font=caption, anchor="mm")
        pip_w = max(8, int((16 if active else 8) * scale))
        pip_h = max(2, int(3 * scale))
        pip_left = (rect["left"] + rect["right"] - pip_w) / 2
        pip_bottom = rect["bottom"] - max(2, int(3 * scale))
        draw.rounded_rectangle(
            [pip_left, pip_bottom - pip_h, pip_left + pip_w, pip_bottom],
            radius=1,
            fill=accent if active else subtle,
        )
    overflow = scene.get("tray_overflow")
    if overflow:
        if hover in {"overflow", "overflow-open"}:
            rounded(draw, overflow, colorref(scene["hover"]), radius)
        draw_aa_glyph(
            image,
            overflow,
            lambda draw, rect, color, glyph_scale: draw_overflow_glyph(
                draw, rect, color, glyph_scale, open=hover == "overflow-open"
            ),
            colorref(scene["foreground"]),
            scale,
        )
    pill = scene.get("system_pill")
    if pill and hover == "system":
        rounded(draw, pill, colorref(scene["hover"]), radius)
    for rect in scene.get("system_icons", []):
        kind = rect.get("kind", "system")
        painter = {
            "network": draw_network_glyph,
            "volume": draw_volume_glyph,
            "battery": draw_battery_glyph,
        }.get(kind)
        if painter:
            draw_aa_glyph(image, rect, painter, colorref(scene["foreground"]), scale)
    if scene.get("pip"):
        pip = scene["pip"]
        draw.rounded_rectangle(
            [pip["left"], pip["top"], pip["right"] - 1, pip["bottom"] - 1],
            radius=max(1, int(2 * scale)),
            fill=colorref(scene["accent"]),
        )
    clock = scene["clock"]
    now = datetime.now(ZoneInfo("Asia/Taipei"))
    time_text = now.strftime("%H:%M")
    date_text = now.strftime("%Y/%m/%d")
    right = clock["right"]
    mid = (clock["top"] + clock["bottom"]) / 2
    draw.text((right, mid - int(8 * scale)), time_text, fill=colorref(scene["foreground"]), font=body, anchor="rm")
    draw.text((right, mid + int(8 * scale)), date_text, fill=subtle, font=caption, anchor="rm")
    show_desktop = scene.get("show_desktop")
    if show_desktop:
        inset = max(6, int(8 * scale))
        draw.line(
            [
                (show_desktop["left"], show_desktop["top"] + inset),
                (show_desktop["left"], show_desktop["bottom"] - inset),
            ],
            fill=colorref(scene["foreground"]),
            width=1,
        )


def main() -> int:
    out_dir = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "test-results" / "preview")
    out_dir.mkdir(parents=True, exist_ok=True)
    titles = ["記事本", "設定", "檔案總管"]
    shots = [
        ("taskbar-light-96.png", 1280, 96, False, None),
        ("taskbar-dark-96.png", 1280, 96, True, None),
        ("taskbar-light-hover.png", 1280, 96, False, "window-1"),
        ("taskbar-light-144.png", 1920, 144, False, None),
        ("taskbar-dark-144.png", 1920, 144, True, None),
        ("taskbar-dark-start-hover.png", 1280, 96, True, "start"),
        ("taskbar-dark-hover.png", 1280, 96, True, "window-1"),
        ("taskbar-light-overflow-hover.png", 1280, 96, False, "overflow"),
        ("taskbar-light-system-hover.png", 1280, 96, False, "system"),
    ]
    for name, width, dpi, dark, hover in shots:
        scene = dump_scene(width, dpi, len(titles), dark)
        render(scene, titles, hover, out_dir / name)
        print(out_dir / name)
    light = dump_scene(1280, 96, len(titles), False)
    render_overflow(light, out_dir / "taskbar-overflow-light.png")
    dark = dump_scene(1280, 96, len(titles), True)
    render_overflow(dark, out_dir / "taskbar-overflow-dark.png")
    print(out_dir / "taskbar-overflow-light.png")
    print(out_dir / "taskbar-overflow-dark.png")
    return 0


def render_overflow(scene: dict, out: Path) -> None:
    scale = scene["dpi"] / 96
    image = Image.new("RGB", (scene["width"], scene["height"] + int(220 * scale)), (18, 18, 20) if scene["dark"] else (232, 236, 240))
    bar = Image.new("RGB", (scene["width"], scene["height"]), colorref(scene["background"]))
    render_bar(scene, ["記事本", "設定", "檔案總管"], "overflow-open", bar)
    image.paste(bar, (0, image.height - scene["height"]))
    overflow = scene.get("tray_overflow")
    if overflow:
        draw = ImageDraw.Draw(image)
        panel_w = int(8 * 2 + 32 * 3 + 4 * 2)
        panel_h = int(8 * 2 + 32)
        center = (overflow["left"] + overflow["right"]) / 2
        left = int(center - panel_w / 2)
        top = image.height - scene["height"] + overflow["top"] - panel_h - int(8 * scale)
        shadow = Image.new("RGBA", image.size, (0, 0, 0, 0))
        shade = Image.new("RGBA", (panel_w, panel_h), (0, 0, 0, 70 if scene["dark"] else 50))
        mask = Image.new("L", (panel_w, panel_h), 0)
        ImageDraw.Draw(mask).rounded_rectangle([0, 0, panel_w - 1, panel_h - 1], radius=8, fill=255)
        shadow.paste(shade, (left + 1, top + 6), mask)
        shadow = shadow.filter(ImageFilter.GaussianBlur(10))
        image = Image.alpha_composite(image.convert("RGBA"), shadow).convert("RGB")
        draw = ImageDraw.Draw(image)
        stroke = tuple((b * 207 + s * 48) // 255 for b, s in zip(colorref(scene["background"]), colorref(scene["subtle"])))
        draw.rounded_rectangle(
            [left, top, left + panel_w, top + panel_h],
            radius=8,
            fill=colorref(scene["background"]),
            outline=stroke,
        )
        labels = ["OneDrive", "Teams", "Security"]
        caption = font(max(10, int(12 * scale)))
        for index, label in enumerate(labels):
            x = left + 8 + index * 36
            y = top + 8
            draw.rounded_rectangle([x, y, x + 32, y + 32], radius=4, fill=colorref(scene["muted"]))
            draw.text((x + 16, y + 16), label[0], fill=colorref(scene["foreground"]), font=caption, anchor="mm")
    image.save(out)


if __name__ == "__main__":
    raise SystemExit(main())
