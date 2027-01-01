//! Converts mapped capture pixels to 8-bit RGB.
//!
//! SDR frames arrive as BGRA8 and only need reordering. HDR frames arrive as scRGB half
//! floats (linear, 1.0 = 80 nits); they are scaled so the desktop's SDR white maps to 1.0,
//! highlights above a knee are compressed instead of clipped, and the result is
//! sRGB-encoded. The HDR path is not verified on an HDR display yet (plan risk R9).

/// Pixel layout of a captured frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelKind {
    Bgra8,
    Rgba16Float,
}

impl PixelKind {
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            PixelKind::Bgra8 => 4,
            PixelKind::Rgba16Float => 8,
        }
    }
}

/// Brightness summary of a converted region, on the 0..1 scale of the output.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CropStats {
    pub mean_luma: f32,
    pub max_luma: f32,
}

impl CropStats {
    /// True for a region that is black or nearly so (a loading screen, a minimized game).
    pub fn is_black(&self) -> bool {
        self.max_luma < 0.02
    }
}

/// scRGB 1.0 in nits.
const SCRGB_UNIT_NITS: f32 = 80.0;
/// Above this share of SDR white, HDR highlights are compressed towards 1.0.
const KNEE: f32 = 0.8;

/// Converts `height` rows of `width` pixels from `data`, whose rows start `row_pitch`
/// bytes apart. `sdr_white_nits` is the desktop SDR white level; it only matters for HDR.
///
/// Returns `None` when `data` is too short for the given size.
pub fn convert(
    data: &[u8],
    row_pitch: usize,
    width: usize,
    height: usize,
    kind: PixelKind,
    sdr_white_nits: f32,
) -> Option<(Vec<u8>, CropStats)> {
    let bpp = kind.bytes_per_pixel();
    let row_bytes = width * bpp;
    if height > 0 && (row_pitch < row_bytes || data.len() < row_pitch * (height - 1) + row_bytes) {
        return None;
    }
    let scale = SCRGB_UNIT_NITS / sdr_white_nits.max(1.0);
    let mut rgb = Vec::with_capacity(width * height * 3);
    let mut sum = 0f64;
    let mut max = 0f32;
    for y in 0..height {
        let row = &data[y * row_pitch..y * row_pitch + row_bytes];
        for px in row.chunks_exact(bpp) {
            let out = match kind {
                PixelKind::Bgra8 => [px[2], px[1], px[0]],
                PixelKind::Rgba16Float => {
                    let channel = |i: usize| {
                        let linear = f16_to_f32(u16::from_le_bytes([px[i], px[i + 1]]));
                        encode_srgb(tone_map(linear.max(0.0) * scale))
                    };
                    [channel(0), channel(2), channel(4)]
                }
            };
            let luma = (0.2126 * f32::from(out[0])
                + 0.7152 * f32::from(out[1])
                + 0.0722 * f32::from(out[2]))
                / 255.0;
            sum += f64::from(luma);
            max = max.max(luma);
            rgb.extend_from_slice(&out);
        }
    }
    let count = (width * height).max(1);
    let stats = CropStats {
        mean_luma: (sum / count as f64) as f32,
        max_luma: max,
    };
    Some((rgb, stats))
}

/// Linear up to the knee, then an exponential shoulder that approaches 1.0. Keeps SDR
/// content (at most 1.0) almost unchanged and stops bright HDR text from clipping into
/// a flat block, which would merge glyphs for OCR.
pub fn tone_map(v: f32) -> f32 {
    if v <= KNEE {
        v
    } else {
        let range = 1.0 - KNEE;
        KNEE + range * (1.0 - (-(v - KNEE) / range).exp())
    }
}

fn encode_srgb(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let encoded = if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

/// IEEE 754 half to single precision.
pub fn f16_to_f32(half: u16) -> f32 {
    let sign = u32::from(half >> 15) << 31;
    let exponent = u32::from((half >> 10) & 0x1f);
    let mantissa = u32::from(half & 0x3ff);
    let bits = match (exponent, mantissa) {
        (0, 0) => sign,
        (0, _) => {
            // Subnormal: normalize the mantissa.
            let mut e: i32 = 127 - 15 + 1;
            let mut m = mantissa;
            while m & 0x400 == 0 {
                m <<= 1;
                e -= 1;
            }
            sign | ((e as u32) << 23) | ((m & 0x3ff) << 13)
        }
        (31, _) => sign | 0x7f80_0000 | (mantissa << 13),
        _ => sign | ((exponent + 127 - 15) << 23) | (mantissa << 13),
    };
    f32::from_bits(bits)
}

#[cfg(test)]
mod tests {
    use super::{PixelKind, convert, f16_to_f32, tone_map};

    #[test]
    fn converts_common_half_values() {
        assert_eq!(f16_to_f32(0x3c00), 1.0);
        assert_eq!(f16_to_f32(0xc000), -2.0);
        assert_eq!(f16_to_f32(0x0000), 0.0);
        assert_eq!(f16_to_f32(0x7bff), 65504.0);
        assert!((f16_to_f32(0x0001) - 5.960_464_5e-8).abs() < 1e-12);
    }

    #[test]
    fn bgra_rows_are_reordered_and_padding_skipped() {
        // 2x2 pixels, row pitch 12 bytes (4 bytes of padding per row).
        let data = [
            1, 2, 3, 255, 4, 5, 6, 255, 0, 0, 0, 0, //
            7, 8, 9, 255, 10, 11, 12, 255, 0, 0, 0, 0,
        ];
        let (rgb, stats) = convert(&data, 12, 2, 2, PixelKind::Bgra8, 203.0).unwrap();
        assert_eq!(rgb, [3, 2, 1, 6, 5, 4, 9, 8, 7, 12, 11, 10]);
        assert!(stats.max_luma < 0.05 && !stats.is_black());
    }

    #[test]
    fn short_buffers_are_rejected() {
        assert!(convert(&[0; 15], 8, 2, 2, PixelKind::Bgra8, 203.0).is_none());
        assert!(convert(&[0; 8], 4, 2, 1, PixelKind::Bgra8, 203.0).is_none());
    }

    #[test]
    fn hdr_keeps_sdr_white_bright_and_compresses_highlights() {
        // scRGB value for 203 nits is 203/80; encode R=G=B as half floats.
        let half = |v: f32| -> [u8; 2] {
            // Good enough for these test values: round through f32 bits.
            let bits = v.to_bits();
            let sign = ((bits >> 16) & 0x8000) as u16;
            let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
            let mant = ((bits >> 13) & 0x3ff) as u16;
            (sign | ((exp as u16) << 10) | mant).to_le_bytes()
        };
        let pixel = |v: f32| {
            let h = half(v);
            [h[0], h[1], h[0], h[1], h[0], h[1], 0, 0x3c]
        };
        let mut data = Vec::new();
        for v in [203.0 / 80.0, 1000.0 / 80.0, 2000.0 / 80.0] {
            data.extend_from_slice(&pixel(v));
        }
        let (rgb, _) = convert(&data, 24, 3, 1, PixelKind::Rgba16Float, 203.0).unwrap();
        assert!(
            rgb[0] >= 235,
            "SDR white should stay bright, got {}",
            rgb[0]
        );
        assert!(rgb[3] >= rgb[0] && rgb[6] >= rgb[3]);
        assert!(tone_map(1.5) < 1.0 && tone_map(1.5) > tone_map(1.2));
        assert_eq!(tone_map(0.5), 0.5);
    }
}
