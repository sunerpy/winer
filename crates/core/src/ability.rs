//! The ability radar (能力评价): a player's newest games of one kind, each placed on seven axes
//! against winer's own sample of the same kind of game. Every formula the radar draws is here, so
//! the analysis that fits the sample changes them in one place:
//!
//! - the queues a mode tab reads ([`MODE_QUEUES`]), each on its own, [`GAMES`] games together at
//!   most, newest first ([`merge`]);
//! - a game's figures a minute ([`figures`]): 击杀 kills, 生存 deaths (inverted on the scale), 助攻
//!   assists, 输出 damage to champions, 防御 damage taken plus damage mitigated, 控制 seconds of
//!   crowd control on others, 金钱 gold; and its damage to champions by type, for the mix;
//! - a player's place on an axis: the mean of their figures over the counted games of the role
//!   chosen, as a percentile among the mode's sample ([`percentile`], [`place`]); the average line
//!   is the role's sample average (the mode's for 全部) placed the same way, so the two lines share
//!   one scale and a tank's average stands high on 防御 and low on 输出;
//! - no radar under [`MIN_GAMES`] counted games of the role chosen.
//!
//! The sample is a table shipped inside winer, `data/ability-table.json`, read once ([`table`]).
//! Its schema is provisional, as narrow as the radar needs. The table shipped now is a placeholder
//! for tests and the demo, and a release build refuses to compile with it ([`PLACEHOLDER`]).

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock},
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    analysis,
    model::{Game, Stats},
    rating::{Role, Roles},
    role::game_role,
};

/// A tab of the ability card, by the queues it reads ([`MODE_QUEUES`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AbilityMode {
    /// 匹配.
    Normal,
    /// 单双排.
    Solo,
    /// 灵活组排.
    Flex,
    /// 大乱斗.
    Aram,
    /// 海克斯大乱斗.
    Hextech,
}

/// Each tab and the queues it reads, in the tabs' order: the one table to change when a queue
/// moves. Whether Swiftplay (480) belongs with 匹配 beside blind pick (430) is still being decided.
/// The server takes one queue's tag a request (`tag=q_<queue>`, `docs/platform-notes.md`), so a tab
/// of two queues reads each on its own and merges their games newest first.
pub const MODE_QUEUES: [(AbilityMode, &[i64]); 5] = [
    (AbilityMode::Normal, &[430, 480]),
    (AbilityMode::Solo, &[420]),
    (AbilityMode::Flex, &[440]),
    (AbilityMode::Aram, &[450]),
    (AbilityMode::Hextech, &[2400]),
];

impl AbilityMode {
    /// The queues the tab reads.
    pub fn queues(self) -> &'static [i64] {
        MODE_QUEUES
            .iter()
            .find(|(mode, _)| *mode == self)
            .map_or(&[], |(_, queues)| queues)
    }

    /// The tab a game of `queue_id` belongs to, if any.
    pub fn of_queue(queue_id: i64) -> Option<Self> {
        MODE_QUEUES
            .iter()
            .find(|(_, queues)| queues.contains(&queue_id))
            .map(|(mode, _)| *mode)
    }

    /// The sample table's word for the tab.
    fn key(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Solo => "solo",
            Self::Flex => "flex",
            Self::Aram => "aram",
            Self::Hextech => "hextech",
        }
    }
}

/// The tab a card opens on when none is asked for: that of the newest game (of `queues`, newest
/// first) that belongs to a tab, else the first tab.
pub fn newest_mode(queues: impl IntoIterator<Item = i64>) -> AbilityMode {
    queues
        .into_iter()
        .find_map(AbilityMode::of_queue)
        .unwrap_or(MODE_QUEUES[0].0)
}

/// A mode's newest games the radar reads, its queues' together.
pub const GAMES: u32 = 50;
/// Under this many counted games of the role chosen, no radar is drawn: a handful of games says
/// more about the games than about the player.
pub const MIN_GAMES: u32 = 5;
/// The role chips' order after 全部.
pub const ROLES: [Role; 6] = [
    Role::Mage,
    Role::Fighter,
    Role::Tank,
    Role::Marksman,
    Role::Assassin,
    Role::Support,
];

/// One axis of the radar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AbilityKey {
    /// 击杀: kills a minute.
    Kills,
    /// 生存: deaths a minute, the fewer the higher on the scale.
    Survival,
    /// 助攻: assists a minute.
    Assists,
    /// 输出: damage to champions a minute.
    Damage,
    /// 防御: damage taken plus damage mitigated a minute.
    Defense,
    /// 控制: seconds of crowd control on others a minute.
    Control,
    /// 金钱: gold a minute.
    Gold,
}

/// The axes in the order the radar draws them, clockwise from the top.
pub const AXES: [AbilityKey; 7] = [
    AbilityKey::Kills,
    AbilityKey::Survival,
    AbilityKey::Assists,
    AbilityKey::Damage,
    AbilityKey::Defense,
    AbilityKey::Control,
    AbilityKey::Gold,
];

impl AbilityKey {
    /// The sample table's word for the axis.
    fn key(self) -> &'static str {
        match self {
            Self::Kills => "kills",
            Self::Survival => "survival",
            Self::Assists => "assists",
            Self::Damage => "damage",
            Self::Defense => "defense",
            Self::Control => "control",
            Self::Gold => "gold",
        }
    }
}

/// What one counted game says, as the radar reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Figures {
    /// The role the line played (`role::game_role`).
    pub role: Option<Role>,
    /// A minute, in [`AXES`]' order: survival's figure is deaths.
    pub per_minute: [f64; 7],
    /// Damage to champions by type: physical, magic and true.
    pub damage: [i64; 3],
}

/// A line's figures a minute over `minutes`, in [`AXES`]' order.
pub fn per_minute(stats: &Stats, minutes: f64) -> [f64; 7] {
    let rate = |value: i64| value as f64 / minutes;
    [
        rate(stats.kills),
        rate(stats.deaths),
        rate(stats.assists),
        rate(stats.total_damage_dealt_to_champions),
        rate(stats.total_damage_taken + stats.damage_self_mitigated),
        rate(stats.time_ccing_others),
        rate(stats.gold_earned),
    ]
}

/// `puuid`'s figures in `game`; `None` where it holds no line of theirs, or does not count: a
/// remake, or a game without a length.
pub fn figures(game: &Game, puuid: &str, roles: &Roles) -> Option<Figures> {
    let participant = game.participant_of(puuid)?;
    if game.game_duration <= 0 || analysis::is_remake(game, participant) {
        return None;
    }
    let stats = &participant.stats;
    Some(Figures {
        role: game_role(game, participant, roles),
        per_minute: per_minute(stats, game.game_duration as f64 / 60.0),
        damage: [
            stats.physical_damage_dealt_to_champions,
            stats.magic_damage_dealt_to_champions,
            stats.true_damage_dealt_to_champions,
        ],
    })
}

/// Where `value` falls among `quantiles` (a sample's value at each percentile, 0 to 100, in order),
/// from 0 to 100: between two neighbours in proportion, and in the middle of a run of equal
/// quantiles it equals (in ARAM most players crowd-control little, and a run of zeros is half below
/// the player who has none and half above). Below the first it is 0, above the last 100.
pub fn percentile(quantiles: &[f64], value: f64) -> f64 {
    let last = quantiles.len().saturating_sub(1);
    if last == 0 || value.is_nan() {
        return 50.0;
    }
    let step = 100.0 / last as f64;
    let below = quantiles.iter().take_while(|&&q| q < value).count();
    let through = quantiles.iter().take_while(|&&q| q <= value).count();
    if through > below {
        return (below + through - 1) as f64 / 2.0 * step;
    }
    match below {
        0 => 0.0,
        _ if below > last => 100.0,
        _ => {
            let (low, high) = (quantiles[below - 1], quantiles[below]);
            ((below - 1) as f64 + (value - low) / (high - low)) * step
        }
    }
}

/// A figure's place on `key`'s axis, 0 to 100: its percentile among the sample, inverted for
/// survival, whose figure is deaths.
pub fn place(key: AbilityKey, quantiles: &[f64], per_minute: f64) -> f64 {
    let place = percentile(quantiles, per_minute);
    match key {
        AbilityKey::Survival => 100.0 - place,
        _ => place,
    }
}

/// `damage` (physical, magic, true) as shares of their sum; `None` for no damage at all.
fn mix(damage: [i64; 3]) -> Option<DamageMix> {
    let total: i64 = damage.iter().sum();
    (total > 0).then(|| {
        let share = |part: i64| part as f64 / total as f64;
        DamageMix {
            physical: share(damage[0]),
            magic: share(damage[1]),
            true_damage: share(damage[2]),
        }
    })
}

/// The newest [`GAMES`] of a tab's games, its queues' read apart (`pages`, one list a queue):
/// newest first, each game once.
pub fn merge(pages: Vec<Vec<Arc<Game>>>) -> Vec<Arc<Game>> {
    let mut games: Vec<Arc<Game>> = pages.into_iter().flatten().collect();
    games.sort_by_key(|game| std::cmp::Reverse(game.game_creation));
    let mut seen = HashSet::new();
    games.retain(|game| seen.insert(game.game_id));
    games.truncate(GAMES as usize);
    games
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// The card for `puuid`'s newest games of `mode` (`games`, newest first), as `role` played them
/// (every role's for `None`), against `table`'s sample of the mode.
pub fn view(
    mode: AbilityMode,
    role: Option<Role>,
    puuid: &str,
    games: &[Arc<Game>],
    roles: &Roles,
    table: &Table,
) -> AbilityView {
    let counted: Vec<Figures> = games
        .iter()
        .filter_map(|game| figures(game, puuid, roles))
        .collect();
    let chosen: Vec<&Figures> = counted
        .iter()
        .filter(|figures| role.is_none() || figures.role == role)
        .collect();
    let entry = table.modes.get(mode.key());
    let mut view = AbilityView {
        mode,
        role,
        window: GAMES,
        min_games: MIN_GAMES,
        games: chosen.len() as u32,
        total: counted.len() as u32,
        roles: ROLES
            .iter()
            .map(|&each| RoleGames {
                role: each,
                games: counted
                    .iter()
                    .filter(|figures| figures.role == Some(each))
                    .count() as u32,
            })
            .collect(),
        axes: Vec::new(),
        damage_mix: None,
        average_mix: None,
        average_role: None,
        sample: entry.map(|entry| SampleLabel {
            games: entry.sample.games,
            players: entry.sample.players,
            platform: entry.sample.platform.clone(),
            date: entry.sample.date.clone(),
            placeholder: table.placeholder,
        }),
    };
    let Some(entry) = entry else {
        return view;
    };
    if view.games < MIN_GAMES {
        return view;
    }
    // The role's own average, else the whole mode's where the sample has none for the role.
    let (average_role, average) = match role.and_then(|role| entry.roles.get(role_key(role))) {
        Some(average) => (role, average),
        None => match entry.roles.get(ALL) {
            Some(average) => (None, average),
            None => return view,
        },
    };
    let axes: Option<Vec<AbilityAxis>> = AXES
        .iter()
        .enumerate()
        .map(|(index, &key)| {
            let quantiles = entry.quantiles.get(key.key())?;
            let theirs = *average.average.get(key.key())?;
            let mine = chosen
                .iter()
                .map(|figures| figures.per_minute[index])
                .sum::<f64>()
                / chosen.len() as f64;
            Some(AbilityAxis {
                key,
                value: round1(place(key, quantiles, mine)),
                average: round1(place(key, quantiles, theirs)),
                per_minute: mine,
                average_per_minute: theirs,
            })
        })
        .collect();
    let Some(axes) = axes else {
        return view;
    };
    let damage = chosen.iter().fold([0; 3], |sum, figures| {
        [
            sum[0] + figures.damage[0],
            sum[1] + figures.damage[1],
            sum[2] + figures.damage[2],
        ]
    });
    view.axes = axes;
    view.damage_mix = mix(damage);
    view.average_mix = Some(average.mix);
    view.average_role = average_role;
    view
}

// ---- The view: what the window draws (`bindings.rs`) ----

/// The ability card of one player in one mode, as one role (or every role) played it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AbilityView {
    pub mode: AbilityMode,
    /// The role chosen; `None` for 全部.
    pub role: Option<Role>,
    /// How many of the mode's newest games the card reads ([`GAMES`]).
    pub window: u32,
    /// The fewest counted games of the role chosen that draw a radar ([`MIN_GAMES`]).
    pub min_games: u32,
    /// The counted games of the role chosen (of every role for 全部), among the mode's newest
    /// [`GAMES`]: remakes are not counted.
    pub games: u32,
    /// The mode's counted games of every role: the 全部 chip's count.
    pub total: u32,
    /// Each role's counted games, in the chips' order ([`ROLES`]), those without any included.
    pub roles: Vec<RoleGames>,
    /// The axes in [`AXES`]' order; empty under [`MIN_GAMES`] counted games, and where the sample
    /// has no numbers for the mode.
    pub axes: Vec<AbilityAxis>,
    /// The counted games' damage to champions by type; absent without axes or damage.
    pub damage_mix: Option<DamageMix>,
    /// The sample's mix for the role whose average is drawn; absent without axes.
    pub average_mix: Option<DamageMix>,
    /// Whose average the average line is: the role chosen, or the whole mode (`None`) for 全部 and
    /// where the sample has no numbers for the role.
    pub average_role: Option<Role>,
    /// The sample the average line comes from; absent where the table has no entry for the mode.
    pub sample: Option<SampleLabel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RoleGames {
    pub role: Role,
    pub games: u32,
}

/// One axis: the player's place and the average's, and the figures they were placed from.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AbilityAxis {
    pub key: AbilityKey,
    /// 0 to 100: the player's mean a minute as a percentile of the mode's sample, inverted for
    /// survival (fewer deaths stand higher); 50 is the middle of the sample.
    pub value: f64,
    /// The average line's place on the same scale.
    pub average: f64,
    /// The player's mean a minute: deaths for survival, seconds for control.
    pub per_minute: f64,
    pub average_per_minute: f64,
}

/// Damage to champions by type, as shares of their sum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DamageMix {
    pub physical: f64,
    pub magic: f64,
    #[serde(rename = "true")]
    pub true_damage: f64,
}

/// What the average line is an average of: winer's own sample, never the whole server's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SampleLabel {
    /// The sample's games of the mode.
    pub games: u32,
    pub players: u32,
    /// The shard the sample was read on (`HN1`); empty where the table does not say.
    pub platform: String,
    /// When it was read (`2026-12`).
    pub date: String,
    /// The table is the stand-in shipped for tests and the demo, not a sample.
    pub placeholder: bool,
}

// ---- The sample table (provisional schema, replaced with the analysis's) ----

/// The table's text, compiled in.
const TABLE: &str = include_str!("../data/ability-table.json");

/// Whether the shipped table says it is the placeholder (`"placeholder": true`), read off its
/// text at compile time so that a release build can refuse it.
pub const PLACEHOLDER: bool = says_placeholder(TABLE.as_bytes());

// The placeholder's numbers are not a sample of anyone: a release must ship the fitted table. Only
// a debug build, or a real-machine QA build (the shell's `qa` feature), may carry it.
#[cfg(not(any(debug_assertions, feature = "placeholder-table")))]
const _: () = assert!(
    !PLACEHOLDER,
    "crates/core/data/ability-table.json is the placeholder table; a release ships the fitted one"
);

/// Whether `text`'s first `"placeholder"` key holds `true`.
const fn says_placeholder(text: &[u8]) -> bool {
    const KEY: &[u8] = b"\"placeholder\"";
    let mut at = 0;
    while at + KEY.len() <= text.len() {
        if word_at(text, at, KEY) {
            let mut next = at + KEY.len();
            while next < text.len() && matches!(text[next], b' ' | b'\t' | b'\r' | b'\n' | b':') {
                next += 1;
            }
            return word_at(text, next, b"true");
        }
        at += 1;
    }
    false
}

const fn word_at(text: &[u8], at: usize, word: &[u8]) -> bool {
    if at + word.len() > text.len() {
        return false;
    }
    let mut index = 0;
    while index < word.len() {
        if text[at + index] != word[index] {
            return false;
        }
        index += 1;
    }
    true
}

/// The key of the whole mode's average, beside the roles' own.
const ALL: &str = "all";

/// A role's key in the table: its wire name.
fn role_key(role: Role) -> &'static str {
    match role {
        Role::Tank => "tank",
        Role::Support => "support",
        Role::Mage => "mage",
        Role::Assassin => "assassin",
        Role::Marksman => "marksman",
        Role::Fighter => "fighter",
    }
}

/// winer's sample of every mode: what the radar places a player among.
#[derive(Debug, Default, Deserialize)]
pub struct Table {
    /// The stand-in for tests and the demo ([`PLACEHOLDER`]).
    #[serde(default)]
    pub placeholder: bool,
    /// By mode tab (`normal`, `solo`, `flex`, `aram`, `hextech`).
    pub modes: HashMap<String, ModeTable>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ModeTable {
    pub sample: SampleTable,
    /// By axis: the per-minute value at each percentile, 0 to 100, of the mode's sample players.
    /// Survival's are deaths.
    pub quantiles: HashMap<String, Vec<f64>>,
    /// By role, and `all` for the whole mode: the average a minute on each axis, and the mix.
    pub roles: HashMap<String, RoleTable>,
}

#[derive(Debug, Default, Deserialize)]
pub struct SampleTable {
    pub games: u32,
    pub players: u32,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub date: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct RoleTable {
    /// By axis, a minute: survival's is deaths.
    pub average: HashMap<String, f64>,
    pub mix: DamageMix,
}

static PARSED: LazyLock<Table> = LazyLock::new(|| {
    serde_json::from_str(TABLE).expect("data/ability-table.json parses (a test reads it)")
});

/// The sample table shipped inside winer, read once.
pub fn table() -> &'static Table {
    &PARSED
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::{Participant, ParticipantIdentity, Player},
        sgp,
        test_support::fixture,
    };

    /// A Hextech ARAM game of `minutes` in which `puuid` played `champion` with `stats`.
    fn game(id: i64, puuid: &str, champion: i64, minutes: i64, stats: Stats) -> Arc<Game> {
        Arc::new(Game {
            game_id: id,
            game_creation: 1_000_000 + id,
            game_duration: minutes * 60,
            queue_id: 2400,
            game_mode: "KIWI".into(),
            participants: vec![Participant {
                participant_id: 1,
                champion_id: champion,
                stats,
                ..Participant::default()
            }],
            participant_identities: vec![ParticipantIdentity {
                participant_id: 1,
                player: Player {
                    puuid: puuid.into(),
                    ..Player::default()
                },
            }],
            ..Game::default()
        })
    }

    /// A line of a game of ten minutes with round figures: per minute a kill, half a death, two
    /// assists, 1,000 damage, 1,500 taken and mitigated, a second of crowd control and 600 gold.
    fn even_line() -> Stats {
        Stats {
            kills: 10,
            deaths: 5,
            assists: 20,
            total_damage_dealt_to_champions: 10_000,
            physical_damage_dealt_to_champions: 1_000,
            magic_damage_dealt_to_champions: 8_500,
            true_damage_dealt_to_champions: 500,
            total_damage_taken: 9_000,
            damage_self_mitigated: 6_000,
            time_ccing_others: 10,
            gold_earned: 6_000,
            ..Stats::default()
        }
    }

    /// A sample of one mode in which every axis runs evenly from 0 to `top` (the value at
    /// percentile p is `top × p / 100`), with averages for supports and the whole mode.
    fn sample(placeholder: bool) -> Table {
        let ramp = |top: f64| {
            (0..=100)
                .map(|p| top * p as f64 / 100.0)
                .collect::<Vec<_>>()
        };
        let tops = [
            ("kills", 2.0),
            ("survival", 1.0),
            ("assists", 4.0),
            ("damage", 2_000.0),
            ("defense", 3_000.0),
            ("control", 2.0),
            ("gold", 1_200.0),
        ];
        let averages = |scale: f64| {
            tops.iter()
                .map(|(key, top)| ((*key).to_owned(), top * scale))
                .collect::<HashMap<_, _>>()
        };
        let mix = |physical, magic, true_damage| DamageMix {
            physical,
            magic,
            true_damage,
        };
        Table {
            placeholder,
            modes: HashMap::from([(
                "hextech".to_owned(),
                ModeTable {
                    sample: SampleTable {
                        games: 2_980,
                        players: 120,
                        platform: "HN1".into(),
                        date: "2026-12".into(),
                    },
                    quantiles: tops
                        .iter()
                        .map(|(key, top)| ((*key).to_owned(), ramp(*top)))
                        .collect(),
                    roles: HashMap::from([
                        (
                            ALL.to_owned(),
                            RoleTable {
                                average: averages(0.5),
                                mix: mix(0.5, 0.4, 0.1),
                            },
                        ),
                        (
                            "support".to_owned(),
                            RoleTable {
                                average: averages(0.25),
                                mix: mix(0.1, 0.85, 0.05),
                            },
                        ),
                    ]),
                },
            )]),
        }
    }

    const ME: &str = "me";

    #[test]
    fn a_games_figures_are_its_lines_numbers_a_minute() {
        // A Hextech ARAM game of 1,433 s from the server: Shen (a tank) went 9/21/39.
        let page =
            fixture::<sgp::History>("live/responses/sgp-match-history-summary.json").into_page();
        let [Some(game)] = page.entries.as_slice() else {
            panic!("one game");
        };
        let roles = Roles::from([(98, Role::Tank)]);
        let shen = figures(game, "PUUID-0001", &roles).expect("a counted game");
        let minutes = 1_433.0 / 60.0;
        let expected = [
            9.0 / minutes,
            21.0 / minutes,
            39.0 / minutes,
            122_651.0 / minutes,
            (153_684.0 + 237_166.0) / minutes,
            74.0 / minutes,
            21_808.0 / minutes,
        ];
        for (got, want) in shen.per_minute.iter().zip(expected) {
            assert!((got - want).abs() < 1e-9, "{got} against {want}");
        }
        assert_eq!(
            (shen.role, shen.damage),
            (Some(Role::Tank), [40_608, 80_084, 1_958])
        );
        assert!(
            (shen.per_minute[1] - 0.879).abs() < 0.001,
            "deaths a minute"
        );
        assert!(figures(game, "nobody", &roles).is_none());
        // A remake counts for nothing, and neither does a game without a length.
        let mut remake = game.clone();
        remake.game_duration = 200;
        assert!(figures(&remake, "PUUID-0001", &roles).is_none());
        remake.game_duration = 0;
        assert!(figures(&remake, "PUUID-0001", &roles).is_none());
    }

    #[test]
    fn a_value_is_placed_among_the_samples_percentiles() {
        let even: Vec<f64> = (0..=100).map(f64::from).collect();
        assert_eq!(percentile(&even, 37.0), 37.0);
        assert!(
            (percentile(&even, 37.25) - 37.25).abs() < 1e-9,
            "in proportion"
        );
        assert_eq!(percentile(&even, -3.0), 0.0, "below the least");
        assert_eq!(percentile(&even, 250.0), 100.0, "above the most");
        // Thirty percent of the sample crowd-controlled nobody: a player with none stands in the
        // middle of them, not at the bottom.
        let control: Vec<f64> = (0..=100)
            .map(|p| if p <= 30 { 0.0 } else { f64::from(p - 30) })
            .collect();
        assert_eq!(percentile(&control, 0.0), 15.0);
        assert_eq!(percentile(&control, 1.0), 31.0);
        assert!((percentile(&control, 0.5) - 30.5).abs() < 1e-9);
        // Deaths: fewer stand higher.
        assert_eq!(place(AbilityKey::Survival, &even, 20.0), 80.0);
        assert_eq!(place(AbilityKey::Kills, &even, 20.0), 20.0);
        assert_eq!(percentile(&[], 3.0), 50.0, "nothing to place it among");
    }

    #[test]
    fn each_tab_reads_its_own_queues_and_merges_them_newest_first() {
        assert_eq!(AbilityMode::Normal.queues(), [430, 480]);
        assert_eq!(AbilityMode::Solo.queues(), [420]);
        assert_eq!(AbilityMode::Flex.queues(), [440]);
        assert_eq!(AbilityMode::Aram.queues(), [450]);
        assert_eq!(AbilityMode::Hextech.queues(), [2400]);
        let every: Vec<i64> = MODE_QUEUES
            .iter()
            .flat_map(|(_, queues)| queues.iter().copied())
            .collect();
        assert_eq!(
            every.iter().collect::<HashSet<_>>().len(),
            every.len(),
            "a queue belongs to one tab"
        );
        for (mode, queues) in MODE_QUEUES {
            for &queue in queues {
                assert_eq!(AbilityMode::of_queue(queue), Some(mode));
            }
        }
        assert_eq!(AbilityMode::of_queue(1700), None, "Arena has no tab");
        assert_eq!(newest_mode([1700, 2400, 420]), AbilityMode::Hextech);
        assert_eq!(newest_mode([]), AbilityMode::Normal, "the first tab");

        // Blind pick's and Swiftplay's games together, newest first, fifty at most, each once.
        let at = |id: i64, created: i64| {
            Arc::new(Game {
                game_id: id,
                game_creation: created,
                ..Game::default()
            })
        };
        let blind: Vec<_> = (0..40).map(|n| at(n, 1_000 - 2 * n)).collect();
        let swift: Vec<_> = (100..130).map(|n| at(n, 1_001 - 2 * (n - 100))).collect();
        let merged = merge(vec![blind, swift.clone(), vec![swift[0].clone()]]);
        assert_eq!(merged.len(), GAMES as usize);
        assert!(
            merged
                .windows(2)
                .all(|pair| pair[0].game_creation >= pair[1].game_creation)
        );
        assert_eq!(
            merged
                .iter()
                .take(4)
                .map(|game| game.game_id)
                .collect::<Vec<_>>(),
            [100, 0, 101, 1]
        );
        assert_eq!(
            merged
                .iter()
                .map(|game| game.game_id)
                .collect::<HashSet<_>>()
                .len(),
            GAMES as usize
        );
    }

    #[test]
    fn every_role_is_counted_and_remakes_count_for_none() {
        let roles = Roles::from([(1, Role::Mage), (16, Role::Support), (98, Role::Tank)]);
        let mut games = Vec::new();
        for id in 0..6 {
            games.push(game(id, ME, 16, 10, even_line()));
        }
        for id in 6..9 {
            games.push(game(id, ME, 1, 10, even_line()));
        }
        // A remake, and a game of another player's.
        games.push(game(9, ME, 98, 3, even_line()));
        games.push(game(10, "someone", 98, 10, even_line()));
        let view = view(
            AbilityMode::Hextech,
            None,
            ME,
            &games,
            &roles,
            &sample(false),
        );
        assert_eq!((view.games, view.total), (9, 9));
        let counts: Vec<(Role, u32)> = view
            .roles
            .iter()
            .map(|entry| (entry.role, entry.games))
            .collect();
        assert_eq!(
            counts,
            [
                (Role::Mage, 3),
                (Role::Fighter, 0),
                (Role::Tank, 0),
                (Role::Marksman, 0),
                (Role::Assassin, 0),
                (Role::Support, 6),
            ]
        );
    }

    #[test]
    fn a_role_with_fewer_than_five_games_draws_no_radar() {
        let roles = Roles::from([(16, Role::Support), (1, Role::Mage)]);
        let mut games: Vec<_> = (0..4).map(|id| game(id, ME, 16, 10, even_line())).collect();
        games.extend((4..10).map(|id| game(id, ME, 1, 10, even_line())));
        let table = sample(false);
        let four = view(
            AbilityMode::Hextech,
            Some(Role::Support),
            ME,
            &games,
            &roles,
            &table,
        );
        assert_eq!(four.games, 4);
        assert!(four.axes.is_empty() && four.damage_mix.is_none() && four.average_mix.is_none());
        assert!(four.sample.is_some(), "the sample is still named");
        // Every role's ten are enough, and a fifth support game is too.
        let all = view(AbilityMode::Hextech, None, ME, &games, &roles, &table);
        assert_eq!((all.games, all.axes.len()), (10, 7));
        games.push(game(10, ME, 16, 10, even_line()));
        let five = view(
            AbilityMode::Hextech,
            Some(Role::Support),
            ME,
            &games,
            &roles,
            &table,
        );
        assert_eq!((five.games, five.axes.len()), (5, 7));
        // A mode the sample has no numbers for names no sample and draws nothing.
        let solo = view(AbilityMode::Solo, None, ME, &games, &roles, &table);
        assert!(solo.axes.is_empty() && solo.sample.is_none());
        assert_eq!(solo.games, 11);
    }

    #[test]
    fn the_player_and_the_average_are_placed_on_the_same_scale() {
        let roles = Roles::from([(16, Role::Support), (98, Role::Tank)]);
        let mut games: Vec<_> = (0..5).map(|id| game(id, ME, 16, 10, even_line())).collect();
        games.extend((5..10).map(|id| game(id, ME, 98, 10, even_line())));
        let table = sample(false);
        let support = view(
            AbilityMode::Hextech,
            Some(Role::Support),
            ME,
            &games,
            &roles,
            &table,
        );
        let keys: Vec<AbilityKey> = support.axes.iter().map(|axis| axis.key).collect();
        assert_eq!(keys, AXES);
        let axis = |view: &AbilityView, key: AbilityKey| {
            *view.axes.iter().find(|axis| axis.key == key).unwrap()
        };
        // A kill a minute against a sample running up to two: the middle. The supports' average,
        // a quarter of the top, stands at 25.
        let kills = axis(&support, AbilityKey::Kills);
        assert_eq!(
            (
                kills.per_minute,
                kills.value,
                kills.average_per_minute,
                kills.average
            ),
            (1.0, 50.0, 0.5, 25.0)
        );
        // Half a death a minute against up to one: half the sample dies more. The supports'
        // quarter of a death stands higher still.
        let survival = axis(&support, AbilityKey::Survival);
        assert_eq!((survival.per_minute, survival.value), (0.5, 50.0));
        assert_eq!(survival.average, 75.0);
        let defense = axis(&support, AbilityKey::Defense);
        assert_eq!((defense.per_minute, defense.value), (1_500.0, 50.0));
        assert_eq!(support.average_role, Some(Role::Support));
        assert_eq!(
            support.average_mix,
            Some(DamageMix {
                physical: 0.1,
                magic: 0.85,
                true_damage: 0.05
            })
        );
        // The counted games' damage, by type.
        assert_eq!(
            support.damage_mix,
            Some(DamageMix {
                physical: 0.1,
                magic: 0.85,
                true_damage: 0.05
            })
        );
        // The sample has no tanks of its own: their line is the whole mode's, and says so.
        let tank = view(
            AbilityMode::Hextech,
            Some(Role::Tank),
            ME,
            &games,
            &roles,
            &table,
        );
        assert_eq!(tank.average_role, None);
        assert_eq!(axis(&tank, AbilityKey::Kills).average, 50.0);
        assert_eq!(
            tank.sample,
            Some(SampleLabel {
                games: 2_980,
                players: 120,
                platform: "HN1".into(),
                date: "2026-12".into(),
                placeholder: false,
            })
        );
    }

    #[test]
    fn the_view_reaches_the_window_in_its_words() {
        let roles = Roles::from([(16, Role::Support)]);
        let games: Vec<_> = (0..5).map(|id| game(id, ME, 16, 10, even_line())).collect();
        let view = view(
            AbilityMode::Hextech,
            None,
            ME,
            &games,
            &roles,
            &sample(true),
        );
        let value = serde_json::to_value(&view).unwrap();
        assert_eq!(value["mode"], "hextech");
        assert_eq!(value["role"], serde_json::Value::Null);
        assert_eq!(
            value["roles"][5],
            serde_json::json!({"role": "support", "games": 5})
        );
        assert_eq!(value["axes"][1]["key"], "survival");
        assert_eq!(value["axes"][1]["perMinute"], 0.5);
        assert_eq!(value["damageMix"]["true"], 0.05);
        assert_eq!(value["sample"]["placeholder"], true);
    }

    /// The table shipped now is a stand-in: parsed whole, every tab with every axis' percentiles
    /// in order and every role's averages, and marked so that a release build refuses it.
    #[test]
    fn the_shipped_table_is_the_placeholder_which_a_release_refuses() {
        let table: Table = serde_json::from_str(TABLE).unwrap();
        assert_eq!(
            table.placeholder, PLACEHOLDER,
            "the release check reads the same flag"
        );
        assert!(
            table.placeholder,
            "the fitted table has landed: drop this test's placeholder half"
        );
        // A release build fails to compile while the flag is set; a test run in one fails too.
        assert!(
            cfg!(debug_assertions) || cfg!(feature = "placeholder-table") || !table.placeholder
        );
        for (mode, _) in MODE_QUEUES {
            let entry = table
                .modes
                .get(mode.key())
                .unwrap_or_else(|| panic!("{mode:?}"));
            assert!(entry.sample.games > 0 && entry.sample.players > 0);
            for key in AXES {
                let quantiles = &entry.quantiles[key.key()];
                assert_eq!(quantiles.len(), 101, "{mode:?} {key:?}");
                assert!(
                    quantiles.windows(2).all(|pair| pair[0] <= pair[1]),
                    "{mode:?} {key:?} in order"
                );
            }
            for role in std::iter::once(ALL).chain(ROLES.map(role_key)) {
                let average = &entry.roles[role];
                assert!(
                    AXES.iter()
                        .all(|key| average.average.contains_key(key.key()))
                );
                let mix = average.mix;
                assert!((mix.physical + mix.magic + mix.true_damage - 1.0).abs() < 0.01);
            }
        }
        assert_eq!(super::table().placeholder, table.placeholder);
    }

    #[test]
    fn the_placeholder_flag_is_read_off_the_text_whatever_its_spacing() {
        assert!(says_placeholder(br#"{"placeholder": true}"#));
        assert!(says_placeholder(b"{\"placeholder\"\r\n  :\ttrue}"));
        assert!(!says_placeholder(br#"{"placeholder": false, "x": true}"#));
        assert!(!says_placeholder(
            br#"{"about": "not a \"placeholder\": true"}"#
        ));
        assert!(!says_placeholder(b"{}"));
    }
}
