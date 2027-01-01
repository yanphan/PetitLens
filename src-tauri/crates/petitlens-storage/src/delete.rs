//! Deleting fishing records: one catch, one automatic session with its catches, one
//! manual session, or everything. `daily_rollup` and the session rows are kept in step.

use petitlens_domain::session::FIRST_CATCH_LEAD_IN_MS;
use rusqlite::{OptionalExtension, Transaction, params};

use crate::{Result, Storage};

impl Storage {
    /// Deletes one catch. Its session is shortened to the catches left, or removed when
    /// none are. Returns `false` when there is no such catch.
    pub fn delete_catch(&mut self, event_id: i64) -> Result<bool> {
        let tx = self.conn.transaction()?;
        let row: Option<(i64, String, String, i64)> = tx
            .query_row(
                "SELECT e.session_id, s.account_key, e.day_key, e.item_id
                 FROM item_events e JOIN sessions s ON s.id = e.session_id
                 WHERE e.id = ?1 AND e.source = 'catch'",
                params![event_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((session_id, account, day_key, item_id)) = row else {
            return Ok(false);
        };
        tx.execute("DELETE FROM item_events WHERE id = ?1", params![event_id])?;
        take_from_rollup(&tx, &account, &day_key, item_id, 1)?;
        refresh_session(&tx, session_id)?;
        tx.commit()?;
        Ok(true)
    }

    /// Deletes an automatic fishing session and all its catches. Returns how many catches
    /// were deleted.
    pub fn delete_fishing_session(&mut self, session_id: i64) -> Result<usize> {
        let tx = self.conn.transaction()?;
        let counts: Vec<(String, String, i64, i64)> = {
            let mut stmt = tx.prepare(
                "SELECT s.account_key, e.day_key, e.item_id, COUNT(*)
                 FROM item_events e JOIN sessions s ON s.id = e.session_id
                 WHERE e.session_id = ?1 AND e.source = 'catch'
                 GROUP BY s.account_key, e.day_key, e.item_id",
            )?;
            let rows = stmt.query_map(params![session_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        for (account, day_key, item_id, n) in &counts {
            take_from_rollup(&tx, account, day_key, *item_id, *n)?;
        }
        let deleted = tx.execute(
            "DELETE FROM item_events WHERE session_id = ?1 AND source = 'catch'",
            params![session_id],
        )?;
        refresh_session(&tx, session_id)?;
        tx.commit()?;
        Ok(deleted)
    }

    /// Deletes a manual session. Its catches stay: they still count for their day and
    /// automatic session. Returns `false` when there is no such session.
    pub fn delete_manual_session(&self, id: i64) -> Result<bool> {
        Ok(self
            .conn
            .execute("DELETE FROM manual_sessions WHERE id = ?1", params![id])?
            > 0)
    }

    /// Deletes every catch, automatic session and manual session, with their totals.
    /// Settings and the catalog stay.
    pub fn delete_all_fishing(&mut self) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute_batch(
            "DELETE FROM item_events WHERE source = 'catch';
             DELETE FROM sessions WHERE kind = 'fishing'
                AND id NOT IN (SELECT session_id FROM item_events);
             DELETE FROM daily_rollup;
             DELETE FROM manual_sessions;",
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn take_from_rollup(
    tx: &Transaction<'_>,
    account: &str,
    day_key: &str,
    item_id: i64,
    n: i64,
) -> Result<()> {
    tx.execute(
        "UPDATE daily_rollup SET qty = qty - ?4
         WHERE account_key = ?1 AND day_key = ?2 AND item_id = ?3",
        params![account, day_key, item_id, n],
    )?;
    tx.execute(
        "DELETE FROM daily_rollup
         WHERE account_key = ?1 AND day_key = ?2 AND item_id = ?3 AND qty <= 0",
        params![account, day_key, item_id],
    )?;
    Ok(())
}

/// Recomputes a session's start, end and active time from the catches it has left, the
/// way recording builds them (lead-in for the first catch, then each gap), or removes
/// the session when it has none.
fn refresh_session(tx: &Transaction<'_>, session_id: i64) -> Result<()> {
    let times: Vec<i64> = {
        let mut stmt = tx.prepare(
            "SELECT captured_at FROM item_events WHERE session_id = ?1 ORDER BY captured_at, id",
        )?;
        let rows = stmt.query_map(params![session_id], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let (Some(&first), Some(&last)) = (times.first(), times.last()) else {
        tx.execute("DELETE FROM sessions WHERE id = ?1", params![session_id])?;
        return Ok(());
    };
    let active_secs =
        FIRST_CATCH_LEAD_IN_MS / 1000 + times.windows(2).map(|w| (w[1] - w[0]) / 1000).sum::<i64>();
    tx.execute(
        "UPDATE sessions SET started_at = ?2, ended_at = ?3, active_secs = ?4 WHERE id = ?1",
        params![session_id, first, last, active_secs],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{DEFAULT_ACCOUNT, FishingFilter, Storage};
    use petitlens_domain::time::day_bounds;

    const UTC7: i32 = 7 * 3600;
    const NORMAL: i64 = 3;
    const PURPLE: i64 = 2;

    fn storage() -> Storage {
        let mut s = Storage::open_in_memory().unwrap();
        s.sync_catalog(
            r#"{"version":"t","items":[
                {"id":2,"name_vi":"Cá Tím","category":"fish","rarity":2,"price":40,"fish_soup":true},
                {"id":3,"name_vi":"Cá Thường","category":"fish","rarity":0,"price":15,"fish_soup":true}
            ]}"#,
        )
        .unwrap();
        s
    }

    fn at(h: i64, m: i64, sec: i64) -> i64 {
        let (start, _) = day_bounds("2026-12-30", UTC7).unwrap();
        start + ((h - 6) * 3600 + m * 60 + sec) * 1000
    }

    fn all() -> FishingFilter {
        FishingFilter::default()
    }

    fn rollup(s: &Storage) -> i64 {
        s.fishing_by_day(DEFAULT_ACCOUNT, "2026-01-01", "2027-12-31")
            .unwrap()
            .iter()
            .map(|d| d.catches)
            .sum()
    }

    #[test]
    fn deleting_a_catch_shortens_its_session_and_the_day_total() {
        let mut s = storage();
        let a = DEFAULT_ACCOUNT;
        let r1 = s.record_catch(a, NORMAL, at(21, 0, 0), UTC7).unwrap();
        s.record_catch(a, PURPLE, at(21, 0, 40), UTC7).unwrap();
        let r3 = s.record_catch(a, NORMAL, at(21, 1, 0), UTC7).unwrap();

        assert!(s.delete_catch(r3.event_id).unwrap());
        assert!(!s.delete_catch(r3.event_id).unwrap());
        let sum = s.fishing_summary(&all()).unwrap();
        assert_eq!((sum.catches, sum.normal, sum.purple), (2, 1, 1));
        assert_eq!(rollup(&s), 2);
        let session = &s.fishing_sessions(None, 5).unwrap()[0];
        assert_eq!(
            (session.started_at, session.ended_at),
            (at(21, 0, 0), at(21, 0, 40))
        );
        assert_eq!(session.active_secs, 30 + 40);

        assert!(s.delete_catch(r1.event_id).unwrap());
        let session = &s.fishing_sessions(None, 5).unwrap()[0];
        assert_eq!(
            (session.started_at, session.active_secs),
            (at(21, 0, 40), 30)
        );
    }

    #[test]
    fn deleting_the_last_catch_or_a_session_removes_the_session() {
        let mut s = storage();
        let a = DEFAULT_ACCOUNT;
        let r1 = s.record_catch(a, NORMAL, at(8, 0, 0), UTC7).unwrap();
        let r2 = s.record_catch(a, NORMAL, at(9, 0, 0), UTC7).unwrap();
        s.record_catch(a, PURPLE, at(9, 0, 30), UTC7).unwrap();
        assert_ne!(r1.session_id, r2.session_id);

        assert!(s.delete_catch(r1.event_id).unwrap());
        assert_eq!(s.fishing_sessions(None, 5).unwrap().len(), 1);

        assert_eq!(s.delete_fishing_session(r2.session_id).unwrap(), 2);
        assert!(s.fishing_sessions(None, 5).unwrap().is_empty());
        assert_eq!(s.fishing_summary(&all()).unwrap().catches, 0);
        assert_eq!(rollup(&s), 0);
    }

    #[test]
    fn deleting_a_manual_session_keeps_its_catches_and_all_clears_everything() {
        let mut s = storage();
        let a = DEFAULT_ACCOUNT;
        let (m, _) = s
            .start_manual_session(a, Some("Khách A"), at(10, 0, 0), UTC7)
            .unwrap();
        s.record_catch(a, NORMAL, at(10, 1, 0), UTC7).unwrap();
        assert!(s.delete_manual_session(m.id).unwrap());
        assert!(s.manual_session(m.id).unwrap().is_none());
        assert_eq!(s.fishing_summary(&all()).unwrap().catches, 1);

        s.start_manual_session(a, None, at(11, 0, 0), UTC7).unwrap();
        s.delete_all_fishing().unwrap();
        assert_eq!(s.fishing_summary(&all()).unwrap().catches, 0);
        assert!(s.fishing_sessions(None, 5).unwrap().is_empty());
        assert!(s.manual_sessions(None, 5).unwrap().is_empty());
        assert_eq!(rollup(&s), 0);
    }
}
