//! The background loop of the app: finds the game window, captures it, reads the toast
//! lines, counts catches with [`FishingDetector`] and records them, and reads the UID.
//!
//! It runs on its own thread until stopped, reports through a callback, and recovers by
//! itself: when the game closes it waits for it again, and when capture fails it retries.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use petitlens_domain::fishing::{FishingDetector, ToastFrame};
use petitlens_domain::toast::{Rect, RgbView, toast_roi};
use petitlens_domain::uid;
use petitlens_storage::{DEFAULT_ACCOUNT, Storage};
use sys_capture::{CaptureOptions, Capturer, ForegroundTracker, GameArea, Region, game_area};

use crate::toast_reader::ToastReader;

/// `app_settings` key holding the last UID read from screen.
pub const LAST_UID_KEY: &str = "last_uid";

pub const GAME_EXE: &str = "PetitPlanet.exe";

/// What the loop is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveStatus {
    /// Starting up: loading the OCR model.
    Starting,
    /// No game window exists.
    NoGame,
    /// Capturing and reading the game.
    Watching {
        /// The game is the foreground window (otherwise it is behind other windows,
        /// still read).
        foreground: bool,
        /// Windowed mode (with a title bar), where the UID is not read.
        windowed: bool,
        /// Client size in physical pixels.
        width: u32,
        height: u32,
    },
    /// The game is minimized, so nothing can be read.
    Minimized,
    /// Something failed; the loop retries by itself.
    Error(String),
}

/// One caught fish, already recorded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveCatch {
    pub event_id: i64,
    pub item_id: i64,
    pub name_vi: String,
    pub rarity: Option<i64>,
    pub captured_at: i64,
    /// The game was the foreground window when it was caught.
    pub foreground: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LiveEvent {
    Status(LiveStatus),
    Catch(LiveCatch),
    /// A UID read and saved under [`LAST_UID_KEY`].
    Uid(String),
}

pub struct LiveConfig {
    pub storage: Arc<Mutex<Storage>>,
    /// Folder holding `vie.traineddata`.
    pub tessdata: PathBuf,
    pub exe: String,
    pub utc_offset_secs: i32,
}

/// Handle of the running loop; dropping it stops the loop.
pub struct Live {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Live {
    pub fn start(config: LiveConfig, sink: impl Fn(LiveEvent) + Send + 'static) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::Builder::new()
            .name("live".into())
            .spawn(move || run(&config, &flag, &sink))
            .expect("spawn the live thread");
        Self {
            stop,
            thread: Some(thread),
        }
    }

    pub fn stop(mut self) {
        self.halt();
    }

    fn halt(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.halt();
    }
}

type Sink<'a> = &'a (dyn Fn(LiveEvent) + Send);

fn run(config: &LiveConfig, stop: &AtomicBool, sink: Sink<'_>) {
    sink(LiveEvent::Status(LiveStatus::Starting));
    let reader = {
        let storage = config.storage.lock().expect("storage lock");
        ToastReader::new(&config.tessdata, &storage)
    };
    let mut reader = match reader {
        Ok(r) => r,
        Err(e) => {
            sink(LiveEvent::Status(LiveStatus::Error(format!(
                "OCR could not start: {e}"
            ))));
            return;
        }
    };
    let mut tracker = ForegroundTracker::new(&config.exe);
    let mut status = LiveStatus::Starting;
    let mut report = |s: LiveStatus| {
        if s != status {
            status = s.clone();
            sink(LiveEvent::Status(s));
        }
    };
    while !stop.load(Ordering::Relaxed) {
        match tracker.poll() {
            None => report(LiveStatus::NoGame),
            Some(w) if w.minimized => report(LiveStatus::Minimized),
            Some(_) => {
                if let Err(e) = watch(config, stop, sink, &mut tracker, &mut reader, &mut report) {
                    report(LiveStatus::Error(e.to_string()));
                    sleep_unless_stopped(stop, Duration::from_secs(5));
                }
                continue;
            }
        }
        sleep_unless_stopped(stop, Duration::from_millis(1000));
    }
}

fn sleep_unless_stopped(stop: &AtomicBool, total: Duration) {
    let end = Instant::now() + total;
    while !stop.load(Ordering::Relaxed) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Captures the game window until it closes, or until `stop`.
fn watch(
    config: &LiveConfig,
    stop: &AtomicBool,
    sink: Sink<'_>,
    tracker: &mut ForegroundTracker,
    reader: &mut ToastReader,
    report: &mut impl FnMut(LiveStatus),
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(window) = tracker.poll().filter(|w| !w.minimized) else {
        return Ok(());
    };
    let monitor = sys_capture::monitor::list()?
        .into_iter()
        .find(|m| m.id == window.monitor);
    let mut area = game_area(window.frame, window.client).ok_or("the game window is too small")?;
    let (sender, receiver) = mpsc::channel();
    let options = CaptureOptions {
        hdr: monitor.as_ref().and_then(|m| m.hdr).unwrap_or(false),
        ..CaptureOptions::default()
    };
    let (capturer, _) = Capturer::start_window(
        window.id,
        monitor.as_ref().and_then(|m| m.adapter_index),
        options,
        move |frame| {
            let _ = sender.send(frame);
        },
    )?;
    capturer.set_regions(regions(area).to_vec());

    let mut detector = FishingDetector::new();
    let mut uid_read = false;
    let result = loop {
        if stop.load(Ordering::Relaxed) {
            break Ok(());
        }
        // Windows sends no frame while the window does not change, nor while minimized.
        let frame = receiver.recv_timeout(Duration::from_millis(500)).ok();
        let Some(now) = tracker.poll() else {
            break Ok(()); // closed
        };
        if now.id != window.id {
            break Ok(()); // a new game window: start over on it
        }
        if now.minimized {
            report(LiveStatus::Minimized);
            continue;
        }
        if let Some(new_area) = game_area(now.frame, now.client)
            && new_area != area
        {
            area = new_area;
            capturer.set_regions(regions(area).to_vec());
        }
        report(LiveStatus::Watching {
            foreground: now.foreground,
            windowed: area.windowed,
            width: area.region.w,
            height: area.region.h,
        });
        let Some(frame) = frame else { continue };

        if let Some((_, crop)) = frame.crops.iter().find(|(slot, _)| *slot == 0) {
            let view = RgbView::new(crop.region.w, crop.region.h, &crop.rgb)
                .ok_or("toast crop size mismatch")?;
            let read = reader.read(view)?;
            let catches = detector.push(&ToastFrame {
                time: frame.time,
                watched: !crop.stats.is_black(),
                lines: read.iter().map(|l| l.read).collect(),
            });
            for catch in catches {
                let entry = reader.matcher().entry(catch.entry);
                let at = crate::unix_ms_now();
                let record = config.storage.lock().expect("storage lock").record_catch(
                    DEFAULT_ACCOUNT,
                    entry.id,
                    at,
                    config.utc_offset_secs,
                )?;
                sink(LiveEvent::Catch(LiveCatch {
                    event_id: record.event_id,
                    item_id: entry.id,
                    name_vi: entry.name_vi.clone(),
                    rarity: entry.rarity,
                    captured_at: at,
                    foreground: now.foreground,
                }));
            }
        }
        // The UID is read only borderless: windowed, its cell misses the line.
        if !uid_read
            && !area.windowed
            && let Some((_, crop)) = frame.crops.iter().find(|(slot, _)| *slot == 1)
            && let Some(view) = RgbView::new(crop.region.w, crop.region.h, &crop.rgb)
        {
            let cell = uid::prepare(view);
            let line = reader
                .ocr()
                .read_line_rgb(&cell.data, cell.width, cell.height)?;
            if let Some(found) = uid::parse(&line.text) {
                uid_read = true;
                config
                    .storage
                    .lock()
                    .expect("storage lock")
                    .set_setting(LAST_UID_KEY, &found.clone().into())?;
                sink(LiveEvent::Uid(found));
            }
        }
    };
    capturer.stop()?;
    result
}

/// The toast ROI and the UID cell in capture-frame pixels.
fn regions(area: GameArea) -> [Region; 2] {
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
    [region(toast_roi(client)), region(uid::uid_roi(client))]
}
