//! Record mode: saves the toast region each time a new, stable block of bright
//! text appears there, to build an OCR test set while the user plays.
//!
//! Detection is a first take on the XOR gate from the plan: a binary mask of
//! white-ish pixels is compared between frames. A frame is saved when the mask
//! has been stable for two processed frames and differs from the last saved one.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Graphics::Capture::Direct3D11CaptureFrame;
use windows::Win32::Foundation::E_FAIL;
use windows::core::{Error, Result};

use crate::capture::json_str;
use crate::gpu::{self, CaptureSession, FrameTexture, Readback, Region, SessionOptions};
use crate::monitors::{self, Monitor};
use crate::sysinfo;

/// A pixel counts as text when all three channels are at least this bright.
const TEXT_MIN_CHANNEL: u8 = 190;
/// Mask coverage (share of ROI pixels) below which the ROI is treated as empty.
/// Measured on 1080p: one long toast line covers about 1.5 %, a three-letter name about 0.2 %.
const MIN_COVERAGE: f32 = 0.0015;
/// Above this coverage the ROI is probably bright scenery (snow, sky), not text.
const MAX_COVERAGE: f32 = 0.25;
/// Masks closer than this between consecutive frames count as stable.
const STABLE_XOR: f32 = 0.12;
/// A stable mask must differ at least this much from the last saved one.
const NEW_XOR: f32 = 0.30;
/// Consecutive empty frames after which the next toast counts as new even if identical.
const GONE_FRAMES: u32 = 2;
/// Only the left part of the ROI is scanned: toast lines start at the left edge, while
/// interaction prompts (cream circles) can appear on the right.
const TEXT_COLUMNS_SHARE: f32 = 0.85;

pub struct RecordOptions {
    pub monitor: Option<usize>,
    pub adapter: Option<u32>,
    pub seconds: u64,
    pub interval_ms: u64,
    pub game_exe: String,
    pub out_dir: PathBuf,
    pub session: String,
    /// ROI in the 1280x720 reference frame (default: MaaPetit's toast ROI).
    pub roi_ref: (u32, u32, u32, u32),
}

pub fn run(options: &RecordOptions) -> Result<()> {
    let monitor = pick_monitor(options.monitor)?;
    let session_dir = options.out_dir.join(&options.session);
    fs::create_dir_all(&session_dir).map_err(io_error)?;
    let first_index = count_png(&session_dir);
    let labels = OpenOptions::new()
        .create(true)
        .append(true)
        .open(session_dir.join("labels.jsonl"))
        .map_err(io_error)?;

    let (device, context, adapter_name) = gpu::create_device(options.adapter)?;
    let recorder = Arc::new(Mutex::new(Recorder {
        readback: Readback::new(device.clone(), context),
        roi_ref: options.roi_ref,
        interval: Duration::from_millis(options.interval_ms),
        last_processed: None,
        game: None,
        prev_mask: None,
        last_saved: None,
        empty_frames: 0,
        session_dir: session_dir.clone(),
        session: options.session.clone(),
        next_index: first_index,
        started: Instant::now(),
        labels,
        processed: 0,
        saved: 0,
        errors: Vec::new(),
    }));

    let handler_state = Arc::clone(&recorder);
    let (session, flags) = CaptureSession::start(
        &monitor,
        &device,
        &SessionOptions {
            hdr: monitor.hdr.unwrap_or(false),
            interval_ms: options.interval_ms,
            min_update: true,
            remove_border: true,
        },
        move |frame| {
            if let Ok(mut state) = handler_state.lock()
                && let Err(error) = state.on_frame(frame)
                && state.errors.len() < 10
            {
                state.errors.push(format!("{:?}: {}", error.code(), error.message()));
            }
        },
    )?;

    println!("Monitor:  {}", monitor.describe());
    println!("Device:   {adapter_name}");
    println!(
        "Session:  cursor hidden {} | border removed {} | MinUpdateInterval {}",
        flags.cursor_hidden, flags.border_removed, flags.min_update
    );
    println!("Saving to {}", session_dir.display());
    println!(
        "Recording for up to {} s while {} is in the foreground. Press Ctrl+C to stop early.",
        options.seconds, options.game_exe
    );

    let started = Instant::now();
    let cpu_start = (sysinfo::process_cpu_time(), Instant::now());
    let mut in_game = false;
    let mut game_secs = 0.0f64;
    let mut peak_memory = 0.0f64;
    let tick = Duration::from_millis(200);
    while started.elapsed() < Duration::from_secs(options.seconds) {
        std::thread::sleep(tick);
        let area = crate::foreground::current()
            .filter(|fg| fg.exe_name().eq_ignore_ascii_case(&options.game_exe))
            .and_then(|fg| game_area(&monitor, &fg));
        if area.is_some() != in_game {
            in_game = area.is_some();
            println!(
                "{:>6.1}s  {}",
                started.elapsed().as_secs_f64(),
                if in_game { "game in foreground: recording" } else { "game not in foreground: paused" }
            );
        }
        if in_game {
            game_secs += tick.as_secs_f64();
        }
        peak_memory = peak_memory.max(sysinfo::process_memory().working_set_mb);
        if let Ok(mut state) = recorder.lock() {
            state.game = area;
        }
    }
    let cpu_end = (sysinfo::process_cpu_time(), Instant::now());
    session.stop()?;

    let state = recorder.lock().map_err(|_| Error::new(E_FAIL, "state lock poisoned"))?;
    let wall = cpu_end.1.duration_since(cpu_start.1).as_secs_f64().max(1e-6);
    let cpu = 100.0 * ((cpu_end.0 - cpu_start.0) as f64 / 1e7) / wall / sysinfo::logical_cores() as f64;
    println!();
    println!("=== record {} ===", options.session);
    println!(
        "Time with game in foreground: {game_secs:.0} s | frames processed {} | toasts saved {}",
        state.processed, state.saved
    );
    println!("CPU {cpu:.2} % of all cores | peak working set {peak_memory:.1} MB");
    for error in &state.errors {
        println!("Error in frame handler: {error}");
    }
    Ok(())
}

/// The game's client area inside the captured monitor, plus the display mode.
#[derive(Clone, Copy, Debug)]
struct GameArea {
    region: Region,
    windowed: bool,
}

fn game_area(monitor: &Monitor, fg: &crate::foreground::Foreground) -> Option<GameArea> {
    let client = fg.client?;
    let left = (client.left - monitor.rect.left).max(0) as u32;
    let top = (client.top - monitor.rect.top).max(0) as u32;
    let right = (client.right - monitor.rect.left).clamp(0, monitor.width()) as u32;
    let bottom = (client.bottom - monitor.rect.top).clamp(0, monitor.height()) as u32;
    if right <= left + 64 || bottom <= top + 36 {
        return None; // minimized or off this monitor
    }
    Some(GameArea {
        region: Region {
            x: left,
            y: top,
            w: right - left,
            h: bottom - top,
        },
        // A maximized window also "covers" the monitor, so compare the client area instead.
        windowed: !(left == 0 && top == 0 && right == monitor.width() as u32 && bottom == monitor.height() as u32),
    })
}

struct Mask {
    width: u32,
    height: u32,
    bits: Vec<bool>,
    ones: u32,
}

impl Mask {
    fn from_rgb(rgb: &[u8], width: u32, height: u32) -> Self {
        let scan_columns = (width as f32 * TEXT_COLUMNS_SHARE) as usize;
        let bits: Vec<bool> = rgb
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .map(|(i, p)| i % width as usize <= scan_columns && p[0].min(p[1]).min(p[2]) >= TEXT_MIN_CHANNEL)
            .collect();
        let ones = bits.iter().filter(|&&b| b).count() as u32;
        Self {
            width,
            height,
            bits,
            ones,
        }
    }

    fn coverage(&self) -> f32 {
        self.ones as f32 / self.bits.len().max(1) as f32
    }

    /// XOR / OR ratio from the plan; 1.0 when the sizes differ.
    fn xor_ratio(&self, other: &Mask) -> f32 {
        if self.width != other.width || self.height != other.height {
            return 1.0;
        }
        let (mut xor, mut or) = (0u32, 0u32);
        for (&a, &b) in self.bits.iter().zip(&other.bits) {
            xor += u32::from(a != b);
            or += u32::from(a || b);
        }
        xor as f32 / or.max(1) as f32
    }
}

struct Recorder {
    readback: Readback,
    roi_ref: (u32, u32, u32, u32),
    interval: Duration,
    last_processed: Option<Instant>,
    game: Option<GameArea>,
    prev_mask: Option<Mask>,
    last_saved: Option<Mask>,
    empty_frames: u32,
    session_dir: PathBuf,
    session: String,
    next_index: u32,
    started: Instant,
    labels: File,
    processed: u64,
    saved: u64,
    errors: Vec<String>,
}

impl Recorder {
    fn on_frame(&mut self, frame: &Direct3D11CaptureFrame) -> Result<()> {
        let Some(game) = self.game else {
            self.prev_mask = None;
            return Ok(());
        };
        let now = Instant::now();
        if let Some(last) = self.last_processed
            && now.duration_since(last) < self.interval
        {
            return Ok(());
        }
        self.last_processed = Some(now);
        self.processed += 1;

        let texture = FrameTexture::from_frame(frame)?;
        let roi = gpu::toast_roi(self.roi_ref, game.region, texture.width, texture.height);
        let (rgb, _) = self.readback.read(&texture, roi, "roi")?;
        let mask = Mask::from_rgb(&rgb, roi.w, roi.h);
        let coverage = mask.coverage();

        if !(MIN_COVERAGE..=MAX_COVERAGE).contains(&coverage) {
            self.empty_frames += 1;
            if self.empty_frames >= GONE_FRAMES {
                self.last_saved = None;
            }
            self.prev_mask = Some(mask);
            return Ok(());
        }
        self.empty_frames = 0;

        let stable = self
            .prev_mask
            .as_ref()
            .is_some_and(|prev| prev.xor_ratio(&mask) < STABLE_XOR);
        let is_new = self
            .last_saved
            .as_ref()
            .is_none_or(|saved| saved.xor_ratio(&mask) >= NEW_XOR);
        if stable && is_new {
            self.save(&rgb, roi, game, coverage)?;
            self.last_saved = Some(mask);
            self.prev_mask = None;
        } else {
            self.prev_mask = Some(mask);
        }
        Ok(())
    }

    fn save(&mut self, rgb: &[u8], roi: Region, game: GameArea, coverage: f32) -> Result<()> {
        let index = self.next_index;
        self.next_index += 1;
        let file = format!("{}-{index:03}.png", self.session);
        crate::image::write_png(&self.session_dir.join(&file), roi.w, roi.h, rgb).map_err(io_error)?;
        let t = self.started.elapsed().as_secs_f64();
        let mode = if game.windowed { "windowed" } else { "borderless" };
        let line = format!(
            "{{\"file\":{},\"index\":{index},\"t_s\":{t:.2},\"mode\":\"{mode}\",\"roi\":[{},{},{},{}],\"game\":[{},{},{},{}],\"text_coverage\":{coverage:.4},\"label\":null}}",
            json_str(&file),
            roi.x, roi.y, roi.w, roi.h,
            game.region.x, game.region.y, game.region.w, game.region.h,
        );
        writeln!(self.labels, "{line}").map_err(io_error)?;
        self.labels.flush().map_err(io_error)?;
        self.saved += 1;
        println!("{t:>6.1}s  saved #{index:03}  {mode:<10}  text {:.1}%", coverage * 100.0);
        Ok(())
    }
}

fn pick_monitor(index: Option<usize>) -> Result<Monitor> {
    let all = monitors::list()?;
    let chosen = match index {
        Some(i) => all.into_iter().find(|m| m.index == i),
        None => all.into_iter().find(|m| m.primary),
    };
    chosen.ok_or_else(|| Error::new(E_FAIL, "monitor not found; run `capture-probe monitors`"))
}

fn count_png(dir: &std::path::Path) -> u32 {
    fs::read_dir(dir).map_or(0, |entries| {
        entries
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|x| x == "png"))
            .count() as u32
    })
}

fn io_error(error: std::io::Error) -> Error {
    Error::new(E_FAIL, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::Mask;

    fn mask(bits: &[bool]) -> Mask {
        Mask {
            width: bits.len() as u32,
            height: 1,
            ones: bits.iter().filter(|&&b| b).count() as u32,
            bits: bits.to_vec(),
        }
    }

    #[test]
    fn xor_ratio_is_zero_for_identical_masks_and_one_for_disjoint() {
        let a = mask(&[true, true, false, false]);
        let b = mask(&[false, false, true, true]);
        assert_eq!(a.xor_ratio(&a), 0.0);
        assert_eq!(a.xor_ratio(&b), 1.0);
    }

    #[test]
    fn xor_ratio_ignores_shared_background() {
        let a = mask(&[true, true, true, false, false, false, false, false]);
        let b = mask(&[true, true, false, false, false, false, false, false]);
        assert!((a.xor_ratio(&b) - 1.0 / 3.0).abs() < 1e-6);
    }
}
