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

from PIL import Image, ImageDraw, ImageFont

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


def render(scene: dict, titles: list[str], hover: str | None, out: Path) -> None:
    scale = scene["dpi"] / 96
    image = Image.new("RGB", (scene["width"], scene["height"]), colorref(scene["background"]))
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
    mark = max(5, int(6 * scale))
    gap = max(2, int(2 * scale))
    block = mark * 2 + gap
    left = start["left"] + (start["right"] - start["left"] - block) / 2
    top = start["top"] + (start["bottom"] - start["top"] - block) / 2
    accent = colorref(scene["accent"])
    for row in range(2):
        for col in range(2):
            x = left + col * (mark + gap)
            y = top + row * (mark + gap)
            draw.rounded_rectangle([x, y, x + mark, y + mark], radius=1, fill=accent)
    for index, rect in enumerate(scene["windows"]):
        title = titles[index] if index < len(titles) else f"Window {index + 1}"
        hovered = hover == f"window-{index}"
        active = index == 0
        if hovered or active:
            rounded(draw, rect, colorref(scene["hover"] if hovered else scene["muted"]), radius)
        icon = max(16, int(20 * scale))
        ix = rect["left"] + int(8 * scale)
        iy = (rect["top"] + rect["bottom"] - icon) / 2
        draw.rounded_rectangle([ix, iy, ix + icon, iy + icon], radius=3, fill=colorref(scene["muted"]))
        draw.text((ix + icon / 2, iy + icon / 2), title[0], fill=colorref(scene["foreground"]), font=caption, anchor="mm")
        draw.text(
            (rect["left"] + int(32 * scale), (rect["top"] + rect["bottom"]) / 2),
            title,
            fill=colorref(scene["foreground"]),
            font=body,
            anchor="lm",
        )
    for rect in scene.get("tray", []):
        draw.rounded_rectangle(
            [rect["left"], rect["top"], rect["right"] - 1, rect["bottom"] - 1],
            radius=3,
            fill=colorref(scene["muted"]),
        )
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
    desktop = Image.new("RGB", (scene["width"], scene["height"] + int(220 * scale)), (18, 18, 20) if scene["dark"] else (232, 236, 240))
    desktop.paste(image, (0, desktop.height - scene["height"]))
    desktop.save(out)


def main() -> int:
    out_dir = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "test-results" / "preview")
    out_dir.mkdir(parents=True, exist_ok=True)
    titles = ["記事本", "設定", "檔案總管"]
    shots = [
        ("taskbar-light-96.png", 1280, 96, False, None),
        ("taskbar-dark-96.png", 1280, 96, True, None),
        ("taskbar-light-hover.png", 1280, 96, False, "window-1"),
        ("taskbar-light-144.png", 1920, 144, False, None),
        ("taskbar-dark-start-hover.png", 1280, 96, True, "start"),
        ("taskbar-dark-hover.png", 1280, 96, True, "window-1"),
    ]
    for name, width, dpi, dark, hover in shots:
        scene = dump_scene(width, dpi, len(titles), dark)
        render(scene, titles, hover, out_dir / name)
        print(out_dir / name)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
