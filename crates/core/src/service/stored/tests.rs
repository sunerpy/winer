use std::{cell::RefCell, collections::HashSet, sync::Arc};

use super::*;
use crate::view::HistoryStoreProblem;

const ME: &str = "me";

/// One player's history on the shard's server: game ids, newest first, the requests it answered
/// (where each began and how many it asked for), and whether it is too busy to answer.
#[derive(Default)]
struct Server {
    ids: Vec<i64>,
    asked: Vec<(u32, u32)>,
    busy: bool,
}

impl Server {
    fn with(games: i64) -> RefCell<Self> {
        RefCell::new(Self {
            ids: (1..=games).rev().collect(),
            ..Self::default()
        })
    }

    fn play(&mut self, games: i64) {
        for _ in 0..games {
            let next = self.ids.first().map_or(1, |id| id + 1);
            self.ids.insert(0, next);
        }
    }

    fn page(&mut self, begin: u32, count: u32) -> Result<(sgp::Page, bool), CoreError> {
        self.asked.push((begin, count));
        if self.busy {
            return Err(CoreError::Unavailable("busy".into()));
        }
        let games: Vec<serde_json::Value> = self
            .ids
            .iter()
            .skip(begin as usize)
            .take(count as usize)
            .map(|&id| {
                serde_json::json!({"json": {
                    "gameId": id,
                    "gameCreation": 1_700_000_000_000_i64 + id,
                    "gameMode": "CLASSIC",
                    "queueId": 420,
                    "participants": [{"participantId": 1, "puuid": "p", "teamId": 100, "win": id % 2 == 0,
                                      "riotIdGameName": "名字", "riotIdTagline": "1"}],
                }})
            })
            .collect();
        let body = serde_json::to_vec(&serde_json::json!({ "games": games })).unwrap();
        let page = sgp::kept_page(&body).unwrap();
        let more = page.entries.len() as u32 >= count;
        Ok((page, more))
    }
}

/// A fetch of pages from `server`, as `kept_fetch` makes them.
fn fetch_from(
    server: &RefCell<Server>,
) -> impl FnMut(u32, u32) -> std::future::Ready<Result<(sgp::Page, bool), CoreError>> + '_ {
    move |begin, count| std::future::ready(server.borrow_mut().page(begin, count))
}

fn keeping(store: &Arc<HistoryStore>, puuid: &str, kind: StoredKind) -> Keeping {
    Keeping {
        store: store.clone(),
        checks: Arc::default(),
        viewer: ME.into(),
        platform: "GZ100".into(),
        puuid: puuid.into(),
        kind,
        cap: 256 * 1024 * 1024,
        shown: Arc::new(HashSet::new()),
    }
}

fn ids(read: &KeptRead) -> Vec<i64> {
    read.page
        .entries
        .iter()
        .map(|entry| entry.as_ref().map_or(0, |game| game.game_id))
        .collect()
}

fn run(top: i64, n: i64) -> Vec<i64> {
    (0..n).map(|i| top - i).collect()
}

/// What the History page does: the newest fifty, then on from where each page ended.
async fn read_all(keeping: &Keeping, server: &RefCell<Server>) -> Vec<i64> {
    let mut fetch = fetch_from(server);
    let mut games = Vec::new();
    let mut begin = 0;
    loop {
        let read = match kept_page(keeping, begin, HISTORY_PAGE, Reach::Server, &mut fetch).await {
            Some(read) => read.unwrap(),
            None => {
                // Not kept: read from the server and kept as it comes, as `match_history` does.
                let (mut page, more) = server.borrow_mut().page(begin, HISTORY_PAGE).unwrap();
                if begin == 0 {
                    keeping.keep_read(0, &mut page, more).await;
                }
                KeptRead {
                    page: HistoryPage {
                        entries: page.entries.into_iter().map(|g| g.map(Arc::new)).collect(),
                        more,
                        source: HistorySource::Server,
                    },
                    checked_at: None,
                    unconfirmed: false,
                    partial: false,
                }
            }
        };
        begin += read.page.entries.len() as u32;
        games.extend(ids(&read));
        if !read.page.more {
            return games;
        }
    }
}

#[tokio::test]
async fn a_history_read_once_is_read_from_the_file_and_only_its_newest_ten_are_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(HistoryStore::open(dir.path()));
    let me = keeping(&store, ME, StoredKind::Me);
    let server = Server::with(130);
    assert_eq!(read_all(&me, &server).await, run(130, 130));
    assert_eq!(
        server.borrow().asked,
        [(0, 50), (50, 50), (100, 50)],
        "the first time, every page"
    );

    // Again: every finished game from the file, the newest confirmed only once due.
    server.borrow_mut().asked.clear();
    assert_eq!(read_all(&me, &server).await, run(130, 130));
    assert!(
        server.borrow().asked.is_empty(),
        "nothing asked: {:?}",
        server.borrow().asked
    );

    // Two games played and the player's top due: one request of ten, the two on top.
    server.borrow_mut().play(2);
    store.expire(ME, "GZ100", [ME]);
    assert_eq!(read_all(&me, &server).await, run(132, 132));
    assert_eq!(server.borrow().asked, [(0, CHECK_PLACES)]);
    let list = store.state(history_store::Key {
        viewer: ME,
        platform: "GZ100",
        puuid: ME,
    });
    assert_eq!(
        list.map(|list| (list.listed, list.complete)),
        Some((132, true))
    );
}

#[tokio::test]
async fn more_new_games_than_ten_are_read_down_until_they_reach_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(HistoryStore::open(dir.path()));
    let me = keeping(&store, ME, StoredKind::Me);
    let server = Server::with(60);
    read_all(&me, &server).await;
    server.borrow_mut().play(14);
    store.expire(ME, "GZ100", [ME]);
    server.borrow_mut().asked.clear();
    let mut fetch = fetch_from(&server);
    let read = kept_page(&me, 0, 50, Reach::Server, &mut fetch)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ids(&read), run(74, 50));
    assert_eq!(server.borrow().asked, [(0, 10), (10, 50)]);
    assert!(!read.unconfirmed);

    // So many that a hundred places do not reach back: the list starts again from the top.
    server.borrow_mut().play(120);
    store.expire(ME, "GZ100", [ME]);
    server.borrow_mut().asked.clear();
    let read = kept_page(&me, 0, 50, Reach::Server, &mut fetch)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ids(&read), run(194, 50));
    assert_eq!(server.borrow().asked, [(0, 10), (10, 50), (60, 40)]);
    let list = store
        .state(history_store::Key {
            viewer: ME,
            platform: "GZ100",
            puuid: ME,
        })
        .unwrap();
    assert_eq!((list.listed, list.complete), (100, false));
}

#[tokio::test]
async fn a_busy_server_leaves_the_list_kept_shown_as_of_its_last_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(HistoryStore::open(dir.path()));
    let viewed = keeping(&store, "friend", StoredKind::Viewed);
    let server = Server::with(30);
    read_all(&viewed, &server).await;
    let confirmed = store
        .state(history_store::Key {
            viewer: ME,
            platform: "GZ100",
            puuid: "friend",
        })
        .unwrap()
        .checked_at;
    server.borrow_mut().busy = true;
    store.expire(ME, "GZ100", ["friend"]);
    let mut fetch = fetch_from(&server);
    let read = kept_page(&viewed, 0, 50, Reach::Server, &mut fetch)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ids(&read), run(30, 30), "the games kept, all of them");
    assert!(read.unconfirmed);
    assert_eq!(read.checked_at, confirmed, "截至 the last confirmation");
    assert!(!read.page.more);

    // The window's first sight of the player: the file alone, nothing asked.
    server.borrow_mut().asked.clear();
    let read = kept_page(&viewed, 0, 50, Reach::Stored, &mut fetch)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ids(&read), run(30, 30));
    assert!(read.unconfirmed && server.borrow().asked.is_empty());
}

#[tokio::test]
async fn with_no_client_the_list_kept_is_shown_and_says_where_it_ends() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(HistoryStore::open(dir.path()));
    let met = keeping(&store, "teammate", StoredKind::Met);
    let server = Server::with(300);
    // A record read the newest hundred.
    let mut fetch = fetch_from(&server);
    let kinds = analysis::QueueKinds::new();
    assert!(
        kept_record(&met, &kinds, None, Reach::Server, &mut fetch)
            .await
            .is_none(),
        "not kept yet"
    );
    for begin in [0, 50] {
        let (mut page, more) = server.borrow_mut().page(begin, 50).unwrap();
        met.keep_read(begin, &mut page, more).await;
    }
    let mut offline =
        |_: u32, _: u32| std::future::ready(Err::<(sgp::Page, bool), _>(CoreError::NotConnected));
    let first = kept_page(&met, 0, 50, Reach::Offline, &mut offline)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ids(&first), run(300, 50));
    assert!(first.unconfirmed && first.page.more && !first.partial);
    let second = kept_page(&met, 50, 50, Reach::Offline, &mut offline)
        .await
        .unwrap()
        .unwrap();
    assert!(!second.page.more && second.partial, "本机只存了最近 100 场");
    let past = kept_page(&met, 100, 50, Reach::Offline, &mut offline)
        .await
        .unwrap()
        .unwrap();
    assert!(past.page.entries.is_empty() && past.partial && !past.page.more);
    // Its record with no client: the form's window from the file, as of the last confirmation.
    let (games, complete, as_of) = kept_record(&met, &kinds, None, Reach::Offline, &mut offline)
        .await
        .unwrap()
        .unwrap();
    assert!(!complete && as_of.is_some());
    assert!(!games.is_empty() && games.len() <= 100);
}

#[tokio::test]
async fn a_record_of_a_kept_player_confirms_ten_and_reads_the_rest_from_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(HistoryStore::open(dir.path()));
    let met = keeping(&store, "teammate", StoredKind::Met);
    let server = Server::with(80);
    let kinds = analysis::QueueKinds::new();
    let (mut page, more) = server.borrow_mut().page(0, 50).unwrap();
    met.keep_read(0, &mut page, more).await;
    server.borrow_mut().play(1);
    store.expire(ME, "GZ100", ["teammate"]);
    server.borrow_mut().asked.clear();
    let mut fetch = fetch_from(&server);
    // Read for an ARAM, a form the Rift games never fill: every place there is, a hundred at most.
    let aram = analysis::Focus::of("ARAM");
    let (games, complete, as_of) =
        kept_record(&met, &kinds, aram.as_ref(), Reach::Server, &mut fetch)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(
        games.first().map(|game| game.game_id),
        Some(81),
        "the new game on top"
    );
    // The ten newest, then the places past the fifty-one kept.
    assert_eq!(server.borrow().asked, [(0, 10), (51, 49)]);
    assert!(
        (games.len(), complete, as_of) == (81, true, None),
        "{} {complete}",
        games.len()
    );
}

/// A service whose history cache already holds the account's own games and a teammate's, as the
/// last run left it, and no client.
async fn offline_service(dir: &std::path::Path) -> Service {
    let service = Service::new(dir.join("settings.json"), tokio::runtime::Handle::current());
    service.set_history_store(dir.join("history"));
    let store = service.history_store().expect("on by default");
    store.remember_viewer(ME, "GZ100");
    let server = Server::with(120);
    for (puuid, kind) in [(ME, StoredKind::Me), ("friend", StoredKind::Met)] {
        let keeping = keeping(&store, puuid, kind);
        let (mut page, more) = server.borrow_mut().page(0, 50).unwrap();
        keeping.keep_read(0, &mut page, more).await;
        keeping
            .put_profile(
                Summoner {
                    puuid: puuid.into(),
                    game_name: format!("{puuid}名"),
                    tag_line: "10003".into(),
                    summoner_level: 312,
                    ..Summoner::default()
                },
                None,
            )
            .await;
    }
    let documents =
        serde_json::json!({"queues": [{"id": 420, "gameMode": "CLASSIC", "name": "单双排"}]});
    store.put_catalog("16.24", &serde_json::to_vec(&documents).unwrap(), 1);
    service
}

#[tokio::test]
async fn with_no_client_the_service_shows_what_the_cache_keeps_as_of_when_it_was_confirmed() {
    let dir = tempfile::tempdir().unwrap();
    let service = offline_service(dir.path()).await;
    let page = service.match_history(ME, 0, 50).await.unwrap();
    assert_eq!(page.games.len(), 50);
    assert!(page.unconfirmed && page.checked_at.is_some());
    assert!(!page.has_more && page.partial, "只存了最近 50 场");
    let summary = service.player_summary(ME).await.unwrap();
    assert_eq!(summary.as_of, page.checked_at);
    assert_eq!(
        summary.name.map(|name| name.game_name),
        Some(format!("{ME}名"))
    );
    assert!(service.player_standing(ME).await.is_ok());
    let detail = service.match_detail(120).await.unwrap();
    assert_eq!(detail.game_id, 120);
    assert!(matches!(
        service.match_detail(9_999).await,
        Err(CoreError::NotConnected)
    ));
    // Named from the catalog kept with it.
    assert!(
        service
            .game_data()
            .is_some_and(|data| data.queues.iter().any(|queue| queue.id == 420))
    );
    let overview = service.offline_overview().await.unwrap();
    assert_eq!(
        (overview.viewer.as_str(), overview.platform_id.as_str()),
        (ME, "GZ100")
    );
    assert_eq!(overview.players.len(), 2);
    assert!(
        overview
            .players
            .iter()
            .all(|player| player.platform_id.is_none())
    );
    let found = service.find_stored_player("friend名#10003").await.unwrap();
    assert_eq!(
        (found.puuid.as_str(), found.kind),
        ("friend", StoredKind::Met)
    );
    assert!(matches!(
        service.find_stored_player("nobody#1").await,
        Err(CoreError::PlayerNotFound(_))
    ));
    // A player not kept is not there to show.
    assert!(matches!(
        service.match_history("stranger", 0, 50).await,
        Err(CoreError::NotConnected)
    ));
}

#[tokio::test]
async fn the_switch_off_removes_the_file_and_nothing_is_shown_or_kept_after() {
    let dir = tempfile::tempdir().unwrap();
    let service = offline_service(dir.path()).await;
    let report = service.history_store_report();
    assert!(report.enabled && report.bytes > 0 && report.me.games == 50 && report.met.players == 1);
    assert_eq!(report.cap_bytes, 256 * 1024 * 1024);
    let mut settings = service.settings();
    settings.history.store.enabled = false;
    service.set_settings(settings.clone()).unwrap();
    assert!(
        !dir.path()
            .join("history")
            .join(history_store::FILE)
            .exists()
    );
    assert!(service.history_store().is_none());
    assert!(matches!(
        service.match_history(ME, 0, 50).await,
        Err(CoreError::NotConnected)
    ));
    let report = service.history_store_report();
    assert!(!report.enabled && report.bytes == 0);
    // On again: an empty file, kept from the next read.
    settings.history.store.enabled = true;
    service.set_settings(settings).unwrap();
    assert!(
        dir.path()
            .join("history")
            .join(history_store::FILE)
            .exists()
    );
    assert_eq!(service.history_store_report().me.games, 0);
}

#[tokio::test]
async fn clearing_the_cache_and_a_lower_cap_report_what_went() {
    let dir = tempfile::tempdir().unwrap();
    let service = offline_service(dir.path()).await;
    let mut settings = service.settings();
    settings.history.store.cap_mb = 128;
    service.set_settings(settings).unwrap();
    assert_eq!(
        service.trim_history_store(),
        HistoryTrim::default(),
        "well within 128 MB"
    );
    service.clear_history_store();
    let report = service.history_store_report();
    assert!(report.enabled && report.me.games == 0 && report.met.players == 0);
    assert!(
        service.offline_overview().await.is_none(),
        "nobody's history is kept"
    );
}

/// The History page and its strip read a player at once: one of them confirms the top.
#[tokio::test]
async fn two_reads_of_a_due_top_at_once_ask_the_server_once() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(HistoryStore::open(dir.path()));
    let me = keeping(&store, ME, StoredKind::Me);
    let server = Server::with(30);
    read_all(&me, &server).await;
    server.borrow_mut().play(1);
    store.expire(ME, "GZ100", [ME]);
    server.borrow_mut().asked.clear();
    let (mut first, mut second) = (fetch_from(&server), fetch_from(&server));
    let (a, b) = tokio::join!(
        kept_page(&me, 0, 50, Reach::Server, &mut first),
        kept_page(&me, 0, 50, Reach::Server, &mut second),
    );
    assert_eq!(server.borrow().asked, [(0, CHECK_PLACES)]);
    for read in [a, b] {
        let read = read.unwrap().unwrap();
        assert_eq!((ids(&read)[0], read.unconfirmed), (31, false));
    }
}

#[test]
fn a_player_kept_with_a_profile_and_no_games_is_not_offered_offline() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    store.put_profile(
        history_store::Key {
            viewer: ME,
            platform: "GZ100",
            puuid: "private",
        },
        StoredKind::Met,
        &Summoner {
            game_name: "私密".into(),
            tag_line: "1".into(),
            ..Summoner::default()
        },
        None,
        1,
    );
    assert!(store.players(ME, 5).is_empty());
    assert_eq!(store.find(ME, "私密#1"), None);
}

#[tokio::test]
async fn with_the_disk_full_a_player_is_read_as_before_and_what_is_kept_still_shows_offline() {
    let dir = tempfile::tempdir().unwrap();
    let service = offline_service(dir.path()).await;
    let store = service.history_store().unwrap();
    let kept = || {
        service
            .keeping(ME, "GZ100", "friend", StoredKind::Met, HashSet::new())
            .is_some()
    };
    assert!(kept());
    store.fail_with(rusqlite::ffi::SQLITE_FULL);
    assert_eq!(store.problem(), Some(HistoryStoreProblem::Full));
    // Nothing the server sends could be kept: a kept list's top would stay where it stood all run.
    assert!(!kept(), "read from the server, as for a player not kept");
    // With no client, what is kept still shows.
    let page = service.match_history(ME, 0, 50).await.unwrap();
    assert_eq!(page.games.len(), 50);
    assert!(service.offline_overview().await.is_some());
}

#[tokio::test]
async fn clearing_a_cache_stopped_for_the_run_removes_what_it_kept_and_starts_it_again() {
    let dir = tempfile::tempdir().unwrap();
    let service = offline_service(dir.path()).await;
    let store = service.history_store().unwrap();
    store.fail_with(rusqlite::ffi::SQLITE_CORRUPT);
    assert!(!store.is_open());
    assert_eq!(
        service.history_store_report().problem,
        Some(HistoryStoreProblem::Damaged)
    );
    service.clear_history_store();
    assert!(store.is_open(), "made again");
    let report = service.history_store_report();
    assert_eq!(report.problem, None);
    assert!(report.me.games == 0 && report.met.players == 0);
    assert_eq!(
        store.state(history_store::Key {
            viewer: ME,
            platform: "GZ100",
            puuid: ME,
        }),
        None,
        "nothing kept"
    );
}
