#!/usr/bin/env python3
"""Host preview of two taskbars at different DPI."""

from pathlib import Path
import sys
from PIL import Image, ImageDraw, ImageFont

FONT = "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc"


def font(size: int):
    if Path(FONT).exists():
        return ImageFont.truetype(FONT, size)
    return ImageFont.load_default()


def bar(draw, x, y, width, height, scale, label):
    draw.rectangle([x, y, x + width, y + height], fill=(243, 243, 243))
    pad = int(12 * scale)
    btn = int(40 * scale)
    top = y + (height - btn) // 2
    draw.rounded_rectangle([x + pad, top, x + pad + int(72 * scale), top + btn], radius=max(3, int(4 * scale)), fill=(229, 229, 229))
    draw.text((x + pad + int(36 * scale), top + btn / 2), "開始", fill=(26, 26, 26), font=font(max(12, int(14 * scale))), anchor="mm")
    draw.text((x + width - pad, top + btn / 2), label, fill=(26, 26, 26), font=font(max(12, int(14 * scale))), anchor="rm")


def main() -> int:
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "test-results/multimon")
    out.mkdir(parents=True, exist_ok=True)
    image = Image.new("RGB", (1280, 420), (232, 236, 240))
    draw = ImageDraw.Draw(image)
    bar(draw, 20, 140, 600, 48, 1.0, "96 DPI  17:22")
    bar(draw, 660, 128, 600, 72, 1.5, "144 DPI  17:22")
    path = out / "multimon-dpi.png"
    image.save(path)
    print(path)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
