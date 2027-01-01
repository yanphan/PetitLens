//! What a batch of caught fish is worth: sold raw, or cooked into Súp Cá Theo Mùa.
//!
//! Raw, each fish counts its sell price. Súp Cá Theo Mùa takes two fish of the 125 species
//! it accepts; a pot sells for the two fish's prices times the cook's proficiency with the
//! recipe (x1.1, x1.15 or x1.2). Fish the soup does not accept, and one fish left over
//! from an odd count (the cheapest), are sold raw.
//!
//! Star levels are not read from screen, so every amount comes as a range: every fish at
//! 1 star (the floor), every fish at 3 stars (the ceiling), and an average at an assumed
//! star mix ([`StarWeights`], 65/30/5 by default).

use std::fmt;
use std::str::FromStr;

/// Proficiency with Súp Cá Theo Mùa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SoupLevel {
    /// x1.1
    Level2,
    /// x1.15
    Level3,
    /// x1.2, the highest.
    Max,
}

impl SoupLevel {
    pub const ALL: [SoupLevel; 3] = [SoupLevel::Level2, SoupLevel::Level3, SoupLevel::Max];

    /// The price multiplier in thousandths.
    pub fn permille(self) -> i64 {
        match self {
            SoupLevel::Level2 => 1100,
            SoupLevel::Level3 => 1150,
            SoupLevel::Max => 1200,
        }
    }

    pub fn multiplier_text(self) -> &'static str {
        match self {
            SoupLevel::Level2 => "1.1",
            SoupLevel::Level3 => "1.15",
            SoupLevel::Max => "1.2",
        }
    }
}

/// Which fish go into the pot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SoupScope {
    /// Every fish the soup accepts.
    AllEligible,
    /// Only normal fish; purple and gold ones are sold raw.
    NormalOnly,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PriceMode {
    /// Every fish sold raw at its 1-star price.
    #[default]
    Raw,
    FishSoup {
        level: SoupLevel,
        scope: SoupScope,
    },
}

/// Text form, as settings store it: `raw`, `soup-1.1`, `soup-1.15`, `soup-1.2`, with
/// `-normal` appended to cook only normal fish.
impl fmt::Display for PriceMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PriceMode::Raw => f.write_str("raw"),
            PriceMode::FishSoup { level, scope } => {
                write!(f, "soup-{}", level.multiplier_text())?;
                if *scope == SoupScope::NormalOnly {
                    f.write_str("-normal")?;
                }
                Ok(())
            }
        }
    }
}

impl FromStr for PriceMode {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        if text == "raw" {
            return Ok(PriceMode::Raw);
        }
        let bad = || {
            format!(
                "unknown price mode {text:?}: use raw, soup-1.1, soup-1.15 or soup-1.2 (add -normal to cook only normal fish)"
            )
        };
        let rest = text.strip_prefix("soup-").ok_or_else(bad)?;
        let (multiplier, scope) = match rest.strip_suffix("-normal") {
            Some(m) => (m, SoupScope::NormalOnly),
            None => (rest, SoupScope::AllEligible),
        };
        let level = SoupLevel::ALL
            .into_iter()
            .find(|l| l.multiplier_text() == multiplier)
            .ok_or_else(bad)?;
        Ok(PriceMode::FishSoup { level, scope })
    }
}

/// Price of a fish at 2 and 3 stars: 1.1 and 1.3 times the 1-star price, rounded half up.
pub fn star_prices(one_star: i64) -> [i64; 3] {
    let p = one_star.max(0);
    [p, (p * 11 + 5) / 10, (p * 13 + 5) / 10]
}

/// Assumed share of 1-, 2- and 3-star fish, in percent, for the average. The default
/// 65/30/5 is an assumption, not a measurement; star levels are not read from screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StarWeights(pub [i64; 3]);

impl Default for StarWeights {
    fn default() -> Self {
        StarWeights([65, 30, 5])
    }
}

/// Fish of one species in a batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PricedFish {
    /// 1-star price; 0 when unknown.
    pub price: i64,
    pub rarity: Option<i64>,
    /// Súp Cá Theo Mùa accepts it.
    pub fish_soup: bool,
    pub count: i64,
}

/// An amount if every fish is 1 star, at the assumed star mix, and if every fish is 3 stars.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Amounts {
    pub min: i64,
    pub avg: i64,
    pub max: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Valuation {
    /// Every fish sold raw.
    pub raw: Amounts,
    /// Worth under the chosen mode (equals `raw` for [`PriceMode::Raw`]).
    pub value: Amounts,
    pub pots: i64,
    /// Fish cooked: twice `pots`.
    pub cooked: i64,
    /// Fish sold raw.
    pub sold_raw: i64,
}

impl Valuation {
    /// What cooking adds over selling every fish raw.
    pub fn gain(&self) -> Amounts {
        Amounts {
            min: self.value.min - self.raw.min,
            avg: self.value.avg - self.raw.avg,
            max: self.value.max - self.raw.max,
        }
    }
}

/// Price of one fish in hundredths of a coin: at 1 star, at the star mix, at 3 stars.
fn unit_prices(one_star: i64, weights: StarWeights) -> [i64; 3] {
    let stars = star_prices(one_star);
    let total = weights.0.iter().map(|w| w.max(&0)).sum::<i64>().max(1);
    let mix = stars
        .iter()
        .zip(weights.0)
        .map(|(p, w)| p * 100 * w.max(0))
        .sum::<i64>()
        / total;
    [stars[0] * 100, mix, stars[2] * 100]
}

/// Hundredths of a coin to whole coins, rounded half up.
fn coins(hundredths: i64) -> i64 {
    (hundredths + 50).div_euclid(100)
}

pub fn value(fish: &[PricedFish], mode: PriceMode, weights: StarWeights) -> Valuation {
    let total: i64 = fish.iter().map(|f| f.count.max(0)).sum();
    // Sums in hundredths of a coin: [1 star, star mix, 3 stars].
    let sum = |rows: &[&PricedFish]| {
        let mut out = [0i64; 3];
        for f in rows {
            for (o, u) in out.iter_mut().zip(unit_prices(f.price, weights)) {
                *o += u * f.count.max(0);
            }
        }
        out
    };
    let all: Vec<&PricedFish> = fish.iter().collect();
    let raw_h = sum(&all);
    let raw = Amounts {
        min: coins(raw_h[0]),
        avg: coins(raw_h[1]),
        max: coins(raw_h[2]),
    };
    let PriceMode::FishSoup { level, scope } = mode else {
        return Valuation {
            raw,
            value: raw,
            pots: 0,
            cooked: 0,
            sold_raw: total,
        };
    };
    let mut pot_fish: Vec<&PricedFish> = fish
        .iter()
        .filter(|f| {
            f.fish_soup
                && f.price > 0
                && f.count > 0
                && (scope == SoupScope::AllEligible || !matches!(f.rarity, Some(2 | 3)))
        })
        .collect();
    let cookable_count: i64 = pot_fish.iter().map(|f| f.count).sum();
    let pots = cookable_count / 2;
    let mut cooked_h = sum(&pot_fish);
    // With an odd count, the cheapest cookable fish is sold raw.
    pot_fish.sort_by_key(|f| f.price);
    if cookable_count % 2 == 1 {
        let cheapest = unit_prices(pot_fish[0].price, weights);
        for (c, u) in cooked_h.iter_mut().zip(cheapest) {
            *c -= u;
        }
    }
    // Rounded once over the batch: the game pays whole coins per pot, so the real amount
    // can differ by up to one coin per pot.
    let amount = |i: usize| coins(raw_h[i] - cooked_h[i] + cooked_h[i] * level.permille() / 1000);
    Valuation {
        raw,
        value: Amounts {
            min: amount(0),
            avg: amount(1),
            max: amount(2),
        },
        pots,
        cooked: pots * 2,
        sold_raw: total - pots * 2,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Amounts, PriceMode, PricedFish, SoupLevel, SoupScope, StarWeights, star_prices, value,
    };

    fn fish(price: i64, rarity: i64, fish_soup: bool, count: i64) -> PricedFish {
        PricedFish {
            price,
            rarity: Some(rarity),
            fish_soup,
            count,
        }
    }

    const MAX: PriceMode = PriceMode::FishSoup {
        level: SoupLevel::Max,
        scope: SoupScope::AllEligible,
    };

    fn w() -> StarWeights {
        StarWeights::default()
    }

    #[test]
    fn star_prices_round_half_up() {
        assert_eq!(star_prices(15), [15, 17, 20]); // 16.5 -> 17, 19.5 -> 20
        assert_eq!(star_prices(39), [39, 43, 51]); // 42.9, 50.7
        assert_eq!(star_prices(152), [152, 167, 198]); // 167.2, 197.6
    }

    #[test]
    fn raw_gives_a_range_and_the_star_mix_average() {
        let v = value(
            &[fish(15, 0, true, 3), fish(39, 2, true, 1)],
            PriceMode::Raw,
            w(),
        );
        // 15: 0.65*15 + 0.3*17 + 0.05*20 = 15.85; 39: 25.35 + 12.9 + 2.55 = 40.8.
        assert_eq!(
            v.raw,
            Amounts {
                min: 84,
                avg: 88,
                max: 111
            }
        );
        assert_eq!((v.value, v.pots, v.sold_raw), (v.raw, 0, 4));
        let all_one_star = value(
            &[fish(15, 0, true, 3)],
            PriceMode::Raw,
            StarWeights([1, 0, 0]),
        );
        assert_eq!(all_one_star.raw.avg, 45);
    }

    #[test]
    fn soup_pairs_fish_and_sells_the_cheapest_odd_one_raw() {
        // The test session: Chạch Hoa 33, Muỗi 15 x3, Rô Phi 14, Vược Bóng Tối 39, Trắm Cỏ 14.
        let batch = [
            fish(33, 2, true, 1),
            fish(15, 0, true, 3),
            fish(14, 0, true, 1),
            fish(39, 2, true, 1),
            fish(14, 0, true, 1),
        ];
        let v = value(&batch, MAX, w());
        // 3 pots of the six dearest (131 base -> 157.2), one 14 sold raw.
        assert_eq!((v.pots, v.cooked, v.sold_raw), (3, 6, 1));
        assert_eq!((v.raw.min, v.value.min, v.gain().min), (145, 171, 26));
        // At 3 stars: 14 -> 18 raw; the rest 43+20*3+51+18 = 172 -> 206.4.
        assert_eq!(v.value.max, 18 + 206);
        assert!(v.value.min < v.value.avg && v.value.avg < v.value.max);
        let l2 = PriceMode::FishSoup {
            level: SoupLevel::Level2,
            scope: SoupScope::AllEligible,
        };
        assert_eq!(value(&batch, l2, w()).value.min, 14 + 144);
    }

    #[test]
    fn fish_the_soup_refuses_and_purple_ones_in_normal_only_mode_sell_raw() {
        let batch = [
            fish(173, 3, false, 1),
            fish(39, 2, true, 2),
            fish(15, 0, true, 2),
        ];
        let v = value(&batch, MAX, w());
        assert_eq!((v.pots, v.sold_raw), (2, 1));
        assert_eq!(v.value.min, 173 + (108 * 12 + 5) / 10);
        let normal = PriceMode::FishSoup {
            level: SoupLevel::Max,
            scope: SoupScope::NormalOnly,
        };
        let v = value(&batch, normal, w());
        assert_eq!((v.pots, v.sold_raw), (1, 3));
        assert_eq!(v.value.min, 173 + 78 + 36);
    }

    #[test]
    fn one_fish_makes_no_pot() {
        let v = value(&[fish(20, 0, true, 1)], MAX, w());
        assert_eq!((v.pots, v.value.min, v.gain()), (0, 20, Amounts::default()));
        assert_eq!(value(&[], MAX, w()), super::Valuation::default());
    }

    #[test]
    fn modes_round_trip_as_text() {
        for text in [
            "raw",
            "soup-1.1",
            "soup-1.15",
            "soup-1.2",
            "soup-1.2-normal",
        ] {
            let mode: PriceMode = text.parse().unwrap();
            assert_eq!(mode.to_string(), text);
        }
        assert!("soup-1.3".parse::<PriceMode>().is_err());
    }
}
