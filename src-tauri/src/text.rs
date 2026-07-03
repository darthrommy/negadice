//! Text rasterization with the bundled UDEV Gothic 35JPDOC face.
//!
//! Both the frame numbers and the memo go through here so they share one
//! typeface. The font (SIL OFL 1.1) is embedded, so the app needs no runtime
//! font lookup and renders identically on every platform — including Japanese
//! memo text via the CJK glyphs.

use std::sync::OnceLock;

use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use image::RgbImage;

const FONT_BOLD: &[u8] = include_bytes!("../assets/fonts/UDEVGothic35JPDOC-Bold.ttf");
const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/UDEVGothic35JPDOC-Regular.ttf");

pub(crate) fn bold_font() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| FontRef::try_from_slice(FONT_BOLD).expect("valid bold font"))
}

pub(crate) fn regular_font() -> &'static FontRef<'static> {
    static F: OnceLock<FontRef<'static>> = OnceLock::new();
    F.get_or_init(|| FontRef::try_from_slice(FONT_REGULAR).expect("valid regular font"))
}

pub(crate) fn text_width(font: &FontRef, px: f32, text: &str) -> f32 {
    let scaled = font.as_scaled(PxScale::from(px));
    text.chars()
        .map(|c| scaled.h_advance(font.glyph_id(c)))
        .sum()
}

/// Height of a line at `px` (ascent to descent), useful for vertical centering.
pub(crate) fn line_height(font: &FontRef, px: f32) -> f32 {
    let scaled = font.as_scaled(PxScale::from(px));
    scaled.ascent() - scaled.descent()
}

/// Distance from the top of a line to the baseline at `px`.
pub(crate) fn ascent(font: &FontRef, px: f32) -> f32 {
    font.as_scaled(PxScale::from(px)).ascent()
}

/// Actual inked vertical extent of `text` at `px`, relative to the baseline
/// (y = 0; `top` is negative, above the baseline). Unlike `line_height` this
/// ignores the font's ascent/descent padding, so centering by the midpoint of
/// this range balances the glyphs optically — CJK and Latin alike. Falls back
/// to a nominal band when nothing is drawable (e.g. all spaces).
pub(crate) fn visual_v_bounds(font: &FontRef, px: f32, text: &str) -> (f32, f32) {
    let scaled = font.as_scaled(PxScale::from(px));
    let mut caret = 0.0f32;
    let mut top = f32::MAX;
    let mut bottom = f32::MIN;
    for c in text.chars() {
        let gid = font.glyph_id(c);
        let glyph = gid.with_scale_and_position(PxScale::from(px), point(caret, 0.0));
        if let Some(outline) = font.outline_glyph(glyph) {
            let b = outline.px_bounds();
            top = top.min(b.min.y);
            bottom = bottom.max(b.max.y);
        }
        caret += scaled.h_advance(gid);
    }
    if top > bottom {
        (-px * 0.7, 0.0)
    } else {
        (top, bottom)
    }
}

/// Draw `text` with its top-left at (`x`, `y_top`), alpha-blending each glyph's
/// coverage over the existing pixels.
pub(crate) fn draw_text(
    sheet: &mut RgbImage,
    font: &FontRef,
    px: f32,
    x: f32,
    y_top: f32,
    color: [u8; 3],
    text: &str,
) {
    let scaled = font.as_scaled(PxScale::from(px));
    let base_y = y_top + scaled.ascent();
    let mut caret = x;
    for c in text.chars() {
        let gid = font.glyph_id(c);
        let glyph = gid.with_scale_and_position(PxScale::from(px), point(caret, base_y));
        if let Some(outline) = font.outline_glyph(glyph) {
            let bounds = outline.px_bounds();
            outline.draw(|gx, gy, coverage| {
                if coverage <= 0.0 {
                    return;
                }
                let ix = bounds.min.x as i32 + gx as i32;
                let iy = bounds.min.y as i32 + gy as i32;
                if ix < 0 || iy < 0 || ix as u32 >= sheet.width() || iy as u32 >= sheet.height() {
                    return;
                }
                let p = sheet.get_pixel_mut(ix as u32, iy as u32);
                for k in 0..3 {
                    p[k] =
                        (p[k] as f32 * (1.0 - coverage) + color[k] as f32 * coverage).round() as u8;
                }
            });
        }
        caret += scaled.h_advance(gid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn fonts_load_and_advance() {
        assert!(text_width(bold_font(), 30.0, "42") > 0.0);
        // The bundled JPDOC face covers Japanese glyphs.
        assert!(text_width(regular_font(), 40.0, "テスト") > 0.0);
    }

    #[test]
    fn draw_text_marks_pixels() {
        let mut img = RgbImage::from_pixel(200, 80, Rgb([255, 255, 255]));
        draw_text(&mut img, bold_font(), 48.0, 4.0, 4.0, [0, 0, 0], "07");
        let dark = img.pixels().filter(|p| p[0] < 128).count();
        assert!(dark > 0, "glyphs should darken pixels");
    }
}
