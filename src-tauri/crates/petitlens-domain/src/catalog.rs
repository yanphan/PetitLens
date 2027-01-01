//! Item catalog lookup: turns an OCR line into a catalog entry.
//!
//! OCR of Vietnamese toasts mostly fails on diacritics, so the edit distance is
//! weighted: a wrong tone mark (ồ/ổ) costs 0.3, a wrong vowel mark on the same
//! letter (ồ/ề, ơ/o) 0.6, anything else 1. Spaces are ignored, because Tesseract
//! sometimes glues words together. A line is accepted only when the best name is
//! close enough and clearly better than the next one; otherwise the caller gets
//! `Unsure` and should record the pickup as unknown rather than guess.
//!
//! Measured on 140 fish names with simulated OCR errors against the whole catalog:
//! no wrong species, a few rejections between near-identical names (see
//! `docs/fishing-survey.md` and the `bundled_catalog_*` tests).

use unicode_normalization::UnicodeNormalization;

/// Largest accepted distance, per character of the catalog name.
pub const MATCH_THRESHOLD: f32 = 0.34;
/// The best name must beat the next distinct name by at least this much.
pub const MATCH_MARGIN: f32 = 0.05;

const TONE_COST: f32 = 0.3;
const MARK_COST: f32 = 0.6;

/// One catalog row, as far as recognition and statistics need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogEntry {
    pub id: i64,
    pub name_vi: String,
    /// `fish`, `insect`, `shore`, `material`... (see `scripts/build-catalog.mjs`).
    pub category: String,
    /// The game's rank for the species or item.
    pub rarity: Option<i64>,
    /// Base sell price: for fish, the 1-star price, which is the lowest a fish of
    /// this species sells for. `None` when the item cannot be sold.
    pub price: Option<i64>,
}

impl CatalogEntry {
    pub fn is_fish(&self) -> bool {
        self.category == "fish"
    }

    /// Fish quality tier, fixed per species. `None` for anything that is not a fish.
    pub fn fish_quality(&self) -> Option<FishQuality> {
        self.is_fish().then(|| FishQuality::from_rank(self.rarity))
    }

    /// Lowest sell price (1 star). Shown as a minimum: the star level of a caught
    /// fish is not visible on screen, so the real price can only be higher.
    pub fn min_sell_price(&self) -> Option<i64> {
        self.price
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FishQuality {
    Gold,
    Purple,
    Normal,
}

impl FishQuality {
    /// Game rank 3 is gold, 2 purple; everything else (0 in the catalog) normal.
    pub fn from_rank(rank: Option<i64>) -> Self {
        match rank {
            Some(3) => FishQuality::Gold,
            Some(2) => FishQuality::Purple,
            _ => FishQuality::Normal,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MatchResult {
    /// Accepted: `entry` indexes the matcher's entries.
    Matched {
        entry: usize,
        distance: f32,
        margin: f32,
    },
    /// Something was read but no name is close and clear enough.
    Unsure {
        nearest: Option<usize>,
        distance: f32,
        margin: f32,
    },
    /// The OCR line held no letters.
    Empty,
}

/// A character split the way the distance needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Glyph {
    /// As written, lowercase.
    full: char,
    /// Without the tone mark, vowel mark kept (ổ -> ô).
    marked: char,
    /// Bare letter (ổ -> o, đ -> d).
    bare: char,
}

const TONE_MARKS: [char; 5] = ['\u{300}', '\u{301}', '\u{303}', '\u{309}', '\u{323}'];

fn glyph(c: char) -> Glyph {
    let full = c.to_lowercase().next().unwrap_or(c);
    if full == 'đ' {
        return Glyph {
            full,
            marked: full,
            bare: 'd',
        };
    }
    let decomposed: Vec<char> = full.nfd().collect();
    let marked = decomposed
        .iter()
        .filter(|m| !TONE_MARKS.contains(m))
        .collect::<String>()
        .nfc()
        .next()
        .unwrap_or(full);
    Glyph {
        full,
        marked,
        bare: decomposed[0],
    }
}

/// Lowercase glyphs of a name, spaces and punctuation-free whitespace removed.
fn glyphs(text: &str) -> Vec<Glyph> {
    text.nfc()
        .filter(|c| !c.is_whitespace())
        .map(glyph)
        .collect()
}

fn sub_cost(a: Glyph, b: Glyph) -> f32 {
    if a.full == b.full {
        0.0
    } else if a.marked == b.marked {
        TONE_COST
    } else if a.bare == b.bare {
        MARK_COST
    } else {
        1.0
    }
}

/// Weighted Levenshtein distance; gives up and returns `None` once every
/// alignment costs more than `limit`.
fn weighted_distance(a: &[Glyph], b: &[Glyph], limit: f32) -> Option<f32> {
    let mut prev: Vec<f32> = (0..=b.len()).map(|j| j as f32).collect();
    let mut cur = vec![0.0f32; b.len() + 1];
    for (i, &ga) in a.iter().enumerate() {
        cur[0] = (i + 1) as f32;
        let mut row_min = cur[0];
        for (j, &gb) in b.iter().enumerate() {
            let v = (prev[j + 1] + 1.0)
                .min(cur[j] + 1.0)
                .min(prev[j] + sub_cost(ga, gb));
            cur[j + 1] = v;
            row_min = row_min.min(v);
        }
        if row_min > limit {
            return None;
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    let d = prev[b.len()];
    (d <= limit).then_some(d)
}

/// Bare-letter histogram; half its L1 difference is a lower bound on the distance
/// (one edit changes at most two counts, and tone or mark changes change none).
fn histogram(g: &[Glyph]) -> [u8; 37] {
    let mut h = [0u8; 37];
    for x in g {
        let slot = match x.bare {
            'a'..='z' => x.bare as usize - 'a' as usize,
            '0'..='9' => 26 + (x.bare as usize - '0' as usize),
            _ => 36,
        };
        h[slot] = h[slot].saturating_add(1);
    }
    h
}

struct Key {
    glyphs: Vec<Glyph>,
    histogram: [u8; 37],
    /// First entry with this name; duplicates (same name, other id) are not
    /// competitors for the margin.
    entry: usize,
}

/// Matches OCR lines against catalog names. Build once, query per toast line.
pub struct Matcher {
    entries: Vec<CatalogEntry>,
    keys: Vec<Key>,
}

impl Matcher {
    pub fn new(entries: Vec<CatalogEntry>) -> Self {
        let mut keys: Vec<Key> = Vec::with_capacity(entries.len());
        let mut seen = std::collections::HashMap::new();
        for (i, e) in entries.iter().enumerate() {
            let g = glyphs(&e.name_vi);
            if g.is_empty() {
                continue;
            }
            let full: String = g.iter().map(|x| x.full).collect();
            if seen.insert(full, i).is_none() {
                keys.push(Key {
                    histogram: histogram(&g),
                    glyphs: g,
                    entry: i,
                });
            }
        }
        Self { entries, keys }
    }

    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }

    pub fn entry(&self, index: usize) -> &CatalogEntry {
        &self.entries[index]
    }

    pub fn match_text(&self, ocr: &str) -> MatchResult {
        let query = glyphs(ocr);
        if !query.iter().any(|g| g.bare.is_alphabetic()) {
            return MatchResult::Empty;
        }
        let qh = histogram(&query);
        // Only names that could end up within threshold + margin matter, both for
        // the best match and for the runner-up that decides the margin.
        let reach = MATCH_THRESHOLD + MATCH_MARGIN;
        let (mut best, mut second): ((f32, Option<usize>), f32) =
            ((f32::INFINITY, None), f32::INFINITY);
        for key in &self.keys {
            let n = key.glyphs.len() as f32;
            let limit = reach * n;
            let lower = qh
                .iter()
                .zip(&key.histogram)
                .map(|(a, b)| a.abs_diff(*b) as u32)
                .sum::<u32>() as f32
                / 2.0;
            if lower > limit || (query.len() as f32 - n).abs() > limit {
                continue;
            }
            let Some(d) = weighted_distance(&query, &key.glyphs, limit) else {
                continue;
            };
            let d = d / n;
            if d < best.0 {
                second = best.0;
                best = (d, Some(key.entry));
            } else if d < second {
                second = d;
            }
        }
        let margin = second - best.0;
        match best {
            (d, Some(entry)) if d <= MATCH_THRESHOLD && margin >= MATCH_MARGIN => {
                MatchResult::Matched {
                    entry,
                    distance: d,
                    margin,
                }
            }
            (d, nearest) => MatchResult::Unsure {
                nearest,
                distance: d,
                margin,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(
        id: i64,
        name: &str,
        category: &str,
        rarity: Option<i64>,
        price: Option<i64>,
    ) -> CatalogEntry {
        CatalogEntry {
            id,
            name_vi: name.to_owned(),
            category: category.to_owned(),
            rarity,
            price,
        }
    }

    fn small() -> Matcher {
        Matcher::new(vec![
            entry(1, "Cá Hề", "fish", Some(2), Some(40)),
            entry(2, "Cá Hổ", "fish", Some(0), Some(12)),
            entry(3, "Cá Chép Mõm Móc", "fish", Some(0), Some(15)),
            entry(4, "Bọ Hề", "insect", Some(0), Some(9)),
            entry(5, "Cá Hổ", "furniture", None, None), // same name, other id
        ])
    }

    fn matched(m: &Matcher, text: &str) -> Option<i64> {
        match m.match_text(text) {
            MatchResult::Matched { entry, .. } => Some(m.entry(entry).id),
            _ => None,
        }
    }

    #[test]
    fn glyph_splits_tone_and_vowel_mark() {
        let g = glyph('Ổ');
        assert_eq!((g.full, g.marked, g.bare), ('ổ', 'ô', 'o'));
        let d = glyph('Đ');
        assert_eq!((d.full, d.bare), ('đ', 'd'));
    }

    #[test]
    fn substitution_costs_follow_the_diacritic_kind() {
        assert_eq!(sub_cost(glyph('ồ'), glyph('ổ')), TONE_COST);
        assert_eq!(sub_cost(glyph('ồ'), glyph('ề')), 1.0); // different letters
        assert_eq!(sub_cost(glyph('ơ'), glyph('o')), MARK_COST);
        assert_eq!(sub_cost(glyph('ữ'), glyph('ũ')), MARK_COST);
        assert_eq!(sub_cost(glyph('a'), glyph('A')), 0.0);
    }

    #[test]
    fn wrong_tone_picks_the_name_with_the_same_vowel() {
        // Tesseract read "Cá Hổ" as "Cá Hồ" on every real toast of the survey.
        assert_eq!(matched(&small(), "Cá Hồ"), Some(2));
    }

    #[test]
    fn glued_words_and_tail_noise_still_match() {
        let m = small();
        assert_eq!(matched(&m, "Cá ChépMõmMóc"), Some(3));
        assert_eq!(matched(&m, "Cá Chép Mõm Móc -"), Some(3));
    }

    #[test]
    fn ambiguous_reading_is_unsure() {
        assert!(matches!(
            small().match_text("Cá H"),
            MatchResult::Unsure { .. }
        ));
    }

    #[test]
    fn duplicate_names_do_not_block_a_match() {
        assert_eq!(matched(&small(), "Cá Hổ"), Some(2));
    }

    #[test]
    fn far_or_empty_text_is_rejected() {
        let m = small();
        assert!(matches!(
            m.match_text("Quặng Sắt"),
            MatchResult::Unsure { .. }
        ));
        assert_eq!(m.match_text(" - . "), MatchResult::Empty);
    }

    #[test]
    fn quality_and_price_come_from_the_catalog() {
        let m = small();
        assert_eq!(m.entry(0).fish_quality(), Some(FishQuality::Purple));
        assert_eq!(m.entry(1).fish_quality(), Some(FishQuality::Normal));
        assert_eq!(m.entry(3).fish_quality(), None);
        assert_eq!(m.entry(1).min_sell_price(), Some(12));
        assert_eq!(FishQuality::from_rank(Some(3)), FishQuality::Gold);
    }

    // --- against the bundled catalog --------------------------------------------

    fn bundled() -> Matcher {
        let json: serde_json::Value =
            serde_json::from_str(include_str!("../../../resources/catalog.json")).unwrap();
        let entries = json["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|it| CatalogEntry {
                id: it["id"].as_i64().unwrap(),
                name_vi: it["name_vi"].as_str().unwrap().trim().to_owned(),
                category: it["category"].as_str().unwrap().to_owned(),
                rarity: it["rarity"].as_i64(),
                price: it["price"].as_i64(),
            })
            .collect();
        Matcher::new(entries)
    }

    /// Single-character OCR errors of the kinds seen on real toasts.
    fn variants(name: &str) -> Vec<(&'static str, String)> {
        const TONES: [&str; 6] = ["", "\u{300}", "\u{301}", "\u{303}", "\u{309}", "\u{323}"];
        let chars: Vec<char> = name.chars().collect();
        let with = |i: usize, s: &str| -> String {
            let mut out: String = chars[..i].iter().collect();
            out.push_str(s);
            out.extend(&chars[i + 1..]);
            out
        };
        let mut out = Vec::new();
        for (i, &c) in chars.iter().enumerate() {
            let g = glyph(c);
            if "aeiouy".contains(g.bare) {
                let base: String = g.marked.to_string();
                let upper = c.is_uppercase();
                for t in TONES {
                    let mut v: String = format!("{base}{t}").nfc().collect();
                    if upper {
                        v = v.to_uppercase();
                    }
                    if v != c.to_string() {
                        out.push(("tone", with(i, &v)));
                    }
                }
                if g.marked != g.bare {
                    let tone: String = c
                        .to_lowercase()
                        .collect::<String>()
                        .nfd()
                        .filter(|m| TONE_MARKS.contains(m))
                        .collect();
                    let v: String = format!("{}{tone}", g.bare).nfc().collect();
                    out.push(("mark", with(i, &v)));
                }
            }
            if c == 'Đ' || c == 'đ' {
                out.push(("mark", with(i, "D")));
            }
            if c != ' ' {
                out.push(("drop", with(i, "")));
            }
        }
        out.push(("space", name.replace(' ', "")));
        out.push(("tail", format!("{name} -")));
        out.push(("bare", chars.iter().map(|&c| glyph(c).bare).collect()));
        out
    }

    #[test]
    fn bundled_catalog_never_picks_the_wrong_fish_for_one_character_errors() {
        let m = bundled();
        let fish: Vec<usize> = (0..m.entries().len())
            .filter(|&i| m.entry(i).is_fish())
            .collect();
        assert_eq!(fish.len(), 140);
        let (mut total, mut rejected, mut wrong) = (0, 0, Vec::new());
        for &i in &fish {
            let name = &m.entry(i).name_vi;
            for (kind, v) in variants(name) {
                total += 1;
                match m.match_text(&v) {
                    MatchResult::Matched { entry, .. } if m.entry(entry).name_vi == *name => {}
                    MatchResult::Matched { entry, .. } => wrong.push(format!(
                        "{kind}: {name} -> {v:?} -> {}",
                        m.entry(entry).name_vi
                    )),
                    _ => rejected += 1,
                }
            }
        }
        eprintln!(
            "{total} variants: {rejected} rejected, {} wrong",
            wrong.len()
        );
        assert!(wrong.is_empty(), "wrong matches: {wrong:#?}");
        // Rejections are fine (recorded as unknown), but should stay rare.
        assert!(rejected * 100 <= total, "{rejected} of {total} rejected");
    }

    #[test]
    #[ignore = "timing only: cargo test --release -p petitlens-domain -- --ignored --nocapture"]
    fn bundled_catalog_query_time() {
        let m = bundled();
        let lines = [
            "Cá Hồ",
            "Cá ChépMõmMóc - P",
            "Cá Bươm Ngữ Sắc",
            "Quặng Sắt",
            "Thảo Đường Hoàng Đế Tím",
        ];
        let start = std::time::Instant::now();
        let rounds = 200;
        for _ in 0..rounds {
            for l in lines {
                std::hint::black_box(m.match_text(l));
            }
        }
        let per = start.elapsed().as_secs_f64() * 1e3 / (rounds * lines.len()) as f64;
        eprintln!("{} names, {per:.3} ms per line", m.keys.len());
    }

    #[test]
    fn bundled_catalog_reads_the_survey_toasts() {
        // Raw Tesseract output on the 2.0 survey toasts (after trimming the background).
        let m = bundled();
        for (ocr, truth) in [
            ("Cá Bươm Ngũ Sắc", "Cá Bươm Ngũ Sắc"),
            ("Cá Bươm Ngữ Sắc", "Cá Bươm Ngũ Sắc"),
            ("Cá Hồ", "Cá Hổ"),
            ("Cá Rô Phi", "Cá Rô Phi"),
            ("Cá Nóc Vân Đậm", "Cá Nóc Vân Đậm"),
            ("Cá Chép Mõm Móc", "Cá Chép Mõm Móc"),
            ("Cá Muỗi", "Cá Muỗi"),
        ] {
            match m.match_text(ocr) {
                MatchResult::Matched { entry, .. } => {
                    assert_eq!(m.entry(entry).name_vi, truth, "{ocr}")
                }
                other => panic!("{ocr}: {other:?}"),
            }
        }
    }
}
