//! Plain-text fishing report, for the command-line tools until the Fishing screen exists.

use std::fmt::Write;

use petitlens_domain::pricing::{Amounts, PriceMode, Valuation};
use petitlens_storage::{EndReason, FishingFilter, ManualSession, Storage};

/// Summary, species ranking, catches per hour of the play day and recent sessions.
pub fn fishing_text(
    storage: &Storage,
    filter: &FishingFilter,
) -> petitlens_storage::Result<String> {
    let s = storage.fishing_summary(filter)?;
    let mut out = String::new();
    let mins = s.active_secs / 60;
    let _ = writeln!(
        out,
        "{} fish ({} gold, {} purple, {} normal), {} species | min. value {} | {} sessions, \
         active {}h{:02}m | {}",
        s.catches,
        s.gold,
        s.purple,
        s.normal,
        s.species,
        s.min_value,
        s.sessions,
        mins / 60,
        mins % 60,
        s.fish_per_hour()
            .map_or("fish/hour -".to_owned(), |f| format!("{f:.1} fish/hour")),
    );
    let mode = storage.fishing_price_mode()?;
    if s.catches > 0 {
        let v = storage.fishing_value(filter, mode)?;
        let _ = writeln!(out, "value: {}", value_text(&v, mode));
    }
    let species = storage.fishing_by_species(filter)?;
    if !species.is_empty() {
        let _ = writeln!(out, "\nspecies:");
        for row in species.iter().take(15) {
            let quality = quality(row.rarity);
            let _ = writeln!(
                out,
                "  {:>3} x {:<28} {:<6} min. value {}",
                row.catches, row.name_vi, quality, row.min_value
            );
        }
        if species.len() > 15 {
            let _ = writeln!(out, "  ... {} more", species.len() - 15);
        }
    }
    let hours = storage.fishing_by_cycle_hour(filter)?;
    if hours.iter().any(|&n| n > 0) {
        let _ = writeln!(out, "\nby hour (play day starts 06:00):");
        for (i, n) in hours.iter().enumerate().filter(|(_, n)| **n > 0) {
            let _ = writeln!(out, "  {:02}:00  {n}", (i + 6) % 24);
        }
    }
    let sessions = storage.fishing_sessions(filter.account_key.as_deref(), 5)?;
    if !sessions.is_empty() {
        let _ = writeln!(out, "\nlatest sessions:");
        for row in sessions {
            let _ = writeln!(
                out,
                "  #{} {}  {} fish  active {}m{:02}s  min. value {}",
                row.id,
                row.day_key,
                row.catches,
                row.active_secs / 60,
                row.active_secs % 60,
                row.min_value
            );
        }
    }
    Ok(out)
}

/// `HH:MM` local time of a UTC ms timestamp.
pub fn clock(unix_ms: i64, utc_offset_secs: i32) -> String {
    let mins = (unix_ms / 1000 + i64::from(utc_offset_secs)).div_euclid(60);
    format!(
        "{:02}:{:02}",
        mins.div_euclid(60).rem_euclid(24),
        mins.rem_euclid(60)
    )
}

fn hours_minutes(ms: i64) -> String {
    let mins = ms / 60_000;
    format!("{}h{:02}m", mins / 60, mins % 60)
}

fn quality(rarity: Option<i64>) -> &'static str {
    match rarity {
        Some(3) => "gold",
        Some(2) => "purple",
        _ => "normal",
    }
}

/// The price mode in words, e.g. `sold raw (1-star prices)` or `Súp Cá Theo Mùa x1.2`.
pub fn mode_text(mode: PriceMode) -> String {
    match mode {
        PriceMode::Raw => "sold raw".to_owned(),
        PriceMode::FishSoup { level, scope } => format!(
            "Súp Cá Theo Mùa x{}{}",
            level.multiplier_text(),
            match scope {
                petitlens_domain::pricing::SoupScope::AllEligible => "",
                petitlens_domain::pricing::SoupScope::NormalOnly => ", normal fish only",
            }
        ),
    }
}

/// `min / avg / max`.
pub fn amounts_text(a: Amounts) -> String {
    format!("{} / {} / {}", a.min, a.avg, a.max)
}

/// A valuation in one line: the range, and for soup the pots and the gain over raw.
pub fn value_text(v: &Valuation, mode: PriceMode) -> String {
    let range = format!(
        "{} (min / avg at 65-30-5% stars / max)",
        amounts_text(v.value)
    );
    match mode {
        PriceMode::Raw => format!("{range}, {}", mode_text(mode)),
        PriceMode::FishSoup { .. } => format!(
            "{range}, {}: {} pots, {} fish sold raw; raw would be {}, +{}",
            mode_text(mode),
            v.pots,
            v.sold_raw,
            amounts_text(v.raw),
            v.gain().avg
        ),
    }
}

/// One line about a manual session: its time, state, fish and value.
pub fn manual_session_line(
    storage: &Storage,
    session: &ManualSession,
    now_ms: i64,
    utc_offset_secs: i32,
) -> petitlens_storage::Result<String> {
    let s = storage.fishing_summary(&session.filter())?;
    let mode = storage.fishing_price_mode()?;
    let v = storage.fishing_value(&session.filter(), mode)?;
    let duration = session.duration_ms(now_ms);
    let state = match (session.ended_at, session.end_reason) {
        (None, _) => format!(
            "open, ends by {} at the latest",
            clock(session.ends_by, utc_offset_secs)
        ),
        (Some(end), Some(EndReason::DayEnd)) => {
            format!("ended {} (play day over)", clock(end, utc_offset_secs))
        }
        (Some(end), _) => format!("closed {}", clock(end, utc_offset_secs)),
    };
    let rate = if duration >= 60_000 {
        format!(
            "{:.1} fish/hour",
            s.catches as f64 * 3_600_000.0 / duration as f64
        )
    } else {
        "fish/hour -".to_owned()
    };
    Ok(format!(
        "manual session #{}{} | {} from {} | {state} | {} long | {} fish ({} gold, {} purple), \
         value {} | {rate}",
        session.id,
        session
            .label
            .as_ref()
            .map_or(String::new(), |l| format!(" \"{l}\"")),
        session.day_key,
        clock(session.started_at, utc_offset_secs),
        hours_minutes(duration),
        s.catches,
        s.gold,
        s.purple,
        value_text(&v, mode),
    ))
}

/// The filter's catches one by one, newest first: time, name, quality and price.
pub fn catch_list_text(
    storage: &Storage,
    filter: &FishingFilter,
    limit: u32,
    utc_offset_secs: i32,
) -> petitlens_storage::Result<String> {
    let rows = storage.fishing_catches(filter, limit)?;
    let mut out = String::new();
    for row in &rows {
        let _ = writeln!(
            out,
            "  {} {}  {:<28} {:<6} min. price {}",
            row.day_key,
            clock(row.captured_at, utc_offset_secs),
            row.name_vi,
            quality(row.rarity),
            row.min_price.map_or("-".to_owned(), |p| p.to_string())
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::clock;

    #[test]
    fn clock_uses_the_local_offset() {
        // 2026-12-30 23:30 UTC is 06:30 the next day at UTC+7.
        assert_eq!(clock(1_798_673_400_000, 7 * 3600), "06:30");
        assert_eq!(clock(1_798_673_400_000, 0), "23:30");
    }
}
