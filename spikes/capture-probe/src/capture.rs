//! Per-monitor WGC capture experiment.
//!
//! Captures one monitor with the settings planned for the product (cursor hidden,
//! border removed, MinUpdateInterval), copies only small regions to the CPU and
//! records what that costs.

use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Graphics::Capture::Direct3D11CaptureFrame;
use windows::Win32::Foundation::E_FAIL;
use windows::core::{Error, Result};

use crate::gpu::{self, CaptureSession, FrameTexture, Readback, Region, SessionFlags, SessionOptions};
use crate::monitors::{self, Monitor};
use crate::pixels::PixelKind;
use crate::sysinfo::{self, Memory};
use crate::{CaptureOptions, FormatChoice};

/// Side of the square sampled at the screen center to detect black frames.
const CENTER_SAMPLE: u32 = 128;

pub fn run(options: &CaptureOptions) -> Result<()> {
    let monitor = pick_monitor(options.monitor)?;
    let use_hdr = match options.format {
        FormatChoice::Auto => monitor.hdr.unwrap_or(false),
        FormatChoice::Sdr => false,
        FormatChoice::Hdr => true,
    };
    let (device, context, adapter_name) = gpu::create_device(options.adapter)?;
    fs::create_dir_all(&options.out_dir).map_err(io_error)?;
    let shared = Arc::new(Mutex::new(Shared::new(
        Readback::new(device.clone(), context),
        Duration::from_millis(options.interval_ms),
        options.out_dir.join(&options.label),
    )));
    let handler_state = Arc::clone(&shared);
    let (session, flags) = CaptureSession::start(
        &monitor,
        &device,
        &SessionOptions {
            hdr: use_hdr,
            interval_ms: options.interval_ms,
            min_update: options.min_update,
            remove_border: options.remove_border,
        },
        move |frame| {
            if let Ok(mut state) = handler_state.lock()
                && let Err(error) = state.on_frame(frame)
            {
                state.record_error(&error);
            }
        },
    )?;

    println!("Monitor:  {}", monitor.describe());
    println!("Device:   {adapter_name}");
    println!(
        "Format:   {} | interval {} ms | MinUpdateInterval {}",
        if use_hdr { "RGBA16F (HDR)" } else { "BGRA8 (SDR)" },
        options.interval_ms,
        if options.min_update { "on" } else { "off" }
    );
    println!("Running {} s. Use the game normally; this tool never sends input.", options.seconds);

    let started = Instant::now();
    let warmup = Duration::from_secs((options.seconds / 4).clamp(1, 3));
    let mut cpu_start: Option<(u64, Instant)> = None;
    let mut memory_samples: Vec<Memory> = Vec::new();
    let mut foreground_exes: BTreeSet<String> = BTreeSet::new();
    let mut next_progress = Duration::from_secs(5);
    while started.elapsed() < Duration::from_secs(options.seconds) {
        std::thread::sleep(Duration::from_millis(500));
        if cpu_start.is_none() && started.elapsed() >= warmup {
            cpu_start = Some((sysinfo::process_cpu_time(), Instant::now()));
        }
        if cpu_start.is_some() {
            memory_samples.push(sysinfo::process_memory());
        }
        if let Some(fg) = crate::foreground::current() {
            foreground_exes.insert(fg.exe_name().to_owned());
        }
        if started.elapsed() >= next_progress {
            if let Ok(state) = shared.lock() {
                println!(
                    "  {:>3.0}s  frames arrived {:>5}  processed {:>4}  black {:>4}",
                    started.elapsed().as_secs_f64(),
                    state.counters.arrived,
                    state.counters.processed,
                    state.counters.black
                );
            }
            next_progress += Duration::from_secs(5);
        }
    }
    let cpu_end = (sysinfo::process_cpu_time(), Instant::now());

    session.stop()?;

    let state = shared.lock().map_err(|_| Error::new(E_FAIL, "state lock poisoned"))?;
    state.save_last_roi();
    let report = Report {
        label: options.label.clone(),
        monitor: monitor.describe(),
        device: adapter_name,
        hdr_format: use_hdr,
        interval_ms: options.interval_ms,
        flags,
        cpu_percent: cpu_start.map_or(0.0, |(cpu0, t0)| {
            let cpu_seconds = (cpu_end.0 - cpu0) as f64 / 1e7;
            let wall = cpu_end.1.duration_since(t0).as_secs_f64().max(1e-6);
            100.0 * cpu_seconds / wall / sysinfo::logical_cores() as f64
        }),
        memory_avg: average_memory(&memory_samples),
        memory_peak: peak_memory(&memory_samples),
        foreground_exes: foreground_exes.into_iter().collect(),
        counters: state.counters.clone(),
        errors: state.errors.clone(),
    };
    report.print();
    report.append_json(&options.out_dir.join("results.jsonl"));
    println!("Images saved with prefix: {}", options.out_dir.join(&options.label).display());
    Ok(())
}

fn pick_monitor(index: Option<usize>) -> Result<Monitor> {
    let all = monitors::list()?;
    let chosen = match index {
        Some(i) => all.into_iter().find(|m| m.index == i),
        None => all.into_iter().find(|m| m.primary),
    };
    chosen.ok_or_else(|| Error::new(E_FAIL, "monitor not found; run `capture-probe monitors`"))
}

fn center_region(width: u32, height: u32) -> Region {
    let side = CENTER_SAMPLE.min(width).min(height);
    Region {
        x: (width - side) / 2,
        y: (height - side) / 2,
        w: side,
        h: side,
    }
}

#[derive(Clone, Debug, Default)]
struct Counters {
    arrived: u64,
    processed: u64,
    black: u64,
    first_arrival: Option<Instant>,
    last_arrival: Option<Instant>,
    /// GPU copy + map + CPU conversion of ROI and center sample, per processed frame.
    readback_ms: Vec<f64>,
    /// From frame composition (SystemRelativeTime) to the end of readback.
    latency_ms: Vec<f64>,
    frame_size: Option<(u32, u32)>,
    roi: Option<(u32, u32, u32, u32)>,
    pixel_format: Option<&'static str>,
    roi_peak_nits: Option<f32>,
    roi_over_white_max: f32,
    roi_mean_luma_last: f32,
}

struct Shared {
    readback: Readback,
    interval: Duration,
    image_prefix: PathBuf,
    last_processed: Option<Instant>,
    saved_first: bool,
    last_roi: Option<(u32, u32, Vec<u8>)>,
    counters: Counters,
    errors: Vec<String>,
}

impl Shared {
    fn new(readback: Readback, interval: Duration, image_prefix: PathBuf) -> Self {
        Self {
            readback,
            interval,
            image_prefix,
            last_processed: None,
            saved_first: false,
            last_roi: None,
            counters: Counters::default(),
            errors: Vec::new(),
        }
    }

    fn record_error(&mut self, error: &Error) {
        if self.errors.len() < 10 {
            self.errors.push(format!("{:?}: {}", error.code(), error.message()));
        }
    }

    fn on_frame(&mut self, frame: &Direct3D11CaptureFrame) -> Result<()> {
        let now = Instant::now();
        self.counters.arrived += 1;
        self.counters.first_arrival.get_or_insert(now);
        self.counters.last_arrival = Some(now);
        if let Some(last) = self.last_processed
            && now.duration_since(last) < self.interval
        {
            return Ok(());
        }
        self.last_processed = Some(now);

        let frame_time = frame.SystemRelativeTime()?.duration;
        let started = Instant::now();
        let texture = FrameTexture::from_frame(frame)?;
        let (width, height) = (texture.width, texture.height);
        let whole = Region { x: 0, y: 0, w: width, h: height };
        let roi = gpu::toast_roi(gpu::TOAST_ROI_REF, whole, width, height);
        let (roi_rgb, roi_stats) = self.readback.read(&texture, roi, "roi")?;
        let (_, center_stats) = self.readback.read(&texture, center_region(width, height), "center")?;
        let readback_ms = started.elapsed().as_secs_f64() * 1e3;
        let latency_ms = (sysinfo::qpc_now_100ns() - frame_time) as f64 / 1e4;

        let c = &mut self.counters;
        c.processed += 1;
        c.readback_ms.push(readback_ms);
        if latency_ms.is_finite() && latency_ms >= 0.0 {
            c.latency_ms.push(latency_ms);
        }
        if roi_stats.is_black() && center_stats.is_black() {
            c.black += 1;
        }
        c.frame_size = Some((width, height));
        c.roi = Some((roi.x, roi.y, roi.w, roi.h));
        c.pixel_format = Some(match texture.kind {
            PixelKind::Bgra8 => "BGRA8",
            PixelKind::Rgba16Float => "RGBA16F",
        });
        if let Some(nits) = roi_stats.peak_nits {
            c.roi_peak_nits = Some(c.roi_peak_nits.map_or(nits, |p| p.max(nits)));
        }
        c.roi_over_white_max = c.roi_over_white_max.max(roi_stats.over_white_ratio);
        c.roi_mean_luma_last = roi_stats.mean_luma;

        if !self.saved_first {
            self.saved_first = true;
            self.save("roi-first", roi.w, roi.h, &roi_rgb);
            // One-time full-frame readback for visual inspection; not part of the timings.
            if let Ok((rgb, _)) = self.readback.read(&texture, whole, "full") {
                self.save("full-first", width, height, &rgb);
            }
            self.readback.release("full");
        }
        self.last_roi = Some((roi.w, roi.h, roi_rgb));
        Ok(())
    }

    fn save(&self, name: &str, width: u32, height: u32, rgb: &[u8]) {
        let path = image_path(&self.image_prefix, name);
        if let Err(error) = crate::image::write_png(&path, width, height, rgb) {
            eprintln!("could not save {}: {error}", path.display());
        }
    }

    fn save_last_roi(&self) {
        if let Some((w, h, rgb)) = &self.last_roi {
            self.save("roi-last", *w, *h, rgb);
        }
    }
}

fn image_path(prefix: &Path, name: &str) -> PathBuf {
    let file = format!(
        "{}-{name}.png",
        prefix.file_name().map_or_else(|| "capture".into(), |f| f.to_string_lossy())
    );
    prefix.with_file_name(file)
}

fn io_error(error: std::io::Error) -> Error {
    Error::new(E_FAIL, error.to_string())
}

fn average_memory(samples: &[Memory]) -> Memory {
    let n = samples.len().max(1) as f64;
    Memory {
        working_set_mb: samples.iter().map(|m| m.working_set_mb).sum::<f64>() / n,
        private_mb: samples.iter().map(|m| m.private_mb).sum::<f64>() / n,
    }
}

fn peak_memory(samples: &[Memory]) -> Memory {
    Memory {
        working_set_mb: samples.iter().map(|m| m.working_set_mb).fold(0.0, f64::max),
        private_mb: samples.iter().map(|m| m.private_mb).fold(0.0, f64::max),
    }
}

struct Report {
    label: String,
    monitor: String,
    device: String,
    hdr_format: bool,
    interval_ms: u64,
    flags: SessionFlags,
    cpu_percent: f64,
    memory_avg: Memory,
    memory_peak: Memory,
    foreground_exes: Vec<String>,
    counters: Counters,
    errors: Vec<String>,
}

impl Report {
    fn arrival_fps(&self) -> f64 {
        match (self.counters.first_arrival, self.counters.last_arrival) {
            (Some(first), Some(last)) if self.counters.arrived > 1 => {
                (self.counters.arrived - 1) as f64 / last.duration_since(first).as_secs_f64().max(1e-6)
            }
            _ => 0.0,
        }
    }

    fn print(&self) {
        let c = &self.counters;
        let (rb50, rb95, rbmax) = sysinfo::percentiles(&c.readback_ms);
        let (lt50, lt95, ltmax) = sysinfo::percentiles(&c.latency_ms);
        println!();
        println!("=== {} ===", self.label);
        println!("Session:   cursor hidden {} | border access {} | border removed {} | MinUpdateInterval {}",
            self.flags.cursor_hidden, self.flags.border_access, self.flags.border_removed, self.flags.min_update);
        println!("Frames:    arrived {} ({:.1} fps) | processed {} | black {}",
            c.arrived, self.arrival_fps(), c.processed, c.black);
        println!("Frame:     {:?} {} | ROI {:?}", c.frame_size, c.pixel_format.unwrap_or("?"), c.roi);
        println!("Readback:  p50 {rb50:.2} ms | p95 {rb95:.2} ms | max {rbmax:.2} ms");
        println!("Latency:   p50 {lt50:.1} ms | p95 {lt95:.1} ms | max {ltmax:.1} ms (composition to readback end)");
        println!("CPU:       {:.2} % of all cores (after warm-up)", self.cpu_percent);
        println!("Memory:    working set avg {:.1} MB, peak {:.1} MB | private avg {:.1} MB, peak {:.1} MB",
            self.memory_avg.working_set_mb, self.memory_peak.working_set_mb,
            self.memory_avg.private_mb, self.memory_peak.private_mb);
        if let Some(nits) = c.roi_peak_nits {
            println!("HDR ROI:   peak {nits:.0} nits | max share above SDR white {:.1} %", c.roi_over_white_max * 100.0);
        }
        println!("Foreground during run: {}", self.foreground_exes.join(", "));
        if c.arrived == 0 {
            println!("NOTE: no frames arrived. WGC only delivers frames when the screen changes; if the game was moving, capture is blocked in this mode.");
        }
        if c.processed > 0 && c.black == c.processed {
            println!("NOTE: every processed frame was black. This is the typical symptom of exclusive fullscreen not being capturable.");
        }
        for error in &self.errors {
            println!("Error in frame handler: {error}");
        }
    }

    fn append_json(&self, path: &Path) {
        let c = &self.counters;
        let (rb50, rb95, rbmax) = sysinfo::percentiles(&c.readback_ms);
        let (lt50, lt95, ltmax) = sysinfo::percentiles(&c.latency_ms);
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let fields = [
            ("timestamp", timestamp.to_string()),
            ("label", json_str(&self.label)),
            ("monitor", json_str(&self.monitor)),
            ("device", json_str(&self.device)),
            ("hdr_format", self.hdr_format.to_string()),
            ("interval_ms", self.interval_ms.to_string()),
            ("cursor_hidden", json_str(&self.flags.cursor_hidden)),
            ("border_access", json_str(&self.flags.border_access)),
            ("border_removed", json_str(&self.flags.border_removed)),
            ("min_update", json_str(&self.flags.min_update)),
            ("frames_arrived", c.arrived.to_string()),
            ("arrival_fps", format!("{:.2}", self.arrival_fps())),
            ("frames_processed", c.processed.to_string()),
            ("frames_black", c.black.to_string()),
            ("readback_ms_p50", format!("{rb50:.3}")),
            ("readback_ms_p95", format!("{rb95:.3}")),
            ("readback_ms_max", format!("{rbmax:.3}")),
            ("latency_ms_p50", format!("{lt50:.2}")),
            ("latency_ms_p95", format!("{lt95:.2}")),
            ("latency_ms_max", format!("{ltmax:.2}")),
            ("cpu_percent", format!("{:.3}", self.cpu_percent)),
            ("working_set_mb_avg", format!("{:.1}", self.memory_avg.working_set_mb)),
            ("working_set_mb_peak", format!("{:.1}", self.memory_peak.working_set_mb)),
            ("private_mb_avg", format!("{:.1}", self.memory_avg.private_mb)),
            ("private_mb_peak", format!("{:.1}", self.memory_peak.private_mb)),
            ("roi_peak_nits", c.roi_peak_nits.map_or("null".to_owned(), |n| format!("{n:.1}"))),
            (
                "foreground_exes",
                format!("[{}]", self.foreground_exes.iter().map(|e| json_str(e)).collect::<Vec<_>>().join(",")),
            ),
            ("errors", self.errors.len().to_string()),
        ];
        let body = fields
            .iter()
            .map(|(key, value)| format!("\"{key}\":{value}"))
            .collect::<Vec<_>>()
            .join(",");
        let written = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .and_then(|mut file| writeln!(file, "{{{body}}}"));
        if let Err(error) = written {
            eprintln!("could not write {}: {error}", path.display());
        }
    }
}

pub fn json_str(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
