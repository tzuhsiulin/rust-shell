pub fn apply_start_acrylic_alpha(pixels: &mut [u8], background: u32, footer: u32) {
    for pixel in pixels.chunks_exact_mut(4) {
        let color = pixel_color(pixel);
        let alpha = if color == background {
            196
        } else if color == footer {
            220
        } else {
            255
        };
        pixel[0] = ((u16::from(pixel[0]) * u16::from(alpha)) / 255) as u8;
        pixel[1] = ((u16::from(pixel[1]) * u16::from(alpha)) / 255) as u8;
        pixel[2] = ((u16::from(pixel[2]) * u16::from(alpha)) / 255) as u8;
        pixel[3] = alpha;
    }
}

pub fn apply_taskbar_mica_alpha(pixels: &mut [u8], background: u32) {
    for pixel in pixels.chunks_exact_mut(4) {
        let color = pixel_color(pixel);
        let alpha = if color == background { 196 } else { 255 };
        pixel[0] = ((u16::from(pixel[0]) * u16::from(alpha)) / 255) as u8;
        pixel[1] = ((u16::from(pixel[1]) * u16::from(alpha)) / 255) as u8;
        pixel[2] = ((u16::from(pixel[2]) * u16::from(alpha)) / 255) as u8;
        pixel[3] = alpha;
    }
}

pub fn make_search_tile_opaque(pixels: &mut [u8]) {
    for pixel in pixels.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
}

pub fn client_alpha_counts(pixels: &[u8]) -> (usize, usize, usize) {
    let mut zero = 0;
    let mut translucent = 0;
    let mut opaque = 0;
    for pixel in pixels.chunks_exact(4) {
        match pixel[3] {
            0 => zero += 1,
            255 => opaque += 1,
            _ => translucent += 1,
        }
    }
    (zero, translucent, opaque)
}

fn pixel_color(pixel: &[u8]) -> u32 {
    u32::from(pixel[0]) | (u32::from(pixel[1]) << 8) | (u32::from(pixel[2]) << 16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Palette;

    fn write_gdi_pixel(pixel: &mut [u8], color: u32) {
        pixel[0] = (color & 0xff) as u8;
        pixel[1] = ((color >> 8) & 0xff) as u8;
        pixel[2] = ((color >> 16) & 0xff) as u8;
        pixel[3] = 0;
    }

    fn placeholder_alphas(pixels: &[u8], placeholder: u32) -> Vec<u8> {
        pixels
            .chunks_exact(4)
            .filter(|pixel| pixel_color(pixel) == placeholder)
            .map(|pixel| pixel[3])
            .collect()
    }

    #[test]
    fn search_placeholder_pixels_are_opaque_in_light_and_dark() {
        for dark in [false, true] {
            let palette = Palette::flyout(dark);
            let mut parent = vec![0u8; 16];
            let mut tile = vec![0u8; 16];
            for pixel in parent.chunks_exact_mut(4) {
                write_gdi_pixel(pixel, palette.background);
            }
            for pixel in tile.chunks_exact_mut(4) {
                write_gdi_pixel(pixel, palette.muted);
            }
            write_gdi_pixel(&mut parent[0..4], palette.placeholder);
            write_gdi_pixel(&mut parent[4..8], palette.placeholder);
            write_gdi_pixel(&mut tile[0..4], palette.placeholder);
            write_gdi_pixel(&mut tile[4..8], palette.placeholder);

            apply_start_acrylic_alpha(&mut parent, palette.background, palette.footer);
            make_search_tile_opaque(&mut tile);

            let parent_alphas = placeholder_alphas(&parent, palette.placeholder);
            let tile_alphas = placeholder_alphas(&tile, palette.placeholder);
            assert_eq!(parent_alphas, vec![255, 255]);
            assert_eq!(tile_alphas, vec![255, 255]);
            assert!(parent_alphas.iter().all(|alpha| *alpha != 0));
            assert!(tile_alphas.iter().all(|alpha| *alpha != 0));
        }
    }

    #[test]
    fn acrylic_background_fill_is_not_fully_opaque() {
        let palette = Palette::flyout(false);
        let mut pixels = vec![0u8; 16];
        for pixel in pixels.chunks_exact_mut(4) {
            write_gdi_pixel(pixel, palette.background);
        }
        apply_start_acrylic_alpha(&mut pixels, palette.background, palette.footer);
        let (zero, translucent, opaque) = client_alpha_counts(&pixels);
        assert_eq!(zero, 0);
        assert_eq!(translucent, 4);
        assert_eq!(opaque, 0);
        assert!(pixels.chunks_exact(4).all(|pixel| pixel[3] < 255));
    }

    #[test]
    fn taskbar_glyph_pixels_are_opaque_in_light_and_dark() {
        for dark in [false, true] {
            let palette = Palette::current(dark);
            let mut bar = vec![0u8; 16];
            for pixel in bar.chunks_exact_mut(4) {
                write_gdi_pixel(pixel, palette.background);
            }
            write_gdi_pixel(&mut bar[0..4], palette.foreground);
            write_gdi_pixel(&mut bar[4..8], palette.foreground);

            apply_taskbar_mica_alpha(&mut bar, palette.background);

            let glyph_alphas = placeholder_alphas(&bar, palette.foreground);
            assert_eq!(glyph_alphas, vec![255, 255]);
            assert!(glyph_alphas.iter().all(|alpha| *alpha != 0));
            assert_eq!(bar[11], 196);
        }
    }
}
