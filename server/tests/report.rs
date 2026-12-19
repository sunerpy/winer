//! `POST /v1/beat` and `/healthz`: every status, the limits, replays, quarantine, the address taken
//! from Caddy's header alone, key rotation, the shared vectors and the daily job.

mod common;

use std::net::SocketAddr;

use axum::{body::Body, http::Request};
use common::*;
use winer_stats::{
    config::Master,
    db::{KEEP_DAYS, ONLINE_WINDOW},
    limits::{IP_NEW_DEVICES, IP_REQUESTS},
};
use winer_telemetry::header;

#[tokio::test]
async fn a_signed_report_is_stored_with_its_province_and_answered_204() {
    let h = harness();
    let response = send(&h.reports(), report(&h, 1, "start")).await;
    assert_eq!(response.status(), 204);
    assert!(bytes(response).await.is_empty());
    let (region, event, suspect): (String, String, i64) = h
        .app
        .db
        .lock()
        .query_row(
            "SELECT region, last_event, suspect FROM devices",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        (region.as_str(), event.as_str(), suspect),
        ("浙江省", "start", 0)
    );
    assert_eq!(count(&h, "SELECT COUNT(*) FROM device_days"), 1);
}

#[tokio::test]
async fn the_shared_vectors_request_is_verified_by_the_server() {
    // The request of crates/telemetry/vectors.json, byte for byte, as the client crate signs it.
    let vectors: serde_json::Value =
        serde_json::from_str(include_str!("../../crates/telemetry/vectors.json")).unwrap();
    let text = |name: &str| vectors[name].as_str().unwrap().to_owned();
    let master = winer_telemetry::Key::from_hex(&text("master")).unwrap();
    let h = harness_with(
        &[],
        vec![Master {
            label: String::new(),
            bytes: *master.as_bytes(),
            from: None,
            until: None,
        }],
    );
    let time = vectors["timestamp"].as_i64().unwrap();
    h.clock.set(time + 60);
    let mut signed = Signed::new(text("body"), time);
    signed.version = text("version");
    signed.nonce = text("nonce");
    signed.signature = Some(text("signature"));
    assert_eq!(send(&h.reports(), signed.request()).await.status(), 204);
    // A rotated master's signature of the same request, with its label.
    let k2 = harness_with(
        &[],
        vec![
            Master {
                label: String::new(),
                bytes: [9; 32],
                from: None,
                until: None,
            },
            Master {
                label: "k2".into(),
                bytes: *master.as_bytes(),
                from: None,
                until: None,
            },
        ],
    );
    k2.clock.set(time);
    signed.signature = Some(text("signatureK2"));
    assert_eq!(send(&k2.reports(), signed.request()).await.status(), 204);
}

#[tokio::test]
async fn after_a_rotation_each_master_signs_its_own_versions_alone() {
    // README 换密钥: the old master leaked, so it keeps the versions released with it and k2 takes
    // every later one.
    let new_master = [0x24; 32];
    let dir = tempfile::tempdir().unwrap();
    let hex = winer_telemetry::config::encode_hex;
    std::fs::write(dir.path().join("master.key"), hex(&MASTER)).unwrap();
    std::fs::write(dir.path().join("master-k2.key"), hex(&new_master)).unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(
        &path,
        "state_dir = \"/x\"\n\
         [[keys]]\nfile = \"master.key\"\nuntil = \"0.0.30\"\n\
         [[keys]]\nlabel = \"k2\"\nfile = \"master-k2.key\"\nfrom = \"0.0.31\"\n",
    )
    .unwrap();
    let config = winer_stats::config::Config::load(&path).unwrap();
    let h = harness_with(
        &[],
        winer_stats::config::load_masters(&config, dir.path()).unwrap(),
    );
    let mut n = 0;
    let mut status = |master: [u8; 32], label: Option<&str>, version: &str| {
        n += 1;
        let mut signed = Signed::new(body(&id(n), "start", version), h.now());
        signed.version = version.to_owned();
        signed.master = master;
        signed.label = label.map(str::to_owned);
        let request = signed.request();
        let router = h.reports();
        async move { send(&router, request).await.status() }
    };
    assert_eq!(
        status(MASTER, None, "0.0.30").await,
        204,
        "the old master's own"
    );
    assert_eq!(
        status(MASTER, None, "0.0.9").await,
        204,
        "by number, not text"
    );
    assert_eq!(
        status(MASTER, None, "0.0.31").await,
        401,
        "the leaked master cannot pose as a release made with k2"
    );
    assert_eq!(status(MASTER, None, "0.1.0").await, 401);
    assert_eq!(status(new_master, Some("k2"), "0.0.31").await, 204);
    assert_eq!(status(new_master, Some("k2"), "0.0.30").await, 401);
}

#[tokio::test]
async fn the_address_comes_from_caddys_header_alone() {
    let h = harness();
    // Forged forwarding headers change nothing: the region is the header's, not theirs.
    let mut signed = Signed::new(body(&id(1), "start", VERSION), h.now());
    for name in [
        "x-forwarded-for",
        "x-real-ip",
        "forwarded",
        "cf-connecting-ip",
    ] {
        signed.extra.push((name.into(), "198.51.100.9".into()));
    }
    assert_eq!(send(&h.reports(), signed.request()).await.status(), 204);
    let region: String = h
        .app
        .db
        .lock()
        .query_row("SELECT region FROM devices", [], |row| row.get(0))
        .unwrap();
    assert_eq!(region, "浙江省");

    // An IPv4 client written in its IPv6 form is the same client, with its province.
    let mut mapped = Signed::new(body(&id(5), "start", VERSION), h.now());
    mapped.client_ip = Some(format!("::ffff:{CLIENT_IP}"));
    assert_eq!(send(&h.reports(), mapped.request()).await.status(), 204);
    let mapped_region: String = h
        .app
        .db
        .lock()
        .query_row(
            "SELECT region FROM devices WHERE id = '00000005-5b1d-4c8e-9a0f-3e6b2d1c41d8'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(mapped_region, "浙江省");

    // Missing, malformed or doubled: refused before anything else.
    let mut missing = Signed::new(body(&id(2), "start", VERSION), h.now());
    missing.client_ip = None;
    missing
        .extra
        .push(("x-forwarded-for".into(), CLIENT_IP.into()));
    assert_eq!(send(&h.reports(), missing.request()).await.status(), 400);
    let mut malformed = Signed::new(body(&id(2), "start", VERSION), h.now());
    malformed.client_ip = Some("203.0.113.77, 198.51.100.9".into());
    assert_eq!(send(&h.reports(), malformed.request()).await.status(), 400);
    let mut doubled = Signed::new(body(&id(2), "start", VERSION), h.now());
    doubled
        .extra
        .push((header::CLIENT_IP.into(), "198.51.100.9".into()));
    assert_eq!(send(&h.reports(), doubled.request()).await.status(), 400);
    assert_eq!(count(&h, "SELECT COUNT(*) FROM devices"), 2);

    // A peer other than Caddy on 127.0.0.1 is refused, whatever it says.
    let outside = h.reports_from(SocketAddr::from(([198, 51, 100, 9], 5000)));
    assert_eq!(send(&outside, report(&h, 3, "start")).await.status(), 403);
}

#[tokio::test]
async fn the_ip_limit_counts_by_caddys_header_not_by_a_forged_one() {
    let h = harness();
    for n in 0..IP_REQUESTS {
        let mut signed = Signed::new(body(&id(n), "stop", VERSION), h.now());
        signed.extra.push((
            "x-forwarded-for".into(),
            format!("10.0.{}.{}", n / 256, n % 256),
        ));
        assert_eq!(
            send(&h.reports(), signed.request()).await.status(),
            204,
            "{n}"
        );
    }
    let refused = send(&h.reports(), report(&h, 9999, "stop")).await;
    assert_eq!(refused.status(), 429);
    let mut other = Signed::new(body(&id(9999), "stop", VERSION), h.now());
    other.client_ip = Some("198.51.100.9".into());
    assert_eq!(
        send(&h.reports(), other.request()).await.status(),
        204,
        "another address"
    );
    h.clock.advance(600);
    assert_eq!(
        send(&h.reports(), report(&h, 9998, "stop")).await.status(),
        204,
        "ten minutes on"
    );
}

#[tokio::test]
async fn a_bad_signature_or_clock_is_401_with_the_servers_time() {
    let h = harness();
    let mut forged = Signed::new(body(&id(1), "start", VERSION), h.now());
    forged.master = [7; 32];
    let response = send(&h.reports(), forged.request()).await;
    assert_eq!(response.status(), 401);
    assert_eq!(
        response.headers()[header::SERVER_TIME],
        NOW.to_string().as_str()
    );

    for skew in [-301, 301] {
        let response = send(
            &h.reports(),
            Signed::new(body(&id(1), "start", VERSION), h.now() + skew).request(),
        )
        .await;
        assert_eq!(response.status(), 401, "{skew}");
        assert_eq!(
            response.headers()[header::SERVER_TIME],
            NOW.to_string().as_str()
        );
    }
    let within = Signed::new(body(&id(1), "start", VERSION), h.now() - 299);
    assert_eq!(send(&h.reports(), within.request()).await.status(), 204);

    // An altered body after signing.
    let mut altered = Signed::new(body(&id(2), "start", VERSION), h.now());
    let good = altered.request();
    altered.body = body(&id(3), "start", VERSION);
    let (parts, _) = good.into_parts();
    let tampered = Request::from_parts(parts, Body::from(altered.body.clone()));
    assert_eq!(send(&h.reports(), tampered).await.status(), 401);
    // Headers missing.
    let bare = Request::post("/v1/beat")
        .header(header::CLIENT_IP, CLIENT_IP)
        .body(Body::from(body(&id(4), "start", VERSION)))
        .unwrap();
    assert_eq!(send(&h.reports(), bare).await.status(), 401);
    assert_eq!(count(&h, "SELECT COUNT(*) FROM devices"), 1);
}

#[tokio::test]
async fn a_replayed_request_is_409() {
    let h = harness();
    let signed = Signed::new(body(&id(1), "start", VERSION), h.now());
    assert_eq!(send(&h.reports(), signed.request()).await.status(), 204);
    h.clock.advance(30);
    assert_eq!(send(&h.reports(), signed.request()).await.status(), 409);
}

#[tokio::test]
async fn a_request_signed_five_minutes_ahead_cannot_be_replayed_ten_minutes_on() {
    // A PC whose clock is five minutes fast: its request is taken at the edge of the window, and
    // the same request ten minutes later is still within it, at the other edge.
    let h = harness();
    let ahead = Signed::new(
        body(&id(1), "start", VERSION),
        h.now() + winer_telemetry::MAX_SKEW_SECS,
    );
    assert_eq!(send(&h.reports(), ahead.request()).await.status(), 204);
    h.clock.advance(2 * winer_telemetry::MAX_SKEW_SECS);
    h.app.limits.sweep(h.now());
    assert_eq!(send(&h.reports(), ahead.request()).await.status(), 409);
}

#[tokio::test]
async fn a_report_not_of_the_form_or_of_another_version_is_400() {
    let h = harness();
    let extra = body(&id(1), "start", VERSION)
        .replace(r#""client":true"#, r#""client":true,"riotId":"x#1""#);
    assert_eq!(
        send(&h.reports(), Signed::new(extra, h.now()).request())
            .await
            .status(),
        400
    );
    // Signed with 0.0.28's key, the body naming 0.0.29.
    let other = Signed::new(body(&id(1), "start", "0.0.29"), h.now());
    assert_eq!(send(&h.reports(), other.request()).await.status(), 400);
    let big = Signed::new(
        format!("{}{}", body(&id(1), "start", VERSION), " ".repeat(2100)),
        h.now(),
    );
    assert_eq!(send(&h.reports(), big.request()).await.status(), 413);
    assert_eq!(count(&h, "SELECT COUNT(*) FROM devices"), 0);
}

#[tokio::test]
async fn a_quarantined_version_is_answered_204_and_not_stored() {
    let h = harness_with(
        &[VERSION],
        vec![Master {
            label: String::new(),
            bytes: MASTER,
            from: None,
            until: None,
        }],
    );
    assert_eq!(
        send(&h.reports(), report(&h, 1, "start")).await.status(),
        204
    );
    assert_eq!(count(&h, "SELECT COUNT(*) FROM devices"), 0);
    h.app.rejects.flush(&h.app.db).await;
    assert_eq!(
        count(&h, "SELECT n FROM rejects WHERE reason = 'quarantined'"),
        1
    );
}

#[tokio::test]
async fn an_install_id_keeps_its_pace_and_extra_reports_are_dropped() {
    let h = harness();
    for _ in 0..6 {
        assert_eq!(
            send(&h.reports(), report(&h, 1, "start")).await.status(),
            204
        );
        h.clock.advance(1);
    }
    assert_eq!(
        send(&h.reports(), report(&h, 1, "start")).await.status(),
        204,
        "dropped quietly"
    );
    assert_eq!(
        send(&h.reports(), report(&h, 1, "beat")).await.status(),
        204
    );
    assert_eq!(
        count(&h, "SELECT beats FROM devices"),
        0,
        "a beat right after a start is dropped"
    );
    h.clock.advance(300);
    assert_eq!(
        send(&h.reports(), report(&h, 1, "beat")).await.status(),
        204
    );
    assert_eq!(count(&h, "SELECT beats FROM devices"), 1);
    h.app.rejects.flush(&h.app.db).await;
    assert_eq!(
        count(&h, "SELECT n FROM rejects WHERE reason = 'device_rate'"),
        2
    );
}

#[tokio::test]
async fn past_twenty_new_ids_from_one_ip_the_new_devices_are_suspect() {
    let h = harness();
    for n in 0..IP_NEW_DEVICES + 3 {
        assert_eq!(
            send(&h.reports(), report(&h, n, "start")).await.status(),
            204
        );
    }
    assert_eq!(
        count(&h, "SELECT COUNT(*) FROM devices WHERE suspect = 1"),
        3
    );
    // A known device is never made suspect, and suspects stay out of the counts.
    assert_eq!(
        send(&h.reports(), report(&h, 0, "stop")).await.status(),
        204
    );
    assert_eq!(
        count(
            &h,
            "SELECT suspect FROM devices WHERE id = '00000000-5b1d-4c8e-9a0f-3e6b2d1c41d8'"
        ),
        0
    );
    let conn = h.app.db.lock();
    assert_eq!(
        winer_stats::db::count_online(&conn, h.now()).unwrap().0,
        i64::from(IP_NEW_DEVICES) - 1
    );
}

#[tokio::test]
async fn refusals_are_counted_by_reason_alone() {
    let h = harness();
    let mut forged = Signed::new(body(&id(1), "start", VERSION), h.now());
    forged.master = [7; 32];
    send(&h.reports(), forged.request()).await;
    send(
        &h.reports(),
        Signed::new(body(&id(1), "start", VERSION), h.now() - 900).request(),
    )
    .await;
    h.app.rejects.flush(&h.app.db).await;
    let rows: Vec<(String, String, i64)> = {
        let conn = h.app.db.lock();
        let mut statement = conn
            .prepare("SELECT day, reason, n FROM rejects ORDER BY reason")
            .unwrap();
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    let day = winer_stats::clock::day_of(NOW);
    assert_eq!(
        rows,
        [
            (day.clone(), "clock".into(), 1),
            (day, "signature".into(), 1)
        ]
    );
}

#[tokio::test]
async fn the_daily_job_deletes_a_device_180_days_after_it_was_last_seen() {
    let h = harness();
    assert_eq!(
        send(&h.reports(), report(&h, 1, "start")).await.status(),
        204
    );
    h.clock.advance(KEEP_DAYS * 86_400 - 3600);
    assert_eq!(
        send(&h.reports(), report(&h, 2, "start")).await.status(),
        204
    );
    h.app.daily().await.unwrap();
    assert_eq!(count(&h, "SELECT COUNT(*) FROM devices"), 2, "not yet");
    h.clock.advance(7200);
    let report = h.app.daily().await.unwrap();
    assert_eq!(report.deleted, 1);
    assert_eq!(count(&h, "SELECT COUNT(*) FROM devices"), 1);
    assert_eq!(
        count(
            &h,
            "SELECT COUNT(*) FROM device_days WHERE id = '00000001-5b1d-4c8e-9a0f-3e6b2d1c41d8'"
        ),
        0
    );
    assert!(report.backup.unwrap().exists());
    // Online is 25 minutes from a start or a beat.
    let conn = h.app.db.lock();
    let at = h.now();
    assert_eq!(
        winer_stats::db::count_online(&conn, at - 7200 + ONLINE_WINDOW)
            .unwrap()
            .0,
        1
    );
}

#[tokio::test]
async fn healthz_answers_on_the_report_listener() {
    let h = harness();
    let response = send(
        &h.reports(),
        Request::get("/healthz").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(response.status(), 200);
    assert_eq!(&bytes(response).await[..], b"ok\n");
}
