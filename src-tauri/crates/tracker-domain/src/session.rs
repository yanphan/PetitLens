//! How catches are grouped into fishing sessions, and how long a session was active.
//!
//! A fishing session starts at its first catch and goes on while catches keep coming:
//! catches are usually 12-45 s apart, so a gap over [`FISHING_SESSION_GAP_MS`] (the
//! player went to do something else) or the 06:00 day change starts a new session.
//!
//! The app only sees catches, not the cast before them, so active time is estimated:
//! the gaps between catches of the session plus [`FIRST_CATCH_LEAD_IN_MS`] for the
//! time spent on the first fish. Fish per hour is catches over that time.

/// Longest gap between two catches of one session.
pub const FISHING_SESSION_GAP_MS: i64 = 5 * 60 * 1000;
/// Time credited for landing the first fish of a session.
pub const FIRST_CATCH_LEAD_IN_MS: i64 = 30 * 1000;

/// What a new catch does to the latest session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionStep {
    /// The catch extends the session; its active time grows by `active_ms`.
    Continue { active_ms: i64 },
    /// The catch starts a new session with `active_ms` of active time.
    Start { active_ms: i64 },
}

/// `last` is the latest session's last catch time and play day, if there is one.
pub fn next_step(last: Option<(i64, &str)>, now_ms: i64, now_day: &str) -> SessionStep {
    match last {
        Some((last_ms, last_day))
            if last_day == now_day
                && now_ms >= last_ms
                && now_ms - last_ms <= FISHING_SESSION_GAP_MS =>
        {
            SessionStep::Continue {
                active_ms: now_ms - last_ms,
            }
        }
        _ => SessionStep::Start {
            active_ms: FIRST_CATCH_LEAD_IN_MS,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{FIRST_CATCH_LEAD_IN_MS, SessionStep, next_step};

    #[test]
    fn close_catches_continue_the_session() {
        assert_eq!(
            next_step(Some((1_000, "2026-12-30")), 31_000, "2026-12-30"),
            SessionStep::Continue { active_ms: 30_000 }
        );
    }

    #[test]
    fn long_breaks_day_changes_and_first_catches_start_one() {
        let start = SessionStep::Start {
            active_ms: FIRST_CATCH_LEAD_IN_MS,
        };
        assert_eq!(next_step(None, 0, "2026-12-30"), start);
        assert_eq!(
            next_step(Some((0, "2026-12-30")), 6 * 60_000, "2026-12-30"),
            start
        );
        assert_eq!(
            next_step(Some((0, "2026-12-29")), 10_000, "2026-12-30"),
            start
        );
        // A clock that went backwards does not produce negative time.
        assert_eq!(
            next_step(Some((50_000, "2026-12-30")), 10_000, "2026-12-30"),
            start
        );
    }
}
