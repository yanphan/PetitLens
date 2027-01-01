//! Pure Rust domain core. Must not depend on system crates.

pub mod catalog;
pub mod fishing;
pub mod pricing;
pub mod session;
pub mod time;
pub mod toast;
pub mod uid;

/// Reference frame that every ROI is normalized to.
pub const REFERENCE_WIDTH: u32 = 1280;
pub const REFERENCE_HEIGHT: u32 = 720;

/// Hour at which a game day starts (06:00).
pub const DAY_START_HOUR: u32 = 6;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_frame_is_16_by_9() {
        assert_eq!(REFERENCE_WIDTH * 9, REFERENCE_HEIGHT * 16);
    }
}
