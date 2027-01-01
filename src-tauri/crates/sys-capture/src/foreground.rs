//! Finds the game window and tracks its state: minimized or not, in front or not, and
//! where its client area sits inside the captured window frame.
//!
//! Opening a process to read its image name is the costly part, so it happens only
//! when the foreground window changes, or, while the game window is not known yet,
//! in a scan of the top-level windows at most every [`SCAN_INTERVAL`]. Once found,
//! the window is kept until it closes.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{ClientToScreen, MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClientRect, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindow, IsWindowVisible,
};
use windows::core::{BOOL, PWSTR};

use crate::geometry::ScreenRect;
use crate::monitor::MonitorId;

/// Shortest time between two scans of all top-level windows while the game is not found.
const SCAN_INTERVAL: Duration = Duration::from_secs(3);

/// Opaque window handle, for [`crate::Capturer::start_window`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub(crate) isize);

impl WindowId {
    pub(crate) fn handle(self) -> HWND {
        HWND(self.0 as *mut _)
    }
}

/// The game window as last polled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameWindow {
    pub id: WindowId,
    /// Visible window bounds in screen coordinates: what a window capture shows.
    /// Equal to `client` for a borderless window.
    pub frame: ScreenRect,
    /// Client area in screen coordinates (physical pixels).
    pub client: ScreenRect,
    /// The monitor holding most of the window.
    pub monitor: MonitorId,
    pub foreground: bool,
    /// A minimized window is not drawn, so a capture gets no frames from it.
    pub minimized: bool,
}

pub struct ForegroundTracker {
    exe_name: String,
    window: Option<(HWND, u32)>,
    /// Last foreground window and owning process, and whether it was the game.
    last_foreground: Option<(isize, u32, bool)>,
    last_scan: Option<Instant>,
    lookups: u64,
}

impl ForegroundTracker {
    /// Tracks the process whose executable file name is `exe_name` (case-insensitive),
    /// such as `PetitPlanet.exe`.
    pub fn new(exe_name: &str) -> Self {
        Self {
            exe_name: exe_name.to_lowercase(),
            window: None,
            last_foreground: None,
            last_scan: None,
            lookups: 0,
        }
    }

    /// The game window, wherever it is; `None` while no game window exists.
    pub fn poll(&mut self) -> Option<GameWindow> {
        let foreground = unsafe { GetForegroundWindow() };
        if let Some((hwnd, pid)) = self.window
            && !(unsafe { IsWindow(Some(hwnd)) }.as_bool() && window_pid(hwnd) == pid)
        {
            self.window = None;
        }
        if self.window.is_none() && !foreground.is_invalid() {
            let pid = window_pid(foreground);
            let key = (foreground.0 as isize, pid);
            let is_game = match self.last_foreground {
                Some((h, p, is_game)) if (h, p) == key => is_game,
                _ => {
                    let is_game = self.is_game_process(pid);
                    self.last_foreground = Some((key.0, key.1, is_game));
                    is_game
                }
            };
            if is_game {
                self.window = Some((foreground, pid));
            }
        }
        if self.window.is_none() && self.last_scan.is_none_or(|t| t.elapsed() >= SCAN_INTERVAL) {
            self.last_scan = Some(Instant::now());
            self.window = self.scan();
        }
        let (hwnd, _) = self.window?;
        let minimized = unsafe { IsIconic(hwnd) }.as_bool();
        Some(GameWindow {
            id: WindowId(hwnd.0 as isize),
            frame: frame_rect(hwnd)?,
            client: client_rect_on_screen(hwnd)?,
            monitor: MonitorId::from_handle(unsafe {
                MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST)
            }),
            foreground: hwnd == foreground,
            minimized,
        })
    }

    /// How many times a process name was looked up, for measuring the check's cost.
    pub fn lookups(&self) -> u64 {
        self.lookups
    }

    fn is_game_process(&mut self, pid: u32) -> bool {
        self.lookups += 1;
        process_path(pid).is_some_and(|path| file_name(&path).to_lowercase() == self.exe_name)
    }

    /// The first visible top-level window owned by the game process.
    fn scan(&mut self) -> Option<(HWND, u32)> {
        let mut windows: Vec<HWND> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(collect_window), LPARAM((&raw mut windows) as isize));
        }
        let mut checked: Vec<u32> = Vec::new();
        for hwnd in windows {
            let pid = window_pid(hwnd);
            if checked.contains(&pid) {
                continue;
            }
            checked.push(pid);
            if self.is_game_process(pid) {
                return Some((hwnd, pid));
            }
        }
        None
    }
}

unsafe extern "system" fn collect_window(hwnd: HWND, data: LPARAM) -> BOOL {
    // SAFETY: `data` is the address of the Vec passed by `scan`, alive for the call.
    let windows = unsafe { &mut *(data.0 as *mut Vec<HWND>) };
    if unsafe { IsWindowVisible(hwnd) }.as_bool() {
        windows.push(hwnd);
    }
    BOOL::from(true)
}

fn window_pid(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn process_path(pid: u32) -> Option<String> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = [0u16; 1024];
    let mut size = buffer.len() as u32;
    let result = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        )
    };
    unsafe {
        let _ = CloseHandle(handle);
    }
    result.ok()?;
    Some(String::from_utf16_lossy(&buffer[..size as usize]))
}

/// The bounds a window capture shows: DWM's extended frame bounds, which leave out the
/// invisible resize border that `GetWindowRect` includes on Windows 10 and 11.
fn frame_rect(hwnd: HWND) -> Option<ScreenRect> {
    let mut rect = RECT::default();
    let dwm = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut rect).cast(),
            size_of::<RECT>() as u32,
        )
    };
    if dwm.is_err() {
        unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
    }
    Some(crate::monitor::screen_rect(rect))
}

fn client_rect_on_screen(hwnd: HWND) -> Option<ScreenRect> {
    let mut client = RECT::default();
    unsafe { GetClientRect(hwnd, &mut client) }.ok()?;
    let mut origin = POINT { x: 0, y: 0 };
    if !unsafe { ClientToScreen(hwnd, &mut origin) }.as_bool() {
        return None;
    }
    Some(ScreenRect {
        left: origin.x,
        top: origin.y,
        right: origin.x + client.right,
        bottom: origin.y + client.bottom,
    })
}

#[cfg(test)]
mod tests {
    use super::{ForegroundTracker, file_name};

    #[test]
    fn file_name_takes_the_last_component() {
        assert_eq!(
            file_name(r"C:\Games\Petit Planet\PetitPlanet.exe"),
            "PetitPlanet.exe"
        );
        assert_eq!(file_name("PetitPlanet.exe"), "PetitPlanet.exe");
    }

    #[test]
    fn scans_only_now_and_then_while_the_game_is_missing() {
        let mut tracker = ForegroundTracker::new("no-such-game.exe");
        assert_eq!(tracker.poll(), None);
        let after_first = tracker.lookups();
        assert_eq!(tracker.poll(), None);
        // The second poll reuses the cached foreground answer and skips the scan.
        assert_eq!(tracker.lookups(), after_first);
    }
}
