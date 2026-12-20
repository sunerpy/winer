//! What winer remembers about introducing itself: the last version whose new features were shown
//! (新功能介绍), whether this copy began as a new install (the overview's 开始使用 card), the days
//! and games counted since, the GitHub Star invitation's record, and the WeChat account's card
//! (关注 winer 的公众号). `onboarding.json`, beside the settings, about 1 KB at most; nothing here
//! leaves the PC, and nothing asks GitHub or WeChat anything.
//!
//! The rules are pure functions over the record, so each is tested on its own; the store only
//! reads, applies and writes. A write that fails is logged and the change kept in memory: the worst
//! a lost write costs is one prompt shown again at the next start.
//!
//! The record came with 0.0.28: 0.0.27, the release before, neither reads nor writes the file, so a
//! downgrade to it leaves the record as it is for the way back, and its users arrive as an upgrade
//! with nothing asked yet. A field a later winer adds is ignored here (serde's defaults), so its
//! file is never moved aside; saving it again keeps the fields this version knows. A 0.0.28 test
//! build's record (`never`, Star prompts without a version, no WeChat card) opens whole. 0.0.29
//! dropped `telemetryNotice`, the record of the usage statistics' notice, with the notice itself
//! (the owner's decision, 2026-12-19): a 0.0.28 file's is ignored, and 0.0.28 reads 0.0.29's file
//! as its notice not seen yet. `onboarding/v0028.rs` is the code 0.0.28 runs, for the downgrade
//! tests (as `notes/v0027.rs` is for the marks).

use std::{
    cmp::Ordering,
    fs, io,
    path::PathBuf,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering as AtomicOrdering},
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

#[cfg(test)]
#[allow(dead_code, unreachable_pub)]
mod v0028;

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_765_700_000_000;

    fn manifest(version: &str, highlights: bool) -> ManifestEntry {
        ManifestEntry {
            version: version.to_owned(),
            highlights,
        }
    }

    fn used(days: u32, games: u32) -> Onboarding {
        Onboarding {
            install: Install::Upgrade,
            days,
            games,
            ..Onboarding::default()
        }
    }

    // ---- Versions ----

    #[test]
    fn versions_compare_by_their_numbers() {
        assert_eq!(parse_version("0.0.28"), Some((0, 0, 28)));
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("0.0.28-qa.1"), Some((0, 0, 28)));
        assert_eq!(parse_version("0.0.28+build"), Some((0, 0, 28)));
        assert_eq!(parse_version("0.0"), None);
        assert_eq!(parse_version("0.0.28.1"), None);
        assert_eq!(parse_version("next"), None);
        assert_eq!(compare_versions("0.0.10", "0.0.9"), Some(Ordering::Greater));
        assert_eq!(compare_versions("0.1.0", "0.0.99"), Some(Ordering::Greater));
        assert_eq!(compare_versions("0.0.28", "v0.0.28"), Some(Ordering::Equal));
        assert_eq!(compare_versions("0.0.28", "x"), None);
    }

    // ---- Which manifests show ----

    #[test]
    fn the_versions_after_the_one_seen_and_up_to_the_running_one_show_newest_first() {
        let manifests = [
            manifest("0.0.26", true),
            manifest("0.0.27", true),
            manifest("0.0.28", true),
            manifest("0.0.29", true),
        ];
        let due = whats_new_due(Some("0.0.25"), Install::Upgrade, "0.0.28", &manifests);
        assert_eq!(due.versions, ["0.0.28", "0.0.27", "0.0.26"]);
        assert_eq!(
            due.since.as_deref(),
            Some("0.0.25"),
            "more than one: 自 0.0.25 以来"
        );
        assert!(!due.earlier);
        let one = whats_new_due(Some("0.0.27"), Install::Upgrade, "0.0.28", &manifests);
        assert_eq!(one.versions, ["0.0.28"]);
        assert_eq!(one.since, None, "one version is named by itself");
    }

    #[test]
    fn a_version_of_fixes_alone_is_never_introduced() {
        let manifests = [manifest("0.0.28", true), manifest("0.0.29", false)];
        let due = whats_new_due(Some("0.0.28"), Install::Upgrade, "0.0.29", &manifests);
        assert!(due.versions.is_empty());
        let skipped = whats_new_due(Some("0.0.27"), Install::Upgrade, "0.0.29", &manifests);
        assert_eq!(skipped.versions, ["0.0.28"]);
    }

    #[test]
    fn at_most_three_versions_show_and_the_rest_point_to_the_release_page() {
        let manifests: Vec<ManifestEntry> = (28..=32)
            .map(|patch| manifest(&format!("0.0.{patch}"), true))
            .collect();
        let due = whats_new_due(Some("0.0.27"), Install::Upgrade, "0.0.32", &manifests);
        assert_eq!(due.versions, ["0.0.32", "0.0.31", "0.0.30"]);
        assert!(due.earlier);
        let three = whats_new_due(Some("0.0.28"), Install::Upgrade, "0.0.31", &manifests);
        assert_eq!(three.versions, ["0.0.31", "0.0.30", "0.0.29"]);
        assert!(!three.earlier);
    }

    #[test]
    fn a_jump_from_before_the_bundle_says_there_may_be_more() {
        let manifests = [manifest("0.0.40", true), manifest("0.0.41", true)];
        let due = whats_new_due(Some("0.0.30"), Install::Upgrade, "0.0.41", &manifests);
        assert_eq!(due.versions, ["0.0.41", "0.0.40"]);
        assert!(due.earlier, "0.0.31 to 0.0.39 are no longer bundled");
        let adjacent = whats_new_due(Some("0.0.39"), Install::Upgrade, "0.0.41", &manifests);
        assert!(!adjacent.earlier);
    }

    #[test]
    fn a_newer_manifest_than_the_running_version_waits_for_it() {
        // A 0.0.27 test build bundling 0.0.28's manifest: 设置 › 关于 can open it, nothing pops up.
        let manifests = [manifest("0.0.28", true)];
        let due = whats_new_due(Some("0.0.26"), Install::Upgrade, "0.0.27", &manifests);
        assert!(due.versions.is_empty());
    }

    #[test]
    fn the_first_upgrade_to_a_winer_with_the_record_lists_its_own_version_only() {
        let manifests = [manifest("0.0.27", true), manifest("0.0.28", true)];
        let due = whats_new_due(None, Install::Upgrade, "0.0.28", &manifests);
        assert_eq!(due.versions, ["0.0.28"]);
        assert_eq!((due.since, due.earlier), (None, false));
        let fixes = whats_new_due(None, Install::Upgrade, "0.0.29", &manifests);
        assert!(fixes.versions.is_empty(), "no manifest of its own");
        let fresh = whats_new_due(None, Install::Fresh, "0.0.28", &manifests);
        assert!(
            fresh.versions.is_empty(),
            "a new install introduces nothing"
        );
    }

    #[test]
    fn an_update_from_0027_to_0029_introduces_0029_alone() {
        // 0.0.28 was withdrawn (2026-12-19) and its manifest ships as 0.0.29's, the one the window
        // bundles. 0.0.27 has no record, so its user, settings.json there, arrives as an upgrade
        // with nothing seen: 0.0.29's own introduction, and nothing more.
        let manifests = [manifest("0.0.29", true)];
        let dir = tempfile::tempdir().unwrap();
        let store = OnboardingStore::open(dir.path().join("onboarding.json"), false);
        let due = WhatsNewDue {
            versions: vec!["0.0.29".to_owned()],
            since: None,
            earlier: false,
        };
        assert_eq!(store.view("0.0.29", &manifests, NOW).whats_new, due);
        // A 0.0.28 test build's record, 0.0.28 seen: the same pages.
        assert_eq!(
            whats_new_due(Some("0.0.28"), Install::Upgrade, "0.0.29", &manifests),
            due
        );
        // Seen once, never again.
        store.mark_seen("0.0.29");
        assert!(
            store
                .view("0.0.29", &manifests, NOW)
                .whats_new
                .versions
                .is_empty()
        );
    }

    #[test]
    fn an_update_from_0027_or_seen_0029_introduces_0030_alone_once() {
        let manifests = [manifest("0.0.30", true), manifest("0.0.29", true)];
        let due = WhatsNewDue {
            versions: vec!["0.0.30".to_owned()],
            since: None,
            earlier: false,
        };
        for from in ["0.0.27", "0.0.29"] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("onboarding.json");
            // 0.0.27 left no onboarding record. A 0.0.29 user has seen its own introduction.
            if from == "0.0.29" {
                OnboardingStore::open(&path, false).mark_seen(from);
            }
            let read = || OnboardingStore::open(&path, false).view("0.0.30", &manifests, NOW);
            assert_eq!(read().whats_new, due, "from {from}");
            // Checking what is due before the window is ready does not consume the prompt.
            let store = OnboardingStore::open(&path, false);
            assert_eq!(store.view("0.0.30", &manifests, NOW).whats_new, due);
            store.mark_seen("0.0.30");
            assert_eq!(read().whats_new, WhatsNewDue::default(), "from {from}");
        }
    }

    #[test]
    fn a_fresh_0030_install_skips_the_introduction_even_after_a_restart() {
        let manifests = [manifest("0.0.30", true), manifest("0.0.29", true)];
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        for fresh in [true, false] {
            let store = OnboardingStore::open(&path, fresh);
            let view = store.view("0.0.30", &manifests, NOW);
            assert_eq!(view.whats_new, WhatsNewDue::default());
            assert!(view.welcome);
            assert_eq!(store.get().last_seen_version.as_deref(), Some("0.0.30"));
        }
    }

    #[test]
    fn an_unreadable_running_version_shows_nothing() {
        let manifests = [manifest("0.0.28", true)];
        assert!(
            whats_new_due(Some("0.0.27"), Install::Upgrade, "dev", &manifests)
                .versions
                .is_empty()
        );
    }

    // ---- Days and games ----

    #[test]
    fn days_are_counted_once_each_on_chinas_calendar() {
        let mut record = Onboarding::default();
        // 2026-12-14 23:30 and 23:59 in UTC+8: one day; 00:10 the next morning: another.
        let late = 1_765_726_200_000;
        assert!(count_day(&mut record, late));
        assert!(!count_day(&mut record, late + 29 * 60_000));
        assert_eq!(record.days, 1);
        assert!(count_day(&mut record, late + 40 * 60_000));
        assert_eq!(record.days, 2);
        assert_eq!(day_of(late + 40 * 60_000) - day_of(late), 1);
    }

    #[test]
    fn a_game_counts_once_by_its_id_and_counts_its_day() {
        let mut record = Onboarding::default();
        assert!(count_game(&mut record, 7, NOW));
        assert!(
            !count_game(&mut record, 7, NOW + 1000),
            "its end seen again"
        );
        assert_eq!((record.games, record.days), (1, 1));
        for id in 100..120 {
            count_game(&mut record, id, NOW);
        }
        assert_eq!(record.games, 21);
        assert_eq!(
            record.recent_games.len(),
            RECENT_GAMES,
            "only the newest ids are kept"
        );
        assert!(count_game(&mut record, 0, NOW) && count_game(&mut record, 0, NOW));
        assert_eq!(
            record.games, 23,
            "a game without an id cannot be told apart"
        );
    }

    // ---- Star caps ----

    #[test]
    fn a_star_prompt_needs_its_moments_condition() {
        let fresh = Onboarding {
            install: Install::Fresh,
            days: 1,
            games: 1,
            ..Onboarding::default()
        };
        assert_eq!(
            star_check(&fresh, StarMoment::FirstSuccess, NOW, true, "0.0.28"),
            Ok(())
        );
        assert_eq!(
            star_check(&fresh, StarMoment::FirstSuccess, NOW, false, "0.0.28"),
            Err(StarBlock::NotYet),
            "the first game ended in another run"
        );
        assert_eq!(
            star_check(&used(1, 1), StarMoment::FirstSuccess, NOW, true, "0.0.28"),
            Err(StarBlock::NotYet),
            "an upgrade has no first success"
        );
        assert_eq!(
            star_check(&used(7, 20), StarMoment::LongUse, NOW, false, "0.0.28"),
            Ok(())
        );
        assert_eq!(
            star_check(&used(6, 40), StarMoment::LongUse, NOW, false, "0.0.28"),
            Err(StarBlock::NotYet)
        );
        assert_eq!(
            star_check(&used(9, 19), StarMoment::LongUse, NOW, false, "0.0.28"),
            Err(StarBlock::NotYet)
        );
        assert_eq!(
            star_check(&used(1, 0), StarMoment::Shared, NOW, false, "0.0.28"),
            Ok(())
        );
        assert_eq!(
            star_check(&used(0, 0), StarMoment::Shared, NOW, false, "0.0.28"),
            Err(StarBlock::NeverConnected),
            "installed and never connected: never asked"
        );
    }

    #[test]
    fn an_upgrade_starts_the_count_over_and_the_gap_holds_across_versions() {
        let mut record = used(10, 30);
        let ask = |moment, at, version: &str| StarAsk {
            moment,
            at,
            version: Some(version.to_owned()),
        };
        record.star.asked = vec![
            ask(StarMoment::Shared, NOW - 40 * DAY_MS, "0.0.28"),
            ask(StarMoment::LongUse, NOW - 20 * DAY_MS, "0.0.28"),
        ];
        assert_eq!(
            star_check(&record, StarMoment::Shared, NOW, false, "0.0.28"),
            Err(StarBlock::Full),
            "two in one version"
        );
        assert_eq!(
            star_check(&record, StarMoment::Shared, NOW, false, "0.0.29"),
            Ok(()),
            "a new version asks again, each moment once more"
        );
        assert_eq!(
            star_check(
                &record,
                StarMoment::LongUse,
                NOW - 7 * DAY_MS,
                false,
                "0.0.29"
            ),
            Err(StarBlock::TooSoon),
            "fourteen days from the last prompt, whichever version asked"
        );
        // A prompt of a test build, which kept no version, is an earlier version's.
        record.star.asked = vec![StarAsk {
            moment: StarMoment::Shared,
            at: NOW - 30 * DAY_MS,
            version: None,
        }];
        assert_eq!(
            star_check(&record, StarMoment::Shared, NOW, false, "0.0.28"),
            Ok(())
        );
        assert_eq!(STAR_GAP_MS, 14 * DAY_MS);
    }

    #[test]
    fn each_moment_asks_once_and_two_prompts_in_all() {
        let mut record = used(10, 30);
        record.star.asked.push(StarAsk {
            moment: StarMoment::Shared,
            at: NOW - 30 * DAY_MS,
            version: Some("0.0.28".into()),
        });
        assert_eq!(
            star_check(&record, StarMoment::Shared, NOW, false, "0.0.28"),
            Err(StarBlock::Asked)
        );
        assert_eq!(
            star_check(&record, StarMoment::LongUse, NOW, false, "0.0.28"),
            Ok(())
        );
        record.star.asked.push(StarAsk {
            moment: StarMoment::LongUse,
            at: NOW - 10 * DAY_MS,
            version: Some("0.0.28".into()),
        });
        let fresh = Onboarding {
            install: Install::Fresh,
            ..record.clone()
        };
        assert_eq!(
            star_check(&fresh, StarMoment::FirstSuccess, NOW, true, "0.0.28"),
            Err(StarBlock::Full),
            "the third moment comes too late"
        );
    }

    #[test]
    fn two_prompts_are_fourteen_days_apart_and_one_too_soon_is_not_used_up() {
        let store_dir = tempfile::tempdir().unwrap();
        let store = OnboardingStore::open(store_dir.path().join("onboarding.json"), false);
        store.record_day(NOW);
        assert!(store.ask_star(StarMoment::Shared, NOW, "0.0.28"));
        let mut record = store.get();
        record.days = 7;
        record.games = 20;
        assert_eq!(
            star_check(
                &record,
                StarMoment::LongUse,
                NOW + STAR_GAP_MS - 1,
                false,
                "0.0.28"
            ),
            Err(StarBlock::TooSoon)
        );
        *store.lock() = record;
        assert!(!store.ask_star(StarMoment::LongUse, NOW + 2 * DAY_MS, "0.0.28"));
        assert_eq!(
            store.get().star.asked.len(),
            1,
            "the early one is not recorded"
        );
        assert!(store.ask_star(StarMoment::LongUse, NOW + STAR_GAP_MS, "0.0.28"));
        assert_eq!(store.get().star.asked.len(), 2);
    }

    #[test]
    fn the_star_opened_stops_every_prompt_for_good() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        let opened = OnboardingStore::open(&path, false);
        opened.record_day(NOW);
        opened.star_opened();
        let view = opened.view("0.0.28", &[], NOW);
        assert!(view.star_opened && view.star_stopped);
        assert!(view.star_moments.is_empty());
        let again = OnboardingStore::open(&path, false);
        assert_eq!(
            star_check(&again.get(), StarMoment::Shared, NOW, false, "0.0.28"),
            Err(StarBlock::Stopped)
        );
    }

    #[test]
    fn a_test_builds_never_is_ignored_and_the_caps_still_end_the_asking() {
        // A 0.0.28 test build wrote `never` on 不再提示; that answer is gone, so it no longer stops.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        fs::write(
            &path,
            r#"{"install":"upgrade","days":7,"games":20,"lastDay":1,"star":{"asked":[],"never":true,"opened":false}}"#,
        )
        .unwrap();
        let store = OnboardingStore::open(&path, false);
        store.record_day(NOW);
        assert!(
            store.ask_star(StarMoment::Shared, NOW, "0.0.28"),
            "never no longer stops"
        );
        // 以后再说 on that one: one more at most in this version, from another moment, fourteen days on.
        let record = store.get();
        let later = NOW + STAR_GAP_MS;
        assert_eq!(
            star_check(&record, StarMoment::Shared, later, false, "0.0.28"),
            Err(StarBlock::Asked),
            "a moment asks once"
        );
        assert_eq!(
            star_check(&record, StarMoment::LongUse, NOW + 1, false, "0.0.28"),
            Err(StarBlock::TooSoon)
        );
        assert_eq!(
            star_check(&record, StarMoment::LongUse, later, false, "0.0.28"),
            Ok(())
        );
        assert!(store.ask_star(StarMoment::LongUse, later, "0.0.28"));
        assert_eq!(
            star_check(
                &store.get(),
                StarMoment::FirstSuccess,
                later + STAR_GAP_MS,
                true,
                "0.0.28"
            ),
            Err(StarBlock::Full),
            "two in all"
        );
    }

    // ---- The WeChat card ----

    fn asked_star(at: i64) -> StarAsk {
        StarAsk {
            moment: StarMoment::Shared,
            at,
            version: Some("0.0.28".into()),
        }
    }

    fn asked_wechat(version: &str, at: i64) -> WechatAsk {
        WechatAsk {
            version: version.to_owned(),
            at,
        }
    }

    #[test]
    fn the_wechat_card_waits_for_three_days_connected() {
        assert_eq!(
            wechat_check(&used(0, 0), "0.0.28", NOW),
            Err(WechatBlock::NotYet),
            "installed and never connected"
        );
        assert_eq!(
            wechat_check(&used(2, 50), "0.0.28", NOW),
            Err(WechatBlock::NotYet),
            "games do not count, days do"
        );
        assert_eq!(wechat_check(&used(3, 0), "0.0.28", NOW), Ok(()));
        let fresh = Onboarding {
            install: Install::Fresh,
            ..used(3, 0)
        };
        assert_eq!(
            wechat_check(&fresh, "0.0.28", NOW),
            Ok(()),
            "a new install alike"
        );
    }

    #[test]
    fn the_wechat_card_comes_once_a_version_and_fourteen_days_apart() {
        let dir = tempfile::tempdir().unwrap();
        let store = OnboardingStore::open(dir.path().join("onboarding.json"), false);
        for day in 0..3 {
            store.record_day(NOW - (3 - day) * DAY_MS);
        }
        assert!(store.view("0.0.28", &[], NOW).wechat);
        assert!(store.ask_wechat("0.0.28", NOW));
        assert!(!store.view("0.0.28", &[], NOW).wechat);
        // The same version never again, however long after; a test build of it is the same version.
        assert!(!store.ask_wechat("0.0.28", NOW + 60 * DAY_MS));
        assert_eq!(
            wechat_check(&store.get(), "0.0.28-qa.1", NOW + 60 * DAY_MS),
            Err(WechatBlock::Shown)
        );
        // The next version counts again, but not within fourteen days of the last card.
        assert_eq!(
            wechat_check(&store.get(), "0.0.29", NOW + WECHAT_GAP_MS - 1),
            Err(WechatBlock::TooSoon)
        );
        assert!(!store.ask_wechat("0.0.29", NOW + 13 * DAY_MS));
        assert_eq!(
            store.get().wechat.asked,
            [asked_wechat("0.0.28", NOW)],
            "the early one is not recorded"
        );
        assert!(store.view("0.0.29", &[], NOW + WECHAT_GAP_MS).wechat);
        assert!(store.ask_wechat("0.0.29", NOW + WECHAT_GAP_MS));
        assert_eq!(
            store.get().wechat.asked,
            [
                asked_wechat("0.0.28", NOW),
                asked_wechat("0.0.29", NOW + WECHAT_GAP_MS)
            ]
        );
    }

    #[test]
    fn a_wechat_card_and_a_star_prompt_are_three_days_apart_either_way() {
        // A Star prompt, then the WeChat card.
        let mut record = used(10, 30);
        record.star.asked.push(asked_star(NOW));
        assert_eq!(
            wechat_check(&record, "0.0.28", NOW + ASK_GAP_MS - 1),
            Err(WechatBlock::TooSoon)
        );
        assert_eq!(wechat_check(&record, "0.0.28", NOW + ASK_GAP_MS), Ok(()));

        // The WeChat card, then a Star prompt: neither the toasts nor the dialog for three days.
        let mut record = used(10, 30);
        record.wechat.asked.push(asked_wechat("0.0.28", NOW));
        for moment in [StarMoment::Shared, StarMoment::LongUse] {
            assert_eq!(
                star_check(&record, moment, NOW + ASK_GAP_MS - 1, false, "0.0.28"),
                Err(StarBlock::TooSoon),
                "{moment:?}"
            );
            assert_eq!(
                star_check(&record, moment, NOW + ASK_GAP_MS, false, "0.0.28"),
                Ok(()),
                "{moment:?}"
            );
        }
        // A card shown by another version holds the Star back alike.
        assert_eq!(
            star_check(&record, StarMoment::Shared, NOW + DAY_MS, false, "0.0.29"),
            Err(StarBlock::TooSoon)
        );

        // Through the store: the one too soon is not used up.
        let dir = tempfile::tempdir().unwrap();
        let store = OnboardingStore::open(dir.path().join("onboarding.json"), false);
        for day in 0..3 {
            store.record_day(NOW - (3 - day) * DAY_MS);
        }
        assert!(store.ask_star(StarMoment::Shared, NOW, "0.0.28"));
        assert!(!store.view("0.0.28", &[], NOW + DAY_MS).wechat);
        assert!(!store.ask_wechat("0.0.28", NOW + DAY_MS));
        assert!(store.get().wechat.asked.is_empty());
        assert_eq!(
            wechat_check(&store.get(), "0.0.28", NOW + ASK_GAP_MS),
            Ok(())
        );
        // The card two days before the Star's own fourteen days are up.
        let card = NOW + STAR_GAP_MS - 2 * DAY_MS;
        assert!(store.ask_wechat("0.0.28", card));
        let mut longer = store.get();
        longer.days = LONG_USE_DAYS;
        longer.games = LONG_USE_GAMES;
        *store.lock() = longer;
        assert!(
            !store.ask_star(StarMoment::LongUse, NOW + STAR_GAP_MS, "0.0.28"),
            "the Star's own fourteen days are past, not the WeChat card's three"
        );
        assert_eq!(store.get().star.asked.len(), 1);
        assert!(store.ask_star(StarMoment::LongUse, card + ASK_GAP_MS, "0.0.28"));
    }

    #[test]
    fn followed_stops_the_wechat_card_for_good() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        let store = OnboardingStore::open(&path, false);
        for day in 0..3 {
            store.record_day(NOW - (3 - day) * DAY_MS);
        }
        assert!(store.ask_wechat("0.0.28", NOW));
        store.wechat_followed();
        let again = OnboardingStore::open(&path, false);
        assert!(again.get().wechat.followed, "kept across starts");
        for (version, at) in [("0.0.29", NOW + 30 * DAY_MS), ("0.1.0", NOW + 400 * DAY_MS)] {
            assert_eq!(
                wechat_check(&again.get(), version, at),
                Err(WechatBlock::Followed)
            );
            assert!(!again.view(version, &[], at).wechat);
            assert!(!again.ask_wechat(version, at));
        }
        // It stops the WeChat card only: the Star keeps its own record.
        assert!(again.ask_star(StarMoment::Shared, NOW + 30 * DAY_MS, "0.0.29"));
    }

    #[test]
    fn the_wechat_record_keeps_the_newest_five_cards() {
        let dir = tempfile::tempdir().unwrap();
        let store = OnboardingStore::open(dir.path().join("onboarding.json"), false);
        for day in 0..3 {
            store.record_day(NOW - (3 - day) * DAY_MS);
        }
        for patch in 28..35 {
            let at = NOW + i64::from(patch - 28) * WECHAT_GAP_MS;
            assert!(store.ask_wechat(&format!("0.0.{patch}"), at), "0.0.{patch}");
        }
        let versions: Vec<String> = store
            .get()
            .wechat
            .asked
            .into_iter()
            .map(|ask| ask.version)
            .collect();
        assert_eq!(versions, ["0.0.30", "0.0.31", "0.0.32", "0.0.33", "0.0.34"]);
        let mut full = store.get();
        full.install = Install::Fresh;
        full.last_seen_version = Some("0.0.34".into());
        for id in 0..RECENT_GAMES as i64 {
            count_game(&mut full, 9_000_000_000 + id, NOW);
        }
        // The Star's record at its most: two versions' two prompts (`STAR_ASKS_KEPT`).
        full.star.asked = ["0.0.33", "0.0.33", "0.0.34", "0.0.34"]
            .map(|version| StarAsk {
                moment: StarMoment::LongUse,
                at: NOW,
                version: Some(version.into()),
            })
            .into();
        let text = serde_json::to_string_pretty(&full).unwrap();
        assert!(
            text.len() < 1536,
            "everything at its most: {} bytes",
            text.len()
        );
        assert!(text.contains("\"wechat\"") && text.contains("\"followed\""));
    }

    #[test]
    fn the_star_record_keeps_two_versions_prompts_and_the_caps_still_hold() {
        let dir = tempfile::tempdir().unwrap();
        let store = OnboardingStore::open(dir.path().join("onboarding.json"), false);
        *store.lock() = used(LONG_USE_DAYS, LONG_USE_GAMES);
        let mut at = NOW;
        for patch in 28..32 {
            let version = format!("0.0.{patch}");
            for moment in [StarMoment::Shared, StarMoment::LongUse] {
                assert!(store.ask_star(moment, at, &version), "{version} {moment:?}");
                at += STAR_GAP_MS;
            }
        }
        let record = store.get();
        let kept: Vec<_> = record
            .star
            .asked
            .iter()
            .map(|ask| ask.version.as_deref().unwrap())
            .collect();
        assert_eq!(kept, ["0.0.30", "0.0.30", "0.0.31", "0.0.31"]);
        // This version's two are among them: it asks no more, however long after.
        assert_eq!(
            star_check(
                &record,
                StarMoment::Shared,
                at + 100 * DAY_MS,
                false,
                "0.0.31"
            ),
            Err(StarBlock::Full)
        );
        // A test build of it is the same version, as for the WeChat card.
        assert_eq!(
            star_check(
                &record,
                StarMoment::Shared,
                at + 100 * DAY_MS,
                false,
                "0.0.31-qa.1"
            ),
            Err(StarBlock::Full)
        );
        assert!(!store.ask_star(StarMoment::Shared, at, "0.0.31"));
        assert!(store.ask_star(StarMoment::Shared, at, "0.0.32-qa.1"));
        assert_eq!(
            star_check(&store.get(), StarMoment::Shared, at, false, "0.0.32"),
            Err(StarBlock::Asked),
            "the release asks no moment its test build asked"
        );
        assert_eq!(store.get().star.asked.len(), STAR_ASKS_KEPT);
    }

    // ---- Downgrades ----

    #[test]
    fn a_field_from_a_later_version_is_ignored_and_the_file_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        fs::write(
            &path,
            br#"{"install":"fresh","days":4,"wechat":{"followed":true,"later":[1]},"later":{"a":1}}"#,
        )
        .unwrap();
        let store = OnboardingStore::open(&path, false);
        assert!(
            !path.with_extension("json.invalid").exists(),
            "not moved aside"
        );
        let record = store.get();
        assert_eq!((record.install, record.days), (Install::Fresh, 4));
        assert!(record.wechat.followed);
        // Saved again (a new day), the file keeps what this version knows.
        store.record_day(NOW);
        let saved = fs::read_to_string(&path).unwrap();
        assert!(!saved.contains("later"), "{saved}");
        assert_eq!(OnboardingStore::open(&path, false).get(), store.get());
    }

    #[test]
    fn a_downgrade_to_0027_leaves_the_record_whole_for_the_way_back() {
        // 0.0.27 has no record: its user, settings.json there, arrives as an upgrade with nothing
        // asked, the WeChat card included.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        let store = OnboardingStore::open(&path, false);
        let arrived = store.get();
        assert_eq!(arrived.install, Install::Upgrade);
        assert!(arrived.star.asked.is_empty());
        assert_eq!(arrived.wechat, WechatRecord::default());

        // Every field this version writes, the Star's versions and the WeChat card among them.
        store.view("0.0.28", &[], NOW);
        for day in 0..LONG_USE_DAYS {
            store.record_day(NOW - i64::from(LONG_USE_DAYS - day) * DAY_MS);
        }
        for game in 0..LONG_USE_GAMES {
            assert!(store.record_game(50 + i64::from(game), NOW - DAY_MS));
        }
        assert!(store.ask_star(StarMoment::Shared, NOW - 20 * DAY_MS, "0.0.28"));
        assert!(store.ask_wechat("0.0.28", NOW - 4 * DAY_MS));
        store.wechat_followed();
        store.star_opened();
        let written = store.get();
        assert_eq!(written.star.asked[0].version.as_deref(), Some("0.0.28"));
        assert!(!written.wechat.asked.is_empty() && written.wechat.followed);
        let bytes = fs::read(&path).unwrap();

        // 0.0.27 never touches the file; back on this version it opens as written.
        let back = OnboardingStore::open(&path, false);
        assert!(!path.with_extension("json.invalid").exists());
        assert_eq!(back.get(), written);
        assert_eq!(fs::read(&path).unwrap(), bytes, "opening it writes nothing");
    }

    #[test]
    fn a_0028_test_builds_record_opens_whole_its_prompts_an_earlier_versions() {
        // What a 0.0.28 test build before the versions and the WeChat card wrote: 不再提示 pressed,
        // a Star prompt with no version, no `wechat`.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        fs::write(
            &path,
            r#"{"install":"fresh","days":7,"games":20,"lastDay":1,"star":{"asked":[{"moment":"shared","at":1765700000000}],"never":true,"opened":false}}"#,
        )
        .unwrap();
        let store = OnboardingStore::open(&path, false);
        assert!(!path.with_extension("json.invalid").exists());
        let record = store.get();
        assert_eq!(record.install, Install::Fresh);
        assert_eq!(
            record.star.asked,
            [StarAsk {
                moment: StarMoment::Shared,
                at: NOW,
                version: None,
            }]
        );
        assert_eq!(record.wechat, WechatRecord::default());
        // Its prompt holds both asks back for their gaps, yet counts as an earlier version's.
        assert_eq!(
            wechat_check(&record, "0.0.28", NOW + ASK_GAP_MS - 1),
            Err(WechatBlock::TooSoon)
        );
        assert_eq!(
            star_check(
                &record,
                StarMoment::Shared,
                NOW + STAR_GAP_MS - 1,
                false,
                "0.0.28"
            ),
            Err(StarBlock::TooSoon)
        );
        assert_eq!(
            star_check(
                &record,
                StarMoment::Shared,
                NOW + STAR_GAP_MS,
                false,
                "0.0.28"
            ),
            Ok(())
        );
    }

    #[test]
    fn a_downgrade_to_0028_and_back_keeps_the_record_whole() {
        // Every field this version writes, the Star's versions and the WeChat card among them.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        let store = OnboardingStore::open(&path, true);
        store.view("0.0.29", &[], NOW);
        for day in 0..LONG_USE_DAYS {
            store.record_day(NOW - i64::from(LONG_USE_DAYS - day) * DAY_MS);
        }
        for game in 0..LONG_USE_GAMES {
            assert!(store.record_game(50 + i64::from(game), NOW - DAY_MS));
        }
        store.dismiss_welcome();
        assert!(store.ask_star(StarMoment::Shared, NOW - 20 * DAY_MS, "0.0.29"));
        assert!(store.ask_wechat("0.0.29", NOW - 4 * DAY_MS));
        store.wechat_followed();
        store.star_opened();
        let written = store.get();
        let saved = fs::read_to_string(&path).unwrap();
        assert!(
            !saved.contains("telemetryNotice"),
            "no record of a statistics notice: {saved}"
        );

        // The very code 0.0.28 runs (`onboarding/v0028.rs`) opens it whole, with no notice seen.
        let old = v0028::OnboardingStore::open(&path, false);
        assert!(!path.with_extension("json.invalid").exists());
        let mut opened = json(old.get());
        let notice = opened.as_object_mut().unwrap().remove("telemetryNotice");
        assert_eq!(notice, Some(serde_json::json!(0)));
        assert_eq!(opened, json(&written));
        // 0.0.28 tells about the statistics once, as it would after 0.0.27, and records it.
        old.set_telemetry_notice(1);
        assert!(old.view("0.0.28", &[], NOW).telemetry_notice);
        old.mark_telemetry_notice_seen();
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("telemetryNotice")
        );

        // Back on this version, the record opens whole and the notice's number is ignored.
        let back = OnboardingStore::open(&path, false);
        assert!(!path.with_extension("json.invalid").exists());
        assert_eq!(back.get(), written);
        // Saved again (a new day), the file keeps what this version knows.
        back.record_day(NOW + DAY_MS);
        assert!(
            !fs::read_to_string(&path)
                .unwrap()
                .contains("telemetryNotice")
        );
    }

    /// Either version's record as JSON, to compare the two across their types.
    fn json(record: impl Serialize) -> serde_json::Value {
        serde_json::to_value(record).unwrap()
    }

    // ---- The store ----

    #[test]
    fn a_new_install_is_written_at_once_and_sees_its_own_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        let store = OnboardingStore::open(&path, true);
        assert!(path.exists(), "written before anything else is");
        assert_eq!(
            OnboardingStore::open(&path, false).get().install,
            Install::Fresh
        );
        let manifests = [manifest("0.0.28", true)];
        let view = store.view("0.0.28", &manifests, NOW);
        assert!(
            view.whats_new.versions.is_empty(),
            "a new install is not introduced"
        );
        assert!(view.welcome, "it gets the 开始使用 card");
        assert_eq!(store.get().last_seen_version.as_deref(), Some("0.0.28"));
        // The next version with features is introduced.
        let next = [manifest("0.0.28", true), manifest("0.0.29", true)];
        assert_eq!(
            store.view("0.0.29", &next, NOW).whats_new.versions,
            ["0.0.29"]
        );
    }

    #[test]
    fn the_welcome_card_goes_with_its_cross_or_the_first_game() {
        let dir = tempfile::tempdir().unwrap();
        let store = OnboardingStore::open(dir.path().join("onboarding.json"), true);
        assert!(store.view("0.0.28", &[], NOW).welcome);
        assert!(store.record_game(5, NOW));
        assert!(
            !store.view("0.0.28", &[], NOW).welcome,
            "after the first game"
        );

        let other = tempfile::tempdir().unwrap();
        let dismissed = OnboardingStore::open(other.path().join("onboarding.json"), true);
        dismissed.dismiss_welcome();
        assert!(!dismissed.view("0.0.28", &[], NOW).welcome);
        let upgrade = OnboardingStore::open(other.path().join("upgrade.json"), false);
        assert!(
            !upgrade.view("0.0.28", &[], NOW).welcome,
            "an upgrade never sees it"
        );
    }

    #[test]
    fn an_upgrade_is_introduced_once_and_a_fix_only_version_is_recorded_quietly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        let store = OnboardingStore::open(&path, false);
        let manifests = [manifest("0.0.28", true), manifest("0.0.29", false)];
        assert_eq!(
            store.view("0.0.28", &manifests, NOW).whats_new.versions,
            ["0.0.28"]
        );
        store.mark_seen("0.0.28");
        assert!(
            store
                .view("0.0.28", &manifests, NOW)
                .whats_new
                .versions
                .is_empty()
        );
        assert!(
            store
                .view("0.0.29", &manifests, NOW)
                .whats_new
                .versions
                .is_empty(),
            "0.0.29 has fixes alone"
        );
        assert_eq!(
            OnboardingStore::open(&path, false)
                .get()
                .last_seen_version
                .as_deref(),
            Some("0.0.29"),
            "and is recorded as seen"
        );
        store.mark_seen("0.0.27");
        assert_eq!(
            store.get().last_seen_version.as_deref(),
            Some("0.0.29"),
            "never back"
        );
    }

    #[test]
    fn the_first_game_of_a_new_install_is_its_first_success_in_that_run_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        let store = OnboardingStore::open(&path, true);
        store.record_day(NOW);
        assert!(store.record_game(11, NOW));
        assert_eq!(
            store.view("0.0.28", &[], NOW).star_moments,
            [StarMoment::FirstSuccess, StarMoment::Shared]
        );
        let restarted = OnboardingStore::open(&path, false);
        assert_eq!(
            restarted.view("0.0.28", &[], NOW).star_moments,
            [StarMoment::Shared],
            "the next run has no first success"
        );
        assert!(store.ask_star(StarMoment::FirstSuccess, NOW, "0.0.28"));
        assert!(!store.ask_star(StarMoment::FirstSuccess, NOW + 6 * DAY_MS, "0.0.28"));
    }

    #[test]
    fn a_bad_file_is_moved_aside_and_counts_as_an_upgrade() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        fs::write(&path, b"{ not json").unwrap();
        let store = OnboardingStore::open(&path, true);
        assert!(path.with_extension("json.invalid").exists());
        assert_eq!(store.get().install, Install::Upgrade);
        assert!(path.exists(), "a new record replaces it");
    }

    #[test]
    fn a_record_that_cannot_be_written_is_kept_in_memory() {
        let dir = tempfile::tempdir().unwrap();
        // The record's path is a directory: every write fails.
        let path = dir.path().join("onboarding.json");
        fs::create_dir(&path).unwrap();
        let store = OnboardingStore::open(&path, false);
        store.record_day(NOW);
        assert!(store.ask_star(StarMoment::Shared, NOW, "0.0.28"));
        assert!(
            !store.ask_star(StarMoment::Shared, NOW, "0.0.28"),
            "this run remembers"
        );
    }

    #[test]
    fn a_record_that_cannot_be_read_is_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("onboarding.json");
        let mut kept = Onboarding {
            last_seen_version: Some("0.0.27".into()),
            ..Onboarding::default()
        };
        kept.star.opened = true;
        let bytes = serde_json::to_vec_pretty(&kept).unwrap();
        fs::write(&path, &bytes).unwrap();
        // A backup or antivirus tool holds the file without read sharing.
        let held = io::Error::from(io::ErrorKind::PermissionDenied);
        let store = OnboardingStore::from_read(path.clone(), false, Err(held));
        store.record_day(NOW);
        store.mark_seen("0.0.28");
        store.dismiss_welcome();
        assert_eq!(store.get().last_seen_version.as_deref(), Some("0.0.28"));
        assert_eq!(
            fs::read(&path).unwrap(),
            bytes,
            "the Star opened and the versions seen are still there for the next start"
        );
        assert_eq!(OnboardingStore::open(&path, false).get(), kept);
    }

    #[test]
    fn the_file_is_a_few_hundred_bytes_of_camel_case() {
        let mut record = Onboarding {
            install: Install::Fresh,
            last_seen_version: Some("0.0.28".into()),
            ..Onboarding::default()
        };
        for id in 0..RECENT_GAMES as i64 {
            count_game(&mut record, 9_000_000_000 + id, NOW);
        }
        record.star.asked = vec![
            StarAsk {
                moment: StarMoment::FirstSuccess,
                at: NOW,
                version: Some("0.0.28".into()),
            },
            StarAsk {
                moment: StarMoment::LongUse,
                at: NOW,
                version: Some("0.0.28".into()),
            },
        ];
        let text = serde_json::to_string_pretty(&record).unwrap();
        assert!(text.len() < 1024, "{} bytes", text.len());
        assert!(text.contains("\"lastSeenVersion\"") && text.contains("\"firstSuccess\""));
        let back: Onboarding = serde_json::from_str(&text).unwrap();
        assert_eq!(back, record);
        let empty: Onboarding = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.install, Install::Upgrade, "fields default one by one");
    }
}
