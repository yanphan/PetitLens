//! Fishing catches: recording them into sessions, and the totals the Fishing screen shows.
//!
//! Each catch is one `item_events` row with `source = 'catch'`, in a `sessions` row of
//! `kind = 'fishing'` chosen by [`petitlens_domain::session::next_step`], and adds one to
//! `daily_rollup` in the same transaction. Values are minimum sell prices (1 star).

use std::io::Write;

use petitlens_domain::pricing::{PriceMode, PricedFish, StarWeights, Valuation, value};
use petitlens_domain::session::{SessionStep, next_step};
use petitlens_domain::time::play_time;
use rusqlite::{OptionalExtension, Transaction, params};

use crate::{Result, Storage};

/// `app_settings` key holding the [`PriceMode`] used for fishing values, as text.
pub const FISHING_PRICE_MODE_KEY: &str = "fishing_price_mode";

/// Account used until a UID has been read and confirmed.
pub const DEFAULT_ACCOUNT: &str = "default";

/// What [`Storage::record_catch`] wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatchRecord {
    pub event_id: i64,
    pub session_id: i64,
    pub new_session: bool,
}

/// Which catches a query covers. Empty fields do not filter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FishingFilter {
    pub account_key: Option<String>,
    pub session_id: Option<i64>,
    /// UTC milliseconds, inclusive.
    pub from_ms: Option<i64>,
    /// UTC milliseconds, exclusive.
    pub to_ms: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FishingSummary {
    pub catches: i64,
    pub gold: i64,
    pub purple: i64,
    pub normal: i64,
    /// Sum of minimum (1-star) prices.
    pub min_value: i64,
    pub species: i64,
    /// Sessions with a catch in the filter, and their active time.
    pub sessions: i64,
    pub active_secs: i64,
}

impl FishingSummary {
    pub fn fish_per_hour(&self) -> Option<f64> {
        (self.active_secs > 0).then_some(self.catches as f64 * 3600.0 / self.active_secs as f64)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeciesRow {
    pub item_id: i64,
    pub name_vi: String,
    pub rarity: Option<i64>,
    pub catches: i64,
    pub min_value: i64,
    /// 1-star price of one fish.
    pub price: Option<i64>,
    /// Súp Cá Theo Mùa accepts it.
    pub fish_soup: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayRow {
    pub day_key: String,
    pub catches: i64,
    pub min_value: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionRow {
    pub id: i64,
    pub account_key: String,
    pub day_key: String,
    pub started_at: i64,
    pub ended_at: i64,
    pub active_secs: i64,
    pub catches: i64,
    pub min_value: i64,
}

/// One caught fish, as the catch list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatchRow {
    pub event_id: i64,
    pub captured_at: i64,
    pub day_key: String,
    pub session_id: i64,
    pub item_id: i64,
    pub name_vi: String,
    pub rarity: Option<i64>,
    pub min_price: Option<i64>,
}

/// `WHERE` clause and parameters for a filter over `item_events e JOIN sessions s`.
fn where_clause(filter: &FishingFilter) -> (String, Vec<rusqlite::types::Value>) {
    use rusqlite::types::Value;
    let mut sql = String::from("e.source = 'catch'");
    let mut args = Vec::new();
    if let Some(account) = &filter.account_key {
        sql.push_str(" AND s.account_key = ?");
        args.push(Value::Text(account.clone()));
    }
    if let Some(id) = filter.session_id {
        sql.push_str(" AND e.session_id = ?");
        args.push(Value::Integer(id));
    }
    if let Some(from) = filter.from_ms {
        sql.push_str(" AND e.captured_at >= ?");
        args.push(Value::Integer(from));
    }
    if let Some(to) = filter.to_ms {
        sql.push_str(" AND e.captured_at < ?");
        args.push(Value::Integer(to));
    }
    (sql, args)
}

impl Storage {
    /// Adds the account if it is new; fills its UID when one is given.
    pub fn ensure_account(&self, account_key: &str, uid: Option<&str>, now_ms: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO accounts (account_key, uid, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(account_key) DO UPDATE SET uid = COALESCE(excluded.uid, uid)",
            params![account_key, uid, now_ms],
        )?;
        Ok(())
    }

    /// Records one caught fish at `captured_at` (UTC ms) for local time `utc_offset_secs`
    /// ahead of UTC.
    pub fn record_catch(
        &mut self,
        account_key: &str,
        item_id: i64,
        captured_at: i64,
        utc_offset_secs: i32,
    ) -> Result<CatchRecord> {
        let tx = self.conn.transaction()?;
        let record = insert_catch(&tx, account_key, item_id, captured_at, utc_offset_secs)?;
        tx.commit()?;
        Ok(record)
    }

    /// Records several catches in one transaction, in the order given.
    pub fn record_catches(
        &mut self,
        account_key: &str,
        catches: &[(i64, i64)],
        utc_offset_secs: i32,
    ) -> Result<Vec<CatchRecord>> {
        let tx = self.conn.transaction()?;
        let mut out = Vec::with_capacity(catches.len());
        for &(item_id, captured_at) in catches {
            out.push(insert_catch(
                &tx,
                account_key,
                item_id,
                captured_at,
                utc_offset_secs,
            )?);
        }
        tx.commit()?;
        Ok(out)
    }

    pub fn fishing_summary(&self, filter: &FishingFilter) -> Result<FishingSummary> {
        let (cond, args) = where_clause(filter);
        let sql = format!(
            "SELECT COUNT(*),
                    COALESCE(SUM(i.rarity = 3), 0),
                    COALESCE(SUM(i.rarity = 2), 0),
                    COALESCE(SUM(COALESCE(i.rarity, 0) NOT IN (2, 3)), 0),
                    COALESCE(SUM(e.qty * COALESCE(i.price, 0)), 0),
                    COUNT(DISTINCT e.item_id),
                    COUNT(DISTINCT e.session_id)
             FROM item_events e JOIN sessions s ON s.id = e.session_id
                  JOIN items i ON i.id = e.item_id
             WHERE {cond}"
        );
        let mut summary =
            self.conn
                .query_row(&sql, rusqlite::params_from_iter(args.iter()), |r| {
                    Ok(FishingSummary {
                        catches: r.get(0)?,
                        gold: r.get(1)?,
                        purple: r.get(2)?,
                        normal: r.get(3)?,
                        min_value: r.get(4)?,
                        species: r.get(5)?,
                        sessions: r.get(6)?,
                        active_secs: 0,
                    })
                })?;
        let sql = format!(
            "SELECT COALESCE(SUM(active_secs), 0) FROM sessions WHERE id IN (
                SELECT DISTINCT e.session_id
                FROM item_events e JOIN sessions s ON s.id = e.session_id
                WHERE {cond})"
        );
        summary.active_secs =
            self.conn
                .query_row(&sql, rusqlite::params_from_iter(args.iter()), |r| r.get(0))?;
        Ok(summary)
    }

    /// Species caught, most caught first; ties put rarer species first.
    pub fn fishing_by_species(&self, filter: &FishingFilter) -> Result<Vec<SpeciesRow>> {
        let (cond, args) = where_clause(filter);
        let sql = format!(
            "SELECT e.item_id, i.name_vi, i.rarity, SUM(e.qty),
                    SUM(e.qty * COALESCE(i.price, 0)), i.price, COALESCE(i.fish_soup, 0)
             FROM item_events e JOIN sessions s ON s.id = e.session_id
                  JOIN items i ON i.id = e.item_id
             WHERE {cond}
             GROUP BY e.item_id
             ORDER BY SUM(e.qty) DESC, COALESCE(i.rarity, 0) DESC, i.name_vi"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |r| {
            Ok(SpeciesRow {
                item_id: r.get(0)?,
                name_vi: r.get(1)?,
                rarity: r.get(2)?,
                catches: r.get(3)?,
                min_value: r.get(4)?,
                price: r.get(5)?,
                fish_soup: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Catches per play day from `from_day` to `to_day` (inclusive, `YYYY-MM-DD`),
    /// read from `daily_rollup`. Days without catches are left out.
    pub fn fishing_by_day(
        &self,
        account_key: &str,
        from_day: &str,
        to_day: &str,
    ) -> Result<Vec<DayRow>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT d.day_key, SUM(d.qty), SUM(d.qty * COALESCE(i.price, 0))
             FROM daily_rollup d JOIN items i ON i.id = d.item_id
             WHERE d.account_key = ?1 AND d.day_key BETWEEN ?2 AND ?3 AND i.category = 'fish'
             GROUP BY d.day_key ORDER BY d.day_key",
        )?;
        let rows = stmt.query_map(params![account_key, from_day, to_day], |r| {
            Ok(DayRow {
                day_key: r.get(0)?,
                catches: r.get(1)?,
                min_value: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Catches per hour of the play day: index 0 is 06:00-06:59, 23 is 05:00-05:59.
    pub fn fishing_by_cycle_hour(&self, filter: &FishingFilter) -> Result<[i64; 24]> {
        let (cond, args) = where_clause(filter);
        let sql = format!(
            "SELECT e.cycle_hour, SUM(e.qty)
             FROM item_events e JOIN sessions s ON s.id = e.session_id
             WHERE {cond} GROUP BY e.cycle_hour"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut hours = [0i64; 24];
        let mut rows = stmt.query(rusqlite::params_from_iter(args.iter()))?;
        while let Some(row) = rows.next()? {
            let hour: i64 = row.get(0)?;
            if let Some(slot) = hours.get_mut(hour as usize) {
                *slot = row.get(1)?;
            }
        }
        Ok(hours)
    }

    /// Fishing sessions, latest first.
    pub fn fishing_sessions(
        &self,
        account_key: Option<&str>,
        limit: u32,
    ) -> Result<Vec<SessionRow>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT s.id, s.account_key, s.day_key, s.started_at, s.ended_at, s.active_secs,
                    COUNT(e.id), COALESCE(SUM(e.qty * COALESCE(i.price, 0)), 0)
             FROM sessions s
                  LEFT JOIN item_events e ON e.session_id = s.id AND e.source = 'catch'
                  LEFT JOIN items i ON i.id = e.item_id
             WHERE s.kind = 'fishing' AND (?1 IS NULL OR s.account_key = ?1)
             GROUP BY s.id ORDER BY s.ended_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![account_key, limit], |r| {
            Ok(SessionRow {
                id: r.get(0)?,
                account_key: r.get(1)?,
                day_key: r.get(2)?,
                started_at: r.get(3)?,
                ended_at: r.get(4)?,
                active_secs: r.get(5)?,
                catches: r.get(6)?,
                min_value: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The filter's catches grouped by species, priced for [`petitlens_domain::pricing::value`].
    pub fn fishing_priced(&self, filter: &FishingFilter) -> Result<Vec<PricedFish>> {
        let (cond, args) = where_clause(filter);
        let sql = format!(
            "SELECT COALESCE(i.price, 0), i.rarity, COALESCE(i.fish_soup, 0), SUM(e.qty)
             FROM item_events e JOIN sessions s ON s.id = e.session_id
                  JOIN items i ON i.id = e.item_id
             WHERE {cond} GROUP BY e.item_id"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |r| {
            Ok(PricedFish {
                price: r.get(0)?,
                rarity: r.get(1)?,
                fish_soup: r.get(2)?,
                count: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// What the filter's catches are worth under `mode`, at the default (assumed) star mix.
    pub fn fishing_value(&self, filter: &FishingFilter, mode: PriceMode) -> Result<Valuation> {
        Ok(value(
            &self.fishing_priced(filter)?,
            mode,
            StarWeights::default(),
        ))
    }

    /// The saved price mode; [`PriceMode::Raw`] when none (or an unknown one) is saved.
    pub fn fishing_price_mode(&self) -> Result<PriceMode> {
        Ok(self
            .setting(FISHING_PRICE_MODE_KEY)?
            .and_then(|v| v.as_str().and_then(|s| s.parse().ok()))
            .unwrap_or_default())
    }

    pub fn set_fishing_price_mode(&self, mode: PriceMode) -> Result<()> {
        self.set_setting(FISHING_PRICE_MODE_KEY, &mode.to_string().into())
    }

    /// Time of the filter's oldest catch.
    pub fn fishing_catches_oldest(&self, filter: &FishingFilter) -> Result<Option<i64>> {
        let (cond, args) = where_clause(filter);
        let sql = format!(
            "SELECT MIN(e.captured_at) FROM item_events e JOIN sessions s ON s.id = e.session_id
             WHERE {cond}"
        );
        Ok(self
            .conn
            .query_row(&sql, rusqlite::params_from_iter(args.iter()), |r| r.get(0))?)
    }

    /// The filter's catches one by one, newest first, at most `limit` of them.
    pub fn fishing_catches(&self, filter: &FishingFilter, limit: u32) -> Result<Vec<CatchRow>> {
        let (cond, mut args) = where_clause(filter);
        let sql = format!(
            "SELECT e.id, e.captured_at, e.day_key, e.session_id, e.item_id, i.name_vi,
                    i.rarity, i.price
             FROM item_events e JOIN sessions s ON s.id = e.session_id
                  JOIN items i ON i.id = e.item_id
             WHERE {cond} ORDER BY e.captured_at DESC, e.id DESC LIMIT ?"
        );
        args.push(rusqlite::types::Value::Integer(i64::from(limit)));
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(args.iter()), |r| {
            Ok(CatchRow {
                event_id: r.get(0)?,
                captured_at: r.get(1)?,
                day_key: r.get(2)?,
                session_id: r.get(3)?,
                item_id: r.get(4)?,
                name_vi: r.get(5)?,
                rarity: r.get(6)?,
                min_price: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Writes the filter's catches as CSV, oldest first:
    /// `captured_at_ms,day_key,session_id,account_key,item_id,name_vi,rarity,min_price`.
    pub fn export_catches_csv(
        &self,
        filter: &FishingFilter,
        out: &mut impl Write,
    ) -> Result<usize> {
        let (cond, args) = where_clause(filter);
        let sql = format!(
            "SELECT e.captured_at, e.day_key, e.session_id, s.account_key, e.item_id,
                    i.name_vi, i.rarity, i.price
             FROM item_events e JOIN sessions s ON s.id = e.session_id
                  JOIN items i ON i.id = e.item_id
             WHERE {cond} ORDER BY e.captured_at, e.id"
        );
        let io = |e: std::io::Error| crate::Error::Io(e);
        writeln!(
            out,
            "captured_at_ms,day_key,session_id,account_key,item_id,name_vi,rarity,min_price"
        )
        .map_err(io)?;
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(rusqlite::params_from_iter(args.iter()))?;
        let mut count = 0;
        while let Some(r) = rows.next()? {
            let opt = |v: Option<i64>| v.map_or(String::new(), |v| v.to_string());
            writeln!(
                out,
                "{},{},{},{},{},{},{},{}",
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                csv_field(&r.get::<_, String>(3)?),
                r.get::<_, i64>(4)?,
                csv_field(&r.get::<_, String>(5)?),
                opt(r.get(6)?),
                opt(r.get(7)?),
            )
            .map_err(io)?;
            count += 1;
        }
        Ok(count)
    }
}

fn csv_field(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

fn insert_catch(
    tx: &Transaction<'_>,
    account_key: &str,
    item_id: i64,
    captured_at: i64,
    utc_offset_secs: i32,
) -> Result<CatchRecord> {
    let play = play_time(captured_at, utc_offset_secs);
    tx.execute(
        "INSERT INTO accounts (account_key, created_at) VALUES (?1, ?2)
         ON CONFLICT(account_key) DO NOTHING",
        params![account_key, captured_at],
    )?;
    let latest: Option<(i64, i64, String)> = tx
        .prepare_cached(
            "SELECT id, ended_at, day_key FROM sessions
             WHERE account_key = ?1 AND kind = 'fishing'
             ORDER BY ended_at DESC, id DESC LIMIT 1",
        )?
        .query_row(params![account_key], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?;
    let step = next_step(
        latest
            .as_ref()
            .map(|(_, ended, day)| (*ended, day.as_str())),
        captured_at,
        &play.day_key,
    );
    let (session_id, new_session) = match (step, latest) {
        (SessionStep::Continue { active_ms }, Some((id, _, _))) => {
            tx.prepare_cached(
                "UPDATE sessions SET ended_at = ?2, active_secs = active_secs + ?3 WHERE id = ?1",
            )?
            .execute(params![id, captured_at, active_ms / 1000])?;
            (id, false)
        }
        (step, _) => {
            let active_ms = match step {
                SessionStep::Start { active_ms } | SessionStep::Continue { active_ms } => active_ms,
            };
            tx.prepare_cached(
                "INSERT INTO sessions (account_key, kind, day_key, started_at, ended_at, active_secs)
                 VALUES (?1, 'fishing', ?2, ?3, ?3, ?4)",
            )?
            .execute(params![account_key, play.day_key, captured_at, active_ms / 1000])?;
            (tx.last_insert_rowid(), true)
        }
    };
    tx.prepare_cached(
        "INSERT INTO item_events (session_id, item_id, qty, source, captured_at, day_key, cycle_hour)
         VALUES (?1, ?2, 1, 'catch', ?3, ?4, ?5)",
    )?
    .execute(params![session_id, item_id, captured_at, play.day_key, play.cycle_hour])?;
    let event_id = tx.last_insert_rowid();
    tx.prepare_cached(
        "INSERT INTO daily_rollup (account_key, day_key, item_id, qty) VALUES (?1, ?2, ?3, 1)
         ON CONFLICT(account_key, day_key, item_id) DO UPDATE SET qty = qty + 1",
    )?
    .execute(params![account_key, play.day_key, item_id])?;
    Ok(CatchRecord {
        event_id,
        session_id,
        new_session,
    })
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT_ACCOUNT, FishingFilter};
    use crate::Storage;
    use petitlens_domain::time::day_bounds;
    use std::time::Instant;

    const UTC7: i32 = 7 * 3600;
    const GOLD: i64 = 1;
    const PURPLE: i64 = 2;
    const NORMAL: i64 = 3;

    fn storage() -> Storage {
        let mut s = Storage::open_in_memory().unwrap();
        s.sync_catalog(
            r#"{"version":"t","items":[
                {"id":1,"name_vi":"Cá Vàng, Lớn","category":"fish","rarity":3,"price":100,"fish_soup":false},
                {"id":2,"name_vi":"Cá Tím","category":"fish","rarity":2,"price":40,"fish_soup":true},
                {"id":3,"name_vi":"Cá Thường","category":"fish","rarity":0,"price":15,"fish_soup":true},
                {"id":4,"name_vi":"Quặng Sắt","category":"material","rarity":1,"price":5}
            ]}"#,
        )
        .unwrap();
        s
    }

    /// UTC ms of `hh:mm:ss` local (UTC+7) on play day 2026-12-30 (from 06:00).
    fn at(h: i64, m: i64, sec: i64) -> i64 {
        let (start, _) = day_bounds("2026-12-30", UTC7).unwrap();
        let since_six = ((h - 6).rem_euclid(24) * 3600 + m * 60 + sec) * 1000;
        start + since_six
    }

    #[test]
    fn catches_are_grouped_into_sessions_by_gap() {
        let mut s = storage();
        let a = DEFAULT_ACCOUNT;
        let r1 = s.record_catch(a, NORMAL, at(21, 0, 0), UTC7).unwrap();
        let r2 = s.record_catch(a, PURPLE, at(21, 0, 30), UTC7).unwrap();
        let r3 = s.record_catch(a, NORMAL, at(21, 1, 0), UTC7).unwrap();
        // Ten minutes off, then fishing again.
        let r4 = s.record_catch(a, GOLD, at(21, 11, 0), UTC7).unwrap();
        assert!(r1.new_session && !r2.new_session && !r3.new_session && r4.new_session);
        assert_eq!(r1.session_id, r3.session_id);
        assert_ne!(r3.session_id, r4.session_id);

        let sessions = s.fishing_sessions(None, 10).unwrap();
        assert_eq!(sessions.len(), 2);
        let (latest, first) = (&sessions[0], &sessions[1]);
        assert_eq!(
            (latest.catches, latest.active_secs, latest.min_value),
            (1, 30, 100)
        );
        // 30 s lead-in plus two 30 s gaps.
        assert_eq!(
            (first.catches, first.active_secs, first.min_value),
            (3, 90, 70)
        );
        assert_eq!(first.day_key, "2026-12-30");
    }

    #[test]
    fn the_six_oclock_day_change_ends_a_session() {
        let mut s = storage();
        let before = s
            .record_catch(DEFAULT_ACCOUNT, NORMAL, at(5, 59, 30), UTC7)
            .unwrap();
        let after = s
            .record_catch(DEFAULT_ACCOUNT, NORMAL, at(5, 59, 30) + 60_000, UTC7)
            .unwrap();
        assert!(after.new_session);
        assert_ne!(before.session_id, after.session_id);
        let days = s
            .fishing_by_day(DEFAULT_ACCOUNT, "2026-12-30", "2026-12-31")
            .unwrap();
        assert_eq!(
            days.iter()
                .map(|d| (d.day_key.as_str(), d.catches))
                .collect::<Vec<_>>(),
            [("2026-12-30", 1), ("2026-12-31", 1)]
        );
    }

    #[test]
    fn summary_species_hours_and_filters() {
        let mut s = storage();
        let catches = [
            (GOLD, at(21, 0, 0)),
            (NORMAL, at(21, 0, 20)),
            (NORMAL, at(21, 0, 40)),
            (PURPLE, at(22, 30, 0)),
        ];
        let records = s.record_catches(DEFAULT_ACCOUNT, &catches, UTC7).unwrap();
        let all = s.fishing_summary(&FishingFilter::default()).unwrap();
        assert_eq!(
            (
                all.catches,
                all.gold,
                all.purple,
                all.normal,
                all.species,
                all.sessions
            ),
            (4, 1, 1, 2, 3, 2)
        );
        assert_eq!(all.min_value, 100 + 15 + 15 + 40);
        // Sessions: 30 + 20 + 20 s, and 30 s.
        assert_eq!(all.active_secs, 100);
        assert!((all.fish_per_hour().unwrap() - 144.0).abs() < 1e-9);

        let first = s
            .fishing_summary(&FishingFilter {
                session_id: Some(records[0].session_id),
                ..FishingFilter::default()
            })
            .unwrap();
        assert_eq!((first.catches, first.active_secs), (3, 70));

        let late = s
            .fishing_summary(&FishingFilter {
                from_ms: Some(at(22, 0, 0)),
                ..FishingFilter::default()
            })
            .unwrap();
        assert_eq!((late.catches, late.purple), (1, 1));

        let species = s.fishing_by_species(&FishingFilter::default()).unwrap();
        assert_eq!(
            species
                .iter()
                .map(|r| (r.item_id, r.catches))
                .collect::<Vec<_>>(),
            [(NORMAL, 2), (GOLD, 1), (PURPLE, 1)]
        );
        let hours = s.fishing_by_cycle_hour(&FishingFilter::default()).unwrap();
        assert_eq!((hours[15], hours[16], hours.iter().sum::<i64>()), (3, 1, 4));

        let other = s
            .fishing_summary(&FishingFilter {
                account_key: Some("CN:123456789".into()),
                ..FishingFilter::default()
            })
            .unwrap();
        assert_eq!(other.catches, 0);
        assert_eq!(other.fish_per_hour(), None);
    }

    #[test]
    fn values_catches_raw_or_as_soup_and_keeps_the_mode() {
        use petitlens_domain::pricing::{PriceMode, SoupLevel, SoupScope};
        let mut s = storage();
        for (id, sec) in [(1, 0), (2, 20), (3, 40), (3, 60)] {
            s.record_catch(DEFAULT_ACCOUNT, id, at(16, 0, sec), UTC7)
                .unwrap();
        }
        let all = FishingFilter::default();
        assert_eq!(s.fishing_price_mode().unwrap(), PriceMode::Raw);
        let raw = s.fishing_value(&all, PriceMode::Raw).unwrap();
        assert_eq!((raw.value.min, raw.value.max), (170, 130 + 52 + 2 * 20));
        let soup = PriceMode::FishSoup {
            level: SoupLevel::Level3,
            scope: SoupScope::AllEligible,
        };
        // The gold fish is not accepted; 40 + 15 + 15 cook into one pot, the 15 left over.
        let v = s.fishing_value(&all, soup).unwrap();
        assert_eq!((v.pots, v.sold_raw, v.value.min), (1, 2, 100 + 15 + 63));
        s.set_fishing_price_mode(soup).unwrap();
        assert_eq!(s.fishing_price_mode().unwrap(), soup);
    }

    #[test]
    fn csv_export_quotes_names_with_commas() {
        let mut s = storage();
        s.record_catch(DEFAULT_ACCOUNT, GOLD, at(21, 0, 0), UTC7)
            .unwrap();
        let mut out = Vec::new();
        let n = s
            .export_catches_csv(&FishingFilter::default(), &mut out)
            .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(n, 1);
        assert!(
            text.lines()
                .nth(1)
                .unwrap()
                .contains(",\"Cá Vàng, Lớn\",3,100"),
            "{text}"
        );
    }

    #[test]
    fn accounts_keep_their_uid() {
        let s = storage();
        s.ensure_account("CN:123456789", Some("123456789"), 0)
            .unwrap();
        s.ensure_account("CN:123456789", None, 1).unwrap();
        let uid: Option<String> = s
            .conn
            .query_row(
                "SELECT uid FROM accounts WHERE account_key = 'CN:123456789'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(uid.as_deref(), Some("123456789"));
    }

    /// Plan step 4.1 target: 1,000 events written and the daily totals read in under
    /// 20 ms. Runs on a file database in WAL mode, as the app does.
    #[test]
    fn thousand_catches_and_daily_totals_are_fast() {
        let dir = std::env::temp_dir().join(format!("petit-storage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bench.db");
        let _ = std::fs::remove_file(&path);
        let mut s = Storage::open(&path).unwrap();
        s.sync_catalog(
            r#"{"version":"t","items":[
                {"id":1,"name_vi":"A","category":"fish","rarity":3,"price":100},
                {"id":2,"name_vi":"B","category":"fish","rarity":2,"price":40},
                {"id":3,"name_vi":"C","category":"fish","rarity":0,"price":15}
            ]}"#,
        )
        .unwrap();
        // 1,000 catches 25 s apart over about a week of play days.
        let catches: Vec<(i64, i64)> = (0..1000)
            .map(|i| (1 + i % 3, at(6, 0, 0) + i * 600_000))
            .collect();
        let t = Instant::now();
        s.record_catches(DEFAULT_ACCOUNT, &catches, UTC7).unwrap();
        let write_ms = t.elapsed().as_secs_f64() * 1e3;
        let t = Instant::now();
        let days = s
            .fishing_by_day(DEFAULT_ACCOUNT, "2026-12-01", "2027-01-31")
            .unwrap();
        let summary = s.fishing_summary(&FishingFilter::default()).unwrap();
        let query_ms = t.elapsed().as_secs_f64() * 1e3;
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
        println!("write 1000: {write_ms:.1} ms, daily totals + summary: {query_ms:.2} ms");
        assert_eq!(days.iter().map(|d| d.catches).sum::<i64>(), 1000);
        assert_eq!(summary.catches, 1000);
        assert!(query_ms < 20.0, "queries took {query_ms:.2} ms");
        assert!(write_ms < 2000.0, "writes took {write_ms:.1} ms");
    }
}
