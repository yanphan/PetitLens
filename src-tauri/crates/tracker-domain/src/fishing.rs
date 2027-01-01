//! Counts caught fish from the toast lines read frame by frame (plan step 3.2).
//!
//! A caught fish shows the same toast as an item pickup: icon and name, about one
//! second, stacked up to two lines with the newest below. The detector works on what
//! each frame's lines matched in the catalog and follows the delta rule: an event
//! starts when the number of lines showing a name goes up.
//!
//! - A name counts as on screen only once it was read in two frames in a row. The first
//!   frame of a toast often catches it sliding in ("Bóng Tối" for "Cá Vược Bóng Tối"),
//!   and a one-frame misread must not start an event.
//! - A name that drops off is kept for a few frames before it is forgotten, so one
//!   failed read in the middle of a toast does not count the fish twice.
//! - Frames taken while the game is not watched (another window in front, a black
//!   screen) are skipped and do not age anything: a toast still on screen after an
//!   Alt-Tab is not counted again.
//!
//! Catches of the same species seconds apart (12-45 s between catches) count once
//! each, since the first toast is long gone when the second appears.

use std::collections::HashMap;
use std::time::Duration;

/// Frames a name may be missing before it is forgotten (about 750 ms at 250 ms).
const KEEP_FRAMES: u32 = 3;

/// What one toast line matched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineRead {
    /// A catalog entry (index into the matcher's entries) and whether it is a fish.
    Entry { entry: usize, fish: bool },
    /// Text that matched nothing clearly, or no text.
    Unknown,
}

/// The toast lines of one watched frame, top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastFrame {
    /// Capture time of the frame.
    pub time: Duration,
    /// False when the frame must be skipped: game not in front, black screen.
    pub watched: bool,
    pub lines: Vec<LineRead>,
}

/// A caught fish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Catch {
    pub entry: usize,
    /// Time of the frame that confirmed the toast (the second frame it was read in).
    pub time: Duration,
}

#[derive(Clone, Copy, Debug, Default)]
struct Shown {
    /// Lines with this name counted as on screen.
    count: usize,
    /// Watched frames in a row with fewer lines than `count`.
    missing: u32,
}

#[derive(Default)]
pub struct FishingDetector {
    /// Lines per entry in the previous watched frame.
    previous: HashMap<usize, usize>,
    shown: HashMap<usize, Shown>,
    fish: HashMap<usize, bool>,
}

impl FishingDetector {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feeds one frame and returns the fish it confirms, in line order.
    pub fn push(&mut self, frame: &ToastFrame) -> Vec<Catch> {
        if !frame.watched {
            return Vec::new();
        }
        let mut current: HashMap<usize, usize> = HashMap::new();
        let mut order: Vec<usize> = Vec::new();
        for line in &frame.lines {
            if let LineRead::Entry { entry, fish } = *line {
                *current.entry(entry).or_default() += 1;
                self.fish.insert(entry, fish);
                if !order.contains(&entry) {
                    order.push(entry);
                }
            }
        }

        let mut catches = Vec::new();
        // Names read in this frame and the one before: on screen for sure.
        for &entry in &order {
            let stable = current[&entry].min(self.previous.get(&entry).copied().unwrap_or(0));
            let shown = self.shown.entry(entry).or_default();
            if stable > shown.count {
                if self.fish.get(&entry) == Some(&true) {
                    for _ in shown.count..stable {
                        catches.push(Catch {
                            entry,
                            time: frame.time,
                        });
                    }
                }
                shown.count = stable;
            }
        }
        // Age names read fewer times than counted; forget them after a while.
        self.shown.retain(|entry, shown| {
            if current.get(entry).copied().unwrap_or(0) >= shown.count {
                shown.missing = 0;
            } else {
                shown.missing += 1;
                if shown.missing >= KEEP_FRAMES {
                    shown.count = current.get(entry).copied().unwrap_or(0);
                    shown.missing = 0;
                }
            }
            shown.count > 0 || current.contains_key(entry)
        });
        self.previous = current;
        catches
    }
}

#[cfg(test)]
mod tests {
    use super::{Catch, FishingDetector, LineRead, ToastFrame};
    use std::time::Duration;

    const TROUT: usize = 1;
    const CARP: usize = 2;
    const PEARL: usize = 3; // not a fish

    fn fish(entry: usize) -> LineRead {
        LineRead::Entry { entry, fish: true }
    }

    /// Runs frames 250 ms apart; `None` marks a skipped (unwatched) frame.
    fn run(frames: &[Option<Vec<LineRead>>]) -> Vec<Catch> {
        let mut detector = FishingDetector::new();
        let mut out = Vec::new();
        for (i, lines) in frames.iter().enumerate() {
            out.extend(detector.push(&ToastFrame {
                time: Duration::from_millis(250 * i as u64),
                watched: lines.is_some(),
                lines: lines.clone().unwrap_or_default(),
            }));
        }
        out
    }

    fn entries(catches: &[Catch]) -> Vec<usize> {
        catches.iter().map(|c| c.entry).collect()
    }

    fn quiet(n: usize) -> Vec<Option<Vec<LineRead>>> {
        vec![Some(vec![]); n]
    }

    #[test]
    fn one_toast_counts_once_at_its_second_frame() {
        let mut frames = quiet(2);
        frames.push(Some(vec![LineRead::Unknown])); // sliding in
        frames.extend(vec![Some(vec![fish(TROUT)]); 4]);
        frames.extend(quiet(3));
        let catches = run(&frames);
        assert_eq!(entries(&catches), [TROUT]);
        assert_eq!(catches[0].time, Duration::from_millis(250 * 4));
    }

    #[test]
    fn a_single_frame_is_not_enough() {
        let mut frames = quiet(2);
        frames.push(Some(vec![fish(TROUT)]));
        frames.extend(quiet(3));
        assert!(run(&frames).is_empty());
    }

    #[test]
    fn a_misread_slide_in_frame_does_not_count_another_species() {
        let mut frames = quiet(1);
        frames.push(Some(vec![fish(CARP)])); // partial name matched the wrong fish
        frames.extend(vec![Some(vec![fish(TROUT)]); 3]);
        frames.extend(quiet(3));
        assert_eq!(entries(&run(&frames)), [TROUT]);
    }

    #[test]
    fn one_failed_read_mid_toast_does_not_count_twice() {
        let frames = vec![
            Some(vec![fish(TROUT)]),
            Some(vec![fish(TROUT)]),
            Some(vec![LineRead::Unknown]),
            Some(vec![fish(TROUT)]),
            Some(vec![fish(TROUT)]),
            Some(vec![]),
            Some(vec![]),
            Some(vec![]),
        ];
        assert_eq!(entries(&run(&frames)), [TROUT]);
    }

    #[test]
    fn same_species_caught_again_counts_again() {
        let mut frames = Vec::new();
        for _ in 0..3 {
            frames.extend(vec![Some(vec![fish(CARP)]); 4]);
            frames.extend(quiet(60)); // 15 s between catches
        }
        assert_eq!(entries(&run(&frames)), [CARP, CARP, CARP]);
    }

    #[test]
    fn a_second_stacked_line_counts_only_the_new_toast() {
        let frames = vec![
            Some(vec![fish(TROUT)]),
            Some(vec![fish(TROUT)]),
            Some(vec![fish(TROUT), fish(CARP)]),
            Some(vec![fish(TROUT), fish(CARP)]),
            Some(vec![fish(CARP)]), // the old line leaves, the new one moves up
            Some(vec![fish(CARP)]),
            Some(vec![]),
        ];
        assert_eq!(entries(&run(&frames)), [TROUT, CARP]);
    }

    #[test]
    fn two_stacked_lines_of_the_same_species_count_twice() {
        let frames = vec![
            Some(vec![fish(CARP)]),
            Some(vec![fish(CARP)]),
            Some(vec![fish(CARP), fish(CARP)]),
            Some(vec![fish(CARP), fish(CARP)]),
            Some(vec![fish(CARP)]),
            Some(vec![]),
        ];
        assert_eq!(entries(&run(&frames)), [CARP, CARP]);
    }

    #[test]
    fn alt_tab_during_a_toast_does_not_count_it_again() {
        let mut frames = vec![Some(vec![fish(TROUT)]), Some(vec![fish(TROUT)])];
        frames.extend(vec![None; 20]); // five seconds in another window
        frames.extend(vec![Some(vec![fish(TROUT)]); 2]);
        frames.extend(quiet(3));
        assert_eq!(entries(&run(&frames)), [TROUT]);
    }

    #[test]
    fn items_that_are_not_fish_are_ignored() {
        let mut frames = vec![
            Some(vec![LineRead::Entry {
                entry: PEARL,
                fish: false
            }]);
            4
        ];
        frames.extend(quiet(3));
        assert!(run(&frames).is_empty());
    }

    #[test]
    fn idle_frames_produce_nothing() {
        let mut frames = quiet(20);
        frames.extend(vec![Some(vec![LineRead::Unknown]); 10]);
        assert!(run(&frames).is_empty());
    }
}
