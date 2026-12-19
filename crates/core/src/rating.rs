//! winer's own performance numbers: a 0–10 score for every line of a scoreboard, the MVP and SVP
//! it implies, and a form score that ranks teammates in champ select. Both formulas are written
//! out here and on the site's rating page (`docs/site/rating.md`).
//!
//! The game score sets each line against its game and each part of it against what its role
//! usually reaches: a tank's damage taken and a support's healing are read against tanks' and
//! supports', the same champion built another way against that other role's (`role::decide`).
//! Its typical ratios (`data/scoring-typical.json`), its per-minute averages and the recent
//! strength's models were measured on 10,494 games sampled on one Tencent shard on 2026-12-05;
//! `fixtures/rating/scoring-vectors.json` pins the score to the analysis's own implementation.
//! WeGame does not publish its rating; the weights start from the ones fitted on its MVPs and SVPs.

use std::{cmp::Ordering, collections::HashMap, sync::LazyLock};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::view::{Award, ModeFamily, Position, RecentForm};

/// What a champion is for, in the client's champion list's words. A line's role in one game is
/// `role::decide`'s, which the window shows as a chip (坦克, 法师, …).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Tank,
    Support,
    Mage,
    Assassin,
    Marksman,
    Fighter,
}

impl Role {
    /// The client's own word (`tank`, `marksman`, …).
    pub fn parse(role: &str) -> Option<Self> {
        match role.to_ascii_lowercase().as_str() {
            "tank" => Some(Self::Tank),
            "support" => Some(Self::Support),
            "mage" => Some(Self::Mage),
            "assassin" => Some(Self::Assassin),
            "marksman" => Some(Self::Marksman),
            "fighter" => Some(Self::Fighter),
            _ => None,
        }
    }

    /// The client's word, which the shipped tables key their numbers by.
    pub fn key(self) -> &'static str {
        match self {
            Self::Tank => "tank",
            Self::Support => "support",
            Self::Mage => "mage",
            Self::Assassin => "assassin",
            Self::Marksman => "marksman",
            Self::Fighter => "fighter",
        }
    }
}

// ---- The game score: every line against its game, every part against its role's usual ----

/// The parts of a line the score reads, in the order the tables list them
/// (`data/scoring-typical.json`).
const KILLS: usize = 0;
const ASSISTS: usize = 1;
const DAMAGE: usize = 2;
/// Damage taken plus damage mitigated.
const TANKED: usize = 3;
const GOLD: usize = 4;
/// Kills of a champion the player immobilized that a teammate joined in on.
const CROWD_CONTROL: usize = 5;
const SURVIVAL: usize = 6;
/// Healing and shielding on teammates.
const HEALING: usize = 7;
const VISION: usize = 8;
const PARTS: usize = 9;
/// The parts a game's lines are averaged on: all but survival and healing.
const SHARED: [usize; 7] = [KILLS, ASSISTS, DAMAGE, TANKED, GOLD, CROWD_CONTROL, VISION];

/// What the score reads of one line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Line {
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub damage: i64,
    /// Damage taken plus damage mitigated: what a frontline soaked for the team.
    pub tanked: i64,
    pub gold: i64,
    /// Kills of a champion the player immobilized that a teammate joined in on
    /// (`immobilizeAndKillWithAlly`); `None` where the row has no challenges, as the client's own
    /// rows have none.
    pub crowd_control: Option<i64>,
    /// Healing and shielding on teammates; `None` where the row says neither, as the client's own
    /// rows do not.
    pub healing: Option<i64>,
    pub vision: i64,
    /// The role the line played (`role::decide`).
    pub role: Option<Role>,
    /// The Rift position the role was read with (`role::decide`); `None` in ARAM, and where
    /// nothing says.
    pub position: Option<Position>,
    pub champion: i64,
}

impl Line {
    /// A part the game's lines are averaged on ([`SHARED`]).
    fn shared(&self, part: usize) -> Option<i64> {
        match part {
            KILLS => Some(self.kills),
            ASSISTS => Some(self.assists),
            DAMAGE => Some(self.damage),
            TANKED => Some(self.tanked),
            GOLD => Some(self.gold),
            CROWD_CONTROL => self.crowd_control,
            VISION => Some(self.vision),
            _ => None,
        }
    }
}

/// No single part may count for more than three typical lines.
const CAP: f64 = 3.0;
/// A part whose game average is below this says nothing (vision in ARAM, crowd control in a game
/// where nobody set up a kill).
const MEANINGFUL: f64 = 1.0;
/// The logistic curve's steepness: lines in one game sit close together (an ARAM team shares most
/// fights), so the curve is steep around the middle and flat at both ends.
const STEEPNESS: f64 = 4.0;
/// `1 − ln(1.5)/k`: a line typical in every part scores 6.0 before its mode's shift ([`shift`]).
const CENTRE: f64 = 1.0 - 0.405_465_108_108_164_4 / STEEPNESS;
/// What is added to a part's ratio and to its typical ratio, as a share of the role's typical one:
/// crowd control and healing, which many lines of a role barely do, so that a little more or less
/// of them does not swing the score.
const FLOOR: [f64; PARTS] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.5, 0.0];

/// How much each part counts on the Rift, by role, in the parts' order: kills, assists, damage,
/// damage taken and mitigated, gold, crowd control, survival, healing, vision. The shape is the one
/// fitted on WeGame's MVPs and SVPs (October 2026), minions folded into gold. Each role then gives
/// part of it to what the role is for: a tank 0.10 to crowd control and 0.06 more to damage taken,
/// a support 0.10 to crowd control, 0.08 to healing and 0.06 more to vision, a fighter 0.0333 to
/// crowd control; a tank's and a support's own shape counts kills less and assists more. These were
/// set, not fitted. Mages, assassins and marksmen keep the shape, as does a line without a role.
const RIFT_WEIGHTS: [(Option<Role>, [f64; PARTS]); 7] = [
    (None, [0.12, 0.09, 0.09, 0.05, 0.42, 0.0, 0.19, 0.0, 0.04]),
    (
        Some(Role::Tank),
        [
            0.042, 0.1344, 0.0756, 0.102, 0.3528, 0.1, 0.1596, 0.0, 0.0336,
        ],
    ),
    (
        Some(Role::Support),
        [
            0.038, 0.1216, 0.0684, 0.038, 0.3192, 0.1, 0.1444, 0.08, 0.0904,
        ],
    ),
    (
        Some(Role::Mage),
        [0.12, 0.09, 0.09, 0.05, 0.42, 0.0, 0.19, 0.0, 0.04],
    ),
    (
        Some(Role::Assassin),
        [0.12, 0.09, 0.09, 0.05, 0.42, 0.0, 0.19, 0.0, 0.04],
    ),
    (
        Some(Role::Marksman),
        [0.12, 0.09, 0.09, 0.05, 0.42, 0.0, 0.19, 0.0, 0.04],
    ),
    (
        Some(Role::Fighter),
        [
            0.116, 0.087, 0.087, 0.0483, 0.406, 0.0333, 0.1837, 0.0, 0.0387,
        ],
    ),
];
/// The same for ARAM and Hextech ARAM, which have no vision to speak of.
const ARAM_WEIGHTS: [(Option<Role>, [f64; PARTS]); 7] = [
    (
        None,
        [
            0.0968, 0.0968, 0.1075, 0.0968, 0.3656, 0.0, 0.2366, 0.0, 0.0,
        ],
    ),
    (
        Some(Role::Tank),
        [
            0.0361, 0.1265, 0.0903, 0.1413, 0.3071, 0.1, 0.1987, 0.0, 0.0,
        ],
    ),
    (
        Some(Role::Support),
        [
            0.0353, 0.1234, 0.0882, 0.0794, 0.2998, 0.1, 0.194, 0.08, 0.0,
        ],
    ),
    (
        Some(Role::Mage),
        [
            0.0968, 0.0968, 0.1075, 0.0968, 0.3656, 0.0, 0.2366, 0.0, 0.0,
        ],
    ),
    (
        Some(Role::Assassin),
        [
            0.0968, 0.0968, 0.1075, 0.0968, 0.3656, 0.0, 0.2366, 0.0, 0.0,
        ],
    ),
    (
        Some(Role::Marksman),
        [
            0.0968, 0.0968, 0.1075, 0.0968, 0.3656, 0.0, 0.2366, 0.0, 0.0,
        ],
    ),
    (
        Some(Role::Fighter),
        [
            0.0935, 0.0935, 0.1039, 0.0935, 0.3534, 0.0333, 0.2287, 0.0, 0.0,
        ],
    ),
];
/// How far each role's lines are spread around a typical line, `x' = 1 + gain × (x − 1)`, so that
/// every role's scores spread as wide as its family's; 1.0 without a role.
const RIFT_GAIN: [(Role, f64); 6] = [
    (Role::Tank, 1.047),
    (Role::Support, 1.177),
    (Role::Mage, 0.998),
    (Role::Assassin, 0.961),
    (Role::Marksman, 0.955),
    (Role::Fighter, 0.937),
];
const ARAM_GAIN: [(Role, f64); 6] = [
    (Role::Tank, 0.997),
    (Role::Support, 0.966),
    (Role::Mage, 1.034),
    (Role::Assassin, 1.028),
    (Role::Marksman, 0.987),
    (Role::Fighter, 0.961),
];

fn is_aram(game_mode: &str) -> bool {
    matches!(game_mode.to_ascii_uppercase().as_str(), "ARAM" | "KIWI")
}

fn weights(game_mode: &str, role: Option<Role>) -> &'static [f64; PARTS] {
    let table = if is_aram(game_mode) {
        &ARAM_WEIGHTS
    } else {
        &RIFT_WEIGHTS
    };
    table
        .iter()
        .find(|(known, _)| role.is_some() && *known == role)
        .map_or(&table[0].1, |(_, weights)| weights)
}

fn gain(game_mode: &str, role: Option<Role>) -> f64 {
    let table = if is_aram(game_mode) {
        &ARAM_GAIN
    } else {
        &RIFT_GAIN
    };
    role.and_then(|role| table.iter().find(|(known, _)| *known == role))
        .map_or(1.0, |(_, gain)| *gain)
}

/// The centre's shift per game mode, so that the mode's lines average 6.0: most lines fall a
/// little short of typical in some part. Every mode without tables (Arena, URF, …) takes the
/// Rift's, unmeasured, with the Rift's weights and gains.
fn shift(game_mode: &str) -> f64 {
    match game_mode.to_ascii_uppercase().as_str() {
        "SWIFTPLAY" => -0.0231,
        "ARAM" => -0.0091,
        "KIWI" => -0.0098,
        _ => -0.028,
    }
}

/// What the average line of a mode does a minute, for a line scored alone ([`lite_score`]):
/// kills, assists, damage, damage taken plus mitigated, gold, vision score, then deaths. Measured
/// on the full games of December 2026's sample: 50,510 lines of `CLASSIC`, 13,070 of `SWIFTPLAY`,
/// 18,150 of `ARAM` and 18,900 of `KIWI`. Arena and the rotating modes have none.
fn per_minute(game_mode: &str) -> Option<[f64; 7]> {
    Some(match game_mode.to_ascii_uppercase().as_str() {
        "CLASSIC" => [0.2376, 0.2955, 757.9, 1684.0, 419.2, 1.019, 0.2384],
        "SWIFTPLAY" => [0.3139, 0.3425, 1004.0, 2248.0, 785.7, 0.862, 0.3148],
        "ARAM" => [0.62, 1.477, 1649.0, 3333.0, 740.5, 0.004956, 0.6217],
        "KIWI" => [0.6722, 1.533, 2247.0, 4903.0, 967.7, 0.005166, 0.6735],
        _ => return None,
    })
}

// ---- What a role usually does (`data/scoring-typical.json`) ----

/// The typical ratios, measured on December 2026's sample: per game mode, the ratio of a line's
/// part to its game's average that a role, and a champion played as that role, usually reach
/// (`t`). Already shrunk: a role's toward its mode's, `(Σr + 50·t_mode) / (n + 50)`; a champion's
/// toward its role's, by 5 lines for kills, assists, damage, gold and vision, 20 for survival, 2
/// for damage taken, 1 for crowd control and healing.
#[derive(Debug, Deserialize)]
struct Typical {
    modes: HashMap<String, ModeTypical>,
}

/// Typical ratios in the parts' order, `null` where no line had the part.
type Ratios = Vec<Option<f64>>;

/// One game mode's typical ratios. Positions are the Rift's five and `""` for a line without one,
/// ARAM's only.
#[derive(Debug, Deserialize)]
struct ModeTypical {
    mode: Ratios,
    /// By position and role.
    role: HashMap<String, HashMap<Role, Ratios>>,
    /// By position, champion and role; the last number of each list is its lines.
    champion: HashMap<String, HashMap<i64, HashMap<Role, Ratios>>>,
}

impl ModeTypical {
    /// (t, t_role) of one part of one line: the champion's as the role (at its Rift position),
    /// else the role's, else the mode's; the mode's for both without a role.
    fn of(&self, position: &str, champion: i64, role: Option<Role>, part: usize) -> (f64, f64) {
        let mode = self.mode.get(part).copied().flatten().unwrap_or(1.0);
        let Some(role) = role else {
            return (mode, mode);
        };
        let at = |list: Option<&Ratios>| list.and_then(|t| t.get(part).copied().flatten());
        let role_t = at(self.role.get(position).and_then(|roles| roles.get(&role))).unwrap_or(mode);
        let champion_t = at(self
            .champion
            .get(position)
            .and_then(|champions| champions.get(&champion))
            .and_then(|roles| roles.get(&role)))
        .unwrap_or(role_t);
        (champion_t, role_t)
    }
}

/// The table's text, compiled in.
const TYPICAL: &str = include_str!("../data/scoring-typical.json");

static PARSED_TYPICAL: LazyLock<Typical> = LazyLock::new(|| {
    serde_json::from_str(TYPICAL).expect("data/scoring-typical.json parses (a test reads it)")
});

/// A game's table, and whether its lines are looked up by their Rift position: a mode without
/// tables (Arena, URF, …) reads `CLASSIC`'s without positions.
fn typical_of(game_mode: &str) -> (&'static ModeTypical, bool) {
    let mode = game_mode.to_ascii_uppercase();
    let modes = &PARSED_TYPICAL.modes;
    let table = modes
        .get(&mode)
        .or_else(|| modes.get("CLASSIC"))
        .expect("the table has CLASSIC");
    (table, matches!(mode.as_str(), "CLASSIC" | "SWIFTPLAY"))
}

/// `min((r + f) / (t + f), CAP)` for one part of `line`, `f` the part's floor.
fn normalised(table: &ModeTypical, line: &Line, positions: bool, part: usize, r: f64) -> f64 {
    let position = match (positions, line.position) {
        (true, Some(position)) => position.key(),
        _ => "",
    };
    let (t, t_role) = table.of(position, line.champion, line.role, part);
    let floor = FLOOR[part] * t_role;
    ((r + floor) / (t + floor)).min(CAP)
}

/// How many typical lines each line of one game was worth (`x`): each part is the line's value
/// over the game's average (its total over the lines, so ten lines totalling ten average exactly
/// one), against the ratio its role and champion usually reach ([`ModeTypical::of`]), weighted
/// by its role's weights. A part any line lacks, or whose average is under [`MEANINGFUL`], counts
/// for no one, its weight included. Survival is `(the game's average deaths + 1) / (deaths + 1)`;
/// healing is set against the game's average damage to champions, and counts only where the line
/// says it.
fn game_x(lines: &[Line], game_mode: &str) -> Vec<f64> {
    let count = lines.len() as f64;
    let mut average = [None; PARTS];
    for part in SHARED {
        let values: Option<Vec<i64>> = lines.iter().map(|line| line.shared(part)).collect();
        average[part] = values.map(|values| values.iter().sum::<i64>() as f64 / count);
    }
    let deaths = lines.iter().map(|line| line.deaths).sum::<i64>() as f64 / count;
    let rift = !is_aram(game_mode);
    let (table, positions) = typical_of(game_mode);
    lines
        .iter()
        .map(|line| {
            let (mut total, mut weight) = (0.0, 0.0);
            for (part, &w) in weights(game_mode, line.role).iter().enumerate() {
                if w <= 0.0 || (part == VISION && !rift) {
                    continue;
                }
                let r = match part {
                    SURVIVAL => (deaths + 1.0) / (line.deaths as f64 + 1.0),
                    HEALING => match (line.healing, average[DAMAGE]) {
                        (Some(healing), Some(damage)) if damage >= MEANINGFUL => {
                            healing as f64 / damage
                        }
                        _ => continue,
                    },
                    _ => match (line.shared(part), average[part]) {
                        (Some(value), Some(usual)) if usual >= MEANINGFUL => value as f64 / usual,
                        _ => continue,
                    },
                };
                total += w * normalised(table, line, positions, part, r);
                weight += w;
            }
            total / weight
        })
        .collect()
}

/// A line's score from its `x`: `10 / (1 + e^(−k·(x' − c)))`, `x' = 1 + gain·(x − 1)` and `c` the
/// centre with its mode's shift.
fn score_of(x: f64, game_mode: &str, role: Option<Role>) -> f64 {
    let moved = 1.0 + gain(game_mode, role) * (x - 1.0);
    10.0 / (1.0 + (-STEEPNESS * (moved - (CENTRE + shift(game_mode)))).exp())
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// A game's score as shown: to a tenth.
pub fn shown(score: f64) -> f64 {
    round1(score)
}

/// Each line's score in one game of `game_mode`, in the order given, as scored ([`game_x`],
/// [`score_of`]): what [`awards`] is decided on, so that of two lines shown at the same tenth the
/// better is the MVP. A line typical in every part scores 6.3 on the Rift and 6.1 in ARAM, and each
/// mode's lines average 6.0, since most fall a little short of typical in some part. No line can
/// score past 10.
pub fn exact_scores(lines: &[Line], game_mode: &str) -> Vec<f64> {
    if lines.is_empty() {
        return Vec::new();
    }
    game_x(lines, game_mode)
        .into_iter()
        .zip(lines)
        .map(|(x, line)| score_of(x, game_mode, line.role))
        .collect()
}

/// [`exact_scores`] as shown, to a tenth.
pub fn game_scores(lines: &[Line], game_mode: &str) -> Vec<f64> {
    exact_scores(lines, game_mode)
        .into_iter()
        .map(round1)
        .collect()
}

/// One line's score where only the player's own row is known, as in the client's own list: set
/// against the average line of its mode over the same `seconds` ([`per_minute`]) instead of the
/// game's other lines, with the same typical ratios, weights, gain and shift, and without crowd
/// control and healing, which that row does not carry. It cannot tell a bloody game from a quiet
/// one, so it agrees less with the scoreboard's. As scored; `None` for a mode without an average
/// line, or a game without a length.
pub fn lite_score(line: &Line, game_mode: &str, seconds: i64) -> Option<f64> {
    let average = per_minute(game_mode)?;
    if seconds <= 0 {
        return None;
    }
    let minutes = seconds as f64 / 60.0;
    let rift = !is_aram(game_mode);
    let (table, positions) = typical_of(game_mode);
    let (mut total, mut weight) = (0.0, 0.0);
    for (part, &w) in weights(game_mode, line.role).iter().enumerate() {
        if w <= 0.0 || part == CROWD_CONTROL || part == HEALING || (part == VISION && !rift) {
            continue;
        }
        let r = if part == SURVIVAL {
            (average[6] * minutes + 1.0) / (line.deaths as f64 + 1.0)
        } else {
            let index = match part {
                KILLS => 0,
                ASSISTS => 1,
                DAMAGE => 2,
                TANKED => 3,
                GOLD => 4,
                _ => 5,
            };
            let usual = average[index] * minutes;
            if usual < MEANINGFUL {
                continue;
            }
            line.shared(part).unwrap_or(0) as f64 / usual
        };
        total += w * normalised(table, line, positions, part, r);
        weight += w;
    }
    Some(score_of(total / weight, game_mode, line.role))
}

/// The best score of the winning side is the MVP and the best of the losing side the SVP. Needs
/// exactly one winning and one losing side; a draw of scores goes to the earlier line. Give it the
/// scores as scored ([`exact_scores`]): rounded, two lines shown at the same tenth would draw.
pub fn awards(scores: &[f64], won: &[bool]) -> Vec<Option<Award>> {
    let best = |side: bool| {
        (0..scores.len())
            .filter(|&index| won.get(index) == Some(&side))
            .fold(None, |best: Option<usize>, index| match best {
                Some(current) if scores[current] >= scores[index] => Some(current),
                _ => Some(index),
            })
    };
    let mut awards = vec![None; scores.len()];
    if let (Some(mvp), Some(svp)) = (best(true), best(false)) {
        awards[mvp] = Some(Award::Mvp);
        awards[svp] = Some(Award::Svp);
    }
    awards
}

/// 峡谷评级's lower bounds on a recent strength, S+ to E; anything lower is F. A strength is the
/// share of players below it, in tenths ([`strength`]), so each band holds a fixed share of them:
/// S+ the best 5%, S the next 10%, A 15%, B and C 20% each either side of the middle, D 15%, E 10%
/// and F the last 5%.
pub const FORM_GRADES: [f64; 7] = [9.5, 8.5, 7.0, 5.0, 3.0, 1.5, 0.5];
/// The same for one game's score, where the game's average player stands at 6.0, a B.
pub const GAME_GRADES: [f64; 7] = [9.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0];
/// The grades' letters, best first.
pub const GRADE_LETTERS: [&str; 8] = ["S+", "S", "A", "B", "C", "D", "E", "F"];

/// The grade, 0 (S+) to 7 (F), of `score` on `bands`.
pub fn grade(score: f64, bands: &[f64; 7]) -> u8 {
    bands
        .iter()
        .position(|&floor| score >= floor)
        .unwrap_or(bands.len()) as u8
}

/// Where a tier stands against the middle of its scheme: a title never says the opposite of the
/// tier beside it, and the in-game callout names the enemies either side of it. A ranking splits
/// around its middle tier (of five, the first two are above and the last two below; of two,
/// neither is the middle); of the eight grades, B and C, the bands either side of an ordinary
/// player's form, are the middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lean {
    Above,
    Middle,
    Below,
}

/// The [`Lean`] of `tier` of `tiers`, or of `grade` (0 S+ to 7 F) where the scheme grades.
pub fn lean(tier: u8, tiers: u8, grade: Option<u8>) -> Lean {
    let order = match grade {
        Some(grade) if grade <= 2 => Ordering::Less,
        Some(grade) if grade >= 5 => Ordering::Greater,
        Some(_) => Ordering::Equal,
        None => (2 * u16::from(tier) + 1).cmp(&u16::from(tiers)),
    };
    match order {
        Ordering::Less => Lean::Above,
        Ordering::Equal => Lean::Middle,
        Ordering::Greater => Lean::Below,
    }
}

/// The average player's kills, deaths and assists a game in `game_mode`, measured on the games
/// WeGame scored (`fixtures/wegame/calibration.json`: 1,260 Rift lines, 1,390 ARAM lines). An
/// ARAM game holds about twice the Rift's kills and deaths and over three times its assists, so a
/// count says little until it is set against its mode. Other modes (Arena, URF, …) have none.
pub fn average_line(game_mode: &str) -> Option<[f64; 3]> {
    match game_mode {
        "CLASSIC" => Some([5.1, 5.2, 7.5]),
        "ARAM" | "KIWI" => Some([11.1, 11.1, 25.6]),
        _ => None,
    }
}

/// A player's kills, deaths and assists against the average player's of each game's mode, where
/// 1.0 is that average: over the `games` whose mode has one ([`average_line`]), totals against
/// totals.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pace {
    pub games: u32,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
}

impl Pace {
    /// From each game's kills, deaths and assists and its mode's average line; `None` without a
    /// game.
    pub fn of(lines: impl IntoIterator<Item = ([i64; 3], [f64; 3])>) -> Option<Self> {
        let (mut games, mut own, mut usual) = (0u32, [0.0; 3], [0.0; 3]);
        for (line, average) in lines {
            games += 1;
            for stat in 0..3 {
                own[stat] += line[stat] as f64;
                usual[stat] += average[stat];
            }
        }
        (games > 0).then(|| Self {
            games,
            kills: own[0] / usual[0],
            deaths: own[1] / usual[1],
            assists: own[2] / usual[2],
        })
    }
}

/// What recent games say about a player beyond the tier: one title, of the tier's own leaning
/// ([`form_title`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormTitle {
    // ---- Above the middle ----
    /// Three or more wins in a row: 版本答案.
    OnAStreak,
    /// Dies at most 0.65 times as often as the mode's average player: 峡谷永生者.
    Immortal,
    /// Kills at least 1.35 times the average: 人头收割机.
    Reaper,
    /// Assists at least 1.3 times the average: 团战发动机.
    Playmaker,
    /// Two games in three won, over eight games or more: 常胜将军.
    Winner,
    /// The games' scores scatter at most 0.87 times as far as an ordinary player's
    /// ([`STEADY_SPREAD`]), over eight scored games, above the middle: 定海神针.
    RockSolid,
    /// Above the middle with nothing else standing out: 靠谱队友.
    Reliable,
    // ---- Any tier ----
    /// Kills and deaths both at least 1.2 times the average: 一换一专业户.
    Trader,
    /// Assists at least 1.2 times the average, kills at most 0.85: 峡谷慈善家.
    Helper,
    /// The games' scores scatter at least 1.11 times as far as an ordinary player's
    /// ([`WILD_SPREAD`]), over eight scored games, at or below the middle: 峡谷老虎机.
    SlotMachine,
    /// At the middle with nothing standing out: 正常发挥.
    Steady,
    // ---- Below the middle ----
    /// Three or more losses in a row: 排位慈善家.
    GivingAway,
    /// Kills at most 0.55 times the average and deaths at least 1.1: 电竞菩萨.
    Bodhisattva,
    /// Deaths at least 1.3 times the average: 黑白电视机资深会员.
    GreyScreen,
    /// Kills and assists both at most 0.65 times the average: 团战观众.
    Spectator,
    /// A third of the games won or fewer, over eight games or more: 峡谷观光客.
    Tourist,
    /// Below the middle with nothing else standing out: 陪跑选手.
    AlongForTheRide,
}

/// The title recent form earns beside a tier that leans `lean`: the first that fits of the
/// leaning's own, then of those any tier may have, then of how steady the games were, else the
/// leaning's plain one. Kills, deaths and assists are read against each game's mode ([`Pace`]), so
/// an ARAM player's ten deaths are an ordinary game, and a tier above the middle never gets a title
/// below it, nor the other way round. Needs five games, five with a mode's average for what the
/// counts say, and eight scored ones for how steady they were (`RecentForm::spread`).
pub fn form_title(form: &RecentForm, lean: Lean) -> Option<FormTitle> {
    use FormTitle::*;
    if form.games < 5 {
        return None;
    }
    let pace = form.pace.filter(|pace| pace.games >= 5);
    let paced = |test: fn(&Pace) -> bool| pace.as_ref().is_some_and(test);
    let won = f64::from(form.wins) / f64::from(form.games);
    let many = form.games >= 8;
    let own: Vec<(bool, FormTitle)> = match lean {
        Lean::Above => vec![
            (form.streak >= 3, OnAStreak),
            (paced(|pace| pace.deaths <= 0.65), Immortal),
            (paced(|pace| pace.kills >= 1.35), Reaper),
            (paced(|pace| pace.assists >= 1.3), Playmaker),
            (many && won >= 2.0 / 3.0, Winner),
        ],
        Lean::Middle => vec![
            (form.streak >= 3, OnAStreak),
            (form.streak <= -3, GivingAway),
        ],
        Lean::Below => vec![
            (form.streak <= -3, GivingAway),
            (
                paced(|pace| pace.kills <= 0.55 && pace.deaths >= 1.1),
                Bodhisattva,
            ),
            (paced(|pace| pace.deaths >= 1.3), GreyScreen),
            (
                paced(|pace| pace.kills <= 0.65 && pace.assists <= 0.65),
                Spectator,
            ),
            (many && won <= 1.0 / 3.0, Tourist),
        ],
    };
    let any = [
        (
            paced(|pace| pace.kills >= 1.2 && pace.deaths >= 1.2),
            Trader,
        ),
        (
            paced(|pace| pace.assists >= 1.2 && pace.kills <= 0.85),
            Helper,
        ),
    ];
    let spread = form.spread;
    let steadiness = match lean {
        Lean::Above => (
            spread.is_some_and(|spread| spread <= STEADY_SPREAD),
            RockSolid,
        ),
        Lean::Middle | Lean::Below => (
            spread.is_some_and(|spread| spread >= WILD_SPREAD),
            SlotMachine,
        ),
    };
    let plain = match lean {
        Lean::Above => Reliable,
        Lean::Middle => Steady,
        Lean::Below => AlongForTheRide,
    };
    Some(
        own.into_iter()
            .chain(any)
            .chain([steadiness])
            .find_map(|(fits, title)| fits.then_some(title))
            .unwrap_or(plain),
    )
}

/// A spread ([`Strength::spread`]) at or below this is steady enough for 定海神针, at or above
/// [`WILD_SPREAD`] wild enough for 峡谷老虎机: the steadiest and the wildest sixth of the sampled
/// players, the Rift's and ARAM's together.
pub const STEADY_SPREAD: f64 = 0.87;
pub const WILD_SPREAD: f64 = 1.11;

// ---- Recent strength: the games' scores, weighed and read against the players winer measured ----

/// Each game one older counts this much less, so about twenty-three games halve a game's weight
/// (the owner's choice of 2026-11-14, with the fifty-game window; 0.93 before).
pub const RECENCY: f64 = 0.97;
/// A game in which someone else left or idled counts this much: four played against five, or five
/// against four, say little about the player.
pub const AWAY_WEIGHT: f64 = 0.4;
/// The win rate's share. A game's score already holds most of what wins games, so the result
/// itself counts little, and only after five wins and five losses are added to it.
pub const WIN_SHARE: f64 = 0.05;
const WIN_PRIOR: (f64, f64) = (5.0, 10.0);
/// A game read against the mode's average instead of its own players says less: its prior weighs
/// this many times as many games (measured 1.05 on the Rift, 1.39 in ARAM).
const LITE_PRIOR: f64 = 1.22;
/// The newest five games against the next fifteen nudge the strength by a tenth of the difference,
/// never more than 0.2 either way, once ten games have scores. The trend is a recent swing, so it
/// keeps to the newest twenty however long the window.
const TREND_GAMES: usize = 10;
const TREND_RECENT: usize = 5;
const TREND_BEFORE: usize = 15;
const TREND_GAIN: f64 = 0.1;
const TREND_CAP: f64 = 0.2;
/// A spread is read from this many scored games.
const SPREAD_GAMES: usize = 8;

/// What the recent strength knows of a kind of game, measured on real players' newest games from
/// the shard's server, each scored as the scoreboard scores it and kept to its fifty-game window
/// (`fixtures/sgp/histories-2026-12.json`, December 2026): 151 sampled players' games of one queue
/// on the Rift, 79 in the two ARAMs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Model {
    /// The average line's score: where few games leave a player, and where a strength of 5.0
    /// stands. Every position's and every role's average line scores within 0.05 of it.
    baseline: f64,
    /// How many games the average weighs as before a player's own pull them away from it: a game's
    /// score scatters around the player's own level (by 1.66 on the Rift, 1.12 in ARAM) far more
    /// than the players' levels do around each other (0.49, 0.30), and the prior is the ratio of
    /// their squares.
    prior: f64,
    /// The standard deviation of the sampled players' raw strengths, their games scored against
    /// each game's players and against the mode's average.
    spread_of_players: [f64; 2],
    /// The sampled players' median spread of game scores, both ways.
    spread: [f64; 2],
}

const RIFT_MODEL: Model = Model {
    baseline: 5.98,
    prior: 12.0,
    spread_of_players: [0.390, 0.379],
    spread: [1.656, 1.726],
};
const ARAM_MODEL: Model = Model {
    baseline: 5.99,
    prior: 14.0,
    spread_of_players: [0.250, 0.230],
    spread: [1.084, 1.175],
};
/// Arena and the rotating modes were not measured: between the two.
const OTHER_MODEL: Model = Model {
    baseline: 5.99,
    prior: 13.0,
    spread_of_players: [0.320, 0.305],
    spread: [1.370, 1.451],
};

impl Model {
    fn of(family: ModeFamily) -> &'static Self {
        match family {
            ModeFamily::Rift => &RIFT_MODEL,
            ModeFamily::Aram => &ARAM_MODEL,
            ModeFamily::Arena | ModeFamily::Other => &OTHER_MODEL,
        }
    }
}

/// One counted game as [`strength`] reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Played {
    /// The game's score as shown: against its other lines ([`game_scores`]), as the scoreboard
    /// shows it, or against the mode's average line where only this player's row is known (`lite`,
    /// [`lite_score`]); `None` where neither can be had.
    pub score: Option<f64>,
    pub lite: bool,
    pub win: bool,
    /// Someone else in the game left or idled.
    pub away: bool,
    pub family: Option<ModeFamily>,
}

/// A player's recent strength.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strength {
    /// 0–10, to a tenth: the share of players whose raw strength is lower, in tenths, so 5.0 is a
    /// player with an average line in every game and 9.0 better than nine in ten; then the trend.
    pub score: f64,
    /// How far the games' scores scatter around their weighted mean, against how far an ordinary
    /// player's do (1.0); from [`SPREAD_GAMES`] scored games.
    pub spread: Option<f64>,
}

/// The recent strength of `games`, newest first; `None` without a game. The kind of game most of
/// them are decides what they are read against ([`Model`]).
///
/// - **Performance**: the games' scores as shown, each weighed `0.97^i` for the `i`-th newest and
///   by [`AWAY_WEIGHT`] where someone else left, then averaged; then pulled toward the average line
///   by `c = n / (n + prior)`, where `n` is how many games the weights add up to (`(Σw)² / Σw²`,
///   about 42 for fifty games) and the prior is 12 games on the Rift and 14 in ARAM (1.22 times
///   that for games read against the mode's average). The score already sets each line against
///   its role, so no position or role is set apart here.
/// - **Win score**: `10 × (wins + 5) / (games + 10)` over every counted game.
/// - **Raw strength**: `0.95 × performance + 0.05 × win score`, read on a normal curve around a
///   player with an average line in every game and half of them won, as wide as the sampled
///   players' raw strengths spread: the share of players below, in tenths, so that player is 5.0.
/// - **Trend**: the newest five scores against the next fifteen, a tenth of the difference, at most
///   ±0.2, once ten games have scores.
pub fn strength(games: &[Played]) -> Option<Strength> {
    let reading = reading(games)?;
    let model = reading.model;
    // An average line in every game, half of them won.
    let middle = (1.0 - WIN_SHARE) * model.baseline + WIN_SHARE * 5.0;
    let sd = model.spread_of_players[usize::from(reading.lite)];
    let share = 10.0 * normal_cdf((reading.raw - middle) / sd);
    Some(Strength {
        score: round1((share + reading.trend).clamp(0.0, 10.0)),
        spread: reading.spread,
    })
}

/// What [`strength`] reads from `games` before setting it against the sampled players.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Reading {
    /// `0.95 × performance + 0.05 × win score`.
    raw: f64,
    /// Some scored game was read against its mode's average.
    lite: bool,
    model: &'static Model,
    spread: Option<f64>,
    trend: f64,
}

fn reading(games: &[Played]) -> Option<Reading> {
    if games.is_empty() {
        return None;
    }
    let scored: Vec<(f64, f64)> = games
        .iter()
        .filter_map(|game| game.score.map(|score| (score, game)))
        .enumerate()
        .map(|(index, (score, game))| {
            let away = if game.away { AWAY_WEIGHT } else { 1.0 };
            (score, RECENCY.powi(index as i32) * away)
        })
        .collect();
    let lite = games.iter().any(|game| game.lite && game.score.is_some());
    let model = Model::of(main_family(games));
    let total: f64 = scored.iter().map(|(_, weight)| weight).sum();
    let mean = (total > 0.0).then(|| {
        scored
            .iter()
            .map(|(score, weight)| score * weight)
            .sum::<f64>()
            / total
    });
    let performance = mean.map_or(model.baseline, |mean| {
        let squares: f64 = scored.iter().map(|(_, weight)| weight * weight).sum();
        let games = total * total / squares;
        let prior = model.prior * if lite { LITE_PRIOR } else { 1.0 };
        let confidence = games / (games + prior);
        confidence * mean + (1.0 - confidence) * model.baseline
    });
    let wins = games.iter().filter(|game| game.win).count() as f64;
    let win_score = 10.0 * (wins + WIN_PRIOR.0) / (games.len() as f64 + WIN_PRIOR.1);
    let spread = mean.filter(|_| scored.len() >= SPREAD_GAMES).map(|mean| {
        let variance = scored
            .iter()
            .map(|(score, weight)| weight * (score - mean).powi(2))
            .sum::<f64>()
            / total;
        variance.sqrt() / model.spread[usize::from(lite)]
    });
    Some(Reading {
        raw: (1.0 - WIN_SHARE) * performance + WIN_SHARE * win_score,
        lite,
        model,
        spread,
        trend: trend(&scored),
    })
}

/// The kind of game most of `games` are, the newest game's of those tied; the Rift's for none.
fn main_family(games: &[Played]) -> ModeFamily {
    let count = |family| {
        games
            .iter()
            .filter(|game| game.family == Some(family))
            .count()
    };
    let mut main: Option<(ModeFamily, usize)> = None;
    for family in games.iter().filter_map(|game| game.family) {
        let games = count(family);
        if main.is_none_or(|(_, most)| games > most) {
            main = Some((family, games));
        }
    }
    main.map_or(ModeFamily::Rift, |(family, _)| family)
}

/// The newest [`TREND_RECENT`] scores against the next [`TREND_BEFORE`]: a tenth of the difference, at most
/// [`TREND_CAP`] either way; nothing before [`TREND_GAMES`] games have scores.
fn trend(scored: &[(f64, f64)]) -> f64 {
    if scored.len() < TREND_GAMES {
        return 0.0;
    }
    let mean = |games: &[(f64, f64)]| {
        games.iter().map(|(score, _)| score).sum::<f64>() / games.len() as f64
    };
    let (recent, before) = scored.split_at(TREND_RECENT);
    let before = &before[..before.len().min(TREND_BEFORE)];
    (TREND_GAIN * (mean(recent) - mean(before))).clamp(-TREND_CAP, TREND_CAP)
}

/// The standard normal distribution's cumulative probability at `z` (Abramowitz and Stegun 7.1.26,
/// within 1.5e-7).
fn normal_cdf(z: f64) -> f64 {
    let x = z.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * x);
    let poly = t
        * (0.254_829_592
            + t * (-0.284_496_736
                + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    let erf = 1.0 - poly * (-x * x).exp();
    if z >= 0.0 {
        0.5 * (1.0 + erf)
    } else {
        0.5 * (1.0 - erf)
    }
}

/// A recent strength, 0–10 ([`strength`]); `None` without a counted game.
pub fn form_score(form: &RecentForm) -> Option<f64> {
    form.score
}

/// The tier of `count`, best first, that the fixed grade `grade` (0 S+ to 7 F, [`FORM_GRADES`])
/// falls in when the eight grades are spread over the tiers the way [`tiers`] spreads a team: each
/// grade stands at the middle of its slice, `(grade + ½) / 8`. Five tiers take S+ and S, A, B and C,
/// D, E and F; eight are the grades themselves. For one player on their own, where there is no team
/// to rank against.
pub fn tier_of_grade(grade: u8, count: usize) -> u8 {
    let grades = GRADE_LETTERS.len() as f64;
    let count = count.max(1);
    let point = (f64::from(grade.min(7)) + 0.5) / grades * count as f64;
    ((point - 1e-9).floor().max(0.0) as usize).min(count - 1) as u8
}

/// Splits players into `count` tiers by score, best first (tier 0). Each player stands at the
/// middle of their slice of the ranking, `(place + ½) / n`, and takes the tier that point falls in
/// (a point on a boundary goes to the better tier): five players in three tiers split 2 / 1 / 2,
/// four 1 / 2 / 1, two land top and bottom and one alone in the middle; five in five tiers get one
/// each, four in five skip the middle. Unscored players get no tier; ties keep seat order.
pub fn tiers(scores: &[Option<f64>], count: usize) -> Vec<Option<u8>> {
    let mut ranked: Vec<(usize, f64)> = scores
        .iter()
        .enumerate()
        .filter_map(|(index, score)| score.map(|score| (index, score)))
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let (players, count) = (ranked.len() as f64, count.max(1));
    let mut tiers = vec![None; scores.len()];
    for (place, (index, _)) in ranked.iter().enumerate() {
        let point = (place as f64 + 0.5) / players * count as f64;
        tiers[*index] = Some(((point - 1e-9).floor().max(0.0) as usize).min(count - 1) as u8);
    }
    tiers
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recent(
        games: u32,
        wins: u32,
        kills: f64,
        deaths: f64,
        assists: f64,
        streak: i32,
    ) -> RecentForm {
        RecentForm {
            games,
            wins,
            kills,
            deaths,
            assists,
            streak,
            ..RecentForm::default()
        }
    }

    #[test]
    fn grades_follow_fixed_bands_from_s_plus_to_f() {
        assert_eq!(grade(9.5, &FORM_GRADES), 0, "S+ starts at 9.5");
        assert_eq!(grade(9.49, &FORM_GRADES), 1);
        assert_eq!(grade(0.49, &FORM_GRADES), 7, "below every band is F");
        assert_eq!(
            grade(6.0, &GAME_GRADES),
            3,
            "the game's average player is a B"
        );
        let letter = |score| GRADE_LETTERS[usize::from(grade(score, &FORM_GRADES))];
        assert_eq!(
            (letter(5.0), letter(4.9)),
            ("B", "C"),
            "the middle player is between B and C"
        );
        let middling = strength(&played(&[ARAM_MODEL.baseline; 20], 10, ModeFamily::Aram));
        assert_eq!(middling.map(|strength| strength.score), Some(5.0));
    }

    /// Twenty games, ten won, at `pace` against the mode's average, `streak` the run at the top.
    fn paced(kills: f64, deaths: f64, assists: f64, streak: i32) -> RecentForm {
        RecentForm {
            pace: Some(Pace {
                games: 20,
                kills,
                deaths,
                assists,
            }),
            ..recent(20, 10, 5.0, 5.0, 5.0, streak)
        }
    }

    #[test]
    fn a_tier_leans_above_at_or_below_the_middle_of_its_scheme() {
        let five: Vec<Lean> = (0..5).map(|tier| lean(tier, 5, None)).collect();
        assert_eq!(
            five,
            [
                Lean::Above,
                Lean::Above,
                Lean::Middle,
                Lean::Below,
                Lean::Below
            ]
        );
        assert_eq!(
            (lean(0, 2, None), lean(1, 2, None)),
            (Lean::Above, Lean::Below),
            "two tiers have no middle"
        );
        let grades: Vec<Lean> = (0..8).map(|grade| lean(grade, 8, Some(grade))).collect();
        assert_eq!(
            grades,
            [
                Lean::Above,
                Lean::Above,
                Lean::Above,
                Lean::Middle,
                Lean::Middle,
                Lean::Below,
                Lean::Below,
                Lean::Below
            ],
            "S+, S, A above; B, C the middle"
        );
    }

    #[test]
    fn counts_are_read_against_each_games_mode() {
        let rift = average_line("CLASSIC").unwrap();
        let aram = average_line("KIWI").unwrap();
        assert_eq!(average_line("ARAM"), Some(aram));
        assert_eq!(average_line("CHERRY"), None, "Arena has no average here");
        // Ten deaths a game: twice the Rift's average, under ARAM's.
        let ten = Pace::of([([5, 10, 10], rift), ([5, 10, 10], rift)]).unwrap();
        assert!((ten.deaths - 10.0 / 5.2).abs() < 1e-9, "{ten:?}");
        let in_aram = Pace::of([([11, 10, 26], aram)]).unwrap();
        assert!(in_aram.deaths < 1.0 && in_aram.kills < 1.0 && in_aram.assists > 1.0);
        // Games of two modes: totals against totals.
        let both = Pace::of([([0, 0, 0], rift), ([0, 21, 0], aram)]).unwrap();
        assert_eq!(both.games, 2);
        assert!((both.deaths - 21.0 / (5.2 + 11.1)).abs() < 1e-9);
        assert_eq!(Pace::of([]), None);
    }

    #[test]
    fn how_steady_the_games_were_titles_only_where_the_tier_allows() {
        let with = |spread, pace: RecentForm| RecentForm {
            spread: Some(spread),
            ..pace
        };
        let steady = with(0.7, paced(1.0, 1.0, 1.0, 0));
        assert_eq!(form_title(&steady, Lean::Above), Some(FormTitle::RockSolid));
        assert_eq!(form_title(&steady, Lean::Middle), Some(FormTitle::Steady));
        let wild = with(1.3, paced(1.0, 1.0, 1.0, 0));
        assert_eq!(form_title(&wild, Lean::Below), Some(FormTitle::SlotMachine));
        assert_eq!(
            form_title(&wild, Lean::Middle),
            Some(FormTitle::SlotMachine)
        );
        assert_eq!(
            form_title(&wild, Lean::Above),
            Some(FormTitle::Reliable),
            "a good tier is never a slot machine"
        );
        let dying = with(1.3, paced(1.0, 1.5, 1.0, 0));
        assert_eq!(
            form_title(&dying, Lean::Below),
            Some(FormTitle::GreyScreen),
            "what the counts say comes first"
        );
    }

    #[test]
    fn a_title_never_says_the_opposite_of_its_tier() {
        // Dies half as often again as the mode's average, nothing else out of the ordinary.
        let dying = paced(1.0, 1.5, 1.0, 0);
        assert_eq!(form_title(&dying, Lean::Below), Some(FormTitle::GreyScreen));
        assert_eq!(
            form_title(&dying, Lean::Above),
            Some(FormTitle::Reliable),
            "a good tier is never a grey screen"
        );
        assert_eq!(form_title(&dying, Lean::Middle), Some(FormTitle::Steady));
        // Three wins in a row: a streak above or at the middle, never below.
        let winning = paced(1.0, 1.0, 1.0, 3);
        assert_eq!(
            form_title(&winning, Lean::Above),
            Some(FormTitle::OnAStreak)
        );
        assert_eq!(
            form_title(&winning, Lean::Middle),
            Some(FormTitle::OnAStreak)
        );
        assert_eq!(
            form_title(&winning, Lean::Below),
            Some(FormTitle::AlongForTheRide)
        );
        let losing = paced(1.0, 1.0, 1.0, -3);
        assert_eq!(form_title(&losing, Lean::Above), Some(FormTitle::Reliable));
        assert_eq!(
            form_title(&losing, Lean::Below),
            Some(FormTitle::GivingAway)
        );
    }

    #[test]
    fn each_leaning_has_its_titles_the_most_telling_first() {
        use FormTitle::*;
        let above =
            |kills, deaths, assists| form_title(&paced(kills, deaths, assists, 0), Lean::Above);
        assert_eq!(above(1.0, 0.6, 1.0), Some(Immortal));
        assert_eq!(
            above(1.4, 0.6, 1.0),
            Some(Immortal),
            "rarely dying comes first"
        );
        assert_eq!(above(1.4, 1.0, 1.0), Some(Reaper));
        assert_eq!(above(1.0, 1.0, 1.3), Some(Playmaker));
        assert_eq!(
            above(1.25, 1.25, 1.0),
            Some(Trader),
            "then what any tier may be"
        );
        assert_eq!(above(0.8, 1.0, 1.25), Some(Helper));
        assert_eq!(above(1.0, 1.0, 1.0), Some(Reliable));
        let winner = RecentForm {
            wins: 14,
            ..paced(1.0, 1.0, 1.0, 0)
        };
        assert_eq!(form_title(&winner, Lean::Above), Some(Winner));

        let below =
            |kills, deaths, assists| form_title(&paced(kills, deaths, assists, 0), Lean::Below);
        assert_eq!(below(0.5, 1.2, 1.0), Some(Bodhisattva));
        assert_eq!(below(0.8, 1.3, 1.0), Some(GreyScreen));
        assert_eq!(below(0.6, 1.0, 0.6), Some(Spectator));
        assert_eq!(below(1.25, 1.25, 1.0), Some(Trader));
        assert_eq!(below(1.0, 1.0, 1.0), Some(AlongForTheRide));
        let tourist = RecentForm {
            wins: 6,
            ..paced(1.0, 1.0, 1.0, 0)
        };
        assert_eq!(form_title(&tourist, Lean::Below), Some(Tourist));

        let middle =
            |kills, deaths, assists| form_title(&paced(kills, deaths, assists, 0), Lean::Middle);
        assert_eq!(middle(1.25, 1.25, 1.0), Some(Trader));
        assert_eq!(middle(0.8, 1.0, 1.25), Some(Helper));
        assert_eq!(
            middle(1.4, 0.5, 1.4),
            Some(Steady),
            "no praise at the middle"
        );
        assert_eq!(middle(0.5, 1.5, 0.5), Some(Steady), "nor a roast");
    }

    #[test]
    fn titles_need_five_games_and_counts_need_five_with_a_mode() {
        assert_eq!(
            form_title(&recent(4, 4, 9.0, 1.0, 9.0, 4), Lean::Above),
            None,
            "four games say too little"
        );
        // Eight games, mostly Arena: three with a mode's average are too few to read counts from,
        // so only the streak and the win rate speak.
        let arena = RecentForm {
            pace: Some(Pace {
                games: 3,
                kills: 2.0,
                deaths: 0.1,
                assists: 2.0,
            }),
            ..recent(8, 4, 9.0, 1.0, 9.0, 0)
        };
        assert_eq!(form_title(&arena, Lean::Above), Some(FormTitle::Reliable));
        assert_eq!(
            form_title(&recent(20, 10, 4.0, 12.0, 5.0, 0), Lean::Below),
            Some(FormTitle::AlongForTheRide),
            "no pace, no reading of the counts"
        );
    }

    /// An ordinary line, without a role, a position or a champion.
    fn line(kills: i64, deaths: i64, assists: i64, damage: i64) -> Line {
        Line {
            kills,
            deaths,
            assists,
            damage,
            tanked: 30_000,
            gold: 10_000,
            crowd_control: Some(2),
            healing: Some(1_000),
            vision: 20,
            ..Line::default()
        }
    }

    #[test]
    fn a_line_typical_in_every_part_scores_its_modes_centre_and_a_better_one_more() {
        // x = 1, whatever the role: 10 / (1 + e^(4·shift) / 1.5).
        for (mode, centre) in [
            ("CLASSIC", 6.27),
            ("SWIFTPLAY", 6.22),
            ("ARAM", 6.09),
            ("KIWI", 6.09),
            ("URF", 6.27),
        ] {
            for role in [
                None,
                Some(Role::Tank),
                Some(Role::Support),
                Some(Role::Marksman),
            ] {
                let score = super::score_of(1.0, mode, role);
                assert!((score - centre).abs() < 0.005, "{mode} {role:?}: {score}");
            }
        }
        let same = vec![line(5, 5, 5, 20_000); 10];
        let scores = game_scores(&same, "CLASSIC");
        assert!(scores.iter().all(|&score| score == scores[0]), "{scores:?}");
        let mut game = same.clone();
        game[0] = line(15, 2, 10, 45_000);
        game[1] = line(0, 12, 2, 5_000);
        let scores = game_scores(&game, "CLASSIC");
        assert!(scores[0] > 8.0 && scores[0] <= 10.0, "{scores:?}");
        assert!(scores[1] < 4.0, "{scores:?}");
        assert!(scores.iter().all(|score| (0.0..=10.0).contains(score)));
        assert_eq!(game_scores(&[], "CLASSIC"), Vec::<f64>::new());
    }

    #[test]
    fn a_part_nobody_scored_in_or_some_line_lacks_counts_for_no_one() {
        let mut game = vec![
            Line {
                role: Some(Role::Tank),
                crowd_control: None,
                ..line(5, 5, 5, 20_000)
            };
            10
        ];
        let unknown = game_scores(&game, "CLASSIC");
        for line in &mut game {
            line.crowd_control = Some(0);
        }
        assert_eq!(
            game_scores(&game, "CLASSIC"),
            unknown,
            "nobody set up a kill"
        );
        game[0].crowd_control = Some(9);
        game[1].crowd_control = Some(3);
        game[9].crowd_control = None;
        assert_eq!(
            game_scores(&game, "CLASSIC"),
            unknown,
            "one line without the challenges: no line is read on them"
        );
        game[9].crowd_control = Some(0);
        let read = game_scores(&game, "CLASSIC");
        assert!(
            read[0] > unknown[0] && read[2] < unknown[2],
            "{read:?} {unknown:?}"
        );
        // Vision says nothing in ARAM, however much there was.
        let before = game_scores(&game, "KIWI");
        game[0].vision = 80;
        assert_eq!(game_scores(&game, "KIWI"), before);
    }

    #[test]
    fn one_number_stops_counting_at_three_typical_lines() {
        let outlier = |damage: i64| {
            let mut game = vec![line(1, 5, 1, 10_000); 5];
            game[0].damage = damage;
            game_scores(&game, "CLASSIC")[0]
        };
        assert_eq!(
            outlier(10_000_000),
            outlier(100_000_000),
            "past the cap more damage adds nothing"
        );
        assert!(outlier(10_000_000) < 10.0);
    }

    /// How many of WeGame's MVPs and SVPs are winer's over `games` of `fixtures/wegame/`, read as
    /// winer reads a row without items: its champion's first role (dropped where `roles` is
    /// false), no crowd control (no challenges), damage taken without mitigation, no healing, no
    /// position, no champion.
    fn agreement_with_wegame(games: &[Vec<[i64; 12]>], game_mode: &str, roles: bool) -> (i32, i32) {
        let codes = [
            None,
            Some(Role::Tank),
            Some(Role::Support),
            Some(Role::Mage),
            Some(Role::Assassin),
            Some(Role::Marksman),
            Some(Role::Fighter),
        ];
        let (mut mvp, mut svp) = (0, 0);
        for game in games {
            let lines: Vec<Line> = game
                .iter()
                .map(|row| Line {
                    kills: row[1],
                    deaths: row[2],
                    assists: row[3],
                    damage: row[4],
                    tanked: row[5],
                    gold: row[6],
                    vision: row[9],
                    role: if roles { codes[row[11] as usize] } else { None },
                    ..Line::default()
                })
                .collect();
            let won: Vec<bool> = game.iter().map(|row| row[0] == 1).collect();
            // As the scoreboard awards them: on the scores as scored.
            let scores = exact_scores(&lines, game_mode);
            for (row, award) in game.iter().zip(awards(&scores, &won)) {
                match award {
                    Some(Award::Mvp) => mvp += i32::from(row[10] == 1),
                    Some(Award::Svp) => svp += i32::from(row[10] == 2),
                    None => {}
                }
            }
        }
        (mvp, svp)
    }

    #[test]
    fn mvp_and_svp_land_where_wegame_puts_them_as_often_as_measured() {
        #[derive(serde::Deserialize)]
        struct Calibration {
            rift: Vec<Vec<[i64; 12]>>,
            aram: Vec<Vec<[i64; 12]>>,
        }
        let games: Calibration = crate::test_support::fixture("wegame/calibration.json");
        assert_eq!((games.rift.len(), games.aram.len()), (126, 139));
        // Measured for docs/site/rating.md. Setting each role against its own typical line agrees
        // with WeGame less often than the weights fitted on these games did (108 and 105 of 126,
        // 110 and 103 of 139), and a little more often without the roles.
        assert_eq!(
            [
                agreement_with_wegame(&games.rift, "CLASSIC", true),
                agreement_with_wegame(&games.rift, "CLASSIC", false),
                agreement_with_wegame(&games.aram, "KIWI", true),
                agreement_with_wegame(&games.aram, "KIWI", false),
            ],
            [(97, 96), (104, 104), (107, 93), (109, 95)]
        );
    }

    #[test]
    fn a_line_is_read_against_its_role_its_champion_and_its_position() {
        let mut game = vec![line(5, 5, 10, 20_000); 10];
        game[0].role = Some(Role::Tank);
        game[1].role = Some(Role::Marksman);
        for mode in ["CLASSIC", "KIWI"] {
            let scores = exact_scores(&game, mode);
            assert_ne!(scores[0], scores[1], "{mode}: the Rift weighs roles too");
        }
        // The same line of Galio, built as a mage and as a tank: each against its own.
        let galio = |role: Role, position: Option<Position>| Line {
            champion: 3,
            role: Some(role),
            position,
            ..line(5, 5, 10, 20_000)
        };
        game[0] = galio(Role::Mage, None);
        let mage = exact_scores(&game, "CLASSIC")[0];
        game[0] = galio(Role::Tank, None);
        let tank = exact_scores(&game, "CLASSIC")[0];
        assert_ne!(mage, tank);
        // On the Rift a line is read at its position where the table has one.
        game[0] = galio(Role::Tank, Some(Position::Top));
        assert_ne!(exact_scores(&game, "CLASSIC")[0], tank);
        // ARAM has no positions to read.
        game[0] = galio(Role::Tank, None);
        let aram = exact_scores(&game, "KIWI")[0];
        game[0] = galio(Role::Tank, Some(Position::Top));
        assert_eq!(exact_scores(&game, "KIWI")[0], aram);
    }

    #[test]
    fn a_supports_healing_is_one_of_its_parts_and_nobody_elses() {
        // Ten ordinary lines; two supports alike but for what they healed and shielded.
        let mut game = vec![line(5, 5, 10, 20_000); 10];
        game[0].role = Some(Role::Support);
        game[1].role = Some(Role::Support);
        game[2].role = Some(Role::Marksman);
        game[0].healing = Some(30_000);
        game[1].healing = Some(500);
        for mode in ["CLASSIC", "KIWI"] {
            let scores = game_scores(&game, mode);
            assert!(scores[0] > scores[1], "{mode}: {scores:?}");
            // Healing well under a support's usual costs it: the part counts either way.
            let mut unknown = game.clone();
            unknown[1].healing = None;
            let without = game_scores(&unknown, mode);
            assert!(scores[1] < without[1], "{mode}: {scores:?} {without:?}");
            // What one support healed moves no one else's score: healing is set against the game's
            // average damage, not its average healing.
            let mut more = game.clone();
            more[0].healing = Some(60_000);
            let after = game_scores(&more, mode);
            assert_eq!(after[1..], scores[1..], "{mode}");
            // A marksman's healing counts for nothing.
            more[2].healing = Some(60_000);
            assert_eq!(game_scores(&more, mode)[2], after[2], "{mode}");
        }
    }

    #[test]
    fn mvp_and_svp_go_to_the_best_of_each_side() {
        let scores = [7.0, 9.1, 5.0, 8.2, 8.2];
        let won = [true, true, true, false, false];
        assert_eq!(
            awards(&scores, &won),
            vec![None, Some(Award::Mvp), None, Some(Award::Svp), None]
        );
        assert_eq!(
            awards(&[6.0, 6.0], &[true, true]),
            vec![None, None],
            "no losing side, no awards"
        );
    }

    /// `scores`, newest first, of one kind of game, the newest `wins` of them won.
    fn played(scores: &[f64], wins: usize, family: ModeFamily) -> Vec<Played> {
        scores
            .iter()
            .enumerate()
            .map(|(index, &score)| Played {
                score: Some(score),
                lite: false,
                win: index < wins,
                away: false,
                family: Some(family),
            })
            .collect()
    }

    fn score_of(games: &[Played]) -> f64 {
        strength(games).unwrap().score
    }

    #[test]
    fn strength_reads_every_games_score_and_needs_games() {
        assert_eq!(strength(&[]), None);
        let window = crate::analysis::RECENT_GAMES;
        let rift = |score, wins| score_of(&played(&vec![score; window], wins, ModeFamily::Rift));
        let half = window / 2;
        assert!(
            rift(7.0, half) > 9.0 && rift(5.0, half) < 1.0,
            "{} {}",
            rift(7.0, half),
            rift(5.0, half)
        );
        // Winning counts a twentieth: half the window's games more won count for less than half a
        // point more in every game.
        let average = RIFT_MODEL.baseline;
        let (fewer, more) = (rift(average, window / 4), rift(average, window * 3 / 4));
        assert!(
            more > fewer && more < rift(average + 0.56, window / 4),
            "{fewer} {more}"
        );
        // Two great games are not a window of good ones.
        let two = score_of(&played(&[9.0, 9.0], 2, ModeFamily::Aram));
        let full = score_of(&played(&vec![7.0; window], half, ModeFamily::Aram));
        assert!(two < full, "{two} {full}");
    }

    #[test]
    fn a_full_window_weighs_as_about_forty_two_games() {
        // The owner's choice (2026-11-14): fifty games, each older one 0.97 times the next.
        assert_eq!((crate::analysis::RECENT_GAMES, RECENCY), (50, 0.97));
        let weights: Vec<f64> = (0..crate::analysis::RECENT_GAMES)
            .map(|index| RECENCY.powi(index as i32))
            .collect();
        let total: f64 = weights.iter().sum();
        let games = total * total / weights.iter().map(|weight| weight * weight).sum::<f64>();
        assert!((42.0..42.5).contains(&games), "{games}");
    }

    #[test]
    fn newer_games_count_more_and_a_game_someone_left_less() {
        let mut games = played(&[6.0; 20], 10, ModeFamily::Aram);
        games[0].score = Some(9.0);
        let newest = score_of(&games);
        games.swap(0, 19);
        let oldest = score_of(&games);
        assert!(newest > oldest, "{newest} {oldest}");
        games.swap(0, 19);
        games[0].away = true;
        let left = score_of(&games);
        assert!(left < newest && left > score_of(&played(&[6.0; 20], 10, ModeFamily::Aram)));
    }

    #[test]
    fn a_trend_moves_the_strength_at_most_two_tenths() {
        let rising: Vec<f64> = (0..20)
            .map(|index| if index < 5 { 9.0 } else { 5.0 })
            .collect();
        let reading = reading(&played(&rising, 10, ModeFamily::Aram)).unwrap();
        assert_eq!(reading.trend, TREND_CAP);
        let falling: Vec<f64> = (0..20)
            .map(|index| if index < 5 { 3.0 } else { 7.0 })
            .collect();
        assert_eq!(
            reading_of(&falling).trend,
            -TREND_CAP,
            "the newest five are the low ones"
        );
        assert_eq!(reading_of(&[6.0; 9]).trend, 0.0, "nine games show no trend");
        let gentle: Vec<f64> = (0..20)
            .map(|index| if index < 5 { 6.5 } else { 6.0 })
            .collect();
        assert!((reading_of(&gentle).trend - 0.05).abs() < 1e-9);
    }

    fn reading_of(scores: &[f64]) -> Reading {
        reading(&played(scores, scores.len() / 2, ModeFamily::Aram)).unwrap()
    }

    #[test]
    fn games_read_against_the_mode_pull_toward_the_average_harder() {
        let full = played(&[7.0; 20], 10, ModeFamily::Aram);
        let lite: Vec<Played> = full
            .iter()
            .map(|game| Played {
                lite: true,
                ..*game
            })
            .collect();
        let (full, lite) = (reading(&full).unwrap(), reading(&lite).unwrap());
        assert!(lite.lite && lite.raw < full.raw, "{lite:?} {full:?}");
    }

    #[test]
    fn the_most_played_kind_of_game_decides_the_model_and_a_tie_the_newest() {
        let mut games = played(&[6.0; 4], 2, ModeFamily::Rift);
        games.extend(played(&[6.0; 3], 1, ModeFamily::Aram));
        assert_eq!(main_family(&games), ModeFamily::Rift);
        games.rotate_left(4);
        games.extend(played(&[6.0], 0, ModeFamily::Aram));
        assert_eq!(
            main_family(&games),
            ModeFamily::Aram,
            "four each, ARAM newest"
        );
        assert_eq!(main_family(&[]), ModeFamily::Rift);
    }

    #[test]
    fn a_spread_reads_against_an_ordinary_players() {
        let steady = played(
            &[6.0, 6.2, 5.8, 6.1, 5.9, 6.0, 6.1, 5.9],
            4,
            ModeFamily::Aram,
        );
        assert!(strength(&steady).unwrap().spread.unwrap() < STEADY_SPREAD);
        let wild = played(
            &[9.5, 2.5, 9.0, 3.0, 8.5, 3.5, 9.0, 2.0],
            4,
            ModeFamily::Aram,
        );
        assert!(strength(&wild).unwrap().spread.unwrap() > WILD_SPREAD);
        assert_eq!(
            strength(&steady[..7]).unwrap().spread,
            None,
            "seven games say nothing of it"
        );
    }

    #[test]
    fn the_normal_curve_is_the_standard_one() {
        assert!((normal_cdf(0.0) - 0.5).abs() < 1e-7);
        assert!((normal_cdf(1.959_964) - 0.975).abs() < 1e-6);
        assert!((normal_cdf(-1.0) - 0.158_655_25).abs() < 1e-6);
    }

    #[test]
    fn a_line_alone_is_read_against_its_modes_average_line() {
        // The average line of Hextech ARAM over `minutes`.
        let average = |minutes: f64| {
            let per = per_minute("KIWI").unwrap();
            let part = |index: usize| (per[index] * minutes).round() as i64;
            Line {
                kills: part(0),
                assists: part(1),
                damage: part(2),
                tanked: part(3),
                gold: part(4),
                vision: part(5),
                deaths: part(6),
                ..Line::default()
            }
        };
        let ordinary = lite_score(&average(20.0), "KIWI", 1200).unwrap();
        assert!((ordinary - 6.0).abs() <= 0.3, "{ordinary}");
        let mut better = average(20.0);
        better.gold *= 2;
        assert!(lite_score(&better, "KIWI", 1200).unwrap() > ordinary);
        let longer = lite_score(&average(40.0), "KIWI", 2400).unwrap();
        assert!(
            (longer - ordinary).abs() <= 0.2
                && lite_score(&average(20.0), "KIWI", 2400).unwrap() < 5.0,
            "a longer game expects more: {longer}"
        );
        // The client's own row carries no crowd control and no healing on teammates: a line alone
        // is read without them, whatever it says.
        let support = Line {
            role: Some(Role::Support),
            ..average(20.0)
        };
        let told = Line {
            crowd_control: Some(40),
            healing: Some(90_000),
            ..support
        };
        assert_eq!(
            lite_score(&told, "KIWI", 1200),
            lite_score(&support, "KIWI", 1200)
        );
        assert_eq!(
            lite_score(&better, "CHERRY", 1200),
            None,
            "Arena has no average line"
        );
        assert_eq!(lite_score(&better, "KIWI", 0), None);
    }

    #[test]
    fn one_players_grade_spreads_over_a_schemes_tiers_like_a_team() {
        let spread = |count| {
            (0..8)
                .map(|grade| tier_of_grade(grade, count))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            spread(5),
            [0, 0, 1, 2, 2, 3, 4, 4],
            "S+ S | A | B C | D | E F"
        );
        assert_eq!(
            spread(8),
            [0, 1, 2, 3, 4, 5, 6, 7],
            "峡谷八档 is the grades"
        );
        assert_eq!(spread(3), [0, 0, 0, 1, 1, 2, 2, 2]);
        assert_eq!(spread(7), [0, 1, 2, 3, 3, 4, 5, 6]);
        assert_eq!(
            tier_of_grade(grade(5.0, &FORM_GRADES), 5),
            2,
            "the middle player is the middle of five"
        );
        assert_eq!(tier_of_grade(9, 5), 4, "past F is still the last tier");
    }

    #[test]
    fn tiers_split_the_ranking_evenly_and_skip_the_unscored() {
        let five = [Some(5.0), Some(8.0), Some(3.0), Some(6.0), Some(7.0)];
        assert_eq!(
            tiers(&five, 3),
            vec![Some(2), Some(0), Some(2), Some(1), Some(0)],
            "2 / 1 / 2"
        );
        assert_eq!(
            tiers(&five, 5),
            vec![Some(3), Some(0), Some(4), Some(2), Some(1)],
            "one each"
        );
        let four = [Some(4.0), Some(3.0), Some(2.0), Some(1.0)];
        assert_eq!(
            tiers(&four, 3),
            vec![Some(0), Some(1), Some(1), Some(2)],
            "1 / 2 / 1"
        );
        assert_eq!(
            tiers(&four, 5),
            vec![Some(0), Some(1), Some(3), Some(4)],
            "the middle is skipped"
        );
        assert_eq!(
            tiers(&[Some(1.0), None, Some(2.0)], 3),
            vec![Some(2), None, Some(0)]
        );
        assert_eq!(tiers(&[Some(4.0)], 3), vec![Some(1)], "alone in the middle");
        assert_eq!(
            tiers(&[Some(4.0)], 2),
            vec![Some(0)],
            "a boundary goes to the better tier"
        );
        assert_eq!(
            tiers(&[Some(5.0), Some(5.0)], 3),
            vec![Some(0), Some(2)],
            "ties keep seat order"
        );
    }

    // ---- Calibration: the constants above against the games they were measured on ----

    /// Spearman's rank correlation, ties ranked at their mean.
    fn spearman(a: &[f64], b: &[f64]) -> f64 {
        let ranks = |values: &[f64]| {
            let mut order: Vec<usize> = (0..values.len()).collect();
            order.sort_by(|&x, &y| values[x].total_cmp(&values[y]));
            let mut ranks = vec![0.0; values.len()];
            let mut start = 0;
            while start < order.len() {
                let mut end = start;
                while end + 1 < order.len() && values[order[end + 1]] == values[order[start]] {
                    end += 1;
                }
                for &index in &order[start..=end] {
                    ranks[index] = (start + end) as f64 / 2.0;
                }
                start = end + 1;
            }
            ranks
        };
        let (a, b) = (ranks(a), ranks(b));
        let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
        let (ma, mb) = (mean(&a), mean(&b));
        let cov: f64 = a.iter().zip(&b).map(|(x, y)| (x - ma) * (y - mb)).sum();
        let var = |values: &[f64], m: f64| values.iter().map(|x| (x - m).powi(2)).sum::<f64>();
        cov / (var(&a, ma) * var(&b, mb)).sqrt()
    }

    /// Each champion's first role in the client's list (16.19): what a row without items plays.
    fn first_roles() -> HashMap<i64, Role> {
        let champions: Vec<crate::model::ChampionSummary> =
            crate::test_support::fixture("live/static/champion-summary.json");
        champions
            .iter()
            .filter_map(|champion| Some((champion.id, Role::parse(champion.roles.first()?)?)))
            .collect()
    }

    #[derive(serde::Deserialize)]
    struct WegameAram {
        games: Vec<WegameGame>,
    }

    #[derive(serde::Deserialize)]
    struct WegameGame {
        secs: i64,
        /// won, championId, score, kills, deaths, assists, damage, taken, gold, minions, vision,
        /// cc, healMates, exp, deadSecs, award, afk.
        players: Vec<[f64; 17]>,
    }

    /// A row of WeGame's as winer reads a row without items or challenges: its champion's first
    /// role, damage taken without mitigation, and its healing on teammates where `healing`.
    fn wegame_line(row: &[f64; 17], roles: &HashMap<i64, Role>, healing: bool) -> Line {
        Line {
            kills: row[3] as i64,
            deaths: row[4] as i64,
            assists: row[5] as i64,
            damage: row[6] as i64,
            tanked: row[7] as i64,
            gold: row[8] as i64,
            crowd_control: None,
            // WeGame's healing on teammates; it reports no shields.
            healing: healing.then_some(row[12] as i64),
            vision: row[10] as i64,
            role: roles.get(&(row[1] as i64)).copied(),
            position: None,
            champion: row[1] as i64,
        }
    }

    #[test]
    fn game_scores_rank_each_aram_game_against_wegame_as_measured() {
        let fixture: WegameAram = crate::test_support::fixture("wegame/aram-scores.json");
        assert_eq!(fixture.games.len(), 155);
        let roles = first_roles();
        // How often the MVP and SVP are WeGame's, and how well the scores rank as WeGame's do: within
        // each game, across all of them, and a line alone against the mode's average line.
        let measure = |healing: bool| {
            let (mut within, mut mvp, mut svp) = (0.0, 0, 0);
            let (mut ours, mut alone, mut theirs) = (Vec::new(), Vec::new(), Vec::new());
            for game in &fixture.games {
                let lines: Vec<Line> = game
                    .players
                    .iter()
                    .map(|row| wegame_line(row, &roles, healing))
                    .collect();
                // Ranked as shown, to a tenth; awarded as the scoreboard awards them, as scored.
                let exact = exact_scores(&lines, "KIWI");
                let scores: Vec<f64> = exact.iter().map(|&score| shown(score)).collect();
                let wegame: Vec<f64> = game.players.iter().map(|row| row[2]).collect();
                within += spearman(&scores, &wegame);
                let won: Vec<bool> = game.players.iter().map(|row| row[0] == 1.0).collect();
                for (row, award) in game.players.iter().zip(awards(&exact, &won)) {
                    mvp += i32::from(award == Some(Award::Mvp) && row[15] == 1.0);
                    svp += i32::from(award == Some(Award::Svp) && row[15] == 2.0);
                }
                ours.extend(&scores);
                theirs.extend(&wegame);
                alone.extend(
                    lines
                        .iter()
                        .map(|line| shown(lite_score(line, "KIWI", game.secs).unwrap())),
                );
            }
            let within = within / fixture.games.len() as f64;
            (
                (mvp, svp),
                [within, spearman(&ours, &theirs), spearman(&alone, &theirs)],
            )
        };
        let close = |ours: [f64; 3], measured: [f64; 3]| {
            ours.iter()
                .zip(measured)
                .all(|(ours, measured)| (ours - measured).abs() < 1e-6)
        };
        // Measured for docs/site/rating.md (the weights fitted on these games had 119 and 110, and
        // 0.853 within a game).
        let (awards, ranks) = measure(true);
        assert_eq!(awards, (105, 100));
        assert!(close(ranks, [0.793_933, 0.786_473, 0.666_924]), "{ranks:?}");
        // WeGame appears to weigh healing less: without it three more MVPs and two more SVPs are
        // its own.
        let (awards, ranks) = measure(false);
        assert_eq!(awards, (108, 102));
        assert!(close(ranks, [0.801_289, 0.788_288, 0.666_924]), "{ranks:?}");
    }

    /// `fixtures/sgp/histories-2026-12.json`: what the recent strength was refitted on.
    #[derive(serde::Deserialize)]
    struct Sampled {
        rift: SampledFamily,
        aram: SampledFamily,
    }

    /// One family's counted games, each fifty numbers, ten a column: the shown scores in tenths,
    /// the shown scores of the lines alone in tenths, won, away, and the group (the Rift's
    /// teamPosition 1–5, ARAM's role 1–6, 0 for none); and the sampled players' histories, newest
    /// first, as (game, slot).
    #[derive(serde::Deserialize)]
    struct SampledFamily {
        games: Vec<Vec<u8>>,
        histories: Vec<Vec<(usize, usize)>>,
    }

    impl SampledFamily {
        fn score(&self, game: usize, slot: usize, lite: bool) -> f64 {
            f64::from(self.games[game][slot + if lite { 10 } else { 0 }]) / 10.0
        }

        /// One game of a history as a record reads it.
        fn played(&self, (game, slot): (usize, usize), lite: bool, family: ModeFamily) -> Played {
            let row = &self.games[game];
            Played {
                score: Some(self.score(game, slot, lite)),
                lite,
                win: row[20 + slot] == 1,
                away: (0..10).any(|other| other != slot && row[30 + other] == 1),
                family: Some(family),
            }
        }

        fn readings(&self, family: ModeFamily, lite: bool) -> Vec<Reading> {
            self.histories
                .iter()
                .map(|history| {
                    let played: Vec<Played> = history
                        .iter()
                        .map(|&at| self.played(at, lite, family))
                        .collect();
                    reading(&played).unwrap()
                })
                .collect()
        }
    }

    fn sampled() -> Vec<(ModeFamily, SampledFamily, &'static Model)> {
        let sampled: Sampled = crate::test_support::fixture("sgp/histories-2026-12.json");
        vec![
            (ModeFamily::Rift, sampled.rift, &RIFT_MODEL),
            (ModeFamily::Aram, sampled.aram, &ARAM_MODEL),
        ]
    }

    fn mean(values: &[f64]) -> f64 {
        values.iter().sum::<f64>() / values.len() as f64
    }

    fn sd(values: &[f64]) -> f64 {
        let m = mean(values);
        (values.iter().map(|value| (value - m).powi(2)).sum::<f64>() / values.len() as f64).sqrt()
    }

    /// The sample variance, over `n − 1`.
    fn variance(values: &[f64]) -> f64 {
        let m = mean(values);
        values.iter().map(|value| (value - m).powi(2)).sum::<f64>() / (values.len() - 1) as f64
    }

    fn median(values: &[f64]) -> f64 {
        let mut sorted = values.to_vec();
        sorted.sort_by(f64::total_cmp);
        let middle = sorted.len() / 2;
        if sorted.len().is_multiple_of(2) {
            (sorted[middle - 1] + sorted[middle]) / 2.0
        } else {
            sorted[middle]
        }
    }

    #[test]
    fn the_sample_holds_every_counted_game_and_the_sampled_players_histories() {
        let sampled = sampled();
        let counts: Vec<(usize, usize)> = sampled
            .iter()
            .map(|(_, family, _)| (family.games.len(), family.histories.len()))
            .collect();
        assert_eq!(counts, [(6358, 151), (3705, 79)]);
        for (_, family, _) in &sampled {
            assert!(family.games.iter().all(|game| game.len() == 50));
            assert!(
                family
                    .histories
                    .iter()
                    .all(|history| (10..=50).contains(&history.len()))
            );
        }
    }

    #[test]
    fn the_average_line_is_the_models_at_every_position_and_role() {
        for (family, sampled, model) in sampled() {
            let lines = |lite: bool| -> Vec<f64> {
                (0..sampled.games.len())
                    .flat_map(|game| (0..10).map(move |slot| (game, slot)))
                    .map(|(game, slot)| sampled.score(game, slot, lite))
                    .collect()
            };
            let (full, lite) = (lines(false), lines(true));
            assert!(
                (mean(&full) - model.baseline).abs() < 0.005,
                "{family:?}: {}",
                mean(&full)
            );
            assert!(
                (mean(&lite) - model.baseline).abs() < 0.05,
                "{family:?} alone: {}",
                mean(&lite)
            );
            // No position on the Rift and no role in ARAM is held to another line (no par): each
            // one's average line is within 0.05 of the whole family's, ARAM's supports the
            // furthest at 0.048 under it.
            let groups = if family == ModeFamily::Rift {
                1..=5
            } else {
                1..=6
            };
            for group in groups {
                let at: Vec<f64> = sampled
                    .games
                    .iter()
                    .flat_map(|game| {
                        (0..10)
                            .filter(move |&slot| game[40 + slot] == group)
                            .map(move |slot| f64::from(game[slot]) / 10.0)
                    })
                    .collect();
                assert!(
                    (mean(&at) - mean(&full)).abs() < 0.05,
                    "{family:?} group {group}: {} against {}",
                    mean(&at),
                    mean(&full)
                );
            }
        }
    }

    #[test]
    fn the_models_are_what_the_sampled_players_measure() {
        for (family, sampled, model) in sampled() {
            for lite in [false, true] {
                let readings = sampled.readings(family, lite);
                let raw: Vec<f64> = readings.iter().map(|reading| reading.raw).collect();
                let expected = model.spread_of_players[usize::from(lite)];
                assert!(
                    (sd(&raw) - expected).abs() <= 0.0005,
                    "{family:?} lite={lite}: raw strengths spread {} against {expected}",
                    sd(&raw)
                );
                // A reading's spread is read against the model's: the median comes back at 1.
                let spread = model.spread[usize::from(lite)];
                let spreads: Vec<f64> = readings
                    .iter()
                    .map(|reading| reading.spread.unwrap() * spread)
                    .collect();
                assert!(
                    (median(&spreads) - spread).abs() <= 0.0005,
                    "{family:?} lite={lite}: median spread {} against {spread}",
                    median(&spreads)
                );
            }
        }
    }

    #[test]
    fn the_prior_is_how_far_a_players_games_scatter_against_how_far_players_do() {
        // k = σ² / τ²: σ² the variance of a player's game scores around their own mean, τ² the
        // variance of the players' true levels (that of their means, less what noise puts in it).
        let k = |sampled: &SampledFamily, family: ModeFamily, lite: bool| {
            let scores: Vec<Vec<f64>> = sampled
                .histories
                .iter()
                .map(|history| {
                    history
                        .iter()
                        .map(|&at| sampled.played(at, lite, family).score.unwrap())
                        .collect()
                })
                .collect();
            let within = mean(
                &scores
                    .iter()
                    .map(|games| variance(games))
                    .collect::<Vec<_>>(),
            );
            let means: Vec<f64> = scores.iter().map(|games| mean(games)).collect();
            let noise = mean(
                &scores
                    .iter()
                    .map(|games| within / games.len() as f64)
                    .collect::<Vec<_>>(),
            );
            within / (variance(&means) - noise)
        };
        let mut ratios = Vec::new();
        for (family, sampled, model) in sampled() {
            let (full, lite) = (k(&sampled, family, false), k(&sampled, family, true));
            assert_eq!(full.round(), model.prior, "{family:?}: k {full}");
            ratios.push(lite / full);
        }
        // Lines alone say less: their k is 1.05 times as large on the Rift, 1.39 in ARAM.
        assert!((mean(&ratios) - LITE_PRIOR).abs() <= 0.005, "{ratios:?}");
    }

    #[test]
    fn steady_and_wild_are_the_sampled_players_steadiest_and_wildest_sixths() {
        let mut spreads: Vec<f64> = sampled()
            .iter()
            .flat_map(|(family, sampled, _)| sampled.readings(*family, false))
            .map(|reading| reading.spread.unwrap())
            .collect();
        spreads.sort_by(f64::total_cmp);
        let rank =
            |share: f64| spreads[((share * spreads.len() as f64) as usize).min(spreads.len() - 1)];
        assert!(
            (rank(1.0 / 6.0) - STEADY_SPREAD).abs() <= 0.005,
            "{}",
            rank(1.0 / 6.0)
        );
        assert!(
            (rank(5.0 / 6.0) - WILD_SPREAD).abs() <= 0.005,
            "{}",
            rank(5.0 / 6.0)
        );
    }

    #[test]
    fn a_line_alone_ranks_the_sampled_players_much_as_their_whole_games_do() {
        for (family, sampled, _) in sampled() {
            let raw = |lite| -> Vec<f64> {
                sampled
                    .readings(family, lite)
                    .iter()
                    .map(|reading| reading.raw)
                    .collect()
            };
            let agreement = spearman(&raw(false), &raw(true));
            assert!(agreement >= 0.8, "{family:?}: {agreement}");
        }
    }

    #[test]
    fn fifty_rift_games_at_seven_make_nine_point_seven_and_at_five_nought_point_three() {
        let window = crate::analysis::RECENT_GAMES;
        let rift =
            |score: f64| score_of(&played(&vec![score; window], window / 2, ModeFamily::Rift));
        assert_eq!((rift(7.0), rift(5.0)), (9.7, 0.3));
    }
}
