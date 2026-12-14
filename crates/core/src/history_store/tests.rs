use std::collections::HashSet;

use super::*;
use crate::test_support::fixture;

const ME: &str = "me-puuid";
const GZ: &str = "GZ100";

fn key<'a>(viewer: &'a str, platform: &'a str, puuid: &'a str) -> Key<'a> {
    Key {
        viewer,
        platform,
        puuid,
    }
}

/// A game of the server's as a page of it carries it, its ten players' rows padded with figures
/// that do not deflate away, so a game takes some kilobytes as a real one does.
fn game_json(id: i64, owner: &str) -> serde_json::Value {
    let mut seed = id as u64 * 2_654_435_761 + 1;
    let mut noise = || {
        let mut noise = String::with_capacity(1600);
        while noise.len() < 1600 {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            noise.push_str(&format!("{:x}", seed >> 33));
        }
        noise
    };
    let participants: Vec<serde_json::Value> = (0..10)
        .map(|seat| {
            serde_json::json!({
                // Kept, as every figure winer does not trim is.
                "itemsPurchasedLog": noise(),
                "participantId": seat + 1,
                "puuid": if seat == 0 { owner.to_owned() } else { format!("other-{id}-{seat}") },
                "riotIdGameName": format!("玩家{seat}"),
                "riotIdTagline": "10003",
                "teamId": if seat < 5 { 100 } else { 200 },
                "championId": 86 + seat,
                "kills": seat,
                "win": seat < 5,
                "allInPings": 4,
                "PlayerScore0": 1,
                "missions": {"playerScore0": 7},
                "challenges": {"immobilizeAndKillWithAlly": 3.0, "kda": 2.5},
            })
        })
        .collect();
    serde_json::json!({
        "gameId": id,
        "gameCreation": 1_700_000_000_000_i64 + id * 1000,
        "gameDuration": 1200,
        "gameMode": "ARAM",
        "queueId": 450,
        "participants": participants,
        "teams": [{"teamId": 100, "win": true}, {"teamId": 200, "win": false}],
    })
}

/// A page of the server's with these games, newest first; `0` is a place the server listed
/// without a game. Its entries and places, as a page read to be kept gives them.
fn server_page(ids: &[i64], owner: &str) -> (Vec<Option<Game>>, Vec<Option<Place>>) {
    let games: Vec<serde_json::Value> = ids
        .iter()
        .map(|&id| {
            let json = if id == 0 {
                serde_json::json!({"gameId": 0, "participants": []})
            } else {
                game_json(id, owner)
            };
            serde_json::json!({"metadata": {}, "json": json})
        })
        .collect();
    let body = serde_json::to_vec(&serde_json::json!({ "games": games })).unwrap();
    let page = sgp::kept_page(&body).unwrap();
    let kept = places(&page.entries, &page.kept).expect("every game kept");
    (page.entries, kept)
}

fn ids(kept: &Kept) -> Vec<i64> {
    kept.entries
        .iter()
        .map(|entry| entry.as_ref().map_or(0, |game| game.game_id))
        .collect()
}

/// Newest first: `top` down to `top - n + 1`.
fn run(top: i64, n: i64) -> Vec<i64> {
    (0..n).map(|i| top - i).collect()
}

fn count(store: &HistoryStore, sql: &str) -> i64 {
    store.read(-1, |db| Ok(db.query_row(sql, [], |row| row.get(0))?))
}

/// No game without a list holding it, and no list place without its game.
fn assert_no_orphans(store: &HistoryStore) {
    assert_eq!(
        count(
            store,
            "SELECT count(*) FROM games g WHERE NOT EXISTS (SELECT 1 FROM entries e
               WHERE e.viewer = g.viewer AND e.platform = g.platform AND e.game_id = g.game_id)"
        ),
        0,
        "a game no list holds"
    );
    assert_eq!(
        count(
            store,
            "SELECT count(*) FROM entries e WHERE e.game_id != 0 AND NOT EXISTS (SELECT 1 FROM games g
               WHERE e.viewer = g.viewer AND e.platform = g.platform AND e.game_id = g.game_id)"
        ),
        0,
        "a place whose game is gone"
    );
    assert_eq!(
        count(
            store,
            "SELECT count(*) FROM entries e WHERE NOT EXISTS (SELECT 1 FROM players p
               WHERE e.viewer = p.viewer AND e.platform = p.platform AND e.puuid = p.puuid)"
        ),
        0,
        "a place of a player gone"
    );
}

#[test]
fn a_new_file_is_made_at_the_current_schema_and_marks_how_the_run_ended() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path().join("history"));
    assert!(store.is_open());
    assert_eq!(store.problem(), None);
    assert_eq!(count(&store, "PRAGMA user_version"), SCHEMA);
    assert_eq!(count(&store, "PRAGMA auto_vacuum"), 2, "incremental");
    for table in ["meta", "games", "players", "entries", "catalog"] {
        assert_eq!(
            count(
                &store,
                &format!(
                    "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = '{table}'"
                )
            ),
            1,
            "{table}"
        );
    }
    let mode: String = store.read(String::new(), |db| {
        Ok(db.query_row("PRAGMA journal_mode", [], |row| row.get(0))?)
    });
    assert_eq!(mode, "wal");
    assert!(store.check(), "a new file needs no check");
    store.close();
    assert!(!store.is_open());

    // Closed cleanly: the next start does not check it.
    let again = HistoryStore::open(dir.path().join("history"));
    assert!(!lock(&again.state).unclean);
    drop(again);
    // Not closed: the next start does.
    let third = HistoryStore::open(dir.path().join("history"));
    assert!(lock(&third.state).unclean);
    assert!(third.check(), "a sound file passes");
    assert_eq!(third.problem(), None);
}

#[test]
fn a_newer_winers_file_is_set_aside_and_a_new_one_made() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("history");
    {
        let store = HistoryStore::open(&folder);
        let (_, page) = server_page(&[3, 2, 1], ME);
        store.put_top(key(ME, GZ, ME), StoredKind::Me, &page, false, 1);
        store.read((), |db| Ok(db.execute_batch("PRAGMA user_version = 9")?));
        store.close();
    }
    let store = HistoryStore::open(&folder);
    assert_eq!(store.problem(), Some(HistoryStoreProblem::Newer));
    assert!(folder.join(NEWER).exists());
    assert_eq!(count(&store, "PRAGMA user_version"), SCHEMA);
    assert_eq!(store.state(key(ME, GZ, ME)), None, "the new file is empty");
}

#[test]
fn a_file_found_damaged_is_renamed_and_made_again_and_the_rename_goes_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("history");
    let (page, size) = {
        let store = HistoryStore::open(&folder);
        for player in 0..20 {
            let puuid = format!("p{player}");
            let (_, page) = server_page(&run(1000 + player * 10, 10), &puuid);
            store.put_top(key(ME, GZ, &puuid), StoredKind::Met, &page, true, 1);
        }
        store.read((), |db| {
            Ok(db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?)
        });
        // Not closed: the run did not end cleanly. The page of an index nothing reads at a start.
        (
            count(
                &store,
                "SELECT rootpage FROM sqlite_master WHERE name = 'players_evict'",
            ),
            count(&store, "PRAGMA page_size"),
        )
    };
    let path = folder.join(FILE);
    let mut bytes = std::fs::read(&path).unwrap();
    let at = ((page - 1) * size) as usize;
    for byte in &mut bytes[at..at + size as usize] {
        *byte = 0x5a;
    }
    std::fs::write(&path, &bytes).unwrap();

    let store = HistoryStore::open(&folder);
    assert!(!store.check(), "the damage is found");
    assert_eq!(store.problem(), Some(HistoryStoreProblem::Rebuilt));
    assert!(folder.join(CORRUPT).exists());
    assert!(store.is_open());
    assert_eq!(store.state(key(ME, GZ, "p0")), None, "made again, empty");
    let (_, page) = server_page(&[5, 4], ME);
    assert_eq!(
        store.put_top(key(ME, GZ, ME), StoredKind::Me, &page, false, 2),
        Some(Merge::Started),
        "and kept again"
    );
    store.close();
    let next = HistoryStore::open(&folder);
    assert!(!folder.join(CORRUPT).exists(), "removed at the next start");
    assert_eq!(next.problem(), None, "said once");

    // Not a database at all: made again at once.
    drop(next);
    std::fs::write(&path, b"this is not a database, not even close to one").unwrap();
    let _ = std::fs::remove_file(folder.join(format!("{FILE}-wal")));
    let store = HistoryStore::open(&folder);
    assert!(store.is_open());
    assert_eq!(store.problem(), Some(HistoryStoreProblem::Rebuilt));
}

#[test]
fn a_page_kept_reads_back_as_the_server_sent_it_through_the_same_parsing() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    let body = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/live/responses/sgp-match-history-summary.json"),
    )
    .unwrap();
    let page = sgp::kept_page(&body).unwrap();
    let whole =
        fixture::<sgp::History>("live/responses/sgp-match-history-summary.json").into_page();
    let places = places(&page.entries, &page.kept).unwrap();
    let player = key(ME, GZ, "PUUID-0010");
    assert_eq!(
        store.put_top(player, StoredKind::Viewed, &places, false, 1_000),
        Some(Merge::Started)
    );
    let kept = store.list(player, 0, 50).unwrap();
    assert_eq!(
        kept.entries, whole.entries,
        "the same games as read from the server"
    );
    assert_eq!(
        (kept.listed, kept.complete, kept.checked_at),
        (1, true, Some(1_000))
    );
    let id = whole.entries[0].as_ref().unwrap().game_id;
    assert_eq!(store.game(ME, GZ, id).as_ref(), whole.entries[0].as_ref());
    // Kept deflated: a few kilobytes, not the 131 KB the server sent.
    let bytes = count(&store, "SELECT bytes FROM games");
    assert!(bytes > 0 && bytes < 16 * 1024, "{bytes}");
    assert_eq!(
        count(&store, "SELECT trim FROM games"),
        sgp::TRIM_VERSION,
        "the trimming rule it was kept under"
    );
}

#[test]
fn new_games_go_on_top_and_every_place_kept_stays() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    let me = key(ME, GZ, ME);
    let (_, first) = server_page(&run(100, 50), ME);
    assert_eq!(
        store.put_top(me, StoredKind::Me, &first, true, 1),
        Some(Merge::Started)
    );
    let (_, older) = server_page(&run(50, 30), ME);
    assert!(store.put_older(me, StoredKind::Me, 50, &older, false, 2));
    let kept = store.list(me, 0, 100).unwrap();
    assert_eq!((kept.listed, kept.complete), (80, true));
    assert_eq!(ids(&kept), run(100, 80));

    // Two games played: the newest ten, two of them new.
    let (_, newest) = server_page(&run(102, 10), ME);
    assert_eq!(
        store.put_top(me, StoredKind::Me, &newest, true, 3),
        Some(Merge::Added(2))
    );
    let kept = store.list(me, 0, 100).unwrap();
    assert_eq!(
        (kept.listed, kept.complete, kept.checked_at),
        (82, true, Some(3))
    );
    assert_eq!(ids(&kept), run(102, 82));
    // Paging on from where the window's list ended reads the same games, moved down by two.
    assert_eq!(ids(&store.list(me, 50, 50).unwrap()), run(52, 32));
    // Nothing new: the same.
    assert_eq!(
        store.put_top(me, StoredKind::Me, &newest, true, 4),
        Some(Merge::Same)
    );
    assert_eq!(store.state(me).unwrap().checked_at, Some(4));
    // More than ten new: the ten newest do not reach back.
    let (_, far) = server_page(&run(120, 10), ME);
    assert_eq!(
        store.put_top(me, StoredKind::Me, &far, true, 5),
        Some(Merge::NoOverlap)
    );
    assert_eq!(
        store.state(me).unwrap().checked_at,
        Some(4),
        "not confirmed"
    );
    let (_, deeper) = server_page(&run(120, 30), ME);
    assert_eq!(
        store.put_top(me, StoredKind::Me, &deeper, true, 6),
        Some(Merge::Added(18))
    );
    assert_eq!(store.list(me, 0, 200).unwrap().listed, 100);
    // An empty answer says nothing.
    assert_eq!(
        store.put_top(me, StoredKind::Me, &[], false, 7),
        Some(Merge::NoOverlap)
    );
    assert_eq!(store.list(me, 0, 200).unwrap().listed, 100);
    // A list replaced from the top, when even a hundred places do not reach back into it.
    let (_, other) = server_page(&run(900, 10), ME);
    store.replace(me, StoredKind::Me, &other, true, 8);
    let kept = store.list(me, 0, 200).unwrap();
    assert_eq!(
        (ids(&kept), kept.complete, kept.checked_at),
        (run(900, 10), false, Some(8))
    );
    assert_no_orphans(&store);
}

#[test]
fn a_place_without_a_game_counts_toward_the_list_and_reads_as_empty() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    let me = key(ME, GZ, ME);
    let (_, page) = server_page(&[9, 0, 7, 6], ME);
    store.put_top(me, StoredKind::Me, &page, true, 1);
    let kept = store.list(me, 0, 10).unwrap();
    assert_eq!((ids(&kept), kept.listed), (vec![9, 0, 7, 6], 4));
    // The next page begins where the list ends, the empty place counted.
    let (_, older) = server_page(&[5, 4], ME);
    assert!(
        !store.put_older(me, StoredKind::Me, 3, &older, true, 2),
        "not where it ends"
    );
    assert!(store.put_older(me, StoredKind::Me, 4, &older, false, 2));
    assert_eq!(ids(&store.list(me, 0, 10).unwrap()), vec![9, 0, 7, 6, 5, 4]);
    // A page that moved down by a game played since repeats the list's last one: kept once.
    let other = key(ME, GZ, "other");
    let (_, first) = server_page(&[30, 29, 28], "other");
    store.put_top(other, StoredKind::Viewed, &first, true, 1);
    let (_, moved) = server_page(&[28, 27, 26], "other");
    assert!(store.put_older(other, StoredKind::Viewed, 3, &moved, true, 2));
    assert_eq!(
        ids(&store.list(other, 0, 10).unwrap()),
        vec![30, 29, 28, 27, 26]
    );
}

#[test]
fn a_top_is_confirmed_again_after_its_time_or_once_its_player_finished_a_game() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    let me = key(ME, GZ, ME);
    assert!(store.needs_check(me, 0), "nothing kept");
    let (_, page) = server_page(&run(10, 10), ME);
    store.put_top(me, StoredKind::Me, &page, true, 1_000);
    assert!(!store.needs_check(me, 1_000 + CHECK_EVERY_MS - 1));
    assert!(store.needs_check(me, 1_000 + CHECK_EVERY_MS));
    // A game ended (`expire_newest`): due at once, the last confirmation's time kept for 截至.
    store.expire(ME, "gz100", [ME]);
    assert!(store.needs_check(me, 1_001));
    assert_eq!(store.list(me, 0, 1).unwrap().checked_at, Some(1_000));
    store.put_top(me, StoredKind::Me, &page, true, 2_000);
    assert!(!store.needs_check(me, 2_001), "confirmed again");
}

#[test]
fn with_no_client_the_last_account_and_the_players_it_kept_are_there_with_their_time() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("history");
    {
        let store = HistoryStore::open(&folder);
        assert_eq!(store.last_viewer(), None);
        store.remember_viewer(ME, "gz100");
        let me = key(ME, GZ, ME);
        let (_, page) = server_page(&run(40, 20), ME);
        store.put_top(me, StoredKind::Me, &page, false, 5_000);
        let summoner = Summoner {
            puuid: ME.into(),
            game_name: "暗夜里的光".into(),
            tag_line: "10003".into(),
            summoner_level: 312,
            profile_icon_id: 29,
            privacy: "PUBLIC".into(),
            ..Summoner::default()
        };
        let ranked: RankedStats = serde_json::from_value(serde_json::json!({"queueMap": {
            "RANKED_SOLO_5x5": {"tier": "DIAMOND", "division": "II", "leaguePoints": 56, "wins": 10, "losses": 8}
        }}))
        .unwrap();
        store.put_profile(me, StoredKind::Me, &summoner, Some(&ranked), 5_000);
        let friend = key(ME, GZ, "friend");
        let (_, page) = server_page(&run(70, 5), "friend");
        store.put_top(friend, StoredKind::Met, &page, true, 6_000);
        store.put_profile(
            friend,
            StoredKind::Met,
            &Summoner {
                puuid: "friend".into(),
                game_name: "星河守望者".into(),
                tag_line: "52117".into(),
                privacy: "PRIVATE".into(),
                ..Summoner::default()
            },
            None,
            6_000,
        );
        store.close();
    }
    let store = HistoryStore::open(&folder);
    assert_eq!(store.last_viewer(), Some((ME.to_owned(), GZ.to_owned())));
    let me = key(ME, GZ, ME);
    let kept = store.list(me, 0, 50).unwrap();
    assert_eq!(
        (kept.listed, kept.complete, kept.checked_at),
        (20, true, Some(5_000))
    );
    let profile = store.profile(me).unwrap();
    assert_eq!(
        (
            profile.summoner.game_name.as_str(),
            profile.summoner.summoner_level
        ),
        ("暗夜里的光", 312)
    );
    assert_eq!(
        profile.ranked.unwrap().queue_map["RANKED_SOLO_5x5"].league_points,
        56
    );
    let listed = store.players(ME, 5);
    assert_eq!(
        listed
            .iter()
            .map(|(platform, player)| (
                platform.as_str(),
                player.puuid.as_str(),
                player.kind,
                player.games,
                player.complete
            ))
            .collect::<Vec<_>>(),
        [
            (GZ, "friend", StoredKind::Met, 5, false),
            (GZ, ME, StoredKind::Me, 20, true)
        ],
        "the most recently shown first"
    );
    let (platform, found) = store.find(ME, "  星河守望者 # 52117 ").unwrap();
    assert_eq!((platform.as_str(), found.puuid.as_str()), (GZ, "friend"));
    assert!(
        store
            .profile(key(ME, GZ, "friend"))
            .unwrap()
            .summoner
            .privacy
            == "PRIVATE"
    );
    assert_eq!(
        store.find(ME, "星河守望者#99999"),
        None,
        "only the exact Riot ID"
    );
    // Shown again as one looked at: it rises, and never falls back.
    store.touch(key(ME, GZ, "friend"), StoredKind::Viewed, 7_000);
    store.touch(key(ME, GZ, "friend"), StoredKind::Met, 8_000);
    assert_eq!(
        store.state(key(ME, GZ, "friend")).unwrap().kind,
        StoredKind::Viewed
    );
}

#[test]
fn another_account_sees_nothing_kept_for_one() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    let (_, page) = server_page(&run(10, 10), "p");
    store.put_top(key("a", GZ, "p"), StoredKind::Viewed, &page, true, 1);
    store.put_profile(
        key("a", GZ, "p"),
        StoredKind::Viewed,
        &Summoner {
            game_name: "名字".into(),
            tag_line: "1".into(),
            ..Summoner::default()
        },
        None,
        1,
    );
    assert!(store.list(key("a", GZ, "p"), 0, 10).is_some());
    assert_eq!(store.list(key("b", GZ, "p"), 0, 10), None);
    assert_eq!(store.state(key("b", GZ, "p")), None);
    assert!(store.game("a", GZ, 10).is_some());
    assert_eq!(store.game("b", GZ, 10), None);
    assert!(store.players("b", 5).is_empty());
    assert_eq!(store.find("b", "名字#1"), None);
    // The same game read by the other account is kept again for it, and goes on its own.
    store.put_top(key("b", GZ, "p"), StoredKind::Viewed, &page, true, 2);
    assert_eq!(
        count(&store, "SELECT count(*) FROM games WHERE game_id = 10"),
        2
    );
}

#[test]
fn a_player_on_another_shard_is_kept_apart_by_shard_and_so_are_its_games() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    let (_, here) = server_page(&[7, 6, 5], "p");
    let (entries, there) = server_page(&[7, 3], "p");
    store.put_top(key(ME, GZ, "p"), StoredKind::Viewed, &here, true, 1);
    store.put_top(key(ME, "HN1", "p"), StoredKind::Viewed, &there, false, 1);
    assert_eq!(
        ids(&store.list(key(ME, GZ, "p"), 0, 9).unwrap()),
        vec![7, 6, 5]
    );
    assert_eq!(
        ids(&store.list(key(ME, "HN1", "p"), 0, 9).unwrap()),
        vec![7, 3]
    );
    // Game 7 on HN1 is HN1's own game, whatever GZ100 calls 7.
    assert_eq!(store.game(ME, "HN1", 7), entries[0]);
    assert_eq!(store.game(ME, "HN1", 6), None);
    assert_eq!(count(&store, "SELECT count(*) FROM games"), 5);
}

/// Every player kept, the order they are to go past the cap: met (oldest shown first), then
/// looked at, then one's own; game 105 is in both A's and C's lists.
fn crowded(store: &HistoryStore) {
    let lists: [(&str, StoredKind, i64, i64); 5] = [
        (ME, StoredKind::Me, 20, 500),
        ("a", StoredKind::Viewed, 120, 100),
        ("b", StoredKind::Viewed, 220, 200),
        ("c", StoredKind::Met, 320, 300),
        ("d", StoredKind::Met, 420, 50),
    ];
    for (puuid, kind, top, used) in lists {
        let mut games = run(top, 20);
        if puuid == "c" {
            games[19] = 105;
        }
        let (_, page) = server_page(&games, puuid);
        store.put_top(key(ME, GZ, puuid), kind, &page, false, used);
    }
}

fn kept_players(store: &HistoryStore) -> Vec<String> {
    let mut players: Vec<String> = store.read(Vec::new(), |db| {
        let mut statement = db.prepare("SELECT puuid FROM players ORDER BY puuid")?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    });
    players.sort();
    players
}

#[test]
fn usage_counts_every_byte_once_in_the_highest_kind_holding_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    crowded(&store);
    let report = store.report(256 * 1024 * 1024);
    assert_eq!(report.bytes, store.used());
    assert_eq!(report.cap_bytes, 256 * 1024 * 1024);
    let shares = report.me.bytes + report.viewed.bytes + report.met.bytes;
    assert!(report.bytes - shares < 4, "{} of {}", shares, report.bytes);
    assert_eq!(
        (report.me.players, report.me.games, report.me.complete),
        (1, 20, true)
    );
    assert_eq!((report.viewed.players, report.viewed.games), (2, 40));
    assert_eq!((report.met.players, report.met.games), (2, 40));
    // 105 is counted with A's, looked at, not with C's: C keeps 19 games of its own to D's 20.
    assert!(report.met.bytes < report.viewed.bytes, "{report:?}");
    let empty = HistoryStore::closed(dir.path().join("off")).report(1);
    assert_eq!((empty.bytes, empty.enabled), (0, false));
}

#[test]
fn past_the_cap_those_met_go_first_then_those_looked_at_then_ones_own_oldest() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    crowded(&store);
    let order = ["d", "c", "a", "b"];
    let full = store.used();
    assert_eq!(
        store.trim_to(full + 1, &HashSet::new()),
        HistoryTrim::default(),
        "within"
    );

    // Down to 80%: to 72%, the two met go (D shown longest ago first).
    let trim = store.trim_to(full * 8 / 10, &HashSet::new());
    let left = kept_players(&store);
    assert!(store.used() <= full * 8 / 10 / 10 * 9, "within nine tenths");
    let gone: Vec<&str> = order
        .iter()
        .copied()
        .filter(|p| !left.contains(&p.to_string()))
        .collect();
    assert_eq!(gone, ["d", "c"], "{left:?}");
    assert_eq!((trim.players, trim.games, trim.own), (2, 39, false));
    assert!(trim.bytes > 0);
    // C's 105 is still A's.
    assert_eq!(
        ids(&store.list(key(ME, GZ, "a"), 0, 20).unwrap()),
        run(120, 20)
    );
    assert!(store.game(ME, GZ, 105).is_some());
    assert_no_orphans(&store);

    // Lower: A, shown before B, goes first.
    let now = store.used();
    store.trim_to(now * 7 / 10, &HashSet::new());
    let left = kept_players(&store);
    assert!(!left.contains(&"a".to_owned()), "{left:?}");
    assert!(
        left.contains(&ME.to_owned()),
        "one's own stays while others are left"
    );
    assert_eq!(
        store.game(ME, GZ, 105),
        None,
        "the last list holding it went"
    );
    assert_no_orphans(&store);

    // Far lower: everyone else goes, then one's own oldest games, the newest kept.
    let trim = store.trim_to(64 * 1024, &HashSet::new());
    assert!(trim.own);
    assert_eq!(kept_players(&store), [ME]);
    let own = store.list(key(ME, GZ, ME), 0, 50).unwrap();
    assert!(own.listed < 20 && !own.complete, "{own:?}");
    assert_eq!(ids(&own), run(20, own.listed as i64), "the newest stay");
    assert_no_orphans(&store);
}

#[test]
fn ones_own_oldest_games_go_only_as_far_as_the_cap_needs() {
    let dir = tempfile::tempdir().unwrap();
    let empty = HistoryStore::open(dir.path().join("empty")).used();
    let store = HistoryStore::open(dir.path().join("own"));
    let me = key(ME, GZ, ME);
    let (_, page) = server_page(&run(20, 20), ME);
    store.put_top(me, StoredKind::Me, &page, false, 500);
    let full = store.used();
    // Room for some six in ten of them; they go ten at a time.
    let cap = (empty + (full - empty) * 6 / 10) * 10 / 9;
    let trim = store.trim_to(cap, &HashSet::new());
    assert!(trim.own && trim.players == 0);
    let own = store.list(me, 0, 50).unwrap();
    assert!(
        own.listed > 0 && own.listed < 20 && !own.complete,
        "{own:?}"
    );
    assert_eq!(ids(&own), run(20, own.listed as i64), "the newest stay");
    assert_eq!(trim.games, 20 - own.listed);
    assert!(store.used() <= cap / 10 * 9);
    assert_no_orphans(&store);
}

#[test]
fn a_player_on_screen_is_not_removed_past_the_cap() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    crowded(&store);
    let shown = HashSet::from([(GZ.to_owned(), "d".to_owned())]);
    store.trim_to(store.used() * 8 / 10, &shown);
    let left = kept_players(&store);
    assert!(
        left.contains(&"d".to_owned()) && !left.contains(&"c".to_owned()),
        "{left:?}"
    );
    assert_no_orphans(&store);
}

#[test]
fn a_kept_game_that_no_longer_reads_goes_and_the_list_ends_before_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    let me = key(ME, GZ, ME);
    let (_, page) = server_page(&run(10, 10), ME);
    store.put_top(me, StoredKind::Me, &page, false, 1);
    store.read((), |db| {
        db.execute("UPDATE games SET body = x'00ff00ff' WHERE game_id = 6", [])?;
        Ok(())
    });
    let kept = store.list(me, 0, 10).unwrap();
    assert_eq!(ids(&kept), vec![10, 9, 8, 7]);
    assert_eq!(
        (kept.listed, kept.complete),
        (4, false),
        "read on from the server"
    );
    assert_eq!(store.game(ME, GZ, 6), None);
    assert_no_orphans(&store);
}

#[test]
fn clearing_removes_everything_and_the_switch_off_removes_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("history");
    let store = HistoryStore::open(&folder);
    let me = key(ME, GZ, ME);
    let (_, page) = server_page(&run(10, 10), ME);
    store.put_top(me, StoredKind::Me, &page, false, 1);
    store.put_catalog("16.24", b"{\"champions\":[]}", 1);
    store.clear();
    assert!(store.is_open());
    assert_eq!(store.state(me), None);
    assert_eq!(store.catalog(), None);
    assert_eq!(count(&store, "SELECT count(*) FROM games"), 0);

    store.put_top(me, StoredKind::Me, &page, false, 1);
    store.remove();
    assert!(!store.is_open());
    assert!(!folder.join(FILE).exists());
    assert!(!folder.join(format!("{FILE}-wal")).exists());
    // Off, nothing is written or read, and nothing comes back.
    assert_eq!(store.put_top(me, StoredKind::Me, &page, false, 2), None);
    store.put_profile(me, StoredKind::Me, &Summoner::default(), None, 2);
    store.remember_viewer(ME, GZ);
    assert_eq!(store.list(me, 0, 10), None);
    assert!(!folder.join(FILE).exists());
    // On again: an empty file.
    store.start();
    assert!(store.is_open() && store.state(me).is_none());
}

#[test]
fn the_catalog_of_one_version_is_kept_and_a_newer_replaces_it() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    assert_eq!(store.catalog(), None);
    store.put_catalog("16.23", b"{\"v\":23}", 1);
    store.put_catalog("16.24", b"{\"v\":24}", 2);
    assert_eq!(store.catalog().as_deref(), Some(&b"{\"v\":24}"[..]));
    assert_eq!(count(&store, "SELECT count(*) FROM catalog"), 1);
}

#[test]
fn a_full_disk_stops_writes_for_the_run_and_what_is_kept_still_reads() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    let me = key(ME, GZ, ME);
    let (_, page) = server_page(&run(10, 10), ME);
    store.put_top(me, StoredKind::Me, &page, false, 1);
    assert!(store.is_open() && store.is_writable());
    // No room for one more page: the next write that grows the file fails as a full disk does.
    store.read((), |db| {
        let pages: i64 = db.query_row("PRAGMA page_count", [], |row| row.get(0))?;
        db.execute_batch(&format!("PRAGMA max_page_count = {pages}"))?;
        Ok(())
    });
    let (_, more) = server_page(&run(40, 20), "friend");
    let friend = key(ME, GZ, "friend");
    assert_eq!(store.put_top(friend, StoredKind::Met, &more, true, 2), None);
    assert_eq!(store.problem(), Some(HistoryStoreProblem::Full));
    assert!(store.is_open() && !store.is_writable());
    assert_eq!(
        ids(&store.list(me, 0, 10).unwrap()),
        run(10, 10),
        "what is kept reads"
    );
}

#[test]
fn a_top_confirmed_by_a_clock_since_put_back_is_confirmed_again() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    let me = key(ME, GZ, ME);
    let (_, page) = server_page(&run(10, 10), ME);
    // Confirmed while the clock ran eight hours fast (a dual boot's local-time RTC), then put
    // right by the time server.
    let right = 1_700_000_000_000;
    store.put_top(me, StoredKind::Me, &page, true, right + 8 * 3_600_000);
    assert!(store.needs_check(me, right));
}

#[test]
fn the_pages_a_trim_frees_go_back_to_the_disk() {
    let dir = tempfile::tempdir().unwrap();
    let store = HistoryStore::open(dir.path());
    crowded(&store);
    let pages = count(&store, "PRAGMA page_count");
    let trim = store.trim_to(store.used() * 8 / 10, &HashSet::new());
    assert!(trim.players > 0);
    assert_eq!(count(&store, "PRAGMA freelist_count"), 0, "none left free");
    assert!(
        count(&store, "PRAGMA page_count") * 10 < pages * 8,
        "the file is smaller"
    );
}

#[test]
fn the_files_set_aside_go_with_the_switch_and_a_newer_winers_at_the_next_start() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("history");
    let aside = || {
        for name in [CORRUPT, NEWER] {
            std::fs::write(folder.join(name), b"other players' games").unwrap();
        }
    };
    let gone = || !folder.join(CORRUPT).exists() && !folder.join(NEWER).exists();
    let store = HistoryStore::open(&folder);
    aside();
    store.remove();
    assert!(gone(), "switched off");
    store.start();
    aside();
    store.clear();
    assert!(gone(), "cleared");
    store.close();
    // The switch off at a start: the store is never opened.
    aside();
    HistoryStore::closed(&folder).remove();
    assert!(gone(), "off at a start");
    // On at a start: what the last run set aside goes.
    aside();
    let next = HistoryStore::open(&folder);
    assert!(next.is_open() && gone(), "the next start");
}

#[test]
fn whether_it_is_open_and_which_tops_are_due_are_answered_while_a_long_call_holds_the_file() {
    use std::sync::{Arc, mpsc};
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(HistoryStore::open(dir.path()));
    let (held, holding) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    // A long call on the blocking pool (a lower cap's trim, say) holds the connection.
    let holder = {
        let store = store.clone();
        std::thread::spawn(move || {
            let _state = lock(&store.state);
            held.send(()).unwrap();
            let _ = released.recv();
        })
    };
    holding.recv().unwrap();
    let (answer, answered) = mpsc::channel();
    // What the runtime's own threads ask: champ select's `keeping`, a game's end.
    let asker = {
        let store = store.clone();
        std::thread::spawn(move || {
            let open = (store.is_open(), store.is_writable());
            store.expire(ME, GZ, [ME]);
            answer.send(open).unwrap();
        })
    };
    let open = answered.recv_timeout(std::time::Duration::from_secs(5));
    release.send(()).unwrap();
    holder.join().unwrap();
    asker.join().unwrap();
    assert_eq!(open, Ok((true, true)), "answered without waiting");
    assert!(store.needs_check(key(ME, GZ, ME), 0));
}
