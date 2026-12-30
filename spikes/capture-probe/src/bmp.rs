//! Minimal 24-bit BMP writer, so the spike needs no image crate.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

/// Writes tightly packed RGB rows (top row first) as a bottom-up 24-bit BMP.
pub fn write_rgb(path: &Path, width: u32, height: u32, rgb: &[u8]) -> std::io::Result<()> {
    assert_eq!(rgb.len(), (width * height * 3) as usize, "RGB buffer size mismatch");
    let row_bytes = width * 3;
    let padding = (4 - row_bytes % 4) % 4;
    let image_size = (row_bytes + padding) * height;
    let file_size = 54 + image_size;

    let mut out = BufWriter::new(File::create(path)?);
    // BITMAPFILEHEADER
    out.write_all(b"BM")?;
    out.write_all(&file_size.to_le_bytes())?;
    out.write_all(&0u32.to_le_bytes())?;
    out.write_all(&54u32.to_le_bytes())?;
    // BITMAPINFOHEADER
    out.write_all(&40u32.to_le_bytes())?;
    out.write_all(&(width as i32).to_le_bytes())?;
    out.write_all(&(height as i32).to_le_bytes())?;
    out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&24u16.to_le_bytes())?;
    out.write_all(&0u32.to_le_bytes())?; // BI_RGB
    out.write_all(&image_size.to_le_bytes())?;
    out.write_all(&2835i32.to_le_bytes())?; // 72 DPI
    out.write_all(&2835i32.to_le_bytes())?;
    out.write_all(&0u32.to_le_bytes())?;
    out.write_all(&0u32.to_le_bytes())?;

    let pad = [0u8; 3];
    for y in (0..height).rev() {
        let start = (y * row_bytes) as usize;
        for pixel in rgb[start..start + row_bytes as usize].as_chunks::<3>().0 {
            out.write_all(&[pixel[2], pixel[1], pixel[0]])?;
        }
        out.write_all(&pad[..padding as usize])?;
    }
    out.flush()
}
