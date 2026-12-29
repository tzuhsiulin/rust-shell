#!/usr/bin/env python3
"""Render host previews of the Start popup from the same metrics as start_scene."""

from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

FONT = "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc"


def font(size: int):
    if Path(FONT).exists():
        return ImageFont.truetype(FONT, size)
    return ImageFont.load_default()


def render(path: Path, dark: bool, query: str, focus: str) -> None:
    width, height = 360, 520
    bg = (32, 32, 32) if dark else (243, 243, 243)
    fg = (243, 243, 243) if dark else (26, 26, 26)
    muted = (45, 45, 45) if dark else (229, 229, 229)
    hover = (62, 62, 62) if dark else (218, 218, 218)
    image = Image.new("RGB", (width, height), bg)
    draw = ImageDraw.Draw(image)
    body = font(14)
    items = ["記事本", "設定", "檔案總管", "小算盤"]
    if query:
        items = [name for name in items if query.lower() in name.lower() or query in name]
    search = [16, 16, 344, 56]
    draw.rounded_rectangle(search, radius=4, fill=hover if focus == "search" else muted)
    draw.text((28, 36), query or "搜尋應用程式", fill=fg, font=body, anchor="lm")
    y = 68
    for index, name in enumerate(items):
        row = [16, y, 344, y + 36]
        selected = focus == f"item-{index}"
        draw.rounded_rectangle(row, radius=4, fill=hover if selected else muted)
        draw.text((28, y + 18), name, fill=fg, font=body, anchor="lm")
        y += 40
    actions = [("logoff", "登出"), ("restart", "重新啟動"), ("shutdown", "關機"), ("explorer", "開啟檔案總管")]
    y = 520 - 16 - 40 * 4
    for key, label in actions:
        row = [16, y, 344, y + 36]
        draw.rounded_rectangle(row, radius=4, fill=hover if focus == key else muted)
        draw.text((28, y + 18), label, fill=fg, font=body, anchor="lm")
        y += 40
    image.save(path)


def main() -> int:
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "test-results/start-preview")
    out.mkdir(parents=True, exist_ok=True)
    shots = [
        ("start-light.png", False, "", "search"),
        ("start-dark.png", True, "", "search"),
        ("start-search.png", False, "設", "item-0"),
        ("start-power-focus.png", True, "", "shutdown"),
    ]
    for name, dark, query, focus in shots:
        render(out / name, dark, query, focus)
        print(out / name)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
