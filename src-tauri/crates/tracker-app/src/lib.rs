//! Orchestration: Sleep/Watch/Burst loop, layer wiring, reminder scheduling.

use std::path::Path;

pub use tracker_storage::{CatalogSync, Storage};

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
