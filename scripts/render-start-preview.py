#!/usr/bin/env python3
"""Render host previews of the Start popup from the same metrics as start_scene."""

from __future__ import annotations

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

FONT = "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc"
JUMP_FONT = "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"
JUMP_BOLD = "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc"
JUMP_FONT_FALLBACK = "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf"
JUMP_TTC_INDEX = 3
LATIN_FONT = "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf"
LATIN_BOLD = "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf"
JUMP_SIZE = 24
JUMP_KEY_HEIGHT = 40
APPS = [
    "記事本",
    "設定",
    "檔案總管",
    "小算盤",
    "終端機",
    "相片",
    "時鐘",
    "郵件",
    "行事曆",
    "Microsoft Store",
    "工作管理員",
    "控制台",
    "命令提示字元",
    "錄音機",
    "剪取工具",
    "Sticky Notes",
    "WordPad",
    "步驟錄製",
    "小畫家",
    "字元對應表",
    "遠端桌面",
    "工作排程器",
    "磁碟清理",
    "資源監視器",
]


def font(size: int):
    if Path(FONT).exists():
        return ImageFont.truetype(FONT, size)
    return ImageFont.load_default()


ICON_COLORS = [
    (0, 95, 184),
    (16, 124, 16),
    (196, 43, 28),
    (136, 23, 152),
    (0, 99, 117),
    (202, 80, 16),
    (73, 130, 5),
    (0, 120, 212),
]


def draw_app_icon(draw: ImageDraw.ImageDraw, box: list[int], name: str) -> None:
    left, top, right, bottom = box
    color = ICON_COLORS[sum(ord(ch) for ch in name) % len(ICON_COLORS)]
    radius = max(3, (right - left) // 6)
    draw.rounded_rectangle(box, radius=radius, fill=color)
    cx = (left + right) / 2
    cy = (top + bottom) / 2
    mark = max(4, (right - left) // 4)
    draw.rounded_rectangle([cx - mark, cy - mark, cx + mark, cy + mark], radius=2, fill=(255, 255, 255))


def jump_font(size: int, bold: bool = False, latin: bool = False):
    if latin:
        path = LATIN_BOLD if bold else LATIN_FONT
        if Path(path).exists():
            return ImageFont.truetype(path, size)
        return font(size)
    path = JUMP_BOLD if bold else JUMP_FONT
    if Path(path).exists():
        return ImageFont.truetype(path, size, index=JUMP_TTC_INDEX)
    if Path(JUMP_FONT_FALLBACK).exists():
        return ImageFont.truetype(JUMP_FONT_FALLBACK, size)
    return font(size)


def glyph_image(face, ch: str) -> Image.Image:
    image = Image.new("L", (48, 48), 0)
    ImageDraw.Draw(image).text((24, 24), ch, fill=255, font=face, anchor="mm")
    return image


def glyph_signature(face, ch: str) -> bytes:
    return glyph_image(face, ch).tobytes()


def inner_ink(image: Image.Image) -> int:
    pixels = image.load()
    xs = []
    ys = []
    for y in range(image.height):
        for x in range(image.width):
            if pixels[x, y] > 32:
                xs.append(x)
                ys.append(y)
    if not xs:
        return 0
    inset = 2
    ink = 0
    for y in range(min(ys) + inset, max(ys) - inset + 1):
        for x in range(min(xs) + inset, max(xs) - inset + 1):
            if pixels[x, y] > 32:
                ink += 1
    return ink


def assert_bopomofo_glyphs(face) -> None:
    tofu = glyph_signature(face, "\uFFFF")
    missing = [ch for ch in ZHUYIN_JUMP if glyph_signature(face, ch) == tofu]
    if missing:
        raise SystemExit(f"jump font missing Bopomofo glyphs: {''.join(missing)}")
    ri = glyph_image(face, "ㄖ")
    if ri.tobytes() == tofu:
        raise SystemExit("jump font rendered U+3116 as tofu")
    hollow = glyph_image(face, "口")
    if ri.tobytes() == hollow.tobytes():
        raise SystemExit("jump font rendered U+3116 as a hollow square")
    if inner_ink(ri) <= inner_ink(hollow):
        raise SystemExit("U+3116 is missing the inner stroke that separates it from a hollow square")
    assert_ri_readable_at_key_size(face)


def blend_rgb(
    base: tuple[int, int, int], over: tuple[int, int, int], alpha: int
) -> tuple[int, int, int]:
    return tuple((b * (255 - alpha) + o * alpha) // 255 for b, o in zip(base, over))


def painted_ri_key(face, dark: bool, empty: bool) -> Image.Image:
    muted = (45, 45, 45) if dark else (229, 229, 229)
    fg = (243, 243, 243) if dark else (26, 26, 26)
    color = blend_rgb(muted, fg, 97 if empty else 230)
    image = Image.new("RGB", (56, JUMP_KEY_HEIGHT), muted)
    ImageDraw.Draw(image).text(
        (28, JUMP_KEY_HEIGHT / 2), "ㄖ", fill=color, font=face, anchor="mm"
    )
    return image


def key_inner_ink(image: Image.Image, dark: bool) -> int:
    gray = image.convert("L")
    pixels = gray.load()
    bg = 45 if dark else 229
    xs = []
    ys = []
    for y in range(gray.height):
        for x in range(gray.width):
            if abs(pixels[x, y] - bg) > 18:
                xs.append(x)
                ys.append(y)
    if not xs:
        return 0
    inset = 3
    ink = 0
    for y in range(min(ys) + inset, max(ys) - inset + 1):
        for x in range(min(xs) + inset, max(xs) - inset + 1):
            if abs(pixels[x, y] - bg) > 18:
                ink += 1
    return ink


def assert_ri_readable_at_key_size(face) -> None:
    for dark in (False, True):
        for empty in (False, True):
            key = painted_ri_key(face, dark, empty)
            if key_inner_ink(key, dark) < 4:
                theme = "dark" if dark else "light"
                weight = "empty" if empty else "enabled"
                raise SystemExit(
                    f"U+3116 inner stroke is not readable at jump-grid size on the {theme} {weight} key"
                )


def draw_search_glyph(draw: ImageDraw.ImageDraw, box: list[int], color: tuple[int, int, int]) -> None:
    left, top, right, bottom = box
    cx = (left + right) // 2 - 1
    cy = (top + bottom) // 2 - 1
    draw.ellipse([cx - 6, cy - 6, cx + 6, cy + 6], outline=color, width=2)
    draw.line([(cx + 5, cy + 5), (cx + 10, cy + 10)], fill=color, width=2)


def wrap_tile_label(name: str, width: int, face) -> tuple[str, str | None]:
    def measure(text: str) -> float:
        return draw_textlength(text, face)

    if measure(name) <= width:
        return name, None
    words = name.split()
    if len(words) <= 1:
        return split_wide_word(name, width, measure)
    first = ""
    consumed = 0
    for index, word in enumerate(words):
        candidate = word if not first else f"{first} {word}"
        if measure(candidate) <= width:
            first = candidate
            consumed = index + 1
        else:
            break
    if consumed == 0:
        head, tail = split_wide_word(words[0], width, measure)
        rest = " ".join(part for part in [tail or "", " ".join(words[1:])] if part)
        return head, rest or None
    rest = " ".join(words[consumed:])
    return first, rest or None


def split_wide_word(word: str, width: int, measure) -> tuple[str, str | None]:
    take = 1
    for index in range(1, len(word) + 1):
        if measure(word[:index]) > width:
            break
        take = index
    rest = word[take:]
    return word[:take], rest or None


def draw_textlength(text: str, face) -> float:
    dummy = ImageDraw.Draw(Image.new("RGB", (1, 1)))
    return dummy.textlength(text, font=face)


def draw_tile_label(draw: ImageDraw.ImageDraw, box: list[int], name: str, color, face) -> None:
    left, top, right, bottom = box
    width = right - left
    first, rest = wrap_tile_label(name, width, face)
    lines = [first]
    if rest:
        clipped = rest
        if draw.textlength(clipped, font=face) > width:
            while clipped and draw.textlength(clipped + "…", font=face) > width:
                clipped = clipped[:-1]
            clipped = (clipped + "…") if clipped else "…"
        lines.append(clipped)
    line_h = 14
    total = line_h * len(lines)
    y = top + max(0, (bottom - top - total) // 2)
    for line in lines:
        draw.text(((left + right) / 2, y + line_h / 2), line, fill=color, font=face, anchor="mm")
        y += line_h


def draw_power_glyph(draw: ImageDraw.ImageDraw, box: list[int], color: tuple[int, int, int]) -> None:
    left, top, right, bottom = box
    cx = (left + right) // 2
    cy = (top + bottom) // 2 + 1
    draw.arc([cx - 7, cy - 6, cx + 7, cy + 8], start=40, end=320, fill=color, width=2)
    draw.line([(cx, cy - 9), (cx, cy - 1)], fill=color, width=2)


ZHUYIN = {
    "記": "ㄐ", "設": "ㄕ", "檔": "ㄉ", "小": "ㄒ", "終": "ㄓ", "相": "ㄒ", "時": "ㄕ",
    "郵": "ㄧ", "行": "ㄒ", "工": "ㄍ", "控": "ㄎ", "命": "ㄇ", "錄": "ㄌ", "剪": "ㄐ",
    "步": "ㄅ", "畫": "ㄏ", "字": "ㄗ", "遠": "ㄩ", "磁": "ㄘ", "資": "ㄗ",
}
ZHUYIN_ORDER = "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙㄧㄨㄩㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤㄥㄦ"
ZHUYIN_JUMP = "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙㄧㄨㄩ"


def group_all_apps(names: list[str]) -> list[tuple[str, list[str]]]:
    buckets: dict[str, list[str]] = {}
    for name in names:
        first = name[0]
        if first.isascii() and first.isalpha():
            key = first.upper()
        else:
            key = ZHUYIN.get(first, "#")
        buckets.setdefault(key, []).append(name)
        buckets[key].sort(key=str.lower)
    latin = sorted((key, buckets[key]) for key in buckets if key.isascii())
    zhuyin = sorted(
        ((key, buckets[key]) for key in buckets if key in ZHUYIN_ORDER),
        key=lambda item: ZHUYIN_ORDER.index(item[0]),
    )
    other = [(key, buckets[key]) for key in buckets if key == "#"]
    return latin + zhuyin + other


def panel_metrics(query: str) -> tuple[int, list[str], list[str], list[str]]:
    searching = bool(query)
    items = [name for name in APPS if (not searching) or query.lower() in name.lower() or query in name]
    if searching:
        pinned, recommended, listed = [], [], items
    else:
        pinned, rest = items[:12], items[12:]
        recommended, listed = [], rest
    y = 16 + 40 + 16
    if pinned:
        y += 20 + 8
        rows = (len(pinned) + 3) // 4
        y += rows * 96 + max(rows - 1, 0) * 8 + 16
    else:
        y = 16 + 40 + 12
    if recommended:
        rec_rows = (len(recommended) + 1) // 2
        y += 20 + 4 + rec_rows * 40 + 12
    if searching and listed:
        y += 20 + 4 + len(listed) * 40
    height = min(640, max(192, y + 16 + 56))
    return height, pinned, recommended, listed


def render_panel(
    dark: bool,
    query: str,
    focus: str,
    power_open: bool,
    all_apps: bool = False,
    jump_open: bool = False,
    scrollbar: str = "hidden",
) -> Image.Image:
    if all_apps:
        query = ""
    width, height, pinned, recommended, listed = (480, *panel_metrics(query))
    if all_apps:
        height = 640
        listed = sorted(APPS, key=str.lower)
        pinned, recommended = [], []
    bg = (44, 44, 44) if dark else (243, 243, 243)
    fg = (243, 243, 243) if dark else (26, 26, 26)
    muted = (56, 56, 56) if dark else (229, 229, 229)
    hover = (64, 64, 64) if dark else (218, 218, 218)
    subtle = (200, 200, 200) if dark else (96, 96, 96)
    placeholder = (158, 158, 158) if dark else (95, 95, 95)
    accent = (96, 165, 250) if dark else (0, 95, 184)
    stroke = (92, 92, 98) if dark else (188, 190, 196)
    image = Image.new("RGBA", (width, height), (*bg, 255))
    draw = ImageDraw.Draw(image)
    body = font(14)
    caption = font(12)
    jump = jump_font(JUMP_SIZE)
    jump_strong = jump_font(JUMP_SIZE, bold=True)
    jump_latin = jump_font(JUMP_SIZE, latin=True)
    jump_latin_strong = jump_font(JUMP_SIZE, bold=True, latin=True)
    assert_bopomofo_glyphs(jump)
    assert_bopomofo_glyphs(jump_strong)
    searching = bool(query)
    search = [16, 16, 464, 56]
    search_fill = (255, 255, 255) if not dark else (50, 50, 50)
    search_stroke = (229, 229, 229) if not dark else (58, 58, 58)
    draw.rounded_rectangle(search, radius=4, fill=search_fill, outline=search_stroke, width=1)
    if focus == "search":
        draw.rectangle([20, 54, 460, 56], fill=accent)
    draw_search_glyph(draw, [28, 24, 48, 48], subtle)
    draw.text((54, 36), query or "搜尋應用程式", fill=placeholder if not query else fg, font=body, anchor="lm")
    y = 72
    visible = 0
    if pinned:
        draw.text((16, y), "已釘選", fill=subtle, font=caption)
        pill = [328, y - 4, 464, y + 28]
        draw.rounded_rectangle(pill, radius=16, fill=hover if focus == "all-apps" else muted)
        draw.text((344, y + 12), "所有應用程式", fill=fg, font=caption, anchor="lm")
        draw.line([(444, y + 6), (450, y + 12), (444, y + 18)], fill=fg, width=2)
        y += 28
        for index, name in enumerate(pinned):
            col, row = index % 4, index // 4
            left = 16 + col * 112 + 8
            top = y + row * 88
            selected = focus == f"item-{index}"
            draw.rounded_rectangle([left, top, left + 96, top + 96], radius=4, fill=hover if selected else bg)
            icon = [left + 28, top + 8, left + 68, top + 48]
            draw_app_icon(draw, icon, name)
            draw_tile_label(draw, [left + 4, top + 52, left + 92, top + 92], name, fg, caption)
        rows = (len(pinned) + 3) // 4
        y += rows * 96 + max(rows - 1, 0) * 8 + 16
        visible = len(pinned)
    if recommended:
        draw.text((16, y), "推薦", fill=subtle, font=caption)
        y += 24
        rec_w = 112 * 2 - 16
        for index, name in enumerate(recommended):
            col, row_i = index % 2, index // 2
            left = 16 + (col * 2) * 112 + 8
            top = y + row_i * 40
            selected = focus == f"item-{visible}"
            row = [left, top, left + rec_w, top + 40]
            if selected:
                draw.rounded_rectangle(row, radius=4, fill=hover)
            icon_left = left + 28
            draw_app_icon(draw, [icon_left, top + 8, icon_left + 24, top + 32], name)
            draw.text((left + 60, top + 20), name, fill=fg, font=body, anchor="lm")
            visible += 1
        y += ((len(recommended) + 1) // 2) * 40 + 12
    if all_apps:
        back = [16, y, 104, y + 32]
        draw.rounded_rectangle(back, radius=16, fill=hover if focus == "back" else muted)
        draw.line([(28, y + 10), (22, y + 16), (28, y + 22)], fill=fg, width=2)
        draw.text((36, y + 16), "返回", fill=fg, font=body, anchor="lm")
        y += 36
        grouped = group_all_apps(listed)
        content_top = y
        if jump_open:
            latin = [chr(code) for code in range(ord("A"), ord("Z") + 1)] + ["#"]
            present = {header for header, _ in grouped}
            zhuyin = list(ZHUYIN_JUMP)
            cols = 8
            key_h = JUMP_KEY_HEIGHT
            inset = 8
            cell_w = (464 - 16 - inset * 2) // cols
            latin_rows = (len(latin) + cols - 1) // cols
            zhuyin_rows = (len(zhuyin) + cols - 1) // cols
            panel_h = inset * 2 + latin_rows * key_h + 9 + zhuyin_rows * key_h
            panel = [16, y, 464, y + panel_h]
            shadow = Image.new("RGBA", image.size, (0, 0, 0, 0))
            shade = Image.new("RGBA", (panel[2] - panel[0], panel[3] - panel[1]), (0, 0, 0, 70 if dark else 46))
            mask = Image.new("L", shade.size, 0)
            ImageDraw.Draw(mask).rounded_rectangle([0, 0, shade.size[0] - 1, shade.size[1] - 1], radius=8, fill=255)
            shadow.paste(shade, (panel[0] + 1, panel[1] + 4), mask)
            shadow = shadow.filter(ImageFilter.GaussianBlur(8))
            image = Image.alpha_composite(image, shadow)
            draw = ImageDraw.Draw(image)
            draw.rounded_rectangle(panel, radius=8, fill=muted, outline=stroke)
            empty = blend_rgb(muted, fg, 97)
            enabled = blend_rgb(muted, fg, 230)
            def paint_keys(labels: list[str], origin_y: int) -> None:
                for index, label in enumerate(labels):
                    col, row = index % cols, index // cols
                    left = 16 + inset + col * cell_w
                    top = origin_y + row * key_h
                    active = label in present
                    if active and focus == f"jump-{label}":
                        draw.rounded_rectangle([left + 2, top + 2, left + cell_w - 2, top + key_h - 2], radius=4, fill=hover)
                    color = enabled if active else empty
                    latin = label.isascii()
                    if latin:
                        face = jump_latin_strong if active else jump_latin
                    else:
                        face = jump_strong if active else jump
                    draw.text(
                        (left + cell_w / 2, top + key_h / 2),
                        label,
                        fill=color,
                        font=face,
                        anchor="mm",
                    )
            paint_keys(latin, y + inset)
            divider_y = y + inset + latin_rows * key_h + 4
            draw.line([(24, divider_y), (456, divider_y)], fill=stroke, width=1)
            paint_keys(zhuyin, divider_y + 5)
        else:
            for header, names in grouped:
                if y + 28 > height - 56 - 8:
                    break
                if focus == f"header-{header}":
                    draw.rounded_rectangle([16, y, 456, y + 28], radius=4, fill=hover)
                draw.text((24, y + 14), header, fill=subtle, font=caption, anchor="lm")
                y += 28
                for name in names:
                    if y + 40 > height - 56 - 8:
                        break
                    draw_app_icon(draw, [28, y + 8, 52, y + 32], name)
                    draw.text((64, y + 20), name, fill=fg, font=body, anchor="lm")
                    y += 40
            if scrollbar != "hidden":
                bar_w = 6 if scrollbar == "hover" else 2
                draw.rounded_rectangle(
                    [472 - bar_w, content_top, 472, content_top + 80],
                    radius=max(1, bar_w // 2),
                    fill=subtle,
                )
    elif searching and listed:
        draw.text((16, y), "搜尋結果", fill=subtle, font=caption)
        y += 24
        for name in listed:
            if y + 40 > height - 56 - 8:
                break
            selected = focus == f"item-{visible}"
            row = [16, y, 464, y + 40]
            if selected:
                draw.rounded_rectangle(row, radius=4, fill=hover)
            draw_app_icon(draw, [28, y + 8, 52, y + 32], name)
            draw.text((64, y + 20), name, fill=fg, font=body, anchor="lm")
            y += 40
            visible += 1
    footer_top = height - 56
    draw.rectangle([0, footer_top, width, height], fill=muted)
    hit_top = footer_top + 8
    draw.rounded_rectangle([16, hit_top, 240, hit_top + 40], radius=4, fill=hover if focus == "user" else muted)
    draw.ellipse([20, hit_top + 4, 52, hit_top + 36], fill=accent)
    draw.text((36, hit_top + 20), "U", fill=bg, font=body, anchor="mm")
    draw.text((60, hit_top + 20), "shelltest", fill=fg, font=body, anchor="lm")
    power = [424, hit_top, 464, hit_top + 40]
    draw.rounded_rectangle(power, radius=4, fill=hover if focus in {"power", "shutdown"} else muted)
    draw_power_glyph(draw, power, fg)
    if power_open:
        menu_bottom = footer_top - 4
        menu_top = menu_bottom - 152
        menu = [264, menu_top, 464, menu_bottom]
        draw.rounded_rectangle(menu, radius=8, fill=bg, outline=stroke)
        labels = [("logoff", "登出"), ("restart", "重新啟動"), ("shutdown", "關機"), ("explorer", "開啟檔案總管")]
        my = menu_top + 4
        for key, label in labels:
            row = [268, my, 460, my + 36]
            if focus == key:
                draw.rounded_rectangle(row, radius=4, fill=hover)
            draw.text((280, my + 18), label, fill=fg, font=body, anchor="lm")
            my += 36
    mask = Image.new("L", (width, height), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, width - 1, height - 1], radius=8, fill=255)
    image.putalpha(mask)
    stroke_layer = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    ImageDraw.Draw(stroke_layer).rounded_rectangle([0, 0, width - 1, height - 1], radius=8, outline=(*stroke, 255))
    image = Image.alpha_composite(image, stroke_layer)
    return image


def crop_ri_key(source: Path, dest: Path) -> None:
    image = Image.open(source)
    pad = 28
    panel_y = 16 + 40 + 12 + 36
    inset = 8
    cols = 8
    cell_w = (464 - 16 - inset * 2) // cols
    latin_rows = 4
    divider_y = panel_y + inset + latin_rows * JUMP_KEY_HEIGHT + 4
    zhuyin_top = divider_y + 5
    index = ZHUYIN_JUMP.index("ㄖ")
    col, row = index % cols, index // cols
    left = 16 + inset + col * cell_w
    top = zhuyin_top + row * JUMP_KEY_HEIGHT
    crop = image.crop(
        (
            pad + left,
            pad + top,
            pad + left + cell_w,
            pad + top + JUMP_KEY_HEIGHT,
        )
    )
    crop.save(dest)
    print(dest)


def compose_preview(panel: Image.Image, dark: bool) -> Image.Image:
    pad = 28
    canvas = Image.new("RGB", (panel.width + pad * 2, panel.height + pad * 2), (32, 36, 44) if dark else (92, 122, 156))
    shadow = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    shade = Image.new("RGBA", panel.size, (0, 0, 0, 90 if dark else 70))
    shadow.paste(shade, (pad + 2, pad + 8), panel.split()[-1])
    shadow = shadow.filter(ImageFilter.GaussianBlur(12))
    canvas = Image.alpha_composite(canvas.convert("RGBA"), shadow)
    canvas.paste(panel, (pad, pad), panel)
    return canvas.convert("RGB")


def win11_reference(dark: bool) -> Image.Image:
    width, height = 480, 640
    bg = (32, 32, 32) if dark else (243, 243, 243)
    fg = (243, 243, 243) if dark else (26, 26, 26)
    muted = (45, 45, 45) if dark else (229, 229, 229)
    subtle = (180, 180, 180) if dark else (96, 96, 96)
    image = Image.new("RGB", (width, height), bg)
    draw = ImageDraw.Draw(image)
    caption = font(12)
    body = font(14)
    draw.rounded_rectangle([0, 0, width - 1, height - 1], radius=8, outline=(80, 80, 80) if dark else (200, 200, 200))
    draw.rounded_rectangle([24, 24, 456, 60], radius=4, fill=muted)
    draw_search_glyph(draw, [36, 30, 56, 54], subtle)
    draw.text((64, 42), "搜尋應用程式、設定和文件", fill=subtle, font=body, anchor="lm")
    draw.text((24, 80), "已釘選", fill=subtle, font=caption)
    names = ["Edge", "Word", "Excel", "Store", "相片", "設定"]
    for index, name in enumerate(names * 3):
        col, row = index % 6, index // 6
        left = 24 + col * 72
        top = 108 + row * 88
        draw.rounded_rectangle([left + 16, top, left + 56, top + 40], radius=4, fill=muted)
        draw.text((left + 36, top + 20), name[0], fill=fg, font=caption, anchor="mm")
        draw.text((left + 36, top + 56), name, fill=fg, font=caption, anchor="mm")
    draw.text((24, 380), "推薦", fill=subtle, font=caption)
    for index, name in enumerate(["記事本", "郵件", "行事曆", "終端機"]):
        col, row = index % 2, index // 2
        left = 24 + col * 216
        top = 408 + row * 52
        draw.rounded_rectangle([left, top, left + 204, top + 44], radius=4, fill=muted)
        draw.rounded_rectangle([left + 8, top + 8, left + 36, top + 36], radius=4, fill=bg)
        draw.text((left + 48, top + 22), name, fill=fg, font=body, anchor="lm")
    draw.rectangle([0, 584, 480, 640], fill=muted)
    draw.ellipse([24, 596, 56, 628], fill=(0, 95, 184) if not dark else (96, 165, 250))
    draw.text((68, 612), "使用者", fill=fg, font=body, anchor="lm")
    draw_power_glyph(draw, [424, 592, 464, 632], fg)
    return image


def render(
    path: Path,
    dark: bool,
    query: str,
    focus: str,
    power_open: bool,
    all_apps: bool = False,
    jump_open: bool = False,
    scrollbar: str = "hidden",
) -> None:
    compose_preview(
        render_panel(dark, query, focus, power_open, all_apps, jump_open, scrollbar),
        dark,
    ).save(path)


def render_compare(path: Path, dark: bool) -> None:
    ours = compose_preview(render_panel(dark, "", "search", False), dark)
    reference = win11_reference(dark)
    gap = 24
    header = 36
    canvas = Image.new(
        "RGB",
        (ours.width + reference.width + gap * 3, max(ours.height, reference.height + 56) + header + gap),
        (24, 24, 24) if dark else (248, 248, 248),
    )
    draw = ImageDraw.Draw(canvas)
    caption = font(14)
    fg = (243, 243, 243) if dark else (26, 26, 26)
    draw.text((gap, 12), "Windows 11 Start 結構參考", fill=fg, font=caption)
    draw.text((gap * 2 + reference.width, 12), "rust-shell Start", fill=fg, font=caption)
    canvas.paste(reference, (gap, header))
    canvas.paste(ours, (gap * 2 + reference.width, header + 28))
    canvas.save(path)


def main() -> int:
    out = Path(sys.argv[1] if len(sys.argv) > 1 else "test-results/start-preview")
    out.mkdir(parents=True, exist_ok=True)
    shots = [
        ("start-light.png", False, "", "search", False, False, "hidden"),
        ("start-dark.png", True, "", "search", False, False, "hidden"),
        ("start-search.png", False, "設", "item-0", False, False, "hidden"),
        ("start-power-menu.png", True, "", "shutdown", True, False, "hidden"),
        ("start-all-apps.png", False, "", "back", False, False, "hidden"),
        ("start-all-apps-dark.png", True, "", "back", False, False, "hidden"),
        ("start-all-apps-scroll.png", False, "", "back", False, False, "idle"),
        ("start-all-apps-scroll-hover.png", False, "", "back", False, False, "hover"),
        ("start-all-apps-jump.png", False, "", "jump-M", False, True, "hidden"),
        ("start-all-apps-jump-dark.png", True, "", "jump-M", False, True, "hidden"),
    ]
    for name, dark, query, focus, power_open, jump_open, scrollbar in shots:
        render(
            out / name,
            dark,
            query,
            focus,
            power_open,
            all_apps=name.startswith("start-all-apps"),
            jump_open=jump_open,
            scrollbar=scrollbar,
        )
        print(out / name)
        if jump_open:
            crop_ri_key(out / name, out / name.replace(".png", "-ri-key.png"))
    render_compare(out / "start-vs-win11-light.png", False)
    render_compare(out / "start-vs-win11-dark.png", True)
    print(out / "start-vs-win11-light.png")
    print(out / "start-vs-win11-dark.png")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
