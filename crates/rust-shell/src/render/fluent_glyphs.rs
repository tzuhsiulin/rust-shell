//! Segoe Fluent Icons tray glyphs via DirectWrite and Direct2D.
//!
//! GDI pens have no grayscale anti-aliasing, so the hand-drawn tray marks
//! stair-step. This path draws the Fluent codepoints as text.

use std::cell::RefCell;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::HDC;

pub const GLYPH_WIFI: u32 = 0xE701;
pub const GLYPH_VOLUME: u32 = 0xE767;
pub const GLYPH_BATTERY: u32 = 0xE83F;
pub const GLYPH_CHEVRON_UP: u32 = 0xE70E;
pub const GLYPH_CHEVRON_DOWN: u32 = 0xE70D;

struct GlyphEngine {
    _d2d: ID2D1Factory,
    _dwrite: IDWriteFactory,
    target: ID2D1DCRenderTarget,
    format: IDWriteTextFormat,
    dpi: u32,
    font_px: i32,
}

thread_local! {
    static ENGINE: RefCell<Option<GlyphEngine>> = const { RefCell::new(None) };
}

pub fn draw_fluent_glyph(hdc: HDC, rect: RECT, codepoint: u32, color: u32, dpi: u32) -> bool {
    ENGINE.with(|slot| {
        let mut slot = slot.borrow_mut();
        let font_px = (rect.bottom - rect.top).max(12);
        let needs_new = slot
            .as_ref()
            .map(|engine| engine.dpi != dpi || engine.font_px != font_px)
            .unwrap_or(true);
        if needs_new {
            *slot = GlyphEngine::create(dpi, font_px).ok();
        }
        let Some(engine) = slot.as_mut() else {
            return false;
        };
        engine.draw(hdc, rect, codepoint, color).is_ok()
    })
}

impl GlyphEngine {
    fn create(dpi: u32, font_px: i32) -> windows::core::Result<Self> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: dpi as f32,
                dpiY: dpi as f32,
                usage: Default::default(),
                minLevel: Default::default(),
            };
            let target = d2d.CreateDCRenderTarget(&props)?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let family = fluent_family(&dwrite);
            let format = dwrite.CreateTextFormat(
                family,
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                font_px as f32 * 96.0 / dpi.max(1) as f32,
                w!("en-us"),
            )?;
            format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(Self {
                _d2d: d2d,
                _dwrite: dwrite,
                target,
                format,
                dpi,
                font_px,
            })
        }
    }

    fn draw(&self, hdc: HDC, rect: RECT, codepoint: u32, color: u32) -> windows::core::Result<()> {
        unsafe {
            self.target.BindDC(hdc, &rect)?;
            self.target.BeginDraw();
            let brush = self.target.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: (color & 255) as f32 / 255.0,
                    g: ((color >> 8) & 255) as f32 / 255.0,
                    b: ((color >> 16) & 255) as f32 / 255.0,
                    a: 1.0,
                },
                None,
            )?;
            let ch = char::from_u32(codepoint).unwrap_or('\u{FFFD}');
            let mut wide = [0u16; 2];
            let encoded = ch.encode_utf16(&mut wide);
            let layout = D2D_RECT_F {
                left: 0.0,
                top: 0.0,
                right: (rect.right - rect.left) as f32 * 96.0 / self.dpi.max(1) as f32,
                bottom: (rect.bottom - rect.top) as f32 * 96.0 / self.dpi.max(1) as f32,
            };
            self.target.DrawText(
                encoded,
                &self.format,
                &layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
            self.target.EndDraw(None, None)?;
        }
        Ok(())
    }
}

fn fluent_family(dwrite: &IDWriteFactory) -> PCWSTR {
    unsafe {
        let mut collection = None;
        if dwrite
            .GetSystemFontCollection(&mut collection, false)
            .is_ok()
        {
            if let Some(collection) = collection {
                if family_exists(&collection, w!("Segoe Fluent Icons")) {
                    return w!("Segoe Fluent Icons");
                }
                if family_exists(&collection, w!("Segoe MDL2 Assets")) {
                    return w!("Segoe MDL2 Assets");
                }
            }
        }
    }
    w!("Segoe Fluent Icons")
}

fn family_exists(
    collection: &windows::Win32::Graphics::DirectWrite::IDWriteFontCollection,
    name: PCWSTR,
) -> bool {
    unsafe {
        let mut index = 0u32;
        let mut exists = windows::core::BOOL(0);
        collection
            .FindFamilyName(name, &mut index, &mut exists)
            .is_ok()
            && exists.as_bool()
    }
}
