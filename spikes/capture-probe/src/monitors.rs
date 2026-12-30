//! Monitor enumeration with DXGI adapter and HDR information.

use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Dxgi::Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput6};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::core::{BOOL, Interface, Result};

/// `MONITORINFOF_PRIMARY` from WinUser.h.
const MONITORINFOF_PRIMARY: u32 = 1;

#[derive(Clone, Debug)]
pub struct Monitor {
    pub index: usize,
    pub handle: HMONITOR,
    pub device: String,
    pub rect: RECT,
    pub primary: bool,
    pub adapter_index: Option<u32>,
    pub adapter_name: Option<String>,
    pub hdr: Option<bool>,
    pub bits_per_color: Option<u32>,
    pub max_luminance_nits: Option<f32>,
}

impl Monitor {
    pub fn width(&self) -> i32 {
        self.rect.right - self.rect.left
    }

    pub fn height(&self) -> i32 {
        self.rect.bottom - self.rect.top
    }

    pub fn describe(&self) -> String {
        format!(
            "#{} {} {}x{} at ({},{}){} | adapter: {} | HDR: {} | {} bpc | max {} nits",
            self.index,
            self.device,
            self.width(),
            self.height(),
            self.rect.left,
            self.rect.top,
            if self.primary { " [primary]" } else { "" },
            match (&self.adapter_index, &self.adapter_name) {
                (Some(i), Some(name)) => format!("#{i} {name}"),
                _ => "unknown".to_owned(),
            },
            match self.hdr {
                Some(true) => "on",
                Some(false) => "off",
                None => "unknown",
            },
            self.bits_per_color.map_or("?".to_owned(), |b| b.to_string()),
            self.max_luminance_nits.map_or("?".to_owned(), |n| format!("{n:.0}")),
        )
    }
}

pub fn print_monitors() -> Result<()> {
    let monitors = list()?;
    if monitors.is_empty() {
        println!("No monitors found.");
    }
    for monitor in &monitors {
        println!("{}", monitor.describe());
    }
    println!();
    for (index, name) in adapters()? {
        println!("adapter #{index}: {name}");
    }
    Ok(())
}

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
    for (index, handle) in handles.into_iter().enumerate() {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let ok = unsafe { GetMonitorInfoW(handle, (&raw mut info).cast::<MONITORINFO>()) };
        if !ok.as_bool() {
            continue;
        }
        let output = outputs.iter().find(|o| o.monitor == handle);
        monitors.push(Monitor {
            index,
            handle,
            device: wide_to_string(&info.szDevice),
            rect: info.monitorInfo.rcMonitor,
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            adapter_index: output.map(|o| o.adapter_index),
            adapter_name: output.map(|o| o.adapter_name.clone()),
            hdr: output.map(|o| o.hdr),
            bits_per_color: output.map(|o| o.bits_per_color),
            max_luminance_nits: output.map(|o| o.max_luminance),
        });
    }
    Ok(monitors)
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
    bits_per_color: u32,
    max_luminance: f32,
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
            if let Ok(desc) = output.cast::<IDXGIOutput6>().and_then(|o| unsafe { o.GetDesc1() }) {
                result.push(OutputInfo {
                    monitor: desc.Monitor,
                    adapter_index,
                    adapter_name: adapter_name.clone(),
                    hdr: desc.ColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020,
                    bits_per_color: desc.BitsPerColor,
                    max_luminance: desc.MaxLuminance,
                });
            }
            output_index += 1;
        }
        adapter_index += 1;
    }
    Ok(result)
}

/// All DXGI adapters, in the order `--adapter N` refers to them.
pub fn adapters() -> Result<Vec<(u32, String)>> {
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
    let mut result = Vec::new();
    let mut index = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(index) } {
        let name = unsafe { adapter.GetDesc1() }
            .map(|d| wide_to_string(&d.Description))
            .unwrap_or_default();
        result.push((index, name));
        index += 1;
    }
    Ok(result)
}

pub fn wide_to_string(wide: &[u16]) -> String {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}
