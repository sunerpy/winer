//! The experimental WeGame source (设置 › 实验功能 › WeGame 生涯数据, off by default): each
//! player's games on their champion as WeGame records them, read from WeGame's web API with the
//! login the user makes in winer's own window. The shell holds that window and reads its cookies
//! for each request (`app/src-tauri/src/wegame.rs`, through [`WegameSession`]); here are the
//! requests, what their answers mean, which WeGame account a player is, and how few requests go:
//! three a player at most, thirty a game, two at a time and 600 ms apart, the answers kept in
//! memory only.
//!
//! Every fact about the API comes from open-source clients of it and WeGame's public pages, and
//! from the owner's check of 2026-12-08 in his own browser (`docs/platform-notes.md`): the calls
//! work once logged in on the 战绩 page, others can be asked for, a full Riot ID finds its account
//! with `tag_num` the tag, `flag` changes nothing, and the season's figures were zero throughout.
//! Nothing here is logged that names anyone: the log has error codes, times and counts.

use std::{
    collections::{HashMap, VecDeque},
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, MutexGuard, RwLock},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tokio::sync::{Semaphore, SemaphorePermit};
use tracing::{debug, info};

use crate::{
    cache::{Limits, Lru},
    net,
    view::{CareerLookup, RiotId, WegameStatus},
};

/// WeGame's site, where its API is.
pub const BASE: &str = "https://www.wegame.com.cn";
/// The API's address, whose cookies a request sends: what the shell reads from the login window.
pub const API_URL: &str = "https://www.wegame.com.cn/api/v1/wegame.pallas.game.LolBattle/";
/// WeGame's 战绩 page, which the login window keeps loaded and every request names as its referrer:
/// calls made from WeGame's home page were refused as a login expired (8000120) where the same
/// calls from here answered (step 0, 2026-12-08). It has no login of its own ([`HOME_PAGE`]).
pub const STATS_PAGE: &str = "https://www.wegame.com.cn/helper/lol/v2/index.html";
/// WeGame's home page, whose top bar logs in (QQ's or WeChat's code), as 登录 WeGame shows it.
pub const HOME_PAGE: &str = "https://www.wegame.com.cn/home/";
const SEARCH: &str = "/api/v1/wegame.pallas.game.LolBattle/SearchPlayer";
const CHAMPION: &str = "/api/v1/wegame.pallas.game.LolBattle/GetChampion";
/// The headers the 战绩 page's own requests carry.
const ORIGIN: &str = "https://www.wegame.com.cn";
const CALLER: &str = "wegame.pallas.web.LolBattle";
const FROM: &str = "lol_helper";
/// One request at most this long, connecting included.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Requests one game may make, champ select and the game after it together (by `game_id`).
pub const GAME_BUDGET: u32 = 30;
/// The games whose spending is remembered, so a view of the last game cannot start the next one's
/// count again.
const BUDGETS_KEPT: usize = 4;
/// Requests out at once, across every player.
const SLOTS: usize = 2;
/// Between the starts of two requests.
pub const SPACING: Duration = Duration::from_millis(600);
/// How long a player's account, or the finding that there is none to be had, is kept.
const MATCH_TTL: Duration = Duration::from_secs(24 * 3600);
/// How long an account's champions are kept, and how many accounts' at most.
const CHAMPIONS_TTL: Duration = Duration::from_secs(30 * 60);
const CHAMPIONS_KEPT: usize = 200;
/// A player whose request failed is not asked for again before this.
const FAILED_TTL: Duration = Duration::from_secs(5 * 60);
/// WeGame asked for a human check: nothing goes for this long.
const PAUSE: Duration = Duration::from_secs(30 * 60);

/// Answers that mean the login is no longer valid; 8000120, `登录信息过期`, came for calls made
/// from WeGame's home page (2026-12-08).
const EXPIRED_CODES: [i64; 4] = [8000102, 8025004, 8025009, 8000120];
/// WeGame wants a human check.
const VERIFY_CODE: i64 = 8000022;
/// The player keeps their record from others.
const HIDDEN_CODES: [i64; 2] = [8000009, 8000021];
const HIDDEN_NAME: &str = "WG_COMM_ERR_USER_CONFIG_LIMIT";
/// No such player, or an account closed since.
const NOT_FOUND_CODES: [i64; 2] = [8000004, 8000023];
/// The request's form was refused: the API changed under winer.
const INCOMPATIBLE_CODES: [i64; 2] = [8000119, 8000101];

/// The user's WeGame login, as the shell holds it.
pub trait WegameSession: Send + Sync {
    /// The Cookie header of the user's WeGame login, or `None` while logged out.
    fn cookie_header(&self) -> Pin<Box<dyn Future<Output = Option<String>> + Send + '_>>;
}

/// What an answer that is not a success means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// The login is no longer valid.
    Expired,
    /// A human check is wanted.
    Verify,
    Hidden,
    NotFound,
    /// The request's form was refused.
    Incompatible,
    /// Anything else: HTTP, a timeout, a code not known.
    Failed,
}

/// What `result.error_code` and `result.error_message` say; a code not known is a failure.
pub(crate) fn classify(code: &Value, message: &str) -> Result<(), Failure> {
    if message.contains(HIDDEN_NAME) || code.as_str() == Some(HIDDEN_NAME) {
        return Err(Failure::Hidden);
    }
    let Some(code) = number(code) else {
        return Err(Failure::Failed);
    };
    Err(match code {
        0 => return Ok(()),
        code if EXPIRED_CODES.contains(&code) => Failure::Expired,
        VERIFY_CODE => Failure::Verify,
        code if HIDDEN_CODES.contains(&code) => Failure::Hidden,
        code if NOT_FOUND_CODES.contains(&code) => Failure::NotFound,
        code if INCOMPATIBLE_CODES.contains(&code) => Failure::Incompatible,
        _ => Failure::Failed,
    })
}

/// A number, or a number written as text.
fn number(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
}

/// Text, or a number as text.
fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.trim().to_owned()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
    .filter(|text| !text.is_empty())
}

fn count(value: &Value) -> u32 {
    number(value)
        .and_then(|number| u32::try_from(number).ok())
        .unwrap_or(0)
}

/// An answer's body as far as it says: `Ok` with the whole of it where `result` says success (or
/// is missing while `key`, what the request is for, is there).
fn answer(body: &[u8], key: &str) -> Result<Value, (Failure, Value)> {
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return Err((Failure::Failed, Value::Null));
    };
    match value.get("result") {
        Some(result) => {
            let code = result.get("error_code").cloned().unwrap_or(Value::Null);
            let message = result
                .get("error_message")
                .and_then(Value::as_str)
                .unwrap_or_default();
            classify(&code, message).map_err(|failure| (failure, code))?;
            Ok(value)
        }
        None if value.get(key).is_some() => Ok(value),
        None => Err((Failure::Failed, Value::Null)),
    }
}

/// A WeGame account: the id and the area (大区) its record is asked for with.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Account {
    pub openid: String,
    pub area: u32,
}

/// One of a search's players.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Candidate {
    pub account: Account,
    /// `tag_num`: the Riot ID's tag.
    pub tag: String,
}

/// A champion's games as WeGame counts them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Games {
    pub total: u32,
    pub wins: u32,
}

type Champions = HashMap<i64, Games>;

/// The search's `players`, those with an id and an area.
pub(crate) fn candidates(answer: &Value) -> Vec<Candidate> {
    answer
        .get("players")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|player| {
            let openid = text(player.get("openid")?)?;
            let area = u32::try_from(number(player.get("area")?)?).ok()?;
            let tag = player.get("tag_num").and_then(text).unwrap_or_default();
            Some(Candidate {
                account: Account { openid, area },
                tag,
            })
        })
        .collect()
}

/// `champion_list`'s games by champion.
pub(crate) fn champions(answer: &Value) -> Champions {
    answer
        .get("champion_list")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|champion| {
            let id = number(champion.get("champion_id")?)?;
            let total = champion.get("total").map_or(0, count);
            let wins = champion.get("wins").map_or(0, count).min(total);
            Some((id, Games { total, wins }))
        })
        .collect()
}

/// Which of a search's players is the one sought.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    One(Account),
    None,
    Many,
}

/// The one candidate whose `tag_num` is `tag` and whose area is among `areas` (any, where the
/// platform is not known); none or several are not guessed between.
pub(crate) fn choose(candidates: &[Candidate], tag: &str, areas: Option<&[u32]>) -> Choice {
    let tag = tag.trim();
    let mut fitting = candidates.iter().filter(|candidate| {
        !tag.is_empty()
            && candidate.tag.eq_ignore_ascii_case(tag)
            && areas.is_none_or(|areas| areas.contains(&candidate.account.area))
    });
    match (fitting.next(), fitting.next()) {
        (Some(one), None) => Choice::One(one.account.clone()),
        (None, _) => Choice::None,
        (Some(_), Some(_)) => Choice::Many,
    }
}

/// The areas (大区) a platform's players are in: one each, or a merged region's several, after
/// LeagueAkari's platform table; `None` for a platform not known, whose candidates are told apart
/// by their tag alone. By platform id and area number, never by a region's Chinese name.
pub fn areas(platform: &str) -> Option<&'static [u32]> {
    const AREAS: [(&str, &[u32]); 8] = [
        ("HN1", &[1]),
        ("HN10", &[14]),
        ("BGP2", &[31]),
        ("NJ100", &[3, 7, 10, 19, 21, 22, 23, 30]),
        ("GZ100", &[4, 8, 11, 15, 24, 25]),
        ("CQ100", &[5, 13, 17, 18, 27]),
        ("TJ100", &[2, 9, 20]),
        ("TJ101", &[6, 12, 16, 26]),
    ];
    let platform = platform.trim();
    AREAS
        .iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(platform))
        .map(|(_, areas)| *areas)
}

/// A search by `nickname`: a full Riot ID (`name#tag`) or a name. Only these keys: one more is
/// refused (8000119).
pub(crate) fn search_body(nickname: &str) -> Value {
    json!({"nickname": nickname, "from_src": FROM})
}

/// The champions of `account`. Without `flag`: `flag: 2` answered the same (step 0).
pub(crate) fn champion_body(account: &Account) -> Value {
    json!({"account_type": 2, "id": account.openid, "area": account.area, "from_src": FROM})
}

/// Two requests out at most, their starts [`SPACING`] apart, in the order asked.
pub(crate) struct Limiter {
    slots: Semaphore,
    next: tokio::sync::Mutex<Option<tokio::time::Instant>>,
    spacing: Duration,
}

impl Limiter {
    pub(crate) fn new(slots: usize, spacing: Duration) -> Self {
        Self {
            slots: Semaphore::new(slots),
            next: tokio::sync::Mutex::new(None),
            spacing,
        }
    }

    /// Waits for a slot, then for the spacing since the last start; the request may start then,
    /// and holds the slot until the permit goes.
    pub(crate) async fn acquire(&self) -> SemaphorePermit<'_> {
        let slot = self
            .slots
            .acquire()
            .await
            .expect("the limiter is never closed");
        let mut next = self.next.lock().await;
        if let Some(at) = *next {
            tokio::time::sleep_until(at).await;
        }
        *next = Some(tokio::time::Instant::now() + self.spacing);
        slot
    }
}

/// A seat's player, to be looked up: who, and by what Riot ID.
#[derive(Clone, Debug)]
pub struct Wanted {
    pub puuid: String,
    pub riot_id: RiotId,
}

/// One player's lookup, from the queue.
#[derive(Debug)]
pub struct Job {
    puuid: String,
    riot_id: RiotId,
    areas: Option<&'static [u32]>,
    game_id: i64,
    generation: u64,
    epoch: u64,
}

/// What a lookup changed, for the service to pass on.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Ran {
    /// The login's status changed ([`State::status`]).
    pub status_changed: bool,
    /// WeGame asked for a human check: [`State::resume`] is due this long from now.
    pub paused_for: Option<Duration>,
    /// A player's figures, or why there are none, were written.
    pub wrote: bool,
}

/// What the login window's check of a fresh login found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WegameCheck {
    /// WeGame answered as for a valid login.
    Confirmed,
    /// Nothing to search for (no client connected): the cookie alone is taken.
    Unchecked,
    /// Not valid (yet): the login goes on.
    Expired,
    Failed,
    /// The request's form was refused: winer stops asking.
    Incompatible,
}

/// A player as the source has them.
#[derive(Clone, Debug)]
enum Player {
    /// Queued or being asked (the `generation`th lookup).
    Loading {
        generation: u64,
    },
    Found(Account),
    Hidden(Instant),
    NotFound(Instant),
    Ambiguous(Instant),
    Failed(Instant),
    /// The game's requests ran out before the player's turn.
    OverBudget(i64),
}

struct Book {
    /// What the snapshot shows; `None` while the feature is off.
    status: Option<WegameStatus>,
    /// A request's form was refused this run.
    incompatible: bool,
    /// A human check was asked for: until then, nothing goes.
    paused: Option<(Instant, i64)>,
    /// Changes whenever everything out is to be dropped: stopped, logged out, expired, paused.
    epoch: u64,
    generation: u64,
    /// Requests made by game, the newest last.
    budgets: VecDeque<(i64, u32)>,
    players: HashMap<String, Player>,
    /// Players' accounts, by puuid, with when they were found.
    accounts: HashMap<String, (Account, Instant)>,
    champions: Lru<Account, (Arc<Champions>, Instant)>,
    queue: VecDeque<Job>,
    workers: usize,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            status: None,
            incompatible: false,
            paused: None,
            epoch: 0,
            generation: 0,
            budgets: VecDeque::new(),
            players: HashMap::new(),
            accounts: HashMap::new(),
            champions: Lru::new(Limits {
                entries: CHAMPIONS_KEPT,
                bytes: usize::MAX,
                idle: CHAMPIONS_TTL,
            }),
            queue: VecDeque::new(),
            workers: 0,
        }
    }
}

/// What an epoch ms is `wait` after now.
fn epoch_ms_in(wait: Duration) -> i64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64);
    now.saturating_add(i64::try_from(wait.as_millis()).unwrap_or(i64::MAX))
}

impl Book {
    /// Requests may go: logged in, and nothing has dropped `epoch`'s since.
    fn open(&self, epoch: u64) -> bool {
        self.epoch == epoch && self.status == Some(WegameStatus::LoggedIn) && !self.incompatible
    }

    /// Drops the queue and whatever is out: every answer still to come is for an older epoch.
    fn drop_out(&mut self) {
        self.epoch += 1;
        self.queue.clear();
        self.players
            .retain(|_, player| !matches!(player, Player::Loading { .. }));
    }

    /// The status to show for what the shell says, as the rules have it.
    fn shown(&self, status: WegameStatus, now: Instant) -> WegameStatus {
        if self.incompatible {
            return WegameStatus::Incompatible;
        }
        match (status, self.paused) {
            (WegameStatus::LoggedIn, Some((until, at))) if now < until => {
                WegameStatus::Paused { until: at }
            }
            _ => status,
        }
    }

    fn set(&mut self, status: Option<WegameStatus>) -> bool {
        let changed = self.status != status;
        self.status = status;
        changed
    }

    /// The requests game `game_id` has made.
    fn spent(&self, game_id: i64) -> u32 {
        self.budgets
            .iter()
            .find(|(game, _)| *game == game_id)
            .map_or(0, |(_, used)| *used)
    }

    /// Takes one of game `game_id`'s requests, unless they are spent.
    fn take(&mut self, game_id: i64) -> bool {
        if !self.budgets.iter().any(|(game, _)| *game == game_id) {
            self.budgets.push_back((game_id, 0));
            while self.budgets.len() > BUDGETS_KEPT {
                self.budgets.pop_front();
            }
        }
        let Some((_, used)) = self.budgets.iter_mut().find(|(game, _)| *game == game_id) else {
            return false;
        };
        if *used >= GAME_BUDGET {
            info!(
                game_id,
                requests = *used,
                "WeGame: the game's requests are spent"
            );
            return false;
        }
        *used += 1;
        true
    }

    /// The account of `puuid` found within the day.
    fn account(&self, puuid: &str, now: Instant) -> Option<Account> {
        self.accounts
            .get(puuid)
            .filter(|(_, at)| now.saturating_duration_since(*at) < MATCH_TTL)
            .map(|(account, _)| account.clone())
    }

    /// `account`'s champions read within the half hour.
    fn champions_of(&mut self, account: &Account, now: Instant) -> Option<Arc<Champions>> {
        self.champions
            .get(account, now)
            .filter(|(_, at)| now.saturating_duration_since(*at) < CHAMPIONS_TTL)
            .map(|(champions, _)| champions.clone())
    }

    /// Whether `puuid` is to be looked up for game `game_id` at `now`.
    fn due(&mut self, puuid: &str, game_id: i64, now: Instant) -> bool {
        let since = |at: &Instant| now.saturating_duration_since(*at);
        match self.players.get(puuid).cloned() {
            None => true,
            Some(Player::Loading { .. }) => false,
            Some(Player::Found(account)) => self.champions_of(&account, now).is_none(),
            Some(Player::Hidden(at) | Player::NotFound(at) | Player::Ambiguous(at)) => {
                since(&at) >= MATCH_TTL
            }
            Some(Player::Failed(at)) => since(&at) >= FAILED_TTL,
            Some(Player::OverBudget(game)) => game != game_id,
        }
    }

    /// Lets go of what has expired and is not being asked for.
    fn prune(&mut self, now: Instant) {
        let since = |at: &Instant| now.saturating_duration_since(*at);
        self.accounts.retain(|_, (_, at)| since(at) < MATCH_TTL);
        let (accounts, budgets) = (&self.accounts, &self.budgets);
        self.players.retain(|puuid, player| match player {
            Player::Loading { .. } => true,
            // Its account is searched for again past the day.
            Player::Found(_) => accounts.contains_key(puuid),
            Player::Hidden(at) | Player::NotFound(at) | Player::Ambiguous(at) => {
                since(at) < MATCH_TTL
            }
            Player::Failed(at) => since(at) < FAILED_TTL,
            Player::OverBudget(game) => budgets.iter().any(|(kept, _)| kept == game),
        });
        self.champions.sweep(now);
    }
}

/// How one of a lookup's requests went.
enum Asked {
    Answer(Value),
    Failed(Failure),
    /// The game's requests are spent.
    OverBudget,
    /// Nothing more is to go for the lookup: stopped, logged out, expired or paused meanwhile.
    Stop,
}

/// How the search for a player's account went.
enum Search {
    Found(Account),
    Done(Player),
    Stop,
}

/// The source's state: the session, the login's status, what is known of each player, the queue
/// and the budget.
pub struct State {
    session: RwLock<Option<Arc<dyn WegameSession>>>,
    book: Mutex<Book>,
    limiter: Limiter,
    base: String,
    http: fn() -> Result<&'static reqwest::Client, String>,
}

impl Default for State {
    fn default() -> Self {
        Self::with(BASE, SPACING, net::web_client)
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl State {
    /// A source asking `base`, the starts of its requests `spacing` apart, through `http`'s client.
    pub(crate) fn with(
        base: &str,
        spacing: Duration,
        http: fn() -> Result<&'static reqwest::Client, String>,
    ) -> Self {
        Self {
            session: RwLock::new(None),
            book: Mutex::new(Book::default()),
            limiter: Limiter::new(SLOTS, spacing),
            base: base.to_owned(),
            http,
        }
    }

    pub fn set_session(&self, session: Arc<dyn WegameSession>) {
        *self
            .session
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(session);
    }

    pub fn status(&self) -> Option<WegameStatus> {
        lock(&self.book).status
    }

    /// The shell's word on the login (`LoggedIn` once confirmed, `LoggedOut` as the feature starts
    /// or the user logs out). An incompatible API stays so for the run whatever it says, a pause
    /// holds until it ends, and a login confirmed lifts an expiry. Returns whether the status
    /// changed.
    pub fn set_status(&self, status: WegameStatus, now: Instant) -> bool {
        let mut book = lock(&self.book);
        let shown = book.shown(status, now);
        if shown != WegameStatus::LoggedIn {
            book.drop_out();
        }
        book.set(Some(shown))
    }

    /// The feature is off, or the user logged out: the queue goes, an answer still out is dropped,
    /// and what was learned is let go. Returns whether the status changed.
    pub fn stop(&self) -> bool {
        let mut book = lock(&self.book);
        book.drop_out();
        book.players.clear();
        book.accounts.clear();
        book.champions.clear();
        book.set(None)
    }

    /// The pause asked for is over at `now`: logged in again. Returns whether the status changed.
    pub fn resume(&self, now: Instant) -> bool {
        let mut book = lock(&self.book);
        match book.paused {
            Some((until, _)) if now >= until => {}
            _ => return false,
        }
        book.paused = None;
        if matches!(book.status, Some(WegameStatus::Paused { .. })) {
            info!("WeGame: the pause is over");
            book.set(Some(WegameStatus::LoggedIn))
        } else {
            false
        }
    }

    /// How long the pause asked for still runs at `now`, while the status shows it: [`Self::resume`]
    /// is due then.
    pub fn pause_left(&self, now: Instant) -> Option<Duration> {
        let book = lock(&self.book);
        match (book.status, book.paused) {
            (Some(WegameStatus::Paused { .. }), Some((until, _))) => {
                Some(until.saturating_duration_since(now))
            }
            _ => None,
        }
    }

    /// The figures for `puuid` with `champion_id` as known now, or why there are none; `None`
    /// unless logged in, and for a seat without a champion.
    pub fn career(&self, puuid: &str, champion_id: i64) -> Option<CareerLookup> {
        if champion_id <= 0 {
            return None;
        }
        let mut book = lock(&self.book);
        // Not logged in: every seat says why it has nothing; off (`None`), nothing shows.
        match book.status? {
            WegameStatus::LoggedIn => {}
            WegameStatus::LoggedOut => return Some(CareerLookup::LoggedOut),
            WegameStatus::Expired => return Some(CareerLookup::Expired),
            WegameStatus::Paused { .. } => return Some(CareerLookup::Paused),
            WegameStatus::Incompatible => return Some(CareerLookup::Incompatible),
        }
        Some(match book.players.get(puuid)?.clone() {
            Player::Loading { .. } => CareerLookup::Loading,
            Player::Found(account) => {
                // Let go of since, it is queued again as the view is drawn.
                let Some(champions) = book.champions_of(&account, Instant::now()) else {
                    return Some(CareerLookup::Loading);
                };
                let games = champions.get(&champion_id).copied().unwrap_or_default();
                CareerLookup::Found {
                    total: games.total,
                    wins: games.wins,
                    // Zero for every champion seen in step 0: not shown.
                    season_total: None,
                    season_wins: None,
                }
            }
            Player::Hidden(_) => CareerLookup::Hidden,
            Player::NotFound(_) => CareerLookup::NotFound,
            Player::Ambiguous(_) => CareerLookup::Ambiguous,
            Player::Failed(_) => CareerLookup::Failed,
            Player::OverBudget(_) => CareerLookup::OverBudget,
        })
    }

    /// Queues the players of game `game_id` on `platform` whose figures are due, in `wanted`'s
    /// order; one found when the game's requests are spent is over budget at once. Returns how
    /// many workers to start, each to take [`Self::next_job`] until it answers `None`.
    pub fn want(&self, game_id: i64, platform: &str, wanted: &[Wanted], now: Instant) -> usize {
        let mut book = lock(&self.book);
        if !book.open(book.epoch) {
            return 0;
        }
        book.prune(now);
        let areas = areas(platform);
        for wanted in wanted {
            if !book.due(&wanted.puuid, game_id, now) {
                continue;
            }
            if book.spent(game_id) >= GAME_BUDGET {
                book.players
                    .insert(wanted.puuid.clone(), Player::OverBudget(game_id));
                continue;
            }
            book.generation += 1;
            let generation = book.generation;
            book.players
                .insert(wanted.puuid.clone(), Player::Loading { generation });
            let epoch = book.epoch;
            book.queue.push_back(Job {
                puuid: wanted.puuid.clone(),
                riot_id: wanted.riot_id.clone(),
                areas,
                game_id,
                generation,
                epoch,
            });
        }
        let start = SLOTS.saturating_sub(book.workers).min(book.queue.len());
        book.workers += start;
        start
    }

    /// The next lookup queued; `None` once there is none, and the worker asking stops.
    pub fn next_job(&self) -> Option<Job> {
        let mut book = lock(&self.book);
        let job = book.queue.pop_front();
        if job.is_none() {
            book.workers = book.workers.saturating_sub(1);
        }
        job
    }

    /// Looks the player of `job` up as of `now`: their account (kept, or searched for by the full
    /// Riot ID, then by the name where that finds nobody), then their champions (kept, or asked
    /// for).
    pub async fn run(&self, job: Job, now: Instant) -> Ran {
        let mut ran = Ran::default();
        let kept = lock(&self.book).account(&job.puuid, now);
        let account = match kept {
            Some(account) => account,
            None => match self.search(&job, now, &mut ran).await {
                Search::Found(account) => account,
                Search::Done(player) => {
                    self.finish(&job, player, &mut ran);
                    return ran;
                }
                Search::Stop => return ran,
            },
        };
        if lock(&self.book).champions_of(&account, now).is_some() {
            self.finish(&job, Player::Found(account), &mut ran);
            return ran;
        }
        let player = match self
            .ask(&job, CHAMPION, champion_body(&account), now, &mut ran)
            .await
        {
            Asked::Answer(answer) => {
                let champions = Arc::new(champions(&answer));
                let mut book = lock(&self.book);
                if book.open(job.epoch) {
                    book.champions
                        .insert(account.clone(), (champions, now), 1, now);
                }
                Player::Found(account)
            }
            Asked::Failed(failure) => after(failure, now),
            Asked::OverBudget => Player::OverBudget(job.game_id),
            Asked::Stop => return ran,
        };
        self.finish(&job, player, &mut ran);
        ran
    }

    /// The account of `job`'s player: by the full Riot ID, then, where that finds nobody, by the
    /// name, the candidates told apart by tag and region.
    async fn search(&self, job: &Job, now: Instant, ran: &mut Ran) -> Search {
        let RiotId {
            game_name,
            tag_line,
        } = &job.riot_id;
        let tag = tag_line.trim();
        let full = (!tag.is_empty()).then(|| format!("{game_name}#{tag}"));
        for nickname in full.iter().chain(std::iter::once(game_name)) {
            match self.ask(job, SEARCH, search_body(nickname), now, ran).await {
                Asked::Answer(answer) => match choose(&candidates(&answer), tag, job.areas) {
                    Choice::One(account) => {
                        let mut book = lock(&self.book);
                        if book.open(job.epoch) {
                            book.accounts
                                .insert(job.puuid.clone(), (account.clone(), now));
                        }
                        return Search::Found(account);
                    }
                    Choice::Many => return Search::Done(Player::Ambiguous(now)),
                    Choice::None => {}
                },
                // Nobody by that one: the name may find them.
                Asked::Failed(Failure::NotFound) => {}
                Asked::Failed(failure) => return Search::Done(after(failure, now)),
                Asked::OverBudget => return Search::Done(Player::OverBudget(job.game_id)),
                Asked::Stop => return Search::Stop,
            }
        }
        Search::Done(Player::NotFound(now))
    }

    /// Writes what `job` found, if it is still the lookup awaited for its player.
    fn finish(&self, job: &Job, player: Player, ran: &mut Ran) {
        let mut book = lock(&self.book);
        let awaited = matches!(
            book.players.get(&job.puuid),
            Some(Player::Loading { generation }) if *generation == job.generation
        );
        if awaited && book.epoch == job.epoch {
            book.players.insert(job.puuid.clone(), player);
            ran.wrote = true;
        }
    }

    fn session(&self) -> Option<Arc<dyn WegameSession>> {
        self.session
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// The cookie of the login, once a slot is free, while `epoch`'s requests may still go.
    async fn cookie(&self, epoch: u64) -> Option<String> {
        let session = self.session()?;
        let cookie = session.cookie_header().await?;
        lock(&self.book).open(epoch).then_some(cookie)
    }

    /// One of `job`'s requests, within the game's budget, as the answer leaves the source:
    /// an expired login, a human check or a refused form stops every request.
    async fn ask(&self, job: &Job, path: &str, body: Value, now: Instant, ran: &mut Ran) -> Asked {
        let _slot = self.limiter.acquire().await;
        if !lock(&self.book).open(job.epoch) {
            return Asked::Stop;
        }
        let Some(cookie) = self.cookie(job.epoch).await else {
            // Logged in as far as winer knew, with no login to send: as good as expired.
            if lock(&self.book).open(job.epoch) {
                info!("WeGame: no login to send");
                self.fail(job.epoch, Failure::Expired, now, ran);
            }
            return Asked::Stop;
        };
        if !lock(&self.book).take(job.game_id) {
            return Asked::OverBudget;
        }
        match self.post(path, &cookie, &body).await {
            Ok(answer) => Asked::Answer(answer),
            Err(failure @ (Failure::Expired | Failure::Verify | Failure::Incompatible)) => {
                self.fail(job.epoch, failure, now, ran);
                Asked::Stop
            }
            Err(failure) => Asked::Failed(failure),
        }
    }

    /// What an answer at `now` that stops every request does to the source, while `epoch`'s are
    /// current.
    fn fail(&self, epoch: u64, failure: Failure, now: Instant, ran: &mut Ran) {
        let mut book = lock(&self.book);
        if book.epoch != epoch {
            return;
        }
        let status = match failure {
            Failure::Expired => WegameStatus::Expired,
            Failure::Verify => {
                let until = epoch_ms_in(PAUSE);
                book.paused = Some((now + PAUSE, until));
                ran.paused_for = Some(PAUSE);
                WegameStatus::Paused { until }
            }
            Failure::Incompatible => {
                book.incompatible = true;
                WegameStatus::Incompatible
            }
            Failure::Hidden | Failure::NotFound | Failure::Failed => return,
        };
        info!(?status, "WeGame: every request stops");
        book.drop_out();
        if book.status.is_some() {
            ran.status_changed |= book.set(Some(status));
        }
    }

    /// Posts `body` to `path` with the login's `cookie`, as the 战绩 page does.
    async fn post(&self, path: &str, cookie: &str, body: &Value) -> Result<Value, Failure> {
        use reqwest::header::{CONTENT_TYPE, COOKIE, ORIGIN as ORIGIN_HEADER, REFERER};
        let endpoint = path.rsplit('/').next().unwrap_or(path);
        let started = Instant::now();
        let client = (self.http)().map_err(|error| {
            debug!(%error, "WeGame: no HTTP client");
            Failure::Failed
        })?;
        let sent = client
            .post(format!("{}{path}", self.base))
            .header(CONTENT_TYPE, "application/json")
            .header(ORIGIN_HEADER, ORIGIN)
            .header(REFERER, STATS_PAGE)
            .header("trpc-caller", CALLER)
            .header(COOKIE, cookie)
            .timeout(REQUEST_TIMEOUT)
            .body(body.to_string())
            .send()
            .await;
        let ms = started.elapsed().as_millis() as u64;
        let response = match sent {
            Ok(response) => response,
            Err(error) => {
                debug!(
                    endpoint,
                    ms,
                    timeout = error.is_timeout(),
                    "WeGame: no answer"
                );
                return Err(Failure::Failed);
            }
        };
        let status = response.status().as_u16();
        if status != 200 {
            debug!(endpoint, status, ms, "WeGame: refused");
            return Err(Failure::Failed);
        }
        let Ok(bytes) = response.bytes().await else {
            debug!(endpoint, ms, "WeGame: the answer broke off");
            return Err(Failure::Failed);
        };
        let key = if path == SEARCH {
            "players"
        } else {
            "champion_list"
        };
        match answer(&bytes, key) {
            Ok(answer) => {
                debug!(endpoint, ms, "WeGame: answered");
                Ok(answer)
            }
            Err((failure, code)) => {
                debug!(endpoint, %code, ?failure, ms, "WeGame: answered with an error");
                Err(failure)
            }
        }
    }

    /// Whether the login in the window works: one search for `me`, outside any game's budget.
    pub async fn confirm(&self, me: &RiotId) -> WegameCheck {
        let _slot = self.limiter.acquire().await;
        if lock(&self.book).incompatible {
            return WegameCheck::Incompatible;
        }
        let cookie = match self.session() {
            Some(session) => session.cookie_header().await,
            None => None,
        };
        let Some(cookie) = cookie else {
            return WegameCheck::Expired;
        };
        let nickname = format!("{}#{}", me.game_name, me.tag_line.trim());
        match self.post(SEARCH, &cookie, &search_body(&nickname)).await {
            // The login answered, whoever it found.
            Ok(_) | Err(Failure::Hidden | Failure::NotFound) => WegameCheck::Confirmed,
            Err(Failure::Expired) => WegameCheck::Expired,
            Err(Failure::Verify) => {
                // A valid login that is to wait: the pause holds once it is taken.
                let mut book = lock(&self.book);
                book.paused = Some((Instant::now() + PAUSE, epoch_ms_in(PAUSE)));
                info!("WeGame: a human check is asked for, pausing");
                WegameCheck::Confirmed
            }
            Err(Failure::Incompatible) => {
                let mut book = lock(&self.book);
                book.incompatible = true;
                book.drop_out();
                if book.status.is_some() {
                    book.set(Some(WegameStatus::Incompatible));
                }
                WegameCheck::Incompatible
            }
            Err(Failure::Failed) => WegameCheck::Failed,
        }
    }
}

/// What a lookup's failure leaves the player as.
fn after(failure: Failure, now: Instant) -> Player {
    match failure {
        Failure::Hidden => Player::Hidden(now),
        Failure::NotFound => Player::NotFound(now),
        _ => Player::Failed(now),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::atomic::{AtomicUsize, Ordering},
    };

    use super::*;

    // ---- The fake WeGame: answers by path, and remembers what it was asked ----

    #[derive(Clone, Debug)]
    struct Seen {
        path: String,
        /// Lowercased.
        head: String,
        body: Value,
    }

    struct Fake {
        base: String,
        seen: Arc<Mutex<Vec<Seen>>>,
    }

    impl Fake {
        fn seen(&self) -> Vec<Seen> {
            lock(&self.seen).clone()
        }

        fn count(&self) -> usize {
            lock(&self.seen).len()
        }
    }

    /// A local server answering every request with `answer(path, body)`: a status and a body.
    fn fake(answer: impl Fn(&str, &Value) -> (u16, String) + Send + 'static) -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut bytes = Vec::new();
                let mut chunk = [0u8; 4096];
                let (head, body) = loop {
                    let read = stream.read(&mut chunk).unwrap_or(0);
                    if read == 0 {
                        break (String::new(), Vec::new());
                    }
                    bytes.extend_from_slice(&chunk[..read]);
                    if let Some(end) = bytes.windows(4).position(|b| b == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&bytes[..end]).to_string();
                        let length = head
                            .to_ascii_lowercase()
                            .lines()
                            .find_map(|l| {
                                l.strip_prefix("content-length:")
                                    .and_then(|n| n.trim().parse::<usize>().ok())
                            })
                            .unwrap_or(0);
                        if bytes.len() >= end + 4 + length {
                            break (head, bytes[end + 4..end + 4 + length].to_vec());
                        }
                    }
                };
                let path = head
                    .lines()
                    .next()
                    .and_then(|line| line.split(' ').nth(1))
                    .unwrap_or_default()
                    .to_owned();
                let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                lock(&record).push(Seen {
                    path: path.clone(),
                    head: head.to_ascii_lowercase(),
                    body: body.clone(),
                });
                let (status, text) = answer(&path, &body);
                let response = format!(
                    "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                    text.len()
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        Fake { base, seen }
    }

    struct FakeSession(Option<String>);

    impl WegameSession for FakeSession {
        fn cookie_header(&self) -> Pin<Box<dyn Future<Output = Option<String>> + Send + '_>> {
            Box::pin(async move { self.0.clone() })
        }
    }

    /// A source asking `fake`, its requests not spaced out, logged in with a fixed cookie.
    fn source(fake: &Fake) -> State {
        let state = State::with(&fake.base, Duration::ZERO, net::client);
        state.set_session(Arc::new(FakeSession(Some(
            "tgp_id=42; tgp_ticket=T".into(),
        ))));
        state.set_status(WegameStatus::LoggedIn, Instant::now());
        state
    }

    fn ok(rest: Value) -> String {
        let mut body = json!({"result": {"error_code": 0, "error_message": "success"}});
        if let (Some(body), Some(rest)) = (body.as_object_mut(), rest.as_object()) {
            body.extend(rest.clone());
        }
        body.to_string()
    }

    fn failure(code: i64) -> String {
        json!({"result": {"error_code": code, "error_message": "x"}}).to_string()
    }

    /// One search player, in the fields step 0 printed (`openid, area, icon_id, level, tier,
    /// queue, tag_num`), made up.
    fn player(openid: &str, area: u32, tag: &str) -> Value {
        json!({"openid": openid, "area": area, "icon_id": 29, "level": 30, "tier": 255,
               "queue": 255, "tag_num": tag})
    }

    /// A champion list in the fields step 0 printed, made up.
    fn champion_list() -> Value {
        json!({"champion_list": [
            {"champion_id": 103, "total": 3000, "wins": 1350, "expire_day": 0, "used_exp": 12,
             "instance_id": 1, "lanes": [], "sid_exp": 0, "sid_total": 0, "sid_wins": 0},
            {"champion_id": 64, "total": 234, "wins": 120, "expire_day": 0, "used_exp": 3,
             "instance_id": 2, "lanes": [], "sid_exp": 0, "sid_total": 0, "sid_wins": 0},
        ]})
    }

    /// WeGame as it would answer for players found by their full Riot ID: `name#tag` finds the
    /// player tagged `tag` in area 4 (GZ100).
    fn wegame() -> Fake {
        fake(|path, body| {
            if path.ends_with("SearchPlayer") {
                let nickname = body["nickname"].as_str().unwrap_or_default();
                let players = match nickname.split_once('#') {
                    Some((name, tag)) => vec![player(&format!("open-{name}"), 4, tag)],
                    None => Vec::new(),
                };
                (200, ok(json!({"players": players})))
            } else {
                (200, ok(champion_list()))
            }
        })
    }

    fn wanted(puuid: &str, name: &str, tag: &str) -> Wanted {
        Wanted {
            puuid: puuid.into(),
            riot_id: RiotId {
                game_name: name.into(),
                tag_line: tag.into(),
            },
        }
    }

    /// Runs every queued lookup, one worker after the other, as of `now`; returns what they did.
    async fn drain(state: &State, workers: usize, now: Instant) -> Vec<Ran> {
        let mut ran = Vec::new();
        for _ in 0..workers {
            while let Some(job) = state.next_job() {
                ran.push(state.run(job, now).await);
            }
        }
        ran
    }

    fn found(total: u32, wins: u32) -> Option<CareerLookup> {
        Some(CareerLookup::Found {
            total,
            wins,
            season_total: None,
            season_wins: None,
        })
    }

    // ---- Requests and answers ----

    #[test]
    fn the_searches_and_the_champion_query_carry_only_their_keys_and_no_flag() {
        let keys = |body: &Value| {
            let mut keys: Vec<String> = body.as_object().unwrap().keys().cloned().collect();
            keys.sort();
            keys
        };
        // The full Riot ID's search and the name's: the same keys.
        for nickname in ["某人#12345", "某人"] {
            let body = search_body(nickname);
            assert_eq!(keys(&body), ["from_src", "nickname"]);
            assert_eq!(body["nickname"], nickname);
            assert_eq!(body["from_src"], "lol_helper");
        }
        let body = champion_body(&Account {
            openid: "open".into(),
            area: 4,
        });
        assert_eq!(keys(&body), ["account_type", "area", "from_src", "id"]);
        assert_eq!(
            body,
            json!({"account_type": 2, "id": "open", "area": 4, "from_src": "lol_helper"}),
            "flag: 2 changed nothing (step 0), so it is not sent"
        );
    }

    #[tokio::test]
    async fn a_request_carries_the_pages_headers_and_the_session() {
        let fake = wegame();
        let state = source(&fake);
        let workers = state.want(1, "GZ100", &[wanted("p1", "某人", "12345")], Instant::now());
        drain(&state, workers, Instant::now()).await;
        let seen = fake.seen();
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert_eq!(
            seen[0].path,
            "/api/v1/wegame.pallas.game.LolBattle/SearchPlayer"
        );
        assert_eq!(
            seen[1].path,
            "/api/v1/wegame.pallas.game.LolBattle/GetChampion"
        );
        for request in &seen {
            assert!(request.head.starts_with("post "), "{}", request.head);
            for header in [
                "content-type: application/json",
                "origin: https://www.wegame.com.cn",
                "referer: https://www.wegame.com.cn/helper/lol/v2/index.html",
                "trpc-caller: wegame.pallas.web.lolbattle",
                "cookie: tgp_id=42; tgp_ticket=t",
            ] {
                assert!(
                    request.head.lines().any(|line| line == header),
                    "{header} in {}",
                    request.head
                );
            }
        }
        assert_eq!(seen[0].body, search_body("某人#12345"));
        assert_eq!(
            seen[1].body,
            champion_body(&Account {
                openid: "open-某人".into(),
                area: 4
            })
        );
    }

    #[test]
    fn answers_read_by_the_field_names_step_0_printed() {
        let search = json!({"players": [
            player("a", 4, "12345"),
            // Numbers where text might be, and text where numbers might be.
            {"openid": "b", "area": "8", "tag_num": 678},
            // Without an id or an area: not a candidate.
            {"area": 4, "tag_num": "1"},
            {"openid": "c", "tag_num": "1"},
        ]});
        assert_eq!(
            candidates(&search),
            vec![
                Candidate {
                    account: Account {
                        openid: "a".into(),
                        area: 4
                    },
                    tag: "12345".into()
                },
                Candidate {
                    account: Account {
                        openid: "b".into(),
                        area: 8
                    },
                    tag: "678".into()
                },
            ]
        );
        assert!(candidates(&json!({})).is_empty(), "no players: none");
        let champions = champions(&champion_list());
        assert_eq!(
            champions.get(&103),
            Some(&Games {
                total: 3000,
                wins: 1350
            })
        );
        assert_eq!(
            champions.get(&64),
            Some(&Games {
                total: 234,
                wins: 120
            })
        );
        assert_eq!(champions.len(), 2);
    }

    #[test]
    fn each_error_code_means_what_the_plan_says() {
        let code = |code: Value| classify(&code, "");
        assert_eq!(code(json!(0)), Ok(()));
        for expired in [8000102, 8025004, 8025009, 8000120] {
            assert_eq!(code(json!(expired)), Err(Failure::Expired), "{expired}");
        }
        assert_eq!(code(json!(8000022)), Err(Failure::Verify));
        for hidden in [8000009, 8000021] {
            assert_eq!(code(json!(hidden)), Err(Failure::Hidden), "{hidden}");
        }
        assert_eq!(
            code(json!("WG_COMM_ERR_USER_CONFIG_LIMIT")),
            Err(Failure::Hidden)
        );
        assert_eq!(
            classify(&json!(-1), "WG_COMM_ERR_USER_CONFIG_LIMIT"),
            Err(Failure::Hidden),
            "named in the message"
        );
        for gone in [8000004, 8000023] {
            assert_eq!(code(json!(gone)), Err(Failure::NotFound), "{gone}");
        }
        for incompatible in [8000119, 8000101] {
            assert_eq!(
                code(json!(incompatible)),
                Err(Failure::Incompatible),
                "{incompatible}"
            );
        }
        // A player who hides their record was not seen in step 0: a code not known fails.
        assert_eq!(code(json!(8000777)), Err(Failure::Failed));
        assert_eq!(code(json!("SOMETHING_ELSE")), Err(Failure::Failed));
    }

    #[test]
    fn a_candidate_is_taken_only_when_it_alone_fits_the_tag_and_the_region() {
        let candidate = |openid: &str, area: u32, tag: &str| Candidate {
            account: Account {
                openid: openid.into(),
                area,
            },
            tag: tag.into(),
        };
        let one = |openid: &str, area| {
            Choice::One(Account {
                openid: openid.into(),
                area,
            })
        };
        let gz = areas("GZ100");
        // The tag tells two players of one name apart.
        let found = [candidate("a", 4, "111"), candidate("b", 4, "222")];
        assert_eq!(choose(&found, "222", gz), one("b", 4));
        assert_eq!(choose(&found, "333", gz), Choice::None);
        // A player of the same Riot ID in another region is not the one.
        let found = [candidate("a", 1, "111"), candidate("b", 8, "111")];
        assert_eq!(choose(&found, "111", gz), one("b", 8), "8 is GZ100's");
        assert_eq!(choose(&found, "111", areas("HN1")), one("a", 1));
        // Two that fit: neither is guessed.
        let found = [candidate("a", 4, "111"), candidate("b", 25, "111")];
        assert_eq!(choose(&found, "111", gz), Choice::Many);
        // A platform not known: the tag alone.
        assert_eq!(areas("XX9"), None);
        assert_eq!(
            choose(&[candidate("a", 99, "111")], "111", None),
            one("a", 99)
        );
        assert_eq!(choose(&found, "111", None), Choice::Many);
        assert_eq!(choose(&[], "111", gz), Choice::None);
    }

    #[test]
    fn platforms_map_to_their_areas() {
        assert_eq!(areas("HN1"), Some(&[1][..]));
        assert_eq!(areas("HN10"), Some(&[14][..]));
        assert_eq!(areas("BGP2"), Some(&[31][..]));
        assert_eq!(areas("NJ100"), Some(&[3, 7, 10, 19, 21, 22, 23, 30][..]));
        assert_eq!(areas("GZ100"), Some(&[4, 8, 11, 15, 24, 25][..]));
        assert_eq!(areas("CQ100"), Some(&[5, 13, 17, 18, 27][..]));
        assert_eq!(areas("TJ100"), Some(&[2, 9, 20][..]));
        assert_eq!(areas("TJ101"), Some(&[6, 12, 16, 26][..]));
        assert_eq!(areas("gz100"), areas("GZ100"), "whatever its case");
        assert_eq!(areas(""), None);
    }

    #[tokio::test(start_paused = true)]
    async fn requests_are_two_at_most_and_start_600_ms_apart() {
        let limiter = Arc::new(Limiter::new(SLOTS, SPACING));
        let out = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let starts = Arc::new(Mutex::new(Vec::new()));
        let mut tasks = Vec::new();
        for _ in 0..6 {
            let (limiter, out, most, starts) =
                (limiter.clone(), out.clone(), most.clone(), starts.clone());
            tasks.push(tokio::spawn(async move {
                let _slot = limiter.acquire().await;
                let now = out.fetch_add(1, Ordering::SeqCst) + 1;
                most.fetch_max(now, Ordering::SeqCst);
                lock(&starts).push(tokio::time::Instant::now());
                // A request answering in 1.5 s.
                tokio::time::sleep(Duration::from_millis(1500)).await;
                out.fetch_sub(1, Ordering::SeqCst);
            }));
        }
        for task in tasks {
            task.await.unwrap();
        }
        assert_eq!(most.load(Ordering::SeqCst), 2);
        let starts = lock(&starts).clone();
        assert_eq!(starts.len(), 6);
        for pair in starts.windows(2) {
            assert!(pair[1] - pair[0] >= SPACING, "{:?}", pair[1] - pair[0]);
        }
    }

    // ---- The budget, exactly ----

    #[tokio::test]
    async fn a_full_riot_id_found_costs_two_requests() {
        let fake = wegame();
        let state = source(&fake);
        let now = Instant::now();
        let workers = state.want(1, "GZ100", &[wanted("p1", "某人", "12345")], now);
        assert_eq!(state.career("p1", 103), Some(CareerLookup::Loading));
        drain(&state, workers, now).await;
        assert_eq!(fake.count(), 2);
        assert_eq!(state.career("p1", 103), found(3000, 1350));
        assert_eq!(state.career("p1", 64), found(234, 120));
        assert_eq!(
            state.career("p1", 1),
            found(0, 0),
            "a champion WeGame lists no games with"
        );
        assert_eq!(state.career("p1", 0), None, "no champion yet");
        assert_eq!(state.career("p2", 103), None, "a player not asked for");
    }

    #[tokio::test]
    async fn a_name_found_costs_three_requests() {
        // The full Riot ID finds nobody; the name finds the player by their tag.
        let fake = fake(|path, body| {
            if path.ends_with("SearchPlayer") {
                let players = if body["nickname"] == "某人" {
                    vec![player("open", 4, "12345"), player("other", 4, "999")]
                } else {
                    Vec::new()
                };
                (200, ok(json!({"players": players})))
            } else {
                (200, ok(champion_list()))
            }
        });
        let state = source(&fake);
        let now = Instant::now();
        let workers = state.want(1, "GZ100", &[wanted("p1", "某人", "12345")], now);
        drain(&state, workers, now).await;
        let seen = fake.seen();
        assert_eq!(seen.len(), 3);
        assert_eq!(seen[0].body["nickname"], "某人#12345");
        assert_eq!(seen[1].body["nickname"], "某人");
        assert_eq!(seen[2].body["id"], "open");
        assert_eq!(state.career("p1", 103), found(3000, 1350));
    }

    #[tokio::test]
    async fn a_player_not_found_costs_two_requests_and_is_kept_for_a_day() {
        let fake = fake(|_, _| (200, ok(json!({"players": []}))));
        let state = source(&fake);
        let now = Instant::now();
        let who = [wanted("p1", "某人", "12345")];
        let workers = state.want(1, "GZ100", &who, now);
        drain(&state, workers, now).await;
        assert_eq!(fake.count(), 2);
        assert_eq!(state.career("p1", 103), Some(CareerLookup::NotFound));
        // The next game within the day asks nothing.
        let later = now + Duration::from_secs(23 * 3600);
        let workers = state.want(2, "GZ100", &who, later);
        drain(&state, workers, later).await;
        assert_eq!(fake.count(), 2);
        // A day on, the player is searched for again.
        let day = now + MATCH_TTL;
        let workers = state.want(3, "GZ100", &who, day);
        drain(&state, workers, day).await;
        assert_eq!(fake.count(), 4);
    }

    #[tokio::test]
    async fn a_kept_account_costs_one_request_and_kept_figures_none() {
        let fake = wegame();
        let state = source(&fake);
        let now = Instant::now();
        let who = [wanted("p1", "某人", "12345")];
        let workers = state.want(1, "GZ100", &who, now);
        drain(&state, workers, now).await;
        assert_eq!(fake.count(), 2);
        // The next game, its figures still kept: nothing goes.
        let soon = now + Duration::from_secs(10 * 60);
        assert_eq!(state.want(2, "GZ100", &who, soon), 0);
        drain(&state, 1, soon).await;
        assert_eq!(fake.count(), 2);
        // Its figures past their half hour, its account kept: the champions alone.
        let later = now + CHAMPIONS_TTL + Duration::from_secs(1);
        let workers = state.want(3, "GZ100", &who, later);
        drain(&state, workers, later).await;
        let seen = fake.seen();
        assert_eq!(seen.len(), 3);
        assert!(seen[2].path.ends_with("GetChampion"));
    }

    #[tokio::test]
    async fn the_thirty_first_request_of_a_game_is_not_sent() {
        // Every player found by name: three requests each, so ten use the game's thirty.
        let fake = fake(|path, body| {
            if path.ends_with("SearchPlayer") {
                let players = match body["nickname"].as_str() {
                    Some(name) if !name.contains('#') => vec![player(name, 4, "1")],
                    _ => Vec::new(),
                };
                (200, ok(json!({"players": players})))
            } else {
                (200, ok(champion_list()))
            }
        });
        let state = source(&fake);
        let now = Instant::now();
        let who: Vec<Wanted> = (1..=11)
            .map(|n| wanted(&format!("p{n}"), &format!("n{n}"), "1"))
            .collect();
        let workers = state.want(7, "GZ100", &who, now);
        drain(&state, workers, now).await;
        assert_eq!(fake.count(), GAME_BUDGET as usize);
        assert_eq!(state.career("p10", 103), found(3000, 1350));
        assert_eq!(state.career("p11", 103), Some(CareerLookup::OverBudget));
        // Asked again in the same game: still nothing goes.
        let workers = state.want(7, "GZ100", &who, now);
        drain(&state, workers, now).await;
        assert_eq!(fake.count(), GAME_BUDGET as usize);
        // The next game has its own.
        let workers = state.want(8, "GZ100", &who, now);
        drain(&state, workers, now).await;
        assert_eq!(fake.count(), GAME_BUDGET as usize + 3);
        assert_eq!(state.career("p11", 103), found(3000, 1350));
    }

    #[tokio::test]
    async fn the_queue_goes_in_the_order_the_seats_were_given() {
        let fake = wegame();
        let state = source(&fake);
        let now = Instant::now();
        let who = [
            wanted("me", "我", "1"),
            wanted("p2", "二", "2"),
            wanted("p3", "三", "3"),
        ];
        let workers = state.want(1, "GZ100", &who, now);
        assert_eq!(workers, 2, "two at a time");
        drain(&state, workers, now).await;
        let searched: Vec<String> = fake
            .seen()
            .iter()
            .filter(|seen| seen.path.ends_with("SearchPlayer"))
            .map(|seen| seen.body["nickname"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(searched, ["我#1", "二#2", "三#3"]);
    }

    // ---- What an answer does to the source ----

    #[test]
    fn a_seat_says_why_the_source_has_nothing_while_it_is_not_logged_in() {
        let fake = fake(|_, _| (200, failure(8000120)));
        let state = source(&fake);
        let now = Instant::now();
        assert!(state.set_status(WegameStatus::LoggedOut, now));
        assert_eq!(state.career("p1", 103), Some(CareerLookup::LoggedOut));
        assert!(state.set_status(WegameStatus::Incompatible, now));
        assert_eq!(state.career("p1", 103), Some(CareerLookup::Incompatible));
        assert!(state.set_status(
            WegameStatus::Paused {
                until: 1_800_000_000_000
            },
            now
        ));
        assert_eq!(state.career("p1", 103), Some(CareerLookup::Paused));
        assert!(state.stop());
        assert_eq!(state.career("p1", 103), None, "the feature is off");
    }

    #[tokio::test]
    async fn an_expired_login_stops_every_request_until_the_next_login() {
        let fake = fake(|_, _| (200, failure(8000120)));
        let state = source(&fake);
        let now = Instant::now();
        let who = [wanted("p1", "一", "1"), wanted("p2", "二", "2")];
        let workers = state.want(1, "GZ100", &who, now);
        let ran = drain(&state, workers, now).await;
        assert!(ran.iter().any(|ran| ran.status_changed));
        assert_eq!(fake.count(), 1, "the queue went with the first answer");
        assert_eq!(state.status(), Some(WegameStatus::Expired));
        assert_eq!(
            state.career("p1", 103),
            Some(CareerLookup::Expired),
            "the seat says why it has nothing"
        );
        assert_eq!(
            state.career("p9", 103),
            Some(CareerLookup::Expired),
            "a player not asked for too"
        );
        assert_eq!(state.career("p1", 0), None, "no champion yet");
        assert_eq!(state.want(1, "GZ100", &who, now), 0);
        assert_eq!(fake.count(), 1);
        // Logged in again: asked again.
        assert!(state.set_status(WegameStatus::LoggedIn, now));
        let workers = state.want(1, "GZ100", &who, now);
        assert!(workers > 0);
        drain(&state, workers, now).await;
        assert_eq!(fake.count(), 2);
    }

    #[tokio::test]
    async fn a_human_check_pauses_every_request_for_half_an_hour() {
        let fake = fake(|_, _| (200, failure(8000022)));
        let state = source(&fake);
        let now = Instant::now();
        let who = [wanted("p1", "一", "1"), wanted("p2", "二", "2")];
        let workers = state.want(1, "GZ100", &who, now);
        let ran = drain(&state, workers, now).await;
        assert_eq!(fake.count(), 1, "not retried");
        assert!(ran.iter().any(|ran| ran.paused_for == Some(PAUSE)));
        assert!(matches!(state.status(), Some(WegameStatus::Paused { .. })));
        assert_eq!(state.want(1, "GZ100", &who, now), 0);
        // A login meanwhile does not lift it.
        state.set_status(WegameStatus::LoggedIn, now);
        assert!(matches!(state.status(), Some(WegameStatus::Paused { .. })));
        assert!(!state.resume(now + Duration::from_secs(60)), "not yet");
        assert!(state.resume(now + PAUSE));
        assert_eq!(state.status(), Some(WegameStatus::LoggedIn));
        let workers = state.want(1, "GZ100", &who, now + PAUSE);
        assert!(workers > 0);
    }

    #[tokio::test]
    async fn an_incompatible_answer_stops_the_run_and_no_login_lifts_it() {
        let fake = fake(|_, _| (200, failure(8000119)));
        let state = source(&fake);
        let now = Instant::now();
        let who = [wanted("p1", "一", "1"), wanted("p2", "二", "2")];
        let workers = state.want(1, "GZ100", &who, now);
        drain(&state, workers, now).await;
        assert_eq!(fake.count(), 1);
        assert_eq!(state.status(), Some(WegameStatus::Incompatible));
        assert!(!state.set_status(WegameStatus::LoggedIn, now));
        assert!(!state.set_status(WegameStatus::LoggedOut, now));
        assert_eq!(state.status(), Some(WegameStatus::Incompatible));
        // Off and on again within the run: still.
        assert!(state.stop());
        assert_eq!(state.status(), None);
        state.set_status(WegameStatus::LoggedOut, now);
        assert_eq!(state.status(), Some(WegameStatus::Incompatible));
        assert_eq!(state.want(1, "GZ100", &who, now), 0);
        assert_eq!(fake.count(), 1);
    }

    #[tokio::test]
    async fn without_a_session_nothing_is_sent() {
        let fake = wegame();
        let state = State::with(&fake.base, Duration::ZERO, net::client);
        let now = Instant::now();
        let who = [wanted("p1", "一", "1")];
        // No session at all, logged in: nothing.
        state.set_status(WegameStatus::LoggedIn, now);
        let workers = state.want(1, "GZ100", &who, now);
        drain(&state, workers, now).await;
        // A session without a login.
        state.set_session(Arc::new(FakeSession(None)));
        state.set_status(WegameStatus::LoggedIn, now);
        let workers = state.want(1, "GZ100", &who, now);
        drain(&state, workers, now).await;
        assert_eq!(fake.count(), 0);
        assert_eq!(state.status(), Some(WegameStatus::Expired));
        // Logged out, or off: nothing is queued.
        state.set_status(WegameStatus::LoggedOut, now);
        assert_eq!(state.want(1, "GZ100", &who, now), 0);
        state.stop();
        assert_eq!(state.want(1, "GZ100", &who, now), 0);
        assert_eq!(fake.count(), 0);
    }

    #[tokio::test]
    async fn a_stop_drops_the_queue_and_the_answer_still_out() {
        // WeGame answers slowly enough to stop meanwhile.
        let fake = fake(|path, body| {
            std::thread::sleep(Duration::from_millis(300));
            if path.ends_with("SearchPlayer") {
                let tag = body["nickname"]
                    .as_str()
                    .and_then(|n| n.split_once('#'))
                    .map_or("", |(_, tag)| tag)
                    .to_owned();
                (200, ok(json!({"players": [player("open", 4, &tag)]})))
            } else {
                (200, ok(champion_list()))
            }
        });
        let state = Arc::new(source(&fake));
        let now = Instant::now();
        let who = [wanted("p1", "一", "1"), wanted("p2", "二", "2")];
        let workers = state.want(1, "GZ100", &who, now);
        let job = state.next_job().unwrap();
        let running = {
            let state = state.clone();
            tokio::spawn(async move { state.run(job, now).await })
        };
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(state.stop());
        let ran = running.await.unwrap();
        assert!(!ran.wrote, "the answer that came after the stop is dropped");
        drain(&state, workers, now).await;
        assert_eq!(fake.count(), 1, "nothing more went");
        assert_eq!(state.status(), None);
        assert_eq!(state.career("p1", 103), None);
        // On again: nothing of before is kept.
        state.set_status(WegameStatus::LoggedIn, now);
        assert_eq!(state.career("p1", 103), None);
    }

    #[tokio::test]
    async fn hidden_players_are_kept_for_a_day_and_failures_for_five_minutes() {
        let fake = fake(|path, body| {
            if path.ends_with("SearchPlayer") {
                let name = body["nickname"].as_str().unwrap_or_default();
                let players = match name.split_once('#') {
                    Some((name, tag)) => vec![player(name, 4, tag)],
                    None => Vec::new(),
                };
                (200, ok(json!({"players": players})))
            } else if body["id"] == "hides" {
                (200, failure(8000009))
            } else {
                (500, String::new())
            }
        });
        let state = source(&fake);
        let now = Instant::now();
        let who = [wanted("p1", "hides", "1"), wanted("p2", "breaks", "2")];
        let workers = state.want(1, "GZ100", &who, now);
        drain(&state, workers, now).await;
        assert_eq!(state.career("p1", 103), Some(CareerLookup::Hidden));
        assert_eq!(state.career("p2", 103), Some(CareerLookup::Failed));
        assert_eq!(fake.count(), 4);
        // Four minutes on, nobody; five, the failure alone, its account kept.
        let soon = now + Duration::from_secs(4 * 60);
        assert_eq!(state.want(2, "GZ100", &who, soon), 0);
        let later = now + FAILED_TTL;
        let workers = state.want(2, "GZ100", &who, later);
        drain(&state, workers, later).await;
        let seen = fake.seen();
        assert_eq!(seen.len(), 5);
        assert_eq!(seen[4].body["id"], "breaks");
    }

    #[tokio::test]
    async fn a_human_check_met_while_logging_in_pauses_once_logged_in_and_says_how_long() {
        let fake = fake(|_, _| (200, failure(8000022)));
        let state = State::with(&fake.base, Duration::ZERO, net::client);
        state.set_session(Arc::new(FakeSession(Some("tgp_id=42".into()))));
        state.set_status(WegameStatus::LoggedOut, Instant::now());
        let me = RiotId {
            game_name: "我".into(),
            tag_line: "1".into(),
        };
        assert_eq!(
            state.confirm(&me).await,
            WegameCheck::Confirmed,
            "a valid login, to wait"
        );
        let now = Instant::now();
        assert_eq!(state.pause_left(now), None, "not shown before the login is");
        state.set_status(WegameStatus::LoggedIn, now);
        assert!(matches!(state.status(), Some(WegameStatus::Paused { .. })));
        let left = state.pause_left(now).unwrap();
        assert!(
            left <= PAUSE && left > PAUSE - Duration::from_secs(60),
            "{left:?}"
        );
        assert!(state.resume(now + PAUSE));
        assert_eq!(state.status(), Some(WegameStatus::LoggedIn));
        assert_eq!(state.pause_left(now + PAUSE), None);
    }

    #[tokio::test]
    async fn the_login_check_searches_for_the_user_alone_outside_any_budget() {
        let fake = fake(|_, body| {
            if body["nickname"] == "我#1" {
                (200, ok(json!({"players": [player("me", 4, "1")]})))
            } else {
                (200, failure(8000120))
            }
        });
        let state = source(&fake);
        let me = |name: &str| RiotId {
            game_name: name.into(),
            tag_line: "1".into(),
        };
        assert_eq!(state.confirm(&me("我")).await, WegameCheck::Confirmed);
        assert_eq!(state.confirm(&me("他")).await, WegameCheck::Expired);
        assert_eq!(fake.count(), 2);
        assert_eq!(
            state.status(),
            Some(WegameStatus::LoggedIn),
            "a check while logging in changes nothing"
        );
        let no_session = State::with(&fake.base, Duration::ZERO, net::client);
        assert_eq!(no_session.confirm(&me("我")).await, WegameCheck::Expired);
        assert_eq!(fake.count(), 2);
    }
}
