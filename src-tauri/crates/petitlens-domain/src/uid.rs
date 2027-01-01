//! The UID line in the bottom-right corner ("UID: 123456789").
//!
//! Measured on the Vietnamese client at 1920x1080 (borderless): the text spans
//! x 1742-1868 and y 1060-1074 in pale, semi-transparent grey over the scene. Read from a
//! wide strip, scenery and icons around it turn OCR into junk; a tight cell, inverted
//! and enlarged, reads cleanly. OCR needs room above the digits: with less than about
//! 6 px (1080p) between the cell top and the text, the last digit was misread. The line
//! sits on the bottom edge, so the cell is anchored
//! to the bottom-right corner and sized by the client width like the rest of the UI.
//!
//! Borderless (full screen) only. In windowed mode the client area is not 16:9 and the
//! cell missed the UID line on a real capture; the UID is not read there (decision
//! 2026-12-30). The app should prefer borderless and keep the UID last read in it.

use crate::toast::{Rect, RgbImage, RgbView};

/// The UID cell in reference pixels (1280 wide): its size and its margins to the
/// right and bottom edges of the client area.
const CELL_REF: (u32, u32) = (120, 20);
const MARGIN_REF: (u32, u32) = (20, 1);
/// Enlargement before OCR; the digits are about 10 px tall at 1080p.
const UPSCALE: u32 = 3;

/// The UID cell inside a game client area `client` (in frame pixels).
pub fn uid_roi(client: Rect) -> Rect {
    let s = |v: u32| (v as u64 * client.w as u64 / crate::REFERENCE_WIDTH as u64) as u32;
    let (w, h) = (s(CELL_REF.0).max(1), s(CELL_REF.1).max(1));
    let right = client.w.saturating_sub(s(MARGIN_REF.0));
    let bottom = client.h.saturating_sub(s(MARGIN_REF.1));
    Rect {
        x: client.x + right.saturating_sub(w),
        y: client.y + bottom.saturating_sub(h),
        w: w.min(client.w),
        h: h.min(client.h),
    }
}

/// Dark text on a light ground, enlarged, for OCR: luma, inverted, resized bilinearly.
/// No hard threshold: Tesseract binarizes on its own, and a split done here made it see
/// extra strokes (an extra digit in the UID on a real capture).
pub fn prepare(cell: RgbView<'_>) -> RgbImage {
    let luma: Vec<u8> = cell
        .data
        .as_chunks::<3>()
        .0
        .iter()
        .map(|[r, g, b]| {
            ((2126 * u32::from(*r) + 7152 * u32::from(*g) + 722 * u32::from(*b)) / 10_000) as u8
        })
        .collect();
    let (w, h) = (cell.width * UPSCALE, cell.height * UPSCALE);
    let big = enlarge(&luma, cell.width, cell.height, w, h);
    let mut data = Vec::with_capacity(big.len() * 3);
    for &v in &big {
        let out = 255 - v;
        data.extend_from_slice(&[out, out, out]);
    }
    RgbImage {
        width: w,
        height: h,
        data,
    }
}

/// Bilinear resize of a grey image, sampling at pixel centres.
fn enlarge(src: &[u8], sw: u32, sh: u32, w: u32, h: u32) -> Vec<u8> {
    let at = |x: u32, y: u32| f32::from(src[(y * sw + x) as usize]);
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let fy = ((y as f32 + 0.5) * sh as f32 / h as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
        let (y0, ty) = (fy.floor() as u32, fy.fract());
        let y1 = (y0 + 1).min(sh - 1);
        for x in 0..w {
            let fx = ((x as f32 + 0.5) * sw as f32 / w as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
            let (x0, tx) = (fx.floor() as u32, fx.fract());
            let x1 = (x0 + 1).min(sw - 1);
            let top = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
            let bottom = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
            out.push((top * (1.0 - ty) + bottom * ty).round() as u8);
        }
    }
    out
}

/// The UID in OCR text: the first run of exactly nine digits (spaces inside the run are
/// ignored), after a "UID" label when one is present.
pub fn parse(text: &str) -> Option<String> {
    let after_label = text.find("UID").map_or(text, |i| &text[i + 3..]);
    let mut run = String::new();
    for ch in after_label.chars().chain(std::iter::once('|')) {
        if ch.is_ascii_digit() {
            run.push(ch);
        } else if ch != ' ' || run.is_empty() {
            if run.len() == 9 {
                return Some(run);
            }
            run.clear();
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{parse, prepare, uid_roi};
    use crate::toast::{Rect, RgbView};

    #[test]
    fn cell_covers_the_measured_text_at_1080p() {
        let cell = uid_roi(Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        });
        assert!(cell.x <= 1742 && cell.x + cell.w >= 1868, "{cell:?}");
        assert!(cell.y <= 1060 && cell.y + cell.h >= 1074, "{cell:?}");
        assert!(cell.x + cell.w <= 1920 && cell.y + cell.h <= 1080);
    }

    #[test]
    fn cell_follows_a_windowed_client() {
        let cell = uid_roi(Rect {
            x: 9,
            y: 38,
            w: 1902,
            h: 1004,
        });
        assert!(cell.x + cell.w <= 9 + 1902 && cell.y + cell.h <= 38 + 1004);
        assert!(cell.y > 38 + 1004 - 40);
    }

    #[test]
    fn parses_nine_digits_after_the_label() {
        assert_eq!(parse("UID: 123456789. \\").as_deref(), Some("123456789"));
        assert_eq!(parse("UID: 123 456 789").as_deref(), Some("123456789"));
        assert_eq!(parse("UID: 12345678"), None);
        assert_eq!(parse("UID: 1234567891"), None);
        assert_eq!(parse("12 UID: so TÍ"), None);
        assert_eq!(parse("x 123456789").as_deref(), Some("123456789"));
    }

    #[test]
    fn prepare_inverts_and_enlarges() {
        // 2x1: dark green ground, pale grey text.
        let data = [12, 63, 32, 135, 158, 125];
        let img = prepare(RgbView::new(2, 1, &data).unwrap());
        assert_eq!((img.width, img.height), (6, 3));
        let px = |x: usize| img.data[x * 3];
        assert!(px(0) > 190 && px(5) < 110, "{:?}", &img.data[..18]);
        assert!(px(0) >= px(2) && px(2) >= px(3) && px(3) >= px(5));
    }
}
