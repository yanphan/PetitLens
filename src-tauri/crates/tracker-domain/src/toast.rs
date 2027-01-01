//! Toast stack geometry and line cutting.
//!
//! The pickup toast (also shown for a caught fish) stacks up to two lines on the
//! left of the screen, new lines below old ones. Measured on the Vietnamese client
//! (`docs/phase-0-findings.md`), in the 1280x720 reference frame:
//! line 1 at y 406-422, line 2 at y 457-473, text from x 77 with the icon left of it.
//! The game scales its UI by the client width, so one factor serves both axes.

/// Toast ROI in the 1280x720 reference frame: both lines, the icons, room for a third.
pub const TOAST_ROI_REF: Rect = Rect {
    x: 16,
    y: 385,
    w: 400,
    h: 150,
};

/// Line cells inside the toast ROI, in reference pixels relative to the ROI. Only the
/// left 85 % is read: interaction prompts can appear on the right.
const LINE_CELLS_REF: [Rect; 2] = [
    Rect {
        x: 57,
        y: 15,
        w: 283,
        h: 30,
    },
    Rect {
        x: 57,
        y: 66,
        w: 283,
        h: 30,
    },
];

/// A pixel is toast text when it is bright and nearly grey (white letters).
const TEXT_MIN_CHANNEL: u8 = 190;
const TEXT_MAX_SPREAD: u8 = 45;
/// A cell holds a line when at least this share of its pixels is text.
const MIN_CELL_TEXT: f32 = 0.005;
/// The name ends at the first gap wider than this many line heights; what follows
/// is bright scenery (light on water), which OCR turns into junk characters.
const END_GAP_HEIGHTS: f32 = 0.9;
/// Background kept after the last text column, in line heights.
const END_PAD_HEIGHTS: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    /// Scales a reference-frame rectangle by `num / den` (game client width / 1280).
    fn scaled(self, num: u32, den: u32) -> Rect {
        let s = |v: u32| (v as u64 * num as u64 / den as u64) as u32;
        Rect {
            x: s(self.x),
            y: s(self.y),
            w: s(self.w).max(1),
            h: s(self.h).max(1),
        }
    }
}

/// The toast ROI inside a game client area `client` (in frame pixels).
pub fn toast_roi(client: Rect) -> Rect {
    let r = TOAST_ROI_REF.scaled(client.w, crate::REFERENCE_WIDTH);
    Rect {
        x: client.x + r.x,
        y: client.y + r.y,
        ..r
    }
}

/// Borrowed 8-bit RGB pixels, rows top to bottom, no padding.
#[derive(Debug, Clone, Copy)]
pub struct RgbView<'a> {
    pub width: u32,
    pub height: u32,
    pub data: &'a [u8],
}

impl<'a> RgbView<'a> {
    pub fn new(width: u32, height: u32, data: &'a [u8]) -> Option<Self> {
        (data.len() == width as usize * height as usize * 3).then_some(Self {
            width,
            height,
            data,
        })
    }

    fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        let i = (y as usize * self.width as usize + x as usize) * 3;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }

    fn crop(&self, r: Rect) -> RgbImage {
        let mut data = Vec::with_capacity(r.w as usize * r.h as usize * 3);
        for y in r.y..r.y + r.h {
            let start = (y as usize * self.width as usize + r.x as usize) * 3;
            data.extend_from_slice(&self.data[start..start + r.w as usize * 3]);
        }
        RgbImage {
            width: r.w,
            height: r.h,
            data,
        }
    }
}

/// Owned 8-bit RGB pixels, rows top to bottom, no padding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

fn is_text([r, g, b]: [u8; 3]) -> bool {
    let (lo, hi) = (r.min(g).min(b), r.max(g).max(b));
    lo >= TEXT_MIN_CHANNEL && hi - lo < TEXT_MAX_SPREAD
}

/// Line `index` (0 = top) of a toast ROI image, cut to the name and ready for OCR,
/// or `None` when that cell holds no text.
pub fn cut_line(roi: RgbView<'_>, index: usize) -> Option<RgbImage> {
    let cell = LINE_CELLS_REF
        .get(index)?
        .scaled(roi.width, TOAST_ROI_REF.w);
    if cell.x >= roi.width || cell.y >= roi.height {
        return None;
    }
    let cell = Rect {
        w: cell.w.min(roi.width - cell.x),
        h: cell.h.min(roi.height - cell.y),
        ..cell
    };

    let mut text_pixels = 0u32;
    let mut column_has_text = vec![false; cell.w as usize];
    for y in cell.y..cell.y + cell.h {
        for (i, x) in (cell.x..cell.x + cell.w).enumerate() {
            if is_text(roi.pixel(x, y)) {
                text_pixels += 1;
                column_has_text[i] = true;
            }
        }
    }
    if (text_pixels as f32) < MIN_CELL_TEXT * (cell.w * cell.h) as f32 {
        return None;
    }

    let max_gap = (cell.h as f32 * END_GAP_HEIGHTS) as u32;
    let (mut end, mut gap, mut seen) = (cell.w, 0u32, false);
    for (i, &on) in column_has_text.iter().enumerate() {
        if on {
            (seen, gap, end) = (true, 0, i as u32 + 1);
        } else if seen {
            gap += 1;
            if gap > max_gap {
                break;
            }
        }
    }
    let width = (end + (cell.h as f32 * END_PAD_HEIGHTS) as u32).min(cell.w);
    Some(roi.crop(Rect { w: width, ..cell }))
}

/// Every line of the toast stack that holds text, top first, with its index.
pub fn cut_lines(roi: RgbView<'_>) -> Vec<(usize, RgbImage)> {
    (0..LINE_CELLS_REF.len())
        .filter_map(|i| cut_line(roi, i).map(|img| (i, img)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 600x225 ROI (1920x1080 client) with dark background and white blocks.
    struct Canvas {
        w: u32,
        h: u32,
        data: Vec<u8>,
    }

    impl Canvas {
        fn new() -> Self {
            Self {
                w: 600,
                h: 225,
                data: vec![25; 600 * 225 * 3],
            }
        }
        fn fill(&mut self, x0: u32, y0: u32, x1: u32, y1: u32, rgb: [u8; 3]) {
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = ((y * self.w + x) * 3) as usize;
                    self.data[i..i + 3].copy_from_slice(&rgb);
                }
            }
        }
        fn view(&self) -> RgbView<'_> {
            RgbView::new(self.w, self.h, &self.data).unwrap()
        }
    }

    const WHITE: [u8; 3] = [245, 245, 240];

    #[test]
    fn toast_roi_scales_with_client_width_and_keeps_the_offset() {
        let full_hd = toast_roi(Rect {
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
        });
        assert_eq!(
            full_hd,
            Rect {
                x: 24,
                y: 577,
                w: 600,
                h: 225
            }
        );
        // Windowed client measured in the survey: 1911 wide at (9, 38).
        let windowed = toast_roi(Rect {
            x: 9,
            y: 38,
            w: 1911,
            h: 1042,
        });
        assert_eq!((windowed.x, windowed.y, windowed.w), (32, 612, 597));
    }

    #[test]
    fn empty_cells_give_no_lines() {
        assert!(cut_lines(Canvas::new().view()).is_empty());
    }

    #[test]
    fn line_is_cut_after_the_name_and_ignores_far_bright_spots() {
        let mut c = Canvas::new();
        // Line 1 cell is x 85..510, y 22..67 at this scale. Name from x 120 to 300,
        // then a bright reflection far to the right at x 420..440.
        c.fill(120, 30, 300, 55, WHITE);
        c.fill(420, 35, 440, 45, WHITE);
        let lines = cut_lines(c.view());
        assert_eq!(lines.len(), 1);
        let (index, img) = &lines[0];
        assert_eq!(*index, 0);
        assert_eq!(img.height, 45);
        // Ends at the name (x 300 = 215 into the cell) plus 0.3 line heights of padding.
        assert_eq!(img.width, 215 + 13);
        assert_eq!(img.data.len(), (img.width * img.height * 3) as usize);
    }

    #[test]
    fn both_lines_of_a_stack_are_found() {
        let mut c = Canvas::new();
        c.fill(120, 30, 250, 55, WHITE);
        c.fill(120, 106, 280, 131, WHITE);
        let idx: Vec<usize> = cut_lines(c.view()).into_iter().map(|(i, _)| i).collect();
        assert_eq!(idx, vec![0, 1]);
    }

    #[test]
    fn coloured_bright_pixels_are_not_text() {
        let mut c = Canvas::new();
        c.fill(120, 30, 300, 55, [250, 200, 120]); // warm highlight, not white
        assert!(cut_line(c.view(), 0).is_none());
    }

    #[test]
    fn mismatched_buffer_is_refused() {
        assert!(RgbView::new(10, 10, &[0; 10]).is_none());
    }
}
