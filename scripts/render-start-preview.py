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


def render(path: Path, dark: bool, query: str, focus: str, power_open: bool) -> None:
    width, height = 480, 640
    bg = (32, 32, 32) if dark else (243, 243, 243)
    fg = (243, 243, 243) if dark else (26, 26, 26)
    muted = (45, 45, 45) if dark else (229, 229, 229)
    hover = (62, 62, 62) if dark else (218, 218, 218)
    subtle = (180, 180, 180) if dark else (96, 96, 96)
    accent = (96, 165, 250) if dark else (0, 95, 184)
    stroke = (80, 80, 80) if dark else (200, 200, 200)
    image = Image.new("RGB", (width, height), bg)
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle([0, 0, width - 1, height - 1], radius=8, outline=stroke)
    body = font(14)
    caption = font(12)
    title = font(20)
    items = ["記事本", "設定", "檔案總管", "小算盤", "終端機", "相片", "時鐘", "郵件", "行事曆", "Microsoft Store"]
    searching = bool(query)
    if searching:
        items = [name for name in items if query.lower() in name.lower() or query in name]
        pinned, listed = [], items
    else:
        pinned, listed = items[:8], items[8:]
    search = [16, 16, 464, 56]
    draw.rounded_rectangle(search, radius=4, fill=muted, outline=accent if focus == "search" else muted, width=2)
    draw.text((28, 36), "⌕", fill=subtle, font=body, anchor="lm")
    draw.text((48, 36), query or "搜尋應用程式", fill=subtle if not query else fg, font=body, anchor="lm")
    y = 72
    if pinned:
        draw.text((16, y), "已釘選", fill=subtle, font=caption)
        y += 24
        for index, name in enumerate(pinned):
            col, row = index % 4, index // 4
            left = 16 + col * 112 + 8
            top = y + row * 104
            selected = focus == f"item-{index}"
            draw.rounded_rectangle([left, top, left + 96, top + 96], radius=4, fill=hover if selected else bg)
            draw.rounded_rectangle([left + 32, top + 12, left + 64, top + 44], radius=4, fill=muted)
            draw.text((left + 48, top + 28), name[0], fill=fg, font=body, anchor="mm")
            draw.text((left + 48, top + 72), name, fill=fg, font=caption, anchor="mm")
        y += 216
    if listed:
        draw.text((16, y), "搜尋結果" if searching else "所有應用程式", fill=subtle, font=caption)
        y += 24
        for index, name in enumerate(listed):
            visible = (0 if searching else 8) + index
            row = [16, y, 464, y + 40]
            selected = focus == f"item-{visible}"
            if selected:
                draw.rounded_rectangle(row, radius=4, fill=hover)
            draw.rounded_rectangle([28, y + 8, 52, y + 32], radius=4, fill=muted)
            draw.text((40, y + 20), name[0], fill=fg, font=caption, anchor="mm")
            draw.text((64, y + 20), name, fill=fg, font=body, anchor="lm")
            y += 40
    draw.rectangle([0, 584, 480, 640], fill=muted)
    draw.rounded_rectangle([16, 592, 240, 632], radius=4, fill=hover if focus == "user" else muted)
    draw.ellipse([20, 596, 52, 628], fill=accent)
    draw.text((36, 612), "U", fill=bg, font=body, anchor="mm")
    draw.text((60, 612), "shelltest", fill=fg, font=body, anchor="lm")
    draw.rounded_rectangle([424, 592, 464, 632], radius=4, fill=hover if focus == "power" else muted)
    draw.arc([432, 600, 456, 624], start=40, end=320, fill=fg, width=2)
    draw.line([(444, 598), (444, 610)], fill=fg, width=2)
    if power_open:
        menu = [264, 432, 464, 580]
        draw.rounded_rectangle(menu, radius=8, fill=bg, outline=stroke)
        labels = [("logoff", "登出"), ("restart", "重新啟動"), ("shutdown", "關機"), ("explorer", "開啟檔案總管")]
        my = 436
        for key, label in labels:
            row = [268, my, 460, my + 36]
            if focus == key:
                draw.rounded_rectangle(row, radius=4, fill=hover)
            draw.text((280, my + 18), label, fill=fg, font=body, anchor="lm")
            my += 36
    image.save(path)


def main() -> int:
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "test-results/start-preview")
    out.mkdir(parents=True, exist_ok=True)
    shots = [
        ("start-light.png", False, "", "search", False),
        ("start-dark.png", True, "", "search", False),
        ("start-search.png", False, "設", "item-0", False),
        ("start-power-menu.png", True, "", "shutdown", True),
    ]
    for name, dark, query, focus, power_open in shots:
        render(out / name, dark, query, focus, power_open)
        print(out / name)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
