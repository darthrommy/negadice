//! Cell fitting and full-sheet composition: cover-fit cropping, frame-number
//! labels, the memo header, JPEG encoding, and preview thumbnails.

use ab_glyph::FontRef;
use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, ExtendedColorType, Rgb, RgbImage};

use crate::geometry::{FilmMode, HEADER_H, MARGIN, SHEET_HEIGHT, SHEET_WIDTH};
use crate::text::{
    ascent, bold_font, draw_text, line_height, regular_font, text_width, visual_v_bounds,
};

const OUTPUT_QUALITY: u8 = 92;
const THUMB_QUALITY: u8 = 72;
const PREVIEW_QUALITY: u8 = 82;
const PREVIEW_WIDTH: u32 = 1500; // on-screen preview; half the real sheet
const LABEL_PX: f32 = 30.0;
const MEMO_PX: f32 = 56.0;
const MEMO_CAP_PX: f32 = 26.0; // the "NOTE" caption
const MEMO_BOX_H: f32 = 96.0; // fixed field height
const MEMO_PAD_X: f32 = 22.0; // inner left/right padding for the value
const MEMO_BORDER: u32 = 3;
const MEMO_INK: Rgb<u8> = Rgb([60, 60, 60]);

/// Scale + center-crop (object-fit: cover) an image into a cell. The image is
/// rotated 90° when its orientation does not match the cell's, so every frame
/// ends up filling the cell in the cell's orientation.
pub(crate) fn cover_cell(img: DynamicImage, cw: u32, ch: u32, cell_landscape: bool) -> RgbImage {
    let img_landscape = img.width() >= img.height();
    let base = if img_landscape != cell_landscape {
        img.rotate90()
    } else {
        img
    };
    let (w, h) = (base.width().max(1), base.height().max(1));
    let scale = (cw as f32 / w as f32).max(ch as f32 / h as f32);
    let nw = ((w as f32 * scale).round() as u32).max(cw);
    let nh = ((h as f32 * scale).round() as u32).max(ch);
    let resized = base.resize_exact(nw, nh, FilterType::Lanczos3).to_rgb8();
    let ox = (nw - cw) / 2;
    let oy = (nh - ch) / 2;
    imageops::crop_imm(&resized, ox, oy, cw, ch).to_image()
}

fn draw_label(sheet: &mut RgbImage, frame_num: usize, cx: u32, cy: u32, cw: u32, ch: u32) {
    let font = bold_font();
    let text = format!("{:02}", frame_num);
    let text_w = text_width(font, LABEL_PX, &text).ceil() as u32;
    let text_h = line_height(font, LABEL_PX).ceil() as u32;
    let pad = 6u32;
    let box_w = text_w + pad * 2;
    let box_h = text_h + pad * 2;
    let bx = cx + cw - box_w - 4;
    let by = cy + ch - box_h - 4;

    // Semi-transparent white background (0.92 alpha) blended over the image.
    for yy in by..(by + box_h).min(sheet.height()) {
        for xx in bx..(bx + box_w).min(sheet.width()) {
            let p = sheet.get_pixel_mut(xx, yy);
            for k in 0..3 {
                p[k] = ((p[k] as f32) * 0.08 + 255.0 * 0.92).round() as u8;
            }
        }
    }
    draw_text(
        sheet,
        font,
        LABEL_PX,
        bx as f32 + pad as f32,
        by as f32 + pad as f32,
        [0, 0, 0],
        &text,
    );
}

/// Draw a `t`-pixel-thick rectangle outline (border only, interior untouched),
/// clipped to the sheet bounds.
fn draw_rect_border(sheet: &mut RgbImage, x: u32, y: u32, w: u32, h: u32, t: u32, color: Rgb<u8>) {
    let x1 = (x + w).min(sheet.width());
    let y1 = (y + h).min(sheet.height());
    for yy in y..y1 {
        for xx in x..x1 {
            if yy < y + t || yy + t >= y1 || xx < x + t || xx + t >= x1 {
                sheet.put_pixel(xx, yy, color);
            }
        }
    }
}

fn draw_memo(sheet: &mut RgbImage, memo: &str) {
    // Hairline under the header band to set the memo area apart from the grid.
    let line_y = MARGIN + HEADER_H - 1;
    for xx in MARGIN..SHEET_WIDTH - MARGIN {
        sheet.put_pixel(xx, line_y, Rgb([210, 210, 210]));
    }

    let memo = memo.trim();
    if memo.is_empty() {
        return;
    }
    // Fixed-size "NOTE" field: a frame of constant width (half the content
    // area) and height, with the caption riding on the top border and the
    // value clipped to fit and centered by its actual glyph extent.
    let font = regular_font();
    let box_x = MARGIN as f32;
    let box_y = MARGIN as f32 + (HEADER_H as f32 - MEMO_BOX_H) / 2.0;
    let box_w = (SHEET_WIDTH - MARGIN * 2) as f32 / 2.0;

    draw_rect_border(
        sheet,
        box_x.round() as u32,
        box_y.round() as u32,
        box_w.round() as u32,
        MEMO_BOX_H.round() as u32,
        MEMO_BORDER,
        MEMO_INK,
    );

    // Value: clipped to the inner width, left-aligned, optically centered.
    let value = clip_to_width(font, MEMO_PX, memo, box_w - MEMO_PAD_X * 2.0);
    let (vtop, vbot) = visual_v_bounds(font, MEMO_PX, &value);
    let value_base = box_y + MEMO_BOX_H / 2.0 - (vtop + vbot) / 2.0;
    draw_text(
        sheet,
        font,
        MEMO_PX,
        box_x + MEMO_PAD_X,
        value_base - ascent(font, MEMO_PX),
        [30, 30, 30],
        &value,
    );

    // "NOTE" caption straddling the top border: white it out, then draw.
    let cap = "NOTE";
    let cap_w = text_width(font, MEMO_CAP_PX, cap);
    let cap_x = box_x + 16.0;
    let (ctop, cbot) = visual_v_bounds(font, MEMO_CAP_PX, cap);
    let notch_x0 = (cap_x - 8.0).max(0.0).round() as u32;
    let notch_x1 = ((cap_x + cap_w + 8.0).round() as u32).min(sheet.width());
    let notch_y0 = (box_y + ctop - 2.0).max(0.0).round() as u32;
    let notch_y1 = ((box_y + cbot + 4.0).round() as u32).min(sheet.height());
    for yy in notch_y0..notch_y1 {
        for xx in notch_x0..notch_x1 {
            sheet.put_pixel(xx, yy, Rgb([255, 255, 255]));
        }
    }
    let cap_base = box_y - (ctop + cbot) / 2.0;
    draw_text(
        sheet,
        font,
        MEMO_CAP_PX,
        cap_x,
        cap_base - ascent(font, MEMO_CAP_PX),
        [60, 60, 60],
        cap,
    );
}

/// Truncate `text` (appending an ellipsis) so it renders no wider than `max_w`
/// at `px`. Returns the text unchanged when it already fits.
fn clip_to_width(font: &FontRef, px: f32, text: &str, max_w: f32) -> String {
    if text_width(font, px, text) <= max_w {
        return text.to_string();
    }
    let ellipsis = "…";
    let ell_w = text_width(font, px, ellipsis);
    let mut out = String::new();
    let mut w = 0.0;
    for c in text.chars() {
        let cw = text_width(font, px, c.encode_utf8(&mut [0u8; 4]));
        if w + cw + ell_w > max_w {
            break;
        }
        out.push(c);
        w += cw;
    }
    out.push_str(ellipsis);
    out
}

/// Compose the full index sheet for `mode`. `images[i] == None` renders a gray
/// placeholder (a file that could not be read/decoded).
pub(crate) fn compose_sheet(
    images: Vec<Option<DynamicImage>>,
    mode: FilmMode,
    memo: &str,
) -> RgbImage {
    let (cw, ch) = mode.cell_dims();
    let mut sheet = RgbImage::from_pixel(SHEET_WIDTH, SHEET_HEIGHT, Rgb([255, 255, 255]));
    draw_memo(&mut sheet, memo);

    for (i, slot) in images.into_iter().take(mode.capacity()).enumerate() {
        let (x, y) = mode.cell_origin(i);
        match slot {
            Some(img) => {
                let cell = cover_cell(img, cw, ch, mode.cell_landscape());
                imageops::overlay(&mut sheet, &cell, x as i64, y as i64);
            }
            None => {
                for yy in y..y + ch {
                    for xx in x..x + cw {
                        sheet.put_pixel(xx, yy, Rgb([204, 204, 204]));
                    }
                }
            }
        }
        draw_label(&mut sheet, i + 1, x, y, cw, ch);
    }
    sheet
}

pub(crate) fn encode_jpeg(img: &RgbImage, quality: u8) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut buf, quality);
    encoder
        .encode(
            img.as_raw(),
            img.width(),
            img.height(),
            ExtendedColorType::Rgb8,
        )
        .map_err(|e| e.to_string())?;
    Ok(buf)
}

pub(crate) fn encode_sheet(sheet: &RgbImage) -> Result<Vec<u8>, String> {
    encode_jpeg(sheet, OUTPUT_QUALITY)
}

pub(crate) fn make_thumb(img: DynamicImage, mode: FilmMode) -> Result<String, String> {
    let (cw, ch) = mode.cell_dims();
    let cell = cover_cell(img, cw, ch, mode.cell_landscape());
    let bytes = encode_jpeg(&cell, THUMB_QUALITY)?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(format!("data:image/jpeg;base64,{b64}"))
}

/// Downscale a composed sheet and return it as a JPEG data URL for on-screen
/// preview (the full-size sheet would be needlessly large to ship over IPC).
pub(crate) fn make_preview(sheet: &RgbImage) -> Result<String, String> {
    let ph = PREVIEW_WIDTH * SHEET_HEIGHT / SHEET_WIDTH;
    let scaled = imageops::resize(sheet, PREVIEW_WIDTH, ph, FilterType::Triangle);
    let bytes = encode_jpeg(&scaled, PREVIEW_QUALITY)?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(format!("data:image/jpeg;base64,{b64}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;

    fn solid(w: u32, h: u32, color: [u8; 3]) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_pixel(w, h, Rgb(color)))
    }

    fn dark_pixels_in_header(sheet: &RgbImage) -> usize {
        let mut count = 0;
        for y in MARGIN..MARGIN + HEADER_H - 1 {
            for x in MARGIN..SHEET_WIDTH - MARGIN {
                let p = sheet.get_pixel(x, y);
                if p[0] < 128 && p[1] < 128 && p[2] < 128 {
                    count += 1;
                }
            }
        }
        count
    }

    #[test]
    fn clip_to_width_truncates_with_ellipsis() {
        let font = regular_font();
        let text = "Kodak ProImage 100 Extra Long Roll Name";
        let full = text_width(font, MEMO_PX, text);
        // Fits: returned unchanged.
        assert_eq!(clip_to_width(font, MEMO_PX, text, full + 10.0), text);
        // Does not fit: shorter, ellipsized, and within the budget.
        let clipped = clip_to_width(font, MEMO_PX, text, full / 2.0);
        assert!(clipped.ends_with('…'));
        assert!(clipped.chars().count() < text.chars().count());
        assert!(text_width(font, MEMO_PX, &clipped) <= full / 2.0);
    }

    #[test]
    fn rect_border_outlines_only() {
        let mut img = RgbImage::from_pixel(20, 20, Rgb([255, 255, 255]));
        draw_rect_border(&mut img, 2, 2, 10, 10, 2, Rgb([0, 0, 0]));
        assert_eq!(
            *img.get_pixel(2, 2),
            Rgb([0, 0, 0]),
            "corner is on the border"
        );
        assert_eq!(
            *img.get_pixel(6, 6),
            Rgb([255, 255, 255]),
            "interior untouched"
        );
        assert_eq!(
            *img.get_pixel(0, 0),
            Rgb([255, 255, 255]),
            "outside untouched"
        );
    }

    #[test]
    fn cover_cell_matches_cell_orientation() {
        let (cw, ch) = FilmMode::Full35.cell_dims();
        let out = cover_cell(solid(300, 400, [0, 255, 0]), cw, ch, true);
        assert_eq!(out.dimensions(), (cw, ch));
        let (hw, hh) = FilmMode::Half.cell_dims();
        let out = cover_cell(solid(400, 300, [255, 0, 0]), hw, hh, false);
        assert_eq!(out.dimensions(), (hw, hh));
    }

    #[test]
    fn compose_sheet_places_cells_and_labels() {
        let images = vec![
            Some(solid(400, 300, [255, 0, 0])),
            Some(solid(400, 300, [0, 255, 0])),
            Some(solid(400, 300, [0, 0, 255])),
        ];
        let sheet = compose_sheet(images, FilmMode::Full35, "");
        assert_eq!(sheet.dimensions(), (SHEET_WIDTH, SHEET_HEIGHT));
        assert_eq!(*sheet.get_pixel(0, 0), Rgb([255, 255, 255]));

        let (cw, ch) = FilmMode::Full35.cell_dims();
        for (i, expected) in [[255, 0, 0], [0, 255, 0], [0, 0, 255]].iter().enumerate() {
            let (x, y) = FilmMode::Full35.cell_origin(i);
            let center = *sheet.get_pixel(x + cw / 2, y + ch / 2);
            assert_eq!(center, Rgb(*expected), "cell {i} center color");
        }
        let (x, y) = FilmMode::Full35.cell_origin(10);
        assert_eq!(
            *sheet.get_pixel(x + cw / 2, y + ch / 2),
            Rgb([255, 255, 255])
        );
    }

    #[test]
    fn missing_image_draws_gray_placeholder() {
        let sheet = compose_sheet(vec![None], FilmMode::Full35, "");
        let (cw, ch) = FilmMode::Full35.cell_dims();
        let (x, y) = FilmMode::Full35.cell_origin(0);
        assert_eq!(
            *sheet.get_pixel(x + cw / 2, y + ch / 2),
            Rgb([204, 204, 204])
        );
    }

    #[test]
    fn label_paints_over_the_image() {
        let sheet = compose_sheet(
            vec![Some(solid(400, 300, [200, 0, 0]))],
            FilmMode::Full35,
            "",
        );
        let (cw, ch) = FilmMode::Full35.cell_dims();
        let (x, y) = FilmMode::Full35.cell_origin(0);
        let mut bright = false;
        for yy in (y + ch - 40)..(y + ch) {
            for xx in (x + cw - 60)..(x + cw) {
                let p = sheet.get_pixel(xx, yy);
                if p[0] > 220 && p[1] > 220 && p[2] > 220 {
                    bright = true;
                }
            }
        }
        assert!(
            bright,
            "label draws a white background box over the red cell"
        );
    }

    #[test]
    fn memo_renders_japanese_text_in_header() {
        let blank = compose_sheet(vec![], FilmMode::Full35, "");
        assert_eq!(dark_pixels_in_header(&blank), 0);
        let noted = compose_sheet(vec![], FilmMode::Full35, "テストロール 2024");
        assert!(
            dark_pixels_in_header(&noted) > 100,
            "memo text should paint dark glyph pixels in the header band"
        );
    }

    #[test]
    fn encoded_jpeg_round_trips_dimensions() {
        let sheet = compose_sheet(
            vec![Some(solid(400, 300, [123, 222, 64]))],
            FilmMode::F66,
            "roll",
        );
        let jpeg = encode_sheet(&sheet).unwrap();
        let decoded = image::load_from_memory(&jpeg).unwrap();
        assert_eq!(decoded.dimensions(), (SHEET_WIDTH, SHEET_HEIGHT));
    }

    #[test]
    fn preview_is_a_downscaled_jpeg_data_url() {
        let sheet = compose_sheet(
            vec![Some(solid(400, 300, [80, 120, 160]))],
            FilmMode::Full35,
            "",
        );
        let url = make_preview(&sheet).unwrap();
        assert!(url.starts_with("data:image/jpeg;base64,"));
        let b64 = url.strip_prefix("data:image/jpeg;base64,").unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .unwrap();
        let decoded = image::load_from_memory(&bytes).unwrap();
        assert_eq!(decoded.dimensions(), (1500, 1050), "half-size preview");
    }

    #[test]
    fn thumb_is_a_jpeg_data_url() {
        let url = make_thumb(solid(400, 300, [10, 10, 10]), FilmMode::Half).unwrap();
        assert!(url.starts_with("data:image/jpeg;base64,"));
        let b64 = url.strip_prefix("data:image/jpeg;base64,").unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .unwrap();
        let decoded = image::load_from_memory(&bytes).unwrap();
        let (cw, ch) = FilmMode::Half.cell_dims();
        assert_eq!(decoded.dimensions(), (cw, ch));
    }
}
