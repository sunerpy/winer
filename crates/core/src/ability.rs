//! The ability radar (能力评价): a player's newest games of one tab, the lines of one role among
//! them read on seven axes and placed among winer's own sample of the same queue. Every formula the
//! radar draws is here:
//!
//! - the queue each tab reads ([`MODE_QUEUES`]), its newest [`GAMES`] games ([`merge`]);
//! - which of them count ([`counted`]): not a remake, not a game the player was away in, not one
//!   without a length;
//! - each line's role (`role::decide`), the tab's games of the role chosen ([`MIN_GAMES`] at least),
//!   the role the player played most there where none is chosen;
//! - a role's figures over its games ([`role_line`]): 击杀 kills, 生存 deaths (fewer stand higher),
//!   助攻 assists, 输出 damage to champions, 控制 seconds the player crowd-controlled enemies
//!   (`timeCCingOthers`: how long, which is not what the game score's crowd control counts) and
//!   金钱 gold, each the games' total over their total minutes; 防御 the player's share of their
//!   team's damage taken and mitigated, averaged over the games;
//! - where fewer than fifty games were read, each figure drawn toward the role's sample average as
//!   far as so few games say ([`shrink`]), then placed on the tab's scale ([`percentile`]): the
//!   share of the tab's reference players whose fifty-game average on that axis it stands above,
//!   each such average put together from the sample's games of a role with the spread measured
//!   between players, the six roles counted alike;
//! - the average line: the role's sample average, placed on the same scale in the table already.
//!
//! The sample is a table shipped inside winer, `data/ability-table.json`, read once ([`table`]):
//! 10,494 games sampled on one Tencent shard (GZ100) on 2026-12-05, each tab's own queue. The card
//! calls it 样本平均 and says whose it is; it is never the whole server's.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock},
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    model::Game,
    rating::Role,
    role::{Roles, game_role},
};

/// A tab of the ability card, by the queue it reads ([`MODE_QUEUES`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AbilityMode {
    /// 匹配: blind pick.
    Normal,
    /// 快速模式.
    Swiftplay,
    /// 单双排.
    Solo,
    /// 灵活组排.
    Flex,
    /// 大乱斗.
    Aram,
    /// 海克斯大乱斗.
    Hextech,
}

/// Each tab and the queue it reads, in the tabs' order. Swiftplay has a tab of its own: a minute of
/// it holds 1.7 to 2.2 times blind pick's gold and more of everything else, so on blind pick's
/// scale every role's gold would stand at the top. The server takes one queue's tag a request
/// (`tag=q_<queue>`, `docs/platform-notes.md`); a tab of several would read each and merge them.
pub const MODE_QUEUES: [(AbilityMode, &[i64]); 6] = [
    (AbilityMode::Normal, &[430]),
    (AbilityMode::Swiftplay, &[480]),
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
    pub fn key(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Swiftplay => "swiftplay",
            Self::Solo => "ranked_solo",
            Self::Flex => "ranked_flex",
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

/// A tab's newest games the radar reads.
pub const GAMES: u32 = 50;
/// Under this many counted games of the role, no radar is drawn: a handful of games says more
/// about the games than about the player.
pub const MIN_GAMES: u32 = 5;
/// The role chips' order, which also decides between roles played equally often.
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
    /// 防御: the player's share of their team's damage taken and mitigated.
    Defense,
    /// 控制: seconds of crowd control on enemies a minute.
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
    pub fn key(self) -> &'static str {
        match self {
            Self::Kills => "kills",
            Self::Survival => "survival",
            Self::Assists => "assists",
            Self::Damage => "damage",
            Self::Defense => "defence",
            Self::Control => "control",
            Self::Gold => "gold",
        }
    }
}

/// One game of a tab as the radar reads the player's line in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RadarGame {
    pub seconds: i64,
    pub early_surrender: bool,
    pub was_afk: bool,
    /// The role the line played (`role::decide`).
    pub role: Option<Role>,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub gold: i64,
    /// `timeCCingOthers`.
    pub crowd_control_seconds: i64,
    pub damage: i64,
    pub physical: i64,
    pub magic: i64,
    pub true_damage: i64,
    pub taken: i64,
    pub mitigated: i64,
    /// Damage taken plus damage mitigated over the player's team, theirs and a teammate's who left
    /// included; `None` where the game holds the player's line alone.
    pub team_taken_and_mitigated: Option<i64>,
}

impl RadarGame {
    /// `puuid`'s line of `game`; `None` where it holds none.
    pub fn of(game: &Game, puuid: &str, roles: &Roles) -> Option<Self> {
        let participant = game.participant_of(puuid)?;
        let stats = &participant.stats;
        let team: Vec<i64> = game
            .participants
            .iter()
            .filter(|row| row.team_id == participant.team_id)
            .map(|row| row.stats.total_damage_taken + row.stats.damage_self_mitigated)
            .collect();
        Some(Self {
            seconds: game.game_duration,
            early_surrender: stats.game_ended_in_early_surrender,
            was_afk: stats.was_afk,
            role: game_role(game, participant, roles),
            kills: stats.kills,
            deaths: stats.deaths,
            assists: stats.assists,
            gold: stats.gold_earned,
            crowd_control_seconds: stats.time_ccing_others,
            damage: stats.total_damage_dealt_to_champions,
            physical: stats.physical_damage_dealt_to_champions,
            magic: stats.magic_damage_dealt_to_champions,
            true_damage: stats.true_damage_dealt_to_champions,
            taken: stats.total_damage_taken,
            mitigated: stats.damage_self_mitigated,
            team_taken_and_mitigated: (team.len() > 1).then(|| team.iter().sum()),
        })
    }

    /// The figure an axis adds up over a role's games (all but defence, which is a share).
    fn figure(&self, key: AbilityKey) -> i64 {
        match key {
            AbilityKey::Kills => self.kills,
            AbilityKey::Survival => self.deaths,
            AbilityKey::Assists => self.assists,
            AbilityKey::Damage => self.damage,
            AbilityKey::Defense => self.taken + self.mitigated,
            AbilityKey::Control => self.crowd_control_seconds,
            AbilityKey::Gold => self.gold,
        }
    }
}

/// Whether a game counts: not a remake (`analysis::is_remake`), not one the player was away in,
/// not one without a length.
pub fn counted(game: &RadarGame) -> bool {
    let remake = game.early_surrender || (game.seconds > 0 && game.seconds < 240);
    game.seconds > 0 && !remake && !game.was_afk
}

/// Where `value` stands on `grid` (the sample's value at each percentile, 0 to 100, ascending),
/// from 0 to 100: 0 at or below the first point and 100 at or above the last; on a run of equal
/// points, its middle; between two points, in proportion.
pub fn percentile(grid: &[f64], value: f64) -> f64 {
    let (Some(&first), Some(&top)) = (grid.first(), grid.last()) else {
        return 50.0;
    };
    if value.is_nan() {
        return 50.0;
    }
    if value <= first {
        return 0.0;
    }
    if value >= top {
        return 100.0;
    }
    // grid[i] <= value < grid[i + 1]
    let i = grid
        .iter()
        .rposition(|&point| point <= value)
        .expect("value is above the first point");
    if grid[i] == value {
        let run = grid[..=i]
            .iter()
            .rposition(|&point| point != value)
            .map_or(0, |j| j + 1);
        return (run + i) as f64 / 2.0;
    }
    i as f64 + (value - grid[i]) / (grid[i + 1] - grid[i])
}

/// The fifty-game figure that `value`, read from `games` of a role, stands for: the games played
/// count as they are, and the `window − games` not played as the role's `average` moved toward the
/// player by `games / (games + k)`, `k` being how many games it takes before a player's own say
/// as much as the role's average does.
pub fn shrink(value: f64, average: f64, games: u32, k: f64, window: u32) -> f64 {
    if games >= window {
        return value;
    }
    let seen = f64::from(games) / f64::from(window);
    let factor = seen + (1.0 - seen) * f64::from(games) / (f64::from(games) + k);
    average + factor * (value - average)
}

/// One role's line: the figures as read, as shrunk and as placed, in [`AXES`]' order, and the
/// damage mix.
#[derive(Clone, Debug, PartialEq)]
pub struct RoleLine {
    pub games: u32,
    pub value: [f64; 7],
    pub shrunk: [f64; 7],
    pub point: [f64; 7],
    pub mix: Option<DamageMix>,
}

/// The line of `role` from a tab's `games` (newest first, the first [`Table::window`] read): `None`
/// under [`Table::min_games`] counted games of it, or where the tab's table has no entry for it.
pub fn role_line(
    table: &Table,
    tab: &TabTable,
    games: &[RadarGame],
    role: Role,
) -> Option<RoleLine> {
    let mine: Vec<&RadarGame> = games
        .iter()
        .take(table.window as usize)
        .filter(|game| counted(game) && game.role == Some(role))
        .collect();
    let n = mine.len() as u32;
    if n < table.min_games {
        return None;
    }
    let average = &tab.roles.get(role.key())?.average;
    let minutes: f64 = mine.iter().map(|game| game.seconds as f64 / 60.0).sum();
    let (mut value, mut shrunk, mut point) = ([0.0; 7], [0.0; 7], [0.0; 7]);
    for (index, key) in AXES.into_iter().enumerate() {
        let theirs = *average.get(key.key())?;
        let v = if key == AbilityKey::Defense {
            let shares: Vec<f64> = mine
                .iter()
                .filter_map(|game| {
                    let team = game.team_taken_and_mitigated.filter(|&team| team > 0)?;
                    Some(game.figure(key) as f64 / team as f64)
                })
                .collect();
            if shares.is_empty() {
                // The client's own list alone holds no teammate: the role's average.
                theirs
            } else {
                shares.iter().sum::<f64>() / shares.len() as f64
            }
        } else {
            mine.iter().map(|game| game.figure(key)).sum::<i64>() as f64 / minutes
        };
        let s = shrink(v, theirs, n, *tab.shrink.get(key.key())?, table.window);
        let p = percentile(tab.grid.get(key.key())?, s);
        value[index] = v;
        shrunk[index] = s;
        point[index] = if key == AbilityKey::Survival {
            100.0 - p
        } else {
            p
        };
    }
    let sums = mine.iter().fold([0i64; 3], |sum, game| {
        [
            sum[0] + game.physical,
            sum[1] + game.magic,
            sum[2] + game.true_damage,
        ]
    });
    let total: i64 = sums.iter().sum();
    // The server rounds each type apart, so their sum, not the damage to champions, is the whole.
    let mix = (total > 0).then(|| DamageMix {
        physical: sums[0] as f64 / total as f64,
        magic: sums[1] as f64 / total as f64,
        true_damage: sums[2] as f64 / total as f64,
    });
    Some(RoleLine {
        games: n,
        value,
        shrunk,
        point,
        mix,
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

/// The card for `puuid`'s newest games of `mode` (`games`, newest first) as `role` played them,
/// the role played most there for `None` (the chips' order between equals), against `table`'s
/// sample of the tab.
pub fn view(
    mode: AbilityMode,
    role: Option<Role>,
    puuid: &str,
    games: &[Arc<Game>],
    roles: &Roles,
    table: &Table,
) -> AbilityView {
    let read: Vec<RadarGame> = games
        .iter()
        .take(table.window as usize)
        .filter_map(|game| RadarGame::of(game, puuid, roles))
        .collect();
    let played = |each: Role| {
        read.iter()
            .filter(|game| counted(game) && game.role == Some(each))
            .count() as u32
    };
    let counts: Vec<RoleGames> = ROLES
        .iter()
        .map(|&each| RoleGames {
            role: each,
            games: played(each),
        })
        .collect();
    let role = role.or_else(|| {
        // The first of the most played: `max_by_key` keeps the last of equals.
        counts
            .iter()
            .rev()
            .filter(|entry| entry.games > 0)
            .max_by_key(|entry| entry.games)
            .map(|entry| entry.role)
    });
    let tab = table.tabs.get(mode.key());
    let mut view = AbilityView {
        mode,
        role,
        window: table.window,
        min_games: table.min_games,
        games: role.map_or(0, played),
        total: read.iter().filter(|game| counted(game)).count() as u32,
        roles: counts,
        axes: Vec::new(),
        damage_mix: None,
        average_mix: None,
        sample: tab.map(|tab| SampleLabel {
            games: tab.sample.games,
            players: tab.sample.players,
            platform: tab.sample.platform.clone(),
            date: tab.sample.date.clone(),
        }),
    };
    let (Some(tab), Some(role)) = (tab, role) else {
        return view;
    };
    let (Some(line), Some(entry)) = (
        role_line(table, tab, &read, role),
        tab.roles.get(role.key()),
    ) else {
        return view;
    };
    let axes: Option<Vec<AbilityAxis>> = AXES
        .into_iter()
        .enumerate()
        .map(|(index, key)| {
            Some(AbilityAxis {
                key,
                value: round1(line.point[index]),
                average: *entry.point.get(key.key())?,
                figure: line.value[index],
                average_figure: *entry.average.get(key.key())?,
            })
        })
        .collect();
    let Some(axes) = axes else {
        return view;
    };
    view.axes = axes;
    view.damage_mix = line.mix;
    view.average_mix = Some(entry.damage_mix);
    view
}

// ---- The view: what the window draws (`bindings.rs`) ----

/// The ability card of one player in one tab, as one role played it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AbilityView {
    pub mode: AbilityMode,
    /// The role drawn: the one asked for, else the one played most in the tab's counted games;
    /// `None` where no counted game has a role.
    pub role: Option<Role>,
    /// How many of the tab's newest games the card reads ([`GAMES`]).
    pub window: u32,
    /// The fewest counted games of the role that draw a radar ([`MIN_GAMES`]).
    pub min_games: u32,
    /// The counted games of the role among the tab's newest [`GAMES`].
    pub games: u32,
    /// The tab's counted games of every role: remakes and games the player was away in are not.
    pub total: u32,
    /// Each role's counted games, in the chips' order ([`ROLES`]), those without any included.
    pub roles: Vec<RoleGames>,
    /// The axes in [`AXES`]' order; empty under [`MIN_GAMES`] counted games, and where the sample
    /// has no numbers for the tab or the role.
    pub axes: Vec<AbilityAxis>,
    /// The role's counted games' damage to champions by type; absent without axes or damage.
    pub damage_mix: Option<DamageMix>,
    /// The sample's mix for the role; absent without axes.
    pub average_mix: Option<DamageMix>,
    /// The sample the average line comes from; absent where the table has no entry for the tab.
    pub sample: Option<SampleLabel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RoleGames {
    pub role: Role,
    pub games: u32,
}

/// One axis: the player's place and the sample average's, and the figures as read.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AbilityAxis {
    pub key: AbilityKey,
    /// 0 to 100: the share of the tab's reference players (fifty-game averages put together from
    /// the sample's games of a role, the six roles a sixth each) whose average the player's stands
    /// above, fewer deaths standing higher; under fifty games read, the figure drawn toward the
    /// role's average first ([`shrink`]).
    pub value: f64,
    /// The role's sample average on the same scale.
    pub average: f64,
    /// The player's figure as read, before it is drawn toward the average: a minute's (deaths for
    /// survival, seconds for control), and for defence the share of the team's damage taken and
    /// mitigated, 0 to 1.
    pub figure: f64,
    /// The role's sample average, in the same unit.
    pub average_figure: f64,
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
    /// The sample's games of the tab's queue.
    pub games: u32,
    /// The sampled players whose games the sample is (the scale is over fifty-game averages put
    /// together from those games, `percentile`).
    pub players: u32,
    /// The shard the sample was read on (`GZ100`).
    pub platform: String,
    /// The day it was read (`2026-12-05`).
    pub date: String,
}

// ---- The sample table (`data/ability-table.json`) ----

/// winer's sample of every tab: what the radar places a player among.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub version: u32,
    pub platform: String,
    pub date: String,
    /// The newest games a line reads ([`GAMES`]).
    pub window: u32,
    /// [`MIN_GAMES`].
    pub min_games: u32,
    pub axes: Vec<AxisInfo>,
    pub roles: Vec<String>,
    /// The tabs' order.
    pub order: Vec<String>,
    /// By tab (`normal`, `swiftplay`, `ranked_solo`, `ranked_flex`, `aram`, `hextech`).
    pub tabs: HashMap<String, TabTable>,
}

/// How the table describes an axis.
#[derive(Debug, Deserialize)]
pub struct AxisInfo {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub inverted: bool,
}

/// One tab's sample.
#[derive(Debug, Deserialize)]
pub struct TabTable {
    pub name: String,
    pub queues: Vec<i64>,
    pub sample: SampleTable,
    /// By axis: how many games it takes before a player's own say as much as the role's average.
    pub shrink: HashMap<String, f64>,
    /// By axis: the value at each percentile, 0 to 100, of the reference players' fifty-game
    /// averages (put together from the sample's games of each role), the six roles counted alike.
    /// Survival's are deaths.
    pub grid: HashMap<String, Vec<f64>>,
    /// By role.
    pub roles: HashMap<String, RoleTable>,
}

#[derive(Debug, Deserialize)]
pub struct SampleTable {
    pub platform: String,
    pub date: String,
    pub games: u32,
    pub lines: u32,
    pub players: u32,
}

/// One role's sample average.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleTable {
    pub lines: u32,
    /// By axis, in the axis' unit.
    pub average: HashMap<String, f64>,
    /// By axis: the average's place on the tab's scale, as the table was built.
    pub point: HashMap<String, f64>,
    pub damage_mix: DamageMix,
}

/// The table's text, compiled in.
const TABLE: &str = include_str!("../data/ability-table.json");

static PARSED: LazyLock<Table> = LazyLock::new(|| {
    serde_json::from_str(TABLE).expect("data/ability-table.json parses (a test reads it)")
});

/// The sample table shipped inside winer, read once.
pub fn table() -> &'static Table {
    &PARSED
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::{
        model::{Participant, ParticipantIdentity, Player, Stats},
        sgp,
        test_support::fixture,
    };

    #[test]
    fn the_shipped_table_is_the_sample_every_tab_reads() {
        let table = table();
        assert_eq!(
            (table.version, table.platform.as_str(), table.date.as_str()),
            (1, "GZ100", "2026-12-05")
        );
        assert_eq!((table.window, table.min_games), (GAMES, MIN_GAMES));
        let axes: Vec<&str> = table.axes.iter().map(|axis| axis.key.as_str()).collect();
        assert_eq!(axes, AXES.map(AbilityKey::key));
        assert!(
            table
                .axes
                .iter()
                .all(|axis| axis.inverted == (axis.key == "survival"))
        );
        let roles: Vec<&str> = table.roles.iter().map(String::as_str).collect();
        assert_eq!(roles, ROLES.map(Role::key));
        let order: Vec<&str> = table.order.iter().map(String::as_str).collect();
        assert_eq!(
            order,
            MODE_QUEUES.map(|(mode, _)| mode.key()),
            "the tabs' order"
        );
        for (mode, queues) in MODE_QUEUES {
            let tab = &table.tabs[mode.key()];
            assert_eq!(tab.queues, queues, "{mode:?}");
            assert_eq!(
                (tab.sample.platform.as_str(), tab.sample.date.as_str()),
                ("GZ100", "2026-12-05")
            );
            assert!(tab.sample.games > 1_000 && tab.sample.players == 40);
            for key in AXES {
                let grid = &tab.grid[key.key()];
                assert_eq!(grid.len(), 101, "{mode:?} {key:?}");
                assert!(
                    grid.windows(2).all(|pair| pair[0] <= pair[1]),
                    "{mode:?} {key:?} ascending"
                );
                assert!(tab.shrink[key.key()] > 0.0);
            }
            for role in ROLES {
                let entry = &tab.roles[role.key()];
                for key in AXES {
                    // Each role's point is its average read off the grid, to a tenth.
                    let p = percentile(&tab.grid[key.key()], entry.average[key.key()]);
                    let p = if key == AbilityKey::Survival {
                        100.0 - p
                    } else {
                        p
                    };
                    assert!(
                        (p - entry.point[key.key()]).abs() <= 0.05 + 1e-9,
                        "{mode:?} {role:?} {key:?}: {p} against {}",
                        entry.point[key.key()]
                    );
                }
                let mix = entry.damage_mix;
                assert!((mix.physical + mix.magic + mix.true_damage - 1.0).abs() < 0.002);
            }
        }
        // As the documentation names it.
        let normal = &table.tabs["normal"];
        assert_eq!((normal.name.as_str(), normal.sample.games), ("匹配", 1_546));
    }

    /// `fixtures/rating/ability-vectors.json`'s games: one array a game, in `columns`' order.
    fn vector_games(vectors: &Value, rows: &Value) -> Vec<RadarGame> {
        let columns: Vec<&str> = vectors["columns"]
            .as_array()
            .unwrap()
            .iter()
            .map(|column| column.as_str().unwrap())
            .collect();
        rows.as_array()
            .unwrap()
            .iter()
            .map(|row| {
                let at =
                    |name: &str| &row[columns.iter().position(|column| *column == name).unwrap()];
                let int = |name: &str| at(name).as_i64().unwrap_or(0);
                RadarGame {
                    seconds: int("secs"),
                    early_surrender: at("earlySurrender").as_bool().unwrap(),
                    was_afk: at("wasAfk").as_bool().unwrap(),
                    role: at("role").as_str().and_then(Role::parse),
                    kills: int("kills"),
                    deaths: int("deaths"),
                    assists: int("assists"),
                    gold: int("goldEarned"),
                    crowd_control_seconds: int("timeCCingOthers"),
                    damage: int("totalDamageDealtToChampions"),
                    physical: int("physicalDamageDealtToChampions"),
                    magic: int("magicDamageDealtToChampions"),
                    true_damage: int("trueDamageDealtToChampions"),
                    taken: int("totalDamageTaken"),
                    mitigated: int("damageSelfMitigated"),
                    team_taken_and_mitigated: Some(int("teamTakenAndMitigated")),
                }
            })
            .collect()
    }

    #[test]
    fn every_radar_vector_is_drawn_as_the_analysis_drew_it() {
        let table = table();
        let vectors: Value = fixture("rating/ability-vectors.json");
        let (mut checked, mut worst_value, mut worst_point) = (0, 0.0f64, 0.0f64);
        for vector in vectors["vectors"].as_array().unwrap() {
            let tab = &table.tabs[vector["tab"].as_str().unwrap()];
            let games = vector_games(&vectors, &vector["games"]);
            let expected = &vector["expected"];
            let kept: Vec<&RadarGame> =
                games.iter().take(50).filter(|game| counted(game)).collect();
            assert_eq!(kept.len() as i64, expected["counted"].as_i64().unwrap());
            let lines = expected["lines"].as_object().unwrap();
            for role in ROLES {
                let chips = kept.iter().filter(|game| game.role == Some(role)).count() as i64;
                let want = expected["roles"]
                    .get(role.key())
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                assert_eq!(chips, want, "{role:?}");
                match (role_line(table, tab, &games, role), lines.get(role.key())) {
                    (None, None) => {}
                    (Some(got), Some(want)) => {
                        for (index, key) in AXES.into_iter().enumerate() {
                            for (ours, theirs) in [
                                (got.value[index], &want["value"][key.key()]),
                                (got.shrunk[index], &want["shrunk"][key.key()]),
                            ] {
                                let theirs = theirs.as_f64().unwrap();
                                worst_value = worst_value
                                    .max((ours - theirs).abs() / theirs.abs().max(1e-12));
                            }
                            let theirs = want["point"][key.key()].as_f64().unwrap();
                            worst_point = worst_point.max((got.point[index] - theirs).abs());
                        }
                        let mix = got.mix.unwrap();
                        for (ours, key) in [
                            (mix.physical, "physical"),
                            (mix.magic, "magic"),
                            (mix.true_damage, "true"),
                        ] {
                            let theirs = want["damageMix"][key].as_f64().unwrap();
                            worst_value =
                                worst_value.max((ours - theirs).abs() / theirs.abs().max(1e-12));
                        }
                        checked += 1;
                    }
                    (got, want) => panic!(
                        "{role:?}: drawn {} expected {}",
                        got.is_some(),
                        want.is_some()
                    ),
                }
            }
        }
        assert!(checked >= 25, "{checked} lines");
        assert!(
            worst_value < 1e-9 && worst_point < 1e-6,
            "{worst_value} {worst_point}"
        );
        // The placing examples: past either end, on a point, and survival turned over.
        for example in vectors["percentile"].as_array().unwrap() {
            let tab = &table.tabs[example["tab"].as_str().unwrap()];
            let axis = example["axis"].as_str().unwrap();
            let mut point = percentile(&tab.grid[axis], example["value"].as_f64().unwrap());
            if axis == "survival" {
                point = 100.0 - point;
            }
            assert!(
                (point - example["point"].as_f64().unwrap()).abs() < 1e-9,
                "{example}"
            );
        }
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
        // Thirty percent of the sample crowd-controlled nobody: a player with some stands above
        // them all, one with none in the middle of the run past the bottom.
        let control: Vec<f64> = (0..=100)
            .map(|p| if p <= 30 { 1.0 } else { f64::from(p - 29) })
            .collect();
        assert_eq!(
            percentile(&control, 1.0),
            0.0,
            "at the bottom end: the end first"
        );
        let control: Vec<f64> = (0..=100)
            .map(|p| {
                if (10..=30).contains(&p) {
                    10.0
                } else {
                    f64::from(p)
                }
            })
            .collect();
        assert_eq!(
            percentile(&control, 10.0),
            20.0,
            "the middle of a run of equal points"
        );
        assert!((percentile(&control, 31.5) - 31.5).abs() < 1e-9);
        assert_eq!(percentile(&[], 3.0), 50.0, "nothing to place it among");
    }

    #[test]
    fn fewer_games_are_drawn_toward_the_roles_average_as_far_as_they_say_less() {
        // Fifty games or more count as they are.
        assert_eq!(shrink(2.0, 1.0, 50, 10.0, 50), 2.0);
        assert_eq!(shrink(2.0, 1.0, 80, 10.0, 50), 2.0);
        // Ten of fifty, k = 10: a fifth as played, the other forty the average moved halfway.
        let factor = 0.2 + 0.8 * 0.5;
        assert!((shrink(2.0, 1.0, 10, 10.0, 50) - (1.0 + factor)).abs() < 1e-12);
        // A small k trusts few games more.
        assert!(shrink(2.0, 1.0, 10, 1.0, 50) > shrink(2.0, 1.0, 10, 30.0, 50));
    }

    /// A game of `queue` in which `puuid` played `champion` on team 100 with `stats`, beside a
    /// teammate who took and mitigated `teammate`.
    fn game(
        id: i64,
        puuid: &str,
        champion: i64,
        queue: i64,
        stats: Stats,
        teammate: i64,
    ) -> Arc<Game> {
        let row = |participant_id: i64, champion_id: i64, stats: Stats| Participant {
            participant_id,
            team_id: 100,
            champion_id,
            stats,
            ..Participant::default()
        };
        Arc::new(Game {
            game_id: id,
            game_creation: 1_000_000 - id,
            game_duration: 600,
            queue_id: queue,
            game_mode: if queue == 2400 { "KIWI" } else { "CLASSIC" }.into(),
            participants: vec![
                row(1, champion, stats),
                row(
                    2,
                    99,
                    Stats {
                        total_damage_taken: teammate,
                        ..Stats::default()
                    },
                ),
            ],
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

    /// A line of a ten-minute game with round figures: per minute a kill, half a death, two
    /// assists, 1,000 damage, a second of crowd control and 600 gold; 15,000 taken and mitigated.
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

    const ME: &str = "me";

    /// Soraka (16) a support and Annie (1) a mage, with no item to read: each plays her first role.
    fn roles() -> Roles {
        Roles::from_champions([
            (16, vec![Role::Support]),
            (1, vec![Role::Mage]),
            (98, vec![Role::Tank]),
        ])
    }

    #[test]
    fn a_games_line_is_read_with_its_teams_damage_taken() {
        // A Hextech ARAM game of 1,433 s from the server: Shen (a tank) went 9/21/39.
        let page =
            fixture::<sgp::History>("live/responses/sgp-match-history-summary.json").into_page();
        let [Some(game)] = page.entries.as_slice() else {
            panic!("one game");
        };
        let shen = RadarGame::of(game, "PUUID-0001", &roles()).expect("his line");
        assert_eq!(
            (
                shen.seconds,
                shen.role,
                shen.kills,
                shen.deaths,
                shen.assists
            ),
            (1_433, Some(Role::Tank), 9, 21, 39)
        );
        assert_eq!(
            (
                shen.physical,
                shen.magic,
                shen.true_damage,
                shen.crowd_control_seconds
            ),
            (40_608, 80_084, 1_958, 74)
        );
        assert_eq!((shen.taken, shen.mitigated), (153_684, 237_166));
        let team: i64 = game
            .participants
            .iter()
            .filter(|row| row.team_id == game.participants[0].team_id)
            .map(|row| row.stats.total_damage_taken + row.stats.damage_self_mitigated)
            .sum();
        assert_eq!(shen.team_taken_and_mitigated, Some(team));
        assert!(counted(&shen));
        assert!(RadarGame::of(game, "nobody", &roles()).is_none());
        // A remake, a game the player left and a game without a length count for nothing.
        for (seconds, surrender, away) in [
            (200, false, false),
            (1_433, true, false),
            (1_433, false, true),
            (0, false, false),
        ] {
            let read = RadarGame {
                seconds,
                early_surrender: surrender,
                was_afk: away,
                ..shen
            };
            assert!(!counted(&read), "{seconds} {surrender} {away}");
        }
    }

    #[test]
    fn each_tab_reads_its_own_queue() {
        assert_eq!(
            MODE_QUEUES.map(|(mode, queues)| (mode.key(), queues)),
            [
                ("normal", &[430][..]),
                ("swiftplay", &[480][..]),
                ("ranked_solo", &[420][..]),
                ("ranked_flex", &[440][..]),
                ("aram", &[450][..]),
                ("hextech", &[2400][..]),
            ]
        );
        for (mode, queues) in MODE_QUEUES {
            for &queue in queues {
                assert_eq!(AbilityMode::of_queue(queue), Some(mode));
            }
        }
        assert_eq!(AbilityMode::of_queue(1700), None, "Arena has no tab");
        assert_eq!(newest_mode([1700, 480, 420]), AbilityMode::Swiftplay);
        assert_eq!(newest_mode([]), AbilityMode::Normal, "the first tab");
        // Several lists together, newest first, fifty at most, each game once.
        let at = |id: i64, created: i64| {
            Arc::new(Game {
                game_id: id,
                game_creation: created,
                ..Game::default()
            })
        };
        let one: Vec<_> = (0..40).map(|n| at(n, 1_000 - 2 * n)).collect();
        let two: Vec<_> = (100..130).map(|n| at(n, 1_001 - 2 * (n - 100))).collect();
        let merged = merge(vec![one, two.clone(), vec![two[0].clone()]]);
        assert_eq!(merged.len(), GAMES as usize);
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
    fn a_card_opens_on_the_role_played_most_and_counts_every_role() {
        let mut games = Vec::new();
        for id in 0..6 {
            games.push(game(id, ME, 16, 2400, even_line(), 15_000));
        }
        for id in 6..12 {
            games.push(game(id, ME, 1, 2400, even_line(), 15_000));
        }
        // A remake, a game the player left, and a game of someone else's.
        let mut remake = (*game(12, ME, 98, 2400, even_line(), 15_000)).clone();
        remake.game_duration = 180;
        games.push(Arc::new(remake));
        games.push(game(
            13,
            ME,
            98,
            2400,
            Stats {
                was_afk: true,
                ..even_line()
            },
            15_000,
        ));
        games.push(game(14, "someone", 98, 2400, even_line(), 15_000));
        let view = view(AbilityMode::Hextech, None, ME, &games, &roles(), table());
        let counts: Vec<(Role, u32)> = view
            .roles
            .iter()
            .map(|entry| (entry.role, entry.games))
            .collect();
        assert_eq!(
            counts,
            [
                (Role::Mage, 6),
                (Role::Fighter, 0),
                (Role::Tank, 0),
                (Role::Marksman, 0),
                (Role::Assassin, 0),
                (Role::Support, 6),
            ]
        );
        // Six each: the chips' order decides.
        assert_eq!(
            (view.role, view.games, view.total),
            (Some(Role::Mage), 6, 12)
        );
        assert_eq!(view.axes.len(), 7);
        // Asked for, the other role is drawn.
        let support = super::view(
            AbilityMode::Hextech,
            Some(Role::Support),
            ME,
            &games,
            &roles(),
            table(),
        );
        assert_eq!(
            (support.role, support.games, support.axes.len()),
            (Some(Role::Support), 6, 7)
        );
        // No counted game: no role, nothing drawn, the sample still named.
        let none = super::view(AbilityMode::Solo, None, ME, &[], &roles(), table());
        assert_eq!((none.role, none.games, none.axes.len()), (None, 0, 0));
        assert!(none.sample.is_some());
    }

    #[test]
    fn a_role_with_fewer_than_five_games_draws_no_radar() {
        let mut games: Vec<_> = (0..4)
            .map(|id| game(id, ME, 16, 2400, even_line(), 15_000))
            .collect();
        games.extend((4..10).map(|id| game(id, ME, 1, 2400, even_line(), 15_000)));
        let four = view(
            AbilityMode::Hextech,
            Some(Role::Support),
            ME,
            &games,
            &roles(),
            table(),
        );
        assert_eq!(four.games, 4);
        assert!(four.axes.is_empty() && four.damage_mix.is_none() && four.average_mix.is_none());
        assert!(four.sample.is_some(), "the sample is still named");
        games.push(game(10, ME, 16, 2400, even_line(), 15_000));
        let five = view(
            AbilityMode::Hextech,
            Some(Role::Support),
            ME,
            &games,
            &roles(),
            table(),
        );
        assert_eq!((five.games, five.axes.len()), (5, 7));
    }

    #[test]
    fn the_player_and_the_average_are_placed_on_the_same_scale() {
        let games: Vec<_> = (0..50)
            .map(|id| game(id, ME, 16, 2400, even_line(), 15_000))
            .collect();
        let support = view(
            AbilityMode::Hextech,
            Some(Role::Support),
            ME,
            &games,
            &roles(),
            table(),
        );
        let keys: Vec<AbilityKey> = support.axes.iter().map(|axis| axis.key).collect();
        assert_eq!(keys, AXES);
        let tab = &table().tabs["hextech"];
        let entry = &tab.roles["support"];
        for axis in &support.axes {
            // Fifty games are read as they are: the place is the figure's own.
            let p = percentile(&tab.grid[axis.key.key()], axis.figure);
            let p = if axis.key == AbilityKey::Survival {
                100.0 - p
            } else {
                p
            };
            assert!((axis.value - round1(p)).abs() < 1e-9, "{:?}", axis.key);
            assert_eq!(axis.average, entry.point[axis.key.key()]);
            assert_eq!(axis.average_figure, entry.average[axis.key.key()]);
        }
        let figure = |key: AbilityKey| {
            support
                .axes
                .iter()
                .find(|axis| axis.key == key)
                .unwrap()
                .figure
        };
        assert_eq!(
            AXES.map(figure),
            [1.0, 0.5, 2.0, 1_000.0, 0.5, 1.0, 600.0],
            "a minute, and half the team's damage taken"
        );
        assert_eq!(
            support.damage_mix,
            Some(DamageMix {
                physical: 0.1,
                magic: 0.85,
                true_damage: 0.05
            })
        );
        assert_eq!(support.average_mix, Some(entry.damage_mix));
        assert_eq!(
            support.sample,
            Some(SampleLabel {
                games: tab.sample.games,
                players: 40,
                platform: "GZ100".into(),
                date: "2026-12-05".into(),
            })
        );
        // Five games say less than fifty: the same figures stand nearer the supports' average.
        let five = view(
            AbilityMode::Hextech,
            Some(Role::Support),
            ME,
            &games[..5],
            &roles(),
            table(),
        );
        for (few, many) in five.axes.iter().zip(&support.axes) {
            assert_eq!(few.figure, many.figure, "{:?}", few.key);
            assert!(
                (few.value - few.average).abs() <= (many.value - many.average).abs() + 0.2,
                "{:?}: {} {}",
                few.key,
                few.value,
                many.value
            );
        }
    }

    #[test]
    fn the_view_reaches_the_window_in_its_words() {
        let games: Vec<_> = (0..5)
            .map(|id| game(id, ME, 16, 2400, even_line(), 15_000))
            .collect();
        let view = view(AbilityMode::Solo, None, ME, &games, &roles(), table());
        let value = serde_json::to_value(&view).unwrap();
        assert_eq!(value["mode"], "solo");
        let view = super::view(AbilityMode::Hextech, None, ME, &games, &roles(), table());
        let value = serde_json::to_value(&view).unwrap();
        assert_eq!(
            (value["mode"].as_str(), value["role"].as_str()),
            (Some("hextech"), Some("support"))
        );
        assert_eq!(
            value["roles"][5],
            serde_json::json!({"role": "support", "games": 5})
        );
        assert_eq!(value["axes"][4]["key"], "defense");
        assert_eq!(value["axes"][1]["figure"], 0.5);
        assert!(value["axes"][1]["averageFigure"].is_number());
        assert_eq!(value["damageMix"]["true"], 0.05);
        assert_eq!(value["sample"]["platform"], "GZ100");
    }
}
