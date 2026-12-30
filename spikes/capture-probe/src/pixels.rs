//! Converts mapped capture pixels (BGRA8 or RGBA16F scRGB) to 8-bit RGB and brightness stats.

/// SDR reference white in nits; scRGB 1.0 equals 80 nits.
const SDR_WHITE_NITS: f32 = 203.0;
const SCRGB_UNIT_NITS: f32 = 80.0;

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

#[derive(Clone, Copy, Debug, Default)]
pub struct RegionStats {
    /// Mean display brightness, 0..1 where 1 is SDR white.
    pub mean_luma: f32,
    /// Max display brightness, 0..1+ (HDR highlights can exceed 1).
    pub max_luma: f32,
    /// Brightest pixel in nits (HDR only).
    pub peak_nits: Option<f32>,
    /// Share of pixels with luma above 1.0 after mapping to SDR white (clipped when shown in SDR).
    pub over_white_ratio: f32,
}

impl RegionStats {
    pub fn is_black(&self) -> bool {
        self.max_luma < 0.02
    }
}

/// Reads `height` rows of `width` pixels starting at `data` with the given row pitch.
///
/// # Safety
/// `data` must point to at least `row_pitch * height` readable bytes.
pub unsafe fn convert(
    data: *const u8,
    row_pitch: usize,
    width: usize,
    height: usize,
    kind: PixelKind,
) -> (Vec<u8>, RegionStats) {
    let mut rgb = Vec::with_capacity(width * height * 3);
    let mut sum = 0f64;
    let mut max = 0f32;
    let mut peak_nits = 0f32;
    let mut over_white = 0usize;
    let bpp = kind.bytes_per_pixel();
    for y in 0..height {
        // SAFETY: guaranteed by the caller's contract on `data`, `row_pitch` and `height`.
        let row = unsafe { std::slice::from_raw_parts(data.add(y * row_pitch), width * bpp) };
        for px in row.chunks_exact(bpp) {
            let (rgb8, luma) = match kind {
                PixelKind::Bgra8 => {
                    let (r, g, b) = (px[2], px[1], px[0]);
                    let luma = (0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)) / 255.0;
                    ([r, g, b], luma)
                }
                PixelKind::Rgba16Float => {
                    let channel = |i: usize| f16_to_f32(u16::from_le_bytes([px[i], px[i + 1]])).max(0.0);
                    let (r, g, b) = (channel(0), channel(2), channel(4));
                    let nits = (0.2126 * r + 0.7152 * g + 0.0722 * b) * SCRGB_UNIT_NITS;
                    peak_nits = peak_nits.max(nits);
                    let scale = SCRGB_UNIT_NITS / SDR_WHITE_NITS;
                    // Preview only: clip at SDR white. The product uses the tone-mapping shader.
                    let encode = |v: f32| (linear_to_srgb((v * scale).min(1.0)) * 255.0).round() as u8;
                    ([encode(r), encode(g), encode(b)], nits / SDR_WHITE_NITS)
                }
            };
            rgb.extend_from_slice(&rgb8);
            sum += f64::from(luma);
            max = max.max(luma);
            if luma > 1.0 {
                over_white += 1;
            }
        }
    }
    let count = (width * height).max(1);
    let stats = RegionStats {
        mean_luma: (sum / count as f64) as f32,
        max_luma: max,
        peak_nits: (kind == PixelKind::Rgba16Float).then_some(peak_nits),
        over_white_ratio: over_white as f32 / count as f32,
    };
    (rgb, stats)
}

fn linear_to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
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
    use super::f16_to_f32;

    #[test]
    fn converts_common_half_values() {
        assert_eq!(f16_to_f32(0x3c00), 1.0);
        assert_eq!(f16_to_f32(0xc000), -2.0);
        assert_eq!(f16_to_f32(0x0000), 0.0);
        assert_eq!(f16_to_f32(0x7bff), 65504.0);
        assert!((f16_to_f32(0x0001) - 5.960_464_5e-8).abs() < 1e-12);
    }
}
