//! Process-level measurements: CPU time, memory, high-resolution clock.

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

/// Makes monitor and window rectangles report physical pixels.
pub fn enable_per_monitor_dpi() {
    // Failure only means the awareness was already set (e.g. by a manifest).
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Total user + kernel CPU time of this process, in 100 ns units.
pub fn process_cpu_time() -> u64 {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    let ok = unsafe {
        GetProcessTimes(GetCurrentProcess(), &mut creation, &mut exit, &mut kernel, &mut user)
    };
    if ok.is_err() {
        return 0;
    }
    filetime_to_u64(kernel) + filetime_to_u64(user)
}

fn filetime_to_u64(time: FILETIME) -> u64 {
    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Memory {
    pub working_set_mb: f64,
    pub private_mb: f64,
}

pub fn process_memory() -> Memory {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    let ok = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        )
    };
    if ok.is_err() {
        return Memory::default();
    }
    const MB: f64 = 1024.0 * 1024.0;
    Memory {
        working_set_mb: counters.WorkingSetSize as f64 / MB,
        private_mb: counters.PrivateUsage as f64 / MB,
    }
}

/// Current QPC time in 100 ns units, the same clock as
/// `Direct3D11CaptureFrame::SystemRelativeTime`.
pub fn qpc_now_100ns() -> i64 {
    let mut counter = 0i64;
    let mut frequency = 0i64;
    unsafe {
        let _ = QueryPerformanceCounter(&mut counter);
        let _ = QueryPerformanceFrequency(&mut frequency);
    }
    if frequency == 0 {
        return 0;
    }
    ((counter as i128 * 10_000_000) / frequency as i128) as i64
}

pub fn logical_cores() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// Returns (p50, p95, max) of the samples; zeros when empty.
pub fn percentiles(samples: &[f64]) -> (f64, f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let pick = |q: f64| sorted[((sorted.len() - 1) as f64 * q).round() as usize];
    (pick(0.50), pick(0.95), sorted[sorted.len() - 1])
}
