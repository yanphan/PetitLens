//! Scores toast OCR on a folder of toast ROI images (plan step 2.3).
//!
//!     cargo run --release -p petitlens-app --example ocr_eval -- DIR [TRUTH]
//!
//! DIR holds toast ROI PNGs as written by `capture-probe record` (read in name order).
//! TRUTH, optional, is a text file with the expected name of each image's top line, one
//! per line in the same order (`-` for an image whose top line should be unreadable).
//! Prints what was read, the catalog match and the time per line, then a summary.

use std::path::{Path, PathBuf};
use std::time::Instant;

use petitlens_domain::catalog::{MatchResult, Matcher};
use petitlens_domain::toast::{RgbView, cut_lines};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(dir) = args.first().map(PathBuf::from) else {
        eprintln!("usage: ocr_eval DIR [TRUTH]");
        std::process::exit(2);
    };
    let truth: Option<Vec<String>> = args
        .get(1)
        .map(|p| {
            std::fs::read_to_string(p).map(|t| t.lines().map(|l| l.trim().to_owned()).collect())
        })
        .transpose()?;

    let res = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    let load_start = Instant::now();
    let mut ocr = sys_ocr::Ocr::new(&res.join("tessdata"), "vie")?;
    let load_ms = load_start.elapsed().as_secs_f64() * 1e3;
    let mut storage = petitlens_storage::Storage::open_in_memory()?;
    storage.sync_catalog(&std::fs::read_to_string(res.join("catalog.json"))?)?;
    let matcher = Matcher::new(storage.catalog_entries()?);

    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension().is_some_and(|x| x == "png")
                && !p
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("review-")
        })
        .collect();
    files.sort();

    let (mut lines_read, mut exact, mut correct, mut scored) = (0, 0, 0, 0);
    let mut times = Vec::new();
    for (i, path) in files.iter().enumerate() {
        let (w, h, rgb) = read_png(path)?;
        let view = RgbView::new(w, h, &rgb).ok_or("bad image size")?;
        let expected = truth.as_ref().and_then(|t| t.get(i)).map(String::as_str);
        let lines = cut_lines(view);
        let name = path.file_name().unwrap().to_string_lossy();
        if lines.is_empty() {
            println!("{name}: no text line");
        }
        for (index, img) in &lines {
            let t = Instant::now();
            let line = ocr.read_line_rgb(&img.data, img.width, img.height)?;
            let ms = t.elapsed().as_secs_f64() * 1e3;
            times.push(ms);
            lines_read += 1;
            let found = match matcher.match_text(&line.text) {
                MatchResult::Matched {
                    entry, distance, ..
                } => Some((
                    matcher.entry(entry).name_vi.clone(),
                    distance,
                    matcher.entry(entry).is_fish(),
                )),
                _ => None,
            };
            let mut verdict = String::new();
            if *index == 0
                && let Some(exp) = expected
            {
                scored += 1;
                let got = found.as_ref().map(|f| f.0.as_str()).unwrap_or("-");
                exact += usize::from(line.text == exp);
                if got == exp {
                    correct += 1;
                    verdict.push_str("  OK");
                } else {
                    verdict = format!("  WRONG, expected {exp}");
                }
            }
            println!(
                "{name} line {}: {:?} (conf {}) -> {} [{ms:.1} ms]{verdict}",
                index + 1,
                line.text,
                line.confidence,
                match &found {
                    Some((n, d, fish)) =>
                        format!("{n} (d={d:.2}{})", if *fish { "" } else { ", not a fish" }),
                    None => "unsure".to_owned(),
                },
            );
        }
    }

    times.sort_by(f64::total_cmp);
    let pct = |p: f64| {
        times
            .get(((times.len() as f64 - 1.0) * p).round() as usize)
            .copied()
            .unwrap_or(0.0)
    };
    println!();
    println!(
        "model load {load_ms:.0} ms | {} images, {lines_read} lines read",
        files.len()
    );
    println!(
        "OCR per line: p50 {:.1} ms, p95 {:.1} ms, max {:.1} ms",
        pct(0.5),
        pct(0.95),
        pct(1.0)
    );
    if scored > 0 {
        println!(
            "top line: exact text {exact}/{scored}, correct after catalog match {correct}/{scored}"
        );
    }
    Ok(())
}

fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
    let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path)?));
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("png too large")?];
    let info = reader.next_frame(&mut buf)?;
    buf.truncate(info.buffer_size());
    let rgb = match info.color_type {
        png::ColorType::Rgb => buf,
        png::ColorType::Rgba => buf
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
        other => return Err(format!("unsupported PNG colour type {other:?}").into()),
    };
    Ok((info.width, info.height, rgb))
}
