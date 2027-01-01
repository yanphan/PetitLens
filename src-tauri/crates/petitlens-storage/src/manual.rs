//! Sessions the user opens and closes by hand.
//!
//! A manual session is a window of time: it counts every catch of its account from
//! `started_at` until the user closes it, or until the play day it started in ends
//! (06:00), whichever comes first. It does not change how catches are grouped into the
//! automatic fishing sessions, so both views stay available. At most one manual session
//! per account is open at a time.

use petitlens_domain::time::{day_bounds, play_time};
use rusqlite::{OptionalExtension, Row, params};

use crate::{FishingFilter, Result, Storage};

/// Why a manual session ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndReason {
    /// The user closed it.
    User,
    /// Its play day ended at 06:00.
    DayEnd,
}

impl EndReason {
    fn as_str(self) -> &'static str {
        match self {
            EndReason::User => "user",
            EndReason::DayEnd => "day_end",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "user" => Some(EndReason::User),
            "day_end" => Some(EndReason::DayEnd),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManualSession {
    pub id: i64,
    pub account_key: String,
    pub label: Option<String>,
    /// Play day it started in.
    pub day_key: String,
    pub started_at: i64,
    /// End of that play day (UTC ms): the latest it can run to.
    pub ends_by: i64,
    pub ended_at: Option<i64>,
    pub end_reason: Option<EndReason>,
}

impl ManualSession {
    pub fn is_open(&self) -> bool {
        self.ended_at.is_none()
    }

    /// The catches it covers: from its start to its end, or to the end of its play day
    /// while it is open.
    pub fn filter(&self) -> FishingFilter {
        FishingFilter {
            account_key: Some(self.account_key.clone()),
            session_id: None,
            from_ms: Some(self.started_at),
            to_ms: Some(self.ended_at.unwrap_or(self.ends_by)),
        }
    }

    /// Wall-clock length in ms, up to `now_ms` while it is open.
    pub fn duration_ms(&self, now_ms: i64) -> i64 {
        let end = self.ended_at.unwrap_or(now_ms.min(self.ends_by));
        (end - self.started_at).max(0)
    }
}

const COLUMNS: &str = "id, account_key, label, day_key, started_at, ends_by, ended_at, end_reason";

fn from_row(r: &Row<'_>) -> rusqlite::Result<ManualSession> {
    Ok(ManualSession {
        id: r.get(0)?,
        account_key: r.get(1)?,
        label: r.get(2)?,
        day_key: r.get(3)?,
        started_at: r.get(4)?,
        ends_by: r.get(5)?,
        ended_at: r.get(6)?,
        end_reason: r
            .get::<_, Option<String>>(7)?
            .as_deref()
            .and_then(EndReason::parse),
    })
}

impl Storage {
    /// Opens a manual session at `now_ms`. If one is already open (and its day has not
    /// ended) it is returned unchanged with `false`.
    pub fn start_manual_session(
        &self,
        account_key: &str,
        label: Option<&str>,
        now_ms: i64,
        utc_offset_secs: i32,
    ) -> Result<(ManualSession, bool)> {
        if let Some(open) = self.open_manual_session(account_key, now_ms)? {
            return Ok((open, false));
        }
        self.ensure_account(account_key, None, now_ms)?;
        let day_key = play_time(now_ms, utc_offset_secs).day_key;
        let ends_by =
            day_bounds(&day_key, utc_offset_secs).map_or(now_ms + 24 * 3600 * 1000, |(_, end)| end);
        let label = label.map(str::trim).filter(|l| !l.is_empty());
        self.conn.execute(
            "INSERT INTO manual_sessions (account_key, label, day_key, started_at, ends_by)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![account_key, label, day_key, now_ms, ends_by],
        )?;
        let id = self.conn.last_insert_rowid();
        let session = self.manual_session(id)?.expect("row just inserted");
        Ok((session, true))
    }

    /// Closes the open manual session at `now_ms` and returns it, or `None` when none is
    /// open. A session whose day already ended is closed at the day's end instead.
    pub fn stop_manual_session(
        &self,
        account_key: &str,
        now_ms: i64,
    ) -> Result<Option<ManualSession>> {
        let Some(open) = self.open_manual_session(account_key, now_ms)? else {
            return Ok(None);
        };
        self.conn.execute(
            "UPDATE manual_sessions SET ended_at = ?2, end_reason = ?3 WHERE id = ?1",
            params![
                open.id,
                now_ms.max(open.started_at),
                EndReason::User.as_str()
            ],
        )?;
        self.manual_session(open.id)
    }

    /// The account's open manual session at `now_ms`. Sessions whose play day has ended
    /// are closed first, at the end of that day.
    pub fn open_manual_session(
        &self,
        account_key: &str,
        now_ms: i64,
    ) -> Result<Option<ManualSession>> {
        self.conn.execute(
            "UPDATE manual_sessions SET ended_at = ends_by, end_reason = ?3
             WHERE account_key = ?1 AND ended_at IS NULL AND ends_by <= ?2",
            params![account_key, now_ms, EndReason::DayEnd.as_str()],
        )?;
        let sql = format!(
            "SELECT {COLUMNS} FROM manual_sessions
             WHERE account_key = ?1 AND ended_at IS NULL
             ORDER BY started_at DESC LIMIT 1"
        );
        Ok(self
            .conn
            .query_row(&sql, params![account_key], from_row)
            .optional()?)
    }

    pub fn manual_session(&self, id: i64) -> Result<Option<ManualSession>> {
        let sql = format!("SELECT {COLUMNS} FROM manual_sessions WHERE id = ?1");
        Ok(self
            .conn
            .query_row(&sql, params![id], from_row)
            .optional()?)
    }

    /// Manual sessions, latest first. Call [`Storage::open_manual_session`] first to close
    /// any whose day has ended.
    pub fn manual_sessions(
        &self,
        account_key: Option<&str>,
        limit: u32,
    ) -> Result<Vec<ManualSession>> {
        let sql = format!(
            "SELECT {COLUMNS} FROM manual_sessions
             WHERE ?1 IS NULL OR account_key = ?1
             ORDER BY started_at DESC LIMIT ?2"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![account_key, limit], from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::EndReason;
    use crate::{DEFAULT_ACCOUNT, Storage};
    use petitlens_domain::time::day_bounds;

    const UTC7: i32 = 7 * 3600;
    const MIN: i64 = 60_000;

    fn storage() -> Storage {
        let mut s = Storage::open_in_memory().unwrap();
        s.sync_catalog(
            r#"{"version":"t","items":[
                {"id":1,"name_vi":"Cá Vàng","category":"fish","rarity":3,"price":100},
                {"id":3,"name_vi":"Cá Thường","category":"fish","rarity":0,"price":15}
            ]}"#,
        )
        .unwrap();
        s
    }

    fn day() -> (i64, i64) {
        day_bounds("2026-12-30", UTC7).unwrap()
    }

    #[test]
    fn counts_only_catches_inside_the_window_across_auto_sessions() {
        let mut s = storage();
        let (start, _) = day();
        let t0 = start + 10 * 3600 * 1000; // 16:00 local
        s.record_catch(DEFAULT_ACCOUNT, 3, t0 - 5 * MIN, UTC7)
            .unwrap();
        let (m, started) = s
            .start_manual_session(DEFAULT_ACCOUNT, Some(" khách A "), t0, UTC7)
            .unwrap();
        assert!(started);
        assert_eq!(m.label.as_deref(), Some("khách A"));
        assert_eq!(m.day_key, "2026-12-30");
        // Two catches, then a 20 minute break (a new automatic session), then one more.
        s.record_catch(DEFAULT_ACCOUNT, 1, t0 + MIN, UTC7).unwrap();
        s.record_catch(DEFAULT_ACCOUNT, 3, t0 + 2 * MIN, UTC7)
            .unwrap();
        s.record_catch(DEFAULT_ACCOUNT, 3, t0 + 22 * MIN, UTC7)
            .unwrap();

        let (again, started) = s
            .start_manual_session(DEFAULT_ACCOUNT, None, t0 + 23 * MIN, UTC7)
            .unwrap();
        assert!(!started);
        assert_eq!(again.id, m.id);

        let stopped = s
            .stop_manual_session(DEFAULT_ACCOUNT, t0 + 30 * MIN)
            .unwrap()
            .unwrap();
        assert_eq!(stopped.end_reason, Some(EndReason::User));
        assert_eq!(stopped.duration_ms(t0 + 99 * MIN), 30 * MIN);
        s.record_catch(DEFAULT_ACCOUNT, 1, t0 + 31 * MIN, UTC7)
            .unwrap();

        let sum = s.fishing_summary(&stopped.filter()).unwrap();
        assert_eq!((sum.catches, sum.gold, sum.min_value), (3, 1, 130));
        assert_eq!(sum.sessions, 2);
        let list = s.fishing_catches(&stopped.filter(), 10).unwrap();
        let names: Vec<_> = list.iter().map(|c| c.name_vi.as_str()).collect();
        assert_eq!(names, ["Cá Thường", "Cá Thường", "Cá Vàng"]);
        assert!(
            s.stop_manual_session(DEFAULT_ACCOUNT, t0 + 40 * MIN)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_session_left_open_ends_at_six_and_a_new_one_can_start() {
        let s = storage();
        let (start, end) = day();
        let (m, _) = s
            .start_manual_session(DEFAULT_ACCOUNT, None, end - 30 * MIN, UTC7)
            .unwrap();
        assert_eq!(m.ends_by, end);
        assert_eq!(m.duration_ms(end + 60 * MIN), 30 * MIN);
        assert!(
            s.open_manual_session(DEFAULT_ACCOUNT, end - MIN)
                .unwrap()
                .is_some()
        );

        assert!(
            s.open_manual_session(DEFAULT_ACCOUNT, end + MIN)
                .unwrap()
                .is_none()
        );
        let closed = s.manual_session(m.id).unwrap().unwrap();
        assert_eq!(closed.ended_at, Some(end));
        assert_eq!(closed.end_reason, Some(EndReason::DayEnd));

        let (next, started) = s
            .start_manual_session(DEFAULT_ACCOUNT, None, end + MIN, UTC7)
            .unwrap();
        assert!(started);
        assert_eq!(next.day_key, "2026-12-31");
        assert!(start < next.started_at);
        let all = s.manual_sessions(Some(DEFAULT_ACCOUNT), 10).unwrap();
        assert_eq!(
            all.iter().map(|m| m.id).collect::<Vec<_>>(),
            [next.id, m.id]
        );
    }
}
