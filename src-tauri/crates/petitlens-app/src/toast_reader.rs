//! Reads the toast lines of one ROI image: cut, OCR, catalog match.

use std::path::Path;
use std::time::Instant;

use petitlens_domain::catalog::{MatchResult, Matcher};
use petitlens_domain::fishing::LineRead;
use petitlens_domain::toast::{RgbView, cut_lines};

/// One toast line as read.
#[derive(Clone, Debug)]
pub struct ToastLine {
    /// Line cell, 0 for the top line.
    pub index: usize,
    pub text: String,
    pub confidence: u8,
    pub read: LineRead,
    /// OCR time in milliseconds.
    pub ms: f64,
}

pub struct ToastReader {
    ocr: sys_ocr::Ocr,
    matcher: Matcher,
}

impl ToastReader {
    /// Loads the OCR model from `tessdata_dir` and matches against `storage`'s catalog.
    pub fn new(
        tessdata_dir: &Path,
        storage: &petitlens_storage::Storage,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            ocr: sys_ocr::Ocr::new(tessdata_dir, "vie")?,
            matcher: Matcher::new(storage.catalog_entries()?),
        })
    }

    pub fn matcher(&self) -> &Matcher {
        &self.matcher
    }

    pub fn ocr(&mut self) -> &mut sys_ocr::Ocr {
        &mut self.ocr
    }

    /// The text lines found in a toast ROI image, top to bottom.
    pub fn read(&mut self, roi: RgbView<'_>) -> Result<Vec<ToastLine>, sys_ocr::Error> {
        let mut out = Vec::new();
        for (index, img) in cut_lines(roi) {
            let start = Instant::now();
            let line = self.ocr.read_line_rgb(&img.data, img.width, img.height)?;
            let ms = start.elapsed().as_secs_f64() * 1e3;
            let read = match self.matcher.match_text(&line.text) {
                MatchResult::Matched { entry, .. } => LineRead::Entry {
                    entry,
                    fish: self.matcher.entry(entry).is_fish(),
                },
                MatchResult::Unsure { .. } | MatchResult::Empty => LineRead::Unknown,
            };
            out.push(ToastLine {
                index,
                text: line.text,
                confidence: line.confidence,
                read,
                ms,
            });
        }
        Ok(out)
    }
}
