//! The connection to the client and everything that follows from it: one loop that finds the
//! client, mirrors its state into a [`Snapshot`] and acts on it for the user.

mod ability;
mod caches;
mod comeback;
mod cross_region;
mod loadout;
mod marks;
mod onboarding;
mod postgame;
mod rewards;
mod stored;
mod ux;
mod wegame;

pub use comeback::Spaced;
pub use ux::{Readiness, UiRestart};

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, OnceLock, RwLock,
        atomic::{AtomicU64, Ordering},
    },
    task::Poll,
    time::{Duration, Instant},
};

use lcu::{Credentials, DiscoverError, EventKind, Lcu, Method};
use serde::de::DeserializeOwned;
use serde_json::json;
use tokio::{
    runtime::Handle,
    sync::{Semaphore, broadcast, watch},
    time::sleep,
};
use tracing::{debug, info, warn};

use crate::{
    analysis, augments,
    automation::{self, Availability, ChampAction, Step},
    backup::{self, BackupChannel, BackupFile, BackupInfo},
    bench, builds,
    cache::Lru,
    callout, catalog, diagnose,
    friends::{self, FRIENDS, Friend},
    history::{HistoryCache, NEWEST_TTL, Page as HistoryPage, rate_alone},
    live,
    model::{
        ChampSelectSession, ChampionMastery, ChatMe, Conversation, Entitlements, Game, GameQueue,
        GameflowSession, Lobby, MatchList, RankedStats, ReadyCheck, Summoner,
    },
    notes::{NoteStore, NoteTag, PlayerNote},
    profile::{
        self, Admit, ChallengeProfile, ChallengeSummary, ClientBanner, ClientChallenge,
        ClientTitle, Crest, CrestChange, Fix, IconChange, Regalia, SkinChoice, SummonerProfile,
    },
    recommend,
    settings::{
        self, Audience, Automation, BenchTiming, CalloutDelivery, CalloutRule, General,
        HistoryStoreSettings, Language, Mode, ModeSource, PresenceRule, ProfileSettings,
        RiftSource, Scoped, Settings, SettingsStore,
    },
    sgp,
    view::{
        AugmentDetail, ChampSelectView, Check, CheckFailure, CheckId, CheckReason, Connection,
        ErrorCode, Event, GameData, GameKind, HistorySource, IpcError, Mastery, MatchDetail,
        MatchPage, Me, Notice, NoticeKind, Patch, Phase, PlayerProfile, PlayerStanding,
        PlayerStats, PlayerSummary, Position, Presence, QueueInfo, Recommendation, RiotId, Seat,
        Snapshot, StoredKind, Update,
    },
};

const PHASE: &str = "/lol-gameflow/v1/gameflow-phase";
const GAMEFLOW: &str = "/lol-gameflow/v1/session";
const READY_CHECK: &str = "/lol-matchmaking/v1/ready-check";
const CHAMP_SELECT: &str = "/lol-champ-select/v1/session";
const SUMMONER: &str = "/lol-summoner/v1/current-summoner";
const RANKED: &str = "/lol-ranked/v1/current-ranked-stats";
/// The chat presence friends see: the status, the message and the rank (`profile`).
const CHAT_ME: &str = "/lol-chat/v1/me";
const LOBBY: &str = "/lol-lobby/v2/lobby";
/// A change to the members alone may come as an event of its own: the lobby is read again then.
const LOBBY_MEMBERS: &str = "/lol-lobby/v2/lobby/members";
const SUBSCRIPTIONS: &[&str] = &[
    PHASE,
    GAMEFLOW,
    READY_CHECK,
    CHAMP_SELECT,
    SUMMONER,
    RANKED,
    CHAT_ME,
    // The current rune page, for champ select's runes and spells (also read every few seconds).
    loadout::CURRENT_PAGE,
    // Social.
    FRIENDS,
    LOBBY,
];

/// Friends' events come in bursts (a client signing in lists them one by one): the view is
/// rebuilt once they settle.
const FRIENDS_SETTLE: Duration = Duration::from_millis(300);
/// The whole friends list is read again this often, in case an event went missing.
const FRIENDS_REFRESH: Duration = Duration::from_secs(60);
/// Sooner until it has been read once: chat can still be signing in when the client connects.
const FRIENDS_RETRY: Duration = Duration::from_secs(5);

/// Between team-visible callout lines sent one a message (`CalloutDelivery::Lines`): the gap keeps
/// the six messages below the chat's burst limit.
const MESSAGE_GAP: Duration = Duration::from_millis(350);
/// How long winer gives the post-game screen before going back to the lobby (and, in
/// `rewards`, before claiming).
const AFTER_GAME_WAIT: Duration = Duration::from_secs(3);
/// How long a failed automatic request waits to see whether the client is closing, which takes its
/// services away first: on the owner's PC (2026-12-07 to 12-12, four times, the client closed from
/// the post-game screen) both requests failed, and the connection ended 1.1–2.4 s later.
const CLOSING_WAIT: Duration = Duration::from_secs(5);
const CLOSING_POLL: Duration = Duration::from_millis(250);
/// Champ select's chat room opens a moment after champ select itself.
const CHAT_WAIT_ATTEMPTS: u32 = 10;
/// While a bench swap waits for its next request, the cached session is looked at this often:
/// the event stream says when the champion lands or goes (`bench`).
const BENCH_POLL: Duration = Duration::from_millis(50);
/// After a request answered OK, the session is read back at most this often, in case the event
/// stream is slow to say the champion landed.
const BENCH_READBACK: Duration = Duration::from_secs(1);

/// How long a player's stats are reused before they are fetched again.
const PLAYER_TTL: Duration = Duration::from_secs(600);
/// The pages of the shard server's history a player's record reads, newest first, until they hold
/// the form's window (`analysis::window_filled`): fifty games, then fifty more, a hundred at most.
/// Fifty games are 4.8–6.5 MB of JSON and took 0.4–0.75 s (NJ100, 2026-10-05; 0.57 s for 4.8 MB on
/// the evening of 2026-11-14).
const RECORD_PAGES: [(u32, u32); 2] = [(0, 50), (50, 50)];
/// The most games one page of a player's history holds.
const HISTORY_PAGE: u32 = 50;
/// How long the server's last busy answer is remembered ([`HistoryServer`]); whole pages are asked
/// for again after it.
const BUSY_MEMORY: Duration = Duration::from_secs(120);
/// Requests to the shard's server out at once, for every player and page together.
const SERVER_SLOTS: usize = 10;
/// While the server is too busy for pages, its games are read one a request, all at once as the
/// slots allow ([`read_places`]): on GZ100's evenings (2026-10-16, 23:14–23:20) pages of five or
/// twenty were refused 18 times in 18, over HTTP/1.1 and HTTP/2 alike, while single games asked
/// for ten at once came 46 times in 60. A page of History then holds this many games; a record
/// reads its form's window ([`analysis::RECENT_GAMES`]).
const SINGLE_PAGE: u32 = 10;
/// How many times a place refused as too busy is asked for.
const SINGLE_TRIES: u32 = 3;
const FAILED_PLAYER_TTL: Duration = Duration::from_secs(30);
/// A player's champion mastery answered in 9–79 ms, 46–79 KB for 102–173 champions (the owner's PC,
/// 2026-12-01, `docs/platform-notes.md`); one that takes longer than this is given up on and asked
/// for again [`FAILED_PLAYER_TTL`] later.
const MASTERY_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("the League client is not connected")]
    NotConnected,
    #[error("no player is called {0}")]
    PlayerNotFound(String),
    #[error("{0}")]
    Invalid(String),
    /// Not now: the client is in a state the request must wait out, such as a game.
    #[error("{0}")]
    Busy(String),
    #[error(transparent)]
    Lcu(#[from] lcu::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
    /// A host on the internet did not answer as expected.
    #[error("{0}")]
    Remote(String),
    /// A server answered that it cannot serve the request now (the shard's match-history server
    /// while it is overloaded); later it may.
    #[error("{0}")]
    Unavailable(String),
    /// The client has no room for what winer would write (its list of item sets is full).
    #[error("{0}")]
    Full(String),
    /// The request was made against a view that has changed since (champ select's runes and
    /// spells): nothing was done, and the newer view may be asked again.
    #[error("{0}")]
    Stale(String),
    /// Not here: the client's region has nothing winer could serve it from (no match-history
    /// server for the ability card), so asking again will not help.
    #[error("{0}")]
    Unsupported(String),
}

impl From<CoreError> for IpcError {
    fn from(error: CoreError) -> Self {
        let code = match &error {
            CoreError::NotConnected => ErrorCode::NotConnected,
            CoreError::PlayerNotFound(_) => ErrorCode::NotFound,
            CoreError::Invalid(_) => ErrorCode::Invalid,
            CoreError::Busy(_) => ErrorCode::Busy,
            CoreError::Lcu(error) if error.is_not_found() => ErrorCode::NotFound,
            CoreError::Lcu(error) if error.is_unreachable() => ErrorCode::NotConnected,
            CoreError::Lcu(_) | CoreError::Remote(_) => ErrorCode::Client,
            CoreError::Unavailable(_) => ErrorCode::Unavailable,
            CoreError::Full(_) => ErrorCode::Full,
            CoreError::Stale(_) => ErrorCode::Stale,
            CoreError::Unsupported(_) => ErrorCode::Unsupported,
            CoreError::Io(_) => ErrorCode::Internal,
        };
        Self {
            code,
            message: error.to_string(),
        }
    }
}

/// A game-data file served to the window, as the client sent it.
#[derive(Debug)]
pub struct Asset {
    pub content_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone)]
pub struct Service {
    inner: Arc<Inner>,
}

struct Inner {
    settings: SettingsStore,
    /// Orders a settings change against admitting an automatic bench request. Never held while
    /// awaiting I/O; bench code takes this before the client's live lock, never the reverse.
    bench_rule_gate: Mutex<()>,
    state: Mutex<Snapshot>,
    events: broadcast::Sender<Event>,
    runtime: Handle,
    client: RwLock<Option<Client>>,
    players: Mutex<HashMap<String, PlayerEntry>>,
    /// Each player costs three requests; four players at a time keeps the client responsive.
    player_slots: Semaphore,
    /// Numbers the requests for players' records, so that only the one awaited writes its answer.
    player_requests: AtomicU64,
    /// Players' champion mastery, read from the client beside their records (`ensure_mastery`).
    masteries: Mutex<HashMap<String, MasteryEntry>>,
    /// Pictures the window has drawn, within `caches::ASSETS`.
    assets: Mutex<Lru<String, Arc<Asset>>>,
    /// Augment descriptions, per language, with when they were fetched (`caches`).
    augment_details: tokio::sync::Mutex<AugmentDetails>,
    /// Where snapshots of the game's settings are kept; the shell names it (`set_backup_dir`).
    backups: OnceLock<PathBuf>,
    /// Remembered runes and spells, and the build panel's numbers (`loadout`).
    loadout: loadout::LoadoutState,
    /// History: pages, whole games and Riot ID lookups, for the signed-in account (`history`).
    history: Mutex<HistoryCache>,
    /// The ability card's pages of one queue each (`service/ability.rs`), kept apart from the
    /// History page's so that neither pushes the other's out.
    ability: Mutex<HistoryCache>,
    regional_history: Mutex<cross_region::RegionalHistory>,
    /// The shard's match-history server as requests to it have found it (`HistoryServer`).
    history_server: HistoryServer,
    /// History pages being read, here and on other shards, the ability card's included: the
    /// overview's 近期对局 and its card ask for the same newest page at once.
    reads: Flights,
    /// Counts the plugins' hellos on the bridge: a restarted interface is back once it changes
    /// (`ux`).
    plugin_hellos: watch::Sender<u64>,
    /// The client version the last connection saw, for the self-check after an update.
    versions: diagnose::VersionStore,
    /// The user's notes on other players (`notes`).
    notes: NoteStore,
    /// 玩家标记: the players the alert has covered this match, told of once (`service/marks.rs`).
    marks_seen: Mutex<marks::SeenThisMatch>,
    /// The new-features introduction, the 开始使用 card and the Star invitation, with the days and
    /// games they count (`crate::onboarding`, `service/onboarding.rs`).
    onboarding: crate::onboarding::OnboardingStore,
    /// 赛后战报: the report of the game just ended, and the reads for it (`service/postgame.rs`).
    post_game: Mutex<postgame::PostGameState>,
    /// Claims the rewards the client holds, one run at a time (`rewards`).
    rewards: rewards::RewardsClaimer,
    /// The Comebacks page: what went out last, and the downloaded library (`comeback`).
    comeback: comeback::ComebackState,
    /// The experimental WeGame source: its login, what it knows of each player, its queue and its
    /// budget (`crate::wegame`, `service/wegame.rs`).
    wegame: crate::wegame::State,
    /// The history kept on this machine (`history_store`, `service/stored.rs`); the shell names
    /// its folder (`set_history_store`).
    store: OnceLock<Arc<crate::history_store::HistoryStore>>,
    /// The catalog kept with it, built once for a view with no client.
    offline_data: Mutex<Option<Arc<GameData>>>,
    /// The player the History page showed last, by shard, which the cache's cap leaves alone.
    shown_history: Mutex<Option<(String, String)>>,
    /// Confirmations of a kept list's top, one at a time a player (`service/stored.rs`).
    checks: Arc<Flights>,
}

/// Augment descriptions per language, with when they were fetched.
type AugmentDetails = HashMap<Language, (Instant, Arc<Vec<AugmentDetail>>)>;

/// The shard's match-history server as winer has found it lately, shared by every request to it:
/// how many may be out at once ([`SERVER_SLOTS`]) and when it last said it was too busy. Within
/// [`BUSY_MEMORY`] of that, games are read one a request; after it, whole pages again, so a server
/// that copes again is noticed.
struct HistoryServer {
    slots: Semaphore,
    /// One more, for a game read while the user waits (a scoreboard, `shard_game`): at the peak
    /// the records champ select reads can queue hundreds of places on `slots`, 20–30 s of waiting.
    interactive: Semaphore,
    busy_at: Mutex<Option<Instant>>,
}

impl HistoryServer {
    fn new() -> Self {
        Self {
            slots: Semaphore::new(SERVER_SLOTS),
            interactive: Semaphore::new(1),
            busy_at: Mutex::new(None),
        }
    }

    /// Whether the server said it was too busy within [`BUSY_MEMORY`] of `now`.
    fn busy(&self, now: Instant) -> bool {
        lock(&self.busy_at).is_some_and(|at| now.saturating_duration_since(at) < BUSY_MEMORY)
    }

    /// Takes note of an answer that came at `now`.
    fn note<T>(&self, answer: &Result<T, CoreError>, now: Instant) {
        if let Err(CoreError::Unavailable(_)) = answer {
            *lock(&self.busy_at) = Some(now);
        }
    }
}

/// Reads of the same page one at a time: a second that finds nothing kept waits for the first, then
/// looks again, and reads only what the first did not keep. By key, each a page of one history
/// (`hold`); a reader looks before it waits, so a page kept is never waited for.
#[derive(Default)]
struct Flights(Mutex<HashMap<String, std::sync::Weak<tokio::sync::Mutex<()>>>>);

impl Flights {
    /// Waits for the read of `key` out, if any, and holds it until the guard goes.
    async fn hold(&self, key: String) -> tokio::sync::OwnedMutexGuard<()> {
        let flight = {
            let mut flights = lock(&self.0);
            flights.retain(|_, flight| flight.strong_count() > 0);
            match flights.get(&key).and_then(std::sync::Weak::upgrade) {
                Some(flight) => flight,
                None => {
                    let flight = Arc::new(tokio::sync::Mutex::new(()));
                    flights.insert(key, Arc::downgrade(&flight));
                    flight
                }
            }
        };
        flight.lock_owned().await
    }
}

/// One live connection to one client process.
#[derive(Clone)]
struct Client {
    lcu: Lcu,
    credentials: Credentials,
    /// The shard, `NJ100`; empty when chat did not say.
    platform_id: String,
    data: Arc<Mutex<Option<Arc<GameData>>>>,
    live: Arc<Mutex<Live>>,
}

/// A swap winer confirmed by reading the session back before the event stream showed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BenchLanded {
    champion: i64,
    /// The champion in hand as the event stream last showed it, before the swap.
    held_before: i64,
    at: tokio::time::Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BenchPending {
    game_id: i64,
    champion: i64,
    held_before: i64,
    generation: u64,
    /// The player's own click (the plugin's bench, winer's window), followed up until it lands.
    player: bool,
}

/// What the loop knows about the client between events.
#[derive(Default)]
struct Live {
    /// The event connection has ended. Its tasks may still hold a Client clone, but none may
    /// publish another champ select over the disconnected snapshot or a new connection's view.
    disconnected: bool,
    phase: Phase,
    me: String,
    champ_select: Option<ChampSelectSession>,
    /// The user's team as the last champ select showed it, kept after champ select for the game
    /// it leads to (`live::complete_game`), until the client is back in the lobby or queues again.
    champ_select_team: Option<live::ChampSelectTeam>,
    /// The game's session as the client last sent it, completed with `champ_select_team`
    /// (`live::complete_game`).
    gameflow: Option<GameflowSession>,
    /// The availability lists of one phase of one champ select; `None` inside while they are
    /// being fetched.
    available: Option<(ListsFor, Option<Availability>)>,
    /// The ban action winer last found nothing to ban for, so the log says so once a turn.
    idle_ban: Option<i64>,
    attempts: HashMap<(i64, Step), u8>,
    acting: bool,
    accepting: bool,
    /// Changes when a ReadyCheck starts or ends, so an old delayed accept cannot act on the next one.
    accept_generation: u64,
    /// The automatic callout went out for this champ select, or is waiting out its delay.
    callout_sent: bool,
    /// When winer saw this champ select open; it stands for the champ select as well, since no two
    /// open at the same instant.
    champ_select_opened: Option<Instant>,
    /// The bench as winer has watched it this champ select: when each champion came onto it, the
    /// phase, the requests sent (`bench`).
    bench: bench::BenchWatch,
    /// The automatic swap in flight, bound to one champ select and generation.
    bench_pending: Option<BenchPending>,
    /// Last automatic generation whose POST started. A task merely queued for a card is not
    /// evidence winer put that card in the player's hand.
    bench_sent_generation: Option<u64>,
    /// The champion the last confirmed automatic bench swap put in the player's hand.
    automatic_bench: Option<i64>,
    /// Once the held champion changes outside our pending swap, the player's choice wins for this
    /// champ select and wishlist automation stays off.
    bench_yielded: bool,
    bench_game_id: Option<i64>,
    /// The champion in hand as the last session showed it: a change outside a pending swap is the
    /// player's (a reroll, a bench click, a trade), from the first change on.
    bench_held: Option<i64>,
    /// The last swap winer confirmed by reading the session back, until the event stream shows it
    /// or the player's own hold has passed: a session sent before it landed may still come, the
    /// champion given away in hand.
    bench_landed: Option<BenchLanded>,
    /// Invalidates an older asynchronous swap after a manual choice or champ-select reset.
    bench_generation: u64,
    /// What winer keeps in the chat presence: the disguised rank and the remembered status.
    presence: profile::Keeper,
    // Social.
    /// The friends as the client last listed them; `None` until it has once.
    friends: Option<Vec<Friend>>,
    /// A rebuild of the friends view is due once the events settle.
    friends_due: bool,
    /// The lobby while there is one.
    lobby: Option<Lobby>,
    /// The local player's party as the last lobby had it, for champ select's premade marks.
    party: Vec<String>,
    /// The lanes the local player asked for in the last lobby, kept like `party` for the champ
    /// select it leads to (`automation::autofilled`).
    preferences: Option<automation::LanePreferences>,
    /// The numbers the champ select's pick suggestions asked for, and the answers (`recommend`).
    recommend: Option<recommend::RecommendState>,
    /// What was set up for the champion in hand, and the champ select to remember (`loadout`).
    loadout: loadout::LoadoutLive,
    /// The connection has not seen the client outside champ select yet: a champ select it finds
    /// was under way before it, and what the client holds there may be the player's own, from
    /// before winer was there to see (`loadout`). Set as a connection starts, so a first read of
    /// the phase that fails counts as finding one.
    joined_champ_select: bool,
    /// The trades the user asks for in this champ select (`crate::comeback::trade_events`).
    trade_watch: crate::comeback::TradeWatch,
    /// The game of the champ select this connection saw, until its end is counted
    /// (`service/onboarding.rs`): a dodge or a new queue lets it go.
    watched_game: Option<i64>,
}

impl Live {
    /// The best wish strictly above the player's hand. In the opt-in mode offer a manual choice:
    /// no session field confirms that this player can actually take a particular bench champion.
    /// The original strategy alone uses the watch's retry/give-up rules to choose its target.
    fn bench_wish(
        &self,
        rules: &Automation,
        timing: BenchTiming,
        data: Option<&GameData>,
        now: tokio::time::Instant,
    ) -> Option<i64> {
        if self.bench_yielded || !rules.bench.enabled || rules.bench.timing != timing {
            return None;
        }
        let session = self.champ_select.as_ref()?;
        let held = session.local_player()?.champion_id;
        if held <= 0
            || !rules
                .scopes
                .covers(Scoped::Bench, self.select_mode(data, session.queue_id))
        {
            return None;
        }
        // The event stream still shows the hand from before a confirmed readback. The original
        // strategy keeps its hold; a manual suggestion waits for an actual new session.
        if self.bench_landed.is_some_and(|landed| {
            landed.held_before == held
                && (timing == BenchTiming::WhenAvailable
                    || now.saturating_duration_since(landed.at) <= bench::COOLDOWN)
        }) {
            return None;
        }
        match timing {
            BenchTiming::WhenAvailable => automation::bench_pick(session, &rules.bench.champions),
            BenchTiming::Earliest => bench::pick(session, &rules.bench.champions, &self.bench),
        }
    }

    /// The catalog's mode, or the gameflow session's if it names this same queue.
    fn select_mode(&self, data: Option<&GameData>, queue_id: i64) -> Option<Mode> {
        queue_info(data, queue_id).map(QueueInfo::mode).or_else(|| {
            let queue = &self.gameflow.as_ref()?.game_data.queue;
            if queue.id != queue_id {
                return None;
            }
            gameflow_mode(queue)
        })
    }

    /// What a connection starts from, the signed-in player being `me`: a champ select it finds
    /// counts as joined under way until it sees the client in another phase.
    fn connected(me: String) -> Self {
        Self {
            me,
            joined_champ_select: true,
            ..Self::default()
        }
    }

    /// Forgets the last game and the champ select kept for it: the client is back in the lobby,
    /// or queues again.
    fn forget_game(&mut self) {
        self.gameflow = None;
        self.champ_select_team = None;
    }

    /// Forgets everything tied to one champ select.
    fn reset_champ_select(&mut self) {
        self.attempts.clear();
        self.available = None;
        self.idle_ban = None;
        self.callout_sent = false;
        self.champ_select_opened = None;
        self.bench = bench::BenchWatch::default();
        self.bench_pending = None;
        self.bench_sent_generation = None;
        self.automatic_bench = None;
        self.bench_yielded = false;
        self.bench_game_id = None;
        self.bench_held = None;
        self.bench_landed = None;
        self.bench_generation = self.bench_generation.wrapping_add(1);
        self.recommend = None;
        self.trade_watch = crate::comeback::TradeWatch::default();
        self.loadout.reset_champ_select();
    }

    /// Follows the held champion across ARAM bench events. A champion winer asked for coming into
    /// hand is winer's swap, even when a better wish took the place of its request meanwhile; any
    /// other change of the champion in hand is the player's (or a trade's), and wishlist automation
    /// leaves it alone for the rest of this champ select. Returns a champion winer's swap put in
    /// hand that no swap task is there to tell.
    fn observe_bench(&mut self, session: &ChampSelectSession) -> Option<i64> {
        if self.bench_game_id != Some(session.game_id) {
            self.bench_pending = None;
            self.bench_sent_generation = None;
            self.automatic_bench = None;
            self.bench_yielded = false;
            self.bench_game_id = Some(session.game_id);
            self.bench_held = None;
            self.bench_landed = None;
            self.bench_generation = self.bench_generation.wrapping_add(1);
        }
        let now = tokio::time::Instant::now();
        for seen in self.bench.observe(session, now) {
            match seen {
                bench::Seen::Phase { phase, t, left_ms } => info!(
                    %phase,
                    t,
                    left_ms,
                    cards = session.allow_subset_champion_picks,
                    "bench: phase"
                ),
                bench::Seen::Appeared { champion, t } => info!(champion, t, "bench: on"),
                bench::Seen::Left { champion, t, tries } => {
                    info!(champion, t, tries, "bench: off");
                }
            }
        }
        if self.bench_yielded {
            return None;
        }
        let held = session
            .local_player()
            .map_or(0, |player| player.champion_id);
        if held <= 0 {
            return None;
        }
        if let Some(landed) = self.bench_landed {
            if now.saturating_duration_since(landed.at) > bench::COOLDOWN {
                self.bench_landed = None;
            } else if held == landed.held_before {
                // Sent before the swap winer confirmed landed: nothing the player did.
                return None;
            } else if held == landed.champion {
                self.bench_landed = None;
            }
        }
        // Against the hand last shown, and the champion winer's last swap put there.
        let changed = self.bench_held.is_some_and(|before| before != held)
            || self
                .automatic_bench
                .is_some_and(|automatic| automatic != held);
        if self.bench_held.is_some_and(|before| before != held)
            && self
                .bench_pending
                .is_none_or(|pending| pending.champion != held)
        {
            // A different hand than the one a request was made from. An older readback must not
            // overrule a subsequent deal or manual choice, even if that hand later comes back.
            self.bench_sent_generation = None;
        }
        self.bench_held = Some(held);
        let pending = self.bench_pending.filter(|pending| !pending.player);
        if self.automatic_bench == Some(held) {
            return None;
        }
        if let Some(target) = pending.filter(|pending| pending.champion == held) {
            if self.bench_sent_generation == Some(target.generation) {
                // Confirm here, rather than letting a settings change discard the task before
                // it can report what the stream has already shown. No second notice from it.
                self.bench_pending = None;
                self.automatic_bench = Some(held);
                self.bench.landed(now);
                return Some(held);
            }
            // The player took it before this task sent anything. Retire the task and keep the
            // usual rules for an earlier actual request, a card deal, or a manual choice.
            self.bench_pending = None;
        }
        if self.bench.asked_lately(held, now) {
            // A request a better wish replaced, landed all the same: winer's swap, and the
            // player's own hold starts.
            info!(
                held,
                pending = ?pending.map(|pending| pending.champion),
                "bench: an earlier request landed"
            );
            self.automatic_bench = Some(held);
            self.bench.landed(now);
            return Some(held);
        }
        // With champion cards, a player's switch between their own cards while they are revealed
        // is their deal, not a choice against the wishlist: a change counts from finalization on.
        if !changed
            || (session.allow_subset_champion_picks && session.timer.phase != "FINALIZATION")
        {
            return None;
        }
        info!(
            held,
            automatic = ?self.automatic_bench,
            pending = ?self.bench_pending.map(|pending| pending.champion),
            "the champion in hand changed by hand: no more wishlist swaps this champ select"
        );
        self.bench_yielded = true;
        self.bench_pending = None;
        self.bench_generation = self.bench_generation.wrapping_add(1);
        None
    }

    /// Keeps champion lists that answer the request still awaited; an answer for an earlier
    /// phase, or another champ select, is dropped.
    fn keep_lists(&mut self, asked: &ListsFor, lists: Availability) {
        if let Some((awaited, slot)) = &mut self.available
            && awaited == asked
        {
            *slot = Some(lists);
        }
    }
}

/// The champ select, and the phase of it, that champion lists were asked for in. Each phase asks
/// again, so the bans and picks go by what the client says while they are on, never by what it
/// said while planning: asked once a champ select, ranked bans went by planning's lists and were
/// never made (2026-11-18).
#[derive(Clone, Debug, PartialEq, Eq)]
struct ListsFor {
    game_id: i64,
    phase: String,
}

impl ListsFor {
    fn of(session: &ChampSelectSession) -> Self {
        Self {
            game_id: session.game_id,
            phase: session.timer.phase.clone(),
        }
    }
}

enum PlayerEntry {
    /// A request is out: the `generation`th, for a form read within `focus`. A request for another
    /// focus takes its place, and only the request awaited writes its answer ([`finish_load`]).
    Loading {
        generation: u64,
        focus: Option<analysis::Focus>,
    },
    /// When it was fetched; `None` once the player has finished a game since.
    Ready(Arc<PlayerRecord>, Option<Fetched>),
    Failed(String, Instant),
}

/// When a record was fetched, and how much older than that it is taken to be. A record is aged by
/// adding to its age, never by moving its `Instant` back: on Windows an `Instant` counts from boot
/// and cannot go back further than the PC has been up (`Instant::checked_sub` is `None`), so a
/// record aged that way on a PC started minutes ago was taken as fresh.
#[derive(Clone, Copy, Debug)]
struct Fetched {
    at: Instant,
    older: Duration,
}

impl Fetched {
    fn at(at: Instant) -> Self {
        Self {
            at,
            older: Duration::ZERO,
        }
    }

    fn age(self, now: Instant) -> Duration {
        now.saturating_duration_since(self.at)
            .saturating_add(self.older)
    }

    /// Taken as at least `age` old at `now`.
    fn aged(self, age: Duration, now: Instant) -> Self {
        let short = age.saturating_sub(now.saturating_duration_since(self.at));
        Self {
            older: self.older.max(short),
            ..self
        }
    }
}

/// A player's champion mastery by champion, as the client listed it (`Service::ensure_mastery`).
enum MasteryEntry {
    Loading,
    /// When it was read.
    Ready(Arc<HashMap<i64, Mastery>>, Instant),
    Failed(Instant),
}

impl MasteryEntry {
    /// Whether it is to be read again: kept past [`PLAYER_TTL`], or failed past
    /// [`FAILED_PLAYER_TTL`]; never while a read is out.
    fn due(&self, now: Instant) -> bool {
        match self {
            Self::Loading => false,
            Self::Ready(_, at) => now.saturating_duration_since(*at) >= PLAYER_TTL,
            Self::Failed(at) => now.saturating_duration_since(*at) >= FAILED_PLAYER_TTL,
        }
    }
}

/// Whether `puuid`'s record is to be asked for within `focus`, and if so marks the request out as
/// the `generation`th: nothing kept serves it fresh, and no request for the same focus is out.
fn begin_load(
    players: &mut HashMap<String, PlayerEntry>,
    puuid: &str,
    focus: Option<&analysis::Focus>,
    kinds: &analysis::QueueKinds,
    generation: u64,
) -> bool {
    let due = match players.get(puuid) {
        Some(PlayerEntry::Loading { focus: loading, .. }) => loading.as_ref() != focus,
        Some(entry @ PlayerEntry::Ready(record, _)) => {
            !(entry.fresh(PLAYER_TTL).is_some() && record.serves(focus, kinds))
        }
        Some(PlayerEntry::Failed(_, at)) => at.elapsed() >= FAILED_PLAYER_TTL,
        None => true,
    };
    if due {
        players.insert(
            puuid.to_owned(),
            PlayerEntry::Loading {
                generation,
                focus: focus.cloned(),
            },
        );
    }
    due
}

/// Keeps what the `generation`th request for `puuid` brought, if that request is still the one
/// awaited: a newer one, or an answer already in, wins. For an account signed out since (`current`
/// false) the request's own mark is removed instead. Returns whether the answer was kept.
fn finish_load(
    players: &mut HashMap<String, PlayerEntry>,
    puuid: &str,
    generation: u64,
    entry: PlayerEntry,
    current: bool,
) -> bool {
    let awaited = matches!(
        players.get(puuid),
        Some(PlayerEntry::Loading { generation: out, .. }) if *out == generation
    );
    if !awaited {
        return false;
    }
    if current {
        players.insert(puuid.to_owned(), entry);
    } else {
        players.remove(puuid);
    }
    current
}

/// What a player's summary is worked out from, as the client sent it. The summary is read from it
/// each time it is shown, so it follows the catalog: which queues are played against the computer
/// is known only once the catalog has arrived, which can be after the record.
struct PlayerRecord {
    summoner: Summoner,
    ranked: Option<RankedStats>,
    games: Vec<Game>,
    /// The kind of game the games were fetched to fill a form of (`None`: every kind).
    focus: Option<analysis::Focus>,
    /// The games are all there are: the history ended, or the client's own list stood in.
    complete: bool,
    /// The games came from the history cache without the server confirming the newest now: when
    /// it last did (`PlayerSummary::as_of`).
    as_of: Option<i64>,
}

impl PlayerRecord {
    /// Whether the record holds what a form read within `focus` needs: fetched for it, holding its
    /// whole window anyway, or all the history there is.
    fn serves(&self, focus: Option<&analysis::Focus>, kinds: &analysis::QueueKinds) -> bool {
        self.complete
            || self.focus.as_ref() == focus
            || analysis::window_filled(&self.games, kinds, focus)
    }
}

impl PlayerEntry {
    /// A record read at `now`. One the history cache could not confirm with the server
    /// (`PlayerRecord::as_of`: busy, or no token) is aged so it is asked for again
    /// [`FAILED_PLAYER_TTL`] later, as a failure is: champ select and the lobby do not say 截至, so
    /// it is not shown as current for [`PLAYER_TTL`].
    fn loaded(record: Arc<PlayerRecord>, now: Instant) -> Self {
        let older = if record.as_of.is_some() {
            PLAYER_TTL - FAILED_PLAYER_TTL
        } else {
            Duration::ZERO
        };
        Self::Ready(record, Some(Fetched::at(now).aged(older, now)))
    }

    /// A record fetched within `max_age`, and no game of the player's has ended since.
    fn fresh(&self, max_age: Duration) -> Option<&Arc<PlayerRecord>> {
        match self {
            Self::Ready(record, Some(fetched)) if fetched.age(Instant::now()) < max_age => {
                Some(record)
            }
            _ => None,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

/// An event's payload, or `None` when the resource was deleted (`null`) or did not decode.
fn decode<T: DeserializeOwned>(value: serde_json::Value) -> Option<T> {
    if value.is_null() {
        return None;
    }
    serde_json::from_value(value)
        .map_err(|error| debug!(%error, "event payload did not decode"))
        .ok()
}

impl Service {
    /// A service whose background work runs on `runtime`. Nothing happens until [`Self::start`].
    pub fn new(settings_path: impl Into<PathBuf>, runtime: Handle) -> Self {
        let (events, _) = broadcast::channel(256);
        let settings_path = settings_path.into();
        // A new install has neither the settings nor the client version seen: settings alone are
        // not enough, an older user who never changed one has none. Looked at before anything here
        // writes either.
        let fresh =
            !settings_path.exists() && !settings_path.with_file_name("diagnostics.json").exists();
        let onboarding = crate::onboarding::OnboardingStore::open(
            settings_path.with_file_name("onboarding.json"),
            fresh,
        );
        // The user's own setups live in a file of their own beside the settings, as does the client
        // version last seen; the setups winer up to 0.0.24 remembered by itself are only counted.
        let presets = settings_path.with_file_name("loadout-presets.json");
        let loadouts = settings_path.with_file_name("loadouts.json");
        let versions =
            diagnose::VersionStore::new(settings_path.with_file_name("diagnostics.json"));
        let notes = NoteStore::open(settings_path.with_file_name("notes.json"));
        let comeback =
            comeback::ComebackState::new(settings_path.with_file_name("comeback-library.json"));
        Self {
            inner: Arc::new(Inner {
                settings: SettingsStore::open(settings_path),
                bench_rule_gate: Mutex::new(()),
                state: Mutex::new(Snapshot::default()),
                events,
                runtime,
                client: RwLock::new(None),
                players: Mutex::new(HashMap::new()),
                player_slots: Semaphore::new(4),
                player_requests: AtomicU64::new(0),
                masteries: Mutex::new(HashMap::new()),
                assets: Mutex::new(Lru::new(caches::ASSETS)),
                augment_details: tokio::sync::Mutex::new(HashMap::new()),
                backups: OnceLock::new(),
                loadout: loadout::LoadoutState::new(presets, loadouts),
                history: Mutex::new(HistoryCache::default()),
                ability: Mutex::new(HistoryCache::default()),
                regional_history: Mutex::new(cross_region::RegionalHistory::default()),
                history_server: HistoryServer::new(),
                reads: Flights::default(),
                plugin_hellos: watch::Sender::new(0),
                versions,
                notes,
                marks_seen: Mutex::default(),
                onboarding,
                post_game: Mutex::default(),
                rewards: rewards::RewardsClaimer::default(),
                comeback,
                wegame: crate::wegame::State::default(),
                store: OnceLock::new(),
                offline_data: Mutex::new(None),
                shown_history: Mutex::new(None),
                checks: Arc::default(),
            }),
        }
    }

    pub fn start(&self) {
        let service = self.clone();
        self.inner.runtime.spawn(async move { service.run().await });
        // Storage: the caches let go of what has expired.
        self.start_sweeping();
    }

    pub fn snapshot(&self) -> Snapshot {
        lock(&self.inner.state).clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.inner.events.subscribe()
    }

    pub fn settings(&self) -> Settings {
        self.inner.settings.get()
    }

    pub fn set_settings(&self, settings: Settings) -> Result<Settings, CoreError> {
        let (previous, saved) = {
            let _admission = lock(&self.inner.bench_rule_gate);
            let previous = self.settings();
            let saved = self.inner.settings.set(settings)?;
            if (previous.automation.bench != saved.automation.bench
                || previous.automation.scopes.bench != saved.automation.scopes.bench)
                && let Ok(client) = self.client()
            {
                // Drop only the automatic task. Do not reset its spent budget, the champion in
                // hand, a player's own pending click, or their choice to take over this match.
                {
                    let mut live = lock(&client.live);
                    if live.bench_pending.is_some_and(|pending| !pending.player) {
                        live.bench_pending = None;
                    }
                }
                self.schedule_bench(&client, &saved.automation);
            }
            (previous, saved)
        };
        let before = previous.profile;
        // 在本机保存战绩: on opens the history cache, off removes it.
        self.follow_history_store(previous.history.store, saved.history.store);
        // 赛后战报 turned off: the reads under way stop, and the report shown goes.
        if !saved.general.post_game.enabled {
            self.stop_post_game();
        }
        let _ = self
            .inner
            .events
            .send(Event::Settings(Box::new(saved.clone())));
        // Tier names and the callout's lines come from the settings.
        if let Ok(client) = self.client() {
            self.render(&client);
            self.on_profile_settings(&client, &before, &saved.profile);
        }
        Ok(saved)
    }

    /// The connected client's catalog; with no client, the one kept with the history cache, so
    /// what it keeps is named and scored.
    pub fn game_data(&self) -> Option<Arc<GameData>> {
        match self.client() {
            Ok(client) => lock(&client.data).clone(),
            Err(_) => self.offline_data(),
        }
    }

    /// The connected client's install directory (`…\LeagueClient`).
    pub fn client_dir(&self) -> Option<PathBuf> {
        self.client().ok()?.credentials.client_dir
    }

    /// `count` of `puuid`'s games from the `begin`-th newest. On a Tencent shard they come from its
    /// match-history server, in fewer games a page while it is too busy for that many; the client's
    /// own history only stands in for the first page, because it answers every page with the same
    /// newest twenty (`sgp`). Pages are kept for a while (`history`), so going back to a player,
    /// paging back and the overview's short list ask for nothing again. A player the history cache
    /// keeps is read from it, the newest games confirmed with the server first (`service/stored.rs`);
    /// with no client, what it keeps is the history.
    pub async fn match_history(
        &self,
        puuid: &str,
        begin: u32,
        count: u32,
    ) -> Result<MatchPage, CoreError> {
        self.match_history_as(puuid, begin, count, false).await
    }

    /// [`match_history`](Self::match_history), with `stored` from the history cache alone,
    /// nothing confirmed or read from the server: the History page's first sight of a player, drawn
    /// at once (`MatchPage::checked_at` is `None` for a player not kept).
    pub async fn match_history_as(
        &self,
        puuid: &str,
        begin: u32,
        count: u32,
        stored: bool,
    ) -> Result<MatchPage, CoreError> {
        segment(puuid)?;
        let count = count.clamp(1, HISTORY_PAGE);
        let client = match self.client() {
            Ok(client) => client,
            Err(_) => return self.offline_history(None, puuid, begin, count).await,
        };
        let me = lock(&client.live).me.clone();
        self.scope_account(&me);
        let keeping = self.keeping(
            &me,
            &client.platform_id,
            puuid,
            StoredKind::Viewed,
            self.shown_kept(&client),
        );
        if keeping.is_some() {
            self.note_history_shown(&client.platform_id, puuid);
        }
        let history_server = &self.inner.history_server;
        // A player the cache keeps: read from it alone, one read of a page at a time.
        if let Some(keeping) = &keeping {
            let _read = self.inner.reads.hold(format!("s/{puuid}@{begin}")).await;
            let cell = tokio::sync::OnceCell::new();
            let mut fetch = stored::kept_fetch(history_server, &cell, &client, puuid);
            let reach = if stored {
                stored::Reach::Stored
            } else {
                stored::Reach::Server
            };
            if let Some(read) = stored::kept_page(keeping, begin, count, reach, &mut fetch).await {
                let read = read?;
                self.same_account(&client, &me)?;
                let data = lock(&client.data).clone().unwrap_or_default();
                return Ok(stored::match_page(puuid, begin, read, &data));
            }
        }
        if stored {
            return Ok(MatchPage {
                checked_at: None,
                unconfirmed: false,
                partial: false,
                puuid: puuid.to_owned(),
                begin,
                next: begin,
                games: Vec::new(),
                has_more: true,
                source: HistorySource::Server,
            });
        }
        let look = || lock(&self.inner.history).page(&me, puuid, begin, count, Instant::now());
        // A page kept is taken at once; else one read of it at a time (`Flights`), the next one
        // finding what that kept.
        let mut _read = None;
        let mut kept = look();
        if kept.is_none() {
            _read = Some(
                self.inner
                    .reads
                    .hold(format!("h/{puuid}@{begin}+{count}"))
                    .await,
            );
            kept = look();
        }
        let page = match kept {
            Some(page) => page,
            None => {
                let started = Instant::now();
                let server = match shard(&client).await {
                    None => None,
                    Some(Err(error)) => Some(Err(error)),
                    Some(Ok(shard)) => Some(
                        history_page(
                            |begin, count| {
                                shard_page(
                                    history_server,
                                    &shard,
                                    puuid,
                                    None,
                                    begin,
                                    count,
                                    keeping.is_some(),
                                )
                            },
                            history_server,
                            begin,
                            count,
                        )
                        .await,
                    ),
                };
                // The newest page of a player not kept yet starts their list in the cache.
                let server = match (server, &keeping) {
                    (Some(Ok((mut page, more))), Some(keeping)) => {
                        if begin == 0 {
                            keeping.keep_read(0, &mut page, more).await;
                        }
                        page.kept = Vec::new();
                        Some(Ok((page, more)))
                    }
                    (server, _) => server,
                };
                let (page, keep) = fetch_history(&client, server, puuid, &me, begin, count).await?;
                if keep {
                    lock(&self.inner.history).put_read(
                        &me,
                        puuid,
                        begin,
                        page.clone(),
                        started,
                        Instant::now(),
                    );
                }
                page
            }
        };
        self.same_account(&client, &me)?;
        let data = lock(&client.data).clone().unwrap_or_default();
        Ok(MatchPage {
            checked_at: None,
            unconfirmed: false,
            partial: false,
            puuid: puuid.to_owned(),
            begin,
            next: begin + page.entries.len() as u32,
            games: page
                .entries
                .iter()
                .flatten()
                .filter_map(|game| analysis::match_summary(puuid, game, &data.roles, &data.kinds))
                .collect(),
            has_more: page.more,
            source: page.source,
        })
    }

    /// One game's scoreboard, scored from the copy of the game its history page was, so that it
    /// names the score, grade and award the list did. A game a kept page of the shard's server
    /// holds is drawn from that page (`history`), or from the history cache; any other is read from
    /// that server where the shard has one, and from the client where it has none or the server
    /// cannot answer (`fetch_game`). What is read is kept, but for the client's copy of a game on a
    /// shard with a server: the next look asks the server again. With no client, the cache's copy.
    pub async fn match_detail(&self, game_id: i64) -> Result<MatchDetail, CoreError> {
        let client = match self.client() {
            Ok(client) => client,
            Err(_) => return self.offline_detail(None, game_id).await,
        };
        let me = lock(&client.live).me.clone();
        self.scope_account(&me);
        let (game, _) = self
            .scoreboard(&client, &me, game_id, ClientCopy::Allowed, shard(&client))
            .await?;
        self.same_account(&client, &me)?;
        let data = lock(&client.data).clone();
        let no_roles = crate::role::Roles::new();
        Ok(analysis::match_detail(
            &game,
            data.as_deref().map_or(&no_roles, |data| &data.roles),
        ))
    }

    /// Game `game_id` for `me`'s scoreboard, and where it came from: a kept page's copy or the
    /// history cache's, else the shard's server's (`server` finds the shard, and is awaited only
    /// then), the client's where the shard has no server, and the client's standing in for the
    /// server's where the server cannot answer and `copy` allows it. What is read is kept, but for
    /// that stand-in: the next look asks the server again.
    async fn scoreboard(
        &self,
        client: &Client,
        me: &str,
        game_id: i64,
        copy: ClientCopy,
        server: impl Future<Output = Option<Result<Shard, CoreError>>>,
    ) -> Result<(Arc<Game>, ScoreboardSource), CoreError> {
        let mut kept = lock(&self.inner.history).game(me, game_id);
        if kept.is_none() {
            kept = self.kept_game(me, &client.platform_id, game_id).await;
        }
        if let Some(game) = kept {
            return Ok((game, ScoreboardSource::Kept));
        }
        let server = match server.await {
            None => None,
            Some(Err(error)) => Some(Err(error)),
            Some(Ok(shard)) => Some(shard_game(&self.inner.history_server, &shard, game_id).await),
        };
        let source = match &server {
            Some(Ok(_)) => ScoreboardSource::Server,
            None => ScoreboardSource::Client,
            Some(Err(_)) => ScoreboardSource::StandIn,
        };
        let server = match server {
            Some(Err(error)) if !copy.allows() => return Err(error),
            server => server,
        };
        let game = Arc::new(fetch_game(client, server, game_id).await?);
        if source != ScoreboardSource::StandIn {
            lock(&self.inner.history).put_game(me, game.clone(), Instant::now());
        }
        Ok((game, source))
    }

    /// Looks a player up by Riot ID, `name#tag`; the same ID again within a few minutes is not
    /// asked for again (`history::FOUND_TTL`).
    pub async fn find_player(&self, riot_id: &str) -> Result<PlayerProfile, CoreError> {
        let riot_id = riot_id.trim();
        let (name, tag) = riot_id.rsplit_once('#').unwrap_or((riot_id, ""));
        if name.trim().is_empty() {
            return Err(CoreError::Invalid(
                "enter a Riot ID such as name#tag".into(),
            ));
        }
        let client = self.client()?;
        let me = lock(&client.live).me.clone();
        self.scope_account(&me);
        if let Some(found) = lock(&self.inner.history).found(&me, riot_id, Instant::now()) {
            return Ok(found);
        }
        let lcu = client.lcu.clone();
        let query = query_value(&format!("{}#{}", name.trim(), tag.trim()));
        let summoner: Summoner = match lcu
            .get(&format!("/lol-summoner/v1/summoners?name={query}"))
            .await
        {
            Ok(summoner) => summoner,
            Err(error) if matches!(error.status(), Some(404 | 422)) => {
                return Err(CoreError::PlayerNotFound(riot_id.to_owned()));
            }
            Err(error) => return Err(error.into()),
        };
        if summoner.puuid.is_empty() {
            return Err(CoreError::PlayerNotFound(riot_id.to_owned()));
        }
        let ranked = lcu
            .get_optional::<RankedStats>(&format!("/lol-ranked/v1/ranked-stats/{}", summoner.puuid))
            .await
            .ok()
            .flatten();
        let profile = analysis::profile(&summoner, ranked.as_ref());
        self.same_account(&client, &me)?;
        lock(&self.inner.history).put_found(&me, riot_id, profile.clone(), Instant::now());
        Ok(profile)
    }

    pub async fn player_summary(&self, puuid: &str) -> Result<PlayerSummary, CoreError> {
        let record = self.player_record(puuid).await?;
        Ok(self.summarize(&record, None))
    }

    /// With no client, the record the history cache keeps on `platform` (the account's own where
    /// `None`), as of its top's last confirmation.
    pub async fn offline_summary(
        &self,
        platform: Option<&str>,
        puuid: &str,
    ) -> Result<PlayerSummary, CoreError> {
        let record = self.offline_record(platform, puuid).await?;
        Ok(self.summarize(&record, None))
    }

    /// A game-data asset such as a champion icon. Only `/lol-game-data/assets/` is served: the
    /// window must not reach the rest of the LCU through the asset protocol.
    pub async fn asset(&self, path: &str) -> Result<Arc<Asset>, CoreError> {
        if !path.starts_with("/lol-game-data/assets/") || path.contains("..") {
            return Err(CoreError::Invalid(format!("not a game-data asset: {path}")));
        }
        if let Some(asset) = lock(&self.inner.assets).get(path, Instant::now()) {
            return Ok(asset.clone());
        }
        let (content_type, bytes) = self.client()?.lcu.bytes(path).await?;
        let asset = Arc::new(Asset {
            content_type: content_type.unwrap_or_else(|| "application/octet-stream".into()),
            bytes,
        });
        let size = asset.bytes.len();
        lock(&self.inner.assets).insert(path.to_owned(), asset.clone(), size, Instant::now());
        Ok(asset)
    }

    /// `chat`, `away` or `offline`, the states the client offers itself, or `mobile`, the phone
    /// app's, which the desktop client keeps and shows as 在线分组. A request for `dnd` is ignored:
    /// the client marks games on its own (measured on 16.19, `docs/platform-notes.md`). With the
    /// mobile message on, the status message follows the state (`profile::mobile_message_for`).
    /// Returns the presence afterwards.
    pub async fn set_availability(&self, availability: &str) -> Result<Presence, CoreError> {
        if !PresenceRule::AVAILABILITIES.contains(&availability) {
            return Err(CoreError::Invalid(format!(
                "unknown availability {availability}"
            )));
        }
        let lcu = self.client()?.lcu;
        lcu.put(CHAT_ME, &json!({ "availability": availability }))
            .await?;
        // The client answers 201 to a state it then declines; only reading back tells.
        let me: ChatMe = lcu.get(CHAT_ME).await?;
        if me.availability != availability {
            return Err(CoreError::Invalid(format!(
                "the client kept {} instead of {availability}",
                me.availability
            )));
        }
        if !self.settings().profile.presence.mobile_message {
            return Ok(presence_of(me));
        }
        follow_mobile_message(&lcu, me, true).await
    }

    /// Brings the status message in line with the mobile-message switch as it is now: the message
    /// for the mobile state where the client shows that state with none, nothing where winer's no
    /// longer belongs. Returns the presence afterwards.
    pub async fn apply_mobile_message(&self) -> Result<Presence, CoreError> {
        let on = self.settings().profile.presence.mobile_message;
        let lcu = self.client()?.lcu;
        let me: ChatMe = lcu.get(CHAT_ME).await?;
        follow_mobile_message(&lcu, me, on).await
    }

    pub async fn set_status_message(&self, message: &str) -> Result<(), CoreError> {
        self.client()?
            .lcu
            .put(CHAT_ME, &json!({ "statusMessage": message }))
            .await?;
        Ok(())
    }

    pub async fn presence(&self) -> Result<Presence, CoreError> {
        let me: ChatMe = self.client()?.lcu.get(CHAT_ME).await?;
        Ok(presence_of(me))
    }

    /// Sends the champ-select callout now, to `audience` or the configured one. Returns the number
    /// of lines sent.
    pub async fn send_callout(&self, audience: Option<Audience>) -> Result<u32, CoreError> {
        let client = self.client()?;
        let lines = lock(&self.inner.state)
            .champ_select
            .as_ref()
            .map(|view| view.callout.clone())
            .unwrap_or_default();
        if lines.is_empty() {
            return Err(CoreError::Invalid(
                "nobody in champ select has been rated yet".into(),
            ));
        }
        let rule = self.settings().automation.callout;
        let audience = audience.unwrap_or(rule.audience);
        let chat = champ_select_chat(&client.lcu)
            .await?
            .ok_or_else(|| CoreError::Invalid("champ select chat is not open".into()))?;
        say(&client.lcu, &chat, &lines, audience, rule.delivery).await?;
        Ok(lines.len() as u32)
    }

    /// What each Hextech ARAM augment does, from ARAM.GG, once per language and half a day
    /// (`caches::AUGMENT_DETAILS_TTL`); nothing while the user has switched it off. A failure is
    /// not cached, so the next view tries again.
    pub async fn augment_details(&self) -> Result<Arc<Vec<AugmentDetail>>, CoreError> {
        let general = self.settings().general;
        if !general.augment_details {
            return Ok(Arc::default());
        }
        // Held across the fetch: two views asking at once make one request.
        let mut cache = self.inner.augment_details.lock().await;
        if let Some((at, details)) = cache.get(&general.language)
            && at.elapsed() < caches::AUGMENT_DETAILS_TTL
        {
            return Ok(details.clone());
        }
        let details = Arc::new(
            augments::fetch(general.language)
                .await
                .map_err(CoreError::Remote)?,
        );
        info!(count = details.len(), "augment descriptions loaded");
        cache.insert(general.language, (Instant::now(), details.clone()));
        Ok(details)
    }

    /// The lines `rule` would send, with the user's own form in each tier.
    /// What `rule` would send under `general` (its language and titles): the window's own
    /// settings, which may be newer than the ones saved.
    pub async fn preview_callout(
        &self,
        rule: &CalloutRule,
        general: &General,
    ) -> Result<Vec<String>, CoreError> {
        let client = self.client()?;
        let me = lock(&client.live).me.clone();
        let summary = self.player_summary(&me).await?;
        let data = lock(&client.data).clone();
        let champion = |id: i64| {
            data.as_ref()?
                .champions
                .iter()
                .find(|champion| champion.id == id)
                .map(|champion| champion.short_name.clone())
        };
        Ok(callout::preview(&summary, rule, general, champion))
    }

    /// Takes `champion_id` from the ARAM bench for the player (the plugin's bench click, winer's
    /// window): the player's choice, so the wishlist's swaps stop for this champ select. The client
    /// answers OK and moves nothing while the champion is held, which the plugin no longer shows,
    /// so the request is followed up as the bench watch says until it lands (`bench`).
    pub async fn bench_swap(&self, champion_id: i64) -> Result<(), CoreError> {
        let client = self.client()?;
        let pending = {
            let mut live = lock(&client.live);
            let Some(session) = live.champ_select.as_ref().filter(|session| {
                session
                    .bench_champions
                    .iter()
                    .any(|bench| bench.champion_id == champion_id)
            }) else {
                return Err(CoreError::Invalid(format!(
                    "champion {champion_id} is not on the bench"
                )));
            };
            let pending = BenchPending {
                game_id: session.game_id,
                champion: champion_id,
                held_before: session
                    .local_player()
                    .map_or(0, |player| player.champion_id),
                generation: live.bench_generation.wrapping_add(1),
                player: true,
            };
            if !live.bench_yielded {
                info!(
                    champion = champion_id,
                    "the player took a bench champion: no more wishlist swaps this champ select"
                );
            }
            live.bench_yielded = true;
            live.bench_generation = pending.generation;
            live.bench_pending = Some(pending);
            live.bench
                .tried(champion_id, tokio::time::Instant::now(), true);
            // Don't re-render or run other rules on a manual bench click.
            self.clear_manual_bench_wish(pending.game_id);
            pending
        };
        let first = client
            .lcu
            .post(
                &format!("/lol-champ-select/v1/session/bench/swap/{champion_id}"),
                &json!({}),
            )
            .await;
        if let Err(error) = first {
            let mut live = lock(&client.live);
            if live.bench_pending == Some(pending) {
                live.bench_pending = None;
            }
            return Err(error.into());
        }
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move { service.swap_until_landed(client, pending).await });
        Ok(())
    }

    /// ARAM's reroll: a random champion for the one held, which goes to the bench.
    pub async fn reroll(&self) -> Result<(), CoreError> {
        let client = self.client()?;
        let left = lock(&client.live)
            .champ_select
            .as_ref()
            .map_or(0, |session| session.rerolls_remaining);
        if left <= 0 {
            return Err(CoreError::Invalid("no reroll left".into()));
        }
        client
            .lcu
            .post(
                "/lol-champ-select/v1/session/my-selection/reroll",
                &json!({}),
            )
            .await?;
        Ok(())
    }

    /// Restarts the client's UI process, which reloads injected plugins; the game and the login
    /// session are untouched. The new interface is brought up once it is back, as after the restart
    /// for a new loader ([`Self::restart_client_ui_when_idle`]).
    pub async fn restart_client_ui(&self) -> Result<(), CoreError> {
        let mut hellos = self.plugin_hellos();
        // Only a hello from the new interface counts.
        hellos.mark_unchanged();
        self.client()?
            .lcu
            .post("/riotclient/kill-and-restart-ux", &json!({}))
            .await?;
        self.show_client_ui_when_back(hellos);
        Ok(())
    }

    /// The shard the connected client is on, read again from the entitlements issuer where chat
    /// had not said at connection; `None` when neither knows or no client is connected.
    pub(crate) async fn current_platform(&self) -> Option<String> {
        let client = self.client().ok()?;
        if !client.platform_id.trim().is_empty() {
            return Some(client.platform_id.trim().to_owned());
        }
        let issuer = client
            .lcu
            .get::<Entitlements>("/entitlements/v1/token")
            .await
            .ok()
            .map(|entitlements| entitlements.issuer);
        platform_from("", issuer.as_deref())
    }

    /// The other shard a request names, or `None` where it names none or the connected client's
    /// own, which then takes the connected shard's own path.
    pub async fn other_region(&self, platform: Option<&str>) -> Option<String> {
        let platform = platform?.trim();
        (!self.is_current_platform(platform).await).then(|| platform.to_owned())
    }

    /// Whether `platform` is the connected client's own shard, so that a request for it takes the
    /// connected shard's own path (its caches, its server's slots, its ranks).
    pub async fn is_current_platform(&self, platform: &str) -> bool {
        self.current_platform()
            .await
            .is_some_and(|current| current.eq_ignore_ascii_case(platform.trim()))
    }

    /// Whether `client` is the connection still.
    fn holds(&self, client: &Client) -> bool {
        self.inner
            .client
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .is_some_and(|now| Arc::ptr_eq(&now.live, &client.live))
    }

    /// After an automatic request to `client` failed: whether the client went within
    /// [`CLOSING_WAIT`], as it does when the user closes it, rather than refused while it stays.
    async fn closed_meanwhile(&self, client: &Client) -> bool {
        let until = tokio::time::Instant::now() + CLOSING_WAIT;
        loop {
            if !self.holds(client) {
                return true;
            }
            if tokio::time::Instant::now() >= until {
                return false;
            }
            sleep(CLOSING_POLL).await;
        }
    }

    fn client(&self) -> Result<Client, CoreError> {
        self.inner
            .client
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
            .ok_or(CoreError::NotConnected)
    }

    fn spawn(&self, task: impl Future<Output = ()> + Send + 'static) {
        self.inner.runtime.spawn(task);
    }

    /// The user's note on `puuid`, if any.
    pub fn player_note(&self, puuid: &str) -> Result<Option<PlayerNote>, CoreError> {
        segment(puuid)?;
        Ok(self.inner.notes.get(puuid))
    }

    /// Saves the user's note on `puuid`; neither a tag nor text removes it. The views that show
    /// the player are drawn again. Writes a file: call it off the runtime.
    pub fn set_player_note(
        &self,
        puuid: &str,
        tag: Option<NoteTag>,
        text: &str,
        name: Option<RiotId>,
    ) -> Result<Option<PlayerNote>, CoreError> {
        segment(puuid)?;
        let note = self
            .inner
            .notes
            .set(puuid, tag, text, name, now_ms())
            .map_err(marks::note_error)?;
        self.redraw();
        Ok(note)
    }

    /// Removes the user's note on `puuid`; returns whether there was one. Writes a file.
    pub fn delete_player_note(&self, puuid: &str) -> Result<bool, CoreError> {
        segment(puuid)?;
        let removed = self.inner.notes.delete(puuid)?;
        if removed {
            self.redraw();
        }
        Ok(removed)
    }

    /// Asks again for `puuid`'s record when the last try failed, within the kind of game the view
    /// showing the player is of, and for their mastery when that failed; a record that loaded, or is
    /// loading, is left as it is.
    pub fn retry_player(&self, puuid: &str) -> Result<(), CoreError> {
        segment(puuid)?;
        let client = self.client()?;
        // Their mastery too, when that is what failed.
        let mastery_failed = {
            let mut masteries = lock(&self.inner.masteries);
            matches!(masteries.get(puuid), Some(MasteryEntry::Failed(_)))
                && masteries.remove(puuid).is_some()
        };
        if mastery_failed {
            self.ensure_mastery(&client, puuid);
        }
        {
            let mut players = lock(&self.inner.players);
            if !matches!(players.get(puuid), Some(PlayerEntry::Failed(..))) {
                return Ok(());
            }
            players.remove(puuid);
        }
        let focus = self.current_focus(&client);
        self.ensure_player(&client, puuid.to_owned(), focus);
        self.render(&client);
        Ok(())
    }

    /// The kind of game the live views are reading players in: champ select's queue, the game's,
    /// else the lobby's.
    fn current_focus(&self, client: &Client) -> Option<analysis::Focus> {
        let (champ_select, gameflow, lobby) = {
            let live = lock(&client.live);
            (
                live.champ_select.as_ref().map(|session| session.queue_id),
                live.gameflow.as_ref().map(|session| {
                    let queue = &session.game_data.queue;
                    (queue.id, queue.game_mode.clone())
                }),
                live.lobby.as_ref().map(|lobby| {
                    let config = &lobby.game_config;
                    (config.queue_id, config.game_mode.clone())
                }),
            )
        };
        let data = lock(&client.data).clone();
        if let Some(queue_id) = champ_select {
            return queue_focus(data.as_deref(), queue_id, "");
        }
        let (queue_id, game_mode) = gameflow.or(lobby)?;
        queue_focus(data.as_deref(), queue_id, &game_mode)
    }

    /// The live views again, with the connected client's state as it is.
    fn redraw(&self) {
        if let Ok(client) = self.client() {
            self.render(&client);
        }
    }

    /// The core's half of the self-check: the client, its routes, the shard's match-history
    /// server and the data sources the settings use. The checks run at once, each within its own
    /// time limit, and write nothing anywhere (`diagnose`).
    pub async fn diagnose(&self) -> Vec<Check> {
        let client = self.client().ok();
        let settings = self.settings();
        let builds = &settings.builds;
        // Hextech ARAM always asks Tencent first, so Tencent is in use whenever the panel is on.
        let tencent = builds.enabled;
        let opgg = builds.enabled
            && (builds.rift_source == RiftSource::OpGg
                || builds.aram_source == ModeSource::OpGg
                || builds.arena_source == ModeSource::OpGg);
        let aramgg =
            settings.general.augment_details || (builds.enabled && builds.hextech_fallback);
        let client = client.as_ref();
        let (client_check, routes, server, tencent, opgg, aramgg) = tokio::join!(
            diagnose::timed(CheckId::Client, check_client(client)),
            diagnose::timed(CheckId::Routes, check_routes(client)),
            diagnose::timed(CheckId::Sgp, check_server(client)),
            diagnose::timed(
                CheckId::SourceTencent,
                check_source(tencent, builds::probe_tencent())
            ),
            diagnose::timed(
                CheckId::SourceOpgg,
                check_source(opgg, builds::probe_opgg())
            ),
            diagnose::timed(
                CheckId::SourceAramgg,
                check_source(aramgg, builds::probe_aramgg())
            ),
        );
        vec![client_check, routes, server, tencent, opgg, aramgg]
    }

    /// Keeps the connected client's version as the one last seen, and returns it when another was
    /// seen before: the client has updated, and the shell runs the self-check.
    pub async fn note_client_version(&self) -> Result<Option<String>, CoreError> {
        let client = self.client()?;
        let version: String = client.lcu.get("/lol-patch/v1/game-version").await?;
        Ok(self.inner.versions.note(&version)?)
    }

    fn notice(&self, kind: NoticeKind) {
        info!(?kind, "notice");
        let _ = self
            .inner
            .events
            .send(Event::Notice(Notice { at: now_ms(), kind }));
    }

    /// Replaces one field of the snapshot and announces it, unless it did not change.
    fn patch(&self, patch: Patch) {
        fn replace<T: PartialEq + Clone>(field: &mut T, value: &T) -> bool {
            let changed = field != value;
            if changed {
                *field = value.clone();
            }
            changed
        }
        let mut state = lock(&self.inner.state);
        let changed = match &patch {
            Patch::Connection(value) => replace(&mut state.connection, value),
            Patch::Me(value) => replace(&mut state.me, value),
            Patch::Phase(value) => replace(&mut state.phase, value),
            Patch::ChampSelect(value) => replace(&mut state.champ_select, value),
            Patch::Game(value) => replace(&mut state.game, value),
            Patch::Friends(value) => replace(&mut state.friends, value),
            Patch::Lobby(value) => replace(&mut state.lobby, value),
            Patch::Wegame(value) => replace(&mut state.wegame, value),
        };
        if changed {
            state.rev += 1;
            // Sent under the lock, so revisions reach every subscriber in order.
            let _ = self.inner.events.send(Event::Update(Update {
                rev: state.rev,
                patch,
            }));
        }
    }

    async fn run(self) {
        loop {
            let credentials = self.find_client().await;
            info!(port = credentials.port, pid = ?credentials.pid, "client found");
            self.patch(Patch::Connection(Connection::Connecting {
                port: credentials.port,
            }));
            match self.serve(credentials).await {
                Ok(()) => info!("client closed the event socket"),
                Err(error) => warn!(%error, "client connection ended"),
            }
            self.disconnect_client();
            for patch in [
                Patch::Me(None),
                Patch::Phase(Phase::None),
                Patch::Game(None),
                Patch::Friends(None),
                Patch::Lobby(None),
            ] {
                self.patch(patch);
            }
            sleep(Duration::from_secs(2)).await;
        }
    }

    /// The event socket closed: a task holding the old connection must never keep swapping over
    /// HTTP or republish its view, even when HTTP itself is still reachable.
    fn disconnect_client(&self) {
        let _admission = lock(&self.inner.bench_rule_gate);
        let client = self
            .inner
            .client
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(client) = client {
            let mut live = lock(&client.live);
            live.disconnected = true;
            live.champ_select = None;
            live.reset_champ_select();
        }
        self.patch(Patch::ChampSelect(None));
    }

    async fn find_client(&self) -> Credentials {
        let mut reported = false;
        loop {
            match tokio::task::spawn_blocking(lcu::discover).await {
                Ok(Ok(credentials)) => return credentials,
                Ok(Err(DiscoverError::AccessDenied)) => {
                    if !reported {
                        warn!(
                            "the client runs elevated; its credentials need winer to run as administrator"
                        );
                        reported = true;
                    }
                    self.patch(Patch::Connection(Connection::AccessDenied));
                }
                Ok(Err(error)) => {
                    if let DiscoverError::Io(error) = &error {
                        debug!(%error, "client discovery failed");
                    }
                    self.patch(Patch::Connection(Connection::Searching));
                }
                Err(error) => warn!(%error, "client discovery panicked"),
            }
            sleep(Duration::from_secs(2)).await;
        }
    }

    async fn serve(
        &self,
        credentials: Credentials,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let lcu = Lcu::new(&credentials)?;
        let summoner = wait_until_ready(&lcu).await?;
        let mut events = lcu::subscribe(&credentials, SUBSCRIPTIONS).await?;
        let chat_platform = lcu
            .get::<ChatMe>(CHAT_ME)
            .await
            .map(|me| me.platform_id)
            .unwrap_or_default();
        let issuer = if chat_platform.trim().is_empty() {
            lcu.get::<Entitlements>("/entitlements/v1/token")
                .await
                .ok()
                .map(|entitlements| entitlements.issuer)
        } else {
            None
        };
        let platform_id = platform_from(&chat_platform, issuer.as_deref()).unwrap_or_default();
        let client = Client {
            lcu,
            credentials,
            platform_id,
            data: Arc::default(),
            live: Arc::new(Mutex::new(Live::connected(summoner.puuid.clone()))),
        };
        *self
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(client.clone());

        let initial = self.announce(&client, summoner).await;
        // A client starting up resets the status; winer's disguise is not there yet either.
        self.open_presence_window(&client);
        self.follow_friends(&client);
        if rewards::claims_on_connect(initial) {
            self.claim_rewards_by_rule(&client, false);
        }

        while let Some(event) = events.next().await {
            let event = event?;
            let data = if event.kind == EventKind::Delete {
                serde_json::Value::Null
            } else {
                event.data
            };
            match event.uri.as_str() {
                // Social: a friend's presence, or the list itself.
                uri if uri.starts_with(FRIENDS) => self.on_friends_event(&client, uri, data),
                LOBBY => self.on_lobby(&client, decode(data)),
                uri if uri.starts_with(LOBBY_MEMBERS) => self.reload_lobby(&client),
                PHASE => {
                    self.on_phase(&client, data.as_str().map_or(Phase::None, Phase::parse))
                        .await
                }
                GAMEFLOW => self.on_gameflow(&client, decode(data)),
                READY_CHECK => self.on_ready_check(&client, decode(data)),
                CHAMP_SELECT => self.on_champ_select(&client, decode(data)),
                SUMMONER => {
                    if let Some(summoner) = decode::<Summoner>(data) {
                        self.set_me(&client, summoner).await;
                    }
                }
                RANKED => {
                    if let Ok(summoner) = client.lcu.get::<Summoner>(SUMMONER).await {
                        self.set_me(&client, summoner).await;
                    }
                }
                CHAT_ME => self.on_chat_me(&client, decode(data)),
                loadout::CURRENT_PAGE => self.on_current_page(&client, decode(data)),
                _ => {}
            }
        }
        Ok(())
    }

    /// Tells the window of `client`: its player, then its phase, then the connection, so the phase
    /// of a connected client is the client's own and never the `None` from before it was read (the
    /// window's prompts wait for that, `prompts.ts`). Returns the phase read, if the client answered.
    async fn announce(&self, client: &Client, summoner: Summoner) -> Option<Phase> {
        self.set_me(client, summoner).await;
        self.load_game_data(client);
        let initial = match client.lcu.get::<String>(PHASE).await {
            Ok(phase) => {
                let phase = Phase::parse(&phase);
                self.on_phase(client, phase).await;
                Some(phase)
            }
            Err(_) => None,
        };
        info!(platform_id = %client.platform_id, "connected to the client");
        self.patch(Patch::Connection(Connection::Connected {
            port: client.credentials.port,
            platform_id: client.platform_id.clone(),
        }));
        // A day winer was connected, for the Star invitation's 用了一段时间.
        self.inner.onboarding.record_day(now_ms());
        initial
    }

    async fn set_me(&self, client: &Client, summoner: Summoner) {
        let ranked = client
            .lcu
            .get_optional::<RankedStats>(&format!("/lol-ranked/v1/ranked-stats/{}", summoner.puuid))
            .await
            .ok()
            .flatten();
        lock(&client.live).me = summoner.puuid.clone();
        self.scope_account(&summoner.puuid);
        self.remember_history_viewer(&summoner.puuid, &client.platform_id)
            .await;
        self.patch(Patch::Me(Some(Me {
            name: analysis::riot_id(&summoner),
            puuid: summoner.puuid,
            level: summoner.summoner_level,
            icon_id: summoner.profile_icon_id,
            ranked: ranked.as_ref().map(analysis::ranked).unwrap_or_default(),
        })));
    }

    /// Fetches the catalog in the background; a client still starting up may answer with empty
    /// lists, so those are retried a few times. Items count too: without them every line plays its
    /// champion's first role (`role::decide`).
    fn load_game_data(&self, client: &Client) {
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            for attempt in 1..=5 {
                let (data, documents) = catalog::load_documents(&client.lcu).await;
                let complete =
                    !data.champions.is_empty() && !data.queues.is_empty() && !data.items.is_empty();
                // Kept with the history cache, whole, for the games it keeps to be named and
                // scored with no client.
                if complete {
                    service.keep_catalog(&client, documents).await;
                }
                // The 我的方案 dialog goes by the spells it lists after this client has gone.
                service.keep_offered_spells(&data);
                *lock(&client.data) = Some(Arc::new(data));
                let _ = service.inner.events.send(Event::GameData);
                // Friends' modes are named from the catalog's queues.
                service.render_friends(&client);
                // History: so are the games form leaves out, which ratings shown before need.
                service.render(&client);
                if complete {
                    return;
                }
                sleep(Duration::from_secs(3 * attempt)).await;
            }
        });
    }

    async fn on_phase(&self, client: &Client, phase: Phase) {
        let previous = {
            let mut live = lock(&client.live);
            let previous = std::mem::replace(&mut live.phase, phase);
            if previous != phase && (previous == Phase::ReadyCheck || phase == Phase::ReadyCheck) {
                live.accept_generation = live.accept_generation.wrapping_add(1);
                live.accepting = false;
            }
            if phase != Phase::ChampSelect {
                live.joined_champ_select = false;
            }
            previous
        };
        if game_over(previous, phase) {
            self.forget_newest(client);
        }
        // Counted before the window hears of the phase, so what it reads then counts the game.
        self.follow_watched_game(client, phase);
        self.forget_marked(phase);
        self.patch(Patch::Phase(phase));
        // 赛后战报: the end screen starts the report of the game just ended, from the gameflow
        // session the branches below may clear, and once the phase is out: the shell shows a
        // report only on the end screen and after it. The next match, champ select or a game
        // stops it.
        self.follow_post_game(client, previous, phase);
        if profile::after_a_game(previous, phase) {
            self.open_presence_window(client);
        }
        self.loadout_phase(phase);
        if phase != Phase::ChampSelect {
            self.on_champ_select(client, None);
        }
        match phase {
            // The session may have started before the subscription did.
            Phase::ChampSelect => {
                if let Ok(Some(session)) = client
                    .lcu
                    .get_optional::<ChampSelectSession>(CHAMP_SELECT)
                    .await
                {
                    self.on_champ_select(client, Some(session));
                }
            }
            Phase::GameStart | Phase::InProgress | Phase::Reconnect => {
                if let Ok(session) = client.lcu.get_optional::<GameflowSession>(GAMEFLOW).await {
                    self.on_gameflow(client, session);
                }
            }
            Phase::EndOfGame => {
                self.play_again(client);
                self.claim_rewards_by_rule(client, true);
            }
            Phase::ReadyCheck => {
                lock(&client.live).forget_game();
                self.patch(Patch::Game(None));
                // The phase is the reliable trigger. The resource event can be missed when winer
                // connects or subscribes while the ready-check dialog is already opening.
                self.schedule_accept(client, "gameflow-phase");
            }
            Phase::None | Phase::Lobby | Phase::Matchmaking => {
                lock(&client.live).forget_game();
                self.patch(Patch::Game(None));
            }
            _ => {}
        }
        // The lobby shows only in some phases; it may also have formed before the subscription.
        if live::shows_lobby(phase) {
            if let Ok(lobby) = client.lcu.get_optional::<Lobby>(LOBBY).await {
                self.on_lobby(client, lobby);
            }
        } else {
            self.render_lobby(client);
        }
    }

    fn on_ready_check(&self, client: &Client, check: Option<ReadyCheck>) {
        match check.as_ref() {
            Some(check) if automation::should_accept(check) => {
                self.schedule_accept(client, "ready-check-resource");
            }
            // A response is final for this player. An `Invalid` state with no response can be a
            // transient resource event while the phase-driven delay is already running.
            Some(check) if check.player_response != "None" => Self::cancel_accept(client),
            None => Self::cancel_accept(client),
            Some(_) => {}
        }
    }

    /// Starts one delayed accept for this ReadyCheck. Both the gameflow phase and the resource event
    /// call this; `accepting` makes them one task, while `accept_generation` cancels stale tasks.
    fn schedule_accept(&self, client: &Client, trigger: &'static str) {
        let rule = self.settings().automation.accept;
        if !rule.enabled {
            return;
        }
        let generation = {
            let mut live = lock(&client.live);
            if live.accepting {
                return;
            }
            live.accepting = true;
            live.accept_generation
        };
        info!(trigger, delay_ms = rule.delay_ms, "auto-accept scheduled");

        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            sleep(Duration::from_millis(u64::from(rule.delay_ms))).await;
            if lock(&client.live).accept_generation != generation {
                return;
            }

            // Re-read rather than trust either trigger: the user may have answered meanwhile.
            let still = client
                .lcu
                .get_optional::<ReadyCheck>(READY_CHECK)
                .await
                .ok()
                .flatten();
            // What was found: the gameflow session names the queue being searched.
            let mode = client
                .lcu
                .get_optional::<GameflowSession>(GAMEFLOW)
                .await
                .ok()
                .flatten()
                .and_then(|session| gameflow_mode(&session.game_data.queue));
            let automation = service.settings().automation;
            let current = lock(&client.live).accept_generation == generation;
            if current && !automation.scopes.covers(Scoped::Accept, mode) {
                debug!(?mode, "match found in a mode auto-accept leaves alone");
            } else if current
                && automation.accept.enabled
                && still.as_ref().is_some_and(automation::should_accept)
            {
                match client
                    .lcu
                    .post("/lol-matchmaking/v1/ready-check/accept", &json!({}))
                    .await
                {
                    Ok(()) => {
                        info!(trigger, "accepted match automatically");
                        service.notice(NoticeKind::Accepted);
                    }
                    Err(error) => {
                        warn!(trigger, %error, "auto-accept failed");
                        service.notice(NoticeKind::Failed {
                            action: "accept".into(),
                            message: error.to_string(),
                        });
                    }
                }
            }
            let mut live = lock(&client.live);
            if live.accept_generation == generation {
                live.accepting = false;
            }
        });
    }

    fn cancel_accept(client: &Client) {
        let mut live = lock(&client.live);
        if live.accepting {
            live.accept_generation = live.accept_generation.wrapping_add(1);
            live.accepting = false;
        }
    }

    fn on_champ_select(&self, client: &Client, session: Option<ChampSelectSession>) {
        let Some(session) = session else {
            let ended = {
                let mut live = lock(&client.live);
                let ended = live
                    .champ_select
                    .take()
                    .map(|ended| (ended.queue_id, live.callout_sent));
                if ended.is_some() {
                    live.reset_champ_select();
                }
                ended
            };
            // At the server's busiest the records can come after champ select has ended, and the
            // automatic callout with them never goes: say so, since nothing else would.
            if let Some((queue_id, false)) = ended {
                let automation = self.settings().automation;
                if automation.callout.auto
                    && automation
                        .scopes
                        .covers(Scoped::Callout, queue_mode(client, queue_id))
                {
                    info!(queue_id, "champ select ended without the automatic callout");
                }
            }
            self.publish_champ_select(client, None, None);
            return;
        };
        let swapped = {
            let mut live = lock(&client.live);
            let previous = live.champ_select.as_ref().map(|previous| previous.game_id);
            if previous.is_some_and(|game_id| game_id != session.game_id) {
                live.reset_champ_select();
            }
            if previous != Some(session.game_id) {
                live.champ_select_opened = Some(Instant::now());
            }
            // Each session as it becomes the client's: a change of spells in it may be the
            // player's own, which the rule then leaves (`loadout`).
            self.loadout_session(&session, live.joined_champ_select);
            let swapped = live.observe_bench(&session);
            live.watched_game = Some(session.game_id);
            live.champ_select_team = Some(live::champ_select_team(&session));
            live.champ_select = Some(session.clone());
            swapped
        };
        if let Some(champion_id) = swapped {
            self.notice(NoticeKind::Swapped { champion_id });
        }
        let focus = queue_focus(lock(&client.data).as_deref(), session.queue_id, "");
        for puuid in live::champ_select_puuids(&session) {
            self.ensure_mastery(client, &puuid);
            self.ensure_player(client, puuid, focus.clone());
        }
        self.render(client);
        self.automate(client);
        self.trade_phrases(client, &session);
        self.loadout_champ_select(client, &session);
    }

    fn on_gameflow(&self, client: &Client, session: Option<GameflowSession>) {
        let mut live = lock(&client.live);
        if !(live.phase.in_game()
            || matches!(
                live.phase,
                Phase::WaitingForStats | Phase::PreEndOfGame | Phase::EndOfGame
            ))
        {
            return;
        }
        let session = session.filter(|session| {
            !session.game_data.team_one.is_empty() || !session.game_data.team_two.is_empty()
        });
        let seated = |session: &GameflowSession| {
            session.game_data.team_one.len() + session.game_data.team_two.len()
        };
        let listed = session.as_ref().map_or(0, seated);
        let session =
            session.map(|session| live::complete_game(session, live.champ_select_team.as_ref()));
        if live.gameflow == session {
            return;
        }
        if let Some(session) = session.as_ref() {
            let (data, added) = (&session.game_data, seated(session) - listed);
            if added > 0 {
                info!(
                    game_id = data.game_id,
                    listed,
                    added,
                    "teammates missing from the game's session, added from champ select"
                );
            } else if let Some(kept) = live
                .champ_select_team
                .as_ref()
                .filter(|kept| !kept.leads_to(data))
            {
                info!(
                    champ_select = kept.game_id(),
                    game_id = data.game_id,
                    "the champ select kept is not this game's"
                );
            }
        }
        live.gameflow = session.clone();
        // After the game its view keeps the records it has: read again now, all ten would compete
        // with the lobby and the next champ select for the server, which then needs them more.
        let playing = live.phase.in_game();
        drop(live);
        let focus = session.as_ref().and_then(|session| {
            let queue = &session.game_data.queue;
            queue_focus(lock(&client.data).as_deref(), queue.id, &queue.game_mode)
        });
        if playing {
            for puuid in session.iter().flat_map(live::game_puuids) {
                self.ensure_mastery(client, &puuid);
                self.ensure_player(client, puuid, focus.clone());
            }
        }
        self.render(client);
    }

    /// Rebuilds the champ select and game views from the last sessions and the stats known now,
    /// and sends the automatic callout once its lines are final.
    fn render(&self, client: &Client) {
        let (champ_select, gameflow, me, party, preferences, playing) = {
            let live = lock(&client.live);
            (
                live.champ_select.clone(),
                live.gameflow.clone(),
                live.me.clone(),
                live.party.clone(),
                live.preferences.clone(),
                live.phase.in_game(),
            )
        };
        let settings = self.settings();
        let (rule, language) = (&settings.automation.callout, settings.general.language);
        let ranking = callout::ranking(rule, &settings.general);
        // Each player's form is read within the kind of game being played.
        let stats = |focus: Option<analysis::Focus>| {
            move |puuid: &str| self.player_stats(puuid, focus.as_ref())
        };
        let mut mode = None;
        let view = champ_select.as_ref().map(|session| {
            let data = lock(&client.data).clone();
            // The catalog says what kind of game the queue is.
            let queue = queue_info(data.as_deref(), session.queue_id);
            mode = queue.map(QueueInfo::mode);
            let game_mode = queue.map_or("", |queue| queue.game_mode.as_str());
            let focus = queue_focus(data.as_deref(), session.queue_id, "");
            let mut view = live::champ_select_view(session, stats(focus), &ranking, game_mode);
            live::mark_party(&mut view.my_team, &party);
            self.mark_inferred_parties(&mut view.my_team, &party);
            self.attach_notes(view.my_team.iter_mut().chain(view.their_team.iter_mut()));
            let record = analysis::record_queue(
                session.queue_id,
                game_mode,
                queue_kind(data.as_deref(), session.queue_id),
                session.is_custom_game,
            );
            live::attach_picks(
                view.my_team.iter_mut().chain(view.their_team.iter_mut()),
                |puuid, champion| self.mastery_of(puuid, champion),
                record,
            );
            // The experimental WeGame source: the user's own team alone, the user first.
            self.careers(
                client,
                session.game_id,
                settings.experimental.wegame,
                true,
                view.my_team.iter_mut().collect(),
            );
            let filled = session.local_player().is_some_and(|me| {
                automation::autofilled(
                    preferences.as_ref(),
                    session.queue_id,
                    &me.assigned_position,
                )
            });
            for seat in view.my_team.iter_mut().filter(|seat| seat.is_self) {
                seat.autofilled = filled;
            }
            view.recommendations = self.recommendations(client, session, mode, &settings);
            view.loadout = self
                .loadout_view(client, session, mode, &settings)
                .map(Box::new);
            let champion = |id: i64| {
                data.as_ref()?
                    .champions
                    .iter()
                    .find(|champion| champion.id == id)
                    .map(|champion| champion.short_name.clone())
            };
            view.callout = callout::lines(&view, rule, language, champion);
            self.mark_champ_select(&mut view, &settings.marks);
            view
        });
        let auto = rule.auto && settings.automation.scopes.covers(Scoped::Callout, mode);
        let lines = view
            .as_ref()
            .filter(|view| auto && callout::ready(view))
            .map(|view| view.callout.clone())
            .filter(|lines| !lines.is_empty());
        if !self.publish_champ_select(client, champ_select.as_ref(), view) {
            return;
        }
        if let Some(lines) = lines {
            let mut live = lock(&client.live);
            if !std::mem::replace(&mut live.callout_sent, true) {
                let opened = live.champ_select_opened;
                drop(live);
                self.call_out(client, lines, rule, opened);
            }
        }
        if let Some(session) = gameflow {
            let queue = &session.game_data.queue;
            let focus = queue_focus(lock(&client.data).as_deref(), queue.id, &queue.game_mode);
            let mut view = live::game_view(&session, &me, stats(focus), &ranking);
            // Callout: the lines the shortcut types into the game's chat, both teams by champion.
            if let Some(view) = view.as_mut() {
                self.attach_notes(view.teams.iter_mut().flatten());
                let data = lock(&client.data).clone();
                let game_mode = queue_info(data.as_deref(), queue.id)
                    .map_or(queue.game_mode.as_str(), |queue| queue.game_mode.as_str());
                let record = analysis::record_queue(
                    queue.id,
                    game_mode,
                    queue_kind(data.as_deref(), queue.id),
                    session.game_data.is_custom_game,
                );
                live::attach_picks(
                    view.teams.iter_mut().flatten(),
                    |puuid, champion| self.mastery_of(puuid, champion),
                    record,
                );
                // The experimental WeGame source: all ten, the user's team first and the user
                // first; looked up while the game runs, as the records are.
                let mine = view
                    .teams
                    .iter()
                    .position(|team| team.iter().any(|seat| seat.is_self));
                let mut seats: Vec<(bool, &mut Seat)> = view
                    .teams
                    .iter_mut()
                    .enumerate()
                    .flat_map(|(index, team)| {
                        team.iter_mut().map(move |seat| (Some(index) != mine, seat))
                    })
                    .collect();
                seats.sort_by_key(|(theirs, _)| *theirs);
                self.careers(
                    client,
                    session.game_data.game_id,
                    settings.experimental.wegame,
                    playing,
                    seats.into_iter().map(|(_, seat)| seat).collect(),
                );
                let champion = |id: i64| {
                    data.as_ref()?
                        .champions
                        .iter()
                        .find(|champion| champion.id == id)
                        .map(|champion| champion.short_name.clone())
                };
                view.callout = callout::game_lines(view, rule, language, champion);
                // The team's own lines, by champion.
                view.ally_callout = callout::ally_lines(view, rule, language, champion);
                self.mark_game(view, &settings.marks, playing);
            }
            self.patch(Patch::Game(view));
        }
        // The lobby's members wait for the same stats.
        self.render_lobby(client);
    }

    /// A slow render must not publish over a newer session or a new connection. Read the
    /// *current* wishlist under the publication lock too: the user may have clicked or saved
    /// settings since the rest of this view was built.
    fn publish_champ_select(
        &self,
        client: &Client,
        rendered: Option<&ChampSelectSession>,
        mut view: Option<ChampSelectView>,
    ) -> bool {
        let _admission = lock(&self.inner.bench_rule_gate);
        let data = lock(&client.data).clone();
        let live = lock(&client.live);
        if live.disconnected || live.champ_select.as_ref() != rendered {
            return false;
        }
        if let Some(view) = &mut view {
            view.manual_bench_wish = live.bench_wish(
                &self.settings().automation,
                BenchTiming::WhenAvailable,
                data.as_deref(),
                tokio::time::Instant::now(),
            );
        }
        self.patch(Patch::ChampSelect(view));
        true
    }

    /// Called with the client's live lock: dismiss a visible hint without rerunning the whole
    /// render (which can start other work). No new session event is needed for this update.
    fn clear_manual_bench_wish(&self, game_id: i64) {
        let view = lock(&self.inner.state)
            .champ_select
            .as_ref()
            .filter(|view| view.game_id == game_id && view.manual_bench_wish.is_some())
            .cloned();
        if let Some(mut view) = view {
            view.manual_bench_wish = None;
            self.patch(Patch::ChampSelect(Some(view)));
        }
    }

    /// Sends the automatic callout of the champ select `opened` then, once `rule`'s delay since
    /// then has passed; not when that champ select ended or the callout was switched off
    /// meanwhile.
    fn call_out(
        &self,
        client: &Client,
        lines: Vec<String>,
        rule: &CalloutRule,
        opened: Option<Instant>,
    ) {
        let wait = callout_wait(rule, opened, Instant::now());
        let (audience, delivery) = (rule.audience, rule.delivery);
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            if !service.callout_still_due(&client, wait, opened).await {
                debug!("the callout's champ select ended, or the callout was switched off");
                return;
            }
            let mut chat = None;
            for _ in 0..CHAT_WAIT_ATTEMPTS {
                match champ_select_chat(&client.lcu).await {
                    Ok(Some(found)) => {
                        chat = Some(found);
                        break;
                    }
                    Ok(None) => sleep(Duration::from_secs(1)).await,
                    Err(error) => {
                        debug!(%error, "conversations unavailable");
                        sleep(Duration::from_secs(1)).await;
                    }
                }
            }
            let result = match &chat {
                Some(chat) => say(&client.lcu, chat, &lines, audience, delivery).await,
                None => Err(CoreError::Invalid("champ select chat never opened".into())),
            };
            match result {
                Ok(()) => service.notice(NoticeKind::CalledOut {
                    lines: lines.len() as u32,
                }),
                Err(error) => service.notice(NoticeKind::Failed {
                    action: "callout".into(),
                    message: error.to_string(),
                }),
            }
        });
    }

    /// Waits out what is left of the automatic callout's delay (`wait`), and whether it is still to
    /// go out then: the champ select `opened` still open, and the callout still on.
    async fn callout_still_due(
        &self,
        client: &Client,
        wait: Duration,
        opened: Option<Instant>,
    ) -> bool {
        if wait.is_zero() {
            return true;
        }
        sleep(wait).await;
        lock(&client.live).champ_select_opened == opened && self.settings().automation.callout.auto
    }

    /// A player's stats as known now, the form read within `focus` ([`analysis::recent_form`]).
    fn player_stats(&self, puuid: &str, focus: Option<&analysis::Focus>) -> PlayerStats {
        let record = match lock(&self.inner.players).get(puuid) {
            Some(PlayerEntry::Ready(record, _)) => record.clone(),
            Some(PlayerEntry::Failed(message, _)) => {
                return PlayerStats::Failed {
                    message: message.clone(),
                };
            }
            Some(PlayerEntry::Loading { .. }) | None => return PlayerStats::Loading,
        };
        PlayerStats::Ready(Box::new(self.summarize(&record, focus)))
    }

    /// Champions worth considering for the local player's pick on the Rift, while their own pick is
    /// not locked (`recommend`). The numbers for any candidate not asked for yet are fetched in the
    /// background, each answer drawing the view again; none of this acts in the client.
    fn recommendations(
        &self,
        client: &Client,
        session: &ChampSelectSession,
        mode: Option<Mode>,
        settings: &Settings,
    ) -> Vec<Recommendation> {
        let builds = &settings.builds;
        let Some(mode) = mode.filter(|mode| matches!(mode, Mode::Ranked | Mode::Normal)) else {
            return Vec::new();
        };
        let Some(me) = session.local_player() else {
            return Vec::new();
        };
        let Some(lane) = Position::parse(&me.assigned_position) else {
            return Vec::new();
        };
        let locked = session.all_actions().any(|action| {
            action.actor_cell_id == me.cell_id && action.kind == "pick" && action.completed
        });
        if !builds.enabled || !builds.recommend || locked {
            return Vec::new();
        }
        let key = recommend::RecommendKey {
            game_id: session.game_id,
            mode,
            lane,
            settings: builds.clone(),
        };
        let (puuid, pickable) = {
            let live = lock(&client.live);
            let pickable = match &live.available {
                Some((asked, Some(available))) if asked.game_id == session.game_id => {
                    available.pickable.clone()
                }
                _ => None,
            };
            (live.me.clone(), pickable)
        };
        let played = match lock(&self.inner.players).get(&puuid) {
            Some(PlayerEntry::Ready(record, _)) => {
                analysis::lane_champions(&record.games, &puuid, lane)
            }
            _ => Vec::new(),
        };
        let taken = automation::spoken_for(session, me.cell_id);
        let free = |champion: i64| {
            !taken.contains(&champion)
                && pickable
                    .as_ref()
                    .is_none_or(|pickable| pickable.contains(&champion))
        };
        let candidates = recommend::candidates(
            &settings.automation.pick.champions.candidates(Some(lane)),
            &played,
            free,
        );
        let enemies: Vec<i64> = session
            .their_team
            .iter()
            .map(|player| player.champion_id)
            .filter(|&id| id > 0)
            .collect();
        let (ask, answers) = {
            let mut live = lock(&client.live);
            let mut state = recommend::RecommendState::for_key(live.recommend.take(), key.clone());
            let ask = state.to_ask(&candidates);
            let answers = state.builds.clone();
            live.recommend = Some(state);
            (ask, answers)
        };
        if !ask.is_empty() {
            self.fetch_recommendations(client, key, ask);
        }
        recommend::suggest(&candidates, &answers, &enemies, &played)
    }

    /// The numbers for `champions` under `key`, one after another, each answer kept only while
    /// the suggestions are still asked under that key.
    fn fetch_recommendations(
        &self,
        client: &Client,
        key: recommend::RecommendKey,
        champions: Vec<i64>,
    ) {
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            for champion in champions {
                let found = service
                    .build_with(&key.settings, champion, key.mode, Some(key.lane))
                    .await;
                if let Err(error) = &found {
                    debug!(%error, champion, "no numbers for a pick suggestion");
                }
                let kept = recommend::answer(
                    &mut lock(&client.live).recommend,
                    &key,
                    champion,
                    found.ok(),
                );
                if !kept {
                    return;
                }
                service.render(&client);
            }
        });
    }

    /// Reads `puuid`'s champion mastery from the client, unless a copy kept serves, a read is out or
    /// one failed moments ago. Its arrival draws the views again. The client alone answers it, so it
    /// does not wait behind the records' slots.
    fn ensure_mastery(&self, client: &Client, puuid: &str) {
        let Ok(segment) = segment(puuid) else {
            return;
        };
        let path = format!("/lol-champion-mastery/v1/{segment}/champion-mastery");
        let now = Instant::now();
        // Read before the cache's lock, as the records' are: no lock is held while the live one is
        // taken.
        let shown = caches::players_shown(client);
        {
            let mut masteries = lock(&self.inner.masteries);
            if masteries.get(puuid).is_some_and(|entry| !entry.due(now)) {
                return;
            }
            masteries.insert(puuid.to_owned(), MasteryEntry::Loading);
            caches::trim_masteries(&mut masteries, &shown, now);
        }
        let me = lock(&client.live).me.clone();
        let (service, client, puuid) = (self.clone(), client.clone(), puuid.to_owned());
        self.spawn(async move {
            let read = tokio::time::timeout(
                MASTERY_TIMEOUT,
                client.lcu.get::<Vec<ChampionMastery>>(&path),
            )
            .await;
            let entry = match read {
                Ok(Ok(rows)) => {
                    MasteryEntry::Ready(Arc::new(analysis::masteries(rows)), Instant::now())
                }
                Ok(Err(error)) => {
                    debug!(%error, "champion mastery unavailable");
                    MasteryEntry::Failed(Instant::now())
                }
                Err(_) => {
                    debug!("champion mastery took too long");
                    MasteryEntry::Failed(Instant::now())
                }
            };
            let failed = matches!(entry, MasteryEntry::Failed(_));
            let current = service.same_account(&client, &me).is_ok();
            {
                let mut masteries = lock(&service.inner.masteries);
                // Let go of since (another account, the caches cleared): nothing to keep.
                if !matches!(masteries.get(&puuid), Some(MasteryEntry::Loading)) {
                    return;
                }
                if !current {
                    masteries.remove(&puuid);
                    return;
                }
                masteries.insert(puuid.clone(), entry);
            }
            service.render(&client);
            // A failure is asked for again while the player is still shown: in a game nothing
            // else would, as its session no longer changes once it is under way.
            if failed {
                sleep(FAILED_PLAYER_TTL).await;
                if service.same_account(&client, &me).is_ok()
                    && caches::players_shown(&client).contains(&puuid)
                {
                    service.ensure_mastery(&client, &puuid);
                }
            }
        });
    }

    /// `puuid`'s mastery of `champion_id` as known now: zero where the player has never earned a
    /// point with it, `None` while their mastery is not read or could not be.
    fn mastery_of(&self, puuid: &str, champion_id: i64) -> Option<Mastery> {
        match lock(&self.inner.masteries).get(puuid) {
            Some(MasteryEntry::Ready(champions, _)) => {
                Some(champions.get(&champion_id).copied().unwrap_or_default())
            }
            _ => None,
        }
    }

    /// The parties champ select does not show, read from the records loaded for the team.
    fn mark_inferred_parties(&self, seats: &mut [Seat], party: &[String]) {
        let groups = {
            let players = lock(&self.inner.players);
            let records = |puuid: &str| match players.get(puuid) {
                Some(PlayerEntry::Ready(record, _)) => Some(record.games.as_slice()),
                _ => None,
            };
            let puuids: Vec<Option<&str>> =
                seats.iter().map(|seat| seat.puuid.as_deref()).collect();
            analysis::infer_parties(&puuids, party, records)
        };
        live::mark_inferred(seats, &groups);
    }

    /// Fetches `puuid`'s record unless a fresh one holds what a form read within `focus` needs.
    fn ensure_player(&self, client: &Client, puuid: String, focus: Option<analysis::Focus>) {
        let me = lock(&client.live).me.clone();
        self.scope_account(&me);
        let shown = caches::players_shown(client);
        let kinds = catalog_kinds(client);
        let generation = self.inner.player_requests.fetch_add(1, Ordering::Relaxed);
        {
            let mut players = lock(&self.inner.players);
            if !begin_load(&mut players, &puuid, focus.as_ref(), &kinds, generation) {
                return;
            }
            caches::trim_players(&mut players, &shown, Instant::now());
        }
        let keeping = self.keeping(
            &me,
            &client.platform_id,
            &puuid,
            StoredKind::Met,
            self.shown_kept(client),
        );
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            let entry = {
                let _slot = service.inner.player_slots.acquire().await;
                let server = &service.inner.history_server;
                match load_record(&client, server, &puuid, &me, focus, keeping.as_ref()).await {
                    Ok(record) => PlayerEntry::loaded(Arc::new(record), Instant::now()),
                    Err(error) => {
                        debug!(%error, "player stats unavailable");
                        PlayerEntry::Failed(error.to_string(), Instant::now())
                    }
                }
            };
            let current = service.same_account(&client, &me).is_ok();
            let shown = caches::players_shown(&client);
            {
                let mut players = lock(&service.inner.players);
                // Fetched for an account that has signed out since: the next one asks again.
                if finish_load(&mut players, &puuid, generation, entry, current) {
                    caches::trim_players(&mut players, &shown, Instant::now());
                }
            }
            service.render(&client);
        });
    }

    fn automate(&self, client: &Client) {
        let mut rules = {
            let _admission = lock(&self.inner.bench_rule_gate);
            let rules = self.settings().automation;
            self.schedule_bench(client, &rules);
            rules
        };
        let queue_id = lock(&client.live)
            .champ_select
            .as_ref()
            .map(|session| session.queue_id);
        let mode = queue_id.and_then(|id| champ_select_mode(client, id));
        // A rule switched on still acts only in the kinds of game it is scoped to.
        let scopes = &rules.scopes;
        rules.pick.enabled &= scopes.covers(Scoped::Pick, mode);
        rules.ban.enabled &= scopes.covers(Scoped::Ban, mode);
        if !rules.pick.enabled && !rules.ban.enabled {
            return;
        }
        let mut live = lock(&client.live);
        let Some(session) = live.champ_select.clone() else {
            return;
        };
        let asked = ListsFor::of(&session);
        let available = match &live.available {
            Some((lists_for, Some(available))) if *lists_for == asked => available.clone(),
            Some((lists_for, None)) if *lists_for == asked => return,
            _ => {
                // Owned and bannable champions first: acting without them risks a refused pick.
                live.available = Some((asked.clone(), None));
                drop(live);
                self.fetch_availability(client, asked);
                return;
            }
        };
        if live.acting {
            return;
        }
        let filled = session.local_player().is_some_and(|me| {
            automation::autofilled(
                live.preferences.as_ref(),
                session.queue_id,
                &me.assigned_position,
            )
        });
        let Some(action) = automation::decide(&session, &rules, &available, filled) else {
            // Said once a turn: a ban turn that bans nothing is otherwise silent.
            if rules.ban.enabled
                && let Some(turn) = automation::ban_turn(&session)
                && live.idle_ban != Some(turn)
            {
                live.idle_ban = Some(turn);
                let position = session
                    .local_player()
                    .and_then(|me| Position::parse(&me.assigned_position));
                debug!(
                    action_id = turn,
                    candidates = ?rules.ban.champions.candidates(position),
                    bannable = ?automation::listed(available.bannable.as_ref()),
                    "nothing to ban on the ban turn"
                );
            }
            return;
        };
        let attempts = live
            .attempts
            .entry((action.action_id, action.step))
            .or_default();
        if *attempts >= 2 {
            return;
        }
        *attempts += 1;
        live.acting = true;
        drop(live);

        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            let result = execute(&client.lcu, action).await;
            {
                let mut live = lock(&client.live);
                live.acting = false;
                // Done for good: an event sent before the change landed must not repeat it.
                if matches!(result, Ok(true)) {
                    live.attempts
                        .insert((action.action_id, action.step), u8::MAX);
                }
            }
            let failed = |message: String| NoticeKind::Failed {
                action: if action.step == Step::Ban {
                    "ban"
                } else {
                    "pick"
                }
                .into(),
                message,
            };
            match result {
                Ok(false) => {
                    warn!(
                        ?action,
                        "the client accepted the request and left the action open"
                    );
                    service.notice(failed(
                        "the client accepted the request and left the action open".into(),
                    ));
                }
                Ok(true) => service.notice(match action.step {
                    Step::Declare => NoticeKind::Declared {
                        champion_id: action.champion_id,
                    },
                    Step::Hover => NoticeKind::Picked {
                        champion_id: action.champion_id,
                        locked: false,
                    },
                    Step::Lock => NoticeKind::Picked {
                        champion_id: action.champion_id,
                        locked: true,
                    },
                    Step::Ban => NoticeKind::Banned {
                        champion_id: action.champion_id,
                    },
                }),
                Err(error) => service.notice(failed(error.to_string())),
            }
        });
    }

    /// Takes a better wishlist champion off the ARAM bench: the best one there is now, a better one
    /// taking the place of the one being asked for, as each session comes. One task asks for it,
    /// as the bench watch says when (`bench`), until it lands, goes, or its requests are spent.
    fn schedule_bench(&self, client: &Client, rules: &Automation) {
        let data = lock(&client.data).clone();
        let pending = {
            let mut live = lock(&client.live);
            if live.bench_pending.is_some_and(|pending| pending.player) {
                return;
            }
            let now = tokio::time::Instant::now();
            let Some(champion) =
                live.bench_wish(rules, BenchTiming::Earliest, data.as_deref(), now)
            else {
                live.bench_pending = None;
                return;
            };
            if live
                .bench_pending
                .is_some_and(|pending| pending.champion == champion)
            {
                return;
            }
            if !matches!(live.bench.due(champion, now, false), bench::Due::At(_)) {
                return;
            }
            let session = live
                .champ_select
                .as_ref()
                .expect("a bench wish has a session");
            let held_before = session
                .local_player()
                .expect("a wish ranks above the hand")
                .champion_id;
            let pending = BenchPending {
                game_id: session.game_id,
                champion,
                held_before,
                generation: live.bench_generation.wrapping_add(1),
                player: false,
            };
            live.bench_generation = pending.generation;
            live.bench_pending = Some(pending);
            pending
        };
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move { service.swap_until_landed(client, pending).await });
    }

    /// Asks for `pending`'s champion as the bench watch says, until the session shows it in hand,
    /// it leaves the bench, its requests are spent, the phase ends, or another swap takes its
    /// place. An automatic swap that ends, landed or not, lets the next wish go at once.
    async fn swap_until_landed(&self, client: Client, pending: BenchPending) {
        enum Step {
            Wait(tokio::time::Instant),
            Ask(u32, tokio::time::Instant, Poll<Result<(), lcu::Error>>),
            Landed,
            Gone,
            Stop(&'static str),
            Replaced,
        }
        let champion = pending.champion;
        let mut last_read: Option<tokio::time::Instant> = None;
        let mut last_sent: Option<tokio::time::Instant> = None;
        let mut last_error: Option<String> = None;
        let path = format!("/lol-champ-select/v1/session/bench/swap/{champion}");
        let body = json!({});
        loop {
            // Constructing a future sends nothing. Check eligibility, charge the budget and
            // start the POST together. A settings save, disconnect or click can win before
            // this first poll, but it cannot take back a request already handed to the LCU.
            let mut request = std::pin::pin!(client.lcu.post(&path, &body));
            let step = std::future::poll_fn(|cx| {
                let _admission = (!pending.player).then(|| lock(&self.inner.bench_rule_gate));
                let mut live = lock(&client.live);
                let now = tokio::time::Instant::now();
                let step = if live.bench_pending != Some(pending)
                    || (live.bench_yielded && !pending.player)
                {
                    Step::Replaced
                } else {
                    let status = live
                        .champ_select
                        .as_ref()
                        .filter(|session| session.game_id == pending.game_id)
                        .map(|session| {
                            let held = session
                                .local_player()
                                .map_or(0, |player| player.champion_id);
                            let offered = (pending.player || (session.bench_enabled && held > 0))
                                && session
                                    .bench_champions
                                    .iter()
                                    .any(|bench| bench.champion_id == champion);
                            (held, offered)
                        });
                    match status {
                        Some((held, _))
                            if held == champion
                                && (pending.player
                                    || live.bench_sent_generation == Some(pending.generation)) =>
                        {
                            Step::Landed
                        }
                        Some((_, true)) => match live.bench.due(champion, now, pending.player) {
                            bench::Due::At(at) if at > now => Step::Wait(at),
                            bench::Due::At(_) => {
                                // Sleeping tasks don't need a settings copy on every poll. Read
                                // and check the current rule only when a request is actually due.
                                if !pending.player
                                    && live.bench_wish(
                                        &self.settings().automation,
                                        BenchTiming::Earliest,
                                        lock(&client.data).as_deref(),
                                        now,
                                    ) != Some(champion)
                                {
                                    return Poll::Ready(Step::Gone);
                                }
                                let n = live.bench.tried(champion, now, pending.player);
                                if !pending.player {
                                    live.bench_sent_generation = Some(pending.generation);
                                }
                                Step::Ask(n, now, request.as_mut().poll(cx))
                            }
                            bench::Due::Spent => Step::Stop("spent"),
                            bench::Due::Ended => Step::Stop("phase ending"),
                            bench::Due::Resting => Step::Stop("resting"),
                        },
                        _ => Step::Gone,
                    }
                };
                Poll::Ready(step)
            })
            .await;
            let now = tokio::time::Instant::now();
            let (n, sent, first) = match step {
                Step::Replaced => return,
                Step::Wait(at) => {
                    sleep(at.saturating_duration_since(now).min(BENCH_POLL)).await;
                    continue;
                }
                Step::Landed => {
                    self.bench_landed(&client, pending, now, false);
                    return;
                }
                Step::Gone | Step::Stop(_) => {
                    // The last request may have landed without a read since: read once before
                    // telling it failed.
                    if matches!(step, Step::Stop(_))
                        && last_sent.is_some_and(|sent| last_read.is_none_or(|read| read < sent))
                        && self.read_back_landed(&client, pending).await
                    {
                        self.bench_landed(&client, pending, tokio::time::Instant::now(), true);
                        return;
                    }
                    let ended = {
                        let mut live = lock(&client.live);
                        let current = live.bench_pending == Some(pending);
                        if current {
                            live.bench_pending = None;
                            if matches!(step, Step::Stop("spent")) {
                                live.bench.give_up(champion);
                            }
                        }
                        (current, live.bench.since_open(now))
                    };
                    let (current, t) = ended;
                    if !current {
                        return;
                    }
                    let how = match step {
                        Step::Stop(why) => why,
                        _ => "gone",
                    };
                    info!(
                        champion,
                        how,
                        t,
                        player = pending.player,
                        "bench: swap ended"
                    );
                    if matches!(step, Step::Stop("spent")) && !pending.player {
                        self.notice(NoticeKind::Failed {
                            action: "swap".into(),
                            message: last_error.clone().unwrap_or_else(|| {
                                "the client accepted the request and left the bench unchanged"
                                    .into()
                            }),
                        });
                    }
                    // The next wish goes at once, not with the next session.
                    if !pending.player {
                        self.automate(&client);
                    }
                    return;
                }
                Step::Ask(n, sent, first) => (n, sent, first),
            };
            let result = match first {
                Poll::Ready(result) => result,
                Poll::Pending => request.await,
            };
            last_sent = Some(sent);
            let rtt_ms = sent.elapsed().as_millis();
            let (t, since_seen) = {
                let live = lock(&client.live);
                (
                    live.bench.since_open(sent),
                    live.bench.since_seen(champion, sent),
                )
            };
            match &result {
                Ok(()) => info!(
                    champion,
                    n,
                    t,
                    since_seen,
                    rtt_ms,
                    player = pending.player,
                    "bench: try ok"
                ),
                Err(error) => {
                    info!(champion, n, t, since_seen, rtt_ms, %error, "bench: try refused");
                    last_error = Some(error.to_string());
                }
            }
            // The event stream says when it lands; a read now and then, in case it is slow.
            if result.is_ok() && last_read.is_none_or(|read| read.elapsed() >= BENCH_READBACK) {
                last_read = Some(tokio::time::Instant::now());
                if self.read_back_landed(&client, pending).await {
                    self.bench_landed(&client, pending, tokio::time::Instant::now(), true);
                    return;
                }
            }
        }
    }

    /// Reads the session from the client: whether `pending`'s champion is in hand.
    async fn read_back_landed(&self, client: &Client, pending: BenchPending) -> bool {
        let mut read = std::pin::pin!(client.lcu.get_optional::<ChampSelectSession>(CHAMP_SELECT));
        // A settings change may cancel further reads as well as POSTs, but it cannot invalidate
        // an already dispatched GET's authoritative answer solely by retiring its task.
        let first = std::future::poll_fn(|cx| {
            let _admission = (!pending.player).then(|| lock(&self.inner.bench_rule_gate));
            let live = lock(&client.live);
            Poll::Ready((live.bench_pending == Some(pending)).then(|| read.as_mut().poll(cx)))
        })
        .await;
        let result = match first {
            None => return false,
            Some(Poll::Ready(result)) => result,
            Some(Poll::Pending) => read.await,
        };
        matches!(
            result,
            Ok(Some(session)) if session.game_id == pending.game_id
                && session
                    .local_player()
                    .is_some_and(|player| player.champion_id == pending.champion)
        )
    }

    /// `pending`'s champion is in hand: the player's own hold starts. Found by reading the session
    /// back (`read_back`) before the event stream showed it, a session sent before it landed may
    /// still come and is not taken for the player's choice.
    fn bench_landed(
        &self,
        client: &Client,
        pending: BenchPending,
        now: tokio::time::Instant,
        read_back: bool,
    ) {
        let (t, current) = {
            let mut live = lock(&client.live);
            let current = live.bench_pending == Some(pending);
            let shown = live
                .champ_select
                .as_ref()
                .filter(|session| session.game_id == pending.game_id)
                .and_then(ChampSelectSession::local_player)
                .map(|player| player.champion_id);
            // A GET already on the wire as its rule was changed: accept its confirmation only
            // for the last actual send, with the same hand, game and connection, and only once.
            // An unsent/newer task, if any, keeps its slot and rechecks the confirmed hand.
            let retired_read = read_back
                && !pending.player
                && !live.disconnected
                && !live.bench_yielded
                && live.bench_sent_generation == Some(pending.generation)
                && shown == Some(pending.held_before)
                && live.automatic_bench != Some(pending.champion);
            if !current && !retired_read {
                return;
            }
            if current {
                live.bench_pending = None;
            }
            live.bench.landed(now);
            if !pending.player {
                live.automatic_bench = Some(pending.champion);
            }
            if read_back && shown != Some(pending.champion) {
                // The session kept still shows it on the bench: not asked for again from it (the
                // watch lets it go as the bench shows it gone).
                live.bench.give_up(pending.champion);
                if !pending.player {
                    live.bench_landed = Some(BenchLanded {
                        champion: pending.champion,
                        held_before: live.bench_held.unwrap_or(pending.held_before),
                        at: now,
                    });
                    self.clear_manual_bench_wish(pending.game_id);
                }
            }
            (live.bench.since_open(now), current)
        };
        info!(
            champion = pending.champion,
            t,
            player = pending.player,
            read_back,
            "bench: swap landed"
        );
        if !pending.player {
            self.notice(NoticeKind::Swapped {
                champion_id: pending.champion,
            });
            // A better wish already on the bench goes now, as the player's hold allows.
            if current {
                self.automate(client);
            }
        }
    }

    fn fetch_availability(&self, client: &Client, asked: ListsFor) {
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            let ids = |path: &'static str| {
                let lcu = client.lcu.clone();
                async move {
                    lcu.get::<Vec<i64>>(path)
                        .await
                        .ok()
                        .map(|ids| ids.into_iter().collect::<HashSet<i64>>())
                }
            };
            let (pickable, bannable) = tokio::join!(
                ids("/lol-champ-select/v1/pickable-champion-ids"),
                ids("/lol-champ-select/v1/bannable-champion-ids")
            );
            // The real champions each list names: `None` where the client did not answer, 0 for a
            // placeholder such as `[-1]`.
            debug!(
                game_id = asked.game_id,
                phase = %asked.phase,
                pickable = ?automation::listed(pickable.as_ref()),
                bannable = ?automation::listed(bannable.as_ref()),
                "champion lists"
            );
            lock(&client.live).keep_lists(&asked, Availability { pickable, bannable });
            service.automate(&client);
        });
    }

    fn play_again(&self, client: &Client) {
        if !self.wants_play_again(client) {
            return;
        }
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            // Give the post-game screen a moment; the user may be reading it.
            sleep(AFTER_GAME_WAIT).await;
            // Asked again: meanwhile the user may have left, or narrowed the rule.
            if !service.wants_play_again(&client) {
                return;
            }
            match client
                .lcu
                .post("/lol-lobby/v2/play-again", &json!({}))
                .await
            {
                Ok(()) => service.notice(NoticeKind::PlayedAgain),
                Err(error) if service.closed_meanwhile(&client).await => {
                    info!(%error, "not back to the lobby: the client closed");
                }
                Err(error) => service.notice(NoticeKind::Failed {
                    action: "playAgain".into(),
                    message: error.to_string(),
                }),
            }
        });
    }
}

impl Service {
    /// Whether to go back to the lobby now: still on the post-game screen, the rule on as the
    /// settings say at this moment, and the game one of the kinds it is scoped to.
    fn wants_play_again(&self, client: &Client) -> bool {
        let live = lock(&client.live);
        let mode = live
            .gameflow
            .as_ref()
            .and_then(|session| gameflow_mode(&session.game_data.queue));
        live.phase == Phase::EndOfGame && self.settings().automation.plays_again(mode)
    }
}

// ---- Profile: background, challenges, the presence winer keeps, game-settings backups --------

const PROFILE: &str = "/lol-summoner/v1/current-summoner/summoner-profile";
const CHALLENGES: &str = "/lol-challenges/v1/challenges/local-player";
const CHALLENGE_SUMMARY: &str = "/lol-challenges/v1/summary-player-data/local-player";
const TITLES: &str = "/lol-challenges/v2/titles/local-player";
/// The tokens, the title and the banner (`bannerAccent`) the profile shows.
const PREFERENCES: &str = "/lol-challenges/v1/update-player-preferences";
/// Every banner there is, owned or not.
const BANNERS: &str = "/lol-regalia/v3/inventory/REGALIA_BANNER";
/// How the banner is drawn: plain, or in the tier of last season's rank.
const REGALIA: &str = "/lol-regalia/v2/current-summoner/regalia";
const ICON: &str = "/lol-summoner/v1/current-summoner/icon";
/// The account's inventory signed by the server, one token per kind of item. The route is spelt
/// `signedInventory`: `signed-inventory` answered 404 `Invalid URI format` (2026-11-01).
const SIGNED_INVENTORY: &str = "/lol-inventory/v1/signedInventory";
/// A change to the profile is the server's to accept: winer reads it back this many times, this
/// far apart, before taking the answer as final.
const READ_BACK_ATTEMPTS: u32 = 4;
const READ_BACK_GAP: Duration = Duration::from_millis(400);
/// The client sends a burst of presence changes when it resets one; a correction waits it out.
const PRESENCE_SETTLE: Duration = Duration::from_millis(1500);

impl Service {
    /// Every skin of every champion, owned or not, for the background picker.
    pub async fn skins(&self) -> Result<Vec<SkinChoice>, CoreError> {
        let lcu = self.client()?.lcu;
        let summoner: Summoner = lcu.get(SUMMONER).await?;
        let listed = lcu
            .get(&format!(
                "/lol-champions/v1/inventories/{}/skins-minimal",
                summoner.summoner_id
            ))
            .await?;
        Ok(profile::skins(listed))
    }

    /// The skin behind the profile; `None` while the player has chosen none.
    pub async fn profile_background(&self) -> Result<Option<i64>, CoreError> {
        let profile: SummonerProfile = self.client()?.lcu.get(PROFILE).await?;
        Ok(profile.background())
    }

    /// Sets the profile background and returns what the client reports afterwards, which is still
    /// the old one when the server refused the skin (one the player does not own, say).
    pub async fn set_profile_background(&self, skin_id: i64) -> Result<Option<i64>, CoreError> {
        if skin_id <= 0 {
            return Err(CoreError::Invalid(format!("{skin_id} is not a skin")));
        }
        let lcu = self.client()?.lcu;
        lcu.post(PROFILE, &profile::background_request(skin_id))
            .await?;
        let mut shown = None;
        for attempt in 0..READ_BACK_ATTEMPTS {
            if attempt > 0 {
                sleep(READ_BACK_GAP).await;
            }
            shown = lcu.get::<SummonerProfile>(PROFILE).await?.background();
            if shown == Some(skin_id) {
                break;
            }
        }
        Ok(shown)
    }

    /// The tokens, title and banner the profile shows, and every one it could.
    pub async fn challenge_profile(&self) -> Result<ChallengeProfile, CoreError> {
        let lcu = self.client()?.lcu;
        let choices = challenge_choices(&lcu).await?;
        let (summary, regalia) = tokio::join!(
            lcu.get::<ChallengeSummary>(CHALLENGE_SUMMARY),
            regalia(&lcu)
        );
        Ok(choices.profile(&summary?, &regalia))
    }

    /// Puts icon `icon` on the profile; the change says what the client shows afterwards.
    pub async fn set_icon(&self, icon: i64) -> Result<IconChange, CoreError> {
        if icon < 0 {
            return Err(CoreError::Invalid(format!("{icon} is not an icon")));
        }
        let lcu = self.client()?.lcu;
        let previous = lcu.get::<Summoner>(SUMMONER).await?.profile_icon_id;
        let current = put_icon(&lcu, icon).await?;
        Ok(IconChange { previous, current })
    }

    /// The icon new accounts start with ([`profile::DEFAULT_ICON`]).
    pub async fn use_default_icon(&self) -> Result<IconChange, CoreError> {
        self.set_icon(profile::DEFAULT_ICON).await
    }

    /// Puts `crest` around the profile icon, the banner as it is; the change says what the
    /// client reads back.
    pub async fn set_crest(&self, crest: Crest) -> Result<CrestChange, CoreError> {
        profile::check_crest(&crest).map_err(CoreError::Invalid)?;
        let lcu = self.client()?.lcu;
        let regalia: Regalia = lcu.get(REGALIA).await?;
        let previous = profile::crest_of(&regalia);
        let answer: Regalia = lcu
            .call(
                Method::PUT,
                REGALIA,
                &profile::crest_request(&regalia, &crest),
            )
            .await?;
        Ok(CrestChange {
            previous,
            current: profile::crest_of(&answer),
        })
    }

    /// The plainest border the client draws ([`profile::PLAIN_CREST`]): it takes no request for
    /// none.
    pub async fn use_plain_crest(&self) -> Result<CrestChange, CoreError> {
        self.set_crest(profile::plain_crest()).await
    }

    /// Shows `tokens` in the profile's slots, left to right, `title` when given and `banner` when
    /// given (empty for the default), then returns what the client reports, which is the request
    /// only where the server took it. The banner goes out as the client's own customizer sends it:
    /// in the preferences, and in the regalia where it changes how the banner is drawn.
    pub async fn set_challenge_profile(
        &self,
        tokens: Vec<i64>,
        title: Option<i64>,
        banner: Option<String>,
    ) -> Result<ChallengeProfile, CoreError> {
        profile::check_tokens(&tokens).map_err(CoreError::Invalid)?;
        if title.is_some_and(|id| id <= 0) {
            return Err(CoreError::Invalid("not a title".into()));
        }
        if let Some(banner) = &banner {
            profile::check_banner(banner).map_err(CoreError::Invalid)?;
        }
        let lcu = self.client()?.lcu;
        lcu.post(
            PREFERENCES,
            &profile::preferences_request(&tokens, title, banner.as_deref()),
        )
        .await?;
        if let Some(banner) = &banner
            && let Some(body) = profile::regalia_request(&regalia(&lcu).await, banner)
        {
            lcu.put(REGALIA, &body).await?;
        }
        let choices = challenge_choices(&lcu).await?;
        let mut shown = None;
        for attempt in 0..READ_BACK_ATTEMPTS {
            if attempt > 0 {
                sleep(READ_BACK_GAP).await;
            }
            let (summary, regalia) = tokio::join!(
                lcu.get::<ChallengeSummary>(CHALLENGE_SUMMARY),
                regalia(&lcu)
            );
            let profile = choices.profile(&summary?, &regalia);
            let done = profile::shows(&profile, &tokens, title, banner.as_deref());
            shown = Some(profile);
            if done {
                break;
            }
        }
        Ok(shown.expect("read at least once"))
    }

    /// Acts on a change to what winer keeps in the chat presence. A disguise switched off comes
    /// off at once, anything still on is checked again, and the client's refusals are counted
    /// afresh.
    fn on_profile_settings(
        &self,
        client: &Client,
        before: &ProfileSettings,
        after: &ProfileSettings,
    ) {
        if before == after {
            return;
        }
        lock(&client.live).presence.reset();
        let (was, now) = (&before.rank_disguise, &after.rank_disguise);
        if was.enabled && !now.enabled {
            let (service, client, was) = (self.clone(), client.clone(), was.clone());
            self.spawn(async move {
                if let Err(error) = service.undisguise(&client, &was).await {
                    service.notice(NoticeKind::Failed {
                        action: "rankDisguise".into(),
                        message: error.to_string(),
                    });
                }
            });
        } else if now.enabled || after.presence.remember {
            // A changed rule is tried afresh, also after winer gave up on the old one.
            self.keep_presence(client);
        }
    }

    /// Takes the disguise `was` off the presence: the client's own rank back where winer saw it,
    /// the keys taken out where it never did. A client that merges `lol` keeps a key taken out,
    /// so where the disguise is still there afterwards the keys are emptied instead.
    async fn undisguise(
        &self,
        client: &Client,
        was: &settings::RankDisguise,
    ) -> Result<(), CoreError> {
        let me: ChatMe = client.lcu.get(CHAT_ME).await?;
        let (ours, real) = {
            let live = lock(&client.live);
            (live.presence.ours(was), live.presence.real().cloned())
        };
        let Some(body) = profile::undisguise(&me.lol, &ours, real.as_ref()) else {
            return Ok(());
        };
        client.lcu.put(CHAT_ME, &body).await?;
        let after: ChatMe = client.lcu.get(CHAT_ME).await?;
        if profile::undisguise(&after.lol, &ours, None).is_some() {
            debug!("the client kept the disguised rank keys; emptying them");
            client
                .lcu
                .put(CHAT_ME, &profile::blank_rank(&after.lol))
                .await?;
        }
        Ok(())
    }

    /// The client starts up and comes out of a game with its own status: for a while, put the
    /// remembered one back, and the disguise whenever it is missing.
    fn open_presence_window(&self, client: &Client) {
        lock(&client.live).presence.open_window(Instant::now());
        let profile = self.settings().profile;
        if profile.presence.remember || profile.rank_disguise.enabled {
            self.keep_presence(client);
        }
    }

    /// The chat presence changed: learns the client's own rank from it, and corrects it if the
    /// client reset what winer keeps there.
    fn on_chat_me(&self, client: &Client, me: Option<ChatMe>) {
        let Some(me) = me else {
            return;
        };
        let settings = self.settings().profile;
        let disguise = settings
            .rank_disguise
            .enabled
            .then_some(&settings.rank_disguise);
        let needed = {
            let mut live = lock(&client.live);
            let phase = live.phase;
            live.presence.observe(&me.lol, disguise);
            live.presence
                .plan(&me, &settings, phase, Instant::now())
                .is_some()
        };
        if needed {
            self.keep_presence(client);
        }
    }

    /// Corrects the presence once the client has settled, from a fresh reading, one correction
    /// at a time.
    fn keep_presence(&self, client: &Client) {
        if std::mem::replace(&mut lock(&client.live).presence.scheduled, true) {
            return;
        }
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            sleep(PRESENCE_SETTLE).await;
            lock(&client.live).presence.scheduled = false;
            if let Err(error) = service.correct_presence(&client).await {
                debug!(%error, "chat presence not corrected");
            }
        });
    }

    async fn correct_presence(&self, client: &Client) -> Result<(), CoreError> {
        let me: ChatMe = client.lcu.get(CHAT_ME).await?;
        let settings = self.settings().profile;
        let disguise = settings
            .rank_disguise
            .enabled
            .then_some(&settings.rank_disguise);
        let outcome: Option<(Admit, Fix)> = {
            let mut live = lock(&client.live);
            let phase = live.phase;
            let keeper = &mut live.presence;
            keeper.observe(&me.lol, disguise);
            keeper
                .plan(&me, &settings, phase, Instant::now())
                .map(|fix| {
                    let admit = keeper.admit(Instant::now());
                    if admit == Admit::Send {
                        keeper.sent(&fix);
                    }
                    (admit, fix)
                })
        };
        match outcome {
            Some((Admit::Send, fix)) => {
                client.lcu.put(CHAT_ME, &fix.body).await?;
                if let Some(availability) = fix.availability {
                    self.notice(NoticeKind::PresenceRestored { availability });
                }
            }
            Some((Admit::GiveUp, _)) => {
                warn!("the client keeps undoing the chat presence winer keeps; stopped");
                self.notice(NoticeKind::PresenceRefused);
            }
            Some((Admit::Stopped, _)) | None => {}
        }
        Ok(())
    }

    /// Names the folder snapshots of the game's settings are kept in. Once; later calls are ignored.
    pub fn set_backup_dir(&self, dir: impl Into<PathBuf>) {
        let _ = self.inner.backups.set(dir.into());
    }

    fn backup_dir(&self) -> Result<&Path, CoreError> {
        self.inner
            .backups
            .get()
            .map(PathBuf::as_path)
            .ok_or_else(|| CoreError::Invalid("there is no folder for settings backups".into()))
    }

    /// The snapshots kept, the newest first. Reads files: call it off the async runtime.
    pub fn game_settings_backups(&self) -> Result<Vec<BackupInfo>, CoreError> {
        list_backups(self.backup_dir()?)
    }

    /// How the game draws itself, from its settings as the client keeps them; `None` when they do
    /// not say, as before the client has loaded them. The shell's match details panel cannot show
    /// above a game in full screen.
    pub async fn game_window_mode(&self) -> Result<Option<backup::WindowMode>, CoreError> {
        let lcu = self.client()?.lcu;
        let settings = lcu.get::<serde_json::Value>(backup::GAME_SETTINGS).await?;
        Ok(backup::WindowMode::of(&settings))
    }

    /// Reads both halves of the game's settings into a new snapshot; the oldest beyond
    /// [`backup::KEEP`] go.
    pub async fn back_up_game_settings(&self) -> Result<BackupInfo, CoreError> {
        let dir = self.backup_dir()?.to_owned();
        let lcu = self.client()?.lcu;
        game_settings_ready(&lcu).await?;
        let (general, hotkeys) = tokio::join!(
            lcu.get::<serde_json::Value>(backup::GAME_SETTINGS),
            lcu.get::<serde_json::Value>(backup::INPUT_SETTINGS),
        );
        let (general, hotkeys) = (general?, hotkeys?);
        let read =
            |document: &serde_json::Value| document.as_object().is_some_and(|map| !map.is_empty());
        if !read(&general) || !read(&hotkeys) {
            return Err(CoreError::Invalid(
                "the client has not loaded the game's settings yet".into(),
            ));
        }
        let file = BackupFile::new(now_ms(), general, hotkeys);
        off_runtime(move || store_backup(&dir, now_ms(), &file)).await
    }

    /// Puts `channels` of snapshot `id` back and has the client write them to the game's files.
    /// Only outside a game, from the lobby or the home screen: the game reads its settings as it
    /// starts, and its own settings screen would write over these.
    pub async fn restore_game_settings(
        &self,
        id: i64,
        channels: Vec<BackupChannel>,
    ) -> Result<(), CoreError> {
        let path = self.backup_dir()?.join(backup::file_name(id));
        let lcu = self.client()?.lcu;
        let phase: String = lcu.get(PHASE).await?;
        if !matches!(Phase::parse(&phase), Phase::None | Phase::Lobby) {
            return Err(CoreError::Busy(
                "game settings are restored only outside a game: from the lobby or the home screen"
                    .into(),
            ));
        }
        let text = off_runtime(move || match fs::read_to_string(&path) {
            Ok(text) => Ok(text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Err(CoreError::Invalid(format!("there is no backup {id}")))
            }
            Err(error) => Err(error.into()),
        })
        .await?;
        let file = backup::parse(&text).map_err(CoreError::Invalid)?;
        game_settings_ready(&lcu).await?;
        for (path, document) in file.patches(&channels).map_err(CoreError::Invalid)? {
            lcu.patch(path, document).await?;
        }
        lcu.post(backup::SAVE, &json!({})).await?;
        Ok(())
    }

    /// Removes snapshot `id`; one already gone is no error. Writes files: call it off the runtime.
    pub fn delete_game_settings_backup(&self, id: i64) -> Result<(), CoreError> {
        let path = self.backup_dir()?.join(backup::file_name(id));
        match fs::remove_file(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        }
    }

    /// Keeps a snapshot brought in from a file as the newest one. Writes files: call it off the
    /// runtime.
    pub fn import_game_settings_backup(&self, text: &str) -> Result<BackupInfo, CoreError> {
        let dir = self.backup_dir()?;
        let file = backup::parse(text).map_err(CoreError::Invalid)?;
        store_backup(dir, now_ms(), &file)
    }

    /// The file snapshot `id` is kept in, for the shell to show in the file manager.
    pub fn game_settings_backup_path(&self, id: i64) -> Result<PathBuf, CoreError> {
        let path = self.backup_dir()?.join(backup::file_name(id));
        if path.is_file() {
            Ok(path)
        } else {
            Err(CoreError::Invalid(format!("there is no backup {id}")))
        }
    }
}

fn presence_of(me: ChatMe) -> Presence {
    Presence {
        availability: me.availability,
        status_message: me.status_message,
    }
}

/// Puts up or takes down the mobile state's message on `me`, the presence just read, as
/// `profile::mobile_message_for` says under `on`; returns the presence the client reports.
async fn follow_mobile_message(lcu: &Lcu, me: ChatMe, on: bool) -> Result<Presence, CoreError> {
    let Some(message) = profile::mobile_message_for(&me.availability, &me.status_message, on)
    else {
        return Ok(presence_of(me));
    };
    lcu.put(CHAT_ME, &json!({ "statusMessage": message }))
        .await?;
    Ok(presence_of(lcu.get(CHAT_ME).await?))
}

/// What the profile can show of challenges: the challenges with their levels, the titles and the
/// banners. Titles and banners are left out where the client does not list them.
async fn challenge_choices(lcu: &Lcu) -> Result<ChallengeChoices, CoreError> {
    let (challenges, titles, banners) = tokio::join!(
        lcu.get::<HashMap<String, ClientChallenge>>(CHALLENGES),
        lcu.get::<Vec<ClientTitle>>(TITLES),
        lcu.get::<HashMap<String, ClientBanner>>(BANNERS),
    );
    let titles = titles.unwrap_or_else(|error| {
        debug!(%error, "titles unavailable");
        Vec::new()
    });
    let banners = banners.unwrap_or_else(|error| {
        debug!(%error, "banners unavailable");
        HashMap::new()
    });
    Ok(ChallengeChoices {
        challenges: challenges?,
        titles,
        banners,
    })
}

struct ChallengeChoices {
    challenges: HashMap<String, ClientChallenge>,
    titles: Vec<ClientTitle>,
    banners: HashMap<String, ClientBanner>,
}

impl ChallengeChoices {
    fn profile(&self, summary: &ChallengeSummary, regalia: &Regalia) -> ChallengeProfile {
        profile::challenge_profile(
            &self.challenges,
            summary,
            &self.titles,
            &self.banners,
            regalia,
        )
    }
}

/// `PUT …/icon` with the icon alone (`profileIconId`), the icon the answer shows. The request's
/// type also names `inventoryToken`: where the client refuses the icon alone, the same request
/// goes once more with the account's signed icon inventory. The token is never logged.
async fn put_icon(lcu: &Lcu, icon: i64) -> Result<i64, CoreError> {
    let alone = lcu
        .call::<_, Summoner>(Method::PUT, ICON, &json!({ "profileIconId": icon }))
        .await;
    let refused = match alone {
        Ok(summoner) => return Ok(summoner.profile_icon_id),
        Err(error)
            if error
                .status()
                .is_some_and(|status| (400..500).contains(&status)) =>
        {
            error
        }
        Err(error) => return Err(error.into()),
    };
    debug!(%refused, "the icon alone was refused; again with the signed inventory");
    let path = format!(
        "{SIGNED_INVENTORY}?inventoryTypes={}",
        query_value(r#"["SUMMONER_ICON"]"#)
    );
    let signed: HashMap<String, String> = lcu.get(&path).await?;
    let Some(token) = signed.get("SUMMONER_ICON") else {
        return Err(refused.into());
    };
    let summoner: Summoner = lcu
        .call(
            Method::PUT,
            ICON,
            &json!({ "profileIconId": icon, "inventoryToken": token }),
        )
        .await?;
    Ok(summoner.profile_icon_id)
}

/// The regalia, or nothing known of it where the client does not say: the banner is then read
/// from the challenge summary alone.
async fn regalia(lcu: &Lcu) -> Regalia {
    lcu.get(REGALIA).await.unwrap_or_else(|error| {
        debug!(%error, "regalia unavailable");
        Regalia::default()
    })
}

/// Refuses while the client has not read the game's settings yet, as it may not have just after it
/// started. A client without the endpoint is taken as ready. Not `Busy`: the window words that one
/// as "not during a game".
async fn game_settings_ready(lcu: &Lcu) -> Result<(), CoreError> {
    match lcu.get::<bool>(backup::READY).await {
        Ok(false) => Err(CoreError::Invalid(
            "the client has not loaded the game's settings yet; try again in a moment".into(),
        )),
        Ok(true) => Ok(()),
        Err(error) => {
            debug!(%error, "no game-settings readiness; going ahead");
            Ok(())
        }
    }
}

/// File work, on the blocking pool.
async fn off_runtime<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, CoreError> + Send + 'static,
) -> Result<T, CoreError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| CoreError::Io(io::Error::other(error)))?
}

/// The snapshots in `dir`, by file name alone.
fn backup_ids(dir: &Path) -> Result<Vec<i64>, CoreError> {
    match fs::read_dir(dir) {
        Ok(entries) => Ok(entries
            .flatten()
            .filter_map(|entry| entry.file_name().to_str().and_then(backup::id_of))
            .collect()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

/// The snapshots in `dir`, the newest first. A file that is not one is passed over.
fn list_backups(dir: &Path) -> Result<Vec<BackupInfo>, CoreError> {
    let mut found = Vec::new();
    for id in backup_ids(dir)? {
        let path = dir.join(backup::file_name(id));
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        match backup::parse(&text) {
            Ok(file) => found.push(file.info(id, text.len() as u64)),
            Err(error) => debug!(%error, path = %path.display(), "not a settings backup"),
        }
    }
    found.sort_by_key(|info| std::cmp::Reverse(info.id));
    Ok(found)
}

/// Writes `file` as the newest snapshot in `dir` and removes the oldest beyond [`backup::KEEP`].
fn store_backup(dir: &Path, now: i64, file: &BackupFile) -> Result<BackupInfo, CoreError> {
    let mut ids = backup_ids(dir)?;
    let id = backup::fresh_id(now, &ids);
    let text = serde_json::to_string_pretty(file).expect("a backup serializes");
    settings::write_atomic(&dir.join(backup::file_name(id)), text.as_bytes())?;
    ids.push(id);
    for old in backup::surplus(ids) {
        if let Err(error) = fs::remove_file(dir.join(backup::file_name(old)))
            && error.kind() != io::ErrorKind::NotFound
        {
            warn!(%error, old, "an old settings backup was not removed");
        }
    }
    Ok(file.info(id, text.len() as u64))
}

// ---- Social: friends' games, the lobby, history asked for from the client ----

impl Service {
    /// The client's phase now, without copying the whole snapshot (the shell's hotkey asks it).
    pub fn phase(&self) -> Phase {
        lock(&self.inner.state).phase
    }

    /// Asks the shell to bring the window up on `puuid`'s history, for a click in the client.
    pub fn open_history(&self, puuid: &str) -> Result<(), CoreError> {
        segment(puuid)?;
        let _ = self.inner.events.send(Event::OpenHistory {
            puuid: puuid.to_owned(),
        });
        Ok(())
    }

    /// Whether `client` is still the connected one: background loops end with their connection.
    fn is_current(&self, client: &Client) -> bool {
        self.client()
            .is_ok_and(|current| Arc::ptr_eq(&current.live, &client.live))
    }

    /// Reads the friends list now and again every [`FRIENDS_REFRESH`] while `client` stays
    /// connected, every [`FRIENDS_RETRY`] until a read has succeeded; events keep it current in
    /// between.
    fn follow_friends(&self, client: &Client) {
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            loop {
                match client.lcu.get::<Vec<Friend>>(FRIENDS).await {
                    Ok(list) => {
                        lock(&client.live).friends = Some(list);
                        service.render_friends(&client);
                    }
                    Err(error) => debug!(%error, "friends list unavailable"),
                }
                let pause = match lock(&client.live).friends {
                    Some(_) => FRIENDS_REFRESH,
                    None => FRIENDS_RETRY,
                };
                sleep(pause).await;
                if !service.is_current(&client) {
                    return;
                }
            }
        });
    }

    fn on_friends_event(&self, client: &Client, uri: &str, data: serde_json::Value) {
        let due = {
            let mut live = lock(&client.live);
            let Some(list) = live.friends.as_mut() else {
                // Before the first list: it is on its way and will hold this change too.
                return;
            };
            if !friends::apply(list, uri, data) {
                return;
            }
            !std::mem::replace(&mut live.friends_due, true)
        };
        if due {
            let (service, client) = (self.clone(), client.clone());
            self.spawn(async move {
                sleep(FRIENDS_SETTLE).await;
                lock(&client.live).friends_due = false;
                service.render_friends(&client);
            });
        }
    }

    fn render_friends(&self, client: &Client) {
        let Some(list) = lock(&client.live).friends.clone() else {
            return;
        };
        let data = lock(&client.data).clone();
        let queues = data
            .as_deref()
            .map_or(&[][..], |data| data.queues.as_slice());
        self.patch(Patch::Friends(Some(friends::view(&list, queues))));
    }

    fn on_lobby(&self, client: &Client, lobby: Option<Lobby>) {
        {
            let mut live = lock(&client.live);
            // A lobby gone keeps its party: champ select, which follows it, still needs it.
            if let Some(lobby) = &lobby {
                live.party = live::party_of(lobby);
                live.preferences = Some(live::preferences_of(lobby, &live.me));
            }
            live.lobby = lobby.clone();
        }
        let focus = lobby.as_ref().and_then(|lobby| {
            let config = &lobby.game_config;
            queue_focus(
                lock(&client.data).as_deref(),
                config.queue_id,
                &config.game_mode,
            )
        });
        for puuid in lobby.iter().flat_map(live::lobby_puuids) {
            self.ensure_player(client, puuid, focus.clone());
        }
        self.render_lobby(client);
    }

    fn reload_lobby(&self, client: &Client) {
        let (service, client) = (self.clone(), client.clone());
        self.spawn(async move {
            if let Ok(lobby) = client.lcu.get_optional::<Lobby>(LOBBY).await {
                service.on_lobby(&client, lobby);
            }
        });
    }

    /// The lobby view, while the phase shows the lobby; the members' stats as known now.
    fn render_lobby(&self, client: &Client) {
        let (lobby, phase, me) = {
            let live = lock(&client.live);
            (live.lobby.clone(), live.phase, live.me.clone())
        };
        let view = lobby.filter(|_| live::shows_lobby(phase)).map(|lobby| {
            // The queue the lobby is set up for decides the kind of game its members are read in.
            let config = &lobby.game_config;
            let focus = queue_focus(
                lock(&client.data).as_deref(),
                config.queue_id,
                &config.game_mode,
            );
            let mut view = live::lobby_view(&lobby, &me, |puuid| {
                self.player_stats(puuid, focus.as_ref())
            });
            self.attach_lobby_notes(&mut view.members);
            view
        });
        self.patch(Patch::Lobby(view));
    }
}

// ---- The callout's shortcut: what a press does, and what the shell made of it ----

impl Service {
    /// What the callout's shortcut does now (`callout::press`), from the views as drawn and the
    /// settings as saved. The shell acts on it: champ select's lines go out through
    /// [`Self::send_callout`], the game's are typed into the game's chat by the shell itself.
    pub fn callout_press(&self) -> callout::Press {
        let rule = self.settings().automation.callout;
        let state = lock(&self.inner.state);
        callout::press(
            state.phase,
            state.champ_select.as_ref(),
            state.game.as_ref(),
            &rule,
        )
    }

    /// Puts what the shell did for the user, or could not do, in the activity feed: the shortcut
    /// acts while the window may be hidden behind the game.
    pub fn report(&self, kind: NoticeKind) {
        self.notice(kind);
    }

    /// What one press of the callout's shortcut would type in the game under `rule` and `general`,
    /// with the user's own form in every line (`callout::game_preview`); for the settings page.
    pub async fn preview_game_callout(
        &self,
        rule: &CalloutRule,
        general: &General,
    ) -> Result<Vec<String>, CoreError> {
        let client = self.client()?;
        let me = lock(&client.live).me.clone();
        let summary = self.player_summary(&me).await?;
        let data = lock(&client.data).clone();
        let champion = |id: i64| {
            data.as_ref()?
                .champions
                .iter()
                .find(|champion| champion.id == id)
                .map(|champion| champion.short_name.clone())
        };
        Ok(callout::game_preview(&summary, rule, general, champion))
    }
}

// ---- History: a player's record and standing, and the caches behind the history pages ----

impl Service {
    /// What `puuid`'s form counts, and the tier, title and quip it earns on its own under the
    /// rating settings (`history::rate_alone`).
    pub async fn player_standing(&self, puuid: &str) -> Result<PlayerStanding, CoreError> {
        let record = self.player_record(puuid).await?;
        self.standing_of(&record)
    }

    /// With no client, the standing of the record the history cache keeps on `platform`.
    pub async fn offline_standing(
        &self,
        platform: Option<&str>,
        puuid: &str,
    ) -> Result<PlayerStanding, CoreError> {
        let record = self.offline_record(platform, puuid).await?;
        self.standing_of(&record)
    }

    fn standing_of(&self, record: &PlayerRecord) -> Result<PlayerStanding, CoreError> {
        let summary = self.summarize(record, None);
        let data = self.game_data().unwrap_or_default();
        let settings = self.settings();
        let rated = rate_alone(
            &summary,
            &callout::ranking(&settings.automation.callout, &settings.general),
        );
        let catalog = analysis::Catalog {
            kinds: &data.kinds,
            roles: &data.roles,
        };
        Ok(PlayerStanding {
            scope: analysis::form_scope(&record.summoner.puuid, &record.games, &catalog),
            band: rated.as_ref().map(|(_, band)| *band),
            rating: rated.map(|(rating, _)| rating),
        })
    }

    /// `puuid`'s record, the one champ select and the window share. The window takes it while it
    /// is as fresh as the newest page of games beside it (`history::NEWEST_TTL`), else fetches it,
    /// so the form above a list never lags the list.
    async fn player_record(&self, puuid: &str) -> Result<Arc<PlayerRecord>, CoreError> {
        segment(puuid)?;
        let client = match self.client() {
            Ok(client) => client,
            Err(_) => return self.offline_record(None, puuid).await.map(Arc::new),
        };
        let me = lock(&client.live).me.clone();
        self.scope_account(&me);
        let kinds = catalog_kinds(&client);
        if let Some(record) = lock(&self.inner.players)
            .get(puuid)
            .and_then(|entry| entry.fresh(NEWEST_TTL))
            .filter(|record| record.serves(None, &kinds))
        {
            return Ok(record.clone());
        }
        let server = &self.inner.history_server;
        let keeping = self.keeping(
            &me,
            &client.platform_id,
            puuid,
            StoredKind::Viewed,
            self.shown_kept(&client),
        );
        let record =
            Arc::new(load_record(&client, server, puuid, &me, None, keeping.as_ref()).await?);
        self.same_account(&client, &me)?;
        let shown = caches::players_shown(&client);
        let mut players = lock(&self.inner.players);
        players.insert(
            puuid.to_owned(),
            PlayerEntry::loaded(record.clone(), Instant::now()),
        );
        caches::trim_players(&mut players, &shown, Instant::now());
        Ok(record)
    }

    /// A record's summary under the catalog as it is now, the form read within `focus`.
    fn summarize(&self, record: &PlayerRecord, focus: Option<&analysis::Focus>) -> PlayerSummary {
        let data = self.game_data().unwrap_or_default();
        PlayerSummary {
            as_of: record.as_of,
            ..analysis::summary(
                &record.summoner,
                record.ranked.as_ref(),
                &record.games,
                &analysis::Catalog {
                    kinds: &data.kinds,
                    roles: &data.roles,
                },
                focus,
            )
        }
    }

    /// Makes every cache the signed-in account's: another account's pages, games, lookups and
    /// players' records go, so nothing fetched for one is shown to the next.
    fn scope_account(&self, me: &str) {
        lock(&self.inner.regional_history).scope(me);
        lock(&self.inner.ability).scope(me);
        if lock(&self.inner.history).scope(me) {
            lock(&self.inner.players).clear();
            lock(&self.inner.masteries).clear();
        }
    }

    /// Refuses an answer fetched for an account that has signed out since.
    fn same_account(&self, client: &Client, me: &str) -> Result<(), CoreError> {
        if self.is_current(client) && lock(&client.live).me == me {
            Ok(())
        } else {
            Err(CoreError::Busy("the signed-in account changed".into()))
        }
    }

    /// A game just ended: the local player and everyone in it have a new game in their history, so
    /// their newest pages and records are asked for again by the next view that shows them (the
    /// lobby's party, the next champ select); the game's own view keeps the records it has.
    fn forget_newest(&self, client: &Client) {
        let played: Vec<String> = {
            let live = lock(&client.live);
            std::iter::once(live.me.clone())
                .chain(live.gameflow.iter().flat_map(live::game_puuids))
                .collect()
        };
        self.expire_players(&played);
    }

    /// The History page's refresh (刷新战绩): `puuid`'s newest page and record are asked for again
    /// by the next request for them, as after a game (`forget_newest`), and the older pages stay: a
    /// finished game never changes. Where `platform_id` names another shard than the connected
    /// one, that shard's are (`refresh_player_in`). What the views show stays until then.
    pub async fn refresh_player(
        &self,
        puuid: &str,
        platform_id: Option<&str>,
    ) -> Result<(), CoreError> {
        segment(puuid)?;
        if let Some(platform) = self.other_region(platform_id).await {
            return self.refresh_player_in(puuid, &platform);
        }
        let client = self.client()?;
        let me = lock(&client.live).me.clone();
        self.scope_account(&me);
        lock(&self.inner.history).expire_newest([puuid], Instant::now());
        self.expire_kept(&me, &client.platform_id, [puuid]);
        self.expire_abilities(&[puuid]);
        // Aged just past the window's freshness, not cleared as after a game: champ select and the
        // lobby read the same record on their own, longer clock (`PLAYER_TTL`), and must keep
        // showing it rather than load it again, and perhaps fail, over the window's refresh.
        if let Some(PlayerEntry::Ready(_, Some(fetched))) = lock(&self.inner.players).get_mut(puuid)
        {
            *fetched = fetched.aged(NEWEST_TTL, Instant::now());
        }
        Ok(())
    }

    /// `puuids`' newest pages and records on the connected shard are asked for again by the next
    /// view or request that shows them; a view keeps the record it has until the new one arrives.
    fn expire_players(&self, puuids: &[impl AsRef<str>]) {
        lock(&self.inner.history).expire_newest(puuids.iter().map(AsRef::as_ref), Instant::now());
        if let Ok(client) = self.client() {
            let me = lock(&client.live).me.clone();
            self.expire_kept(&me, &client.platform_id, puuids.iter().map(AsRef::as_ref));
        }
        self.expire_abilities(puuids);
        let mut players = lock(&self.inner.players);
        for puuid in puuids {
            if let Some(PlayerEntry::Ready(_, at)) = players.get_mut(puuid.as_ref()) {
                *at = None;
            }
        }
    }
}

/// A step out of a game that was played, its stats and its end screen included: somewhere along
/// it the game lands in its players' histories.
fn game_over(previous: Phase, phase: Phase) -> bool {
    let played = |phase: Phase| {
        phase.in_game()
            || matches!(
                phase,
                Phase::WaitingForStats | Phase::PreEndOfGame | Phase::EndOfGame
            )
    };
    previous != phase && played(previous) && !phase.in_game()
}

/// The id of champ select's chat room, once it is open.
async fn champ_select_chat(lcu: &Lcu) -> Result<Option<String>, CoreError> {
    let conversations: Vec<Conversation> = lcu.get("/lol-chat/v1/conversations").await?;
    Ok(conversations
        .into_iter()
        .find(|conversation| conversation.kind.eq_ignore_ascii_case("championSelect"))
        .map(|conversation| conversation.id))
}

/// Posts the callout's lines in `chat`: to the team as `delivery` says, one message or a message a
/// line; to the user alone (`celebration`, shown only in this client) always one message.
async fn say(
    lcu: &Lcu,
    chat: &str,
    lines: &[String],
    audience: Audience,
    delivery: CalloutDelivery,
) -> Result<(), CoreError> {
    let path = format!("/lol-chat/v1/conversations/{}/messages", query_value(chat));
    let kind = match audience {
        Audience::Team => "chat",
        Audience::Me => "celebration",
    };
    for (index, body) in callout_messages(lines, audience, delivery)
        .iter()
        .enumerate()
    {
        if index > 0 {
            sleep(MESSAGE_GAP).await;
        }
        lcu.post(&path, &json!({ "body": body, "type": kind }))
            .await?;
    }
    Ok(())
}

fn callout_messages(
    lines: &[String],
    audience: Audience,
    delivery: CalloutDelivery,
) -> Vec<String> {
    match (audience, delivery) {
        (Audience::Team, CalloutDelivery::Lines) => lines.to_vec(),
        _ => vec![lines.join("\n")],
    }
}

/// The waits before each reading of the session after a step that completes: the client showed
/// the action completed 0.3 s after the request on the owner's PC (2026-11-19).
const COMPLETION_READS: [Duration; 3] = [
    Duration::from_millis(150),
    Duration::from_millis(250),
    Duration::from_millis(500),
];

/// The routes that complete an action a PATCH left open, tried in turn: champ select's own, which
/// answered 204 and did nothing in a custom draft (2026-11-19), then team builder's, which
/// matchmade champ selects run on (not measured).
fn completion_routes(action_id: i64) -> [String; 2] {
    [
        format!("/lol-champ-select/v1/session/actions/{action_id}/complete"),
        format!("/lol-lobby-team-builder/champ-select/v1/session/actions/{action_id}/complete"),
    ]
}

/// Carries `action` out with one PATCH ([`ChampAction::request`]). A step that completes is read
/// back from the session, since the client has answered 204 to a request that completed nothing:
/// if the PATCH left the action open, each of [`completion_routes`] is tried. `Ok(false)` means
/// the client still shows the action open.
async fn execute(lcu: &Lcu, action: ChampAction) -> Result<bool, lcu::Error> {
    let path = format!("/lol-champ-select/v1/session/actions/{}", action.action_id);
    lcu.patch(&path, &action.request()).await?;
    if !action.step.completes() || completed(lcu, &action).await? {
        return Ok(true);
    }
    for route in completion_routes(action.action_id) {
        match lcu.post(&route, &json!({})).await {
            Ok(()) if completed(lcu, &action).await? => {
                info!(
                    action_id = action.action_id,
                    step = ?action.step,
                    %route,
                    "completed by a complete route"
                );
                return Ok(true);
            }
            Ok(()) => {}
            Err(error) => debug!(%error, "a complete route failed"),
        }
    }
    Ok(false)
}

/// Whether the session comes to show `action` completed ([`COMPLETION_READS`]). A missing session
/// is expected if champ select ended after the request. Other read errors are retried, and an
/// error on the final read is returned to the caller.
async fn completed(lcu: &Lcu, action: &ChampAction) -> Result<bool, lcu::Error> {
    let mut observed = Ok(false);
    for wait in COMPLETION_READS {
        sleep(wait).await;
        observed = match lcu.get_optional::<ChampSelectSession>(CHAMP_SELECT).await {
            Ok(Some(session)) if !automation::done(&session, action) => {
                // What the client shows instead, for the report of a step that never lands.
                let shown = session
                    .all_actions()
                    .find(|shown| shown.id == action.action_id);
                debug!(
                    action_id = action.action_id,
                    completed = ?shown.map(|shown| shown.completed),
                    champion_id = ?shown.map(|shown| shown.champion_id),
                    in_progress = ?shown.map(|shown| shown.is_in_progress),
                    "the session shows the action open"
                );
                Ok(false)
            }
            Ok(_) => return Ok(true),
            Err(error) => {
                debug!(%error, "could not read the session after an action");
                Err(error)
            }
        };
    }
    observed
}

/// The LCU accepts connections before its plugins are up; the summoner answering is the sign
/// that the client is usable. Gives up after two minutes, by which time it was not starting.
async fn wait_until_ready(lcu: &Lcu) -> Result<Summoner, lcu::Error> {
    let mut last = None;
    for _ in 0..60 {
        match lcu.get::<Summoner>(SUMMONER).await {
            Ok(summoner) if !summoner.puuid.is_empty() => return Ok(summoner),
            Ok(_) => {}
            Err(error) => last = Some(error),
        }
        sleep(Duration::from_secs(2)).await;
    }
    Err(last.unwrap_or_else(|| {
        lcu::Error::Io(io::Error::other("the client never reported a summoner"))
    }))
}

/// What is left of `rule`'s delay for the automatic callout, from champ select `opened` to `now`;
/// nothing with the delay off, or once it has passed.
fn callout_wait(rule: &CalloutRule, opened: Option<Instant>, now: Instant) -> Duration {
    match opened {
        Some(opened) if rule.delay => Duration::from_millis(u64::from(rule.delay_ms))
            .saturating_sub(now.saturating_duration_since(opened)),
        _ => Duration::ZERO,
    }
}

/// The catalog's entry for `queue_id`.
fn queue_info(data: Option<&GameData>, queue_id: i64) -> Option<&QueueInfo> {
    data?.queues.iter().find(|queue| queue.id == queue_id)
}

/// The kind of game `queue_id` is in the catalog: against players until the catalog says otherwise.
fn queue_kind(data: Option<&GameData>, queue_id: i64) -> GameKind {
    data.and_then(|data| data.kinds.get(&queue_id).copied())
        .unwrap_or_default()
}

/// The kind of game a queue is; `None` before the catalog arrives or for a queue it does not list.
/// The shard the client is on: chat's word (`CHAT_ME`), else the one the entitlements issuer
/// names, since chat may not have said when winer connected.
fn platform_from(chat: &str, issuer: Option<&str>) -> Option<String> {
    let chat = chat.trim();
    if !chat.is_empty() {
        return Some(chat.to_owned());
    }
    issuer.and_then(sgp::platform_of_issuer)
}

fn queue_mode(client: &Client, queue_id: i64) -> Option<Mode> {
    let data = lock(&client.data).clone();
    queue_info(data.as_deref(), queue_id).map(QueueInfo::mode)
}

/// The kind of game a champ select is for: the catalog's word, else the gameflow session's while it
/// names the same queue, so that rules scoped by mode act before the catalog has come.
fn champ_select_mode(client: &Client, queue_id: i64) -> Option<Mode> {
    let data = lock(&client.data).clone();
    lock(&client.live).select_mode(data.as_deref(), queue_id)
}

/// The kind of game a gameflow session's queue is; `None` while it names none.
fn gameflow_mode(queue: &GameQueue) -> Option<Mode> {
    (!queue.game_mode.is_empty()).then(|| Mode::of(&queue.game_mode, queue.is_ranked))
}

/// One page of `puuid`'s history from wherever the shard keeps it, and whether it is worth keeping:
/// the server's, as [`history_page`] answered (`server`: the page, and whether more may follow),
/// else the client's own. A Tencent client standing in for its shard's server is asked again next
/// time, in case the server is back.
async fn fetch_history(
    client: &Client,
    server: Option<Result<(sgp::Page, bool), CoreError>>,
    puuid: &str,
    me: &str,
    begin: u32,
    count: u32,
) -> Result<(HistoryPage, bool), CoreError> {
    let busy = match server {
        Some(Ok((page, more))) => {
            let entries = page
                .entries
                .into_iter()
                .map(|entry| entry.map(Arc::new))
                .collect();
            let page = HistoryPage {
                entries,
                more,
                source: HistorySource::Server,
            };
            return Ok((page, true));
        }
        Some(Err(error)) if begin > 0 => return Err(error),
        Some(Err(error)) => {
            warn!(%error, "no match-history server, showing the client's own");
            matches!(error, CoreError::Unavailable(_)).then_some(error)
        }
        None => None,
    };
    let tencent = sgp::base(&client.platform_id).is_some() || client.platform_id.is_empty();
    if tencent && begin > 0 {
        // The client's window is the first page, whatever range is asked.
        let page = HistoryPage {
            entries: Vec::new(),
            more: false,
            source: HistorySource::Client,
        };
        return Ok((page, false));
    }
    let games = match history(&client.lcu, puuid, me, begin, count).await {
        Ok(list) => list.games.games,
        // The client reads the same server, and says no more than that it failed (`503 Error
        // getting match list for summoner`, GZ100, 2026-10-11): the server's own word is clearer.
        Err(error) => return Err(busy.unwrap_or(error)),
    };
    let page = HistoryPage {
        more: !tencent && games.len() as u32 >= count,
        entries: games.into_iter().map(|game| Some(Arc::new(game))).collect(),
        source: HistorySource::Client,
    };
    Ok((page, !tencent))
}

/// Game `game_id` for a scoreboard no kept page holds: the shard's server's copy, as `server`
/// answered (`None` where the shard has no server), the one its history pages carry; else the
/// client's (`/lol-match-history/v1/games/{id}`). Only the server's says what each player healed
/// and shielded on teammates, the kills they set up by immobilizing a champion (a tank's, a
/// support's and a fighter's part, `rating`) and `teamPosition`, by which every line's typical
/// ratios are looked up (`role::decide`): from the client's, any line may score otherwise than the
/// list said, and the award can move.
async fn fetch_game(
    client: &Client,
    server: Option<Result<Game, CoreError>>,
    game_id: i64,
) -> Result<Game, CoreError> {
    match server {
        Some(Ok(game)) => return Ok(game),
        Some(Err(error)) => {
            warn!(%error, "no scoreboard from the match-history server, asking the client");
        }
        None => {}
    }
    Ok(client
        .lcu
        .get(&format!("/lol-match-history/v1/games/{game_id}"))
        .await?)
}

/// `count` games of a player's history from the `begin`-th, from the shard's server (`fetch`, given
/// where to begin and how many), and whether more may follow: one page while the server copes,
/// else the games one a request ([`read_places`]), [`SINGLE_PAGE`] places at most, as far as they
/// came in order, so the next page begins at the first that did not.
async fn history_page<F, Fut>(
    mut fetch: F,
    server: &HistoryServer,
    begin: u32,
    count: u32,
) -> Result<(sgp::Page, bool), CoreError>
where
    F: FnMut(u32, u32) -> Fut,
    Fut: Future<Output = Result<sgp::Page, CoreError>>,
{
    if !server.busy(Instant::now()) {
        let answer = fetch(begin, count).await;
        server.note(&answer, Instant::now());
        match answer {
            Ok(page) => {
                let more = page.entries.len() as u32 >= count;
                return Ok((page, more));
            }
            Err(CoreError::Unavailable(message)) => {
                debug!(%message, "the match-history server is busy, reading single games");
            }
            Err(error) => return Err(error),
        }
    }
    let places = begin..begin + count.min(SINGLE_PAGE);
    let (places, failure) = read_places(|place| fetch(place, 1), places, server).await;
    let (page, ended) = places_page(places);
    match failure {
        Some(failure) if page.entries.is_empty() && !ended => Err(failure),
        _ => Ok((page, !ended)),
    }
}

/// The places read one by one as a page, as far as they came in order, and whether the history
/// ended there.
fn places_page(places: Vec<Place>) -> (sgp::Page, bool) {
    let mut page = sgp::Page::default();
    for place in places {
        match place {
            Place::Entry(entry, kept) => {
                page.entries.push(entry);
                page.kept.push(kept);
            }
            Place::End => return (page, true),
            Place::Lost => break,
        }
    }
    // Nothing was kept of any game: the page was not read to be kept.
    if page.kept.iter().all(Option::is_none) {
        page.kept.clear();
    }
    (page, false)
}

/// What reading one place of a player's history on its own came to.
// A place lives only while its page is put together, a few dozen at most.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
enum Place {
    /// The server's entry there: a game, or `None` for one it listed but never recorded; and what
    /// the history cache keeps of the game, where it was read to be kept.
    Entry(Option<Game>, Option<Vec<u8>>),
    /// Past the end of the history.
    End,
    /// Never read: refused as too busy every time ([`SINGLE_TRIES`]), or failing otherwise.
    Lost,
}

/// Reads `places` of a player's history one game a request (`fetch`, given the place), all at once
/// as the server's slots allow, and asks again for those refused as too busy, [`SINGLE_TRIES`]
/// times in all. Each place's outcome in order, and the last failure.
async fn read_places<F, Fut>(
    mut fetch: F,
    places: std::ops::Range<u32>,
    server: &HistoryServer,
) -> (Vec<Place>, Option<CoreError>)
where
    F: FnMut(u32) -> Fut,
    Fut: Future<Output = Result<sgp::Page, CoreError>>,
{
    let first = places.start;
    let mut outcome: Vec<Place> = places.clone().map(|_| Place::Lost).collect();
    let mut pending: Vec<u32> = places.collect();
    let mut failure = None;
    for _ in 0..SINGLE_TRIES {
        if pending.is_empty() {
            break;
        }
        let answers =
            futures_util::future::join_all(pending.iter().map(|&place| fetch(place))).await;
        let mut refused = Vec::new();
        for (&place, answer) in pending.iter().zip(answers) {
            server.note(&answer, Instant::now());
            match answer {
                Ok(page) => {
                    outcome[(place - first) as usize] = page
                        .into_places()
                        .next()
                        .map_or(Place::End, |(entry, kept)| Place::Entry(entry, kept));
                }
                Err(error @ CoreError::Unavailable(_)) => {
                    refused.push(place);
                    failure = Some(error);
                }
                Err(error) => failure = Some(error),
            }
        }
        pending = refused;
    }
    (outcome, failure)
}

/// One page from the shard's match-history server, with the client's own access token for it;
/// `None` where the shard has no server (`sgp::base` knows the Tencent ones only).
async fn server_history(
    client: &Client,
    server: &HistoryServer,
    puuid: &str,
    begin: u32,
    count: u32,
    keep: bool,
) -> Option<Result<sgp::Page, CoreError>> {
    let shard = match shard(client).await? {
        Ok(shard) => shard,
        Err(error) => return Some(Err(error)),
    };
    Some(shard_page(server, &shard, puuid, None, begin, count, keep).await)
}

/// One page from `shard`'s server, of every queue or of `queue` alone, once one of the server's
/// slots is free; with `keep`, each game also as the history cache keeps it (`sgp::history`).
async fn shard_page(
    server: &HistoryServer,
    shard: &Shard,
    puuid: &str,
    queue: Option<i64>,
    begin: u32,
    count: u32,
    keep: bool,
) -> Result<sgp::Page, CoreError> {
    let _slot = server.slots.acquire().await;
    sgp::history(
        shard.base,
        &shard.token,
        &shard.user_agent,
        puuid,
        queue,
        begin,
        count,
        keep,
    )
    .await
    .map_err(server_failure)
}

/// A request to the shard's server that failed: [`CoreError::Unavailable`] where it said it was
/// too busy, which [`HistoryServer::note`] takes note of.
fn server_failure(failure: sgp::Failure) -> CoreError {
    match failure {
        sgp::Failure::Busy(message) => {
            CoreError::Unavailable(format!("the match-history server is busy: {message}"))
        }
        sgp::Failure::Other(message) => CoreError::Remote(message),
    }
}

/// Game `game_id` from `shard`'s server, for a scoreboard: on the server's slot for reads the user
/// waits on, and asked again while refused as too busy, [`SINGLE_TRIES`] times in all, as a place
/// of a history is ([`read_places`]). A refusal is noted, so History's pages read single games for
/// a while.
async fn shard_game(
    server: &HistoryServer,
    shard: &Shard,
    game_id: i64,
) -> Result<Game, CoreError> {
    let _slot = server.interactive.acquire().await;
    let mut tries = 1;
    loop {
        let answer = sgp::game(
            shard.base,
            &shard.token,
            &shard.user_agent,
            &shard.platform,
            game_id,
        )
        .await
        .map_err(server_failure);
        server.note(&answer, Instant::now());
        match answer {
            Err(CoreError::Unavailable(_)) if tries < SINGLE_TRIES => tries += 1,
            answer => return answer,
        }
    }
}

/// Whether a scoreboard may be the client's own copy of a game where the shard's server cannot give
/// its own ([`Service::scoreboard`]).
#[derive(Clone, Copy, Debug)]
enum ClientCopy {
    /// Whenever the server cannot, as History's scoreboards are.
    Allowed,
    /// Only from [`postgame::CLIENT_FROM`] after this instant, the end screen's start, on: before
    /// it, the server's failure is the answer (赛后战报 waits for the server's copy a while).
    After(tokio::time::Instant),
}

impl ClientCopy {
    /// Whether the client's copy may stand in now.
    fn allows(self) -> bool {
        match self {
            Self::Allowed => true,
            Self::After(start) => postgame::client_allowed(start.elapsed()),
        }
    }
}

/// Where a scoreboard's game came from ([`Service::scoreboard`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScoreboardSource {
    /// A kept page's copy, or the history cache's.
    Kept,
    /// The shard's server.
    Server,
    /// The client, on a shard without a server here: the copy its history pages are too.
    Client,
    /// The client, standing in for a server that could not answer.
    StandIn,
}

/// The shard's match-history server, with what a request to it needs. The token stays in memory.
struct Shard {
    base: &'static str,
    /// The shard's platform id, `GZ100`: a game's id on its server begins with it.
    platform: String,
    token: String,
    user_agent: String,
}

/// The server of the shard the client is on, and the client's own access token for it; `None`
/// where the shard has no server.
async fn shard(client: &Client) -> Option<Result<Shard, CoreError>> {
    let (entitlements, version) = tokio::join!(
        client.lcu.get::<Entitlements>("/entitlements/v1/token"),
        client.lcu.get::<String>("/lol-patch/v1/game-version"),
    );
    let entitlements = match entitlements {
        Ok(entitlements) => entitlements,
        // Without a token there is no telling whether the shard has a server.
        Err(error) => return sgp::base(&client.platform_id).map(|_| Err(error.into())),
    };
    let platform = if client.platform_id.is_empty() {
        sgp::platform_of_issuer(&entitlements.issuer).unwrap_or_default()
    } else {
        client.platform_id.clone()
    };
    let base = sgp::base(&platform)?;
    if entitlements.access_token.is_empty() {
        return Some(Err(CoreError::Remote(
            "the client has no access token".into(),
        )));
    }
    Some(Ok(Shard {
        base,
        platform,
        token: entitlements.access_token,
        user_agent: sgp::user_agent(&version.unwrap_or_default()),
    }))
}

// ---- Diagnostics: the core's checks (`Service::diagnose`) ----

async fn check_client(client: Option<&Client>) -> diagnose::Outcome {
    let Some(client) = client else {
        return diagnose::Outcome::skipped(CheckReason::NotConnected);
    };
    match client.lcu.get::<String>("/lol-patch/v1/game-version").await {
        Ok(version) => diagnose::Outcome::fine().with_detail(version),
        Err(error) => diagnose::Outcome::failed(diagnose::lcu_failure(&error)),
    }
}

/// The client's own list of its routes against the ones winer calls; a client without a list
/// leaves the check unknown, never failed.
async fn check_routes(client: Option<&Client>) -> diagnose::Outcome {
    let Some(client) = client else {
        return diagnose::Outcome::skipped(CheckReason::NotConnected);
    };
    let functions = client
        .lcu
        .get::<serde_json::Value>("/help")
        .await
        .ok()
        .as_ref()
        .and_then(diagnose::help_functions);
    let (status, reason, detail) = diagnose::routes_check(functions.as_ref());
    diagnose::Outcome {
        detail,
        ..diagnose::Outcome::new(status, reason)
    }
}

/// One game of the local player's from the shard's match-history server.
async fn check_server(client: Option<&Client>) -> diagnose::Outcome {
    let me = client.map(|client| lock(&client.live).me.clone());
    let (Some(client), Some(me)) = (client, me.filter(|me| !me.is_empty())) else {
        return diagnose::Outcome::skipped(CheckReason::NotConnected);
    };
    match shard(client).await {
        None => diagnose::Outcome::skipped(CheckReason::NoServer),
        Some(Err(CoreError::Lcu(error))) => {
            diagnose::Outcome::failed(diagnose::lcu_failure(&error))
        }
        Some(Err(_)) => diagnose::Outcome::failed(CheckFailure::Other),
        Some(Ok(shard)) => {
            match sgp::probe(shard.base, &shard.token, &shard.user_agent, &me).await {
                Ok(()) => diagnose::Outcome::fine(),
                Err(failure) => diagnose::Outcome::failed(failure),
            }
        }
    }
}

async fn check_source(
    on: bool,
    probe: impl Future<Output = Result<(), CheckFailure>>,
) -> diagnose::Outcome {
    if !on {
        return diagnose::Outcome::skipped(CheckReason::SourceOff);
    }
    match probe.await {
        Ok(()) => diagnose::Outcome::fine(),
        Err(failure) => diagnose::Outcome::failed(failure),
    }
}

/// One page of `puuid`'s games. For the local player either path form has been measured answering
/// HTTP 400 while the other worked (one client, a few hours apart), so a refusal gets one more try.
async fn history(
    lcu: &Lcu,
    puuid: &str,
    me: &str,
    begin: u32,
    count: u32,
) -> Result<MatchList, CoreError> {
    let (path, fallback) = history_paths(puuid, me, begin, count)?;
    match (lcu.get(&path).await, fallback) {
        (Err(error), Some(fallback)) if error.status() == Some(400) => {
            debug!(%error, "match history refused, trying current-summoner");
            Ok(lcu.get(&fallback).await?)
        }
        (result, _) => Ok(result?),
    }
}

/// The path for one page of `puuid`'s games, and for the local player the other form of it.
fn history_paths(
    puuid: &str,
    me: &str,
    begin: u32,
    count: u32,
) -> Result<(String, Option<String>), CoreError> {
    let page = |who: &str| {
        format!(
            "/lol-match-history/v1/products/lol/{who}/matches?begIndex={begin}&endIndex={}",
            begin + count - 1
        )
    };
    let fallback = (!me.is_empty() && puuid == me).then(|| page("current-summoner"));
    Ok((page(segment(puuid)?), fallback))
}

/// `puuid`'s identity, rank and newest games, as many as a form read within `focus` needs. The games
/// come from the shard's match-history server where it has one: all ten players of each, so the form
/// scores every game against its own players, and a Tencent client's own list holds as few as five
/// at first. Elsewhere, or when the server fails, they come from the client's list, the player's
/// own row only. A history neither could read for now is an error ([`record_games`]).
async fn load_record(
    client: &Client,
    server: &HistoryServer,
    puuid: &str,
    me: &str,
    focus: Option<analysis::Focus>,
    keeping: Option<&stored::Keeping>,
) -> Result<PlayerRecord, CoreError> {
    let lcu = &client.lcu;
    let summoner_path = format!("/lol-summoner/v2/summoners/puuid/{}", segment(puuid)?);
    let ranked_path = format!("/lol-ranked/v1/ranked-stats/{puuid}");
    let (summoner, ranked, games) = tokio::join!(
        lcu.get::<Summoner>(&summoner_path),
        lcu.get_optional::<RankedStats>(&ranked_path),
        kept_record_games(client, server, puuid, me, focus.as_ref(), keeping),
    );
    let summoner = summoner?;
    let (games, complete, as_of) = games?;
    // A private profile refuses history and rank; the identity alone is still worth showing.
    let ranked = ranked.ok().flatten();
    if let Some(keeping) = keeping {
        keeping.put_profile(summoner.clone(), ranked.clone()).await;
    }
    Ok(PlayerRecord {
        summoner,
        ranked,
        games,
        focus,
        complete,
        as_of,
    })
}

/// A record's games as the history cache keeps them, where it keeps the player
/// (`stored::kept_record`: the top confirmed, the rest from the file); else as [`record_games`]
/// reads them, kept as they come. The games, whether they are all there are, and when the top was
/// last confirmed where it could not be now.
async fn kept_record_games(
    client: &Client,
    server: &HistoryServer,
    puuid: &str,
    me: &str,
    focus: Option<&analysis::Focus>,
    keeping: Option<&stored::Keeping>,
) -> Result<(Vec<Game>, bool, Option<i64>), CoreError> {
    if let Some(keeping) = keeping {
        let kinds = catalog_kinds(client);
        let cell = tokio::sync::OnceCell::new();
        let mut fetch = stored::kept_fetch(server, &cell, client, puuid);
        if let Some(read) =
            stored::kept_record(keeping, &kinds, focus, stored::Reach::Server, &mut fetch).await
        {
            return read;
        }
    }
    let (games, complete) = record_games(client, server, puuid, me, focus, keeping).await?;
    Ok((games, complete, None))
}

/// The games of a player's record, and whether they are all there are: the shard server's pages
/// until they hold the form's window ([`RECORD_PAGES`]), its window's games one a request while it
/// is too busy for pages ([`read_places`]), else the client's own list. When neither source could read the history
/// for now (the server busy, the client failing with a 5xx) the record is an error, asked for
/// again soon (`FAILED_PLAYER_TTL`), rather than a record without games kept for ten minutes; a list
/// the client refuses (a private profile) leaves the record without games.
async fn record_games(
    client: &Client,
    server: &HistoryServer,
    puuid: &str,
    me: &str,
    focus: Option<&analysis::Focus>,
    keeping: Option<&stored::Keeping>,
) -> Result<(Vec<Game>, bool), CoreError> {
    let kinds = catalog_kinds(client);
    let mut busy = server.busy(Instant::now());
    if !busy {
        let paged = page_through(
            |begin, count| async move {
                let mut answer =
                    server_history(client, server, puuid, begin, count, keeping.is_some()).await;
                if let Some(answer) = &answer {
                    server.note(answer, Instant::now());
                }
                // Kept as it comes: the next record of the player reads its top alone.
                if let (Some(keeping), Some(Ok(page))) = (keeping, answer.as_mut()) {
                    let more = page.entries.len() as u32 >= count;
                    keeping.keep_read(begin, page, more).await;
                }
                answer
            },
            |games| analysis::window_filled(games, &kinds, focus),
        )
        .await;
        match paged {
            Paged::Games(games, ended) => return Ok((games, ended)),
            Paged::Busy => busy = true,
            Paged::NoServer => {}
        }
    }
    if busy {
        match shard(client).await {
            Some(Ok(shard)) => {
                let places = 0..analysis::RECENT_GAMES as u32;
                let keep = keeping.is_some();
                let fetch = |place| shard_page(server, &shard, puuid, None, place, 1, keep);
                let (places, failure) = read_places(fetch, places, server).await;
                // The places that came in order from the newest, kept: the next record reads its
                // top alone, though the server stays busy.
                if let Some(keeping) = keeping {
                    let (mut page, ended) = places_page(places.clone());
                    if !page.entries.is_empty() {
                        keeping.keep_read(0, &mut page, !ended).await;
                    }
                }
                match record_places((places, failure)) {
                    Ok((games, ended)) if ended || !games.is_empty() => return Ok((games, ended)),
                    Ok(_) => {}
                    Err(error) => debug!(%error, "no single game came either"),
                }
            }
            Some(Err(error)) => debug!(%error, "no token for the match-history server"),
            None => {}
        }
    }
    // Wider than the form's fifty, so games form leaves out do not shrink it where the client has
    // more (a Tencent client answers with what it holds, twenty or thirty, whatever the range). It
    // is all there is.
    match history(
        &client.lcu,
        puuid,
        me,
        0,
        analysis::RECENT_GAMES as u32 + 10,
    )
    .await
    {
        Ok(list) => Ok((list.games.games, true)),
        Err(error) if busy => Err(CoreError::Unavailable(format!(
            "the match-history server is busy, and the client's own list failed: {error}"
        ))),
        Err(CoreError::Lcu(error)) if error.status().is_some_and(|status| status >= 500) => {
            Err(CoreError::Unavailable(error.to_string()))
        }
        Err(error) => {
            debug!(%error, "match history unavailable");
            Ok((Vec::new(), true))
        }
    }
}

/// A record's games from its places read one by one ([`read_places`]): every game that came, newest
/// first, and whether the history ended among them with every place before its end read; the last
/// failure when no game came and the history did not end.
fn record_places(
    (places, failure): (Vec<Place>, Option<CoreError>),
) -> Result<(Vec<Game>, bool), CoreError> {
    let end = places.iter().position(|place| *place == Place::End);
    let ended = end.is_some_and(|end| !places[..end].contains(&Place::Lost));
    let mut games: Vec<Game> = places
        .into_iter()
        .filter_map(|place| match place {
            Place::Entry(game, _) => game,
            Place::End | Place::Lost => None,
        })
        .collect();
    games.sort_by_key(|game| std::cmp::Reverse(game.game_creation));
    games.dedup_by_key(|game| game.game_id);
    match failure {
        Some(failure) if games.is_empty() && end.is_none() => Err(failure),
        _ => Ok((games, ended)),
    }
}

/// What paging the server's history for a record came to.
#[derive(Debug, PartialEq)]
enum Paged {
    /// The server answered: the games, and whether the history ended among them.
    Games(Vec<Game>, bool),
    /// The first page was refused as too busy: single games may still come.
    Busy,
    /// The shard has no server, or its first page failed: the client's own list stands in.
    NoServer,
}

/// Reads `fetch`'s pages ([`RECORD_PAGES`]) until `filled` says the games hold the form's window,
/// the history ends (a short page) or the pages run out. A page failing after the first keeps what
/// came before it.
async fn page_through<F, Fut>(mut fetch: F, filled: impl Fn(&[Game]) -> bool) -> Paged
where
    F: FnMut(u32, u32) -> Fut,
    Fut: Future<Output = Option<Result<sgp::Page, CoreError>>>,
{
    let mut games = Vec::new();
    for (begin, count) in RECORD_PAGES {
        match fetch(begin, count).await {
            Some(Ok(page)) => {
                let ended = (page.entries.len() as u32) < count;
                games.extend(page.entries.into_iter().flatten());
                if ended || filled(&games) {
                    return Paged::Games(games, ended);
                }
            }
            Some(Err(error)) if begin > 0 => {
                debug!(%error, "a further page of history failed; keeping the games before it");
                return Paged::Games(games, false);
            }
            Some(Err(CoreError::Unavailable(message))) => {
                debug!(%message, "the match-history server is busy, reading single games");
                return Paged::Busy;
            }
            Some(Err(error)) => {
                debug!(%error, "no match-history server, reading the client's own list");
                return Paged::NoServer;
            }
            None => return Paged::NoServer,
        }
    }
    Paged::Games(games, false)
}

/// The kind of game a queue is played as, for the form of the players in it: the catalog's word on
/// `queue_id`, else the mode the session names; `None` while neither says.
fn queue_focus(data: Option<&GameData>, queue_id: i64, game_mode: &str) -> Option<analysis::Focus> {
    let mode = queue_info(data, queue_id).map_or(game_mode, |queue| queue.game_mode.as_str());
    analysis::Focus::of(mode)
}

/// Each queue's kind of game in the connected client's catalog; empty before it arrives.
fn catalog_kinds(client: &Client) -> analysis::QueueKinds {
    lock(&client.data)
        .as_ref()
        .map(|data| data.kinds.clone())
        .unwrap_or_default()
}

/// Rejects anything that could change the meaning of the URL it is placed in.
fn segment(value: &str) -> Result<&str, CoreError> {
    let valid = !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if valid {
        Ok(value)
    } else {
        Err(CoreError::Invalid(format!("invalid id {value}")))
    }
}

/// Percent-encodes a query value (Riot IDs carry `#`, spaces and CJK).
fn query_value(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len() * 3);
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    mod bench_timing;

    use super::*;

    #[test]
    fn a_callout_is_one_message_unless_the_team_is_to_get_a_message_a_line() {
        let lines = [
            "winer 战绩鉴定".into(),
            "1L: 🦄 独角马|胜率55%|KDA3.5|战力7.2".into(),
        ];
        let block = ["winer 战绩鉴定\n1L: 🦄 独角马|胜率55%|KDA3.5|战力7.2"];
        let delivery = CalloutRule::default().delivery;
        assert_eq!(delivery, CalloutDelivery::Block, "one message by default");
        assert_eq!(callout_messages(&lines, Audience::Team, delivery), block);
        assert_eq!(
            callout_messages(&lines, Audience::Team, CalloutDelivery::Lines),
            lines
        );
        for delivery in [CalloutDelivery::Block, CalloutDelivery::Lines] {
            assert_eq!(
                callout_messages(&lines, Audience::Me, delivery),
                block,
                "shown to the user alone, always one message"
            );
        }
    }

    #[test]
    fn a_queue_says_what_kind_of_game_it_is_once_it_names_a_mode() {
        let queue = |game_mode: &str, ranked: bool| GameQueue {
            game_mode: game_mode.into(),
            is_ranked: ranked,
            ..GameQueue::default()
        };
        assert_eq!(gameflow_mode(&queue("", false)), None);
        assert_eq!(gameflow_mode(&queue("KIWI", false)), Some(Mode::Hextech));
        assert_eq!(gameflow_mode(&queue("CLASSIC", true)), Some(Mode::Ranked));
        let data = GameData {
            queues: vec![QueueInfo {
                id: 2400,
                name: "海克斯大乱斗".into(),
                game_mode: "KIWI".into(),
                ranked: false,
            }],
            ..GameData::default()
        };
        assert_eq!(
            queue_info(Some(&data), 2400).map(QueueInfo::mode),
            Some(Mode::Hextech)
        );
        assert_eq!(queue_info(Some(&data), 420), None);
    }

    #[test]
    fn only_the_local_player_has_a_second_history_path() {
        let (path, fallback) = history_paths("me", "me", 0, 20).unwrap();
        assert_eq!(
            path,
            "/lol-match-history/v1/products/lol/me/matches?begIndex=0&endIndex=19"
        );
        assert_eq!(
            fallback.as_deref(),
            Some(
                "/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex=19"
            )
        );
        let other = history_paths("other", "me", 20, 20).unwrap();
        assert_eq!(
            other,
            (
                "/lol-match-history/v1/products/lol/other/matches?begIndex=20&endIndex=39"
                    .to_owned(),
                None
            )
        );
        assert_eq!(history_paths("p", "", 0, 5).unwrap().1, None);
        assert!(history_paths("../x", "me", 0, 1).is_err());
    }

    #[test]
    fn ids_and_queries_cannot_escape_their_url_slot() {
        assert!(segment("0f1e-2d3c_4b").is_ok());
        assert!(segment("../lol-login").is_err());
        assert!(segment("a/b").is_err());
        assert!(segment("").is_err());
        assert_eq!(
            query_value("失了你#65740"),
            "%E5%A4%B1%E4%BA%86%E4%BD%A0%2365740"
        );
        assert_eq!(query_value("a b&c"), "a%20b%26c");
    }

    #[tokio::test]
    async fn patches_bump_the_revision_only_when_something_changed() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let mut events = service.subscribe();
        service.patch(Patch::Phase(Phase::Lobby));
        service.patch(Patch::Phase(Phase::Lobby));
        service.patch(Patch::Connection(Connection::AccessDenied));
        assert_eq!(service.snapshot().rev, 2);
        let Event::Update(first) = events.recv().await.unwrap() else {
            panic!("an update")
        };
        assert_eq!((first.rev, first.patch), (1, Patch::Phase(Phase::Lobby)));
        let Event::Update(second) = events.recv().await.unwrap() else {
            panic!("an update")
        };
        assert_eq!(second.rev, 2);
    }

    #[tokio::test]
    async fn a_connection_is_announced_after_its_player_and_its_phase() {
        let (credentials, _) = stand_in(vec![(PHASE.into(), r#""ChampSelect""#.into())]);
        let client = Client {
            lcu: Lcu::plain(&credentials).unwrap(),
            credentials,
            platform_id: "HN1".into(),
            data: Arc::default(),
            live: Arc::new(Mutex::new(Live::connected("me".into()))),
        };
        let dir = tempfile::tempdir().unwrap();
        let service = connected(&dir, client.clone());
        let mut events = service.subscribe();
        let summoner = Summoner {
            puuid: "me".into(),
            ..Summoner::default()
        };
        assert_eq!(
            service.announce(&client, summoner).await,
            Some(Phase::ChampSelect)
        );
        let mut patches = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let Event::Update(update) = event {
                patches.push(update.patch);
            }
        }
        let at = |wanted: fn(&Patch) -> bool| patches.iter().position(wanted);
        let me = at(|patch| matches!(patch, Patch::Me(Some(_))));
        let phase = at(|patch| matches!(patch, Patch::Phase(Phase::ChampSelect)));
        let connected =
            at(|patch| matches!(patch, Patch::Connection(Connection::Connected { .. })));
        assert!(
            me.is_some() && phase.is_some() && connected.is_some(),
            "{patches:?}"
        );
        // A window that sees `connected` has the phase already: the `None` before it was no idle client.
        assert!(me < phase && phase < connected, "{patches:?}");
    }

    #[tokio::test]
    async fn settings_changes_are_saved_and_announced() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let mut events = service.subscribe();
        let mut settings = service.settings();
        settings.automation.play_again = true;
        service.set_settings(settings.clone()).unwrap();
        assert_eq!(
            events.recv().await.unwrap(),
            Event::Settings(Box::new(settings.clone()))
        );
        assert_eq!(
            Service::new(dir.path().join("settings.json"), Handle::current()).settings(),
            settings
        );
    }

    #[tokio::test(start_paused = true)]
    async fn ready_check_phase_is_an_accept_trigger() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let client = quiet_client(Phase::Matchmaking);
        let mut settings = service.settings();
        settings.automation.accept.enabled = true;
        settings.automation.accept.delay_ms = 60_000;
        service.set_settings(settings).unwrap();

        service.on_phase(&client, Phase::ReadyCheck).await;

        assert!(
            lock(&client.live).accepting,
            "the phase is the reliable trigger even when the ready-check resource event is missed"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn an_old_accept_delay_cannot_block_or_accept_the_next_ready_check() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let client = quiet_client(Phase::Matchmaking);
        let mut settings = service.settings();
        settings.automation.accept.enabled = true;
        settings.automation.accept.delay_ms = 1_000;
        service.set_settings(settings.clone()).unwrap();

        service.on_phase(&client, Phase::ReadyCheck).await;
        let first = lock(&client.live).accept_generation;
        service.on_phase(&client, Phase::Matchmaking).await;
        assert!(
            !lock(&client.live).accepting,
            "leaving cancels the old delay"
        );

        settings.automation.accept.delay_ms = 2_000;
        service.set_settings(settings).unwrap();
        service.on_phase(&client, Phase::ReadyCheck).await;
        let second = lock(&client.live).accept_generation;
        assert_ne!(first, second, "each ReadyCheck has its own generation");
        assert!(
            lock(&client.live).accepting,
            "the next match gets its own delay"
        );

        tokio::time::advance(Duration::from_millis(1_000)).await;
        tokio::task::yield_now().await;
        assert!(
            lock(&client.live).accepting,
            "the stale first task cannot clear the second task"
        );
    }

    #[tokio::test]
    async fn going_back_to_the_lobby_follows_the_rule_as_it_stands_when_the_wait_ends() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let credentials = Credentials::new(1, "t");
        let gameflow = GameflowSession {
            phase: "EndOfGame".into(),
            game_data: crate::model::GameData {
                queue: GameQueue {
                    id: 2400,
                    game_mode: "KIWI".into(),
                    ..GameQueue::default()
                },
                ..crate::model::GameData::default()
            },
        };
        let client = Client {
            lcu: Lcu::new(&credentials).unwrap(),
            credentials,
            platform_id: String::new(),
            data: Arc::default(),
            live: Arc::new(Mutex::new(Live {
                phase: Phase::EndOfGame,
                gameflow: Some(gameflow),
                ..Live::default()
            })),
        };
        let mut settings = service.settings();
        settings.automation.play_again = true;
        service.set_settings(settings.clone()).unwrap();
        assert!(service.wants_play_again(&client));

        // Hextech ARAM taken out of the rule while the post-game screen waits.
        settings.automation.scopes.play_again = vec![Mode::Ranked, Mode::Normal];
        service.set_settings(settings.clone()).unwrap();
        assert!(!service.wants_play_again(&client));

        settings.automation.scopes.play_again.push(Mode::Hextech);
        service.set_settings(settings).unwrap();
        assert!(service.wants_play_again(&client));
        lock(&client.live).phase = Phase::Lobby;
        assert!(
            !service.wants_play_again(&client),
            "the user went back first"
        );
    }

    #[test]
    fn the_shard_is_chats_word_else_the_entitlements_issuers() {
        assert_eq!(platform_from("HN10", None).as_deref(), Some("HN10"));
        assert_eq!(
            platform_from("HN10", Some("http://gz100-bcs-internal.lol.qq.com:28088")).as_deref(),
            Some("HN10"),
            "chat's word first"
        );
        assert_eq!(
            platform_from("", Some("http://gz100-bcs-internal.lol.qq.com:28088")).as_deref(),
            Some("GZ100"),
            "chat had not said: the issuer names the shard"
        );
        assert_eq!(platform_from(" ", None), None);
    }

    /// A service holding `client` as its connection, going back to the lobby and claiming
    /// rewards after a game.
    fn after_game_service(dir: &std::path::Path, client: &Client) -> Service {
        let service = Service::new(dir.join("settings.json"), Handle::current());
        let mut settings = service.settings();
        settings.automation.play_again = true;
        settings.automation.claim_rewards = true;
        service.set_settings(settings).unwrap();
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(client.clone());
        service
    }

    /// The notices sent within `within`.
    async fn notices_within(
        events: &mut broadcast::Receiver<Event>,
        within: Duration,
    ) -> Vec<NoticeKind> {
        let mut kinds = Vec::new();
        let _ = tokio::time::timeout(within, async {
            loop {
                match events.recv().await {
                    Ok(Event::Notice(notice)) => kinds.push(notice.kind),
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
        })
        .await;
        kinds
    }

    #[tokio::test(start_paused = true)]
    async fn the_client_closing_after_a_game_is_no_failure_of_play_again_or_the_rewards() {
        // The owner's PC (2026-12-07 to 12-12, four times): the owner closed the client from the
        // post-game screen; both requests failed 9 s on, and the connection ended 2 s after.
        let dir = tempfile::tempdir().unwrap();
        let client = quiet_client(Phase::EndOfGame);
        let service = after_game_service(dir.path(), &client);
        let mut events = service.subscribe();

        service.play_again(&client);
        service.claim_rewards_by_rule(&client, true);
        let closing = service.clone();
        tokio::spawn(async move {
            sleep(AFTER_GAME_WAIT + Duration::from_millis(500)).await;
            *closing
                .inner
                .client
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        });
        let kinds = notices_within(&mut events, Duration::from_secs(30)).await;
        assert!(
            !kinds
                .iter()
                .any(|kind| matches!(kind, NoticeKind::Failed { .. })),
            "the client went: {kinds:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_failure_while_the_client_stays_is_still_told() {
        let dir = tempfile::tempdir().unwrap();
        let client = quiet_client(Phase::EndOfGame);
        let service = after_game_service(dir.path(), &client);
        let mut events = service.subscribe();

        service.play_again(&client);
        service.claim_rewards_by_rule(&client, true);
        let kinds = notices_within(&mut events, Duration::from_secs(30)).await;
        let failed: Vec<&str> = kinds
            .iter()
            .filter_map(|kind| match kind {
                NoticeKind::Failed { action, .. } => Some(action.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(failed.len(), 2, "{kinds:?}");
        assert!(failed.contains(&"playAgain") && failed.contains(&"claimRewards"));
    }

    #[tokio::test]
    async fn a_region_is_the_current_one_whatever_its_case() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        assert!(!service.is_current_platform("GZ100").await, "not connected");
        let mut client = quiet_client(Phase::None);
        client.platform_id = "GZ100".into();
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(client);
        assert!(service.is_current_platform("gz100").await);
        assert!(service.is_current_platform(" GZ100 ").await);
        assert!(!service.is_current_platform("HN1").await);
    }

    #[test]
    fn a_new_connection_takes_a_champ_select_it_finds_for_one_under_way() {
        let live = Live::connected("me".into());
        assert_eq!(live.me, "me");
        assert!(
            live.joined_champ_select,
            "what the client holds there may be the player's own (`loadout`)"
        );
        assert!(!Live::default().joined_champ_select);
    }

    #[tokio::test]
    async fn the_game_shows_every_teammate_its_champ_select_had_until_the_lobby() {
        const HIDDEN_PLAYER: &str = "00112233-4455-6677-8899-aabbccddeeff";
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let client = quiet_client(Phase::ChampSelect);
        let champ_select: ChampSelectSession = serde_json::from_value(json!({
            "gameId": 77,
            "queueId": 2400,
            "localPlayerCellId": 0,
            "myTeam": [
                {"cellId": 0, "puuid": "me", "championId": 11},
                {"cellId": 1, "puuid": "", "nameVisibilityType": "HIDDEN",
                 "obfuscatedPuuid": "8161549a-b004-36ec-1d01-c2a8024cf918", "championId": 12}
            ]
        }))
        .unwrap();
        service.on_champ_select(&client, Some(champ_select));
        // Champ select ends and the game loads, its session missing the hidden teammate.
        service.on_champ_select(&client, None);
        lock(&client.live).phase = Phase::InProgress;
        let game: GameflowSession = serde_json::from_value(json!({
            "phase": "InProgress",
            "gameData": {
                "gameId": 77,
                "queue": {"id": 2400, "gameMode": "KIWI"},
                "teamOne": [{"puuid": "me", "championId": 11}],
                "teamTwo": [{"puuid": "foe", "championId": 20}]
            }
        }))
        .unwrap();
        service.on_gameflow(&client, Some(game));
        let teams = service.snapshot().game.expect("the game's view").teams;
        let puuids: Vec<Vec<Option<&str>>> = teams
            .iter()
            .map(|team| team.iter().map(|seat| seat.puuid.as_deref()).collect())
            .collect();
        assert_eq!(
            puuids,
            [vec![Some("me"), Some(HIDDEN_PLAYER)], vec![Some("foe")]]
        );

        service.on_phase(&client, Phase::Lobby).await;
        let live = lock(&client.live);
        assert!(live.champ_select_team.is_none() && live.gameflow.is_none());
    }

    /// A connection whose client never answers (port 1): enough for what the views do with the
    /// state they are handed.
    pub(super) fn quiet_client(phase: Phase) -> Client {
        let credentials = Credentials::new(1, "t");
        Client {
            lcu: Lcu::new(&credentials).unwrap(),
            credentials,
            platform_id: String::new(),
            data: Arc::default(),
            live: Arc::new(Mutex::new(Live {
                phase,
                me: "me".into(),
                ..Live::default()
            })),
        }
    }

    // Champ select automation.

    fn aram_bench_json(held: i64, bench: &[i64]) -> serde_json::Value {
        json!({
            "gameId": 7,
            "queueId": 450,
            "localPlayerCellId": 0,
            "benchEnabled": true,
            "myTeam": [{"cellId": 0, "championId": held}],
            "benchChampions": bench
                .iter()
                .map(|champion| json!({"championId": champion}))
                .collect::<Vec<_>>()
        })
    }

    fn aram_bench(held: i64, bench: &[i64]) -> ChampSelectSession {
        serde_json::from_value(aram_bench_json(held, bench)).unwrap()
    }

    /// An ARAM champ select's client that refuses every request at once (`Lcu::refusing`).
    fn bench_client(session: ChampSelectSession) -> Client {
        bench_client_on(Credentials::new(1, "t"), false, session)
    }

    /// An ARAM champ select's client: at `credentials`, over plain HTTP when `plain` (a stand-in),
    /// else refusing every request at once.
    fn bench_client_on(
        credentials: Credentials,
        plain: bool,
        session: ChampSelectSession,
    ) -> Client {
        Client {
            lcu: if plain {
                Lcu::plain(&credentials).unwrap()
            } else {
                Lcu::refusing(&credentials).unwrap()
            },
            credentials,
            platform_id: String::new(),
            data: Arc::new(Mutex::new(Some(Arc::new(GameData {
                queues: vec![QueueInfo {
                    id: 450,
                    name: "极地大乱斗".into(),
                    game_mode: "ARAM".into(),
                    ranked: false,
                }],
                ..GameData::default()
            })))),
            live: Arc::new(Mutex::new(Live {
                phase: Phase::ChampSelect,
                champ_select: Some(session),
                ..Live::default()
            })),
        }
    }

    fn wishlist(service: &Service, champions: &[i64]) {
        let mut settings = service.settings();
        settings.automation.bench.enabled = true;
        settings.automation.bench.champions = champions.to_vec();
        service.set_settings(settings).unwrap();
    }

    /// The stand-in [`bench_client`] is on refuses every request at once, also on a paused clock:
    /// there a request that waits on the network lets the clock run on to its next timer, up to
    /// the connect's 3 s timeout, at every wait. A port nothing listens on is such a request: it
    /// took 85 s of the 120 s of the test below on Linux, and all of them on Windows, which gives
    /// up on a refused connect after about two seconds (CI, 2026-12-19).
    #[tokio::test(start_paused = true)]
    async fn the_refusing_stand_in_fails_every_request_at_once() {
        let lcu = Lcu::refusing(&Credentials::new(1, "t")).unwrap();
        let start = tokio::time::Instant::now();
        for _ in 0..bench::PER_CHAMPION {
            let error = lcu
                .post("/lol-champ-select/v1/session/bench/swap/10", &json!({}))
                .await
                .unwrap_err();
            assert!(error.is_unreachable(), "{error}");
        }
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_wishlist_swap_retries_without_waiting_for_another_session_event() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        wishlist(&service, &[10]);
        let client = bench_client(aram_bench(99, &[10]));
        let mut events = service.subscribe();

        let started = tokio::time::Instant::now();
        service.on_champ_select(&client, Some(aram_bench(99, &[10])));
        let failed = tokio::time::timeout(Duration::from_secs(120), async {
            loop {
                if let Ok(Event::Notice(notice)) = events.recv().await {
                    return notice.kind;
                }
            }
        })
        .await
        .ok();
        assert!(
            matches!(failed, Some(NoticeKind::Failed { ref action, .. }) if action == "swap"),
            "the stand-in client keeps refusing the swap: {failed:?}"
        );
        assert!(
            started.elapsed() >= bench::COOLDOWN + bench::BURST,
            "tried past the bench's hold, not one burst: {:?}",
            started.elapsed()
        );
        let live = lock(&client.live);
        assert!(
            live.bench.given_up(10),
            "given up on while it stays on the bench"
        );
        assert_eq!(live.bench_pending, None);
    }

    #[test]
    fn a_pending_automatic_upgrade_is_not_mistaken_for_a_manual_choice() {
        let pending = BenchPending {
            game_id: 7,
            champion: 10,
            held_before: 20,
            generation: 2,
            player: false,
        };
        let mut live = Live {
            bench_game_id: Some(7),
            automatic_bench: Some(20),
            bench_pending: Some(pending),
            bench_generation: pending.generation,
            bench_sent_generation: Some(pending.generation),
            ..Live::default()
        };

        assert_eq!(live.observe_bench(&aram_bench(10, &[20])), Some(10));

        assert!(!live.bench_yielded);
        assert_eq!(live.automatic_bench, Some(10));
        assert_eq!(live.bench_pending, None, "the stream settled the request");
        assert_eq!(live.observe_bench(&aram_bench(10, &[20])), None);
    }

    #[tokio::test]
    async fn a_manual_bench_choice_stops_wishlist_swaps_for_the_rest_of_the_champ_select() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        wishlist(&service, &[10, 20]);
        let client = bench_client(aram_bench(20, &[10, 42]));
        {
            let mut live = lock(&client.live);
            // The preceding automatic swap took 20. The next session says the player then chose 42
            // themselves, putting 20 back on the bench while the still-better wish 10 is available.
            live.bench_game_id = Some(7);
            live.automatic_bench = Some(20);
        }

        service.on_champ_select(&client, Some(aram_bench(42, &[10, 20])));

        let live = lock(&client.live);
        assert!(live.bench_yielded, "the manual change is remembered");
        assert_eq!(
            live.bench_pending, None,
            "after the player replaces an automatically taken champion, their manual choice wins"
        );
    }

    /// A stand-in for the client whose session answers `before` to its first `reads` reads, then
    /// `after`; every bench swap answers OK. Keeps how many reads and swaps were asked for.
    fn bench_stand_in(
        reads: usize,
        before: String,
        after: String,
    ) -> (Credentials, Arc<Mutex<(usize, usize)>>) {
        bench_stand_in_counting(reads, before, after, false)
    }

    /// `bench_stand_in`; with `session_only`, only reads of the session count, and any other path
    /// answers `{}`.
    fn bench_stand_in_counting(
        reads: usize,
        before: String,
        after: String,
        session_only: bool,
    ) -> (Credentials, Arc<Mutex<(usize, usize)>>) {
        use std::io::{BufRead as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let credentials = Credentials::new(listener.local_addr().unwrap().port(), "t");
        let counts = Arc::new(Mutex::new((0, 0)));
        let seen = counts.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                if reader.read_line(&mut request).unwrap_or(0) == 0 {
                    continue;
                }
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                        break;
                    }
                }
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let body = if path.contains("/bench/swap/") {
                    lock(&seen).1 += 1;
                    "{}".to_owned()
                } else if session_only && path != CHAMP_SELECT {
                    "{}".to_owned()
                } else {
                    let mut seen = lock(&seen);
                    seen.0 += 1;
                    if seen.0 <= reads {
                        before.clone()
                    } else {
                        after.clone()
                    }
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (credentials, counts)
    }

    #[tokio::test]
    async fn a_swap_the_bench_cooldown_holds_back_is_tried_until_it_lands() {
        // The owner's PC (2026-12-11): four swaps over 2 s answered OK and moved nothing, and the
        // owner's own click 0.7 s later took the champion. Here the bench moves after 15 reads.
        let (credentials, counts) = bench_stand_in(
            4,
            aram_bench_json(99, &[10]).to_string(),
            aram_bench_json(10, &[99]).to_string(),
        );
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        wishlist(&service, &[10]);
        let client = bench_client_on(credentials, true, aram_bench(99, &[10]));
        let mut events = service.subscribe();

        // As the client's session event comes: the bench seen first, then the automation.
        service.on_champ_select(&client, Some(aram_bench(99, &[10])));
        let swapped = next_notice(&mut events).await;
        assert!(
            matches!(swapped, Some(NoticeKind::Swapped { champion_id: 10 })),
            "{swapped:?}"
        );
        assert!(
            lock(&counts).1 > 4,
            "more than the first burst was asked for"
        );
        assert_eq!(lock(&client.live).automatic_bench, Some(10));
    }

    #[tokio::test]
    async fn a_session_sent_before_a_confirmed_swap_landed_is_not_taken_for_a_choice_made_by_hand()
    {
        let (credentials, asked) = stand_in(vec![
            (
                "/lol-champ-select/v1/session/bench/swap/10".into(),
                "{}".into(),
            ),
            (
                CHAMP_SELECT.into(),
                aram_bench_json(10, &[99, 20]).to_string(),
            ),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        // A second wish on the bench: the session kept, older than the swap read back, must not
        // send winer after it.
        wishlist(&service, &[10, 20]);
        let client = bench_client_on(credentials, true, aram_bench(99, &[10, 20]));
        let mut events = service.subscribe();

        // As the client sends it: the champ select's first session.
        service.on_champ_select(&client, Some(aram_bench(99, &[10, 20])));
        let swapped = next_notice(&mut events).await;
        assert!(
            matches!(swapped, Some(NoticeKind::Swapped { champion_id: 10 })),
            "{swapped:?}"
        );
        // The stream then brings a session sent before the swap landed: 99 still in hand.
        service.on_champ_select(&client, Some(aram_bench(99, &[10, 20])));
        {
            let live = lock(&client.live);
            assert!(!live.bench_yielded, "the player did nothing");
            assert_eq!(live.bench_pending, None, "neither 10 again nor 20");
        }
        service.on_champ_select(&client, Some(aram_bench(10, &[99, 20])));
        assert!(!lock(&client.live).bench_yielded);
        // Then the player takes 42 themselves.
        service.on_champ_select(&client, Some(aram_bench(42, &[10, 99, 20])));
        let live = lock(&client.live);
        assert!(live.bench_yielded, "now the change is the player's");
        assert_eq!(live.bench_pending, None);
        let swaps = lock(&asked)
            .iter()
            .filter(|path| path.contains("/bench/swap/"))
            .count();
        assert_eq!(swaps, 1, "one swap asked for");
    }

    /// An ARAM champ select with champion cards, in `phase`.
    fn cards_bench(held: i64, bench: &[i64], phase: &str) -> ChampSelectSession {
        let mut session = aram_bench_json(held, bench);
        session["allowSubsetChampionPicks"] = json!(true);
        session["timer"] = json!({
            "phase": phase,
            "adjustedTimeLeftInPhase": 30_000,
            "totalTimeInPhase": 30_000,
        });
        serde_json::from_value(session).unwrap()
    }

    #[tokio::test]
    async fn a_better_wish_coming_onto_the_bench_is_gone_for_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        wishlist(&service, &[10, 20]);
        let client = bench_client(aram_bench(99, &[20]));
        service.on_champ_select(&client, Some(aram_bench(99, &[20])));
        assert_eq!(
            lock(&client.live)
                .bench_pending
                .map(|pending| pending.champion),
            Some(20)
        );
        service.on_champ_select(&client, Some(aram_bench(99, &[20, 10])));
        assert_eq!(
            lock(&client.live)
                .bench_pending
                .map(|pending| pending.champion),
            Some(10),
            "not after 20's swap is done"
        );
    }

    #[tokio::test]
    async fn a_card_picked_while_the_cards_are_revealed_is_no_choice_against_the_wishlist() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        wishlist(&service, &[10]);
        let client = bench_client(cards_bench(0, &[], "BAN_PICK"));
        service.on_champ_select(&client, Some(cards_bench(0, &[], "BAN_PICK")));
        service.on_champ_select(&client, Some(cards_bench(30, &[31], "BAN_PICK")));
        service.on_champ_select(&client, Some(cards_bench(31, &[30], "BAN_PICK")));
        assert!(
            !lock(&client.live).bench_yielded,
            "switching between the player's own cards"
        );
        service.on_champ_select(&client, Some(cards_bench(31, &[30], "FINALIZATION")));
        service.on_champ_select(&client, Some(cards_bench(32, &[30, 31], "FINALIZATION")));
        assert!(
            lock(&client.live).bench_yielded,
            "a change once the bench is open is the player's"
        );
    }

    /// `cards_bench` with `left_ms` left in the phase.
    fn cards_bench_left(held: i64, bench: &[i64], phase: &str, left_ms: i64) -> ChampSelectSession {
        let mut session = cards_bench(held, bench, phase);
        session.timer.adjusted_time_left_in_phase = left_ms;
        session.timer.total_time_in_phase = left_ms;
        session
    }

    #[tokio::test(start_paused = true)]
    async fn the_reveal_ending_gives_up_no_wish_and_finalization_asks_for_it_again() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        wishlist(&service, &[10]);
        let reveal = cards_bench_left(99, &[10], "BAN_PICK", 5_000);
        let client = bench_client(reveal.clone());
        let mut events = service.subscribe();
        service.on_champ_select(&client, Some(reveal));
        let ended = tokio::time::timeout(Duration::from_secs(30), async {
            while lock(&client.live).bench_pending.is_some() {
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await;
        assert!(ended.is_ok(), "the reveal's last second ends the requests");
        assert!(!lock(&client.live).bench.given_up(10));
        assert!(
            !matches!(events.try_recv(), Ok(Event::Notice(_))),
            "no failure told"
        );
        let open = cards_bench_left(99, &[10], "FINALIZATION", 30_000);
        service.on_champ_select(&client, Some(open));
        assert_eq!(
            lock(&client.live)
                .bench_pending
                .map(|pending| pending.champion),
            Some(10)
        );
    }

    #[test]
    fn an_earlier_request_landing_after_a_better_wish_took_its_place_is_winers_swap() {
        let mut live = Live::default();
        live.observe_bench(&aram_bench(99, &[20]));
        live.bench.tried(20, tokio::time::Instant::now(), false);
        let better = BenchPending {
            game_id: 7,
            champion: 10,
            held_before: 99,
            generation: live.bench_generation.wrapping_add(1),
            player: false,
        };
        live.bench_generation = better.generation;
        live.bench_pending = Some(better);

        let told = live.observe_bench(&aram_bench(20, &[10, 99]));

        assert_eq!(told, Some(20), "told, since no task will");
        assert!(!live.bench_yielded);
        assert_eq!(live.automatic_bench, Some(20));
        assert_eq!(live.bench_pending, Some(better), "10 is still asked for");
        assert_eq!(live.observe_bench(&aram_bench(20, &[10, 99])), None);
        assert!(!live.bench_yielded, "nor the sessions after it");
    }

    #[tokio::test]
    async fn a_swap_the_event_stream_shows_first_leaves_the_players_swap_back_theirs() {
        let (credentials, asked) = stand_in(vec![
            (
                "/lol-champ-select/v1/session/bench/swap/10".into(),
                "{}".into(),
            ),
            // The read back is slower than the stream here.
            (CHAMP_SELECT.into(), aram_bench_json(99, &[10]).to_string()),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        wishlist(&service, &[10]);
        let client = bench_client_on(credentials, true, aram_bench(99, &[10]));
        let mut events = service.subscribe();
        service.on_champ_select(&client, Some(aram_bench(99, &[10])));
        let asked_once = tokio::time::timeout(Duration::from_secs(5), async {
            while !lock(&asked)
                .iter()
                .any(|path| path.contains("/bench/swap/10"))
            {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
        assert!(asked_once.is_ok());
        service.on_champ_select(&client, Some(aram_bench(10, &[99])));
        let swapped = next_notice(&mut events).await;
        assert!(
            matches!(swapped, Some(NoticeKind::Swapped { champion_id: 10 })),
            "{swapped:?}"
        );
        assert_eq!(
            lock(&client.live).bench_landed,
            None,
            "the stream showed it"
        );
        // The player takes 99 back once their own hold has passed.
        service.on_champ_select(&client, Some(aram_bench(99, &[10])));
        assert!(lock(&client.live).bench_yielded, "their choice");
    }

    #[tokio::test]
    async fn the_last_request_allowed_landing_is_no_failure() {
        // The first read of the session says not yet; every read after it shows 10 in hand.
        let (credentials, counts) = bench_stand_in_counting(
            1,
            aram_bench_json(99, &[10]).to_string(),
            aram_bench_json(10, &[99]).to_string(),
            true,
        );
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        wishlist(&service, &[10]);
        let session = aram_bench(99, &[10]);
        let client = bench_client_on(credentials, true, session.clone());
        let mut events = service.subscribe();
        {
            // 10 came 3 s ago, its thick requests are under way, and two are left this champ
            // select.
            let mut live = lock(&client.live);
            let now = tokio::time::Instant::now();
            let came = now.checked_sub(bench::COOLDOWN).unwrap();
            live.bench.observe(&session, came);
            for _ in 0..bench::PER_SELECT - 3 {
                live.bench.tried(50, came, false);
            }
            live.bench.tried(
                10,
                now.checked_sub(Duration::from_millis(100)).unwrap(),
                false,
            );
        }
        service.on_champ_select(&client, Some(session));
        let told = next_notice(&mut events).await;
        assert!(
            matches!(told, Some(NoticeKind::Swapped { champion_id: 10 })),
            "{told:?}"
        );
        assert_eq!(lock(&counts).1, 2, "the two requests left");
        assert!(!lock(&client.live).bench_yielded);
    }

    #[tokio::test]
    async fn a_session_showing_the_swap_landed_and_a_better_wish_lets_the_swap_be_told_first() {
        let (credentials, asked) = stand_in(vec![
            (
                "/lol-champ-select/v1/session/bench/swap/20".into(),
                "{}".into(),
            ),
            (
                "/lol-champ-select/v1/session/bench/swap/10".into(),
                "{}".into(),
            ),
            (CHAMP_SELECT.into(), aram_bench_json(99, &[20]).to_string()),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        wishlist(&service, &[10, 20]);
        let client = bench_client_on(credentials, true, aram_bench(99, &[20]));
        let mut events = service.subscribe();
        service.on_champ_select(&client, Some(aram_bench(99, &[20])));
        let asked_once = tokio::time::timeout(Duration::from_secs(5), async {
            while !lock(&asked)
                .iter()
                .any(|path| path.contains("/bench/swap/20"))
            {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
        assert!(asked_once.is_ok());
        // 20 landed, and a teammate's reroll put 10 on the bench.
        service.on_champ_select(&client, Some(aram_bench(20, &[10, 99])));
        let swapped = next_notice(&mut events).await;
        assert!(
            matches!(swapped, Some(NoticeKind::Swapped { champion_id: 20 })),
            "{swapped:?}"
        );
        let next = tokio::time::timeout(Duration::from_secs(5), async {
            while !lock(&asked)
                .iter()
                .any(|path| path.contains("/bench/swap/10"))
            {
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
        assert!(next.is_ok(), "then 10 goes at once");
        assert!(!lock(&client.live).bench_yielded);
    }

    #[tokio::test]
    async fn the_players_own_bench_click_is_tried_until_it_lands() {
        // The plugin lifts the bench's cooldown off the client's page, so the player may click a
        // champion still held: one request answered OK and moved nothing.
        let (credentials, counts) = bench_stand_in(
            3,
            aram_bench_json(99, &[10]).to_string(),
            aram_bench_json(10, &[99]).to_string(),
        );
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let client = bench_client_on(credentials, true, aram_bench(99, &[10]));
        service.on_champ_select(&client, Some(aram_bench(99, &[10])));
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(client.clone());

        service.bench_swap(10).await.unwrap();
        let landed = tokio::time::timeout(Duration::from_secs(10), async {
            while lock(&client.live).bench_pending.is_some() {
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await;
        assert!(landed.is_ok(), "the follow-ups ended");
        assert!(lock(&counts).1 > 1, "asked again: {:?}", lock(&counts));
        assert!(
            lock(&client.live).bench_yielded,
            "the player's choice: no wishlist swaps after it"
        );
    }

    #[tokio::test]
    async fn a_choice_made_by_hand_before_any_automatic_swap_wins_too() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        wishlist(&service, &[10, 20]);
        let client = bench_client(aram_bench(0, &[]));
        // Dealt 20 at the start: nothing better on the bench.
        service.on_champ_select(&client, Some(aram_bench(0, &[])));
        service.on_champ_select(&client, Some(aram_bench(20, &[])));
        assert_eq!(lock(&client.live).bench_pending, None);
        assert!(
            !lock(&client.live).bench_yielded,
            "the deal is not the player's choice"
        );
        // The player rerolls: 42 in hand, 20 on the bench.
        service.on_champ_select(&client, Some(aram_bench(42, &[20])));
        let live = lock(&client.live);
        assert!(live.bench_yielded, "the reroll is the player's choice");
        assert_eq!(live.bench_pending, None, "20 is not taken back");
    }

    #[tokio::test]
    async fn the_champion_dealt_first_is_still_upgraded_from_the_bench() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        wishlist(&service, &[10]);
        let client = bench_client(aram_bench(0, &[]));
        service.on_champ_select(&client, Some(aram_bench(0, &[10])));
        assert_eq!(
            lock(&client.live).bench_pending,
            None,
            "no swap before the player holds a champion"
        );
        service.on_champ_select(&client, Some(aram_bench(42, &[10])));
        let live = lock(&client.live);
        assert!(!live.bench_yielded, "dealt 42: not the player's choice");
        assert_eq!(
            live.bench_pending
                .map(|pending| (pending.champion, pending.held_before)),
            Some((10, 42))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn failed_session_reads_do_not_confirm_an_action() {
        let client = quiet_client(Phase::ChampSelect);
        let action = ChampAction {
            action_id: 3,
            champion_id: 86,
            step: Step::Ban,
        };
        assert!(completed(&client.lcu, &action).await.is_err());
    }

    /// A service set to ban 804 in ranked games only, as the user who reported the missing ban had.
    fn ranked_banner(dir: &tempfile::TempDir) -> Service {
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let mut settings = service.settings();
        settings.automation.ban.enabled = true;
        settings.automation.ban.champions.any = vec![804];
        settings.automation.scopes.ban = vec![Mode::Ranked];
        service.set_settings(settings).unwrap();
        service
    }

    fn ranked_catalog() -> Option<Arc<GameData>> {
        Some(Arc::new(GameData {
            queues: vec![QueueInfo {
                id: 420,
                name: "单双排".into(),
                game_mode: "CLASSIC".into(),
                ranked: true,
            }],
            ..GameData::default()
        }))
    }

    /// A ranked champ select (queue 420, game 7) in `phase`, the local player's ban in progress.
    fn ranked_ban_turn(phase: &str) -> ChampSelectSession {
        serde_json::from_value(json!({
            "gameId": 7,
            "queueId": 420,
            "localPlayerCellId": 0,
            "timer": {"phase": phase},
            "myTeam": [{"cellId": 0, "assignedPosition": "bottom"}],
            "actions": [[{"id": 3, "actorCellId": 0, "type": "ban", "isInProgress": true}]]
        }))
        .unwrap()
    }

    /// The next thing winer tells the user, if it does within ten seconds.
    async fn next_notice(events: &mut broadcast::Receiver<Event>) -> Option<NoticeKind> {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match events.recv().await {
                    Ok(Event::Notice(notice)) => return Some(notice.kind),
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => return None,
                }
            }
        })
        .await
        .ok()
        .flatten()
    }

    fn is_ban_attempt(notice: Option<&NoticeKind>) -> bool {
        matches!(notice, Some(NoticeKind::Failed { action, .. }) if action == "ban")
    }

    /// The ranked ban that never came (reported 2026-11-18): the champion lists were asked for
    /// once a champ select, while planning, and the ban phase went by them; with nothing listed as
    /// bannable then, or a list without the user's champion, every candidate was passed over
    /// without a word. The client on port 1 never answers, so the ban phase's own lists come back
    /// unknown and the ban is tried, and refused.
    #[tokio::test]
    async fn the_ban_phase_does_not_go_by_the_lists_asked_for_while_planning() {
        for planning_bannable in [vec![], vec![1]] {
            let dir = tempfile::tempdir().unwrap();
            let service = ranked_banner(&dir);
            let client = quiet_client(Phase::ChampSelect);
            *lock(&client.data) = ranked_catalog();
            {
                let mut live = lock(&client.live);
                live.champ_select = Some(ranked_ban_turn("BAN_PICK"));
                live.available = Some((
                    ListsFor::of(&ranked_ban_turn("PLANNING")),
                    Some(Availability {
                        pickable: Some([804].into()),
                        bannable: Some(planning_bannable.iter().copied().collect()),
                    }),
                ));
            }
            let mut events = service.subscribe();
            service.automate(&client);
            let notice = next_notice(&mut events).await;
            assert!(
                is_ban_attempt(notice.as_ref()),
                "planning listed {planning_bannable:?} as bannable: {notice:?}"
            );
        }
    }

    /// Planning's lists can come back after the ban phase has asked for its own: they are dropped,
    /// and only the answer awaited is kept.
    #[test]
    fn a_late_answer_for_an_earlier_phase_is_dropped() {
        let planning = ListsFor::of(&ranked_ban_turn("PLANNING"));
        let ban_pick = ListsFor::of(&ranked_ban_turn("BAN_PICK"));
        let lists = |bannable: &[i64]| Availability {
            pickable: None,
            bannable: Some(bannable.iter().copied().collect()),
        };
        let mut live = Live {
            available: Some((ban_pick.clone(), None)),
            ..Live::default()
        };
        live.keep_lists(&planning, lists(&[]));
        assert!(
            matches!(&live.available, Some((asked, None)) if *asked == ban_pick),
            "still waiting for the ban phase's lists"
        );
        live.keep_lists(&ban_pick, lists(&[804]));
        assert!(matches!(
            &live.available,
            Some((asked, Some(lists)))
                if *asked == ban_pick && lists.bannable == Some([804].into())
        ));
    }

    /// Before the catalog has the queue, the gameflow session says what kind of game it is, so a
    /// ban scoped to ranked games acts in one all the same.
    #[tokio::test]
    async fn a_ban_scoped_to_ranked_acts_before_the_catalog_names_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        let service = ranked_banner(&dir);
        let client = quiet_client(Phase::ChampSelect);
        {
            let mut live = lock(&client.live);
            live.gameflow = Some(GameflowSession {
                phase: "ChampSelect".into(),
                game_data: crate::model::GameData {
                    queue: GameQueue {
                        id: 420,
                        game_mode: "CLASSIC".into(),
                        is_ranked: true,
                        ..GameQueue::default()
                    },
                    ..crate::model::GameData::default()
                },
            });
            live.champ_select = Some(ranked_ban_turn("BAN_PICK"));
        }
        let mut events = service.subscribe();
        service.automate(&client);
        let notice = next_notice(&mut events).await;
        assert!(is_ban_attempt(notice.as_ref()), "{notice:?}");
    }

    fn fetched(focus: Option<analysis::Focus>) -> PlayerEntry {
        PlayerEntry::Ready(
            Arc::new(PlayerRecord {
                as_of: None,
                summoner: Summoner::default(),
                ranked: None,
                games: Vec::new(),
                focus,
                complete: false,
            }),
            Some(Fetched::at(Instant::now())),
        )
    }

    fn generation(players: &HashMap<String, PlayerEntry>) -> Option<u64> {
        match players.get("p") {
            Some(PlayerEntry::Loading { generation, .. }) => Some(*generation),
            _ => None,
        }
    }

    /// One request per focus at a time; a request for another focus takes over, and whichever of
    /// the two answers first, only the newer one's answer is kept.
    #[test]
    fn only_the_request_awaited_writes_its_answer() {
        let kinds = analysis::QueueKinds::default();
        let rift = analysis::Focus::of("CLASSIC");
        let aram = analysis::Focus::of("ARAM");
        let mut players = HashMap::new();
        assert!(begin_load(&mut players, "p", rift.as_ref(), &kinds, 1));
        assert!(
            !begin_load(&mut players, "p", rift.as_ref(), &kinds, 2),
            "the same focus is out already"
        );
        assert_eq!(generation(&players), Some(1));
        assert!(
            begin_load(&mut players, "p", aram.as_ref(), &kinds, 3),
            "another focus takes over"
        );
        assert_eq!(generation(&players), Some(3));

        // The older answer comes first: dropped, the newer one still awaited.
        assert!(!finish_load(
            &mut players,
            "p",
            1,
            fetched(rift.clone()),
            true
        ));
        assert_eq!(generation(&players), Some(3));
        assert!(finish_load(
            &mut players,
            "p",
            3,
            fetched(aram.clone()),
            true
        ));
        assert!(matches!(
            players.get("p"),
            Some(PlayerEntry::Ready(record, _)) if record.focus == aram
        ));

        // The newer answer comes first: the older one, arriving late, changes nothing.
        let mut players = HashMap::new();
        begin_load(&mut players, "p", rift.as_ref(), &kinds, 4);
        begin_load(&mut players, "p", aram.as_ref(), &kinds, 5);
        assert!(finish_load(
            &mut players,
            "p",
            5,
            fetched(aram.clone()),
            true
        ));
        assert!(!finish_load(&mut players, "p", 4, fetched(rift), true));
        assert!(matches!(
            players.get("p"),
            Some(PlayerEntry::Ready(record, _)) if record.focus == aram
        ));
    }

    /// A record the history cache could not confirm with the server (busy, or no token) is shown
    /// with what is kept, and asked for again as soon as a failure is; a confirmed one is kept for
    /// [`PLAYER_TTL`].
    #[test]
    fn a_record_the_server_did_not_confirm_is_asked_for_again_as_a_failure_is() {
        let kinds = analysis::QueueKinds::default();
        let record = |as_of| {
            Arc::new(PlayerRecord {
                as_of,
                summoner: Summoner::default(),
                ranked: None,
                games: Vec::new(),
                focus: None,
                complete: true,
            })
        };
        let now = Instant::now();
        // Loaded FAILED_PLAYER_TTL ago, without moving an `Instant` back (on Windows that is
        // `None` on a PC up for less).
        let earlier = |entry: PlayerEntry| match entry {
            PlayerEntry::Ready(record, Some(fetched)) => PlayerEntry::Ready(
                record,
                Some(Fetched {
                    older: fetched.older + FAILED_PLAYER_TTL,
                    ..fetched
                }),
            ),
            _ => unreachable!("a record just loaded"),
        };
        let mut players = HashMap::from([
            (
                "confirmed".to_owned(),
                earlier(PlayerEntry::loaded(record(None), now)),
            ),
            (
                "kept".to_owned(),
                earlier(PlayerEntry::loaded(record(Some(1_000)), now)),
            ),
            (
                "just".to_owned(),
                PlayerEntry::loaded(record(Some(1_000)), now),
            ),
        ]);
        assert!(!begin_load(&mut players, "confirmed", None, &kinds, 1));
        assert!(
            begin_load(&mut players, "kept", None, &kinds, 2),
            "unconfirmed, asked again"
        );
        assert!(
            !begin_load(&mut players, "just", None, &kinds, 3),
            "not before a failure would be"
        );
    }

    /// A record is aged by adding to its age, never by moving its `Instant` back: on Windows an
    /// `Instant` counts from boot, and one moved back further than the PC has been up is `None`
    /// (CI's new machine, 2026-12-19: an unconfirmed record was taken as fresh for ten minutes).
    /// No `Instant` can be moved back by these ages, on any platform.
    #[test]
    fn a_records_age_does_not_depend_on_how_long_the_pc_has_been_up() {
        let now = Instant::now();
        let later = now + Duration::from_secs(1);
        assert_eq!(Fetched::at(now).age(later), Duration::from_secs(1));
        assert_eq!(
            Fetched::at(now).aged(Duration::MAX, now).age(later),
            Duration::MAX
        );
        let old = Fetched::at(now).aged(PLAYER_TTL, now);
        assert_eq!(
            old.aged(NEWEST_TTL, now).age(now),
            PLAYER_TTL,
            "aging never makes a record younger"
        );
        assert_eq!(
            Fetched::at(now).aged(NEWEST_TTL, later).age(later),
            NEWEST_TTL,
            "aged to the window's freshness as of when it is aged"
        );
        let unconfirmed = Arc::new(PlayerRecord {
            as_of: Some(1_000),
            summoner: Summoner::default(),
            ranked: None,
            games: Vec::new(),
            focus: None,
            complete: true,
        });
        assert!(matches!(
            PlayerEntry::loaded(unconfirmed, now),
            PlayerEntry::Ready(_, Some(fetched))
                if fetched.age(now) == PLAYER_TTL - FAILED_PLAYER_TTL
        ));
    }

    /// An answer for an account signed out since removes only its own request's mark.
    #[test]
    fn a_signed_out_answer_clears_only_its_own_request() {
        let kinds = analysis::QueueKinds::default();
        let rift = analysis::Focus::of("CLASSIC");
        let mut players = HashMap::new();
        begin_load(&mut players, "p", rift.as_ref(), &kinds, 1);
        begin_load(&mut players, "p", None, &kinds, 2);
        assert!(!finish_load(&mut players, "p", 1, fetched(None), false));
        assert_eq!(
            generation(&players),
            Some(2),
            "the newer request is still out"
        );
        assert!(!finish_load(&mut players, "p", 2, fetched(None), false));
        assert!(!players.contains_key("p"), "its own mark goes");
    }

    /// A retry asks again only for a record that failed; one that loaded is left alone.
    #[tokio::test]
    async fn only_a_failed_record_is_asked_for_again() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        assert!(matches!(
            service.retry_player("p"),
            Err(CoreError::NotConnected)
        ));
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(quiet_client(Phase::Lobby));
        assert!(service.retry_player("../x").is_err());
        lock(&service.inner.players).insert(
            "failed".into(),
            PlayerEntry::Failed("no".into(), Instant::now()),
        );
        service.retry_player("failed").unwrap();
        assert!(matches!(
            lock(&service.inner.players).get("failed"),
            Some(PlayerEntry::Loading { .. })
        ));
        service.retry_player("unknown").unwrap();
        assert!(
            lock(&service.inner.players).get("unknown").is_none(),
            "nothing was asked for a player never read"
        );
    }

    #[tokio::test]
    async fn a_burst_of_friend_events_becomes_one_view_once_they_settle() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let client = quiet_client(Phase::None);
        let playing = |puuid: &str| {
            json!({"id": format!("{puuid}@h"), "puuid": puuid, "gameName": puuid, "availability": "dnd",
                   "lol": {"gameStatus": "inProgress", "gameId": "42", "queueId": "450", "timeStamp": "1"}})
        };
        service.on_friends_event(&client, "/lol-chat/v1/friends/a@h", playing("a"));
        assert_eq!(
            service.snapshot().friends,
            None,
            "nothing is drawn before the first list"
        );

        lock(&client.live).friends = Some(Vec::new());
        let mut events = service.subscribe();
        service.on_friends_event(&client, "/lol-chat/v1/friends/a@h", playing("a"));
        service.on_friends_event(&client, "/lol-chat/v1/friends/b%40h", playing("b"));
        let Event::Update(update) = events.recv().await.unwrap() else {
            panic!("an update")
        };
        let Patch::Friends(Some(view)) = update.patch else {
            panic!("the friends view")
        };
        let groups: Vec<(String, Option<u8>)> = view
            .friends
            .iter()
            .map(|friend| (friend.puuid.clone(), friend.group))
            .collect();
        assert_eq!(
            groups,
            [("a".to_owned(), Some(1)), ("b".to_owned(), Some(1))]
        );
        assert!(
            events.try_recv().is_err(),
            "two events, one view: the second came in while the first settled"
        );
    }

    #[tokio::test]
    async fn the_lobby_shows_while_the_client_shows_it_and_leaves_its_party_for_champ_select() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let client = quiet_client(Phase::Lobby);
        let lobby: Lobby = serde_json::from_value(json!({
            "gameConfig": {"queueId": 430},
            "members": [
                {"puuid": "me", "gameName": "Me", "isLeader": true, "firstPositionPreference": "TOP"},
                {"puuid": "mate", "gameName": "Mate"}
            ]
        }))
        .unwrap();
        service.on_lobby(&client, Some(lobby));
        let view = service.snapshot().lobby.expect("a lobby view in the lobby");
        assert_eq!(view.members.len(), 2);
        assert!(view.members[0].is_self && view.members[0].leader);

        lock(&client.live).phase = Phase::ChampSelect;
        service.on_lobby(&client, None);
        assert_eq!(service.snapshot().lobby, None);
        let session: ChampSelectSession = serde_json::from_value(json!({
            "localPlayerCellId": 0,
            "myTeam": [
                {"cellId": 0, "puuid": "me", "gameName": "Me"},
                {"cellId": 1, "puuid": "mate", "gameName": "Mate"},
                {"cellId": 2, "puuid": "stranger", "gameName": "S"}
            ]
        }))
        .unwrap();
        lock(&client.live).champ_select = Some(session);
        service.render(&client);
        let marks: Vec<Option<u8>> = service
            .snapshot()
            .champ_select
            .expect("champ select")
            .my_team
            .iter()
            .map(|seat| seat.premade)
            .collect();
        assert_eq!(
            marks,
            [Some(1), Some(1), None],
            "the lobby's party, gone with the lobby, still marks champ select"
        );
    }

    #[tokio::test]
    async fn requests_without_a_client_say_so() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        assert!(matches!(
            service.match_detail(1).await,
            Err(CoreError::NotConnected)
        ));
        assert!(matches!(
            service.asset("/lol-login/v1/session").await,
            Err(CoreError::Invalid(_))
        ));
        assert!(matches!(
            service.match_history("bad/id", 0, 20).await,
            Err(CoreError::Invalid(_))
        ));
        assert!(matches!(
            service.set_availability("busy").await,
            Err(CoreError::Invalid(_))
        ));
        assert!(matches!(
            service.set_availability("mobile").await,
            Err(CoreError::NotConnected)
        ));
    }

    #[tokio::test]
    async fn the_profile_tools_need_a_client_and_refuse_what_cannot_be_shown() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        assert!(matches!(
            service.skins().await,
            Err(CoreError::NotConnected)
        ));
        assert!(matches!(
            service.profile_background().await,
            Err(CoreError::NotConnected)
        ));
        assert!(matches!(
            service.set_profile_background(103015).await,
            Err(CoreError::NotConnected)
        ));
        assert!(matches!(
            service.set_profile_background(0).await,
            Err(CoreError::Invalid(_))
        ));
        assert!(matches!(
            service.challenge_profile().await,
            Err(CoreError::NotConnected)
        ));
        assert!(matches!(
            service
                .set_challenge_profile(vec![1, 2, 3, 4], None, None)
                .await,
            Err(CoreError::Invalid(_))
        ));
        assert!(matches!(
            service
                .set_challenge_profile(vec![101304], Some(-1), None)
                .await,
            Err(CoreError::Invalid(_))
        ));
        assert!(matches!(
            service
                .set_challenge_profile(vec![101304], None, Some("24\"}".into()))
                .await,
            Err(CoreError::Invalid(_))
        ));
        assert!(matches!(
            service
                .set_challenge_profile(vec![101304], Some(1436), Some("24".into()))
                .await,
            Err(CoreError::NotConnected)
        ));
        assert!(matches!(
            service.apply_mobile_message().await,
            Err(CoreError::NotConnected)
        ));
        // Switching the disguise on and off with no client changes the settings alone.
        let mut settings = service.settings();
        settings.profile.rank_disguise.enabled = true;
        service.set_settings(settings.clone()).unwrap();
        settings.profile.rank_disguise.enabled = false;
        assert_eq!(service.set_settings(settings.clone()).unwrap(), settings);
    }

    fn snapshot_text(taken_at: i64) -> String {
        serde_json::to_string(&BackupFile::new(
            taken_at,
            json!({ "General": { "WindowMode": 0 } }),
            json!({ "GameEvents": { "evtCastSpell1": "[q]" } }),
        ))
        .unwrap()
    }

    #[tokio::test]
    async fn backups_are_kept_newest_first_ten_at_most() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        assert!(
            matches!(service.game_settings_backups(), Err(CoreError::Invalid(_))),
            "the shell has not named a folder"
        );
        let folder = dir.path().join("game-settings");
        service.set_backup_dir(&folder);
        assert_eq!(service.game_settings_backups().unwrap(), Vec::new());

        let first = service
            .import_game_settings_backup(&snapshot_text(1_000))
            .unwrap();
        assert_eq!(
            first.taken_at, 1_000,
            "an import keeps the time it was taken"
        );
        assert_eq!(
            first.channels,
            vec![BackupChannel::General, BackupChannel::Hotkeys]
        );
        let mut ids = vec![first.id];
        for taken_at in 2..=12 {
            ids.push(
                service
                    .import_game_settings_backup(&snapshot_text(taken_at))
                    .unwrap()
                    .id,
            );
        }
        fs::write(folder.join("notes.txt"), "not a backup").unwrap();
        fs::write(folder.join(backup::file_name(1)), "{ broken").unwrap();

        let kept = service.game_settings_backups().unwrap();
        assert_eq!(
            kept.iter().map(|info| info.id).collect::<Vec<_>>(),
            ids.iter()
                .rev()
                .take(backup::KEEP)
                .copied()
                .collect::<Vec<_>>(),
            "the two oldest went, and nothing else is listed"
        );
        assert!(kept.iter().all(|info| info.size > 0));

        let newest = kept[0].id;
        assert!(service.game_settings_backup_path(newest).unwrap().is_file());
        service.delete_game_settings_backup(newest).unwrap();
        service.delete_game_settings_backup(newest).unwrap();
        assert!(matches!(
            service.game_settings_backup_path(newest),
            Err(CoreError::Invalid(_))
        ));
        assert_eq!(
            service.game_settings_backups().unwrap().len(),
            backup::KEEP - 1
        );

        assert!(matches!(
            service.import_game_settings_backup(r#"{"General": {}}"#),
            Err(CoreError::Invalid(_))
        ));
        assert!(matches!(
            service.back_up_game_settings().await,
            Err(CoreError::NotConnected)
        ));
        assert!(matches!(
            service
                .restore_game_settings(kept[1].id, vec![BackupChannel::General])
                .await,
            Err(CoreError::NotConnected)
        ));
    }

    #[test]
    fn a_restore_refused_in_a_game_says_busy() {
        let error = IpcError::from(CoreError::Busy("in a game".into()));
        assert_eq!(error.code, ErrorCode::Busy);
    }

    // ---- The automatic callout's delay ----

    #[test]
    fn the_automatic_callout_waits_what_is_left_of_its_delay_since_champ_select_opened() {
        let opened = Instant::now();
        let rule = CalloutRule::default();
        assert_eq!(
            (rule.delay, rule.delay_ms),
            (true, 1500),
            "1.5 s by default"
        );
        let at = |ms| opened + Duration::from_millis(ms);
        assert_eq!(
            callout_wait(&rule, Some(opened), at(400)),
            Duration::from_millis(1100)
        );
        assert_eq!(
            callout_wait(&rule, Some(opened), at(2000)),
            Duration::ZERO,
            "stats that took longer than the delay go at once"
        );
        let off = CalloutRule {
            delay: false,
            ..rule.clone()
        };
        assert_eq!(callout_wait(&off, Some(opened), at(0)), Duration::ZERO);
        assert_eq!(callout_wait(&rule, None, at(0)), Duration::ZERO);
    }

    #[tokio::test]
    async fn champ_select_opens_once_however_often_its_session_changes() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let client = quiet_client(Phase::ChampSelect);
        let session = |game_id: i64| -> ChampSelectSession {
            serde_json::from_value(json!({
                "gameId": game_id, "localPlayerCellId": 0,
                "myTeam": [{"cellId": 0, "puuid": "me", "gameName": "Me"}]
            }))
            .unwrap()
        };
        let opened = || lock(&client.live).champ_select_opened;
        service.on_champ_select(&client, Some(session(1)));
        let first = opened().expect("opened when it began");
        service.on_champ_select(&client, Some(session(1)));
        assert_eq!(opened(), Some(first), "an update is the same champ select");
        service.on_champ_select(&client, Some(session(2)));
        assert_ne!(
            opened(),
            Some(first),
            "another game is another champ select"
        );
        assert!(opened().is_some());
        service.on_champ_select(&client, None);
        assert_eq!(opened(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_delayed_callout_goes_only_to_the_champ_select_it_was_meant_for_while_switched_on() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let mut settings = service.settings();
        settings.automation.callout.auto = true;
        service.set_settings(settings.clone()).unwrap();
        let client = quiet_client(Phase::ChampSelect);
        let opened = Instant::now();
        lock(&client.live).champ_select_opened = Some(opened);
        let wait = Duration::from_millis(1500);

        let started = tokio::time::Instant::now();
        assert!(service.callout_still_due(&client, wait, Some(opened)).await);
        assert!(started.elapsed() >= wait, "it waited the delay out first");

        let due = |service: &Service| {
            let (service, client) = (service.clone(), client.clone());
            tokio::spawn(
                async move { service.callout_still_due(&client, wait, Some(opened)).await },
            )
        };
        let ended = due(&service);
        lock(&client.live).champ_select_opened = None;
        assert!(!ended.await.unwrap(), "champ select ended meanwhile");

        lock(&client.live).champ_select_opened = Some(opened + Duration::from_secs(1));
        let next = due(&service);
        assert!(
            !next.await.unwrap(),
            "the next champ select opened meanwhile"
        );

        lock(&client.live).champ_select_opened = Some(opened);
        let switched_off = due(&service);
        settings.automation.callout.auto = false;
        service.set_settings(settings).unwrap();
        assert!(
            !switched_off.await.unwrap(),
            "the user switched it off meanwhile"
        );
        assert!(
            service
                .callout_still_due(&client, Duration::ZERO, Some(opened))
                .await,
            "without a delay nothing is checked again: the lines are sent as they are ready"
        );
    }

    // ---- The callout's shortcut ----

    #[tokio::test]
    async fn a_running_game_carries_both_teams_lines_which_the_shortcut_types_only_when_asked() {
        use crate::{settings::GameTeams, view::CalloutSkip};
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let client = quiet_client(Phase::InProgress);
        for (puuid, wins) in [("me", 10), ("strong", 16), ("weak", 4)] {
            // Twenty Rift games of five kills, five deaths and five assists, `wins` of them won: the
            // cache keeps what the client sent, and the form is worked out from it when shown.
            let games = (0..20)
                .map(|index| {
                    serde_json::from_value(json!({
                        "gameId": index + 1, "gameCreation": index + 1, "gameDuration": 1800,
                        "gameMode": "CLASSIC",
                        "participantIdentities": [{"participantId": 1, "player": {"puuid": puuid}}],
                        "participants": [{"participantId": 1, "championId": 1, "stats": {
                            "win": index < wins, "kills": 5, "deaths": 5, "assists": 5
                        }}]
                    }))
                    .unwrap()
                })
                .collect();
            lock(&service.inner.players).insert(
                puuid.into(),
                PlayerEntry::Ready(
                    Arc::new(PlayerRecord {
                        as_of: None,
                        summoner: Summoner {
                            puuid: puuid.into(),
                            summoner_level: 30,
                            ..Summoner::default()
                        },
                        ranked: None,
                        games,
                        focus: None,
                        complete: true,
                    }),
                    Some(Fetched::at(Instant::now())),
                ),
            );
        }
        lock(&client.live).gameflow = Some(
            serde_json::from_value(json!({
                "phase": "InProgress",
                "gameData": {
                    "gameId": 9, "queue": {"id": 420, "gameMode": "CLASSIC", "isRanked": true},
                    "teamOne": [{"puuid": "me", "championId": 1, "gameName": "Me", "tagLine": "1"}],
                    "teamTwo": [
                        {"puuid": "strong", "championId": 157, "gameName": "Strong", "tagLine": "2"},
                        {"puuid": "weak", "championId": 86, "gameName": "Weak", "tagLine": "3"},
                        {"puuid": "", "championId": 22, "gameName": "Bot"}
                    ]
                }
            }))
            .unwrap(),
        );
        service.patch(Patch::Phase(Phase::InProgress));
        service.render(&client);
        let game = service.snapshot().game.expect("the game's view");
        let lines = game.callout;
        assert_eq!(
            lines,
            [
                "【敌方·红色方】winer 战绩鉴定",
                "小心【Strong】|档位人形防御塔|近20场胜率80%|KDA2.0",
                "对面【Weak】|档位移动眼位|近20场胜率20%|可以多抓",
            ],
            "two rated of three, second and fourth of five tiers; no catalog, so the name stands \
             in for the champion; free-form titles stay out of the safe chat format"
        );
        // Callout: the team's own lines, by champion (here the name, for want of a catalog).
        let allies = game.ally_callout;
        assert_eq!(allies.len(), 2, "{allies:?}");
        assert_eq!(allies[0], "【我方·蓝色方】winer 战绩鉴定");
        assert!(
            allies[1].starts_with("【Me】|档位峡谷公务员|近20场胜率50%|KDA2.0|战力"),
            "rated alone, the middle of five: {allies:?}"
        );
        assert_eq!(
            service.callout_press(),
            callout::Press::Skip(CalloutSkip::InGameOff),
            "nothing is typed into the game by default"
        );
        let mut settings = service.settings();
        settings.automation.callout.in_game = true;
        service.set_settings(settings).unwrap();
        assert_eq!(
            service.callout_press(),
            callout::Press::Game(lines.clone()),
            "the enemy lines by default"
        );
        let mut settings = service.settings();
        settings.automation.callout.game_teams = GameTeams::Allies;
        service.set_settings(settings).unwrap();
        assert_eq!(
            service.callout_press(),
            callout::Press::Game(allies.clone())
        );
        let mut settings = service.settings();
        settings.automation.callout.game_teams = GameTeams::Both;
        service.set_settings(settings).unwrap();
        assert_eq!(
            service.callout_press(),
            callout::Press::Game([lines, allies].concat()),
            "five lines, within the limit"
        );

        service.patch(Patch::Phase(Phase::EndOfGame));
        assert_eq!(
            service.callout_press(),
            callout::Press::Skip(CalloutSkip::NotNow)
        );
        let mut events = service.subscribe();
        service.report(NoticeKind::TypedInGame { lines: 3 });
        assert!(matches!(
            events.recv().await.unwrap(),
            Event::Notice(Notice {
                kind: NoticeKind::TypedInGame { lines: 3 },
                ..
            })
        ));
        assert!(matches!(
            service
                .preview_game_callout(&CalloutRule::default(), &General::default())
                .await,
            Err(CoreError::NotConnected)
        ));
    }

    // History.

    fn record(puuid: &str) -> PlayerEntry {
        PlayerEntry::Ready(
            Arc::new(PlayerRecord {
                as_of: None,
                summoner: Summoner {
                    puuid: puuid.into(),
                    ..Summoner::default()
                },
                ranked: None,
                games: Vec::new(),
                focus: None,
                complete: true,
            }),
            Some(Fetched::at(Instant::now())),
        )
    }

    /// A page of `count` games of `game_mode` from the `begin`-th newest, the history `total` long.
    fn server_page(begin: u32, count: u32, total: u32, game_mode: &str) -> sgp::Page {
        sgp::Page {
            entries: (begin..(begin + count).min(total))
                .map(|index| {
                    Some(Game {
                        game_id: i64::from(index) + 1,
                        game_mode: game_mode.into(),
                        ..Game::default()
                    })
                })
                .collect(),
            ..sgp::Page::default()
        }
    }

    #[tokio::test]
    async fn a_record_pages_back_until_it_holds_the_forms_window() {
        let kinds = analysis::QueueKinds::new();
        // The newest fifty are Rift games, ARAM ones after them.
        let mode = |index: u32| if index < 50 { "CLASSIC" } else { "KIWI" };
        let asked = std::sync::Mutex::new(Vec::new());
        let fetch = |begin: u32, count: u32| {
            asked.lock().unwrap().push((begin, count));
            let mut page = server_page(begin, count, 500, "");
            for (offset, entry) in page.entries.iter_mut().enumerate() {
                entry.as_mut().unwrap().game_mode = mode(begin + offset as u32).into();
            }
            async move { Some(Ok(page)) }
        };
        let rift = page_through(&fetch, |games| {
            analysis::window_filled(games, &kinds, analysis::Focus::of("CLASSIC").as_ref())
        })
        .await;
        assert!(matches!(&rift, Paged::Games(games, false) if games.len() == 50));
        assert_eq!(*asked.lock().unwrap(), [(0, 50)], "the first page holds it");

        asked.lock().unwrap().clear();
        let aram = page_through(&fetch, |games| {
            analysis::window_filled(games, &kinds, analysis::Focus::of("KIWI").as_ref())
        })
        .await;
        assert!(matches!(&aram, Paged::Games(games, false) if games.len() == 100));
        assert_eq!(
            *asked.lock().unwrap(),
            [(0, 50), (50, 50)],
            "the second page fills it"
        );

        // Never more than a hundred games.
        asked.lock().unwrap().clear();
        let never = page_through(&fetch, |_| false).await;
        assert!(matches!(&never, Paged::Games(games, false) if games.len() == 100));
        assert_eq!(*asked.lock().unwrap(), [(0, 50), (50, 50)]);
    }

    #[tokio::test]
    async fn a_short_history_ends_the_paging_and_a_failed_first_page_hands_over_to_the_client() {
        let short = page_through(
            |begin, count| async move { Some(Ok(server_page(begin, count, 30, "KIWI"))) },
            |_| false,
        )
        .await;
        assert!(
            matches!(&short, Paged::Games(games, true) if games.len() == 30),
            "the history ended: the record holds all there is"
        );
        let failed = page_through(
            |_, _| async { Some(Err(CoreError::Remote("401".into()))) },
            |_| false,
        )
        .await;
        assert_eq!(failed, Paged::NoServer);
        let elsewhere = page_through(|_, _| async { None }, |_| false).await;
        assert_eq!(elsewhere, Paged::NoServer, "no server for the shard");
        let later = page_through(
            |begin, count| async move {
                if begin == 0 {
                    Some(Ok(server_page(begin, count, 500, "KIWI")))
                } else {
                    Some(Err(CoreError::Remote("timeout".into())))
                }
            },
            |_| false,
        )
        .await;
        assert!(
            matches!(&later, Paged::Games(games, false) if games.len() == 50),
            "a later page failing keeps the first"
        );
    }

    /// A server busy answer, as the shard's server gives it.
    fn refused() -> CoreError {
        CoreError::Unavailable("the match-history server is busy: 503".into())
    }

    /// A history of `total` games, the newest first (creation `1000 - place`), that refuses every
    /// page of more than one game and the single places `busy` names on the given try (from 1);
    /// the `(begin, count)` asked for go into `asked`.
    fn busy_history<'a>(
        total: u32,
        busy: impl Fn(u32, usize) -> bool + 'a,
        asked: &'a std::sync::Mutex<Vec<(u32, u32)>>,
    ) -> impl FnMut(u32, u32) -> std::future::Ready<Result<sgp::Page, CoreError>> + 'a {
        move |begin, count| {
            let tries = {
                let mut asked = asked.lock().unwrap();
                asked.push((begin, count));
                asked.iter().filter(|&&each| each == (begin, count)).count()
            };
            std::future::ready(if count > 1 || busy(begin, tries) {
                Err(refused())
            } else {
                let mut page = server_page(begin, count, total, "KIWI");
                for game in page.entries.iter_mut().flatten() {
                    game.game_creation = 1000 - i64::from(begin);
                }
                Ok(page)
            })
        }
    }

    #[test]
    fn a_busy_answer_is_remembered_for_two_minutes() {
        let server = HistoryServer::new();
        let at = Instant::now();
        assert!(!server.busy(at));
        server.note(&Ok::<(), CoreError>(()), at);
        assert!(!server.busy(at), "an answer that came says nothing");
        server.note(&Err::<(), _>(CoreError::Remote("401".into())), at);
        assert!(!server.busy(at), "nor does a refusal of another kind");
        server.note(&Err::<(), _>(refused()), at);
        assert!(server.busy(at + Duration::from_secs(119)));
        assert!(
            !server.busy(at + BUSY_MEMORY),
            "whole pages are asked for again"
        );
    }

    #[tokio::test]
    async fn a_busy_server_gives_history_its_games_one_by_one_and_the_next_page_begins_where_they_stopped()
     {
        let server = HistoryServer::new();
        let asked = std::sync::Mutex::new(Vec::new());
        // Place 4 refused twice, then read; place 7 refused every time.
        let busy = |place: u32, tries: usize| place == 7 || (place == 4 && tries <= 2);
        let (page, more) = history_page(busy_history(500, busy, &asked), &server, 0, 50)
            .await
            .unwrap();
        let ids: Vec<i64> = page
            .entries
            .iter()
            .flatten()
            .map(|game| game.game_id)
            .collect();
        assert_eq!(
            ids,
            [1, 2, 3, 4, 5, 6, 7],
            "as far as the places came in order"
        );
        assert!(more, "the next page begins at place 7");
        {
            let asked = asked.lock().unwrap();
            assert_eq!(asked[0], (0, 50), "the whole page first");
            let singles: Vec<u32> = asked[1..].iter().map(|&(place, _)| place).collect();
            assert_eq!(
                singles,
                [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 4, 7, 4, 7],
                "ten places at once, the refused ones twice more"
            );
        }
        assert!(server.busy(Instant::now()));

        // Busy now: no whole page is asked for, and the next page begins at 7.
        asked.lock().unwrap().clear();
        let (page, _) = history_page(busy_history(500, |_, _| false, &asked), &server, 7, 50)
            .await
            .unwrap();
        assert_eq!(page.entries.len(), SINGLE_PAGE as usize);
        assert_eq!(asked.lock().unwrap()[0], (7, 1));

        // The end of the history ends the list.
        asked.lock().unwrap().clear();
        let (page, more) = history_page(busy_history(503, |_, _| false, &asked), &server, 500, 50)
            .await
            .unwrap();
        assert_eq!((page.entries.len(), more), (3, false));
    }

    #[tokio::test]
    async fn a_history_page_nothing_of_which_comes_says_the_server_is_busy() {
        let server = HistoryServer::new();
        let asked = std::sync::Mutex::new(Vec::new());
        let failed = history_page(busy_history(500, |_, _| true, &asked), &server, 0, 20).await;
        assert!(
            matches!(failed, Err(CoreError::Unavailable(_))),
            "{failed:?}"
        );
        assert_eq!(asked.lock().unwrap().len(), 1 + 3 * SINGLE_PAGE as usize);

        let refused = history_page(
            |_, _| std::future::ready(Err(CoreError::Remote("401".into()))),
            &HistoryServer::new(),
            0,
            20,
        )
        .await;
        assert!(
            matches!(refused, Err(CoreError::Remote(_))),
            "only a busy server is read game by game"
        );
    }

    #[tokio::test]
    async fn a_record_reads_its_window_one_game_a_request_while_the_server_is_busy() {
        let server = HistoryServer::new();
        let asked = std::sync::Mutex::new(Vec::new());
        // Places 2 and 5 refused once, place 7 every time.
        let busy = |place: u32, tries: usize| place == 7 || (matches!(place, 2 | 5) && tries == 1);
        let mut fetch = busy_history(500, busy, &asked);
        let places = 0..analysis::RECENT_GAMES as u32;
        let (games, ended) =
            record_places(read_places(|place| fetch(place, 1), places, &server).await).unwrap();
        assert_eq!(games.len(), analysis::RECENT_GAMES - 1, "all but place 7");
        assert!(
            games
                .windows(2)
                .all(|pair| pair[0].game_creation > pair[1].game_creation)
        );
        assert!(!ended);
        assert_eq!(
            asked.lock().unwrap().len(),
            analysis::RECENT_GAMES + 2 + 2,
            "the window's fifty at once, then the refused ones: places 2, 5 and 7, then 7 again"
        );

        // Nothing came: the server's own word.
        let asked = std::sync::Mutex::new(Vec::new());
        let mut fetch = busy_history(500, |_, _| true, &asked);
        let nothing = record_places(read_places(|place| fetch(place, 1), 0..20, &server).await);
        assert!(
            matches!(nothing, Err(CoreError::Unavailable(_))),
            "{nothing:?}"
        );

        // A history of three games ends among the places, every place before its end read.
        let asked = std::sync::Mutex::new(Vec::new());
        let mut fetch = busy_history(3, |place, tries| place == 1 && tries == 1, &asked);
        let short = record_places(read_places(|place| fetch(place, 1), 0..20, &server).await);
        assert!(
            matches!(&short, Ok((games, true)) if games.len() == 3),
            "{short:?}"
        );
        let asked = std::sync::Mutex::new(Vec::new());
        let mut fetch = busy_history(3, |place, _| place == 1, &asked);
        let gap = record_places(read_places(|place| fetch(place, 1), 0..20, &server).await);
        assert!(
            matches!(&gap, Ok((games, false)) if games.len() == 2),
            "a place lost before the end leaves the history open: {gap:?}"
        );
        let empty = record_places(
            read_places(
                |_| std::future::ready(Ok(sgp::Page::default())),
                0..20,
                &server,
            )
            .await,
        );
        assert!(
            matches!(&empty, Ok((games, true)) if games.is_empty()),
            "a new account"
        );
    }

    #[tokio::test]
    async fn a_refused_first_page_turns_a_record_to_single_games() {
        let busy = page_through(|_, _| async { Some(Err(refused())) }, |_| false).await;
        assert_eq!(busy, Paged::Busy);
    }

    #[tokio::test]
    async fn a_busy_server_is_what_a_failed_history_says_when_the_client_fails_as_well() {
        // The client is not there, so its own list fails too.
        let client = quiet_client(Phase::None);
        let busy = Some(Err(refused()));
        let failed = fetch_history(&client, busy, "p", "me", 0, 50).await;
        assert!(
            matches!(&failed, Err(CoreError::Unavailable(_))),
            "{failed:?}"
        );
        assert_eq!(
            IpcError::from(failed.unwrap_err()).code,
            ErrorCode::Unavailable
        );
        let other = Some(Err(CoreError::Remote("401".into())));
        let failed = fetch_history(&client, other, "p", "me", 0, 50).await;
        assert!(
            matches!(&failed, Err(CoreError::Lcu(_))),
            "any other failure of the server leaves the client's own word: {failed:?}"
        );

        // The server says whether more may follow, however short the page.
        let short = Some(Ok((server_page(0, 2, 500, "KIWI"), true)));
        let (page, keep) = fetch_history(&client, short, "p", "me", 0, 50)
            .await
            .unwrap();
        assert_eq!((page.entries.len(), page.more, keep), (2, true, true));
        let last = Some(Ok((server_page(0, 2, 1, "KIWI"), false)));
        let (page, _) = fetch_history(&client, last, "p", "me", 0, 50)
            .await
            .unwrap();
        assert_eq!((page.entries.len(), page.more), (1, false));
    }

    #[tokio::test]
    async fn a_history_neither_source_can_read_now_is_asked_for_again_rather_than_kept_empty() {
        // The client is not there: its list fails, and the shard's server cannot be found.
        let client = quiet_client(Phase::ChampSelect);
        let server = HistoryServer::new();
        let refused_list = record_games(&client, &server, "p", "me", None, None).await;
        assert!(
            matches!(&refused_list, Ok((games, true)) if games.is_empty()),
            "a list the client refuses leaves the identity alone: {refused_list:?}"
        );
        // The server said it was too busy a moment ago: no page is asked for, and with nothing
        // read the record is an error, so it is asked for again soon.
        server.note(&Err::<(), _>(refused()), Instant::now());
        let busy = record_games(&client, &server, "p", "me", None, None).await;
        assert!(matches!(&busy, Err(CoreError::Unavailable(_))), "{busy:?}");
        assert_eq!(
            IpcError::from(busy.unwrap_err()).code,
            ErrorCode::Unavailable
        );
    }

    #[tokio::test]
    async fn a_game_that_ended_keeps_its_players_records_and_reads_none_again() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let session: GameflowSession = serde_json::from_value(json!({
            "phase": "EndOfGame",
            "gameData": {
                "gameId": 9, "queue": {"id": 450, "gameMode": "ARAM"},
                "teamOne": [{"puuid": "mate", "championId": 1}],
                "teamTwo": [{"puuid": "foe", "championId": 2}]
            }
        }))
        .unwrap();
        let after = quiet_client(Phase::EndOfGame);
        service.on_gameflow(&after, Some(session.clone()));
        assert!(
            lock(&service.inner.players).is_empty(),
            "nobody is read again after the game"
        );
        assert!(lock(&after.live).gameflow.is_some(), "its view stays");

        let playing = quiet_client(Phase::InProgress);
        service.on_gameflow(&playing, Some(session));
        let players = lock(&service.inner.players);
        assert!(
            players.contains_key("mate") && players.contains_key("foe"),
            "while the game runs its players are read"
        );
    }

    #[test]
    fn a_record_serves_the_form_it_was_fetched_for_or_one_it_holds_anyway() {
        let kinds = analysis::QueueKinds::new();
        let record = |focus, complete, games: Vec<Game>| PlayerRecord {
            as_of: None,
            summoner: Summoner::default(),
            ranked: None,
            games,
            focus,
            complete,
        };
        let aram = |count: u32| {
            server_page(0, count, count, "KIWI")
                .entries
                .into_iter()
                .flatten()
                .collect()
        };
        let fetched = record(
            analysis::Focus::of("KIWI"),
            false,
            aram(analysis::RECENT_GAMES as u32),
        );
        assert!(fetched.serves(analysis::Focus::of("ARAM").as_ref(), &kinds));
        assert!(
            fetched.serves(None, &kinds),
            "a window's worth of games against players fills every-kind's window"
        );
        assert!(
            !fetched.serves(analysis::Focus::of("CLASSIC").as_ref(), &kinds),
            "a Rift form pages again"
        );
        let few = record(None, false, aram(8));
        assert!(!few.serves(analysis::Focus::of("KIWI").as_ref(), &kinds));
        let all = record(None, true, aram(8));
        assert!(
            all.serves(analysis::Focus::of("CLASSIC").as_ref(), &kinds),
            "there is no more to fetch"
        );
    }

    #[test]
    fn every_step_out_of_a_played_game_counts_and_nothing_before_it() {
        use Phase::*;
        for (previous, phase) in [
            (InProgress, WaitingForStats),
            (WaitingForStats, PreEndOfGame),
            (PreEndOfGame, EndOfGame),
            (EndOfGame, Lobby),
            (Reconnect, None),
        ] {
            assert!(game_over(previous, phase), "{previous:?} → {phase:?}");
        }
        for (previous, phase) in [
            (ChampSelect, Lobby),
            (GameStart, InProgress),
            (InProgress, Reconnect),
            (Lobby, Matchmaking),
            (EndOfGame, EndOfGame),
        ] {
            assert!(!game_over(previous, phase), "{previous:?} → {phase:?}");
        }
    }

    #[tokio::test]
    async fn a_game_that_ended_makes_its_players_due_and_another_account_sees_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let client = quiet_client(Phase::EndOfGame);
        let player = |puuid: &str| crate::model::GamePlayer {
            puuid: puuid.into(),
            ..crate::model::GamePlayer::default()
        };
        lock(&client.live).gameflow = Some(GameflowSession {
            phase: "EndOfGame".into(),
            game_data: crate::model::GameData {
                team_one: vec![player("me"), player("mate")],
                team_two: vec![player("foe")],
                ..crate::model::GameData::default()
            },
        });
        service.scope_account("me");
        for puuid in ["me", "mate", "foe", "stranger"] {
            lock(&service.inner.players).insert(puuid.into(), record(puuid));
        }
        service.forget_newest(&client);
        let fresh = |puuid: &str| {
            lock(&service.inner.players)
                .get(puuid)
                .and_then(|entry| entry.fresh(PLAYER_TTL))
                .is_some()
        };
        assert!(!fresh("me") && !fresh("mate") && !fresh("foe"));
        assert!(fresh("stranger"), "not in the game");
        assert!(
            matches!(service.player_stats("mate", None), PlayerStats::Ready(_)),
            "a view keeps what it has until the new record arrives"
        );

        service.scope_account("someone-else");
        assert!(matches!(
            service.player_stats("stranger", None),
            PlayerStats::Loading
        ));
        assert_eq!(lock(&service.inner.history).viewer(), "someone-else");
    }

    /// The History page's refresh on the connected shard: as after a game, the player's newest page
    /// and record are asked for again, and the older pages stay.
    #[tokio::test]
    async fn a_refresh_asks_again_for_the_newest_page_and_the_record_and_keeps_the_older_pages() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        assert!(matches!(
            service.refresh_player("p", None).await,
            Err(CoreError::NotConnected)
        ));
        let mut client = quiet_client(Phase::None);
        client.platform_id = "GZ100".into();
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(client);
        assert!(matches!(
            service.refresh_player("../x", None).await,
            Err(CoreError::Invalid(_))
        ));
        service.scope_account("me");
        let now = Instant::now();
        let page = |begin: u32| HistoryPage {
            entries: (begin..begin + 50)
                .map(|place| {
                    Some(Arc::new(Game {
                        game_id: 1000 - i64::from(place),
                        ..Game::default()
                    }))
                })
                .collect(),
            more: true,
            source: HistorySource::Server,
        };
        for puuid in ["p", "q", "other"] {
            lock(&service.inner.history).put_page("me", puuid, 0, page(0), now);
            lock(&service.inner.history).put_page("me", puuid, 50, page(50), now);
            lock(&service.inner.players).insert(puuid.into(), record(puuid));
        }
        // The connected shard, named or not, in any case: its own caches.
        service.refresh_player("p", None).await.unwrap();
        service.refresh_player("q", Some(" gz100 ")).await.unwrap();
        for puuid in ["p", "q"] {
            let mut history = lock(&service.inner.history);
            assert!(
                history.page("me", puuid, 0, 50, now).is_none(),
                "{puuid}'s newest page is asked for again"
            );
            assert!(
                history.page("me", puuid, 50, 50, now).is_some(),
                "{puuid}'s older page stays"
            );
            drop(history);
            let players = lock(&service.inner.players);
            let entry = players.get(puuid);
            assert!(
                entry.and_then(|entry| entry.fresh(NEWEST_TTL)).is_none(),
                "{puuid}'s record is read again"
            );
            assert!(
                matches!(entry, Some(PlayerEntry::Ready(..))),
                "the views keep {puuid}'s until the new one arrives"
            );
            // Champ select and the lobby read the same table on their own clock: the window's
            // refresh must not turn their card back into loading, nor risk a failure over it.
            assert!(
                entry.and_then(|entry| entry.fresh(PLAYER_TTL)).is_some(),
                "champ select still counts {puuid}'s record as fresh"
            );
        }
        assert!(
            lock(&service.inner.history)
                .page("me", "other", 0, 50, now)
                .is_some()
        );
        assert!(
            lock(&service.inner.players)
                .get("other")
                .and_then(|entry| entry.fresh(NEWEST_TTL))
                .is_some(),
            "nobody else is read again"
        );
    }

    // Scoreboards: which copy of a game they are scored from.

    /// A Hextech ARAM game the owner reported on 2026-12-05, names and ids replaced: as the shard's
    /// server sent it with a page (`sgp-match-history-healing.json`). The owner's Seraphine,
    /// [`HEALER`], lost it and healed and shielded teammates for 10,385, which only that copy says;
    /// the client's copy of the same game is [`CLIENT_COPY`].
    pub(super) fn healing_game() -> Game {
        crate::test_support::fixture::<sgp::History>(
            "live/responses/sgp-match-history-healing.json",
        )
        .into_page()
        .entries
        .into_iter()
        .flatten()
        .next()
        .expect("the server's game")
    }

    pub(super) const HEALER: &str = "PUUID-0002";
    pub(super) const CLIENT_COPY: &str = "live/responses/match-history-game-healing-twin.json";

    /// A fixture's text, as a stand-in for the client sends it.
    pub(super) fn fixture_text(relative: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(relative);
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    /// The client's champion roles (16.19) without its items: every line, too thin to read, plays
    /// its champion's first role, so the healer's Seraphine is a support and her healing on
    /// teammates, which only the server's copy of a game holds, counts. (Her build, every item of
    /// it ability power, reads as a mage's.)
    pub(super) fn first_roles() -> crate::role::Roles {
        let champions: Vec<crate::model::ChampionSummary> =
            crate::test_support::fixture("live/static/champion-summary.json");
        crate::role::Roles::from_champions(
            champions
                .iter()
                .map(|champion| (champion.id, crate::role::champion_roles(&champion.roles))),
        )
    }

    /// A stand-in for the client over plain HTTP (`Lcu::plain`): it answers each of `answers`'
    /// paths with its body and anything else with 404, and keeps the paths it was asked for.
    pub(super) fn stand_in(
        answers: Vec<(String, String)>,
    ) -> (Credentials, Arc<Mutex<Vec<String>>>) {
        use std::io::{BufRead as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let credentials = Credentials::new(listener.local_addr().unwrap().port(), "t");
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                if reader.read_line(&mut request).unwrap_or(0) == 0 {
                    continue;
                }
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                        break;
                    }
                }
                let path = request.split_whitespace().nth(1).unwrap_or_default();
                let (status, body) = answers.iter().find(|(at, _)| at == path).map_or(
                    ("404 Not Found", r#"{"message":"not here"}"#),
                    |(_, body)| ("200 OK", body.as_str()),
                );
                lock(&seen).push(path.to_owned());
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (credentials, asked)
    }

    /// A connection to `credentials`' stand-in on GZ100, signed in as [`HEALER`], with the
    /// client's champion roles.
    pub(super) fn healer_client(credentials: Credentials) -> Client {
        Client {
            lcu: Lcu::plain(&credentials).unwrap(),
            credentials,
            platform_id: "GZ100".into(),
            data: Arc::new(Mutex::new(Some(Arc::new(GameData {
                roles: first_roles(),
                ..GameData::default()
            })))),
            live: Arc::new(Mutex::new(Live {
                me: HEALER.into(),
                ..Live::default()
            })),
        }
    }

    /// A service connected through `client`.
    pub(super) fn connected(dir: &tempfile::TempDir, client: Client) -> Service {
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(client);
        service
    }

    /// The healer's line on `detail`: score, grade and award.
    fn healer_line(detail: &MatchDetail) -> (Option<f64>, Option<u8>, Option<crate::view::Award>) {
        let line = detail
            .teams
            .iter()
            .flat_map(|team| &team.players)
            .find(|line| line.puuid == HEALER)
            .expect("the healer's line");
        (line.score, line.grade, line.award)
    }

    /// The History page reads a history through in the background, fifty games a request, and
    /// keeps each page and its games. Past `history::GAMES` games the whole games let go of the
    /// earliest kept, the newest page's, though that page and its list stayed; a scoreboard opened
    /// then came from the client's copy, which says nothing of healing on teammates. The owner,
    /// with more than 600 games on the server, saw their Seraphine SVP at 7.2 in the list and
    /// another player SVP on the game's scoreboard and share card, the Seraphine at 6.4 (scored
    /// before the role-based score; it scores her 6.1 and 6.4 now).
    #[tokio::test]
    async fn a_scoreboard_names_the_score_and_award_its_list_did_after_a_long_history_is_read() {
        let game = healing_game();
        let id = game.game_id;
        let games_path = format!("/lol-match-history/v1/games/{id}");
        let (credentials, asked) = stand_in(vec![(games_path.clone(), fixture_text(CLIENT_COPY))]);
        let dir = tempfile::tempdir().unwrap();
        let service = connected(&dir, healer_client(credentials));
        service.scope_account(HEALER);
        // The healer's history as the server pages it, each page kept as `match_history` keeps
        // it: the game ninth on the newest page, then thirteen pages more.
        let now = Instant::now();
        let other = |id: i64| {
            Some(Arc::new(Game {
                game_id: id,
                ..Game::default()
            }))
        };
        let mut newest: Vec<_> = (1..50).map(other).collect();
        newest.insert(8, Some(Arc::new(game)));
        let pages = std::iter::once(newest)
            .chain((1..14).map(|page| (page * 50..page * 50 + 50).map(other).collect()));
        for (index, entries) in pages.enumerate() {
            let page = HistoryPage {
                entries,
                more: true,
                source: HistorySource::Server,
            };
            lock(&service.inner.history).put_page(HEALER, HEALER, index as u32 * 50, page, now);
        }

        let listed = service.match_history(HEALER, 0, 50).await.unwrap();
        let row = &listed
            .games
            .iter()
            .find(|summary| summary.game_id == id)
            .expect("the game is listed")
            .line;
        let svp = Some(crate::view::Award::Svp);
        assert_eq!(
            (row.score, row.grade, row.award),
            (Some(6.1), Some(3), None),
            "the list scores the server's copy, her healing on teammates included: 6.1, a B"
        );
        let detail = service.match_detail(id).await.unwrap();
        assert_eq!(healer_line(&detail), (row.score, row.grade, row.award));
        let svps: Vec<(&str, Option<f64>)> = detail
            .teams
            .iter()
            .flat_map(|team| &team.players)
            .filter(|line| line.award == svp)
            .map(|line| (line.puuid.as_str(), line.score))
            .collect();
        // The side's two best both show 7.4 (7.354 and 7.443): the award goes to the higher score
        // as scored, not to the earlier line.
        assert_eq!(
            svps,
            [("PUUID-0005", Some(7.4))],
            "one SVP, the later of the two 7.4s"
        );
        assert!(
            !lock(&asked).contains(&games_path),
            "drawn from the page, not asked of the client"
        );
    }

    /// Half an hour after a page was read it goes, and its games with it, while the History page
    /// may still show its list: the scoreboard is then asked of the shard's server, whose copy the
    /// list was scored from. Only where it cannot answer, or the shard has none, is it the
    /// client's, which scores the healer without the healing on teammates.
    #[tokio::test]
    async fn a_scoreboard_no_page_holds_is_asked_of_the_server_before_the_client() {
        let game = healing_game();
        let id = game.game_id;
        let games_path = format!("/lol-match-history/v1/games/{id}");
        let (credentials, asked) = stand_in(vec![(games_path.clone(), fixture_text(CLIENT_COPY))]);
        let client = healer_client(credentials);
        let roles = first_roles();
        let listed = analysis::match_summary(HEALER, &game, &roles, &analysis::QueueKinds::new())
            .expect("the healer's game")
            .line;
        let listed = (listed.score, listed.grade, listed.award);

        let read = fetch_game(&client, Some(Ok(game.clone())), id)
            .await
            .unwrap();
        assert_eq!(healer_line(&analysis::match_detail(&read, &roles)), listed);
        assert!(
            lock(&asked).is_empty(),
            "the server answered: the client is not asked"
        );
        // The client's copy scores her without her healing on teammates.
        let without_healing = (Some(6.4), Some(3), None);
        for server in [Some(Err(CoreError::Remote("HTTP 503".into()))), None] {
            let read = fetch_game(&client, server, id).await.unwrap();
            assert_eq!(
                healer_line(&analysis::match_detail(&read, &roles)),
                without_healing
            );
        }
        assert_eq!(*lock(&asked), [games_path.clone(), games_path.clone()]);

        // The service, once the page went: the server first (this stand-in gives no token for it,
        // as a client signing in may not), then the client.
        lock(&asked).clear();
        let dir = tempfile::tempdir().unwrap();
        let service = connected(&dir, client);
        service.scope_account(HEALER);
        let now = Instant::now();
        let page = HistoryPage {
            entries: vec![Some(Arc::new(game))],
            more: false,
            source: HistorySource::Server,
        };
        lock(&service.inner.history).put_page(HEALER, HEALER, 0, page, now);
        lock(&service.inner.history).sweep(now + crate::history::OLDER_TTL);
        let detail = service.match_detail(id).await.unwrap();
        assert_eq!(healer_line(&detail), without_healing);
        let paths = lock(&asked).clone();
        let at = |wanted: &str| paths.iter().position(|path| path == wanted);
        assert!(
            matches!(
                (at("/entitlements/v1/token"), at(&games_path)),
                (Some(token), Some(game)) if token < game
            ),
            "the server's token is asked for first, then the client's copy: {paths:?}"
        );
        // The client's copy stood in for a server that could not answer this time: it is not
        // kept, and the next look asks the server again.
        assert!(
            lock(&service.inner.history).game(HEALER, id).is_none(),
            "the client's copy is not kept while the shard has a server"
        );
        service.match_detail(id).await.unwrap();
        let tokens = lock(&asked)
            .iter()
            .filter(|path| *path == "/entitlements/v1/token")
            .count();
        assert_eq!(tokens, 2, "the server is asked again");
    }

    /// The shard's answer for one game, `{metadata, json}`, as its single-game endpoint sends it.
    pub(super) fn healing_entry() -> String {
        let page: serde_json::Value = serde_json::from_str(&fixture_text(
            "live/responses/sgp-match-history-healing.json",
        ))
        .unwrap();
        page["games"][0].to_string()
    }

    /// A stand-in for the shard's server over plain HTTP: it answers its requests with `replies`
    /// in turn, the last of them again after that, and keeps each request's method and path.
    pub(super) fn server_stand_in(
        replies: Vec<(u16, String)>,
    ) -> (&'static str, Arc<Mutex<Vec<String>>>) {
        use std::io::{BufRead as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut reader = std::io::BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                if reader.read_line(&mut request).unwrap_or(0) == 0 {
                    continue;
                }
                loop {
                    let mut header = String::new();
                    if reader.read_line(&mut header).unwrap_or(0) == 0 || header == "\r\n" {
                        break;
                    }
                }
                let line: Vec<&str> = request.split_whitespace().take(2).collect();
                let answered = {
                    let mut seen = lock(&seen);
                    seen.push(line.join(" "));
                    seen.len()
                };
                let (status, body) = &replies[answered.min(replies.len()) - 1];
                let reason = if *status == 200 { "OK" } else { "Unavailable" };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} {reason}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (Box::leak(url.into_boxed_str()), asked)
    }

    /// GZ100's server as a request to it needs it, at `base`.
    pub(super) fn stand_in_shard(base: &'static str) -> Shard {
        Shard {
            base,
            platform: "GZ100".into(),
            token: "t".into(),
            user_agent: sgp::user_agent(""),
        }
    }

    /// What the server answers at the peak to a request it cannot serve in time.
    fn too_busy() -> (u16, String) {
        (
            503,
            r#"{"status":{"message":"Service Unavailable - Connection retries limit exceeded. Response timed out.","status_code":503}}"#.into(),
        )
    }

    /// A scoreboard no kept page holds, read from the shard's single-game endpoint: the game's own
    /// path under its platform, the copy the list was scored from, nothing asked of the client.
    #[tokio::test]
    async fn a_scoreboard_read_from_the_server_is_the_listed_copy_and_asks_nothing_of_the_client() {
        let game = healing_game();
        let id = game.game_id;
        let (base, served) = server_stand_in(vec![(200, healing_entry())]);
        let games_path = format!("/lol-match-history/v1/games/{id}");
        let (credentials, asked) = stand_in(vec![(games_path, fixture_text(CLIENT_COPY))]);
        let client = healer_client(credentials);
        let roles = first_roles();
        let listed = analysis::match_summary(HEALER, &game, &roles, &analysis::QueueKinds::new())
            .expect("the healer's game")
            .line;

        let server = HistoryServer::new();
        let answer = shard_game(&server, &stand_in_shard(base), id).await;
        let read = fetch_game(&client, Some(answer), id).await.unwrap();
        assert_eq!(
            *lock(&served),
            [format!(
                "GET /match-history-query/v1/products/lol/GZ100_{id}/SUMMARY"
            )]
        );
        assert_eq!(
            healer_line(&analysis::match_detail(&read, &roles)),
            (listed.score, listed.grade, listed.award)
        );
        assert!(lock(&asked).is_empty(), "the client is not asked");
    }

    /// At the evening's peak the server refuses requests it cannot serve in time (502–504). A
    /// scoreboard's game is asked for again, three tries in all as a place of a history is, and the
    /// server is noted busy, so History's pages read single games for a while.
    #[tokio::test]
    async fn a_scoreboard_refused_as_too_busy_is_asked_for_again_and_marks_the_server_busy() {
        let id = healing_game().game_id;
        let (base, served) = server_stand_in(vec![too_busy(), too_busy(), (200, healing_entry())]);
        let server = HistoryServer::new();
        let read = shard_game(&server, &stand_in_shard(base), id).await;
        assert!(matches!(&read, Ok(game) if game.game_id == id), "{read:?}");
        assert_eq!(lock(&served).len(), 3);
        assert!(server.busy(Instant::now()), "the server is noted busy");

        let (base, served) = server_stand_in(vec![too_busy()]);
        let server = HistoryServer::new();
        let refused = shard_game(&server, &stand_in_shard(base), id).await;
        assert!(
            matches!(&refused, Err(CoreError::Unavailable(_))),
            "{refused:?}"
        );
        assert_eq!(lock(&served).len(), SINGLE_TRIES as usize);
    }

    /// Where the shard has no server, the client's copy is the scoreboard, kept as a page's game
    /// is: it is asked of the client once.
    #[tokio::test]
    async fn a_scoreboard_on_a_shard_without_a_server_is_the_clients_copy_and_kept() {
        let id = healing_game().game_id;
        let games_path = format!("/lol-match-history/v1/games/{id}");
        let (credentials, asked) = stand_in(vec![
            (games_path.clone(), fixture_text(CLIENT_COPY)),
            (
                "/entitlements/v1/token".into(),
                r#"{"accessToken":"t","issuer":"https://auth.riotgames.com"}"#.into(),
            ),
        ]);
        let mut client = healer_client(credentials);
        client.platform_id = "NA1".into();
        let dir = tempfile::tempdir().unwrap();
        let service = connected(&dir, client);
        service.scope_account(HEALER);
        service.match_detail(id).await.unwrap();
        assert!(lock(&service.inner.history).game(HEALER, id).is_some());
        service.match_detail(id).await.unwrap();
        let reads = lock(&asked)
            .iter()
            .filter(|path| **path == games_path)
            .count();
        assert_eq!(reads, 1, "asked of the client once");
    }

    /// A scoreboard is read while the user waits, on a slot of its own: the records champ select
    /// reads at the peak, every slot of theirs taken and hundreds of places queued, do not hold it.
    #[tokio::test]
    async fn a_scoreboard_is_read_while_every_record_slot_is_taken() {
        let id = healing_game().game_id;
        let (base, _) = server_stand_in(vec![(200, healing_entry())]);
        let server = HistoryServer::new();
        let _records = server
            .slots
            .acquire_many(SERVER_SLOTS as u32)
            .await
            .unwrap();
        let read = tokio::time::timeout(
            Duration::from_secs(5),
            shard_game(&server, &stand_in_shard(base), id),
        )
        .await;
        assert!(
            matches!(&read, Ok(Ok(game)) if game.game_id == id),
            "{read:?}"
        );
    }
}
