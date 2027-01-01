//! What each screen shows, read from storage and shaped for the UI (serialized as
//! camelCase JSON). The Tauri shell only forwards these.

use petitlens_domain::pricing::{Amounts, PriceMode, PricedFish, StarWeights, star_prices, value};
use petitlens_domain::time::{day_bounds, play_time};
use petitlens_storage::{
    CatchRow, DEFAULT_ACCOUNT, EndReason, FishingFilter, FishingSummary, ManualSession, SpeciesRow,
    Storage,
};
use serde::Serialize;

pub type Result<T> = petitlens_storage::Result<T>;

const DAY_MS: i64 = 24 * 3600 * 1000;

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
pub struct AmountsDto {
    pub min: i64,
    pub avg: i64,
    pub max: i64,
}

impl From<Amounts> for AmountsDto {
    fn from(a: Amounts) -> Self {
        Self {
            min: a.min,
            avg: a.avg,
            max: a.max,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SummaryDto {
    pub catches: i64,
    pub gold: i64,
    pub purple: i64,
    pub normal: i64,
    pub species: i64,
    /// Automatic sessions ("lượt câu") with a catch in the range.
    pub sessions: i64,
    pub active_secs: i64,
    pub fish_per_hour: Option<f64>,
}

impl From<FishingSummary> for SummaryDto {
    fn from(s: FishingSummary) -> Self {
        Self {
            fish_per_hour: s.fish_per_hour(),
            catches: s.catches,
            gold: s.gold,
            purple: s.purple,
            normal: s.normal,
            species: s.species,
            sessions: s.sessions,
            active_secs: s.active_secs,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ValueDto {
    /// Under the chosen mode.
    pub value: AmountsDto,
    /// Every fish sold raw.
    pub raw: AmountsDto,
    pub pots: i64,
    pub sold_raw: i64,
    /// `raw`, `soup-1.2`, `soup-1.2-normal`...
    pub mode: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CatchDto {
    pub id: i64,
    pub at: i64,
    pub day_key: String,
    pub session_id: i64,
    pub item_id: i64,
    pub name: String,
    pub quality: &'static str,
    pub price_min: i64,
    pub price_max: i64,
    /// Name of the manual session it falls in, if any.
    pub manual: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpeciesDto {
    pub item_id: i64,
    pub name: String,
    pub quality: &'static str,
    pub catches: i64,
    /// Sold raw: every fish at 1 star, at the assumed mix, at 3 stars.
    pub value: AmountsDto,
    pub fish_soup: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ManualDto {
    pub id: i64,
    pub label: String,
    pub day_key: String,
    pub started_at: i64,
    pub ends_by: i64,
    pub ended_at: Option<i64>,
    /// `open`, `user` or `day_end`.
    pub state: &'static str,
    /// Wall-clock length, up to now while open.
    pub duration_ms: i64,
    pub summary: SummaryDto,
    pub value: ValueDto,
    /// Fish per hour of wall-clock time.
    pub fish_per_wall_hour: Option<f64>,
    pub recent: Vec<CatchDto>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TodayView {
    pub day_key: String,
    pub day_start: i64,
    pub day_end: i64,
    pub now: i64,
    pub summary: SummaryDto,
    pub value: ValueDto,
    pub yesterday_catches: i64,
    /// Catches per hour of the play day, index 0 = 06:00.
    pub by_hour: [i64; 24],
    pub top_species: Vec<SpeciesDto>,
    pub species_total: usize,
    pub recent: Vec<CatchDto>,
    pub manual: Option<ManualDto>,
    /// Latest closed manual session, when none is open.
    pub last_manual: Option<ManualDto>,
}

pub fn quality(rarity: Option<i64>) -> &'static str {
    match rarity {
        Some(3) => "gold",
        Some(2) => "purple",
        _ => "normal",
    }
}

fn value_dto(storage: &Storage, filter: &FishingFilter, mode: PriceMode) -> Result<ValueDto> {
    let v = storage.fishing_value(filter, mode)?;
    Ok(ValueDto {
        value: v.value.into(),
        raw: v.raw.into(),
        pots: v.pots,
        sold_raw: v.sold_raw,
        mode: mode.to_string(),
    })
}

fn catch_dto(row: CatchRow, manual: Option<String>) -> CatchDto {
    let [low, _, high] = star_prices(row.min_price.unwrap_or(0));
    CatchDto {
        id: row.event_id,
        at: row.captured_at,
        day_key: row.day_key,
        session_id: row.session_id,
        item_id: row.item_id,
        name: row.name_vi,
        quality: quality(row.rarity),
        price_min: low,
        price_max: high,
        manual,
    }
}

fn species_dto(row: SpeciesRow) -> SpeciesDto {
    let fish = PricedFish {
        price: row.price.unwrap_or(0),
        rarity: row.rarity,
        fish_soup: row.fish_soup,
        count: row.catches,
    };
    let v = value(&[fish], PriceMode::Raw, StarWeights::default());
    SpeciesDto {
        item_id: row.item_id,
        name: row.name_vi,
        quality: quality(row.rarity),
        catches: row.catches,
        value: v.raw.into(),
        fish_soup: row.fish_soup,
    }
}

fn label_of(m: &ManualSession, utc_offset_secs: i32) -> String {
    m.label.clone().unwrap_or_else(|| {
        let mins = (m.started_at / 1000 + i64::from(utc_offset_secs)).div_euclid(60);
        let (d, m_) = (&m.day_key[8..10], &m.day_key[5..7]);
        format!(
            "Lượt câu {d}/{m_} {:02}:{:02}",
            mins.div_euclid(60).rem_euclid(24),
            mins.rem_euclid(60)
        )
    })
}

pub fn manual_dto(
    storage: &Storage,
    m: &ManualSession,
    now_ms: i64,
    utc_offset_secs: i32,
    recent: u32,
) -> Result<ManualDto> {
    let mode = storage.fishing_price_mode()?;
    let filter = m.filter();
    let summary: SummaryDto = storage.fishing_summary(&filter)?.into();
    let duration_ms = m.duration_ms(now_ms);
    let label = label_of(m, utc_offset_secs);
    Ok(ManualDto {
        id: m.id,
        day_key: m.day_key.clone(),
        started_at: m.started_at,
        ends_by: m.ends_by,
        ended_at: m.ended_at,
        state: match (m.ended_at, m.end_reason) {
            (None, _) => "open",
            (Some(_), Some(EndReason::DayEnd)) => "day_end",
            (Some(_), _) => "user",
        },
        duration_ms,
        fish_per_wall_hour: (duration_ms >= 60_000)
            .then_some(summary.catches as f64 * 3_600_000.0 / duration_ms as f64),
        value: value_dto(storage, &filter, mode)?,
        recent: storage
            .fishing_catches(&filter, recent)?
            .into_iter()
            .map(|c| catch_dto(c, Some(label.clone())))
            .collect(),
        label,
        summary,
    })
}

fn day_filter(day_key: &str, utc_offset_secs: i32) -> FishingFilter {
    let (from, to) = day_bounds(day_key, utc_offset_secs).unwrap_or((0, 0));
    FishingFilter {
        account_key: Some(DEFAULT_ACCOUNT.to_owned()),
        session_id: None,
        from_ms: Some(from),
        to_ms: Some(to),
    }
}

/// The manual session each catch falls in, by time.
fn manual_names(storage: &Storage, utc_offset_secs: i32) -> Result<Vec<(i64, i64, String)>> {
    Ok(storage
        .manual_sessions(Some(DEFAULT_ACCOUNT), 500)?
        .iter()
        .map(|m| {
            (
                m.started_at,
                m.ended_at.unwrap_or(m.ends_by),
                label_of(m, utc_offset_secs),
            )
        })
        .collect())
}

fn with_manual(rows: Vec<CatchRow>, windows: &[(i64, i64, String)]) -> Vec<CatchDto> {
    rows.into_iter()
        .map(|row| {
            let name = windows
                .iter()
                .find(|(a, b, _)| (*a..*b).contains(&row.captured_at))
                .map(|(_, _, n)| n.clone());
            catch_dto(row, name)
        })
        .collect()
}

pub fn today(storage: &Storage, now_ms: i64, utc_offset_secs: i32) -> Result<TodayView> {
    let day_key = play_time(now_ms, utc_offset_secs).day_key;
    let filter = day_filter(&day_key, utc_offset_secs);
    let (day_start, day_end) = (filter.from_ms.unwrap_or(0), filter.to_ms.unwrap_or(0));
    let yesterday = play_time(now_ms - DAY_MS, utc_offset_secs).day_key;
    let mode = storage.fishing_price_mode()?;
    let species = storage.fishing_by_species(&filter)?;
    let manual = storage.open_manual_session(DEFAULT_ACCOUNT, now_ms)?;
    let last_manual = match &manual {
        Some(_) => None,
        None => storage.manual_sessions(Some(DEFAULT_ACCOUNT), 1)?.pop(),
    };
    let windows = manual_names(storage, utc_offset_secs)?;
    Ok(TodayView {
        summary: storage.fishing_summary(&filter)?.into(),
        value: value_dto(storage, &filter, mode)?,
        yesterday_catches: storage
            .fishing_summary(&day_filter(&yesterday, utc_offset_secs))?
            .catches,
        by_hour: storage.fishing_by_cycle_hour(&filter)?,
        species_total: species.len(),
        top_species: species.into_iter().take(5).map(species_dto).collect(),
        recent: with_manual(storage.fishing_catches(&filter, 12)?, &windows),
        manual: manual
            .map(|m| manual_dto(storage, &m, now_ms, utc_offset_secs, 3))
            .transpose()?,
        last_manual: last_manual
            .map(|m| manual_dto(storage, &m, now_ms, utc_offset_secs, 0))
            .transpose()?,
        day_key,
        day_start,
        day_end,
        now: now_ms,
    })
}

/// What the Statistics screen asks for.
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsQuery {
    /// UTC ms, inclusive; both empty for all time.
    pub from: Option<i64>,
    /// UTC ms, exclusive.
    pub to: Option<i64>,
    /// Only this manual session (overrides `from` and `to`).
    pub manual_id: Option<i64>,
    /// Only this automatic session.
    pub session_id: Option<i64>,
    /// Price mode to use instead of the saved one.
    pub mode: Option<String>,
    /// Most catches to list.
    pub catch_limit: Option<u32>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DayDto {
    pub day_key: String,
    pub catches: i64,
    pub gold: i64,
    pub purple: i64,
    pub normal: i64,
    pub value: AmountsDto,
    pub active_secs: i64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatsView {
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub summary: SummaryDto,
    pub value: ValueDto,
    /// Same range just before, for the comparison line; `None` for all time.
    pub previous: Option<SummaryDto>,
    pub previous_value: Option<AmountsDto>,
    /// Species first caught in the range (never before it).
    pub new_species: i64,
    pub by_day: Vec<DayDto>,
    pub by_hour: [i64; 24],
    pub species: Vec<SpeciesDto>,
    pub catches: Vec<CatchDto>,
}

pub fn stats(
    storage: &Storage,
    query: &StatsQuery,
    now_ms: i64,
    utc_offset_secs: i32,
) -> Result<StatsView> {
    let mode = match query.mode.as_deref().map(str::parse::<PriceMode>) {
        Some(Ok(m)) => m,
        _ => storage.fishing_price_mode()?,
    };
    let mut filter = FishingFilter {
        account_key: Some(DEFAULT_ACCOUNT.to_owned()),
        session_id: query.session_id,
        from_ms: query.from,
        to_ms: query.to,
    };
    if let Some(id) = query.manual_id
        && let Some(m) = storage.manual_session(id)?
    {
        filter = m.filter();
    }
    let (from, to) = (filter.from_ms, filter.to_ms);
    let (previous, previous_value) = match (from, to, query.manual_id, query.session_id) {
        (Some(a), Some(b), None, None) if b > a => {
            let before = FishingFilter {
                from_ms: Some(a - (b - a)),
                to_ms: Some(a),
                ..filter.clone()
            };
            (
                Some(storage.fishing_summary(&before)?.into()),
                Some(storage.fishing_value(&before, mode)?.value.into()),
            )
        }
        _ => (None, None),
    };
    let new_species = match from {
        Some(a) => {
            let before = FishingFilter {
                from_ms: None,
                to_ms: Some(a),
                session_id: None,
                ..filter.clone()
            };
            let seen: std::collections::HashSet<i64> = storage
                .fishing_by_species(&before)?
                .into_iter()
                .map(|s| s.item_id)
                .collect();
            storage
                .fishing_by_species(&filter)?
                .iter()
                .filter(|s| !seen.contains(&s.item_id))
                .count() as i64
        }
        None => 0,
    };
    // Days of the range that have catches, each with its quality split and value.
    let first = storage.fishing_catches(&filter, 1)?;
    let mut by_day = Vec::new();
    if !first.is_empty() {
        let oldest = storage.fishing_catches_oldest(&filter)?.unwrap_or(now_ms);
        let newest = first[0].captured_at;
        let mut day = play_time(oldest, utc_offset_secs).day_key;
        let last = play_time(newest, utc_offset_secs).day_key;
        for _ in 0..800 {
            let mut f = day_filter(&day, utc_offset_secs);
            f.session_id = filter.session_id;
            f.from_ms = f.from_ms.max(filter.from_ms);
            f.to_ms = match (f.to_ms, filter.to_ms) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let s = storage.fishing_summary(&f)?;
            if s.catches > 0 {
                by_day.push(DayDto {
                    day_key: day.clone(),
                    catches: s.catches,
                    gold: s.gold,
                    purple: s.purple,
                    normal: s.normal,
                    value: storage.fishing_value(&f, mode)?.value.into(),
                    active_secs: s.active_secs,
                });
            }
            if day >= last {
                break;
            }
            let (start, _) = day_bounds(&day, utc_offset_secs).unwrap_or((0, 0));
            day = play_time(start + DAY_MS + 3600 * 1000, utc_offset_secs).day_key;
        }
    }
    let windows = manual_names(storage, utc_offset_secs)?;
    Ok(StatsView {
        from,
        to,
        summary: storage.fishing_summary(&filter)?.into(),
        value: value_dto(storage, &filter, mode)?,
        previous,
        previous_value,
        new_species,
        by_day,
        by_hour: storage.fishing_by_cycle_hour(&filter)?,
        species: storage
            .fishing_by_species(&filter)?
            .into_iter()
            .map(species_dto)
            .collect(),
        catches: with_manual(
            storage.fishing_catches(&filter, query.catch_limit.unwrap_or(500))?,
            &windows,
        ),
    })
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AutoSessionDto {
    pub id: i64,
    pub day_key: String,
    pub started_at: i64,
    pub ended_at: i64,
    pub active_secs: i64,
    pub catches: i64,
    pub min_value: i64,
}

pub fn manual_list(
    storage: &Storage,
    now_ms: i64,
    utc_offset_secs: i32,
    limit: u32,
) -> Result<Vec<ManualDto>> {
    storage.open_manual_session(DEFAULT_ACCOUNT, now_ms)?;
    storage
        .manual_sessions(Some(DEFAULT_ACCOUNT), limit)?
        .iter()
        .map(|m| manual_dto(storage, m, now_ms, utc_offset_secs, 0))
        .collect()
}

pub fn auto_sessions(storage: &Storage, limit: u32) -> Result<Vec<AutoSessionDto>> {
    Ok(storage
        .fishing_sessions(Some(DEFAULT_ACCOUNT), limit)?
        .into_iter()
        .map(|s| AutoSessionDto {
            id: s.id,
            day_key: s.day_key,
            started_at: s.started_at,
            ended_at: s.ended_at,
            active_secs: s.active_secs,
            catches: s.catches,
            min_value: s.min_value,
        })
        .collect())
}

/// Coins in the Vietnamese style: `1.245`.
pub fn coins_text(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

fn duration_text(ms: i64) -> String {
    if ms < 60_000 {
        return format!("{} giây", ms.max(0) / 1000);
    }
    let mins = ms / 60_000;
    match mins / 60 {
        0 => format!("{mins} phút"),
        h => format!("{h} giờ {:02} phút", mins % 60),
    }
}

fn mode_text(mode: &str) -> String {
    match mode.parse::<PriceMode>() {
        Ok(PriceMode::FishSoup { level, scope }) => format!(
            "nấu súp ×{}{}",
            level.multiplier_text().replace('.', ","),
            match scope {
                petitlens_domain::pricing::SoupScope::NormalOnly => ", chỉ cá thường",
                petitlens_domain::pricing::SoupScope::AllEligible => "",
            }
        ),
        _ => "bán sống".to_owned(),
    }
}

/// The result of a manual session as text to send a customer.
pub fn share_text(storage: &Storage, m: &ManualDto, utc_offset_secs: i32) -> Result<String> {
    let clock = |ms: i64| crate::report::clock(ms, utc_offset_secs);
    let s = &m.summary;
    let mut parts = Vec::new();
    if s.gold > 0 {
        parts.push(format!("{} vàng", s.gold));
    }
    if s.purple > 0 {
        parts.push(format!("{} tím", s.purple));
    }
    if s.normal > 0 {
        parts.push(format!("{} thường", s.normal));
    }
    let end = m.ended_at.unwrap_or(m.started_at + m.duration_ms);
    let filter = storage
        .manual_session(m.id)?
        .map(|x| x.filter())
        .unwrap_or_default();
    let species: Vec<String> = storage
        .fishing_by_species(&filter)?
        .into_iter()
        .map(|r| format!("{} ×{}", r.name_vi, r.catches))
        .collect();
    let (d, mo) = (&m.day_key[8..10], &m.day_key[5..7]);
    Ok(format!(
        "Lượt câu: {} ({d}/{mo}, {} – {}, {})\nTổng: {} con ({}), {} loài\nTiền ({}): khoảng {} Xu ({} – {})\n{}",
        m.label,
        clock(m.started_at),
        clock(end),
        duration_text(m.duration_ms),
        s.catches,
        if parts.is_empty() {
            "-".to_owned()
        } else {
            parts.join(", ")
        },
        s.species,
        mode_text(&m.value.mode),
        coins_text(m.value.value.avg),
        coins_text(m.value.value.min),
        coins_text(m.value.value.max),
        species.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const UTC7: i32 = 7 * 3600;

    fn storage() -> Storage {
        let mut s = Storage::open_in_memory().unwrap();
        s.sync_catalog(
            r#"{"version":"t","items":[
                {"id":1,"name_vi":"Cá Vàng","category":"fish","rarity":3,"price":100,"fish_soup":false},
                {"id":2,"name_vi":"Cá Tím","category":"fish","rarity":2,"price":40,"fish_soup":true},
                {"id":3,"name_vi":"Cá Thường","category":"fish","rarity":0,"price":15,"fish_soup":true}
            ]}"#,
        )
        .unwrap();
        s
    }

    #[test]
    fn coins_use_dots() {
        assert_eq!(coins_text(1245), "1.245");
        assert_eq!(coins_text(10880), "10.880");
        assert_eq!(coins_text(999), "999");
        assert_eq!(coins_text(1_000_000), "1.000.000");
    }

    #[test]
    fn today_stats_and_manual_session_views() {
        let mut s = storage();
        let (start, _) = day_bounds("2026-12-30", UTC7).unwrap();
        let t = |mins: i64| start + 16 * 3600 * 1000 + mins * 60_000; // 22:00 local + mins
        s.record_catch(DEFAULT_ACCOUNT, 3, t(0) - DAY_MS, UTC7)
            .unwrap(); // yesterday
        s.start_manual_session(DEFAULT_ACCOUNT, Some("Khách A"), t(1), UTC7)
            .unwrap();
        for (id, at) in [(2, 2), (3, 3), (3, 4), (1, 30)] {
            s.record_catch(DEFAULT_ACCOUNT, id, t(at), UTC7).unwrap();
        }
        let now = t(31);

        let v = today(&s, now, UTC7).unwrap();
        assert_eq!(v.day_key, "2026-12-30");
        assert_eq!((v.summary.catches, v.yesterday_catches), (4, 1));
        assert_eq!(v.recent.len(), 4);
        assert_eq!(v.recent[0].name, "Cá Vàng");
        assert_eq!(v.recent[0].manual.as_deref(), Some("Khách A"));
        assert_eq!((v.recent[0].price_min, v.recent[0].price_max), (100, 130));
        assert_eq!(v.top_species[0].name, "Cá Thường");
        assert_eq!(v.by_hour[16], 4);
        let open = v.manual.unwrap();
        assert_eq!(
            (open.state, open.summary.catches, open.recent.len()),
            ("open", 4, 3)
        );
        assert_eq!(open.duration_ms, 30 * 60_000);
        assert!(v.last_manual.is_none());

        s.stop_manual_session(DEFAULT_ACCOUNT, now).unwrap();
        let list = manual_list(&s, now, UTC7, 10).unwrap();
        assert_eq!(list[0].state, "user");
        let text = share_text(&s, &list[0], UTC7).unwrap();
        assert!(
            text.starts_with("Lượt câu: Khách A (30/12, 22:01 – 22:31, 30 phút)"),
            "{text}"
        );
        assert!(
            text.contains("Tổng: 4 con (1 vàng, 1 tím, 2 thường), 3 loài"),
            "{text}"
        );
        assert!(text.contains("Cá Thường ×2"), "{text}");

        let (from, to) = day_bounds("2026-12-30", UTC7).unwrap();
        let st = stats(
            &s,
            &StatsQuery {
                from: Some(from),
                to: Some(to),
                ..StatsQuery::default()
            },
            now,
            UTC7,
        )
        .unwrap();
        assert_eq!(st.summary.catches, 4);
        assert_eq!(st.previous.as_ref().unwrap().catches, 1);
        assert_eq!(st.new_species, 2);
        assert_eq!(st.by_day.len(), 1);
        assert_eq!(st.by_day[0].gold, 1);
        let all = stats(&s, &StatsQuery::default(), now, UTC7).unwrap();
        assert_eq!(all.by_day.len(), 2);
        assert!(all.previous.is_none());
    }
}
