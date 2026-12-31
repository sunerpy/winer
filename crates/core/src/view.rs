//! What the desktop window and the in-client plugin see. Every type here is exported to
//! TypeScript (`bindings.rs`), so a field added on this side is a compile error on the other.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::notes::{NoteTag, PlayerNote};

use crate::settings::Settings;

/// Everything live, in one document. Changes after it arrive as [`Update`]s.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// The revision of the last patch applied; updates at or below it are stale.
    pub rev: u64,
    pub connection: Connection,
    pub me: Option<Me>,
    pub phase: Phase,
    pub champ_select: Option<ChampSelectView>,
    pub game: Option<GameView>,
    // Social: friends' games and the lobby.
    /// `None` until the client has listed the friends once.
    pub friends: Option<FriendsView>,
    /// The party, while the client shows the lobby (in it, in queue, match found).
    pub lobby: Option<LobbyView>,
    /// The experimental WeGame source (`wegame`): its login as winer knows it; `None` while the
    /// feature is off.
    pub wegame: Option<WegameStatus>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub rev: u64,
    pub patch: Patch,
}

/// One top-level field of [`Snapshot`], replaced whole.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "key", content = "value", rename_all = "camelCase")]
pub enum Patch {
    Connection(Connection),
    Me(Option<Me>),
    Phase(Phase),
    ChampSelect(Option<ChampSelectView>),
    Game(Option<GameView>),
    // Social.
    Friends(Option<FriendsView>),
    Lobby(Option<LobbyView>),
    Wegame(Option<WegameStatus>),
}

/// Everything the core pushes, to the window and to the plugin alike.
// Updates, the largest, are most of what goes through the channel: boxing them would only add an
// allocation to each.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "type", content = "data", rename_all = "camelCase")]
pub enum Event {
    Update(Update),
    Notice(Notice),
    Settings(Box<Settings>),
    /// The game-data catalog changed (a client connected); fetch it again.
    GameData,
    /// Someone asked from inside the client to see a player's games: the shell brings the window
    /// up and the window opens that player's history.
    OpenHistory {
        puuid: String,
    },
    /// 赛后战报: the report of the game just ended is ready (`Service::post_game` holds it); the
    /// shell shows it in a window of its own. Only the id goes out, to the plugin as well, which
    /// ignores it: not the scoreboard's dozen kilobytes.
    #[serde(rename_all = "camelCase")]
    PostGame {
        game_id: i64,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Connection {
    /// No client process is running.
    #[default]
    Searching,
    /// The client runs elevated and winer does not, so its credentials are unreadable.
    AccessDenied,
    /// Credentials found; waiting for the LCU to answer.
    Connecting { port: u16 },
    #[serde(rename_all = "camelCase")]
    Connected { port: u16, platform_id: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Phase {
    #[default]
    None,
    Lobby,
    Matchmaking,
    CheckedIntoTournament,
    ReadyCheck,
    ChampSelect,
    GameStart,
    FailedToLaunch,
    InProgress,
    Reconnect,
    WaitingForStats,
    PreEndOfGame,
    EndOfGame,
    TerminatedInError,
    #[serde(other)]
    Unknown,
}

impl Phase {
    pub fn parse(value: &str) -> Self {
        serde_json::from_value(serde_json::Value::String(value.to_owned())).unwrap_or(Self::Unknown)
    }

    /// A game is loaded or running: the gameflow session holds both teams.
    pub fn in_game(self) -> bool {
        matches!(self, Self::GameStart | Self::InProgress | Self::Reconnect)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RiotId {
    pub game_name: String,
    pub tag_line: String,
}

impl RiotId {
    pub fn new(game_name: &str, tag_line: &str) -> Option<Self> {
        (!game_name.is_empty()).then(|| Self {
            game_name: game_name.to_owned(),
            tag_line: tag_line.to_owned(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    pub puuid: String,
    pub name: Option<RiotId>,
    pub level: i64,
    pub icon_id: i64,
    pub ranked: Ranked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Tier {
    Iron,
    Bronze,
    Silver,
    Gold,
    Platinum,
    Emerald,
    Diamond,
    Master,
    Grandmaster,
    Challenger,
}

impl Tier {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value.to_ascii_uppercase().as_str() {
            "IRON" => Self::Iron,
            "BRONZE" => Self::Bronze,
            "SILVER" => Self::Silver,
            "GOLD" => Self::Gold,
            "PLATINUM" => Self::Platinum,
            "EMERALD" => Self::Emerald,
            "DIAMOND" => Self::Diamond,
            "MASTER" => Self::Master,
            "GRANDMASTER" => Self::Grandmaster,
            "CHALLENGER" => Self::Challenger,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Rank {
    pub tier: Tier,
    /// `I`–`IV`; absent from Master upwards.
    pub division: Option<String>,
    pub lp: i64,
    pub wins: i64,
    pub losses: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Ranked {
    pub solo: Option<Rank>,
    pub flex: Option<Rank>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Position {
    Top,
    Jungle,
    Middle,
    Bottom,
    Utility,
}

impl Position {
    pub const ALL: [Self; 5] = [
        Self::Top,
        Self::Jungle,
        Self::Middle,
        Self::Bottom,
        Self::Utility,
    ];

    /// Champ select says `middle`, gameflow says `MIDDLE`, match timelines say `MID`.
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value.to_ascii_uppercase().as_str() {
            "TOP" => Self::Top,
            "JUNGLE" => Self::Jungle,
            "MIDDLE" | "MID" => Self::Middle,
            "BOTTOM" | "BOT" => Self::Bottom,
            "UTILITY" | "SUPPORT" => Self::Utility,
            _ => return None,
        })
    }

    /// The word the shard's server writes in `teamPosition`, which the game score's tables key
    /// their numbers by.
    pub fn key(self) -> &'static str {
        match self {
            Self::Top => "TOP",
            Self::Jungle => "JUNGLE",
            Self::Middle => "MIDDLE",
            Self::Bottom => "BOTTOM",
            Self::Utility => "UTILITY",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectView {
    pub game_id: i64,
    pub queue_id: i64,
    pub timer: TimerView,
    pub my_team: Vec<Seat>,
    pub their_team: Vec<Seat>,
    pub my_bans: Vec<i64>,
    pub their_bans: Vec<i64>,
    /// ARAM's shared bench, and whether this mode has one.
    pub bench_enabled: bool,
    pub bench: Vec<i64>,
    pub rerolls_remaining: i64,
    /// The callout as it would be sent now, one chat line per rated teammate.
    pub callout: Vec<String>,
    /// The local team's side; `None` where the mode has none (Arena, Swarm).
    pub side: Option<Side>,
    /// Champions worth considering for the local player's pick, best first (`recommend`); empty
    /// where suggestions do not apply or are switched off.
    pub recommendations: Vec<Recommendation>,
    /// The local player's champion's runes and spells (`loadout::LoadoutView`); absent where the
    /// kind of game has none to choose, or before a champion is in hand. Boxed: it is the largest
    /// part of the view, and the view travels inside every update.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub loadout: Option<Box<crate::loadout::LoadoutView>>,
    /// The marked teammates the alert names (`settings::MarkSettings`), those whose identity the
    /// client hides among them; empty while the alert is off. Never an enemy: the alert waits for
    /// the game to load for those, and the plugin draws this list in the client.
    pub marked: Vec<MarkedPlayer>,
    // The wish suggested for manual selection; its presence does not mean it is unlocked.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub manual_bench_wish: Option<i64>,
}

/// A champion worth considering, and why (`recommend::suggest`).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    pub champion_id: i64,
    /// -1 to 1.
    pub score: f64,
    pub reasons: Vec<RecommendReason>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RecommendReason {
    /// It wins this often against a revealed enemy, in its lane.
    Counters { champion_id: i64, win: f64 },
    /// It wins only this often against a revealed enemy.
    CounteredBy { champion_id: i64, win: f64 },
    /// The source's tier, 1 the best of five.
    Tier { tier: u8 },
    /// The local player's own games and wins with it in the lane.
    Played { games: u32, wins: u32 },
    /// On the player's pick list for the lane.
    InPickList,
    /// No source had numbers for it.
    NoData,
}

/// Where a team starts on a map of two sides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Side {
    Blue,
    Red,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TimerView {
    pub phase: String,
    /// Epoch milliseconds at which the phase ends; zero when it never does.
    pub ends_at: i64,
    pub total_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    pub game_id: i64,
    pub queue_id: i64,
    /// In the client's order: on a map of two sides, blue first.
    pub teams: Vec<Vec<Seat>>,
    /// The teams are the blue and the red side; Arena's and Swarm's are not.
    pub sides: bool,
    // Callout: what the shortcut types into the game's chat (`callout::typed` chooses).
    /// The in-game callout's enemy lines as they would be typed now: the enemy to watch and the one
    /// to go after (`callout::game_lines`); empty where there is nobody to talk about.
    pub callout: Vec<String>,
    /// The team's own lines, every rated teammate by champion (`callout::ally_lines`); empty
    /// likewise.
    pub ally_callout: Vec<String>,
    /// The marked players the alert names while the game is loaded and running
    /// (`settings::MarkSettings`): the user's team, and the enemies when that switch is on; empty
    /// while the alert is off, and after the game. Drawn in winer's window and the match details
    /// panel only, never in the client.
    pub marked: Vec<MarkedPlayer>,
}

/// A player the user marked (`notes`) in the match now, whom the alert names: the window's banner,
/// the match details panel and, for champ select's teammates, the plugin's panel in the client
/// list these. Its notice ([`NoticeKind::MarkedPlayers`]) only counts them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MarkedPlayer {
    pub puuid: String,
    /// The seat's Riot ID, else the one their record has, else the one the mark was saved under.
    pub name: Option<RiotId>,
    pub tag: NoteTag,
    /// The note's text; may be empty.
    pub text: String,
    /// On the user's team.
    pub ally: bool,
    /// The seat's place in its team as drawn, counted from 1: champ select's floor (楼层).
    pub place: u8,
    pub champion_id: i64,
}

/// One player slot in champ select or in a running game.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Seat {
    /// Absent for hidden players (enemies before load, anonymised ranked lobbies) and bots.
    pub puuid: Option<String>,
    pub name: Option<RiotId>,
    pub champion_id: i64,
    /// The champion shown is a declared intent, not a pick.
    pub intent: bool,
    pub position: Option<Position>,
    pub spells: [i64; 2],
    pub is_self: bool,
    /// Players sharing a number came as one premade party.
    pub premade: Option<u8>,
    /// The party was read from the players' recent games together (`analysis::infer_parties`),
    /// not from the lobby or the game: likely, not certain.
    pub premade_inferred: bool,
    /// The user's own note on the player (`notes`).
    pub note: Option<PlayerNote>,
    /// The local player was sent to a lane they did not ask for (`automation::autofilled`).
    pub autofilled: bool,
    pub stats: PlayerStats,
    /// Recent form and the tier it earns within the team; absent until stats arrive.
    pub rating: Option<SeatRating>,
    /// The seat's cell in champ select (`ChampSelectPlayer::cell_id`), which a quick phrase names
    /// (`Service::send_phrase`); absent in a running game.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cell_id: Option<i64>,
    /// How the player has done with the champion on the seat (`analysis::pick_stats`); absent until
    /// stats arrive, and while the seat has no champion.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pick: Option<PickStats>,
    /// The ranked queue the game is ranked by and the player's rank and record in it
    /// (`analysis::ranked_record`), shown in place of their best rank; absent where the game is not
    /// one of the Rift's against players, and, in a game outside ranked, where the player has no
    /// ranked games.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ranked_record: Option<RankedRecord>,
    /// WeGame's record of the player with the champion on the seat (`wegame`), or why there is
    /// none; absent while the experimental source is off, logged out, expired or paused, and while
    /// the seat has no champion. In champ select only the user's own team has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub career: Option<CareerLookup>,
}

/// A seat's champion as WeGame records its player's games with it (`wegame`), or why it does not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CareerLookup {
    /// Queued, or being asked.
    Loading,
    /// WeGame's figures, which count no ARAM (`docs/platform-notes.md`): the window calls them
    /// WeGame's career and says so. The season's are always absent: WeGame answered zero for every
    /// champion seen (2026-12-08).
    Found {
        total: u32,
        wins: u32,
        season_total: Option<u32>,
        season_wins: Option<u32>,
    },
    /// The player keeps their record from others.
    Hidden,
    /// WeGame has no account by the player's Riot ID in their region.
    NotFound,
    /// More than one account fits the Riot ID: none is guessed.
    Ambiguous,
    /// The game's requests ran out before the player's turn.
    OverBudget,
    Failed,
    /// The source is on, but not logged in: every seat says so, so that the figures' absence is
    /// not taken for the feature missing (the owner's PC, 2026-12-11, a login expired the day after).
    LoggedOut,
    /// WeGame said the login is no longer valid: logged in again on the Live page (对局 › WeGame 生涯数据).
    Expired,
    /// WeGame asked for a human check: nothing is asked until the pause ends.
    Paused,
    /// WeGame refused the requests' form: off for this run.
    Incompatible,
}

/// The experimental WeGame source's login, for 对局 › WeGame 生涯数据.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum WegameStatus {
    LoggedOut,
    LoggedIn,
    /// WeGame said the session is no longer valid: the user scans the code again.
    Expired,
    /// WeGame asked for a human check: nothing is asked until `until` (epoch milliseconds).
    Paused {
        until: i64,
    },
    /// WeGame refused the requests' form: winer asks nothing more until it restarts.
    Incompatible,
}

/// The champion on a seat as its player has played it: their games with it within the recent form's
/// window, and their mastery of it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PickStats {
    pub champion_id: i64,
    /// Counted games with the champion within the window, remakes left out.
    pub games: u32,
    pub wins: u32,
    /// The window's counted games (`RecentForm::games`): zero where the player has none of the kind
    /// of game being played.
    pub window: u32,
    /// Absent while the player's mastery is not read, or could not be.
    pub mastery: Option<Mastery>,
}

/// A player's mastery of one champion, as the client keeps it
/// (`/lol-champion-mastery/v1/{puuid}/champion-mastery`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Mastery {
    /// Zero, with no points, where the player has never earned any with the champion: the client
    /// lists only champions with points.
    pub level: i64,
    pub points: i64,
    /// Epoch milliseconds of the champion's last game; zero where there is none.
    pub last_played: i64,
}

/// The ranked queue whose record is shown with a seat's rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum RankedQueue {
    Solo,
    Flex,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RankedRecord {
    pub queue: RankedQueue,
    /// The player's rank in that queue with its wins and losses, from the client's ranked data;
    /// absent where they are unranked in it.
    pub rank: Option<Rank>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SeatRating {
    /// 0–10, see `rating::form_score`.
    pub score: f64,
    /// 0 is the best of `tiers` tiers.
    pub tier: u8,
    pub tiers: u8,
    /// The tier's name in the user's words (`峡谷公务员` by default).
    pub label: String,
    /// The grade, 0 (S+) to 7 (F), when the scheme grades on fixed bands instead of ranking the
    /// team (峡谷八档); it is then the same number as `tier`.
    pub grade: Option<u8>,
    /// What recent games say beyond the tier (`版本答案`), when titles are on and one applies.
    pub title: Option<String>,
    /// A line about the tier for the chat and the tooltip (`稳得离谱，能C还能活`).
    pub quip: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum PlayerStats {
    Loading,
    Hidden,
    Failed { message: String },
    Ready(Box<PlayerSummary>),
}

/// A player at a glance: identity, rank and the last fifty games.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSummary {
    pub puuid: String,
    pub name: Option<RiotId>,
    pub level: i64,
    pub icon_id: i64,
    /// The profile is private: rank and history are not shown to others.
    pub private: bool,
    pub ranked: Ranked,
    pub recent: RecentForm,
    /// Worked out from what this machine kept (`history_store`) without the server confirming the
    /// newest games now (no client, or the server too busy): when they were last confirmed, epoch
    /// milliseconds. `None` while it is up to date.
    pub as_of: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RecentForm {
    /// Counted games: remakes are left out of every figure below.
    pub games: u32,
    pub wins: u32,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    /// `+n` for n wins in a row, `-n` for n losses.
    pub streak: i32,
    /// Newest first.
    pub matches: Vec<RecentMatch>,
    /// Most played first.
    pub champions: Vec<ChampionForm>,
    /// The recent strength, 0–10 (`rating::strength`); absent without a counted game.
    pub score: Option<f64>,
    /// How the counted games were scored; absent when none could be.
    pub source: Option<FormSource>,
    /// The kind of game the figures were narrowed to, the one being played; absent when they read
    /// every kind (`analysis::recent_form`).
    pub family: Option<ModeFamily>,
    /// Counted games in which someone else left or idled, which weigh less in the strength.
    pub away: u32,
    /// The counted games' kills, deaths and assists against their modes' averages, which the title
    /// is read from (`rating::form_title`); the core's alone.
    #[serde(skip)]
    #[ts(skip)]
    pub pace: Option<crate::rating::Pace>,
    /// How much the counted games' scores scatter (`rating::Strength::spread`), for the title; the
    /// core's alone.
    #[serde(skip)]
    #[ts(skip)]
    pub spread: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RecentMatch {
    pub game_id: i64,
    pub queue_id: i64,
    pub champion_id: i64,
    pub win: bool,
    pub remake: bool,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    /// Epoch milliseconds.
    pub started_at: i64,
    /// 0–10, the game's score as the strength reads it: the scoreboard's, against the game's other
    /// players, or against the mode's average line where only this player's row is known
    /// (`RecentForm::source`). Absent for a remake and a mode with no average.
    pub score: Option<f64>,
    /// Someone else in the game left or idled (the shard's server says so).
    pub away: bool,
}

/// How the games of a recent strength were scored (`rating::strength`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FormSource {
    /// Each against the other players of its game, as the scoreboard scores it: the shard's
    /// server sends all ten players of every game.
    Full,
    /// Against the average player of its mode over the same minutes: the client's own list has
    /// only the player's row.
    Lite,
}

/// The kinds of game a recent strength is read within: a player's ARAM says little about their
/// Rift.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ModeFamily {
    /// Summoner's Rift, ranked or not.
    Rift,
    /// ARAM and Hextech ARAM.
    Aram,
    Arena,
    /// URF, One for All and the other rotating modes.
    Other,
}

impl ModeFamily {
    /// The family of a game or queue of `game_mode` (`CLASSIC`, `KIWI`, …).
    pub fn of(game_mode: &str) -> Self {
        match game_mode.to_ascii_uppercase().as_str() {
            "CLASSIC" | "SWIFTPLAY" => Self::Rift,
            "ARAM" | "KIWI" => Self::Aram,
            "CHERRY" => Self::Arena,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChampionForm {
    pub champion_id: i64,
    pub games: u32,
    pub wins: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MatchPage {
    pub puuid: String,
    pub begin: u32,
    /// Where the next page starts: after the places this one holds, which are fewer than were
    /// asked for while the shard's server is too busy for that many.
    pub next: u32,
    pub games: Vec<MatchSummary>,
    /// The page came back as full as it was asked of its source, so there may be more.
    pub has_more: bool,
    pub source: HistorySource,
    /// Some of the page came from the history kept on this machine (`history_store`): when the
    /// player's newest games were last confirmed with the server, epoch milliseconds. `None` for a
    /// page read just now, all of it, from the server or the client.
    pub checked_at: Option<i64>,
    /// The newest games could not be confirmed now (no client, or the server too busy for them):
    /// newer games than those kept may exist.
    pub unconfirmed: bool,
    /// The places kept on this machine end here before the history does, and there is no client
    /// to read on from: `next` is how many there are.
    pub partial: bool,
}

/// Where a page of history came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HistorySource {
    /// The shard's match-history server: the whole history, page by page.
    Server,
    /// The client's own: on a Tencent shard only its newest twenty games, as one page.
    Client,
}

/// One game from one player's point of view.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MatchSummary {
    pub game_id: i64,
    pub queue_id: i64,
    pub game_mode: String,
    pub started_at: i64,
    /// Seconds.
    pub duration: i64,
    pub line: PlayerLine,
    /// Against players, against the computer, or a custom game (`analysis::game_kind`).
    pub kind: GameKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MatchDetail {
    pub game_id: i64,
    pub queue_id: i64,
    pub game_mode: String,
    pub game_version: String,
    pub started_at: i64,
    pub duration: i64,
    pub teams: Vec<TeamDetail>,
}

/// 赛后战报: the game just ended as its report shows it (`Service::post_game`).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PostGameView {
    /// The local player's line, with the game's kind, which the share card's queue name reads.
    pub game: MatchSummary,
    /// Both teams, as History's scoreboard holds them: the report shows the user's own team alone,
    /// while the share card the user picks may show both.
    pub detail: MatchDetail,
    /// The scoreboard is the client's own copy, read because the shard's server had none in time:
    /// it says nothing of healing and shielding on teammates, so a support's and a tank's scores,
    /// and the award, may differ from what History shows of the game later.
    pub from_client: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TeamDetail {
    pub team_id: i64,
    pub win: bool,
    pub bans: Vec<i64>,
    pub kills: i64,
    pub gold: i64,
    pub towers: i64,
    pub dragons: i64,
    pub barons: i64,
    pub players: Vec<PlayerLine>,
}

/// One participant's line on the scoreboard.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlayerLine {
    pub puuid: String,
    pub name: Option<RiotId>,
    pub icon_id: i64,
    pub champion_id: i64,
    pub champion_level: i64,
    pub position: Option<Position>,
    /// What the line played in this game (`role::game_role`), shown as a chip; absent where the
    /// client's catalog does not name the champion's role.
    pub role: Option<crate::rating::Role>,
    pub spells: [i64; 2],
    pub items: [i64; 7],
    /// Arena and Hextech ARAM augments, in the order picked.
    pub augments: Vec<i64>,
    pub keystone: i64,
    pub sub_style: i64,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub cs: i64,
    pub gold: i64,
    pub damage: i64,
    pub damage_taken: i64,
    /// Healing done, the champion's own included, as the client's scoreboard shows it.
    pub healing: i64,
    /// Healing and shielding on teammates, which a support's score counts (`rating`); absent where
    /// the game came from the client's own documents, which do not carry it. With the shields it
    /// can pass `healing`, which counts none: the two parts below say so.
    pub healing_on_teammates: Option<i64>,
    /// Its two parts: the healing on teammates and the damage shielded on them.
    pub heals_on_teammates: Option<i64>,
    pub shields_on_teammates: Option<i64>,
    pub vision: i64,
    pub largest_multi_kill: i64,
    pub win: bool,
    pub remake: bool,
    /// Arena placement, 1–8.
    pub placement: Option<i64>,
    /// Share of the team's damage to champions, 0–1. Only a full scoreboard knows the team.
    pub damage_share: Option<f64>,
    /// Kills plus assists over the team's kills, 0–1.
    pub kill_participation: Option<f64>,
    /// 0–10, see `rating::game_scores`; absent for remakes and single-player pages.
    pub score: Option<f64>,
    /// The score's grade on `rating::GAME_GRADES`, 0 (S+) to 7 (F).
    pub grade: Option<u8>,
    pub award: Option<Award>,
    /// What the line did that a badge names, most telling first (see [`Feat`]).
    pub feats: Vec<Feat>,
}

/// What one line did in one game that a badge names: alone (a multikill, a spree, first blood,
/// going AFK) or against everyone in the game (the most kills, gold and so on, where somebody
/// leads). Declared most telling first, the order the badges are shown in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Feat {
    /// The game marked the player away: they left or idled (逃兵).
    Afk,
    Penta,
    Quadra,
    /// Eight kills or more without dying (超神).
    Legendary,
    Triple,
    MostKills,
    MostDamage,
    FirstBlood,
    MostTowers,
    MostAssists,
    /// The most healing, the champion's own included, as the client's scoreboard counts it.
    MostHealing,
    MostGold,
    MostTaken,
    MostCs,
    Double,
}

/// The best line of the winning side, and of the losing side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Award {
    Mvp,
    Svp,
}

/// The catalog the window needs to name ids, fetched once per client connection.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GameData {
    pub champions: Vec<ChampionInfo>,
    pub items: Vec<AssetInfo>,
    pub spells: Vec<AssetInfo>,
    /// Runes and rune styles together; their ids never collide.
    pub perks: Vec<AssetInfo>,
    /// Arena and Hextech ARAM augments.
    pub augments: Vec<AugmentInfo>,
    pub queues: Vec<QueueInfo>,
    /// The summoner spells each kind of game offers (`catalog::mode_spells`), for the 我的方案 dialog.
    pub mode_spells: Vec<ModeSpells>,
    /// Each champion's roles and each item's worth, which decide a line's role (`role::decide`);
    /// the window has no use for them.
    #[serde(skip)]
    #[ts(skip)]
    pub roles: crate::role::Roles,
    /// History: each queue's kind of game (`catalog::queue_kind`), for what form leaves out.
    #[serde(skip)]
    #[ts(skip)]
    pub kinds: crate::analysis::QueueKinds,
}

/// The summoner spells a kind of game offers, by id.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ModeSpells {
    pub mode: crate::settings::Mode,
    pub spells: Vec<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AugmentInfo {
    pub id: i64,
    pub name: String,
    pub icon: String,
    pub rarity: Option<Rarity>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Rarity {
    Silver,
    Gold,
    Prismatic,
}

impl Rarity {
    /// The client's `kSilver` / `kGold` / `kPrismatic`.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim_start_matches('k').to_ascii_lowercase().as_str() {
            "silver" => Some(Self::Silver),
            "gold" => Some(Self::Gold),
            "prismatic" => Some(Self::Prismatic),
            _ => None,
        }
    }
}

/// What an augment does, in plain text, as ARAM.GG publishes it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AugmentDetail {
    pub id: i64,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChampionInfo {
    pub id: i64,
    /// As the client shows it (`黑暗之女` in zh_CN).
    pub name: String,
    /// The short form (`安妮`); the same as `name` where the locale has none.
    pub short_name: String,
    pub alias: String,
    pub icon: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AssetInfo {
    pub id: i64,
    pub name: String,
    /// An LCU asset path, served to the window through the `lcu` protocol.
    pub icon: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct QueueInfo {
    pub id: i64,
    pub name: String,
    pub game_mode: String,
    pub ranked: bool,
}

impl QueueInfo {
    pub fn mode(&self) -> crate::settings::Mode {
        crate::settings::Mode::of(&self.game_mode, self.ranked)
    }
}

/// Something the core did on the user's behalf, or failed to do.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// Epoch milliseconds.
    pub at: i64,
    pub kind: NoticeKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum NoticeKind {
    Accepted,
    Declared {
        champion_id: i64,
    },
    Picked {
        champion_id: i64,
        locked: bool,
    },
    Banned {
        champion_id: i64,
    },
    PlayedAgain,
    /// Took a wishlist champion from the ARAM bench.
    Swapped {
        champion_id: i64,
    },
    /// Sent the champ-select callout.
    CalledOut {
        lines: u32,
    },
    /// Put the remembered chat status back after the client reset it.
    PresenceRestored {
        availability: String,
    },
    /// The client kept undoing the remembered status or the disguised rank; winer stopped trying
    /// until the rule changes or the client reconnects.
    PresenceRefused,
    /// Another program launches the client's interface (IFEO). With the experimental switch on
    /// (`yielded`) winer linked no loader of its own; off, both may load. Once a run.
    ForeignLoader {
        program: String,
        yielded: bool,
    },
    /// The client came back on a new version and the self-check found `failed` checks failing.
    DiagnosticsFailed {
        version: String,
        failed: u32,
    },
    Failed {
        action: String,
        message: String,
    },
    /// Shown over a game in full screen, the match details panel made the game leave the front (it
    /// left full screen, or minimized): it shows over full screen no more in this run. Once a game.
    DetailsFullScreen,
    // Runes, spells and item sets (`loadout`).
    /// Set up the runes and summoner spells for the champion just taken: each half from the user's
    /// own setup, winer's numbers or the client's pages (`None`: that half was not set up).
    LoadoutApplied {
        champion_id: i64,
        runes: Option<crate::loadout::LoadoutOrigin>,
        spells: Option<crate::loadout::LoadoutOrigin>,
        /// Runes were to go up, but no page could take them.
        no_page: bool,
        /// Halves the player changed themselves for the champion, or put up from a panel, and
        /// still had: left as they are.
        kept: Vec<crate::loadout::LoadoutPart>,
    },
    /// Wrote winer's item set for the champion just taken: the items of the user's own setup
    /// (`Mine`), or the recommended build (`Recommended`).
    ItemSetWritten {
        champion_id: i64,
        origin: crate::loadout::LoadoutOrigin,
    },
    /// The client refused winer's item set: the player's own item sets fill its list.
    ItemSetsFull,
    // Rewards (`rewards`).
    /// Claimed `claimed` grants by the automatic switch; `left` still wait for the player.
    RewardsClaimed {
        claimed: u32,
        left: u32,
    },
    /// The automatic claim failed for `failed` grants; the Tools page says which.
    RewardsFailed {
        failed: u32,
    },
    // The callout's shortcut (`callout::press`), which may act while the window is hidden.
    /// Typed the callout into the game's team chat: `lines` messages.
    TypedInGame {
        lines: u32,
    },
    /// Typing the callout into the game stopped part of the way, for `reason` (the game's window
    /// left the foreground, or the system refused a key press); `lines` messages had gone out.
    TypingStopped {
        lines: u32,
        reason: CalloutSkip,
    },
    /// The callout's shortcut sent nothing.
    CalloutSkipped {
        reason: CalloutSkip,
    },
    // The Quick chat page's shortcuts (`comeback::press`, `comeback::message_press`), which act
    // while the window may be hidden. `message` names the quick message a shortcut sent, counted
    // from 1; `None` is a random line's.
    /// A line went out whole, in `messages` messages: one in champ select; in the game a line
    /// longer than one message is typed as two or more.
    ComebackSent {
        place: ComebackPlace,
        messages: u32,
        message: Option<u8>,
    },
    /// Typing a line into the game stopped after `sent` messages, for `reason`: the line went out
    /// cut.
    ComebackStopped {
        place: ComebackPlace,
        sent: u32,
        reason: CalloutSkip,
        message: Option<u8>,
    },
    /// A shortcut of the page sent nothing, for `reason`. A too-soon skip names the spacing it fell
    /// within (`spacing_ms`: 3 s, or the custom spacing's interval while it is on); any other has
    /// none.
    ComebackSkipped {
        place: ComebackPlace,
        reason: CalloutSkip,
        message: Option<u8>,
        spacing_ms: Option<u32>,
    },
    // A quick phrase sent without the board's menu: by its shortcut (`comeback::phrase_press`), or
    // by a trade the user asked for (`comeback::trade_events`).
    /// Sent a message to champ select's chat for the teammate asked to trade: the first quick
    /// phrase, or for a trade that went through the thank-you.
    PhraseSent {
        trigger: PhraseTrigger,
    },
    /// A quick phrase or a thank-you sent nothing, for `reason`; a too-soon skip names the spacing,
    /// as for the Quick chat page's.
    PhraseSkipped {
        reason: PhraseSkip,
        trigger: PhraseTrigger,
        spacing_ms: Option<u32>,
    },
    // 赛后喊话: the post-game shortcut (`comeback::post_game_press`), which types the user's
    // sentences into the game's chat for everyone.
    /// Every sentence went out: `lines` of them typed into the game's chat for everyone.
    PostGameSent {
        lines: u32,
    },
    /// Typing the sentences stopped part of the way, for `reason` (the game's window left the
    /// foreground, or the system refused a key press): `sent` of `total` had gone out whole.
    PostGameStopped {
        sent: u32,
        total: u32,
        reason: CalloutSkip,
    },
    /// Nothing was typed, for `reason`: `NotNow` outside a running game.
    PostGameSkipped {
        reason: CalloutSkip,
    },
    // 玩家标记 (`notes`, `settings::MarkSettings`).
    /// Players the user marked came into the match: `allies` on the user's team, `enemies` on the
    /// other once the game loaded. Once a match for each player; who they are is in the view
    /// (`ChampSelectView::marked`, `GameView::marked`), never in the notice, which the log records.
    MarkedPlayers {
        allies: u32,
        enemies: u32,
    },
}

/// What sent a quick phrase, or the thank-you, without the board's menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PhraseTrigger {
    /// The quick phrase's shortcut.
    Shortcut,
    /// The user asked a teammate to trade (`settings::TradeRule::on_ask`).
    Asked,
    /// A trade the user asked for went through (`settings::TradeRule::on_done`): the thank-you.
    Done,
}

/// Why the quick phrase's shortcut sent nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PhraseSkip {
    /// Not in champ select: the phrases go to its chat only.
    NotChampSelect,
    /// No teammate has been asked to trade (交换) yet, or they have answered: the phrase names the
    /// one asked.
    NoTrade,
    /// Within the spacing (`comeback::spacing`) of the last comeback or quick phrase that went out.
    TooSoon,
    /// The last line was still going out, as for [`CalloutSkip::Busy`].
    Busy,
}

/// Where a comeback goes: champ select's chat, or the game's team or all chat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ComebackPlace {
    ChampSelect,
    Team,
    All,
}

/// Why the callout's shortcut sent nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CalloutSkip {
    /// Neither champ select nor a running game; for the post-game sentences, no running game.
    NotNow,
    /// Nobody to talk about: no rated teammate in champ select; in game, nobody in the lines chosen
    /// to be typed there (no enemy who stands out, no rated teammate).
    NothingToSay,
    /// The game runs and in-game sending is off.
    InGameOff,
    /// The game's window was not the foreground window; winer never brings it there itself.
    NotInFront,
    /// The system refused the key presses; a game that runs with more rights than winer is one
    /// reason it does.
    Blocked,
    /// Typing into the game is a Windows feature.
    Unsupported,
    /// The game runs with more rights than winer (a client started from WeGame runs elevated, and
    /// so does its game), so the system would drop every key winer pressed: nothing was typed.
    NeedsAdmin,
    /// The Quick chat page has no line to send: no random line of the user's and no library in use,
    /// no quick message for that shortcut, or no post-game sentence.
    NoLines,
    /// Within the spacing (`comeback::spacing`) of the last comeback that went out.
    TooSoon,
    /// The last line was still going out: a press of the callout's, a Quick chat line's, the quick
    /// phrase's or the post-game shortcut came while the one before it was still being posted to
    /// champ select's chat or typed into the game, its wait for the last chat box to close
    /// included. The shell carries out one press at a time, so this one sent nothing, and nothing
    /// waits to go.
    Busy,
}

/// The downloaded library (在线语录) as the Comebacks page shows it (`comeback::Library`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ComebackLibrary {
    /// A library is downloaded and readable.
    pub downloaded: bool,
    /// Its 口吐芬芳 (`min`) and 火力全开 (`max`) lines, after the clean-up.
    pub mild: u32,
    pub strong: u32,
    /// When it was downloaded, in milliseconds since the epoch.
    pub fetched_at: Option<i64>,
    /// The user changed its lines since the download: removing it loses that.
    pub edited: bool,
}

/// What saving the edited library answers: its status, and its lines as the core kept them.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ComebackLibrarySaved {
    pub status: ComebackLibrary,
    pub lines: ComebackLibraryLines,
}

/// The downloaded library's lines by set, as the Comebacks page lists and edits them; the window
/// sends both sets back whole, and the core answers them cleaned (`comeback::edited_lines`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ComebackLibraryLines {
    /// 口吐芬芳.
    pub mild: Vec<String>,
    /// 火力全开.
    pub strong: Vec<String>,
}

/// A player found by Riot ID.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlayerProfile {
    pub puuid: String,
    pub name: Option<RiotId>,
    pub level: i64,
    pub icon_id: i64,
    pub private: bool,
    pub ranked: Ranked,
    /// The other shard the player was found on (`HN1`); `None` for the connected client's own.
    pub region: Option<String>,
    /// Other shards that hold the same account too, as a lookup lists them.
    pub other_regions: Vec<String>,
}

/// The chat presence the client shows to friends.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Presence {
    /// `chat`, `away`, `dnd`, `mobile` or `offline`.
    pub availability: String,
    pub status_message: String,
}

/// The desktop shell itself: version, privileges and where its files are.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    /// The process runs elevated; required to read an elevated client's credentials.
    pub elevated: bool,
    pub log_dir: String,
    pub settings_path: String,
    /// The licences of the third-party components shipped inside winer (`THIRD_PARTY_NOTICES.md`).
    pub notices: String,
}

/// When a usage statistics report goes out (使用统计, the shell's `telemetry.rs`): 30 s after
/// start, every 10 minutes while winer runs, and at exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TelemetryEvent {
    Start,
    Beat,
    Stop,
}

/// How a report went. A failed one is dropped, never sent again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TelemetryOutcome {
    /// The server took it (204).
    Delivered,
    /// No answer: offline, the server down or refusing connections, its name not found, or no
    /// answer in time.
    Unreachable,
    /// The server answered with another status.
    Refused { status: u16 },
}

/// The last report sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetrySend {
    /// Epoch milliseconds.
    pub at: i64,
    pub event: TelemetryEvent,
    pub outcome: TelemetryOutcome,
}

/// The shell's usage statistics as they stand: where the reports go, the install id, the last one
/// sent and the next one exactly as it will be sent. The window is not told any of it (the
/// owner's decision, 2026-12-19); the shell's tests read it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryStatus {
    /// The statistics server, `https://host`; `None` in a build that has none and never sends.
    pub endpoint: Option<String>,
    /// The install id (a random UUID made on the first run); `None` while nothing is sent.
    pub id: Option<String>,
    pub last: Option<TelemetrySend>,
    /// The next report's body as it will be sent, byte for byte; `None` while nothing is sent.
    pub next: Option<String>,
}

/// The updater's progress, owned by the shell and broadcast to the window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate {
        version: String,
        checked_at: i64,
    },
    Available {
        version: String,
        current: String,
        notes: Option<String>,
        date: Option<String>,
    },
    Downloading {
        version: String,
        received: u64,
        total: Option<u64>,
    },
    /// Downloaded and signature-verified; installation waits for an explicit restart action.
    Ready {
        version: String,
    },
    Installing {
        version: String,
    },
    Failed {
        message: String,
    },
}

/// Every command failure, in a shape the window can branch on.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct IpcError {
    pub code: ErrorCode,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    NotConnected,
    NotFound,
    Invalid,
    Busy,
    Client,
    /// A server answered that it cannot serve the request now (the shard's match-history server
    /// while it is overloaded): asking again later may work.
    Unavailable,
    /// The client has no room for what winer would write (its list of item sets is full).
    Full,
    /// The request named a view that has changed since: nothing was done.
    Stale,
    /// The client's region has nothing to serve the request from: asking again will not help.
    Unsupported,
    Internal,
}

// ---- Storage: what winer keeps on disk and in memory, and the cleanup (`service/caches.rs`, the
// shell's `storage.rs`) ----

/// Files on disk: how many, and how large together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DiskUse {
    pub files: u32,
    pub bytes: u64,
}

/// What winer holds in memory: the entries of all its caches, and the bytes of the pictures among
/// them, the one cache whose entries differ much in size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MemoryUse {
    pub entries: u32,
    pub image_bytes: u64,
}

/// The limits winer keeps what it stores to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StorageLimits {
    /// Log files are kept this many days, today included.
    pub log_days: u32,
    pub log_bytes: u64,
    /// One log file grows to this size; the day then goes on in another.
    pub log_file_bytes: u64,
    /// The WebView's page cache.
    pub webview_cache_bytes: u64,
    /// Game settings backups.
    pub backups: u32,
    /// Pictures held in memory.
    pub image_bytes: u64,
}

/// Whose games a player's list on this machine is kept as (`history_store`), which decides what
/// goes first past the cap: those met in a game, then those looked at, one's own last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StoredKind {
    /// The signed-in account's own.
    Me,
    /// Opened on the History page.
    #[default]
    Viewed,
    /// Read for champ select, the game or the lobby, and not opened.
    Met,
}

/// One kind's part of the history cache.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StoredShare {
    /// Its part of the file, the games it alone keeps and its share of the rest.
    pub bytes: u64,
    pub players: u32,
    /// Places kept in its players' lists.
    pub games: u32,
    /// Every list of the kind goes back to the start of its player's history.
    pub complete: bool,
}

/// Why the history cache says something in 设置 › 关于 › 存储空间.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HistoryStoreProblem {
    /// Found damaged after a run that did not end cleanly: renamed `history.db.corrupt` (removed at
    /// the next start) and made again, empty.
    Rebuilt,
    /// Made by a newer winer: set aside as `history.db.newer` and made again, empty.
    Newer,
    /// Found damaged while in use: nothing more is written or read this run.
    Damaged,
    /// The disk is full: nothing more is written this run.
    Full,
    /// The file could not be read or written: nothing more is kept this run.
    Failed,
}

/// The history cache, for 设置 › 关于 › 存储空间.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryStoreReport {
    /// 在本机保存战绩.
    pub enabled: bool,
    /// The pages of the file in use, as SQLite counts them.
    pub bytes: u64,
    /// The cap the user chose.
    pub cap_bytes: u64,
    pub me: StoredShare,
    pub viewed: StoredShare,
    pub met: StoredShare,
    pub problem: Option<HistoryStoreProblem>,
}

/// What keeping the history cache within its cap removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryTrim {
    pub players: u32,
    pub games: u32,
    pub bytes: u64,
    /// Some of the user's own oldest games went too.
    pub own: bool,
}

/// A player kept on this machine, as the search lists them while no client is connected.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StoredPlayer {
    pub puuid: String,
    /// The region the player was kept for, where it is not the account's own.
    pub platform_id: Option<String>,
    pub name: Option<RiotId>,
    pub icon_id: i64,
    pub kind: StoredKind,
    /// Places kept.
    pub games: u32,
    /// The list goes back to the start of the player's history.
    pub complete: bool,
    /// When the player was last shown, epoch milliseconds.
    pub used_at: i64,
}

/// What can be shown with no client: the account last connected, its region, and the players
/// kept most recently shown (the search's 本机保存的玩家).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OfflineHistory {
    pub viewer: String,
    pub platform_id: String,
    pub players: Vec<StoredPlayer>,
}

/// What winer keeps, for 设置 › 关于.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StorageReport {
    pub logs: DiskUse,
    /// The WebView's whole folder: its caches, and what WebView2 downloads and manages itself.
    pub webview: DiskUse,
    /// The caches within it (pages, scripts, shaders), which a cleanup clears.
    pub webview_cache: DiskUse,
    /// A cleanup asked for the WebView's caches to go; they go at the next start.
    pub webview_clear_pending: bool,
    pub backups: DiskUse,
    /// Pengu Loader and the in-client plugin.
    pub pengu: DiskUse,
    /// The settings and the remembered runes and spells.
    pub settings: DiskUse,
    /// Update installers left in the system's temporary folder.
    pub updates: DiskUse,
    /// The WeGame login window's own WebView folder (`wegame`), which a cleanup leaves alone.
    pub wegame: DiskUse,
    /// The history cache (`history_store`), which a cleanup leaves alone.
    pub history: HistoryStoreReport,
    pub memory: MemoryUse,
    pub limits: StorageLimits,
}

/// What a cleanup removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CleanupReport {
    /// Every log file but the one being written.
    pub logs: DiskUse,
    pub updates: DiskUse,
    /// The WebView's caches as they are now: in use while the window is open, they go at the next
    /// start.
    pub webview_cache: DiskUse,
    pub memory: MemoryUse,
}

// ---- Social: friends' games, the lobby, the hotkey (`friends.rs`, `live.rs`, the shell) ----

/// The friends signed in to chat and what each is playing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FriendsView {
    /// In game first (the longest-running game first), then champ select, in queue, the rest.
    /// Offline friends are left out: nothing shows them, and a long list would ride along with
    /// every patch.
    pub friends: Vec<FriendView>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FriendView {
    pub puuid: String,
    pub name: Option<RiotId>,
    pub icon_id: i64,
    /// `chat`, `away`, `dnd` or `mobile`, as the client shows it beside the name.
    pub availability: String,
    pub status: FriendStatus,
    /// Friends in one game, or one party, share a number from 1, which picks the colour they are
    /// drawn in; a friend playing without other friends has none.
    pub group: Option<u8>,
}

/// What a friend is doing, from the presence their client publishes.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FriendStatus {
    /// Signed in, not queued or playing: the home screen, a lobby, the collection.
    OutOfGame,
    /// `mode` is the queue's name in the client's catalog, else the presence's own words for it;
    /// `since` is epoch milliseconds, zero when the presence does not say.
    InQueue {
        mode: String,
        queue_id: i64,
        since: i64,
    },
    ChampSelect {
        mode: String,
        queue_id: i64,
        since: i64,
    },
    InGame {
        mode: String,
        queue_id: i64,
        /// When the game started, epoch milliseconds; zero when the presence does not say.
        started_at: i64,
        /// The game can be spectated.
        observable: bool,
    },
}

/// The party in the lobby.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LobbyView {
    pub queue_id: i64,
    /// A custom game's lobby, where everyone in it plays, on both teams.
    pub custom: bool,
    /// In the lobby's order, the local player among them; bots are left out.
    pub members: Vec<LobbyMember>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LobbyMember {
    pub puuid: String,
    pub name: Option<RiotId>,
    pub icon_id: i64,
    pub is_self: bool,
    pub leader: bool,
    /// The lanes asked for, first choice first; empty in queues without positions.
    pub positions: Vec<LanePreference>,
    pub stats: PlayerStats,
    /// Recent form, 0–10 (`rating::form_score`), once the stats are in.
    pub score: Option<f64>,
    /// The user's own note on the player (`notes`).
    pub note: Option<PlayerNote>,
}

/// A lane a lobby member asked for: one of the five, or any (补位).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LanePreference {
    Top,
    Jungle,
    Middle,
    Bottom,
    Utility,
    Fill,
}

impl LanePreference {
    /// The lane itself; `None` for any lane (补位).
    pub fn position(self) -> Option<Position> {
        Some(match self {
            Self::Top => Position::Top,
            Self::Jungle => Position::Jungle,
            Self::Middle => Position::Middle,
            Self::Bottom => Position::Bottom,
            Self::Utility => Position::Utility,
            Self::Fill => return None,
        })
    }

    /// The lobby's `firstPositionPreference` words: `TOP` … `UTILITY`, `FILL`; `UNSELECTED` and
    /// anything else is no preference.
    pub fn parse(value: &str) -> Option<Self> {
        if value.eq_ignore_ascii_case("FILL") {
            return Some(Self::Fill);
        }
        Position::parse(value).map(|position| match position {
            Position::Top => Self::Top,
            Position::Jungle => Self::Jungle,
            Position::Middle => Self::Middle,
            Position::Bottom => Self::Bottom,
            Position::Utility => Self::Utility,
        })
    }
}

/// The global shortcut that summons the window, owned by the shell and broadcast to the window.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyStatus {
    /// The combination the settings name (`Alt+Backquote`); `None` while the shortcut is off.
    pub shortcut: Option<String>,
    /// The system has it registered for winer right now.
    pub active: bool,
    /// Let go while the settings record a new combination.
    pub suspended: bool,
    /// Why the system refused it, in its own words; usually another program holds the combination.
    pub error: Option<String>,
    // Callout.
    /// The second shortcut, which sends the callout; let go and taken back together with this one.
    pub callout: CalloutHotkeyStatus,
    // The Comebacks page: its two shortcuts, held and let go with the others.
    /// The one that sends a comeback to the team (`comeback.hotkey`).
    pub comeback: CalloutHotkeyStatus,
    /// The one that sends a comeback to everyone in the game (`comeback.all_hotkey`).
    pub comeback_all: CalloutHotkeyStatus,
    /// The one that sends the first quick phrase to the teammate asked to trade
    /// (`comeback.phrase_hotkey`).
    pub phrase: CalloutHotkeyStatus,
    /// Each quick message's (`comeback.messages[i].hotkey`), in their order: always
    /// `ComebackSettings::QUICK_LIMIT` of them, a slot without a message holding none.
    pub messages: Vec<CalloutHotkeyStatus>,
    /// The post-game sentences' (`comeback.post_game.hotkey`, 赛后喊话).
    pub post_game: CalloutHotkeyStatus,
}

/// The shortcut that sends the callout (`automation.callout.hotkey`), as the shell holds it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CalloutHotkeyStatus {
    /// The combination the settings name; `None` while there is none.
    pub shortcut: Option<String>,
    /// The system has it registered for winer right now.
    pub active: bool,
    /// Why the system refused it, in its own words.
    pub error: Option<String>,
}

// ---- History: what the numbers count, and a player rated alone (`analysis.rs`, `history.rs`) ----

/// Who a game was played against, as far as form goes: only games against other players through
/// matchmaking say how someone plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum GameKind {
    /// Against other players, through matchmaking.
    #[default]
    Matched,
    /// Against the computer: co-op vs AI, Doom Bots, the tutorial.
    Bots,
    /// A lobby set up by hand, the practice tool included.
    Custom,
}

/// What a recent form was read from and what it leaves out (`analysis::form_scope`). The games it
/// looks at are `RecentForm::matches`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FormScope {
    /// Games in the client's list the form was read from.
    pub listed: u32,
    /// Custom games passed over on the way to the newest fifty.
    pub custom: u32,
    /// Games against the computer passed over likewise.
    pub bots: u32,
    /// Remakes among the games looked at: shown, never counted.
    pub remakes: u32,
}

/// A player's standing on the History page: what their form counts, and the tier, title and quip
/// it earns on its own (`history::standing`).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStanding {
    pub scope: FormScope,
    /// Absent without a counted game.
    pub rating: Option<SeatRating>,
    /// The fixed band of 峡谷八档 (`rating::FORM_GRADES`), 0 (S+) to 7 (F), the tier was read from.
    pub band: Option<u8>,
}

// ---- Diagnostics: whether what winer relies on still answers ----

/// One self-check, put together by the shell from the core's checks and its own.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsReport {
    /// Epoch milliseconds.
    pub at: i64,
    /// The client's version, when the client answered.
    pub client_version: Option<String>,
    pub checks: Vec<Check>,
}

/// One thing checked. `detail` carries data only (a version, the routes missing, a program's
/// file name, the system's refusal of a shortcut), never a port, a path or an id, so a copied
/// report can be shared as it is.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: CheckId,
    pub status: CheckStatus,
    pub reason: CheckReason,
    pub detail: Option<String>,
    /// How a request failed, for the reasons that come from one.
    pub failure: Option<CheckFailure>,
    pub took_ms: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CheckId {
    /// The client answers, and on which version.
    Client,
    /// Every client route winer calls is still in the client's own list (`/help`).
    Routes,
    /// The shard's match-history server.
    Sgp,
    SourceTencent,
    SourceOpgg,
    SourceAramgg,
    /// The loader and the in-client plugin.
    Plugin,
    Hotkey,
    Updater,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CheckStatus {
    Ok,
    Warn,
    Fail,
    /// Could not be told either way.
    Unknown,
    /// Not in use here, so not checked.
    Skipped,
}

/// Why a check came out as it did; the window words it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CheckReason {
    Fine,
    NotConnected,
    /// The shard has no match-history server winer knows (`sgp::base`).
    NoServer,
    /// The source is switched off in the settings, or nothing uses it.
    SourceOff,
    /// The request failed; `failure` says how.
    Unreachable,
    /// The client offered no list of its routes to check against.
    ListUnavailable,
    /// `detail` lists the routes the client no longer has, one per line.
    RoutesMissing,
    /// Another program launches the client (`detail`: its file name).
    ForeignLoader,
    PluginOff,
    LoaderInactive,
    PluginStale,
    /// The client is connected, but no plugin context talks to winer.
    BridgeIdle,
    NoHotkey,
    /// The system refused the shortcut (`detail`: its words).
    HotkeyRefused,
    NeverChecked,
    /// The last check for updates failed.
    CheckFailed,
}

/// How a request failed, without the request itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CheckFailure {
    Timeout,
    Connect,
    Status {
        code: u16,
    },
    /// An answer, but not one winer can read.
    Decode,
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_parse_from_the_wire_and_unknown_values_survive() {
        assert_eq!(Phase::parse("ChampSelect"), Phase::ChampSelect);
        assert_eq!(Phase::parse("None"), Phase::None);
        assert_eq!(Phase::parse("SomethingNew"), Phase::Unknown);
    }

    #[test]
    fn positions_parse_from_every_vocabulary() {
        assert_eq!(Position::parse("middle"), Some(Position::Middle));
        assert_eq!(Position::parse("BOTTOM"), Some(Position::Bottom));
        assert_eq!(Position::parse("MID"), Some(Position::Middle));
        assert_eq!(Position::parse(""), None);
        assert_eq!(Position::parse("NONE"), None);
    }

    #[test]
    fn lobby_lanes_parse_from_the_lobby_and_fill_is_one_of_them() {
        assert_eq!(
            LanePreference::parse("MIDDLE"),
            Some(LanePreference::Middle)
        );
        assert_eq!(
            LanePreference::parse("UTILITY"),
            Some(LanePreference::Utility)
        );
        assert_eq!(LanePreference::parse("FILL"), Some(LanePreference::Fill));
        assert_eq!(LanePreference::parse("UNSELECTED"), None);
        assert_eq!(LanePreference::parse(""), None);
    }

    #[test]
    fn a_history_request_names_the_player_in_its_data() {
        assert_eq!(
            serde_json::to_value(Event::OpenHistory { puuid: "p".into() }).unwrap(),
            serde_json::json!({"type": "openHistory", "data": {"puuid": "p"}})
        );
        let status = FriendStatus::InGame {
            mode: "极地大乱斗".into(),
            queue_id: 450,
            started_at: 5,
            observable: true,
        };
        assert_eq!(
            serde_json::to_value(status).unwrap(),
            serde_json::json!({"state": "inGame", "mode": "极地大乱斗", "queueId": 450, "startedAt": 5, "observable": true})
        );
    }

    #[test]
    fn a_post_game_report_names_its_game_alone() {
        assert_eq!(
            serde_json::to_value(Event::PostGame { game_id: 42 }).unwrap(),
            serde_json::json!({"type": "postGame", "data": {"gameId": 42}})
        );
    }

    #[test]
    fn the_callouts_shortcut_reports_what_it_did_in_the_windows_words() {
        let skipped = NoticeKind::CalloutSkipped {
            reason: CalloutSkip::NotInFront,
        };
        assert_eq!(
            serde_json::to_value(skipped).unwrap(),
            serde_json::json!({"kind": "calloutSkipped", "reason": "notInFront"})
        );
        assert_eq!(
            serde_json::to_value(NoticeKind::TypedInGame { lines: 3 }).unwrap(),
            serde_json::json!({"kind": "typedInGame", "lines": 3})
        );
        assert_eq!(
            serde_json::to_value(HotkeyStatus::default()).unwrap()["callout"],
            serde_json::json!({"shortcut": null, "active": false, "error": null})
        );
    }

    #[test]
    fn patches_serialize_as_key_and_value() {
        let update = Update {
            rev: 3,
            patch: Patch::Phase(Phase::Lobby),
        };
        assert_eq!(
            serde_json::to_value(update).unwrap(),
            serde_json::json!({"rev": 3, "patch": {"key": "phase", "value": "Lobby"}})
        );
    }
}
