use super::*;

fn rule(service: &Service, timing: &str, champions: &[i64]) {
    let mut settings = service.settings();
    settings.automation.bench = serde_json::from_value(json!({
        "enabled": true, "timing": timing, "champions": champions,
    }))
    .unwrap();
    service.set_settings(settings).unwrap();
}

fn hint(service: &Service) -> Option<i64> {
    let view = serde_json::to_value(service.snapshot().champ_select).unwrap();
    view["manualBenchWish"].as_i64()
}

#[tokio::test(start_paused = true)]
async fn when_available_never_queues_or_spends_a_request_even_after_the_clock_or_phase_changes() {
    let dir = tempfile::tempdir().unwrap();
    let client = bench_client(aram_bench(0, &[]));
    let service = connected(&dir, client.clone());
    rule(&service, "whenAvailable", &[10]);

    for phase in ["BAN_PICK", "FINALIZATION"] {
        service.on_champ_select(&client, Some(cards_bench(99, &[10], phase)));
        assert_eq!(lock(&client.live).bench_pending, None, "phase {phase}");
        tokio::time::advance(bench::COOLDOWN + bench::BURST).await;
        service.automate(&client);
        assert_eq!(lock(&client.live).bench_pending, None);
        assert_eq!(hint(&service), Some(10));
    }
    // Leave just one request in an untouched session budget: any attempt made while waiting
    // would already have spent it. Read the watch's public decision, not an HTTP timeout.
    let now = tokio::time::Instant::now();
    let mut live = lock(&client.live);
    for _ in 0..bench::PER_SELECT - 1 {
        live.bench.tried(50, now, false);
    }
    assert!(matches!(live.bench.due(10, now, false), bench::Due::At(_)));
}

#[tokio::test]
async fn the_manual_hint_follows_the_current_bench_order_hand_scope_and_switch() {
    let dir = tempfile::tempdir().unwrap();
    let client = bench_client(aram_bench(0, &[]));
    let service = connected(&dir, client.clone());
    rule(&service, "whenAvailable", &[10, 20, 99, 30]);
    service.on_champ_select(&client, Some(aram_bench(0, &[20, 10])));
    assert_eq!(hint(&service), None, "before the deal");
    service.on_champ_select(&client, Some(aram_bench(99, &[20, 30, 10])));
    assert_eq!(hint(&service), Some(10));
    rule(&service, "whenAvailable", &[20, 10, 99, 30]);
    assert_eq!(hint(&service), Some(20), "no new session event needed");
    service.on_champ_select(&client, Some(aram_bench(99, &[10, 30])));
    assert_eq!(hint(&service), Some(10), "20 left");
    service.on_champ_select(&client, Some(aram_bench(99, &[30])));
    assert_eq!(hint(&service), None, "99 already outranks 30");
    let mut session = aram_bench(99, &[10]);
    session.bench_enabled = false;
    service.on_champ_select(&client, Some(session));
    assert_eq!(hint(&service), None);
    service.on_champ_select(&client, Some(aram_bench(99, &[10])));
    assert_eq!(hint(&service), Some(10));
    let mut settings = service.settings();
    settings.automation.scopes.bench = vec![Mode::Hextech];
    service.set_settings(settings.clone()).unwrap();
    assert_eq!(hint(&service), None, "this is normal ARAM");
    settings.automation.scopes.bench = vec![Mode::Aram];
    service.set_settings(settings.clone()).unwrap();
    assert_eq!(hint(&service), Some(10));
    settings.automation.bench.enabled = false;
    service.set_settings(settings).unwrap();
    assert_eq!(hint(&service), None);
}

#[tokio::test(start_paused = true)]
async fn changing_the_bench_rule_replaces_only_automatic_work_without_another_session_event() {
    let dir = tempfile::tempdir().unwrap();
    let client = bench_client(aram_bench(0, &[]));
    let service = connected(&dir, client.clone());
    wishlist(&service, &[10, 20]); // No timing supplied: the original strategy.
    service.on_champ_select(&client, Some(aram_bench(99, &[20, 10])));
    let target = || {
        lock(&client.live)
            .bench_pending
            .map(|pending| pending.champion)
    };
    assert_eq!(target(), Some(10));
    // Let the first request start. The setting cannot undo it, but must stop all its follow-ups.
    tokio::task::yield_now().await;
    assert!(
        lock(&client.live)
            .bench
            .asked_lately(10, tokio::time::Instant::now())
    );
    rule(&service, "whenAvailable", &[10, 20]);
    assert_eq!(target(), None);
    tokio::time::advance(bench::ASKED_WINDOW + Duration::from_secs(1)).await;
    tokio::task::yield_now().await;
    assert!(
        !lock(&client.live)
            .bench
            .asked_lately(10, tokio::time::Instant::now())
    );
    assert_eq!(hint(&service), Some(10));
    // A pick rule also eligible in an unknown mode must not be started just by changing timing.
    *lock(&client.data) = None;
    let mut settings = service.settings();
    settings.automation.pick.enabled = true;
    service.set_settings(settings).unwrap();
    rule(&service, "earliest", &[20, 10]);
    assert_eq!(target(), Some(20));
    assert_eq!(hint(&service), None);
    assert!(lock(&client.live).available.is_none());
    rule(&service, "earliest", &[10]);
    assert_eq!(target(), Some(10), "the removed wish is no longer pending");
    let mut settings = service.settings();
    settings.automation.scopes.bench.clear();
    service.set_settings(settings.clone()).unwrap();
    assert_eq!(target(), None);
    settings.automation.scopes.bench = Scoped::Bench.applicable().to_vec();
    service.set_settings(settings.clone()).unwrap();
    assert_eq!(target(), Some(10));
    settings.automation.bench.enabled = false;
    service.set_settings(settings).unwrap();
    assert_eq!(target(), None);
}

#[tokio::test]
async fn a_player_click_owns_the_swap_and_retires_the_hint_before_the_next_session() {
    let clicked = "/lol-champ-select/v1/session/bench/swap/20";
    let (credentials, asked) = stand_in(vec![(clicked.into(), "{}".into())]);
    let dir = tempfile::tempdir().unwrap();
    let client = bench_client_on(credentials, true, aram_bench(0, &[]));
    let service = connected(&dir, client.clone());
    rule(&service, "whenAvailable", &[10]);
    service.on_champ_select(&client, Some(aram_bench(99, &[10, 20])));
    assert_eq!(hint(&service), Some(10));
    // The player takes a different champion, through the same command as the window and plugin.
    service.bench_swap(20).await.unwrap();
    assert_eq!(hint(&service), None);
    let manual = lock(&client.live)
        .bench_pending
        .expect("the player's request");
    assert!(manual.player);
    rule(&service, "earliest", &[10]);
    assert_eq!(lock(&client.live).bench_pending, Some(manual));
    service.on_champ_select(&client, Some(aram_bench(20, &[10, 99])));
    rule(&service, "whenAvailable", &[10]);
    assert_eq!(
        hint(&service),
        None,
        "the rest of this champ select is theirs"
    );
    let asked = lock(&asked);
    assert!(asked.iter().any(|path| path == clicked));
    assert!(asked.iter().all(|path| !path.ends_with("/bench/swap/10")));
}

#[tokio::test(start_paused = true)]
async fn disconnect_retires_the_old_task_and_old_renders_after_a_reconnect() {
    let dir = tempfile::tempdir().unwrap();
    let old = bench_client(aram_bench(0, &[]));
    let service = connected(&dir, old.clone());
    wishlist(&service, &[10]);
    service.on_champ_select(&old, Some(cards_bench(99, &[10], "BAN_PICK")));
    assert!(lock(&old.live).bench_pending.is_some());
    service.disconnect_client();
    assert!(service.client().is_err());
    // The new setting cannot reach a detached client through self.client(). Its own Live must
    // already have stopped its waiting task. Advance to when its POST used to start.
    rule(&service, "whenAvailable", &[10, 20]);
    tokio::time::advance(bench::COOLDOWN).await;
    tokio::task::yield_now().await;
    {
        let live = lock(&old.live);
        assert_eq!(live.bench_pending, None);
        assert!(!live.bench.asked_lately(10, tokio::time::Instant::now()));
    }
    service.render(&old);
    assert!(service.snapshot().champ_select.is_none());

    let new = bench_client(aram_bench(0, &[]));
    *service.inner.client.write().unwrap() = Some(new.clone());
    service.on_champ_select(&new, Some(aram_bench(99, &[20])));
    assert_eq!(hint(&service), Some(20));
    service.render(&old); // e.g. a player-record read from the old connection finished
    assert_eq!(hint(&service), Some(20));
}

#[tokio::test]
async fn a_render_that_finishes_late_cannot_restore_an_old_bench_or_an_ended_champ_select() {
    let dir = tempfile::tempdir().unwrap();
    let client = bench_client(aram_bench(0, &[]));
    let service = connected(&dir, client.clone());
    rule(&service, "whenAvailable", &[10, 20]);
    let before = aram_bench(99, &[20]);
    service.on_champ_select(&client, Some(before.clone()));
    let stale = service.snapshot().champ_select;
    service.on_champ_select(&client, Some(aram_bench(99, &[20, 10])));
    assert_eq!(hint(&service), Some(10));
    // Interleave two render calls at the publication boundary, without thread timing or sleeps.
    assert!(!service.publish_champ_select(&client, Some(&before), stale.clone()));
    assert_eq!(hint(&service), Some(10));
    service.on_champ_select(&client, None);
    assert!(!service.publish_champ_select(&client, Some(&before), stale));
    assert!(service.snapshot().champ_select.is_none());
}

#[tokio::test(start_paused = true)]
async fn nothing_is_spent_when_the_session_or_deadline_changes_before_dispatch() {
    for changed in ["left", "disabled", "ending"] {
        let dir = tempfile::tempdir().unwrap();
        let client = bench_client(aram_bench(0, &[]));
        let service = connected(&dir, client.clone());
        wishlist(&service, &[10]);
        service.on_champ_select(&client, Some(aram_bench(99, &[10])));
        assert!(lock(&client.live).bench_pending.is_some());
        let mut session = aram_bench(99, &[10]);
        match changed {
            "left" => session.bench_champions.clear(),
            "disabled" => session.bench_enabled = false,
            _ => session = cards_bench_left(99, &[10], "FINALIZATION", 300),
        }
        service.on_champ_select(&client, Some(session));
        tokio::task::yield_now().await;
        let now = tokio::time::Instant::now();
        let live = lock(&client.live);
        assert_eq!(live.bench_pending, None, "{changed}");
        assert!(!live.bench.asked_lately(10, now), "{changed}");
    }
}

fn swap_reports(events: &mut broadcast::Receiver<Event>) -> Vec<i64> {
    let mut reported = Vec::new();
    while let Ok(event) = events.try_recv() {
        if let Event::Notice(notice) = event
            && let NoticeKind::Swapped { champion_id } = notice.kind
        {
            reported.push(champion_id);
        }
    }
    reported
}

#[tokio::test(start_paused = true)]
async fn an_unsent_wish_arriving_in_hand_is_never_reported_as_an_automatic_swap() {
    for phase in ["BAN_PICK", "FINALIZATION"] {
        let dir = tempfile::tempdir().unwrap();
        let client = bench_client(aram_bench(0, &[]));
        let service = connected(&dir, client.clone());
        wishlist(&service, &[10]);
        let mut events = service.subscribe();
        service.on_champ_select(&client, Some(cards_bench(99, &[10], "BAN_PICK")));
        tokio::task::yield_now().await;
        assert!(lock(&client.live).bench_pending.is_some());
        assert!(
            !lock(&client.live)
                .bench
                .asked_lately(10, tokio::time::Instant::now())
        );
        service.on_champ_select(&client, Some(cards_bench(10, &[99], phase)));
        tokio::time::advance(bench::COOLDOWN).await;
        assert!(swap_reports(&mut events).is_empty(), "{phase}");
        let live = lock(&client.live);
        assert_eq!(live.automatic_bench, None);
        assert_eq!(live.bench_pending, None);
        assert_eq!(live.bench_yielded, phase == "FINALIZATION");
    }
}

#[tokio::test]
async fn an_in_flight_swap_confirmed_by_the_stream_is_told_once_even_as_timing_changes() {
    let path = "/lol-champ-select/v1/session/bench/swap/10";
    let (credentials, asked) = stand_in(vec![
        (path.into(), "{}".into()),
        (CHAMP_SELECT.into(), aram_bench_json(99, &[10]).to_string()),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let client = bench_client_on(credentials, true, aram_bench(0, &[]));
    let service = connected(&dir, client.clone());
    wishlist(&service, &[10]);
    let mut events = service.subscribe();
    service.on_champ_select(&client, Some(aram_bench(99, &[10])));
    tokio::time::timeout(Duration::from_secs(3), async {
        while !lock(&asked).iter().any(|p| p == path) {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the automatic POST reached the stand-in");
    // No yield: the service processes the stream, then the settings before the worker can report.
    service.on_champ_select(&client, Some(aram_bench(10, &[99])));
    rule(&service, "whenAvailable", &[10]);
    service.on_champ_select(&client, Some(aram_bench(10, &[99])));
    tokio::task::yield_now().await;
    assert_eq!(swap_reports(&mut events), [10]);
    assert_eq!(hint(&service), None);
    assert!(!lock(&client.live).bench_yielded);
}

#[tokio::test(start_paused = true)]
async fn picking_a_better_card_retires_a_lower_wish_without_yielding_the_whole_reveal() {
    let dir = tempfile::tempdir().unwrap();
    let client = bench_client(aram_bench(0, &[]));
    let service = connected(&dir, client.clone());
    wishlist(&service, &[10, 20]);
    service.on_champ_select(&client, Some(cards_bench(99, &[20], "BAN_PICK")));
    assert_eq!(lock(&client.live).bench_pending.unwrap().champion, 20);
    service.on_champ_select(&client, Some(cards_bench(10, &[20, 99], "BAN_PICK")));
    assert_eq!(lock(&client.live).bench_pending, None);
    tokio::time::advance(bench::COOLDOWN).await;
    let live = lock(&client.live);
    assert!(!live.bench_yielded, "choosing among the dealt cards");
    assert!(!live.bench.asked_lately(20, tokio::time::Instant::now()));
}

#[tokio::test(start_paused = true)]
async fn an_old_session_cannot_offer_a_champion_the_readback_already_confirmed_in_hand() {
    let dir = tempfile::tempdir().unwrap();
    let client = bench_client(aram_bench(0, &[]));
    let service = connected(&dir, client.clone());
    wishlist(&service, &[10]);
    service.on_champ_select(&client, Some(aram_bench(99, &[10])));
    tokio::task::yield_now().await;
    let pending = lock(&client.live).bench_pending.unwrap();
    // A successful GET has already confirmed 10. No subsequent event has refreshed the view.
    service.bench_landed(&client, pending, tokio::time::Instant::now(), true);
    tokio::time::advance(bench::COOLDOWN + Duration::from_secs(1)).await;
    rule(&service, "whenAvailable", &[20, 10]);
    assert_eq!(hint(&service), None);
    service.on_champ_select(&client, Some(aram_bench(10, &[99, 20])));
    assert_eq!(hint(&service), Some(20));
}

#[tokio::test]
async fn an_already_sent_readback_still_settles_after_switching_to_when_available() {
    use std::io::{BufRead as _, Write as _};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let credentials = Credentials::new(listener.local_addr().unwrap().port(), "t");
    let (read, reading) = tokio::sync::oneshot::channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    // The POST and its confirmation GET are the only calls: hold the GET's answer until after
    // the mode changes. Both connections and the wait for the test are bounded.
    listener.set_nonblocking(true).unwrap();
    let server = std::thread::spawn(move || {
        let mut read = Some(read);
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            assert!(Instant::now() < deadline, "no confirmation GET");
            let (mut stream, _) = match listener.accept() {
                Ok(pair) => pair,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
                Err(e) => panic!("{e}"),
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = io::BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            let path = request.split_whitespace().nth(1).unwrap();
            loop {
                let mut header = String::new();
                if reader.read_line(&mut header).unwrap() == 0 || header == "\r\n" {
                    break;
                }
            }
            let confirming = path == CHAMP_SELECT;
            let body = if confirming {
                read.take().unwrap().send(()).unwrap();
                released.recv_timeout(Duration::from_secs(2)).unwrap();
                aram_bench_json(10, &[99]).to_string()
            } else {
                "{}".to_owned()
            };
            write!(stream, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
            if confirming {
                break;
            }
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let client = bench_client_on(credentials, true, aram_bench(0, &[]));
    let service = connected(&dir, client.clone());
    wishlist(&service, &[10]);
    let mut events = service.subscribe();
    service.on_champ_select(&client, Some(aram_bench(99, &[10])));
    tokio::time::timeout(Duration::from_secs(3), reading)
        .await
        .unwrap()
        .unwrap();
    rule(&service, "whenAvailable", &[10]);
    assert_eq!(hint(&service), Some(10));
    release.send(()).unwrap();
    // The answer was already on its way. It retires the stale suggestion without starting a
    // second confirmation or another swap. No event from champ select is needed.
    tokio::time::timeout(Duration::from_secs(1), async {
        while hint(&service).is_some() {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the readback retired the stale hint");
    assert_eq!(swap_reports(&mut events), [10]);
    assert_eq!(lock(&client.live).bench_pending, None);
    server.join().unwrap();
}

#[tokio::test]
async fn a_retired_readback_forgets_a_manual_choice_even_if_the_same_hand_returns() {
    let dir = tempfile::tempdir().unwrap();
    let client = bench_client(aram_bench(0, &[]));
    let service = connected(&dir, client.clone());
    wishlist(&service, &[10]);
    service.on_champ_select(&client, Some(aram_bench(99, &[10])));
    tokio::task::yield_now().await;
    let old = lock(&client.live).bench_pending.unwrap();
    rule(&service, "whenAvailable", &[10]);
    service.on_champ_select(&client, Some(aram_bench(42, &[10])));
    service.on_champ_select(&client, Some(aram_bench(99, &[10])));
    assert!(lock(&client.live).bench_yielded);
    let mut events = service.subscribe();
    service.bench_landed(&client, old, tokio::time::Instant::now(), true);
    assert!(swap_reports(&mut events).is_empty());
    assert_eq!(lock(&client.live).automatic_bench, None);
    service.disconnect_client();
    service.bench_landed(&client, old, tokio::time::Instant::now(), true);
    assert!(swap_reports(&mut events).is_empty());
    assert!(service.snapshot().champ_select.is_none());
}
