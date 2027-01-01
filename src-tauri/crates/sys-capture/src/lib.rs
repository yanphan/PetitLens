//! System layer: per-monitor screen capture of small regions.
//!
//! - [`monitor`]: monitor enumeration with adapter and HDR state.
//! - [`foreground`]: finds the game window and tracks whether it is minimized or in
//!   front and where its client area is, looking process names up only when needed.
//! - [`geometry`]: pixel regions and the game area inside a monitor frame.
//! - [`capture`]: a Windows Graphics Capture session, of the game window or of a
//!   monitor, that copies only the requested regions on the GPU and reads them back one cycle later.
//! - [`pixels`]: conversion of mapped pixels (BGRA8 or scRGB half floats) to 8-bit RGB.
//!
//! This crate knows nothing about the game's UI layout: callers pass the regions to read.

pub mod capture;
pub mod foreground;
pub mod geometry;
pub mod monitor;
pub mod pixels;

pub use capture::{CaptureFrame, CaptureOptions, Capturer, Crop, SessionInfo};
pub use foreground::{ForegroundTracker, GameWindow, WindowId};
pub use geometry::{GameArea, Region, ScreenRect, game_area};
pub use monitor::{Monitor, MonitorId, enable_per_monitor_dpi};
pub use windows::core::Error;
pub use windows::core::Result;
