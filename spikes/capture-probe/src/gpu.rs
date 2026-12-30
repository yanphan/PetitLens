//! Shared WGC and D3D11 plumbing: device creation, capture session setup and
//! GPU-to-CPU readback of small regions.

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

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

use crate::monitors::{Monitor, wide_to_string};
use crate::pixels::{self, PixelKind, RegionStats};

/// Toast stack ROI in the 1280x720 reference frame, measured on the Vietnamese client.
/// Line 1 (and single toasts) sits at y 406-422, line 2 at y 457-473; text starts at x 77
/// with the item icon to its left. The height leaves room for a third line. MaaPetit's
/// ROI (64, 326, 450, 128) ends at y 454 and misses line 2.
pub const TOAST_ROI_REF: (u32, u32, u32, u32) = (16, 385, 400, 150);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Region {
    pub fn clamped(self, width: u32, height: u32) -> Region {
        let x = self.x.min(width.saturating_sub(1));
        let y = self.y.min(height.saturating_sub(1));
        Region {
            x,
            y,
            w: self.w.min(width - x).max(1),
            h: self.h.min(height - y).max(1),
        }
    }
}

/// Scales a ROI given in the 1280x720 reference frame into `game`, a rectangle
/// inside the frame (the whole frame for borderless, the client area for windowed mode).
pub fn toast_roi(reference: (u32, u32, u32, u32), game: Region, frame_width: u32, frame_height: u32) -> Region {
    // The game scales its UI uniformly by the client width, anchored at the top edge,
    // so one factor serves both axes (a windowed client is not 16:9).
    let (x, y, w, h) = reference;
    let sx = |v: u32| v * game.w / 1280;
    let sy = sx;
    Region {
        x: game.x + sx(x),
        y: game.y + sy(y),
        w: sx(w),
        h: sy(h),
    }
    .clamped(frame_width, frame_height)
}

pub fn create_device(adapter: Option<u32>) -> Result<(ID3D11Device, ID3D11DeviceContext, String)> {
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

/// Outcome of each optional session setting, as text for reports.
#[derive(Clone, Debug)]
pub struct SessionFlags {
    pub cursor_hidden: String,
    pub border_access: String,
    pub border_removed: String,
    pub min_update: String,
}

pub struct SessionOptions {
    pub hdr: bool,
    pub interval_ms: u64,
    pub min_update: bool,
    pub remove_border: bool,
}

/// A running per-monitor capture. Frames are delivered to the handler on a
/// WinRT thread-pool thread.
pub struct CaptureSession {
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    token: i64,
}

impl CaptureSession {
    pub fn start<F>(
        monitor: &Monitor,
        device: &ID3D11Device,
        options: &SessionOptions,
        on_frame: F,
    ) -> Result<(Self, SessionFlags)>
    where
        F: Fn(&Direct3D11CaptureFrame) + Send + Sync + 'static,
    {
        if !GraphicsCaptureSession::IsSupported()? {
            return Err(Error::new(E_FAIL, "Windows Graphics Capture is not supported"));
        }
        let pixel_format = if options.hdr {
            DirectXPixelFormat::R16G16B16A16Float
        } else {
            DirectXPixelFormat::B8G8R8A8UIntNormalized
        };
        let winrt_device: IDirect3DDevice =
            unsafe { CreateDirect3D11DeviceFromDXGIDevice(&device.cast::<IDXGIDevice>()?)? }.cast()?;
        let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForMonitor(monitor.handle)? };
        let pool =
            Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt_device, pixel_format, 2, item.Size()?)?;
        let session = pool.CreateCaptureSession(&item)?;

        let flags = SessionFlags {
            cursor_hidden: outcome_text(&session.SetIsCursorCaptureEnabled(false)),
            border_access: if options.remove_border {
                request_borderless_access()
            } else {
                "skipped".to_owned()
            },
            border_removed: if options.remove_border {
                outcome_text(&session.SetIsBorderRequired(false))
            } else {
                "skipped".to_owned()
            },
            min_update: if options.min_update {
                outcome_text(&session.SetMinUpdateInterval(TimeSpan {
                    duration: (options.interval_ms as i64) * 10_000,
                }))
            } else {
                "skipped".to_owned()
            },
        };

        let handler = TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |sender, _| {
            let pool = sender.ok()?;
            let frame = pool.TryGetNextFrame()?;
            on_frame(&frame);
            frame.Close()
        });
        let token = pool.FrameArrived(&handler)?;
        session.StartCapture()?;
        Ok((Self { pool, session, token }, flags))
    }

    pub fn stop(self) -> Result<()> {
        self.pool.RemoveFrameArrived(self.token)?;
        self.session.Close()?;
        self.pool.Close()
    }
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

fn outcome_text(result: &Result<()>) -> String {
    match result {
        Ok(()) => "ok".to_owned(),
        Err(error) => format!("unsupported ({:?})", error.code()),
    }
}

/// The frame's D3D11 texture plus its usable size and pixel layout.
pub struct FrameTexture {
    pub texture: ID3D11Texture2D,
    pub format: DXGI_FORMAT,
    pub kind: PixelKind,
    pub width: u32,
    pub height: u32,
}

impl FrameTexture {
    pub fn from_frame(frame: &Direct3D11CaptureFrame) -> Result<Self> {
        let texture: ID3D11Texture2D =
            unsafe { frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        let content = frame.ContentSize()?;
        let kind = match desc.Format {
            DXGI_FORMAT_B8G8R8A8_UNORM => PixelKind::Bgra8,
            DXGI_FORMAT_R16G16B16A16_FLOAT => PixelKind::Rgba16Float,
            other => return Err(Error::new(E_FAIL, format!("unexpected frame format {}", other.0))),
        };
        Ok(Self {
            texture,
            format: desc.Format,
            kind,
            width: (content.Width.max(1) as u32).min(desc.Width),
            height: (content.Height.max(1) as u32).min(desc.Height),
        })
    }
}

/// Copies regions of captured frames into CPU-readable staging textures.
pub struct Readback {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    staging: HashMap<&'static str, (ID3D11Texture2D, u32, u32, DXGI_FORMAT)>,
}

// SAFETY: the owner keeps Readback behind a Mutex, so the immediate context is
// never used from two threads at once.
unsafe impl Send for Readback {}

impl Readback {
    pub fn new(device: ID3D11Device, context: ID3D11DeviceContext) -> Self {
        Self {
            device,
            context,
            staging: HashMap::new(),
        }
    }

    /// Reads `region` of `frame` into 8-bit RGB. `slot` names a reusable staging texture.
    pub fn read(
        &mut self,
        frame: &FrameTexture,
        region: Region,
        slot: &'static str,
    ) -> Result<(Vec<u8>, RegionStats)> {
        let staging = self.staging_texture(slot, frame.format, region.w, region.h)?;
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
                .CopySubresourceRegion(&staging, 0, 0, 0, 0, &frame.texture, 0, Some(&source_box));
            self.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        }
        // SAFETY: the staging texture holds `region.h` rows of `RowPitch` bytes while mapped.
        let result = unsafe {
            pixels::convert(
                mapped.pData as *const u8,
                mapped.RowPitch as usize,
                region.w as usize,
                region.h as usize,
                frame.kind,
            )
        };
        unsafe { self.context.Unmap(&staging, 0) };
        Ok(result)
    }

    pub fn release(&mut self, slot: &'static str) {
        self.staging.remove(slot);
    }

    fn staging_texture(
        &mut self,
        slot: &'static str,
        format: DXGI_FORMAT,
        width: u32,
        height: u32,
    ) -> Result<ID3D11Texture2D> {
        if let Some((texture, w, h, f)) = self.staging.get(slot)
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
}
