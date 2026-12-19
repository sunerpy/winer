//! The ability card's reads (`crate::ability`): a tab's newest games from the shard's match-history
//! server, one queue at a time by its tag, with the History page's paging, its server's slots and
//! its busy reading (`history_page`), through a history cache of their own.

use super::*;
use crate::{
    ability::{self, AbilityMode, AbilityView},
    history::Newest,
    rating::Role,
};

/// The newest games looked at for the tab a card opens on (`ability::newest_mode`): as many as the
/// overview's 近期对局 ask for, so that page is usually kept already.
pub(super) const NEWEST: u32 = 10;

/// A card on a shard without a match-history server winer can read: the client's own list keeps no
/// queue apart and holds twenty games.
const NO_SERVER: &str = "this region has no match-history server winer can read";

/// The cache key of `puuid`'s pages of `queue`; a puuid holds no `/` (`segment`).
pub(super) fn key(puuid: &str, queue: i64) -> String {
    format!("{puuid}/q{queue}")
}

/// Every key of `puuid`'s: one a queue of every tab.
pub(super) fn keys(puuid: &str) -> impl Iterator<Item = String> + '_ {
    ability::MODE_QUEUES
        .iter()
        .flat_map(|(_, queues)| queues.iter())
        .map(move |&queue| key(puuid, queue))
}

/// The newest games of `queues` together (`ability::merge`), each queue read on its own from its
/// newest game on (`fetch`, given the queue, where to begin and how many), all at once. One queue
/// failing fails the tab: the other's games alone would pass for all of it.
pub(super) async fn mode_games<F, Fut>(
    queues: &[i64],
    fetch: F,
) -> Result<Vec<Arc<Game>>, CoreError>
where
    F: Fn(i64, u32, u32) -> Fut,
    Fut: Future<Output = Result<HistoryPage, CoreError>>,
{
    let read =
        futures_util::future::try_join_all(queues.iter().map(|&queue| queue_games(queue, &fetch)))
            .await?;
    Ok(ability::merge(read))
}

/// One queue's newest [`ability::GAMES`] places: a page after another, each from where the last
/// one's entries ended (a busy server's pages hold ten, `history_page`), until there are as many or
/// the queue's history ends.
async fn queue_games<F, Fut>(queue: i64, fetch: &F) -> Result<Vec<Arc<Game>>, CoreError>
where
    F: Fn(i64, u32, u32) -> Fut,
    Fut: Future<Output = Result<HistoryPage, CoreError>>,
{
    let mut games = Vec::new();
    let mut begin = 0;
    while begin < ability::GAMES {
        let page = fetch(queue, begin, ability::GAMES - begin).await?;
        let read = page.entries.len() as u32;
        begin += read;
        games.extend(page.entries.into_iter().flatten());
        if !page.more || read == 0 {
            break;
        }
    }
    Ok(games)
}

/// How the card's pages kept serve for `role`: a role chosen is another look at the games its tab
/// read, which stay until the player finishes a game or the user refreshes; a tab opened reads its
/// newest games again after `NEWEST_TTL`, as the History page does.
pub(super) fn newest_for(role: Option<Role>) -> Newest {
    if role.is_some() {
        Newest::UntilDue
    } else {
        Newest::Fresh
    }
}

/// A page `look` finds kept, else `read` and given to `keep` with when the read began; the reads
/// of one `flight` one at a time (`Flights`), so a tab chosen again while it is read waits and
/// finds its pages kept. A page kept already is taken without waiting.
pub(super) async fn kept_or_read<L, R, Fut, K>(
    flights: &Flights,
    flight: String,
    look: L,
    read: R,
    keep: K,
) -> Result<HistoryPage, CoreError>
where
    L: Fn() -> Result<Option<HistoryPage>, CoreError>,
    R: FnOnce() -> Fut,
    Fut: Future<Output = Result<HistoryPage, CoreError>>,
    K: FnOnce(&HistoryPage, Instant) -> Result<(), CoreError>,
{
    if let Some(page) = look()? {
        return Ok(page);
    }
    let _read = flights.hold(flight).await;
    if let Some(page) = look()? {
        return Ok(page);
    }
    let started = Instant::now();
    let page = read().await?;
    keep(&page, started)?;
    Ok(page)
}

/// One page of `puuid`'s games of `queue` for the card on the connected shard: kept in `cache` as
/// `newest` says, else `read` once at a time (`kept_or_read`) and kept there.
pub(super) async fn card_page<R, Fut>(
    (cache, flights): (&Mutex<HistoryCache>, &Flights),
    (viewer, puuid, queue): (&str, &str, i64),
    (begin, count): (u32, u32),
    newest: Newest,
    read: R,
) -> Result<HistoryPage, CoreError>
where
    R: FnOnce() -> Fut,
    Fut: Future<Output = Result<HistoryPage, CoreError>>,
{
    let key = key(puuid, queue);
    kept_or_read(
        flights,
        format!("a/{key}@{begin}"),
        || Ok(lock(cache).page_from(viewer, &key, begin, count, newest, Instant::now())),
        read,
        |page, started| {
            lock(cache).put_read(viewer, &key, begin, page.clone(), started, Instant::now());
            Ok(())
        },
    )
    .await
}

/// One page of `puuid`'s games of `queue` from `shard`'s server: whole while the server copes,
/// else a game a request (`history_page`).
pub(super) async fn queue_page(
    server: &HistoryServer,
    shard: &Shard,
    puuid: &str,
    queue: i64,
    begin: u32,
    count: u32,
) -> Result<HistoryPage, CoreError> {
    let (page, more) = history_page(
        |begin, count| shard_page(server, shard, puuid, Some(queue), begin, count, false),
        server,
        begin,
        count,
    )
    .await?;
    Ok(HistoryPage {
        entries: page
            .entries
            .into_iter()
            .map(|game| game.map(Arc::new))
            .collect(),
        more,
        source: HistorySource::Server,
    })
}

impl Service {
    /// The ability card (能力评价) of `puuid` on the connected shard: their newest games of `mode`
    /// (the tab of their newest game where none is asked for), as `role` played them (the role they
    /// played most there for `None`), against winer's sample of the tab. From the shard's server
    /// alone.
    pub async fn ability(
        &self,
        puuid: &str,
        mode: Option<AbilityMode>,
        role: Option<Role>,
    ) -> Result<AbilityView, CoreError> {
        segment(puuid)?;
        let client = self.client()?;
        let me = lock(&client.live).me.clone();
        self.scope_account(&me);
        let mode = match mode {
            Some(mode) => mode,
            None => {
                let newest = self.match_history(puuid, 0, NEWEST).await;
                let queues = newest.iter().flat_map(|page| &page.games);
                ability::newest_mode(queues.map(|game| game.queue_id))
            }
        };
        let shard = match shard(&client).await {
            Some(Ok(shard)) => shard,
            Some(Err(error)) => return Err(error),
            // A shard named, with no server: asking again will not help. One unnamed is one the
            // client did not say, which another try may tell (`shard`).
            None if client.platform_id.is_empty() => {
                return Err(CoreError::Remote(NO_SERVER.into()));
            }
            None => return Err(CoreError::Unsupported(NO_SERVER.into())),
        };
        let (viewer, shard, server) = (me.as_str(), &shard, &self.inner.history_server);
        let newest = newest_for(role);
        let kept = (&self.inner.ability, &self.inner.reads);
        let fetch = |queue: i64, begin: u32, count: u32| {
            card_page(
                kept,
                (viewer, puuid, queue),
                (begin, count),
                newest,
                move || queue_page(server, shard, puuid, queue, begin, count),
            )
        };
        let games = mode_games(mode.queues(), fetch).await?;
        self.same_account(&client, &me)?;
        let data = lock(&client.data).clone().unwrap_or_default();
        Ok(ability::view(
            mode,
            role,
            puuid,
            &games,
            &data.roles,
            ability::table(),
        ))
    }

    /// `puuids`' ability pages on the connected shard are asked for again by the next card that
    /// shows them, as their newest history pages are after a game or a refresh.
    pub(super) fn expire_abilities(&self, puuids: &[impl AsRef<str>]) {
        let keys: Vec<String> = puuids
            .iter()
            .flat_map(|puuid| keys(puuid.as_ref()))
            .collect();
        lock(&self.inner.ability).expire_newest(keys.iter().map(String::as_str), Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// A queue's history on a server: `games` games, newest first, of creation times that step down
    /// by `step` from `newest`.
    fn history(queue: i64, games: u32, newest: i64, step: i64) -> Vec<Arc<Game>> {
        (0..i64::from(games))
            .map(|at| {
                Arc::new(Game {
                    game_id: queue * 1_000 + at,
                    game_creation: newest - at * step,
                    queue_id: queue,
                    ..Game::default()
                })
            })
            .collect()
    }

    /// `count` places of `games` from `begin`, `busy` at most a page, as `history_page` answers.
    fn page_of(games: &[Arc<Game>], begin: u32, count: u32, busy: Option<u32>) -> HistoryPage {
        let count = busy.map_or(count, |most| count.min(most));
        let entries: Vec<_> = games
            .iter()
            .skip(begin as usize)
            .take(count as usize)
            .map(|game| Some(game.clone()))
            .collect();
        HistoryPage {
            more: (begin + count) < games.len() as u32 || (entries.len() as u32) == count,
            entries,
            source: HistorySource::Server,
        }
    }

    #[tokio::test]
    async fn a_tab_of_two_queues_would_read_each_by_itself_and_merge_their_newest_fifty() {
        // Each tab reads one queue now; one of two would be read this way. Blind pick's newest
        // games are older than Swiftplay's newest, then they interleave.
        let blind = history(430, 70, 10_000, 10);
        let swift = history(480, 30, 10_005, 30);
        let asked = Mutex::new(Vec::new());
        let games = mode_games(&[430, 480], |queue, begin, count| {
            asked.lock().unwrap().push((queue, begin, count));
            let games = if queue == 430 { &blind } else { &swift };
            std::future::ready(Ok(page_of(games, begin, count, None)))
        })
        .await
        .unwrap();
        let mut asked = asked.into_inner().unwrap();
        asked.sort_unstable();
        assert_eq!(asked, [(430, 0, 50), (480, 0, 50)], "a page of each queue");
        assert_eq!(games.len(), 50);
        assert!(
            games
                .windows(2)
                .all(|pair| pair[0].game_creation >= pair[1].game_creation)
        );
        assert_eq!(games[0].queue_id, 480, "Swiftplay's newest is the newest");
        let swifts = games.iter().filter(|game| game.queue_id == 480).count();
        assert!(
            (10..30).contains(&swifts),
            "{swifts} of Swiftplay's among them"
        );
    }

    #[tokio::test]
    async fn a_busy_server_gives_a_queue_ten_at_a_time_and_its_end_stops_the_reading() {
        let solo = history(420, 23, 5_000, 10);
        let asked = Mutex::new(Vec::new());
        let games = mode_games(AbilityMode::Solo.queues(), |_, begin, count| {
            asked.lock().unwrap().push((begin, count));
            std::future::ready(Ok(page_of(&solo, begin, count, Some(10))))
        })
        .await
        .unwrap();
        assert_eq!(games.len(), 23, "the whole history");
        assert_eq!(asked.into_inner().unwrap(), [(0, 50), (10, 40), (20, 30)]);
    }

    #[tokio::test]
    async fn one_queue_failing_fails_the_tab() {
        let blind = history(430, 5, 1_000, 10);
        let failed = mode_games(&[430, 480], |queue, begin, count| {
            std::future::ready(if queue == 480 {
                Err(CoreError::Unavailable("busy".into()))
            } else {
                Ok(page_of(&blind, begin, count, None))
            })
        })
        .await;
        assert!(
            matches!(failed, Err(CoreError::Unavailable(_))),
            "{failed:?}"
        );
    }

    #[tokio::test]
    async fn a_tab_read_twice_at_once_then_again_reads_each_busy_page_once() {
        // The card's reads (`card_page`, as `Service::ability` makes them), the server busy all
        // along.
        let solo = history(420, 60, 9_000, 10);
        let (cache, flights) = (Mutex::new(HistoryCache::default()), Flights::default());
        let read = Mutex::new(Vec::new());
        let fetch = |queue: i64, begin: u32, count: u32| {
            let (cache, flights, read, solo) = (&cache, &flights, &read, &solo);
            card_page(
                (cache, flights),
                ("me", "PUUID-1", queue),
                (begin, count),
                newest_for(None),
                move || async move {
                    lock(read).push(begin);
                    tokio::task::yield_now().await;
                    Ok(page_of(solo, begin, count, Some(10)))
                },
            )
        };
        // The same tab chosen again while it is read, then once more.
        let queues = AbilityMode::Solo.queues();
        let (first, second) = tokio::join!(mode_games(queues, &fetch), mode_games(queues, &fetch));
        let again = mode_games(queues, &fetch).await.unwrap();
        assert_eq!((first.unwrap().len(), second.unwrap().len()), (50, 50));
        assert_eq!(again.len(), 50);
        assert_eq!(
            read.into_inner().unwrap(),
            [0, 10, 20, 30, 40],
            "each busy page asked for once"
        );
    }

    #[tokio::test]
    async fn a_refresh_while_a_tab_is_read_reads_its_newest_games_again() {
        let solo = history(420, 60, 9_000, 10);
        let (cache, flights) = (Mutex::new(HistoryCache::default()), Flights::default());
        let read = Mutex::new(Vec::new());
        let (started, start) = (tokio::sync::Notify::new(), tokio::sync::Notify::new());
        let page = |role: Option<Role>| {
            let (cache, flights, read, solo) = (&cache, &flights, &read, &solo);
            let (started, start) = (&started, &start);
            card_page(
                (cache, flights),
                ("me", "PUUID-1", 420),
                (0, 50),
                newest_for(role),
                move || async move {
                    let first = {
                        let mut read = lock(read);
                        read.push(0);
                        read.len() == 1
                    };
                    if first {
                        // The first read is on its way while the user refreshes.
                        started.notify_one();
                        start.notified().await;
                    }
                    Ok(page_of(solo, 0, 50, None))
                },
            )
        };
        let first = page(None);
        let refreshed = async {
            started.notified().await;
            let keys: Vec<String> = keys("PUUID-1").collect();
            lock(&cache).expire_newest(keys.iter().map(String::as_str), Instant::now());
            // The card asks again behind the read out, for a role this time, then that read lands.
            let again = page(Some(Role::Mage));
            start.notify_one();
            again.await
        };
        let (first, again) = tokio::join!(first, refreshed);
        assert_eq!(
            (first.unwrap().entries.len(), again.unwrap().entries.len()),
            (50, 50)
        );
        assert_eq!(
            read.into_inner().unwrap(),
            [0, 0],
            "read again after the refresh"
        );
    }

    #[test]
    fn a_role_chosen_takes_its_tabs_games_until_a_game_ends_and_a_tab_opened_for_ninety_seconds() {
        assert_eq!(newest_for(Some(Role::Support)), Newest::UntilDue);
        assert_eq!(newest_for(None), Newest::Fresh);
    }

    #[test]
    fn every_queue_of_every_tab_has_a_key_of_its_own_for_a_player() {
        let keys: Vec<String> = keys("PUUID-1").collect();
        assert_eq!(keys.len(), 6);
        assert!(
            keys.contains(&"PUUID-1/q430".to_owned()) && keys.contains(&"PUUID-1/q2400".to_owned())
        );
    }
}
