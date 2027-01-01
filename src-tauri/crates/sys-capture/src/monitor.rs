//! Monitor enumeration with DXGI adapter and HDR information.

use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Dxgi::Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput6};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::core::{BOOL, Interface, Result};

use crate::geometry::ScreenRect;

/// `MONITORINFOF_PRIMARY` from WinUser.h.
const MONITORINFOF_PRIMARY: u32 = 1;

/// Opaque monitor handle, comparable with [`crate::GameWindow::monitor`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MonitorId(pub(crate) isize);

impl MonitorId {
    pub(crate) fn from_handle(handle: HMONITOR) -> Self {
        Self(handle.0 as isize)
    }

    pub(crate) fn handle(self) -> HMONITOR {
        HMONITOR(self.0 as *mut _)
    }
}

#[derive(Clone, Debug)]
pub struct Monitor {
    pub id: MonitorId,
    /// GDI device name, such as `\\.\DISPLAY1`.
    pub device: String,
    /// Bounds in screen coordinates (physical pixels with per-monitor DPI awareness).
    pub rect: ScreenRect,
    pub primary: bool,
    /// Index of the DXGI adapter driving this monitor, when DXGI reports it.
    pub adapter_index: Option<u32>,
    pub adapter_name: Option<String>,
    /// Whether the desktop runs in HDR (BT.2100 PQ) on this monitor, when known.
    pub hdr: Option<bool>,
}

/// Makes screen coordinates physical pixels on every monitor. Call once at start-up,
/// before any window is created; it fails harmlessly when a manifest already set it.
pub fn enable_per_monitor_dpi() {
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// All monitors attached to the desktop, in enumeration order.
pub fn list() -> Result<Vec<Monitor>> {
    let mut handles: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM((&raw mut handles) as isize),
        );
    }
    let outputs = dxgi_outputs()?;
    let mut monitors = Vec::with_capacity(handles.len());
    for handle in handles {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let ok = unsafe { GetMonitorInfoW(handle, (&raw mut info).cast::<MONITORINFO>()) };
        if !ok.as_bool() {
            continue;
        }
        let output = outputs.iter().find(|o| o.monitor == handle);
        let r = info.monitorInfo.rcMonitor;
        monitors.push(Monitor {
            id: MonitorId::from_handle(handle),
            device: wide_to_string(&info.szDevice),
            rect: screen_rect(r),
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            adapter_index: output.map(|o| o.adapter_index),
            adapter_name: output.map(|o| o.adapter_name.clone()),
            hdr: output.map(|o| o.hdr),
        });
    }
    Ok(monitors)
}

pub(crate) fn screen_rect(r: RECT) -> ScreenRect {
    ScreenRect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

unsafe extern "system" fn collect_monitor(
    handle: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    // SAFETY: `data` is the address of the Vec passed by `list`, alive for the whole call.
    let handles = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
    handles.push(handle);
    BOOL::from(true)
}

struct OutputInfo {
    monitor: HMONITOR,
    adapter_index: u32,
    adapter_name: String,
    hdr: bool,
}

fn dxgi_outputs() -> Result<Vec<OutputInfo>> {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
    let mut result = Vec::new();
    let mut adapter_index = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(adapter_index) } {
        let adapter_name = unsafe { adapter.GetDesc1() }
            .map(|d| wide_to_string(&d.Description))
            .unwrap_or_default();
        let mut output_index = 0;
        while let Ok(output) = unsafe { adapter.EnumOutputs(output_index) } {
            if let Ok(desc) = output
                .cast::<IDXGIOutput6>()
                .and_then(|o| unsafe { o.GetDesc1() })
            {
                result.push(OutputInfo {
                    monitor: desc.Monitor,
                    adapter_index,
                    adapter_name: adapter_name.clone(),
                    hdr: desc.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020,
                });
            }
            output_index += 1;
        }
        adapter_index += 1;
    }
    Ok(result)
}

pub(crate) fn wide_to_string(wide: &[u16]) -> String {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}
