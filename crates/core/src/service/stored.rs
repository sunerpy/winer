//! The history kept on this machine (`history_store`), as the service reads and writes it: a kept
//! player's list read from the file, its top confirmed with the server by its newest ten, the
//! places past its end read from the server and kept; the records champ select and the History
//! page read; the view with no client; and 设置 › 关于 › 存储空间's figures, cap and 清除战绩缓存.
//!
//! Every call into the file runs on the blocking pool. The memory caches stay in front of it for
//! players it does not hold (`history`), and a list it holds is read from it alone, so the two
//! never disagree about where a game sits.

use std::sync::Arc;

use super::*;
use crate::{
    history_store::{self, CHECK_MOST, CHECK_PLACES, HistoryStore, Kept, Merge, Place},
    view::{HistoryStoreReport, HistoryTrim, OfflineHistory, StoredKind, StoredPlayer},
};

/// The places a record reads at most, as `RECORD_PAGES` do.
const RECORD_MOST: u32 = 100;
/// The players kept that the offline search lists (本机保存的玩家).
const OFFLINE_PLAYERS: u32 = 5;

/// One player's list in the history cache, as a read of their history keeps it, and what the cap
/// leaves alone after it writes.
#[derive(Clone)]
pub(super) struct Keeping {
    store: Arc<HistoryStore>,
    /// Confirmations of a list's top, one at a time a player: the History page and its strip
    /// read the same player at once, and only one of them asks the server.
    checks: Arc<Flights>,
    viewer: String,
    platform: String,
    puuid: String,
    kind: StoredKind,
    cap: u64,
    shown: Arc<HashSet<(String, String)>>,
}

impl Keeping {
    fn key(&self) -> history_store::Key<'_> {
        history_store::Key {
            viewer: &self.viewer,
            platform: &self.platform,
            puuid: &self.puuid,
        }
    }

    /// `work` on the blocking pool, with the store and this list's key.
    async fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&HistoryStore, history_store::Key) -> T + Send + 'static,
    ) -> Option<T> {
        let keeping = self.clone();
        tokio::task::spawn_blocking(move || work(&keeping.store, keeping.key()))
            .await
            .map_err(|error| warn!(%error, "a history cache call failed"))
            .ok()
    }

    /// A write, then the file within its cap.
    async fn write<T: Send + 'static>(
        &self,
        work: impl FnOnce(&HistoryStore, history_store::Key) -> T + Send + 'static,
    ) -> Option<T> {
        let (cap, shown) = (self.cap, self.shown.clone());
        self.run(move |store, key| {
            let done = work(store, key);
            store.trim_to(cap, &shown);
            done
        })
        .await
    }

    /// Keeps a page read from the server from its `begin`-th place: the newest on top of the list
    /// (the list made again from it where it does not reach back), older ones at its bottom.
    /// Takes what is kept of each game off the page.
    pub(super) async fn keep_read(&self, begin: u32, page: &mut sgp::Page, more: bool) {
        let kept = std::mem::take(&mut page.kept);
        let Some(places) = history_store::places(&page.entries, &kept) else {
            return;
        };
        let (kind, now) = (self.kind, now_ms());
        self.write(move |store, key| {
            if begin > 0 {
                store.put_older(key, kind, begin, &places, more, now);
            } else if store.put_top(key, kind, &places, more, now) == Some(Merge::NoOverlap)
                && !places.is_empty()
            {
                store.replace(key, kind, &places, more, now);
            }
        })
        .await;
    }

    pub(super) async fn put_profile(&self, summoner: Summoner, ranked: Option<RankedStats>) {
        let (kind, now) = (self.kind, now_ms());
        self.write(move |store, key| {
            store.put_profile(key, kind, &summoner, ranked.as_ref(), now);
        })
        .await;
    }
}

/// How far a read of a kept list may reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    /// The top confirmed where due, the places past the list's end read from the server.
    Server,
    /// The file alone, at once: the History page's first sight of a player, read on after.
    Stored,
    /// The file alone, and nothing past it: there is no client.
    Offline,
}

/// What reading a page through the history cache came to.
pub(super) struct KeptRead {
    pub(super) page: HistoryPage,
    pub(super) checked_at: Option<i64>,
    pub(super) unconfirmed: bool,
    pub(super) partial: bool,
}

/// `count` places of a kept player's history from the `begin`-th: their top confirmed first where
/// it is due, the places kept read from the file, and those past the list's end read from the
/// server (`fetch`, given where to begin and how many) and kept, as far as `reach` goes. `None`
/// where the player's list is not kept, or the page begins past its end: it is read as before, and
/// kept as it comes.
pub(super) async fn kept_page<F, Fut>(
    keeping: &Keeping,
    begin: u32,
    count: u32,
    reach: Reach,
    fetch: &mut F,
) -> Option<Result<KeptRead, CoreError>>
where
    F: FnMut(u32, u32) -> Fut,
    Fut: Future<Output = Result<(sgp::Page, bool), CoreError>>,
{
    let state = keeping.run(|store, key| store.state(key)).await??;
    if begin > state.listed || (state.listed == 0 && !state.complete) {
        return None;
    }
    let mut unconfirmed = reach == Reach::Offline;
    if begin == 0 && reach != Reach::Offline {
        let due = || async {
            let now = now_ms();
            keeping
                .run(move |store, key| store.needs_check(key, now))
                .await
                .unwrap_or(true)
        };
        if reach == Reach::Stored {
            unconfirmed = due().await;
        } else if due().await {
            // One confirmation at a time: a second reader waits for the first, then finds the
            // top confirmed, unless the first could not.
            let flight = format!("{}/{}/{}", keeping.viewer, keeping.platform, keeping.puuid);
            let _check = keeping.checks.hold(flight).await;
            if due().await {
                unconfirmed = !confirm_top(keeping, fetch).await;
            }
        }
    }
    let kind = keeping.kind;
    let now = now_ms();
    let kept: Kept = keeping
        .run(move |store, key| {
            store.touch(key, kind, now);
            store.list(key, begin, count)
        })
        .await??;
    let mut entries: Vec<Option<Arc<Game>>> = kept
        .entries
        .into_iter()
        .map(|entry| entry.map(Arc::new))
        .collect();
    let end = begin + entries.len() as u32;
    let mut more = end < kept.listed || !kept.complete;
    let mut partial = false;
    if reach == Reach::Offline && !kept.complete && end == kept.listed {
        // Nothing to read on from: the places kept end here.
        more = false;
        partial = true;
    } else if reach == Reach::Server
        && (entries.len() as u32) < count
        && !kept.complete
        && end == kept.listed
    {
        match fetch(end, count - entries.len() as u32).await {
            Ok((mut page, page_more)) => {
                keeping.keep_read(end, &mut page, page_more).await;
                entries.extend(page.entries.into_iter().map(|entry| entry.map(Arc::new)));
                more = page_more;
            }
            Err(error) if entries.is_empty() => return Some(Err(error)),
            Err(error) => debug!(%error, "the places past those kept did not come"),
        }
    }
    Some(Ok(KeptRead {
        page: HistoryPage {
            entries,
            more,
            source: HistorySource::Server,
        },
        checked_at: kept.checked_at,
        unconfirmed,
        partial,
    }))
}

/// Confirms a kept list's top with the server (`fetch`): its newest [`CHECK_PLACES`], one request
/// (ten single games while the server is too busy for pages), put on top; read further down, as far
/// as [`CHECK_MOST`], while every place read is new; the list made again from what was read when
/// even that does not reach back into it. Returns whether the top was confirmed.
async fn confirm_top<F, Fut>(keeping: &Keeping, fetch: &mut F) -> bool
where
    F: FnMut(u32, u32) -> Fut,
    Fut: Future<Output = Result<(sgp::Page, bool), CoreError>>,
{
    let mut places: Vec<Option<Place>> = Vec::new();
    let mut begin = 0;
    loop {
        let count = if begin == 0 {
            CHECK_PLACES
        } else {
            HISTORY_PAGE.min(CHECK_MOST - begin)
        };
        let (page, more) = match fetch(begin, count).await {
            Ok(answer) => answer,
            Err(error) => {
                debug!(%error, "the newest games were not confirmed");
                return false;
            }
        };
        let read = page.entries.len() as u32;
        let Some(new) = history_store::places(&page.entries, &page.kept) else {
            return false;
        };
        places.extend(new);
        begin += read;
        let all = Arc::new(places.clone());
        let (kind, now) = (keeping.kind, now_ms());
        let merged = keeping
            .write(move |store, key| store.put_top(key, kind, &all, more, now))
            .await
            .flatten();
        match merged {
            None => return false,
            Some(Merge::NoOverlap) if places.is_empty() => return false,
            Some(Merge::NoOverlap) if more && read > 0 && begin < CHECK_MOST => {}
            Some(Merge::NoOverlap) => {
                let all = Arc::new(places);
                keeping
                    .write(move |store, key| store.replace(key, kind, &all, more, now))
                    .await;
                return true;
            }
            Some(_) => return true,
        }
    }
}

/// A kept player's record: their top confirmed (where due), then their newest games read from the
/// file until they hold the form's window within `focus`, read on from the server past the list's
/// end, a hundred places at most. The games, whether they are all there are, and when the top was
/// last confirmed where it could not be now. `None` for a player not kept.
pub(super) async fn kept_record<F, Fut>(
    keeping: &Keeping,
    kinds: &analysis::QueueKinds,
    focus: Option<&analysis::Focus>,
    reach: Reach,
    fetch: &mut F,
) -> Option<Result<(Vec<Game>, bool, Option<i64>), CoreError>>
where
    F: FnMut(u32, u32) -> Fut,
    Fut: Future<Output = Result<(sgp::Page, bool), CoreError>>,
{
    let mut games = Vec::new();
    let mut begin = 0;
    let mut complete = false;
    let mut as_of = None;
    while begin < RECORD_MOST {
        let read = match kept_page(
            keeping,
            begin,
            HISTORY_PAGE.min(RECORD_MOST - begin),
            reach,
            fetch,
        )
        .await
        {
            None if begin == 0 => return None,
            None => break,
            Some(Err(error)) if begin == 0 => return Some(Err(error)),
            Some(Err(error)) => {
                debug!(%error, "a further page of a kept record failed; keeping what came");
                break;
            }
            Some(Ok(read)) => read,
        };
        if begin == 0 && read.unconfirmed {
            as_of = read.checked_at.or(Some(0));
        }
        let places = read.page.entries.len() as u32;
        begin += places;
        complete = !read.page.more && !read.partial;
        games.extend(
            read.page
                .entries
                .into_iter()
                .flatten()
                .map(Arc::unwrap_or_clone),
        );
        if !read.page.more || places == 0 || analysis::window_filled(&games, kinds, focus) {
            break;
        }
    }
    Some(Ok((games, complete, as_of)))
}

/// Pages of a player's history from `shard`'s server, as many games a request as it copes with
/// (`history_page`), each game also as the history cache keeps it.
pub(super) fn kept_fetch<'a>(
    server: &'a HistoryServer,
    shard: &'a tokio::sync::OnceCell<Result<Shard, String>>,
    client: &'a Client,
    puuid: &'a str,
) -> impl FnMut(u32, u32) -> futures_util::future::BoxFuture<'a, Result<(sgp::Page, bool), CoreError>> + 'a
{
    move |begin, count| {
        Box::pin(async move {
            let shard = shard
                .get_or_init(|| async {
                    match super::shard(client).await {
                        Some(Ok(shard)) => Ok(shard),
                        Some(Err(error)) => Err(error.to_string()),
                        None => Err("the shard has no match-history server".to_owned()),
                    }
                })
                .await
                .as_ref()
                .map_err(|message| CoreError::Remote(message.clone()))?;
            history_page(
                |begin, count| shard_page(server, shard, puuid, None, begin, count, true),
                server,
                begin,
                count,
            )
            .await
        })
    }
}

/// A page of a kept history as the window takes it.
pub(super) fn match_page(puuid: &str, begin: u32, read: KeptRead, data: &GameData) -> MatchPage {
    MatchPage {
        puuid: puuid.to_owned(),
        begin,
        next: begin + read.page.entries.len() as u32,
        games: read
            .page
            .entries
            .iter()
            .flatten()
            .filter_map(|game| analysis::match_summary(puuid, game, &data.roles, &data.kinds))
            .collect(),
        has_more: read.page.more,
        source: read.page.source,
        checked_at: read.checked_at,
        unconfirmed: read.unconfirmed,
        partial: read.partial,
    }
}

/// A shard's id as the cache keys it: one of the Tencent shards with a server, in capitals.
fn kept_platform(platform: &str) -> Option<String> {
    let platform = platform.trim().to_ascii_uppercase();
    sgp::base(&platform).map(|_| platform)
}

impl Service {
    /// Where the history cache lives (`…\history`, the shell names it): opened or made with the
    /// switch on, its file removed with it off. After a run that did not end cleanly the file is
    /// looked over in the background, then brought within its cap.
    pub fn set_history_store(&self, dir: impl Into<PathBuf>) {
        let settings = self.settings().history.store;
        let store = Arc::new(if settings.enabled {
            HistoryStore::open(dir)
        } else {
            let store = HistoryStore::closed(dir);
            store.remove();
            store
        });
        if self.inner.store.set(store.clone()).is_err() {
            return;
        }
        if settings.enabled {
            let cap = settings.cap_bytes();
            self.inner.runtime.spawn_blocking(move || {
                store.check();
                store.trim_to(cap, &HashSet::new());
            });
        }
    }

    /// winer exits: the history cache marks a clean end and closes.
    pub fn close_history_store(&self) {
        if let Some(store) = self.inner.store.get() {
            store.close();
        }
    }

    /// The history cache while it is open.
    pub(super) fn history_store(&self) -> Option<Arc<HistoryStore>> {
        self.inner
            .store
            .get()
            .filter(|store| store.is_open())
            .cloned()
    }

    /// 在本机保存战绩 switched: on opens or makes the file, off removes it.
    pub(super) fn follow_history_store(
        &self,
        before: HistoryStoreSettings,
        now: HistoryStoreSettings,
    ) {
        if before.enabled == now.enabled {
            return;
        }
        if let Some(store) = self.inner.store.get() {
            if now.enabled {
                store.start();
            } else {
                store.remove();
            }
        }
        *lock(&self.inner.offline_data) = None;
    }

    /// `puuid`'s list in the history cache for `viewer` on `platform`, as `kind`; `None` while the
    /// cache is off or the shard has no server (its games come from the client, never kept), and
    /// after a full disk: what the server sends could no longer be kept, so a kept list's top
    /// would stay where it stood all run, and the player is read as one not kept is.
    pub(super) fn keeping(
        &self,
        viewer: &str,
        platform: &str,
        puuid: &str,
        kind: StoredKind,
        shown: HashSet<(String, String)>,
    ) -> Option<Keeping> {
        let store = self.history_store().filter(|store| store.is_writable())?;
        self.keeping_in(store, viewer, platform, puuid, kind, shown)
    }

    /// `puuid`'s list in `store`, as [`keeping`](Self::keeping) has it.
    fn keeping_in(
        &self,
        store: Arc<HistoryStore>,
        viewer: &str,
        platform: &str,
        puuid: &str,
        kind: StoredKind,
        shown: HashSet<(String, String)>,
    ) -> Option<Keeping> {
        let platform = kept_platform(platform)?;
        if viewer.is_empty() {
            return None;
        }
        let kind = if puuid == viewer {
            StoredKind::Me
        } else {
            kind
        };
        let mut shown = shown;
        if let Some(current) = lock(&self.inner.shown_history).clone() {
            shown.insert(current);
        }
        Some(Keeping {
            store,
            checks: self.inner.checks.clone(),
            viewer: viewer.to_owned(),
            platform,
            puuid: puuid.to_owned(),
            kind,
            cap: self.settings().history.store.cap_bytes(),
            shown: Arc::new(shown),
        })
    }

    /// The players `client`'s views show, by shard, which the cap leaves alone.
    pub(super) fn shown_kept(&self, client: &Client) -> HashSet<(String, String)> {
        let platform = client.platform_id.trim().to_ascii_uppercase();
        caches::players_shown(client)
            .into_iter()
            .map(|puuid| (platform.clone(), puuid))
            .collect()
    }

    /// The History page shows `puuid` of `platform`: the cap leaves it alone while it does.
    pub(super) fn note_history_shown(&self, platform: &str, puuid: &str) {
        *lock(&self.inner.shown_history) =
            Some((platform.trim().to_ascii_uppercase(), puuid.to_owned()));
    }

    /// The account the cache shows with no client, and its shard; `None` while a client is
    /// connected or the cache holds nobody's. Read on the blocking pool, as every call into the
    /// file is. What is kept reads after a full disk too.
    async fn offline_viewer(&self) -> Option<(Arc<HistoryStore>, String, String)> {
        if self.client().is_ok() {
            return None;
        }
        let store = self.history_store()?;
        let asked = store.clone();
        let (viewer, platform) = tokio::task::spawn_blocking(move || asked.last_viewer())
            .await
            .ok()??;
        Some((store, viewer, platform))
    }

    /// `puuid`'s list kept for the account last connected, on `platform` (its own where `None`).
    async fn offline_keeping(&self, platform: Option<&str>, puuid: &str) -> Option<Keeping> {
        let (store, viewer, own) = self.offline_viewer().await?;
        let platform = platform.map_or(own, |platform| platform.trim().to_ascii_uppercase());
        self.keeping_in(
            store,
            &viewer,
            &platform,
            puuid,
            StoredKind::Viewed,
            HashSet::new(),
        )
    }

    /// A page of `puuid`'s history with no client: what the cache keeps of it, as it stood when its
    /// top was last confirmed. Not kept, it is not there to show.
    pub(super) async fn offline_history(
        &self,
        platform: Option<&str>,
        puuid: &str,
        begin: u32,
        count: u32,
    ) -> Result<MatchPage, CoreError> {
        segment(puuid)?;
        let count = count.clamp(1, HISTORY_PAGE);
        let keeping = self
            .offline_keeping(platform, puuid)
            .await
            .ok_or(CoreError::NotConnected)?;
        let mut fetch =
            |_: u32, _: u32| async { Err::<(sgp::Page, bool), _>(CoreError::NotConnected) };
        let read = kept_page(&keeping, begin, count, Reach::Offline, &mut fetch)
            .await
            .ok_or(CoreError::NotConnected)??;
        let data = self.game_data().unwrap_or_default();
        Ok(match_page(puuid, begin, read, &data))
    }

    /// One game's scoreboard with no client, as the cache keeps it.
    pub(super) async fn offline_detail(
        &self,
        platform: Option<&str>,
        game_id: i64,
    ) -> Result<MatchDetail, CoreError> {
        let (store, viewer, own) = self.offline_viewer().await.ok_or(CoreError::NotConnected)?;
        let platform = platform.map_or(own, |platform| platform.trim().to_ascii_uppercase());
        let game = tokio::task::spawn_blocking(move || store.game(&viewer, &platform, game_id))
            .await
            .ok()
            .flatten()
            .ok_or(CoreError::NotConnected)?;
        let data = self.game_data().unwrap_or_default();
        Ok(analysis::match_detail(&game, &data.roles))
    }

    /// A kept game's scoreboard for `viewer` on `platform`, from the cache.
    pub(super) async fn kept_game(
        &self,
        viewer: &str,
        platform: &str,
        game_id: i64,
    ) -> Option<Arc<Game>> {
        let store = self.history_store()?;
        let platform = kept_platform(platform)?;
        let viewer = viewer.to_owned();
        tokio::task::spawn_blocking(move || store.game(&viewer, &platform, game_id))
            .await
            .ok()
            .flatten()
            .map(Arc::new)
    }

    /// `puuid`'s record with no client: identity, rank and the form's games as the cache keeps
    /// them, as of their top's last confirmation.
    pub(super) async fn offline_record(
        &self,
        platform: Option<&str>,
        puuid: &str,
    ) -> Result<PlayerRecord, CoreError> {
        segment(puuid)?;
        let keeping = self
            .offline_keeping(platform, puuid)
            .await
            .ok_or(CoreError::NotConnected)?;
        let kinds = self
            .game_data()
            .map(|data| data.kinds.clone())
            .unwrap_or_default();
        let mut fetch =
            |_: u32, _: u32| async { Err::<(sgp::Page, bool), _>(CoreError::NotConnected) };
        let (games, complete, as_of) =
            kept_record(&keeping, &kinds, None, Reach::Offline, &mut fetch)
                .await
                .ok_or(CoreError::NotConnected)??;
        let (profile, state) = keeping
            .run(|store, key| (store.profile(key), store.state(key)))
            .await
            .ok_or(CoreError::NotConnected)?;
        let state = state.ok_or(CoreError::NotConnected)?;
        let summoner = match profile.as_ref() {
            Some(profile) => profile.summoner.clone(),
            // Met before an identity was kept: named as the newest game names them.
            None => games
                .iter()
                .find_map(|game| {
                    game.participant_identities
                        .iter()
                        .find(|identity| identity.player.puuid == puuid)
                })
                .map(|identity| Summoner {
                    puuid: puuid.to_owned(),
                    game_name: identity.player.game_name.clone(),
                    tag_line: identity.player.tag_line.clone(),
                    profile_icon_id: identity.player.profile_icon,
                    ..Summoner::default()
                })
                .unwrap_or_else(|| Summoner {
                    puuid: puuid.to_owned(),
                    ..Summoner::default()
                }),
        };
        Ok(PlayerRecord {
            summoner,
            ranked: profile.and_then(|profile| profile.ranked),
            games,
            focus: None,
            complete,
            as_of: as_of.or(state.checked_at).or(Some(state.used_at)),
        })
    }

    /// With no client: the account last connected and the players kept most recently shown, for
    /// the History page and its search.
    pub async fn offline_overview(&self) -> Option<OfflineHistory> {
        let (store, viewer, platform) = self.offline_viewer().await?;
        let (asked, own) = (viewer.clone(), platform.clone());
        let players = tokio::task::spawn_blocking(move || store.players(&asked, OFFLINE_PLAYERS))
            .await
            .ok()?;
        Some(OfflineHistory {
            players: players
                .into_iter()
                .map(|(kept, player)| StoredPlayer {
                    platform_id: (kept != own).then_some(kept),
                    ..player
                })
                .collect(),
            viewer,
            platform_id: platform,
        })
    }

    /// With no client: the player kept whose Riot ID, as last read, is `riot_id`.
    pub async fn find_stored_player(&self, riot_id: &str) -> Result<StoredPlayer, CoreError> {
        let (store, viewer, own) = self.offline_viewer().await.ok_or(CoreError::NotConnected)?;
        let asked = riot_id.to_owned();
        let found = tokio::task::spawn_blocking(move || store.find(&viewer, &asked))
            .await
            .ok()
            .flatten();
        found
            .map(|(platform, player)| StoredPlayer {
                platform_id: (platform != own).then_some(platform),
                ..player
            })
            .ok_or_else(|| CoreError::PlayerNotFound(riot_id.to_owned()))
    }

    /// 设置 › 关于 › 存储空间's figures for the history cache.
    pub fn history_store_report(&self) -> HistoryStoreReport {
        let settings = self.settings().history.store;
        let cap = settings.cap_bytes();
        let mut report = match self.inner.store.get() {
            Some(store) if settings.enabled => store.report(cap),
            Some(store) => HistoryStoreReport {
                problem: store.problem(),
                ..HistoryStoreReport::default()
            },
            None => HistoryStoreReport::default(),
        };
        report.enabled = settings.enabled;
        report.cap_bytes = cap;
        report
    }

    /// Brings the history cache within the cap the settings hold now (a lower one just chosen),
    /// leaving the players on screen. Returns what went.
    pub fn trim_history_store(&self) -> HistoryTrim {
        let Some(store) = self.history_store() else {
            return HistoryTrim::default();
        };
        let mut shown = self
            .client()
            .map(|client| self.shown_kept(&client))
            .unwrap_or_default();
        if let Some(current) = lock(&self.inner.shown_history).clone() {
            shown.insert(current);
        }
        store.trim_to(self.settings().history.store.cap_bytes(), &shown)
    }

    /// 清除战绩缓存: everything the cache holds goes, one's own games too, and the memory's history
    /// with it, so the next look reads from the server. A cache stopped for the run (damaged, or
    /// failing) is cleared too: its files go, and it starts again empty.
    pub fn clear_history_store(&self) {
        if let Some(store) = self.inner.store.get()
            && self.settings().history.store.enabled
        {
            store.clear();
        }
        lock(&self.inner.history).clear();
        lock(&self.inner.regional_history).clear();
    }

    /// The catalog kept with the cache, for a view with no client; built once.
    pub(super) fn offline_data(&self) -> Option<Arc<GameData>> {
        let mut kept = lock(&self.inner.offline_data);
        if kept.is_none() {
            let documents = self.history_store()?.catalog()?;
            let documents: serde_json::Value = serde_json::from_slice(&documents).ok()?;
            *kept = Some(Arc::new(catalog::from_documents(&documents)));
        }
        kept.clone()
    }

    /// Keeps the connected client's catalog documents of its version with the cache.
    pub(super) async fn keep_catalog(&self, client: &Client, documents: serde_json::Value) {
        let Some(store) = self.history_store() else {
            return;
        };
        let Ok(version) = client.lcu.get::<String>("/lol-patch/v1/game-version").await else {
            return;
        };
        let version = version.split('+').next().unwrap_or_default().to_owned();
        if version.is_empty() {
            return;
        }
        let Ok(json) = serde_json::to_vec(&documents) else {
            return;
        };
        let _ =
            tokio::task::spawn_blocking(move || store.put_catalog(&version, &json, now_ms())).await;
    }

    /// `viewer` signed in on `platform`: the cache shows their history with no client next.
    pub(super) async fn remember_history_viewer(&self, viewer: &str, platform: &str) {
        let (Some(store), Some(platform)) = (self.history_store(), kept_platform(platform)) else {
            return;
        };
        let viewer = viewer.to_owned();
        let _ =
            tokio::task::spawn_blocking(move || store.remember_viewer(&viewer, &platform)).await;
    }

    /// `puuids`' kept tops on `platform` are to be confirmed at the next look.
    pub(super) fn expire_kept<'a>(
        &self,
        viewer: &str,
        platform: &str,
        puuids: impl IntoIterator<Item = &'a str>,
    ) {
        if let (Some(store), Some(platform)) = (self.history_store(), kept_platform(platform)) {
            store.expire(viewer, &platform, puuids);
        }
    }
}

#[cfg(test)]
mod tests;
