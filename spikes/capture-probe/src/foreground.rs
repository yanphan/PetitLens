//! Prints the process behind the foreground window, to find the game's executable
//! name and to measure what the per-cycle foreground check costs.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetForegroundWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
};
use windows::core::{PWSTR, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foreground {
    pub exe_path: String,
    pub title: String,
    pub covers_monitor: bool,
    /// Client area in screen coordinates (physical pixels).
    pub client: Option<RECT>,
}

impl Foreground {
    pub fn exe_name(&self) -> &str {
        self.exe_path.rsplit('\\').next().unwrap_or(&self.exe_path)
    }
}

pub fn watch(seconds: u64) -> Result<()> {
    println!("Watching the foreground window for {seconds} s. Switch to the game now.");
    println!("time    exe                              covers_monitor  title");
    let start = Instant::now();
    let mut last: Option<Foreground> = None;
    let mut check_times_us: Vec<f64> = Vec::new();
    while start.elapsed() < Duration::from_secs(seconds) {
        let t0 = Instant::now();
        let current = current();
        check_times_us.push(t0.elapsed().as_secs_f64() * 1e6);
        if current != last {
            match &current {
                Some(fg) => println!(
                    "{:>5.1}s  {:<32} {:<15} {}",
                    start.elapsed().as_secs_f64(),
                    fg.exe_name(),
                    if fg.covers_monitor { "yes" } else { "no" },
                    fg.title
                ),
                None => println!("{:>5.1}s  (no foreground window)", start.elapsed().as_secs_f64()),
            }
            last = current;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let (p50, p95, max) = crate::sysinfo::percentiles(&check_times_us);
    println!();
    println!(
        "Foreground check cost over {} calls: p50 {p50:.1} us, p95 {p95:.1} us, max {max:.1} us",
        check_times_us.len()
    );
    Ok(())
}

pub fn current() -> Option<Foreground> {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_invalid() {
        return None;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    Some(Foreground {
        exe_path: process_path(pid).unwrap_or_else(|| format!("pid {pid}")),
        title: window_title(hwnd),
        covers_monitor: covers_monitor(hwnd),
        client: client_rect_on_screen(hwnd),
    })
}

fn process_path(pid: u32) -> Option<String> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = [0u16; 1024];
    let mut size = buffer.len() as u32;
    let result = unsafe {
        QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size)
    };
    unsafe {
        let _ = CloseHandle(handle);
    }
    result.ok()?;
    Some(String::from_utf16_lossy(&buffer[..size as usize]))
}

fn window_title(hwnd: HWND) -> String {
    let mut buffer = [0u16; 256];
    let length = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..length.max(0) as usize])
}

/// True when the window rectangle covers its whole monitor (fullscreen or borderless).
fn covers_monitor(hwnd: HWND) -> bool {
    let mut window = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut window) }.is_err() {
        return false;
    }
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return false;
    }
    let m = info.rcMonitor;
    window.left <= m.left && window.top <= m.top && window.right >= m.right && window.bottom >= m.bottom
}

fn client_rect_on_screen(hwnd: HWND) -> Option<RECT> {
    let mut client = RECT::default();
    unsafe { GetClientRect(hwnd, &mut client) }.ok()?;
    let mut origin = POINT { x: 0, y: 0 };
    if !unsafe { ClientToScreen(hwnd, &mut origin) }.as_bool() {
        return None;
    }
    Some(RECT {
        left: origin.x,
        top: origin.y,
        right: origin.x + client.right,
        bottom: origin.y + client.bottom,
    })
}
