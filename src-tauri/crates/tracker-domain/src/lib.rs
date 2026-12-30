//! Lõi nghiệp vụ thuần Rust, không phụ thuộc crate hệ thống.

/// Hệ quy chiếu chuẩn mà mọi ROI được quy đổi về.
pub const REFERENCE_WIDTH: u32 = 1280;
pub const REFERENCE_HEIGHT: u32 = 720;

/// Giờ bắt đầu một ngày chơi (06:00).
pub const DAY_START_HOUR: u32 = 6;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_frame_is_16_by_9() {
        assert_eq!(REFERENCE_WIDTH * 9, REFERENCE_HEIGHT * 16);
    }
}
