//! One Windows Graphics Capture session per monitor, reading back only small regions.
//!
//! Each accepted frame goes through two steps on the capture thread:
//! 1. the requested regions are copied on the GPU into staging textures of the current
//!    set, which costs almost nothing on the CPU;
//! 2. the other set, copied one cycle earlier and long finished by the GPU, is mapped,
//!    converted to RGB and handed to the callback.
//!
//! The callback therefore sees each crop one cycle (about 250 ms) after it was on
//! screen, without ever waiting on the GPU. A capture stops producing frames while the
//! screen is static; the pending crops are then delivered with the next change.

use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Graphics::Capture::{
    Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureAccess,
    GraphicsCaptureAccessKind, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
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
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter, IDXGIDevice, IDXGIFactory1,
};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{Error, IInspectable, Interface, Result, factory};

use crate::foreground::WindowId;
use crate::geometry::Region;
use crate::monitor::Monitor;
use crate::pixels::{self, CropStats, PixelKind};

#[derive(Clone, Copy, Debug)]
pub struct CaptureOptions {
    /// Shortest time between two accepted frames.
    pub interval: Duration,
    /// Capture in scRGB half floats and tone-map; use when the monitor runs in HDR.
    pub hdr: bool,
    /// Desktop SDR white level in nits, used by the HDR path only.
    pub sdr_white_nits: f32,
}

impl Default for CaptureOptions {
    fn default() -> Self {
        Self {
            interval: Duration::from_millis(250),
            hdr: false,
            sdr_white_nits: 203.0,
        }
    }
}

/// Which optional session settings Windows accepted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionInfo {
    pub cursor_hidden: bool,
    pub border_removed: bool,
    /// False on Windows builds without `MinUpdateInterval`; frames are then dropped on
    /// the receiving side instead, after the GPU has produced them.
    pub min_update_interval: bool,
}

/// One requested region read back from a frame.
#[derive(Clone, Debug)]
pub struct Crop {
    /// The region as read, after cutting it to the frame.
    pub region: Region,
    /// Packed RGB, `region.w * region.h * 3` bytes.
    pub rgb: Vec<u8>,
    pub stats: CropStats,
}

/// The crops of one frame, in the order of the regions they were requested with.
#[derive(Clone, Debug)]
pub struct CaptureFrame {
    /// When the frame was composed, on the QPC clock (`SystemRelativeTime`).
    pub time: Duration,
    pub frame_width: u32,
    pub frame_height: u32,
    /// The index into the requested regions of each crop; regions outside the frame
    /// are skipped.
    pub crops: Vec<(usize, Crop)>,
}

/// A running capture of one monitor. Dropping it without [`Capturer::stop`] also ends
/// the session.
pub struct Capturer {
    /// Taken when the session is closed, so closing happens once.
    running: Option<Running>,
    regions: Arc<Mutex<Vec<Region>>>,
}

struct Running {
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    token: i64,
}

impl Capturer {
    /// Starts capturing the whole of `monitor`. `on_frame` runs on a capture thread for
    /// each frame with at least one region set; keep it short and hand heavy work
    /// elsewhere.
    pub fn start<F>(
        monitor: &Monitor,
        options: CaptureOptions,
        on_frame: F,
    ) -> Result<(Self, SessionInfo)>
    where
        F: FnMut(CaptureFrame) + Send + 'static,
    {
        let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForMonitor(monitor.id.handle())? };
        Self::start_item(item, monitor.adapter_index, options, on_frame)
    }

    /// Starts capturing one window: its own content, even while other windows cover it.
    /// Frames span the window's visible bounds (title bar and frame included for a
    /// framed window; see [`crate::GameWindow::frame`]) and follow its size. A minimized
    /// window sends no frames. `adapter` is the DXGI adapter of the window's monitor.
    pub fn start_window<F>(
        window: WindowId,
        adapter: Option<u32>,
        options: CaptureOptions,
        on_frame: F,
    ) -> Result<(Self, SessionInfo)>
    where
        F: FnMut(CaptureFrame) + Send + 'static,
    {
        let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(window.handle())? };
        Self::start_item(item, adapter, options, on_frame)
    }

    fn start_item<F>(
        item: GraphicsCaptureItem,
        adapter: Option<u32>,
        options: CaptureOptions,
        on_frame: F,
    ) -> Result<(Self, SessionInfo)>
    where
        F: FnMut(CaptureFrame) + Send + 'static,
    {
        if !GraphicsCaptureSession::IsSupported()? {
            return Err(Error::new(
                E_FAIL,
                "Windows Graphics Capture is not supported",
            ));
        }
        let (device, context) = create_device(adapter)?;
        let pixel_format = if options.hdr {
            DirectXPixelFormat::R16G16B16A16Float
        } else {
            DirectXPixelFormat::B8G8R8A8UIntNormalized
        };
        let winrt_device: IDirect3DDevice =
            unsafe { CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)? }
                .cast()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &winrt_device,
            pixel_format,
            2,
            item.Size()?,
        )?;
        let session = pool.CreateCaptureSession(&item)?;

        let info = SessionInfo {
            cursor_hidden: session.SetIsCursorCaptureEnabled(false).is_ok(),
            border_removed: request_borderless_access()
                && session.SetIsBorderRequired(false).is_ok(),
            min_update_interval: session
                .SetMinUpdateInterval(TimeSpan {
                    duration: options.interval.as_nanos() as i64 / 100,
                })
                .is_ok(),
        };

        let pool_size = item.Size()?;
        let regions = Arc::new(Mutex::new(Vec::new()));
        let state = Mutex::new(Reader {
            device,
            context,
            winrt_device,
            pixel_format,
            pool_size,
            staging: [Vec::new(), Vec::new()],
            current: 0,
            pending: None,
            last_accepted: None,
            options,
            regions: Arc::clone(&regions),
            on_frame,
        });
        let handler =
            TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |sender, _| {
                let pool = sender.ok()?;
                let frame = pool.TryGetNextFrame()?;
                let result = match state.lock() {
                    Ok(mut reader) => reader
                        .on_frame(&frame)
                        .and_then(|()| reader.follow_size(pool, &frame)),
                    Err(_) => Ok(()), // an earlier callback panicked; stay quiet
                };
                frame.Close()?;
                result
            });
        let token = pool.FrameArrived(&handler)?;
        session.StartCapture()?;
        Ok((
            Self {
                running: Some(Running {
                    pool,
                    session,
                    token,
                }),
                regions,
            },
            info,
        ))
    }

    /// Sets the regions read from each frame, in frame pixels. An empty list pauses
    /// readback while the session keeps running.
    pub fn set_regions(&self, regions: Vec<Region>) {
        if let Ok(mut current) = self.regions.lock() {
            *current = regions;
        }
    }

    pub fn stop(mut self) -> Result<()> {
        self.close()
    }

    fn close(&mut self) -> Result<()> {
        let Some(running) = self.running.take() else {
            return Ok(());
        };
        running.pool.RemoveFrameArrived(running.token)?;
        running.session.Close()?;
        running.pool.Close()
    }
}

impl Drop for Capturer {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// Crops copied into one staging set, waiting to be mapped.
struct Pending {
    set: usize,
    time: Duration,
    frame_width: u32,
    frame_height: u32,
    kind: PixelKind,
    crops: Vec<(usize, Region)>,
}

struct Staging {
    texture: ID3D11Texture2D,
    w: u32,
    h: u32,
    format: DXGI_FORMAT,
}

struct Reader<F> {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt_device: IDirect3DDevice,
    pixel_format: DirectXPixelFormat,
    pool_size: SizeInt32,
    /// Two sets of staging textures, one per crop slot: one being filled, one being read.
    staging: [Vec<Option<Staging>>; 2],
    current: usize,
    pending: Option<Pending>,
    last_accepted: Option<Instant>,
    options: CaptureOptions,
    regions: Arc<Mutex<Vec<Region>>>,
    on_frame: F,
}

// SAFETY: the reader lives behind a Mutex inside the frame handler, so the device
// context (not thread-safe) is never used from two threads at once.
unsafe impl<F: Send> Send for Reader<F> {}

impl<F: FnMut(CaptureFrame)> Reader<F> {
    /// A window that changes size needs a pool of the new size, or its frames are cut.
    /// The frame in hand has been read as it was.
    fn follow_size(
        &mut self,
        pool: &Direct3D11CaptureFramePool,
        frame: &Direct3D11CaptureFrame,
    ) -> Result<()> {
        let size = frame.ContentSize()?;
        if size.Width > 0
            && size.Height > 0
            && (size.Width != self.pool_size.Width || size.Height != self.pool_size.Height)
        {
            pool.Recreate(&self.winrt_device, self.pixel_format, 2, size)?;
            self.pool_size = size;
        }
        Ok(())
    }

    fn on_frame(&mut self, frame: &Direct3D11CaptureFrame) -> Result<()> {
        let now = Instant::now();
        if self
            .last_accepted
            .is_some_and(|t| now.duration_since(t) < self.options.interval)
        {
            return Ok(());
        }
        self.last_accepted = Some(now);

        let texture: ID3D11Texture2D = unsafe {
            frame
                .Surface()?
                .cast::<IDirect3DDxgiInterfaceAccess>()?
                .GetInterface()?
        };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        let kind = match desc.Format {
            DXGI_FORMAT_B8G8R8A8_UNORM => PixelKind::Bgra8,
            DXGI_FORMAT_R16G16B16A16_FLOAT => PixelKind::Rgba16Float,
            other => {
                return Err(Error::new(
                    E_FAIL,
                    format!("unexpected frame format {}", other.0),
                ));
            }
        };
        let content = frame.ContentSize()?;
        let width = (content.Width.max(1) as u32).min(desc.Width);
        let height = (content.Height.max(1) as u32).min(desc.Height);

        let requested = self.regions.lock().map(|r| r.clone()).unwrap_or_default();
        let crops: Vec<(usize, Region)> = requested
            .iter()
            .enumerate()
            .filter_map(|(i, r)| r.clamped(width, height).map(|r| (i, r)))
            .collect();

        // Step 1: copy this frame's regions into the current set.
        let set = self.current;
        for &(slot, region) in &crops {
            let staging = self.staging_texture(set, slot, desc.Format, region.w, region.h)?;
            let source = D3D11_BOX {
                left: region.x,
                top: region.y,
                front: 0,
                right: region.x + region.w,
                bottom: region.y + region.h,
                back: 1,
            };
            unsafe {
                self.context.CopySubresourceRegion(
                    &staging,
                    0,
                    0,
                    0,
                    0,
                    &texture,
                    0,
                    Some(&source),
                );
            }
        }
        let time = Duration::from_nanos(frame.SystemRelativeTime()?.duration.max(0) as u64 * 100);
        let copied = (!crops.is_empty()).then_some(Pending {
            set,
            time,
            frame_width: width,
            frame_height: height,
            kind,
            crops,
        });

        // Step 2: read the set copied one cycle ago.
        let previous = std::mem::replace(&mut self.pending, copied);
        if self.pending.is_some() {
            self.current = 1 - set;
        }
        if let Some(previous) = previous {
            let frame = self.map(&previous)?;
            (self.on_frame)(frame);
        }
        Ok(())
    }

    fn map(&mut self, pending: &Pending) -> Result<CaptureFrame> {
        let mut crops = Vec::with_capacity(pending.crops.len());
        for &(slot, region) in &pending.crops {
            let Some(Some(staging)) = self.staging[pending.set].get(slot) else {
                continue;
            };
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            unsafe {
                self.context
                    .Map(&staging.texture, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            }
            let row_pitch = mapped.RowPitch as usize;
            let bpp = pending.kind.bytes_per_pixel();
            let len = row_pitch * (region.h as usize - 1) + region.w as usize * bpp;
            // SAFETY: while mapped, the staging texture exposes `region.h` rows of
            // `RowPitch` bytes, the last of which holds at least `region.w` pixels.
            let data = unsafe { std::slice::from_raw_parts(mapped.pData as *const u8, len) };
            let converted = pixels::convert(
                data,
                row_pitch,
                region.w as usize,
                region.h as usize,
                pending.kind,
                self.options.sdr_white_nits,
            );
            unsafe { self.context.Unmap(&staging.texture, 0) };
            if let Some((rgb, stats)) = converted {
                crops.push((slot, Crop { region, rgb, stats }));
            }
        }
        Ok(CaptureFrame {
            time: pending.time,
            frame_width: pending.frame_width,
            frame_height: pending.frame_height,
            crops,
        })
    }

    fn staging_texture(
        &mut self,
        set: usize,
        slot: usize,
        format: DXGI_FORMAT,
        w: u32,
        h: u32,
    ) -> Result<ID3D11Texture2D> {
        let slots = &mut self.staging[set];
        if slots.len() <= slot {
            slots.resize_with(slot + 1, || None);
        }
        if let Some(s) = &slots[slot]
            && s.w == w
            && s.h == h
            && s.format == format
        {
            return Ok(s.texture.clone());
        }
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut texture = None;
        unsafe {
            self.device
                .CreateTexture2D(&desc, None, Some(&mut texture))?
        };
        let texture = texture.ok_or_else(|| Error::new(E_FAIL, "no staging texture"))?;
        slots[slot] = Some(Staging {
            texture: texture.clone(),
            w,
            h,
            format,
        });
        Ok(texture)
    }
}

/// A D3D11 device on the adapter driving the monitor (the default one when unknown),
/// so frames do not cross adapters on hybrid-GPU laptops.
fn create_device(adapter: Option<u32>) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let dxgi_adapter: Option<IDXGIAdapter> = match adapter {
        Some(index) => {
            let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
            unsafe { factory.EnumAdapters1(index) }
                .ok()
                .and_then(|a| a.cast().ok())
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
    let device = device.ok_or_else(|| Error::new(E_FAIL, "no D3D11 device"))?;
    let context = context.ok_or_else(|| Error::new(E_FAIL, "no D3D11 context"))?;
    Ok((device, context))
}

/// Asks Windows for borderless capture, with a timeout in case it shows a prompt.
/// True when allowed.
fn request_borderless_access() -> bool {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let status =
            GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless)
                .and_then(|operation| operation.join());
        let _ = sender.send(status);
    });
    // AppCapabilityAccessStatus::Allowed is 4.
    matches!(
        receiver.recv_timeout(Duration::from_secs(5)),
        Ok(Ok(status)) if status.0 == 4
    )
}
