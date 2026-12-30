use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC, SRCCOPY,
};

pub fn stroke_px(dpi: u32) -> f32 {
    rust_shell_core::glyph_stroke_px(dpi)
}

pub fn line(hdc: HDC, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: u32) {
    polyline(hdc, &[(x0, y0), (x1, y1)], width, color);
}

pub fn polyline(hdc: HDC, points: &[(f32, f32)], width: f32, color: u32) {
    if points.len() < 2 {
        return;
    }
    paint(hdc, bounds_of_points(points, width), color, |x, y| {
        let mut dist = f32::MAX;
        for pair in points.windows(2) {
            dist = dist.min(dist_to_segment(x, y, pair[0], pair[1]));
        }
        cover(dist, width)
    });
}

pub fn ellipse(hdc: HDC, cx: f32, cy: f32, radius: f32, width: f32, color: u32) {
    paint(
        hdc,
        bounds(cx - radius, cy - radius, cx + radius, cy + radius, width),
        color,
        |x, y| {
            let dist = ((x - cx).hypot(y - cy) - radius).abs();
            cover(dist, width)
        },
    );
}

pub fn arc(hdc: HDC, center: (f32, f32), radius: f32, sweep: (f32, f32), width: f32, color: u32) {
    let (cx, cy) = center;
    let (start, end) = sweep;
    paint(
        hdc,
        bounds(cx - radius, cy - radius, cx + radius, cy + radius, width),
        color,
        |x, y| {
            let dx = x - cx;
            let dy = y - cy;
            let dist = (dx.hypot(dy) - radius).abs();
            if in_sweep(dy.atan2(dx), start, end) {
                cover(dist, width)
            } else {
                let start_pt = (cx + radius * start.cos(), cy + radius * start.sin());
                let end_pt = (cx + radius * end.cos(), cy + radius * end.sin());
                cover(
                    (x - start_pt.0)
                        .hypot(y - start_pt.1)
                        .min((x - end_pt.0).hypot(y - end_pt.1)),
                    width,
                )
            }
        },
    );
}

pub fn fill_circle(hdc: HDC, cx: f32, cy: f32, radius: f32, color: u32) {
    paint(
        hdc,
        bounds(cx - radius, cy - radius, cx + radius, cy + radius, 1.0),
        color,
        |x, y| (0.5 - ((x - cx).hypot(y - cy) - radius)).clamp(0.0, 1.0),
    );
}

pub fn round_rect(hdc: HDC, rect: RECT, radius: f32, width: f32, color: u32) {
    round_rect_f(
        hdc,
        (
            rect.left as f32 + 0.5,
            rect.top as f32 + 0.5,
            rect.right as f32 - 0.5,
            rect.bottom as f32 - 0.5,
        ),
        radius,
        width,
        color,
    );
}

pub fn round_rect_f(hdc: HDC, rect: (f32, f32, f32, f32), radius: f32, width: f32, color: u32) {
    let (left, top, right, bottom) = rect;
    let radius = radius
        .max(0.0)
        .min((right - left).abs() / 2.0)
        .min((bottom - top).abs() / 2.0);
    paint(
        hdc,
        bounds(left, top, right, bottom, width),
        color,
        |x, y| {
            cover(
                dist_to_round_rect(x, y, left, top, right, bottom, radius),
                width,
            )
        },
    );
}

pub fn fill_round_rect_f(hdc: HDC, rect: (f32, f32, f32, f32), radius: f32, color: u32) {
    let (left, top, right, bottom) = rect;
    let radius = radius
        .max(0.0)
        .min((right - left).abs() / 2.0)
        .min((bottom - top).abs() / 2.0);
    paint(hdc, bounds(left, top, right, bottom, 1.0), color, |x, y| {
        let dist = signed_round_rect(x, y, left, top, right, bottom, radius);
        (0.5 - dist).clamp(0.0, 1.0)
    });
}

fn paint(hdc: HDC, area: RECT, color: u32, coverage: impl Fn(f32, f32) -> f32) {
    let width = (area.right - area.left).max(1);
    let height = (area.bottom - area.top).max(1);
    unsafe {
        let memory = CreateCompatibleDC(Some(hdc));
        if memory.is_invalid() {
            return;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = match CreateDIBSection(Some(hdc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bitmap) => bitmap,
            Err(_) => {
                let _ = DeleteDC(memory);
                return;
            }
        };
        if bits.is_null() {
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(memory);
            return;
        }
        let old = SelectObject(memory, bitmap.into());
        let _ = BitBlt(
            memory,
            0,
            0,
            width,
            height,
            Some(hdc),
            area.left,
            area.top,
            SRCCOPY,
        );
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, (width * height * 4) as usize);
        let src_r = (color & 255) as f32;
        let src_g = ((color >> 8) & 255) as f32;
        let src_b = ((color >> 16) & 255) as f32;
        for y in 0..height {
            for x in 0..width {
                let alpha = coverage(
                    area.left as f32 + x as f32 + 0.5,
                    area.top as f32 + y as f32 + 0.5,
                );
                if alpha <= 0.0 {
                    continue;
                }
                let index = ((y * width + x) * 4) as usize;
                pixels[index] = blend(pixels[index], src_b, alpha);
                pixels[index + 1] = blend(pixels[index + 1], src_g, alpha);
                pixels[index + 2] = blend(pixels[index + 2], src_r, alpha);
            }
        }
        let _ = BitBlt(
            hdc,
            area.left,
            area.top,
            width,
            height,
            Some(memory),
            0,
            0,
            SRCCOPY,
        );
        SelectObject(memory, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
    }
}

fn blend(dst: u8, src: f32, alpha: f32) -> u8 {
    (dst as f32 * (1.0 - alpha) + src * alpha)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn cover(dist: f32, width: f32) -> f32 {
    (width * 0.5 + 0.5 - dist).clamp(0.0, 1.0)
}

fn bounds(left: f32, top: f32, right: f32, bottom: f32, width: f32) -> RECT {
    let pad = width.ceil() as i32 + 2;
    RECT {
        left: left.floor() as i32 - pad,
        top: top.floor() as i32 - pad,
        right: right.ceil() as i32 + pad,
        bottom: bottom.ceil() as i32 + pad,
    }
}

fn bounds_of_points(points: &[(f32, f32)], width: f32) -> RECT {
    let mut left = f32::MAX;
    let mut top = f32::MAX;
    let mut right = f32::MIN;
    let mut bottom = f32::MIN;
    for &(x, y) in points {
        left = left.min(x);
        top = top.min(y);
        right = right.max(x);
        bottom = bottom.max(y);
    }
    bounds(left, top, right, bottom, width)
}

fn in_sweep(angle: f32, start: f32, end: f32) -> bool {
    let tau = std::f32::consts::TAU;
    let mut rel_a = angle - start;
    let mut rel_e = end - start;
    while rel_a < 0.0 {
        rel_a += tau;
    }
    while rel_e < 0.0 {
        rel_e += tau;
    }
    while rel_a >= tau {
        rel_a -= tau;
    }
    while rel_e >= tau {
        rel_e -= tau;
    }
    rel_a <= rel_e + 0.0001
}

fn dist_to_segment(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len2 = dx * dx + dy * dy;
    if len2 <= f32::EPSILON {
        return (x - a.0).hypot(y - a.1);
    }
    let t = (((x - a.0) * dx + (y - a.1) * dy) / len2).clamp(0.0, 1.0);
    (x - (a.0 + t * dx)).hypot(y - (a.1 + t * dy))
}

fn dist_to_round_rect(
    x: f32,
    y: f32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    radius: f32,
) -> f32 {
    signed_round_rect(x, y, left, top, right, bottom, radius).abs()
}

fn signed_round_rect(
    x: f32,
    y: f32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    radius: f32,
) -> f32 {
    let cx = (left + right) * 0.5;
    let cy = (top + bottom) * 0.5;
    let hx = (right - left) * 0.5 - radius;
    let hy = (bottom - top) * 0.5 - radius;
    let dx = (x - cx).abs() - hx;
    let dy = (y - cy).abs() - hy;
    let ox = dx.max(0.0);
    let oy = dy.max(0.0);
    ox.hypot(oy) + dx.max(dy).min(0.0) - radius
}
