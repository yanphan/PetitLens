//! Play days. A play day starts at 06:00 local time, so a catch at 02:00 belongs to
//! the day before; its key is that day's date, `YYYY-MM-DD`.

/// Local hour at which a play day starts.
pub const DAY_START_HOUR: i64 = 6;

const MS_PER_HOUR: i64 = 3_600_000;
const MS_PER_DAY: i64 = 24 * MS_PER_HOUR;

/// Where a moment falls in local play time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayTime {
    /// The play day, `YYYY-MM-DD`.
    pub day_key: String,
    /// Hours since the play day started: 0 is 06:00-06:59, 23 is 05:00-05:59.
    pub cycle_hour: u8,
}

/// The play day and cycle hour of `unix_ms` (UTC milliseconds) for a local time
/// `utc_offset_secs` ahead of UTC (25200 for UTC+7).
pub fn play_time(unix_ms: i64, utc_offset_secs: i32) -> PlayTime {
    let shifted = unix_ms + i64::from(utc_offset_secs) * 1000 - DAY_START_HOUR * MS_PER_HOUR;
    let days = shifted.div_euclid(MS_PER_DAY);
    let cycle_hour = (shifted.rem_euclid(MS_PER_DAY) / MS_PER_HOUR) as u8;
    let (y, m, d) = civil_from_days(days);
    PlayTime {
        day_key: format!("{y:04}-{m:02}-{d:02}"),
        cycle_hour,
    }
}

/// The UTC milliseconds at which play day `day_key` starts and the next one starts.
/// `None` for a malformed key.
pub fn day_bounds(day_key: &str, utc_offset_secs: i32) -> Option<(i64, i64)> {
    let mut parts = day_key.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let start = days_from_civil(y, m, d) * MS_PER_DAY + DAY_START_HOUR * MS_PER_HOUR
        - i64::from(utc_offset_secs) * 1000;
    Some((start, start + MS_PER_DAY))
}

/// Days since 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::{day_bounds, play_time};

    const UTC7: i32 = 7 * 3600;
    /// 2026-12-30 00:00:00 UTC.
    const DEC30_UTC: i64 = 1_798_588_800_000;

    #[test]
    fn day_starts_at_six_local() {
        // 2026-12-30 05:59 UTC+7 is still the 29th; 06:00 is the 30th.
        let t0559 = DEC30_UTC - UTC7 as i64 * 1000 + (5 * 60 + 59) * 60_000;
        let p = play_time(t0559, UTC7);
        assert_eq!((p.day_key.as_str(), p.cycle_hour), ("2026-12-29", 23));
        let p = play_time(t0559 + 60_000, UTC7);
        assert_eq!((p.day_key.as_str(), p.cycle_hour), ("2026-12-30", 0));
    }

    #[test]
    fn cycle_hours_follow_local_time() {
        // 21:30 UTC+7 on the 30th = 14:30 UTC.
        let p = play_time(DEC30_UTC + (14 * 60 + 30) * 60_000, UTC7);
        assert_eq!((p.day_key.as_str(), p.cycle_hour), ("2026-12-30", 15));
    }

    #[test]
    fn bounds_round_trip_across_years_and_leap_days() {
        for key in [
            "2026-12-30",
            "2027-01-01",
            "2028-02-29",
            "2000-03-01",
            "1999-12-31",
        ] {
            let (start, end) = day_bounds(key, UTC7).unwrap();
            assert_eq!(play_time(start, UTC7).day_key, key);
            assert_eq!(play_time(end - 1, UTC7).day_key, key);
            assert_ne!(play_time(end, UTC7).day_key, key);
            assert_eq!(end - start, 86_400_000);
        }
        assert_eq!(day_bounds("2026-13-01", UTC7), None);
        assert_eq!(day_bounds("nope", UTC7), None);
    }
}
