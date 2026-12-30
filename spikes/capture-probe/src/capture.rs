//! Per-monitor WGC capture experiment.
//!
//! Captures one monitor with the settings planned for the product (cursor hidden,
//! border removed, MinUpdateInterval), copies only small regions to the CPU and
//! records what that costs.

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureAccess,
    GraphicsCaptureAccessKind, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{E_FAIL, HMODULE};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter, IDXGIDevice, IDXGIFactory1};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{Error, IInspectable, Interface, Result, factory};

use crate::monitors::{self, Monitor, wide_to_string};
use crate::pixels::{self, PixelKind, RegionStats};
use crate::sysinfo::{self, Memory};
use crate::{CaptureOptions, FormatChoice};

/// Toast stack ROI from MaaPetit, in the 1280x720 reference frame.
const TOAST_ROI_REF: (u32, u32, u32, u32) = (64, 326, 450, 128);
/// Side of the square sampled at the screen center to detect black frames.
const CENTER_SAMPLE: u32 = 128;

pub fn run(options: &CaptureOptions) -> Result<()> {
    if !GraphicsCaptureSession::IsSupported()? {
        return Err(Error::new(E_FAIL, "Windows Graphics Capture is not supported on this system"));
    }
    let monitor = pick_monitor(options.monitor)?;
    let use_hdr = match options.format {
        FormatChoice::Auto => monitor.hdr.unwrap_or(false),
        FormatChoice::Sdr => false,
        FormatChoice::Hdr => true,
    };
    let pixel_format = if use_hdr {
        DirectXPixelFormat::R16G16B16A16Float
    } else {
        DirectXPixelFormat::B8G8R8A8UIntNormalized
    };

    let (device, context, adapter_name) = create_device(options.adapter)?;
    let winrt_device: IDirect3DDevice =
        unsafe { CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)? }.cast()?;

    let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
    let item: GraphicsCaptureItem = unsafe { interop.CreateForMonitor(monitor.handle)? };
    let item_size = item.Size()?;

    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt_device, pixel_format, 2, item_size)?;
    let session = pool.CreateCaptureSession(&item)?;

    let cursor_result = session.SetIsCursorCaptureEnabled(false);
    let border_access = if options.remove_border {
        request_borderless_access()
    } else {
        "skipped".to_owned()
    };
    let border_result = if options.remove_border {
        session.SetIsBorderRequired(false)
    } else {
        Ok(())
    };
    let min_update_result = if options.min_update {
        session.SetMinUpdateInterval(TimeSpan {
            duration: (options.interval_ms as i64) * 10_000,
        })
    } else {
        Ok(())
    };

    fs::create_dir_all(&options.out_dir).map_err(io_error)?;
    let shared = Arc::new(Mutex::new(Shared::new(
        device,
        context,
        Duration::from_millis(options.interval_ms),
        options.out_dir.join(&options.label),
    )));

    let handler_state = Arc::clone(&shared);
    let handler = TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |sender, _| {
        let pool = sender.ok()?;
        let frame = pool.TryGetNextFrame()?;
        let outcome = match handler_state.lock() {
            Ok(mut state) => state.on_frame(&frame),
            Err(_) => Ok(()),
        };
        if let Err(error) = outcome
            && let Ok(mut state) = handler_state.lock()
        {
            state.record_error(&error);
        }
        frame.Close()
    });
    let token = pool.FrameArrived(&handler)?;

    println!("Monitor:  {}", monitor.describe());
    println!("Device:   {adapter_name}");
    println!(
        "Format:   {} | interval {} ms | MinUpdateInterval {}",
        if use_hdr { "RGBA16F (HDR)" } else { "BGRA8 (SDR)" },
        options.interval_ms,
        if options.min_update { "on" } else { "off" }
    );
    println!("Running {} s. Use the game normally; this tool never sends input.", options.seconds);

    session.StartCapture()?;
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

    pool.RemoveFrameArrived(token)?;
    session.Close()?;
    pool.Close()?;

    let state = shared.lock().map_err(|_| Error::new(E_FAIL, "state lock poisoned"))?;
    state.save_last_roi();
    let report = Report {
        label: options.label.clone(),
        monitor: monitor.describe(),
        device: adapter_name,
        hdr_format: use_hdr,
        interval_ms: options.interval_ms,
        cursor_hidden: outcome_text(&cursor_result),
        border_access,
        border_removed: if options.remove_border {
            outcome_text(&border_result)
        } else {
            "skipped".to_owned()
        },
        min_update: if options.min_update {
            outcome_text(&min_update_result)
        } else {
            "skipped".to_owned()
        },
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

fn create_device(adapter: Option<u32>) -> Result<(ID3D11Device, ID3D11DeviceContext, String)> {
    let dxgi_adapter: Option<IDXGIAdapter> = match adapter {
        Some(index) => {
            let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
            Some(unsafe { factory.EnumAdapters1(index)? }.cast()?)
        }
        None => None,
    };
    let driver = if dxgi_adapter.is_some() {
        D3D_DRIVER_TYPE_UNKNOWN
    } else {
        D3D_DRIVER_TYPE_HARDWARE
    };
    let mut device = None;
    let mut context = None;
    unsafe {
        D3D11CreateDevice(
            dxgi_adapter.as_ref(),
            driver,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
    }
    let device: ID3D11Device = device.ok_or_else(|| Error::new(E_FAIL, "no D3D11 device"))?;
    let context = context.ok_or_else(|| Error::new(E_FAIL, "no D3D11 context"))?;
    let name = unsafe { device.cast::<IDXGIDevice>()?.GetAdapter()?.GetDesc() }
        .map(|d| wide_to_string(&d.Description))
        .unwrap_or_default();
    Ok((device, context, name))
}

/// Asks Windows for borderless capture access, with a timeout in case it shows a prompt.
fn request_borderless_access() -> String {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let status = GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless)
            .and_then(|operation| operation.join());
        let _ = sender.send(status);
    });
    match receiver.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(status)) => match status.0 {
            0 => "denied by system".to_owned(),
            1 => "not declared by app".to_owned(),
            2 => "denied by user".to_owned(),
            3 => "user prompt required".to_owned(),
            4 => "allowed".to_owned(),
            other => format!("status {other}"),
        },
        Ok(Err(error)) => format!("error: {}", error.message()),
        Err(_) => "timed out (a prompt may be open)".to_owned(),
    }
}

#[derive(Clone, Copy, Debug)]
struct Region {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// Scales the reference toast ROI to the frame. Assumes a 16:9 game image filling
/// the monitor; letterbox handling is a Phase 3 concern.
fn toast_roi(width: u32, height: u32) -> Region {
    let (x, y, w, h) = TOAST_ROI_REF;
    let sx = |v: u32| v * width / 1280;
    let sy = |v: u32| v * height / 720;
    clamp_region(Region { x: sx(x), y: sy(y), w: sx(w), h: sy(h) }, width, height)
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

fn clamp_region(r: Region, width: u32, height: u32) -> Region {
    let x = r.x.min(width.saturating_sub(1));
    let y = r.y.min(height.saturating_sub(1));
    Region {
        x,
        y,
        w: r.w.min(width - x).max(1),
        h: r.h.min(height - y).max(1),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Slot {
    Roi,
    Center,
    Full,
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
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    interval: Duration,
    image_prefix: PathBuf,
    last_processed: Option<Instant>,
    staging: HashMap<Slot, (ID3D11Texture2D, u32, u32, DXGI_FORMAT)>,
    saved_first: bool,
    last_roi: Option<(u32, u32, Vec<u8>)>,
    counters: Counters,
    errors: Vec<String>,
}

// SAFETY: all access to the D3D11 device and immediate context goes through the
// surrounding Mutex, so the context is never used from two threads at once.
unsafe impl Send for Shared {}

impl Shared {
    fn new(
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        interval: Duration,
        image_prefix: PathBuf,
    ) -> Self {
        Self {
            device,
            context,
            interval,
            image_prefix,
            last_processed: None,
            staging: HashMap::new(),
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
        let texture: ID3D11Texture2D =
            unsafe { frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        let content = frame.ContentSize()?;
        let width = (content.Width.max(1) as u32).min(desc.Width);
        let height = (content.Height.max(1) as u32).min(desc.Height);
        let kind = pixel_kind(desc.Format)?;

        let roi = toast_roi(width, height);
        let (roi_rgb, roi_stats) = self.read_region(&texture, desc.Format, kind, roi, Slot::Roi)?;
        let (_, center_stats) =
            self.read_region(&texture, desc.Format, kind, center_region(width, height), Slot::Center)?;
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
        c.pixel_format = Some(match kind {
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
            let full = Region { x: 0, y: 0, w: width, h: height };
            if let Ok((rgb, _)) = self.read_region(&texture, desc.Format, kind, full, Slot::Full) {
                self.save("full-first", width, height, &rgb);
            }
            self.staging.remove(&Slot::Full);
        }
        self.last_roi = Some((roi.w, roi.h, roi_rgb));
        Ok(())
    }

    fn read_region(
        &mut self,
        source: &ID3D11Texture2D,
        format: DXGI_FORMAT,
        kind: PixelKind,
        region: Region,
        slot: Slot,
    ) -> Result<(Vec<u8>, RegionStats)> {
        let staging = self.staging_texture(slot, format, region.w, region.h)?;
        let source_box = D3D11_BOX {
            left: region.x,
            top: region.y,
            front: 0,
            right: region.x + region.w,
            bottom: region.y + region.h,
            back: 1,
        };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            self.context
                .CopySubresourceRegion(&staging, 0, 0, 0, 0, source, 0, Some(&source_box));
            self.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        }
        // SAFETY: the staging texture is `region.h` rows of `RowPitch` bytes while mapped.
        let result = unsafe {
            pixels::convert(
                mapped.pData as *const u8,
                mapped.RowPitch as usize,
                region.w as usize,
                region.h as usize,
                kind,
            )
        };
        unsafe { self.context.Unmap(&staging, 0) };
        Ok(result)
    }

    fn staging_texture(
        &mut self,
        slot: Slot,
        format: DXGI_FORMAT,
        width: u32,
        height: u32,
    ) -> Result<ID3D11Texture2D> {
        if let Some((texture, w, h, f)) = self.staging.get(&slot)
            && *w == width
            && *h == height
            && *f == format
        {
            return Ok(texture.clone());
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut texture = None;
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut texture))? };
        let texture = texture.ok_or_else(|| Error::new(E_FAIL, "no staging texture"))?;
        self.staging.insert(slot, (texture.clone(), width, height, format));
        Ok(texture)
    }

    fn save(&self, name: &str, width: u32, height: u32, rgb: &[u8]) {
        let path = image_path(&self.image_prefix, name);
        if let Err(error) = crate::bmp::write_rgb(&path, width, height, rgb) {
            eprintln!("could not save {}: {error}", path.display());
        }
    }

    fn save_last_roi(&self) {
        if let Some((w, h, rgb)) = &self.last_roi {
            self.save("roi-last", *w, *h, rgb);
        }
    }
}

fn pixel_kind(format: DXGI_FORMAT) -> Result<PixelKind> {
    match format {
        DXGI_FORMAT_B8G8R8A8_UNORM => Ok(PixelKind::Bgra8),
        DXGI_FORMAT_R16G16B16A16_FLOAT => Ok(PixelKind::Rgba16Float),
        other => Err(Error::new(E_FAIL, format!("unexpected frame format {}", other.0))),
    }
}

fn image_path(prefix: &Path, name: &str) -> PathBuf {
    let file = format!(
        "{}-{name}.bmp",
        prefix.file_name().map_or_else(|| "capture".into(), |f| f.to_string_lossy())
    );
    prefix.with_file_name(file)
}

fn outcome_text(result: &Result<()>) -> String {
    match result {
        Ok(()) => "ok".to_owned(),
        Err(error) => format!("unsupported ({:?})", error.code()),
    }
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
    cursor_hidden: String,
    border_access: String,
    border_removed: String,
    min_update: String,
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
            self.cursor_hidden, self.border_access, self.border_removed, self.min_update);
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
            ("cursor_hidden", json_str(&self.cursor_hidden)),
            ("border_access", json_str(&self.border_access)),
            ("border_removed", json_str(&self.border_removed)),
            ("min_update", json_str(&self.min_update)),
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

fn json_str(value: &str) -> String {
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
