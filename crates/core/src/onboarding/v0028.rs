// `onboarding.json`'s store as winer 0.0.28 shipped it: `crates/core/src/onboarding.rs` at v0.0.28
// (89655a6), unchanged since ee5d2f6, its tests left out. 0.0.28 is the last version with the usage
// statistics' notice record (`telemetryNotice`), which 0.0.29 no longer reads or writes. Kept word
// for word, so the downgrade tests in `onboarding.rs` open what this version writes with the very
// code 0.0.28 runs. Never edit it.

//! What winer remembers about introducing itself: the last version whose new features were shown
//! (新功能介绍), whether this copy began as a new install (the overview's 开始使用 card), the days
//! and games counted since, the GitHub Star invitation's record, the usage statistics' notice
//! (使用统计) last shown, and the WeChat account's card (关注 winer 的公众号). `onboarding.json`,
//! beside the settings, about 1 KB at most; nothing here leaves the PC, and nothing asks GitHub or
//! WeChat anything.
//!
//! The rules are pure functions over the record, so each is tested on its own; the store only
//! reads, applies and writes. A write that fails is logged and the change kept in memory: the worst
//! a lost write costs is one prompt shown again at the next start.
//!
//! The record came with 0.0.28: 0.0.27, the release before, neither reads nor writes the file, so a
//! downgrade to it leaves the record as it is for the way back, and its users arrive as an upgrade
//! with nothing asked yet. A field a later winer adds is ignored here (serde's defaults), so its
//! file is never moved aside; saving it again keeps the fields this version knows. A 0.0.28 test
//! build's record (`never`, Star prompts without a version, no WeChat card) opens whole. Once a
//! later version changes the record, this file as 0.0.28 shipped it is the code a downgrade test
//! runs (as `notes/v0027.rs` is for the marks).

use std::{
    cmp::Ordering,
    fs, io,
    path::PathBuf,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU32, Ordering as AtomicOrdering},
    },
};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::settings::write_atomic;

/// Versions one introduction lists at most when versions were skipped; older ones are left to the
/// release page.
pub const MAX_WHATS_NEW_VERSIONS: usize = 3;
/// Star prompts in one version of winer, whichever moments come first: an upgrade starts the
/// count over (the owner's choice, 2026-12-16), each moment once more.
pub const STAR_PROMPTS: usize = 2;
const DAY_MS: i64 = 86_400_000;
/// The least time between two Star prompts, across versions too (the owner's choice, 2026-12-16).
/// One that comes sooner is not shown and not used up.
pub const STAR_GAP_MS: i64 = 14 * DAY_MS;
/// 用了一段时间: days winer was connected to the client, and games it watched to their end.
pub const LONG_USE_DAYS: u32 = 7;
pub const LONG_USE_GAMES: u32 = 20;
/// Days are counted on China's calendar (UTC+8), which is the servers' and their players'.
const DAY_OFFSET_MS: i64 = 8 * 3_600_000;
/// Game ids kept to count a game once, however many times its end is seen.
const RECENT_GAMES: usize = 10;
/// The WeChat card comes once winer was connected to the client on this many days.
pub const WECHAT_DAYS: u32 = 3;
/// The least time between two WeChat cards. One that comes sooner is not shown and not used up.
pub const WECHAT_GAP_MS: i64 = 14 * DAY_MS;
/// The least time between a WeChat card and a Star prompt, whichever came first, so that two asks
/// never come one after the other. One that comes sooner is not shown and not used up.
pub const ASK_GAP_MS: i64 = 3 * DAY_MS;
/// WeChat cards remembered, the newest: a version among them is not asked again.
const WECHAT_ASKS_KEPT: usize = 5;
/// Star prompts remembered, the newest: two versions' worth, enough for this version's count and
/// moments and for every gap, so the record stays small however many versions ask.
const STAR_ASKS_KEPT: usize = 2 * STAR_PROMPTS;

/// How this copy's record began. `Fresh`: neither settings.json nor diagnostics.json was there,
/// so nothing had run before; `Upgrade`: an older winer without this record had.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Install {
    Fresh,
    #[default]
    Upgrade,
}

/// When winer may ask for a Star: after the first game watched from champ select to its end
/// (a new install only), after a while of use (`LONG_USE_DAYS` and `LONG_USE_GAMES`), or after a
/// share card went out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StarMoment {
    FirstSuccess,
    LongUse,
    Shared,
}

/// One Star prompt shown, with when (epoch milliseconds) and by which version of winer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StarAsk {
    pub moment: StarMoment,
    pub at: i64,
    /// The version that asked; none in a test build's record, which counts as an earlier version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StarRecord {
    /// The newest prompts shown (`STAR_ASKS_KEPT`), the oldest first. There is no 不再提示 (the
    /// owner's choice, 2026-12-16): the caps (`STAR_PROMPTS` and a moment once in each version,
    /// `STAR_GAP_MS`) end the asking. A test build's `never` in an older file is ignored.
    pub asked: Vec<StarAsk>,
    /// 前往 GitHub Star was clicked and the browser opened, in a prompt or in 设置 › 关于. winer
    /// cannot know whether a Star followed, and does not look.
    pub opened: bool,
}

/// One WeChat card shown: by which version of winer, and when (epoch milliseconds).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WechatAsk {
    pub version: String,
    pub at: i64,
}

/// The WeChat account's card. Following is never asked for anything: nothing in winer waits on it,
/// and nothing is offered for it (WeChat's 运营规范 3.3.2). There is no 不再提示: each version may
/// ask once (the owner's choice, as for the Star), until 已关注.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WechatRecord {
    /// The newest cards shown, the oldest first, `WECHAT_ASKS_KEPT` at most.
    pub asked: Vec<WechatAsk>,
    /// 已关注, as the user said it: winer cannot check whether they follow, and does not look.
    pub followed: bool,
}

/// `onboarding.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Onboarding {
    pub install: Install,
    /// The newest version whose introduction was shown, or passed over for having none. `None` on
    /// an upgrade from a winer without this record: where it came from is not known.
    pub last_seen_version: Option<String>,
    /// The 开始使用 card's ✕.
    pub welcome_dismissed: bool,
    /// Days winer was connected to the client, counted from this record's start.
    pub days: u32,
    /// The last of them, as `day_of` numbers it.
    pub last_day: Option<i64>,
    /// Games watched from champ select to their end, counted from this record's start.
    pub games: u32,
    /// The newest of their ids, so a game is counted once.
    pub recent_games: Vec<i64>,
    pub star: StarRecord,
    /// The usage statistics' notice (winer 会发送使用统计) last shown, by its number; 0 for none.
    /// The notice's number goes up when what is sent changes, so everyone sees it again.
    pub telemetry_notice: u32,
    /// The WeChat card; a record without it (a 0.0.28 test build's) has shown none.
    pub wechat: WechatRecord,
}

/// A manifest the window bundles: its version and whether it has highlights (a version of fixes
/// alone is never introduced).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ManifestEntry {
    pub version: String,
    pub highlights: bool,
}

/// What the automatic introduction shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WhatsNewDue {
    /// The versions to introduce, newest first; empty when nothing is due.
    pub versions: Vec<String>,
    /// The version seen last, when more than one is introduced: 自 0.0.25 以来的新功能.
    pub since: Option<String>,
    /// Versions with features may lie before those listed: 更早的版本见完整更新说明.
    pub earlier: bool,
}

/// The window's view of the record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingView {
    pub whats_new: WhatsNewDue,
    /// The overview's 开始使用 card: a new install, before its first game and its ✕.
    pub welcome: bool,
    pub days: u32,
    pub games: u32,
    /// 前往 GitHub Star was clicked (设置 › 关于 then thanks).
    pub star_opened: bool,
    /// The Star was opened: no prompt ever again.
    pub star_stopped: bool,
    /// The moments the caps allow now; the window adds the phase, the focus and the run.
    pub star_moments: Vec<StarMoment>,
    /// The usage statistics' notice is due: this build sends, and its notice was not shown yet.
    /// It goes before the introduction (`shell/prompts.ts`).
    pub telemetry_notice: bool,
    /// The WeChat card's caps allow it now; the window adds the phase, the focus and the run.
    pub wechat: bool,
}

/// Why a Star prompt may not show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StarBlock {
    /// The Star was opened.
    Stopped,
    /// `STAR_PROMPTS` shown already in this version.
    Full,
    /// This moment had its prompt in this version.
    Asked,
    /// Within `STAR_GAP_MS` of the last prompt, or `ASK_GAP_MS` of a WeChat card: not used up,
    /// it may come again.
    TooSoon,
    /// winer has never been connected to the client.
    NeverConnected,
    /// The moment's own condition is not met.
    NotYet,
}

/// `0.0.28` as numbers; a leading `v` and anything after `-` or `+` are ignored. `None` for
/// anything else.
pub fn parse_version(version: &str) -> Option<(u64, u64, u64)> {
    let version = version.trim();
    let version = version.strip_prefix('v').unwrap_or(version);
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let mut next = || parts.next()?.parse::<u64>().ok();
    let parsed = (next()?, next()?, next()?);
    parts.next().is_none().then_some(parsed)
}

/// How two versions compare; `None` when either does not parse.
pub fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    Some(parse_version(a)?.cmp(&parse_version(b)?))
}

fn newer(a: &str, than: &str) -> bool {
    compare_versions(a, than) == Some(Ordering::Greater)
}

/// Whether two versions are one, for the Star's and the WeChat card's once-a-version caps: by
/// their numbers, so a test build (`0.0.28-qa.1`) is the version it builds; by their text when
/// either does not parse.
fn same_version(a: &str, b: &str) -> bool {
    a == b || compare_versions(a, b) == Some(Ordering::Equal)
}

/// What the automatic introduction shows for `running`, the record having seen `seen` last:
/// every bundled version with highlights after `seen` and up to `running`, newest first, at most
/// `MAX_WHATS_NEW_VERSIONS`. Without a `seen` version (the first upgrade to a winer with this
/// record) only `running`'s own; a new install's is already seen.
pub fn whats_new_due(
    seen: Option<&str>,
    install: Install,
    running: &str,
    manifests: &[ManifestEntry],
) -> WhatsNewDue {
    if parse_version(running).is_none() {
        return WhatsNewDue::default();
    }
    let Some(seen) = seen else {
        let own = install == Install::Upgrade
            && manifests.iter().any(|manifest| {
                manifest.highlights
                    && compare_versions(&manifest.version, running) == Some(Ordering::Equal)
            });
        return WhatsNewDue {
            versions: if own {
                vec![running.to_owned()]
            } else {
                Vec::new()
            },
            since: None,
            earlier: false,
        };
    };
    let mut due: Vec<&ManifestEntry> = manifests
        .iter()
        .filter(|manifest| {
            manifest.highlights
                && newer(&manifest.version, seen)
                && !newer(&manifest.version, running)
        })
        .collect();
    due.sort_by(|a, b| compare_versions(&b.version, &a.version).unwrap_or(Ordering::Equal));
    due.dedup_by(|a, b| compare_versions(&a.version, &b.version) == Some(Ordering::Equal));
    // The bundle keeps the newest few versions: a jump from before the oldest may have passed
    // versions it no longer holds.
    let oldest = manifests
        .iter()
        .filter_map(|manifest| parse_version(&manifest.version))
        .min();
    let unbundled = match (parse_version(seen), oldest) {
        (Some(seen), Some(oldest)) => (seen.0, seen.1, seen.2 + 1) < oldest,
        _ => false,
    };
    let earlier = !due.is_empty() && (due.len() > MAX_WHATS_NEW_VERSIONS || unbundled);
    let versions: Vec<String> = due
        .into_iter()
        .take(MAX_WHATS_NEW_VERSIONS)
        .map(|manifest| manifest.version.clone())
        .collect();
    WhatsNewDue {
        since: (versions.len() > 1).then(|| seen.to_owned()),
        versions,
        earlier,
    }
}

/// The calendar day `now` (epoch milliseconds) falls on, in UTC+8.
pub fn day_of(now: i64) -> i64 {
    (now + DAY_OFFSET_MS).div_euclid(DAY_MS)
}

/// Whether a Star prompt for `moment` may show at `now`. `first_game_this_run`: the first game
/// winer ever counted ended in this run (a new install's first success).
pub fn star_check(
    record: &Onboarding,
    moment: StarMoment,
    now: i64,
    first_game_this_run: bool,
    running: &str,
) -> Result<(), StarBlock> {
    let star = &record.star;
    if star.opened {
        return Err(StarBlock::Stopped);
    }
    // The count and the moments are this version's, its test builds' included; the gap is every
    // version's.
    let this_version = || {
        star.asked.iter().filter(|ask| {
            ask.version
                .as_deref()
                .is_some_and(|version| same_version(version, running))
        })
    };
    if this_version().count() >= STAR_PROMPTS {
        return Err(StarBlock::Full);
    }
    if this_version().any(|ask| ask.moment == moment) {
        return Err(StarBlock::Asked);
    }
    if star
        .asked
        .iter()
        .any(|ask| now.saturating_sub(ask.at) < STAR_GAP_MS)
        || record
            .wechat
            .asked
            .iter()
            .any(|ask| now.saturating_sub(ask.at) < ASK_GAP_MS)
    {
        return Err(StarBlock::TooSoon);
    }
    if record.days == 0 {
        return Err(StarBlock::NeverConnected);
    }
    let met = match moment {
        StarMoment::FirstSuccess => record.install == Install::Fresh && first_game_this_run,
        StarMoment::LongUse => record.days >= LONG_USE_DAYS && record.games >= LONG_USE_GAMES,
        StarMoment::Shared => true,
    };
    if met { Ok(()) } else { Err(StarBlock::NotYet) }
}

/// Why the WeChat card may not show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WechatBlock {
    /// 已关注.
    Followed,
    /// This version showed it already.
    Shown,
    /// Within `WECHAT_GAP_MS` of the last card, or `ASK_GAP_MS` of a Star prompt: not used up, it
    /// may come again.
    TooSoon,
    /// winer was connected to the client on fewer than `WECHAT_DAYS` days.
    NotYet,
}

/// Whether the WeChat card may show at `now` in version `running`.
pub fn wechat_check(record: &Onboarding, running: &str, now: i64) -> Result<(), WechatBlock> {
    let wechat = &record.wechat;
    if wechat.followed {
        return Err(WechatBlock::Followed);
    }
    if wechat
        .asked
        .iter()
        .any(|ask| same_version(&ask.version, running))
    {
        return Err(WechatBlock::Shown);
    }
    if wechat
        .asked
        .iter()
        .any(|ask| now.saturating_sub(ask.at) < WECHAT_GAP_MS)
        || record
            .star
            .asked
            .iter()
            .any(|ask| now.saturating_sub(ask.at) < ASK_GAP_MS)
    {
        return Err(WechatBlock::TooSoon);
    }
    if record.days < WECHAT_DAYS {
        return Err(WechatBlock::NotYet);
    }
    Ok(())
}

/// Counts the day `now` falls on, once. Returns whether it was a new one.
pub fn count_day(record: &mut Onboarding, now: i64) -> bool {
    let day = day_of(now);
    if record.last_day == Some(day) {
        return false;
    }
    record.last_day = Some(day);
    record.days = record.days.saturating_add(1);
    true
}

/// Counts game `game_id`, watched to its end at `now`, once (and its day, which winer was
/// connected on). An id of 0 (the client named none) cannot be told apart and is always counted.
/// Returns whether it was counted.
pub fn count_game(record: &mut Onboarding, game_id: i64, now: i64) -> bool {
    if game_id != 0 && record.recent_games.contains(&game_id) {
        return false;
    }
    if game_id != 0 {
        record.recent_games.push(game_id);
        let excess = record.recent_games.len().saturating_sub(RECENT_GAMES);
        record.recent_games.drain(..excess);
    }
    record.games = record.games.saturating_add(1);
    count_day(record, now);
    true
}

/// `onboarding.json`, beside the settings. Writes are atomic, as the settings' are.
pub struct OnboardingStore {
    path: PathBuf,
    record: Mutex<Onboarding>,
    /// The first game ever counted ended in this run: a new install's first success.
    first_game_this_run: AtomicBool,
    /// The file is there but could not be read: this run's record stays in memory, so the user's
    /// own (the prompts shown, the Star clicked, the versions seen) is there again at the next start.
    memory_only: bool,
    /// The usage statistics' notice this build shows, by its number; 0 for a build that never
    /// sends, which shows none.
    telemetry_notice: AtomicU32,
}

impl OnboardingStore {
    /// Reads `path`. Missing, the record starts now, as a new install's where `fresh` (nothing of
    /// winer's was there before) and as an upgrade's otherwise, and is written at once: settings
    /// saved before anything else would make the next start read an upgrade. A file that does not
    /// parse is moved aside, and the record starts as an upgrade's. One that cannot be read (held
    /// by another program, its rights) is left alone: the run starts as an upgrade's in memory.
    pub fn open(path: impl Into<PathBuf>, fresh: bool) -> Self {
        let path = path.into();
        let read = fs::read(&path);
        Self::from_read(path, fresh, read)
    }

    /// `open`, given what reading the file answered.
    fn from_read(path: PathBuf, fresh: bool, read: io::Result<Vec<u8>>) -> Self {
        let (record, new, memory_only) = match read {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(record) => (record, false, false),
                Err(error) => {
                    let aside = path.with_extension("json.invalid");
                    tracing::warn!(%error, aside = %aside.display(), "onboarding file is invalid, starting over");
                    let _ = fs::rename(&path, aside);
                    (Onboarding::default(), true, false)
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let install = if fresh {
                    Install::Fresh
                } else {
                    Install::Upgrade
                };
                (
                    Onboarding {
                        install,
                        ..Onboarding::default()
                    },
                    true,
                    false,
                )
            }
            Err(error) => {
                tracing::warn!(%error, "onboarding file is unreadable, starting over in memory");
                (Onboarding::default(), false, true)
            }
        };
        let store = Self {
            path,
            record: Mutex::new(record),
            first_game_this_run: AtomicBool::new(false),
            memory_only,
            telemetry_notice: AtomicU32::new(0),
        };
        if new {
            store.write(&store.lock());
        }
        store
    }

    fn lock(&self) -> MutexGuard<'_, Onboarding> {
        self.record
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write(&self, record: &Onboarding) {
        if self.memory_only {
            return;
        }
        let bytes = serde_json::to_vec_pretty(record).expect("the onboarding record serializes");
        if let Err(error) = write_atomic(&self.path, &bytes) {
            tracing::warn!(%error, "onboarding file not written; kept in memory for this run");
        }
    }

    /// Applies `change`, writing the record when it says something changed.
    fn change<T>(&self, change: impl FnOnce(&mut Onboarding) -> (bool, T)) -> T {
        let mut record = self.lock();
        let (changed, value) = change(&mut record);
        if changed {
            self.write(&record);
        }
        value
    }

    pub fn get(&self) -> Onboarding {
        self.lock().clone()
    }

    /// The window's view for `running`, the window bundling `manifests`. A new install's version,
    /// and a version with nothing to introduce (fixes only), are recorded as seen here.
    pub fn view(&self, running: &str, manifests: &[ManifestEntry], now: i64) -> OnboardingView {
        let first_game = self.first_game_this_run.load(AtomicOrdering::Relaxed);
        let notice = self.telemetry_notice.load(AtomicOrdering::Relaxed);
        self.change(|record| {
            let mut changed = false;
            if record.install == Install::Fresh
                && record.last_seen_version.is_none()
                && parse_version(running).is_some()
            {
                record.last_seen_version = Some(running.to_owned());
                changed = true;
            }
            let whats_new = whats_new_due(
                record.last_seen_version.as_deref(),
                record.install,
                running,
                manifests,
            );
            let behind = match record.last_seen_version.as_deref() {
                Some(seen) => newer(running, seen),
                None => parse_version(running).is_some(),
            };
            if whats_new.versions.is_empty() && behind {
                record.last_seen_version = Some(running.to_owned());
                changed = true;
            }
            let star_moments = [
                StarMoment::FirstSuccess,
                StarMoment::LongUse,
                StarMoment::Shared,
            ]
            .into_iter()
            .filter(|moment| star_check(record, *moment, now, first_game, running).is_ok())
            .collect();
            let view = OnboardingView {
                whats_new,
                welcome: record.install == Install::Fresh
                    && !record.welcome_dismissed
                    && record.games == 0,
                days: record.days,
                games: record.games,
                star_opened: record.star.opened,
                star_stopped: record.star.opened,
                star_moments,
                telemetry_notice: notice > record.telemetry_notice,
                wechat: wechat_check(record, running, now).is_ok(),
            };
            (changed, view)
        })
    }

    /// The automatic introduction opened for `running`: it is seen, whether or not it is read to
    /// its end. A version older than the one seen changes nothing.
    pub fn mark_seen(&self, running: &str) {
        self.change(|record| {
            let ahead = match record.last_seen_version.as_deref() {
                Some(seen) => newer(running, seen),
                None => parse_version(running).is_some(),
            };
            if ahead {
                record.last_seen_version = Some(running.to_owned());
            }
            (ahead, ())
        });
    }

    /// This build sends usage statistics and shows notice number `notice` (0: it sends nothing).
    pub fn set_telemetry_notice(&self, notice: u32) {
        self.telemetry_notice.store(notice, AtomicOrdering::Relaxed);
    }

    /// The usage statistics' notice showed: it is seen, however it was closed.
    pub fn mark_telemetry_notice_seen(&self) {
        let notice = self.telemetry_notice.load(AtomicOrdering::Relaxed);
        self.change(|record| {
            let ahead = notice > record.telemetry_notice;
            if ahead {
                record.telemetry_notice = notice;
            }
            (ahead, ())
        });
    }

    pub fn dismiss_welcome(&self) {
        self.change(|record| {
            let changed = !record.welcome_dismissed;
            record.welcome_dismissed = true;
            (changed, ())
        });
    }

    /// winer connected to the client at `now`.
    pub fn record_day(&self, now: i64) {
        self.change(|record| (count_day(record, now), ()));
    }

    /// Game `game_id` was watched from champ select to its end at `now`. Returns whether it was
    /// counted.
    pub fn record_game(&self, game_id: i64, now: i64) -> bool {
        self.change(|record| {
            let counted = count_game(record, game_id, now);
            if counted && record.games == 1 {
                self.first_game_this_run
                    .store(true, AtomicOrdering::Relaxed);
            }
            (counted, counted)
        })
    }

    /// A Star prompt for `moment` is about to show at `now`: allowed, it is recorded as shown
    /// (whatever the user answers), and `true` returned.
    pub fn ask_star(&self, moment: StarMoment, now: i64, running: &str) -> bool {
        let first_game = self.first_game_this_run.load(AtomicOrdering::Relaxed);
        self.change(|record| {
            let allowed = star_check(record, moment, now, first_game, running).is_ok();
            if allowed {
                let asked = &mut record.star.asked;
                asked.push(StarAsk {
                    moment,
                    at: now,
                    version: Some(running.to_owned()),
                });
                let excess = asked.len().saturating_sub(STAR_ASKS_KEPT);
                asked.drain(..excess);
            }
            (allowed, allowed)
        })
    }

    /// The browser opened GitHub's page for a Star.
    pub fn star_opened(&self) {
        self.change(|record| {
            let changed = !record.star.opened;
            record.star.opened = true;
            (changed, ())
        });
    }

    /// The WeChat card is about to show at `now` in version `running`: allowed, it is recorded as
    /// shown (whatever the user answers), and `true` returned.
    pub fn ask_wechat(&self, running: &str, now: i64) -> bool {
        self.change(|record| {
            let allowed = wechat_check(record, running, now).is_ok();
            if allowed {
                let asked = &mut record.wechat.asked;
                asked.push(WechatAsk {
                    version: running.to_owned(),
                    at: now,
                });
                let excess = asked.len().saturating_sub(WECHAT_ASKS_KEPT);
                asked.drain(..excess);
            }
            (allowed, allowed)
        })
    }

    /// 已关注, as the user says it: the card never comes again.
    pub fn wechat_followed(&self) {
        self.change(|record| {
            let changed = !record.wechat.followed;
            record.wechat.followed = true;
            (changed, ())
        });
    }
}
