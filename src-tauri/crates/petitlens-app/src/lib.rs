//! Orchestration: Sleep/Watch/Burst loop, layer wiring, reminder scheduling.

use std::path::Path;

pub mod assets;
pub mod live;
pub mod report;
pub mod toast_reader;
pub mod views;

pub use petitlens_storage::{CatalogSync, DEFAULT_ACCOUNT, FishingFilter, Storage};

/// Opens the database and makes sure `items` holds the bundled catalog.
pub fn open_storage(
    db_path: &Path,
    catalog_path: &Path,
) -> Result<(Storage, CatalogSync), Box<dyn std::error::Error>> {
    let mut storage = Storage::open(db_path)?;
    let catalog = std::fs::read_to_string(catalog_path)
        .map_err(|e| format!("reading {}: {e}", catalog_path.display()))?;
    let sync = storage.sync_catalog(&catalog)?;
    Ok((storage, sync))
}

/// How far local time is ahead of UTC right now, in seconds (25200 for UTC+7),
/// daylight saving included. 0 when Windows cannot tell.
pub fn local_utc_offset_secs() -> i32 {
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut tz = TIME_ZONE_INFORMATION::default();
    // 1 = standard time, 2 = daylight time, 0 = no daylight rule; u32::MAX = failure.
    let id = unsafe { GetTimeZoneInformation(&mut tz) };
    let extra = match id {
        1 => tz.StandardBias,
        2 => tz.DaylightBias,
        0 => 0,
        _ => return 0,
    };
    -(tz.Bias + extra) * 60
}

/// Milliseconds since the Unix epoch, UTC.
pub fn unix_ms_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
