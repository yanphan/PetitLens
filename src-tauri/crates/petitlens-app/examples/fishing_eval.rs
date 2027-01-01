//! Scores `FishingDetector` on recorded toast frames (plan steps 2.1a and 3.2).
//!
//!     cargo run --release -p petitlens-app --example fishing_eval -- DIR [TRUTH]
//!
//! DIR is either:
//! - a session written by `capture-probe record --sequence` (the `cau-ca.cmd` launcher):
//!   `sequences.jsonl` plus `NAME-sNNN-KK.png` frames. Frames are replayed in order and
//!   compared, sequence by sequence, with the fish in `events.json` (reviewed labels)
//!   or, when that is missing, `events.suggested.json` (unreviewed, said so in the
//!   output);
//! - a folder of single toast images (`capture-probe record` without `--sequence`).
//!   Each image is replayed as a three-frame toast between empty frames, and TRUTH,
//!   when given, lists the expected fish one per line.
//!
//! Prints every counted catch next to the expected one, then the totals.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use petitlens_app::toast_reader::ToastReader;
use petitlens_domain::fishing::{FishingDetector, ToastFrame};
use petitlens_domain::toast::RgbView;

type Error = Box<dyn std::error::Error>;

fn main() -> Result<(), Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(dir) = args.first().map(PathBuf::from) else {
        eprintln!("usage: fishing_eval DIR [TRUTH]");
        std::process::exit(2);
    };
    let res = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    let mut storage = petitlens_storage::Storage::open_in_memory()?;
    storage.sync_catalog(&std::fs::read_to_string(res.join("catalog.json"))?)?;
    let mut reader = ToastReader::new(&res.join("tessdata"), &storage)?;

    let cases = if dir.join("sequences.jsonl").exists() {
        sequence_cases(&dir)?
    } else {
        image_cases(&dir, args.get(1).map(PathBuf::from))?
    };

    let mut detector = FishingDetector::new();
    let mut clock = Duration::ZERO;
    let tick = Duration::from_millis(250);
    let (mut expected_total, mut found_total, mut right) = (0, 0, 0);
    let mut wrong_cases = 0;
    for case in &cases {
        let mut found = Vec::new();
        for frame in &case.frames {
            let lines = match frame {
                Some(path) => {
                    let (w, h, rgb) = read_png(path)?;
                    let view = RgbView::new(w, h, &rgb).ok_or("bad image size")?;
                    reader.read(view)?.iter().map(|l| l.read).collect()
                }
                None => Vec::new(),
            };
            clock += tick;
            for catch in detector.push(&ToastFrame {
                time: clock,
                watched: true,
                lines,
            }) {
                found.push(reader.matcher().entry(catch.entry).name_vi.clone());
            }
        }
        // Sequences are seconds apart: let every toast leave before the next one.
        for _ in 0..8 {
            clock += tick;
            detector.push(&ToastFrame {
                time: clock,
                watched: true,
                lines: Vec::new(),
            });
        }
        let mut want = case.expected.clone();
        let mut got = found.clone();
        want.sort();
        got.sort();
        let ok = want == got;
        expected_total += want.len();
        found_total += got.len();
        right += common(&want, &got);
        if !ok {
            wrong_cases += 1;
        }
        println!(
            "{}{}: counted {:?}, expected {:?}",
            if ok { "  " } else { "X " },
            case.name,
            found,
            case.expected
        );
    }
    println!();
    if let Some(note) = cases.first().and_then(|c| c.note) {
        println!("{note}");
    }
    println!(
        "{} cases ({} wrong) | expected {expected_total} catches, counted {found_total}, \
         {right} right, {} missed, {} extra",
        cases.len(),
        wrong_cases,
        expected_total - right,
        found_total - right
    );
    Ok(())
}

struct Case {
    name: String,
    /// Frame files in order; `None` is an empty frame.
    frames: Vec<Option<PathBuf>>,
    expected: Vec<String>,
    note: Option<&'static str>,
}

/// Matches between two sorted lists.
fn common(a: &[String], b: &[String]) -> usize {
    let mut counts: BTreeMap<&str, i32> = BTreeMap::new();
    for x in a {
        *counts.entry(x).or_default() += 1;
    }
    b.iter()
        .filter(|x| {
            let c = counts.entry(x.as_str()).or_default();
            *c -= 1;
            *c >= 0
        })
        .count()
}

fn sequence_cases(dir: &Path) -> Result<Vec<Case>, Error> {
    let (labels, note) = if dir.join("events.json").exists() {
        ("events.json", None)
    } else if dir.join("events.suggested.json").exists() {
        (
            "events.suggested.json",
            Some("note: scored against events.suggested.json (OCR suggestions, not reviewed)"),
        )
    } else {
        return Err("no events.json or events.suggested.json; run tools/prelabel.py".into());
    };
    let events: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join(labels))?)?;
    let mut fish_by_seq: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for ev in events["events"].as_array().ok_or("no events array")? {
        if ev["category"].as_str() == Some("fish")
            && let (Some(seq), Some(name)) = (ev["seq"].as_u64(), ev["name"].as_str())
        {
            fish_by_seq.entry(seq).or_default().push(name.to_owned());
        }
    }
    let mut cases = Vec::new();
    for line in std::fs::read_to_string(dir.join("sequences.jsonl"))?.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let seq: serde_json::Value = serde_json::from_str(line)?;
        let id = seq["seq"].as_u64().ok_or("sequence without seq")?;
        let frames = seq["frames"]
            .as_array()
            .ok_or("sequence without frames")?
            .iter()
            .filter_map(|f| f["file"].as_str().map(|file| Some(dir.join(file))))
            .collect();
        cases.push(Case {
            name: format!("seq {id:03} ({})", seq["kind"].as_str().unwrap_or("?")),
            frames,
            expected: fish_by_seq.remove(&id).unwrap_or_default(),
            note,
        });
    }
    Ok(cases)
}

fn image_cases(dir: &Path, truth: Option<PathBuf>) -> Result<Vec<Case>, Error> {
    let truth: Option<Vec<String>> = truth
        .map(|p| {
            std::fs::read_to_string(p).map(|t| t.lines().map(|l| l.trim().to_owned()).collect())
        })
        .transpose()?;
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension().is_some_and(|x| x == "png")
                && !p
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("review-"))
        })
        .collect();
    files.sort();
    Ok(files
        .iter()
        .enumerate()
        .map(|(i, path)| {
            let mut frames = vec![None, None];
            frames.extend(std::iter::repeat_n(Some(path.clone()), 3));
            frames.extend([None, None, None]);
            Case {
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                frames,
                expected: truth
                    .as_ref()
                    .and_then(|t| t.get(i))
                    .filter(|n| n.as_str() != "-")
                    .map(|n| vec![n.clone()])
                    .unwrap_or_default(),
                note: truth
                    .is_none()
                    .then_some("note: no TRUTH file, nothing expected"),
            }
        })
        .collect())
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
