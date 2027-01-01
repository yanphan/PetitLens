//! Captures the game, reads the toast lines and the UID (plan steps 2.2 and 2.3).
//!
//!     cargo run --release -p petitlens-app --example capture_cli -- [--seconds S] [--wait S] [--exe NAME]
//!
//! Waits until a `PetitPlanet.exe` window exists, captures that window (its own
//! content, also while other windows cover it), cuts
//! the toast ROI and the UID cell in the bottom-right corner, and prints what OCR reads
//! there. With `--seconds S` it keeps watching for S seconds, prints each new toast
//! line and each catch `FishingDetector` counts (catch a fish meanwhile); without it, it reads one frame. `--exe` tracks
//! another program instead, to try the capture without the game. `--uid-png FILE`
//! reads the UID from a saved crop of the UID cell instead of capturing. `--corner`
//! also saves `corner.png`, the bottom-right quarter of the client area, to measure
//! where the UID sits (it shows the UID too).
//!
//! Each catch is recorded in `target/capture-cli/fishing.db` (or `--db PATH`), and a
//! report of the run is printed at the end. While a manual session is open (opened in the
//! app's Lượt câu tab), each catch line also shows that session's running total.
//!
//! The last crops are written to `target/capture-cli/` (git-ignored): `toast.png` and
//! `uid.png`. `uid.png` shows the UID, so keep it out of commits and issue reports.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use petitlens_app::report;
use petitlens_app::toast_reader::ToastReader;
use petitlens_domain::fishing::{FishingDetector, LineRead, ToastFrame};
use petitlens_domain::toast::{Rect, RgbView, toast_roi};
use petitlens_domain::uid;
use petitlens_storage::{DEFAULT_ACCOUNT, FishingFilter};
use sys_capture::{CaptureOptions, Capturer, ForegroundTracker, GameArea, Region, game_area};

const GAME_EXE: &str = "PetitPlanet.exe";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| -> Option<u64> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .and_then(|v| v.parse().ok())
    };
    let watch = Duration::from_secs(flag("--seconds").unwrap_or(0));
    let wait = Duration::from_secs(flag("--wait").unwrap_or(30));
    let exe = args
        .iter()
        .position(|a| a == "--exe")
        .and_then(|i| args.get(i + 1))
        .map_or(GAME_EXE, String::as_str);

    sys_capture::enable_per_monitor_dpi();
    let res = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    let out = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("no workspace directory")?
        .join("target")
        .join("capture-cli");
    std::fs::create_dir_all(&out)?;
    let db_path = args
        .iter()
        .position(|a| a == "--db")
        .and_then(|i| args.get(i + 1))
        .map_or_else(|| out.join("fishing.db"), PathBuf::from);
    let (mut storage, _) = petitlens_app::open_storage(&db_path, &res.join("catalog.json"))?;
    let utc_offset = petitlens_app::local_utc_offset_secs();
    let run_start = petitlens_app::unix_ms_now();
    if let Some(m) = storage.open_manual_session(DEFAULT_ACCOUNT, run_start)? {
        println!(
            "{}",
            report::manual_session_line(&storage, &m, run_start, utc_offset)?
        );
    }
    let mut reader = ToastReader::new(&res.join("tessdata"), &storage)?;
    if let Some(path) = args
        .iter()
        .position(|a| a == "--uid-png")
        .and_then(|i| args.get(i + 1))
    {
        let (w, h, rgb) = read_png(Path::new(path))?;
        let cell = uid::prepare(RgbView::new(w, h, &rgb).ok_or("bad image size")?);
        let line = reader
            .ocr()
            .read_line_rgb(&cell.data, cell.width, cell.height)?;
        println!(
            "UID: {:?} (OCR text {:?})",
            uid::parse(&line.text),
            line.text
        );
        return Ok(());
    }

    println!(
        "Switch to the game ({exe}); waiting up to {} s.",
        wait.as_secs()
    );
    let mut tracker = ForegroundTracker::new(exe);
    let start = Instant::now();
    let window = loop {
        if let Some(window) = tracker.poll()
            && !window.minimized
        {
            break window;
        }
        if start.elapsed() > wait {
            return Err("no game window found (or it stayed minimized)".into());
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    let monitor = sys_capture::monitor::list()?
        .into_iter()
        .find(|m| m.id == window.monitor)
        .ok_or("the game's monitor was not found")?;
    // Window capture frames span the window's visible frame, so place the client in it.
    let mut area = game_area(window.frame, window.client).ok_or("the game window is too small")?;
    let (toast, uid_cell) = regions(area);
    let corner = Region {
        x: area.region.x + area.region.w / 2,
        y: area.region.y + area.region.h * 3 / 4,
        w: area.region.w - area.region.w / 2,
        h: area.region.h - area.region.h * 3 / 4,
    };
    let save_corner = args.iter().any(|a| a == "--corner");
    if save_corner {
        println!(
            "corner.png starts at frame ({}, {}), i.e. client ({}, {})",
            corner.x,
            corner.y,
            corner.x - area.region.x,
            corner.y - area.region.y
        );
    }
    println!(
        "window on {} | frame {}x{} | client {}x{} at ({},{}) in it, {} | toast ROI {:?} | UID cell {:?}",
        monitor.device,
        window.frame.width(),
        window.frame.height(),
        area.region.w,
        area.region.h,
        area.region.x,
        area.region.y,
        if area.windowed {
            "windowed"
        } else {
            "borderless"
        },
        toast,
        uid_cell
    );

    let (sender, receiver) = mpsc::channel();
    let options = CaptureOptions {
        hdr: monitor.hdr.unwrap_or(false),
        ..CaptureOptions::default()
    };
    let (capturer, info) =
        Capturer::start_window(window.id, monitor.adapter_index, options, move |frame| {
            let _ = sender.send(frame);
        })?;
    println!(
        "session: cursor hidden {} | border removed {} | MinUpdateInterval {} | HDR {}",
        info.cursor_hidden, info.border_removed, info.min_update_interval, options.hdr
    );
    let mut wanted = vec![toast, uid_cell];
    if save_corner {
        wanted.push(corner);
    }
    capturer.set_regions(wanted);

    let deadline = Instant::now() + watch;
    let mut uid_read = false;
    let mut last_uid_text = String::new();
    let mut last_lines: Vec<String> = Vec::new();
    let mut frames = 0u32;
    let mut detector = FishingDetector::new();
    let mut catches = 0u32;
    let mut away = 0u32;
    let mut behind = 0u32;
    loop {
        // Windows sends no frame while the screen does not change.
        let Ok(frame) = receiver.recv_timeout(Duration::from_secs(1)) else {
            if Instant::now() >= deadline && frames > 0 {
                break;
            }
            if start.elapsed() > wait + watch + Duration::from_secs(10) {
                return Err("no frame received; is the screen static?".into());
            }
            continue;
        };
        frames += 1;
        // Read while the game window exists and is drawn, in front or not.
        let Some(now) = tracker.poll().filter(|w| !w.minimized) else {
            away += 1;
            if Instant::now() >= deadline {
                break;
            }
            continue;
        };
        if !now.foreground {
            behind += 1;
        }
        if let Some(new_area) = game_area(now.frame, now.client)
            && new_area != area
        {
            area = new_area;
            let (toast, uid_cell) = regions(area);
            capturer.set_regions(vec![toast, uid_cell]);
            println!("window resized: client {}x{}", area.region.w, area.region.h);
        }
        for (slot, crop) in &frame.crops {
            let name = ["toast", "uid", "corner"][*slot];
            save_png(&out.join(format!("{name}.png")), crop)?;
        }
        if let Some((_, crop)) = frame.crops.iter().find(|(slot, _)| *slot == 0) {
            let view = RgbView::new(crop.region.w, crop.region.h, &crop.rgb)
                .ok_or("toast crop size mismatch")?;
            let read = reader.read(view)?;
            let matcher = reader.matcher();
            let mut lines = Vec::new();
            for line in &read {
                let verdict = match line.read {
                    LineRead::Entry { entry, .. } => {
                        let entry = matcher.entry(entry);
                        match (entry.fish_quality(), entry.min_sell_price()) {
                            (Some(q), price) => format!(
                                "{} (fish, {q:?}, min price {})",
                                entry.name_vi,
                                price.map_or("-".to_owned(), |p| p.to_string())
                            ),
                            (None, _) => format!("{} (not a fish)", entry.name_vi),
                        }
                    }
                    LineRead::Unknown => "unsure".to_owned(),
                };
                lines.push(format!(
                    "line {}: {:?} (conf {}) -> {verdict} [{:.1} ms]",
                    line.index + 1,
                    line.text,
                    line.confidence,
                    line.ms
                ));
            }
            let stamp = frame.time.as_secs_f64();
            for catch in detector.push(&ToastFrame {
                time: frame.time,
                watched: !crop.stats.is_black(),
                lines: read.iter().map(|l| l.read).collect(),
            }) {
                catches += 1;
                let at = petitlens_app::unix_ms_now();
                storage.record_catch(
                    DEFAULT_ACCOUNT,
                    matcher.entry(catch.entry).id,
                    at,
                    utc_offset,
                )?;
                let manual = match storage.open_manual_session(DEFAULT_ACCOUNT, at)? {
                    Some(m) => {
                        let s = storage.fishing_summary(&m.filter())?;
                        let mode = storage.fishing_price_mode()?;
                        let v = storage.fishing_value(&m.filter(), mode)?;
                        format!(
                            " | manual session #{}: {} fish, value {}",
                            m.id,
                            s.catches,
                            report::amounts_text(v.value)
                        )
                    }
                    None => String::new(),
                };
                println!(
                    "[{stamp:>10.2}] CATCH #{catches}: {}{}{manual}",
                    matcher.entry(catch.entry).name_vi,
                    if now.foreground {
                        ""
                    } else {
                        " (game not in front)"
                    }
                );
            }
            if lines != last_lines {
                if lines.is_empty() {
                    println!("[{stamp:>10.2}] toast: no text line");
                }
                for l in &lines {
                    println!("[{stamp:>10.2}] toast {l}");
                }
                last_lines = lines;
            }
        }
        if !uid_read && area.windowed {
            println!("UID: not read in windowed mode; use borderless (full screen)");
            uid_read = true;
        }
        if !uid_read && let Some((_, crop)) = frame.crops.iter().find(|(slot, _)| *slot == 1) {
            let view = RgbView::new(crop.region.w, crop.region.h, &crop.rgb)
                .ok_or("UID crop size mismatch")?;
            let cell = uid::prepare(view);
            let line = reader
                .ocr()
                .read_line_rgb(&cell.data, cell.width, cell.height)?;
            match uid::parse(&line.text) {
                Some(uid) => {
                    println!("UID: {uid} (OCR text {:?})", line.text);
                    uid_read = true;
                }
                None if line.text != last_uid_text => println!(
                    "UID not found in {:?}; check {}",
                    line.text,
                    out.join("uid.png").display()
                ),
                None => {}
            }
            last_uid_text = line.text;
            if watch.is_zero() {
                uid_read = true;
            }
        }
        if Instant::now() >= deadline {
            break;
        }
    }
    capturer.stop()?;
    println!(
        "{catches} catches | {frames} frames ({behind} read with the game behind other windows, {away} skipped: minimized or closed), {} process lookups; crops in {}",
        tracker.lookups(),
        out.display()
    );
    let this_run = FishingFilter {
        from_ms: Some(run_start),
        ..FishingFilter::default()
    };
    println!(
        "\n== this run ==\n{}",
        report::fishing_text(&storage, &this_run)?
    );
    let end = petitlens_app::unix_ms_now();
    if let Some(m) = storage.open_manual_session(DEFAULT_ACCOUNT, end)? {
        println!(
            "{}",
            report::manual_session_line(&storage, &m, end, utc_offset)?
        );
    }
    let all = storage.fishing_summary(&FishingFilter::default())?;
    println!(
        "all time in {}: {} fish, min. value {}",
        db_path.display(),
        all.catches,
        all.min_value
    );
    Ok(())
}

/// The toast ROI and the UID cell in capture-frame pixels.
fn regions(area: GameArea) -> (Region, Region) {
    let c = area.region;
    let client = Rect {
        x: c.x,
        y: c.y,
        w: c.w,
        h: c.h,
    };
    let region = |r: Rect| Region {
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
    };
    (region(toast_roi(client)), region(uid::uid_roi(client)))
}

fn save_png(path: &PathBuf, crop: &sys_capture::Crop) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, crop.region.w, crop.region.h);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&crop.rgb)?;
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
