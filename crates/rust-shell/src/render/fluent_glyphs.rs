//! Segoe Fluent Icons tray glyphs via GDI text.
//!
//! Hand-drawn GDI pens stair-step. DirectWrite kept the Fluent look, but the
//! factories stayed resident and raised idle working set. This path draws the
//! same Fluent codepoints with DrawTextW and a cached HFONT.

use std::cell::RefCell;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, DrawTextW, GetTextFaceW, SelectObject, SetBkMode, SetTextColor,
    ANTIALIASED_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE,
    DT_VCENTER, FF_DONTCARE, FW_NORMAL, HDC, HFONT, OUT_TT_PRECIS, TRANSPARENT,
};

pub const GLYPH_WIFI: u32 = 0xE701;
pub const GLYPH_VOLUME: u32 = 0xE767;
pub const GLYPH_BATTERY: u32 = 0xE83F;
pub const GLYPH_CHEVRON_UP: u32 = 0xE70E;
pub const GLYPH_CHEVRON_DOWN: u32 = 0xE70D;
pub const GLYPH_POWER: u32 = 0xE7E8;

const FLUENT_FACE: &str = "Segoe Fluent Icons";
const MDL2_FACE: &str = "Segoe MDL2 Assets";

struct GlyphFont {
    font: HFONT,
    font_px: i32,
}

thread_local! {
    static FONT: RefCell<Option<GlyphFont>> = const { RefCell::new(None) };
}

pub fn draw_fluent_glyph(hdc: HDC, rect: RECT, codepoint: u32, color: u32, _dpi: u32) -> bool {
    FONT.with(|slot| {
        let mut slot = slot.borrow_mut();
        let font_px = (rect.bottom - rect.top).max(12);
        let needs_new = slot
            .as_ref()
            .map(|cached| cached.font_px != font_px)
            .unwrap_or(true);
        if needs_new {
            if let Some(old) = slot.take() {
                unsafe {
                    let _ = DeleteObject(old.font.into());
                }
            }
            *slot = GlyphFont::create(hdc, font_px);
        }
        let Some(cached) = slot.as_ref() else {
            return false;
        };
        cached.draw(hdc, rect, codepoint, color)
    })
}

impl GlyphFont {
    fn create(hdc: HDC, font_px: i32) -> Option<Self> {
        for face in [FLUENT_FACE, MDL2_FACE] {
            if let Some(font) = create_face_font(font_px, face) {
                if face_matches(hdc, font, face) {
                    return Some(Self { font, font_px });
                }
                unsafe {
                    let _ = DeleteObject(font.into());
                }
            }
        }
        None
    }

    fn draw(&self, hdc: HDC, mut rect: RECT, codepoint: u32, color: u32) -> bool {
        let ch = char::from_u32(codepoint).unwrap_or('\u{FFFD}');
        let mut wide = [0u16; 2];
        let encoded = ch.encode_utf16(&mut wide);
        unsafe {
            let previous = SelectObject(hdc, self.font.into());
            let _ = SetBkMode(hdc, TRANSPARENT);
            let _ = SetTextColor(hdc, COLORREF(color));
            let drawn = DrawTextW(
                hdc,
                encoded,
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            SelectObject(hdc, previous);
            drawn > 0
        }
    }
}

fn create_face_font(font_px: i32, face_name: &str) -> Option<HFONT> {
    let face: Vec<u16> = face_name.encode_utf16().chain(std::iter::once(0)).collect();
    let font = unsafe {
        CreateFontW(
            -font_px,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_TT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            FF_DONTCARE.0 as u32,
            PCWSTR(face.as_ptr()),
        )
    };
    if font.is_invalid() {
        None
    } else {
        Some(font)
    }
}

fn face_matches(hdc: HDC, font: HFONT, expected: &str) -> bool {
    unsafe {
        let previous = SelectObject(hdc, font.into());
        let mut name = [0u16; 64];
        let len = GetTextFaceW(hdc, Some(&mut name));
        SelectObject(hdc, previous);
        if len <= 1 {
            return false;
        }
        let actual = String::from_utf16_lossy(&name[..(len as usize - 1)]);
        actual.eq_ignore_ascii_case(expected)
    }
}
