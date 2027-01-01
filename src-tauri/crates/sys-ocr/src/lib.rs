//! OCR of single toast lines with Tesseract (LSTM, `vie` fast model).
//!
//! Tesseract and Leptonica are built from source as small static libraries
//! (no image codecs, no training tools, no OpenMP) by `scripts/build-tesseract.ps1`
//! and linked into the app, so nothing extra ships beside the `.traineddata` model.
//! The model is loaded once; each call reads one line image already cut out by
//! `petitlens_domain::toast`.

use std::ffi::{CStr, CString, c_char, c_int};
use std::fmt;
use std::path::Path;

mod ffi {
    use std::ffi::{c_char, c_int, c_uchar};

    #[repr(C)]
    pub struct TessBaseAPI {
        _private: [u8; 0],
    }

    /// `TessPageSegMode::PSM_SINGLE_LINE` in `tesseract/capi.h`.
    pub const PSM_SINGLE_LINE: c_int = 7;

    unsafe extern "C" {
        pub fn TessBaseAPICreate() -> *mut TessBaseAPI;
        pub fn TessBaseAPIDelete(handle: *mut TessBaseAPI);
        pub fn TessBaseAPIInit3(
            handle: *mut TessBaseAPI,
            datapath: *const c_char,
            language: *const c_char,
        ) -> c_int;
        pub fn TessBaseAPISetVariable(
            handle: *mut TessBaseAPI,
            name: *const c_char,
            value: *const c_char,
        ) -> c_int;
        pub fn TessBaseAPISetPageSegMode(handle: *mut TessBaseAPI, mode: c_int);
        pub fn TessBaseAPISetImage(
            handle: *mut TessBaseAPI,
            imagedata: *const c_uchar,
            width: c_int,
            height: c_int,
            bytes_per_pixel: c_int,
            bytes_per_line: c_int,
        );
        pub fn TessBaseAPISetSourceResolution(handle: *mut TessBaseAPI, ppi: c_int);
        pub fn TessBaseAPIGetUTF8Text(handle: *mut TessBaseAPI) -> *mut c_char;
        pub fn TessBaseAPIMeanTextConf(handle: *mut TessBaseAPI) -> c_int;
        pub fn TessBaseAPIClear(handle: *mut TessBaseAPI);
        pub fn TessBaseAPIEnd(handle: *mut TessBaseAPI);
        pub fn TessDeleteText(text: *const c_char);

        /// Leptonica: messages below this severity are not printed.
        pub fn setMsgSeverity(newsev: c_int) -> c_int;
    }

    /// `L_SEVERITY_ERROR` and `L_SEVERITY_NONE` in `leptonica/environ.h`.
    pub const L_SEVERITY_ERROR: c_int = 5;
    pub const L_SEVERITY_NONE: c_int = 6;
}

#[derive(Debug)]
pub enum Error {
    /// `Init` failed: usually the model file is missing from the data directory.
    Init {
        datapath: String,
        language: String,
    },
    BadImage(&'static str),
    NoText,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Init { datapath, language } => {
                write!(
                    f,
                    "cannot load Tesseract model {language}.traineddata from {datapath}"
                )
            }
            Error::BadImage(why) => write!(f, "bad line image: {why}"),
            Error::NoText => write!(f, "Tesseract returned no text buffer"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// What Tesseract read on one line.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Recognized text with whitespace runs collapsed to single spaces.
    pub text: String,
    /// Mean word confidence, 0 to 100.
    pub confidence: u8,
}

/// A loaded Tesseract engine. Not thread-safe: use one per thread.
pub struct Ocr {
    api: *mut ffi::TessBaseAPI,
}

// SAFETY: a TessBaseAPI may move between threads; it only must not be used by two at once,
// which `&mut self` on every call guarantees.
unsafe impl Send for Ocr {}

/// Tesseract opens files with plain C paths, which do not understand the verbatim
/// `\\?\D:\...` form that Windows path APIs (and Tauri's resource resolver) return.
fn plain_path(path: &str) -> String {
    match path.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => rest.to_owned(),
        _ => path.to_owned(),
    }
}

impl Ocr {
    /// Loads `<tessdata_dir>/<language>.traineddata` in single-line mode.
    pub fn new(tessdata_dir: &Path, language: &str) -> Result<Self> {
        let init_error = || Error::Init {
            datapath: tessdata_dir.display().to_string(),
            language: language.to_owned(),
        };
        let datapath =
            CString::new(plain_path(&tessdata_dir.to_string_lossy())).map_err(|_| init_error())?;
        let lang = CString::new(language).map_err(|_| init_error())?;
        // SAFETY: plain C API calls on a handle we own; strings outlive the calls.
        unsafe {
            // Our Leptonica has no image codecs. Creating the engine logs errors because the
            // debug overlay (never used) loads a bitmap font stored as TIFF, and every line logs
            // a warning because Tesseract keeps line images in memory as PNG, falling back to
            // BMP. Both are harmless: silence init, then keep only real errors.
            ffi::setMsgSeverity(ffi::L_SEVERITY_NONE);
            let api = ffi::TessBaseAPICreate();
            if api.is_null() {
                ffi::setMsgSeverity(ffi::L_SEVERITY_ERROR);
                return Err(init_error());
            }
            let ocr = Ocr { api };
            if ffi::TessBaseAPIInit3(api, datapath.as_ptr(), lang.as_ptr()) != 0 {
                ffi::setMsgSeverity(ffi::L_SEVERITY_ERROR);
                return Err(init_error());
            }
            ffi::TessBaseAPISetPageSegMode(api, ffi::PSM_SINGLE_LINE);
            ffi::setMsgSeverity(ffi::L_SEVERITY_ERROR);
            ocr.set("debug_file", "nul"); // keep "Estimating resolution" chatter off stderr
            Ok(ocr)
        }
    }

    fn set(&self, name: &str, value: &str) {
        let (Ok(name), Ok(value)) = (CString::new(name), CString::new(value)) else {
            return;
        };
        // SAFETY: handle is live; strings outlive the call.
        unsafe { ffi::TessBaseAPISetVariable(self.api, name.as_ptr(), value.as_ptr()) };
    }

    /// Reads one line from tightly packed 8-bit RGB pixels (top row first).
    pub fn read_line_rgb(&mut self, rgb: &[u8], width: u32, height: u32) -> Result<Line> {
        if width == 0 || height == 0 {
            return Err(Error::BadImage("empty"));
        }
        if rgb.len() != width as usize * height as usize * 3 {
            return Err(Error::BadImage(
                "buffer size does not match width x height x 3",
            ));
        }
        let (w, h) = (to_c_int(width)?, to_c_int(height)?);
        // SAFETY: `rgb` holds h rows of w*3 bytes and stays borrowed until Clear below;
        // the returned text is freed with TessDeleteText.
        unsafe {
            ffi::TessBaseAPISetImage(self.api, rgb.as_ptr(), w, h, 3, w * 3);
            ffi::TessBaseAPISetSourceResolution(self.api, 70);
            let raw: *mut c_char = ffi::TessBaseAPIGetUTF8Text(self.api);
            let confidence = ffi::TessBaseAPIMeanTextConf(self.api).clamp(0, 100) as u8;
            if raw.is_null() {
                ffi::TessBaseAPIClear(self.api);
                return Err(Error::NoText);
            }
            let text = CStr::from_ptr(raw)
                .to_string_lossy()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            ffi::TessDeleteText(raw);
            ffi::TessBaseAPIClear(self.api);
            Ok(Line { text, confidence })
        }
    }
}

fn to_c_int(v: u32) -> Result<c_int> {
    c_int::try_from(v).map_err(|_| Error::BadImage("too large"))
}

impl Drop for Ocr {
    fn drop(&mut self) {
        // SAFETY: handle came from TessBaseAPICreate and is dropped once.
        unsafe {
            ffi::TessBaseAPIEnd(self.api);
            ffi::TessBaseAPIDelete(self.api);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn strips_the_verbatim_prefix() {
        assert_eq!(
            super::plain_path(r"\\?\D:\app\tessdata"),
            r"D:\app\tessdata"
        );
        assert_eq!(super::plain_path(r"D:\app\tessdata"), r"D:\app\tessdata");
        assert_eq!(
            super::plain_path(r"\\?\UNC\server\share"),
            r"\\?\UNC\server\share"
        );
    }

    use super::*;
    use std::path::PathBuf;

    fn tessdata() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../resources/tessdata")
    }

    #[test]
    fn missing_model_is_an_init_error() {
        let err = Ocr::new(&tessdata(), "no-such-language")
            .err()
            .expect("init must fail");
        assert!(matches!(err, Error::Init { .. }), "{err}");
    }

    #[test]
    fn rejects_mismatched_buffers() {
        let mut ocr = Ocr::new(&tessdata(), "vie").unwrap();
        assert!(matches!(
            ocr.read_line_rgb(&[0; 5], 2, 1),
            Err(Error::BadImage(_))
        ));
        assert!(matches!(
            ocr.read_line_rgb(&[], 0, 0),
            Err(Error::BadImage(_))
        ));
    }

    #[test]
    fn blank_line_has_low_confidence() {
        // Tesseract invents a few symbols on a uniform image (it read "%£" here), which is
        // why callers only OCR cells that `petitlens_domain::toast::cut_line` found text in.
        let mut ocr = Ocr::new(&tessdata(), "vie").unwrap();
        let line = ocr
            .read_line_rgb(&vec![30u8; 200 * 40 * 3], 200, 40)
            .unwrap();
        assert!(line.confidence < 50, "{line:?}");
    }
}
