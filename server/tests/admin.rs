//! The dashboard: password and TOTP, the lockout, the cookie's flags, the read-only API, the CSRF
//! token on the one deletion, and install ids shown by their prefix alone.

mod common;

use std::{
    sync::{Arc, Barrier},
    thread,
};

use argon2::{Algorithm, Argon2, Params, PasswordHasher as _, Version, password_hash::SaltString};
use axum::{body::Body, http::Request};
use common::*;
use winer_stats::{
    admin::{Admin, FAILURES, LOCK_SECS, Login, SESSION_SECS},
    config::AdminSecrets,
};

fn form(password: &str, code: &str) -> Request<Body> {
    Request::post("/login")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(format!(
            "password={}&code={code}",
            password.replace(' ', "+")
        )))
        .unwrap()
}

fn code(h: &Harness) -> String {
    format!(
        "{:06}",
        winer_stats::totp::code(TOTP, (h.now() / 30) as u64)
    )
}

fn get(path: &str, cookie: Option<&str>) -> Request<Body> {
    let mut builder = Request::get(path);
    if let Some(cookie) = cookie {
        builder = builder.header("cookie", cookie);
    }
    builder.body(Body::empty()).unwrap()
}

#[tokio::test]
async fn the_dashboard_needs_a_login_and_the_api_a_session() {
    let h = harness();
    let page = send(&h.admin(), get("/", None)).await;
    assert_eq!(page.status(), 303);
    assert_eq!(page.headers()["location"], "/login");
    for path in [
        "/api/summary",
        "/api/online",
        "/api/daily",
        "/api/dist?by=version",
        "/api/devices",
        "/api/devices.csv",
    ] {
        assert_eq!(
            send(&h.admin(), get(path, None)).await.status(),
            401,
            "{path}"
        );
        assert_eq!(
            send(&h.admin(), get(path, Some("winer_admin=00")))
                .await
                .status(),
            401,
            "{path} with a made-up cookie"
        );
    }
    let login = send(&h.admin(), get("/login", None)).await;
    assert_eq!(login.status(), 200);
    let csp = login.headers()["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("default-src 'none'") && csp.contains("frame-ancestors 'none'"));
}

#[tokio::test]
async fn a_wrong_password_or_code_is_refused_and_five_in_a_row_lock_the_login() {
    let h = harness();
    assert_eq!(
        send(&h.admin(), form("wrong password", &code(&h)))
            .await
            .status(),
        401
    );
    assert_eq!(
        send(&h.admin(), form(PASSWORD, "000000")).await.status(),
        401
    );
    for _ in 2..FAILURES - 1 {
        assert_eq!(
            send(&h.admin(), form("wrong", "000000")).await.status(),
            401
        );
    }
    assert_eq!(
        send(&h.admin(), form("wrong", "000000")).await.status(),
        429,
        "the fifth"
    );
    assert_eq!(
        send(&h.admin(), form(PASSWORD, &code(&h))).await.status(),
        429,
        "locked: even the right answers wait"
    );
    h.clock.advance(LOCK_SECS);
    assert_eq!(
        send(&h.admin(), form(PASSWORD, &code(&h))).await.status(),
        303
    );
}

#[tokio::test]
async fn a_session_cookie_is_http_only_secure_strict_and_lasts_twelve_hours() {
    let h = harness();
    let response = send(&h.admin(), form(PASSWORD, &code(&h))).await;
    assert_eq!(response.status(), 303);
    let cookie = response.headers()["set-cookie"].to_str().unwrap();
    for flag in [
        "HttpOnly",
        "Secure",
        "SameSite=Strict",
        "Path=/",
        "Max-Age=43200",
    ] {
        assert!(cookie.contains(flag), "{cookie}");
    }
    // The same code twice is not taken.
    h.clock.advance(1);
    assert_eq!(
        send(&h.admin(), form(PASSWORD, &code(&h))).await.status(),
        401
    );
    let session = cookie.split(';').next().unwrap();
    assert_eq!(
        send(&h.admin(), get("/api/summary", Some(session)))
            .await
            .status(),
        200
    );
    h.clock.advance(SESSION_SECS);
    assert_eq!(
        send(&h.admin(), get("/api/summary", Some(session)))
            .await
            .status(),
        401,
        "expired"
    );
}

#[tokio::test]
async fn the_api_reads_the_counts_and_shows_install_ids_by_prefix_alone() {
    let h = harness();
    for n in 1..=3 {
        assert_eq!(
            send(&h.reports(), report(&h, n, "start")).await.status(),
            204
        );
    }
    let (cookie, _) = login(&h).await;
    let summary: serde_json::Value = serde_json::from_slice(
        &bytes(send(&h.admin(), get("/api/summary", Some(&cookie))).await).await,
    )
    .unwrap();
    assert_eq!(summary["summary"]["registered"], 3);
    assert_eq!(summary["summary"]["online"], 3);
    assert_eq!(summary["summary"]["dau"], 3);
    assert_eq!(summary["summary"]["newToday"], 3);
    let dist: serde_json::Value = serde_json::from_slice(
        &bytes(
            send(
                &h.admin(),
                get("/api/dist?by=region&days=30", Some(&cookie)),
            )
            .await,
        )
        .await,
    )
    .unwrap();
    assert_eq!(dist["rows"][0]["key"], "浙江省");
    assert_eq!(dist["total"], 3);
    let daily: serde_json::Value = serde_json::from_slice(
        &bytes(send(&h.admin(), get("/api/daily?days=7", Some(&cookie))).await).await,
    )
    .unwrap();
    assert_eq!(daily.as_array().unwrap().len(), 7);
    assert_eq!(daily[6]["dau"], 3);

    let full = id(2);
    let page = bytes(
        send(
            &h.admin(),
            get("/api/devices?prefix=00000002", Some(&cookie)),
        )
        .await,
    )
    .await;
    let page: serde_json::Value = serde_json::from_slice(&page).unwrap();
    assert_eq!(page["total"], 1);
    assert_eq!(page["rows"][0]["id"], "00000002");
    let csv = bytes(send(&h.admin(), get("/api/devices.csv", Some(&cookie))).await).await;
    let csv = String::from_utf8(csv.to_vec()).unwrap();
    assert_eq!(csv.lines().count(), 4);
    for text in [&csv, &page.to_string()] {
        assert!(!text.contains(&full), "the full install id is never shown");
    }
    assert_eq!(
        send(&h.admin(), get("/api/devices?prefix=%25", Some(&cookie)))
            .await
            .status(),
        400,
        "a prefix of hex digits only"
    );
}

#[tokio::test]
async fn a_deletion_needs_the_full_id_and_the_csrf_token() {
    let h = harness();
    assert_eq!(
        send(&h.reports(), report(&h, 1, "start")).await.status(),
        204
    );
    let (cookie, csrf) = login(&h).await;
    let delete = |id: &str, token: Option<&str>| {
        let mut builder =
            Request::post(format!("/api/devices/{id}/delete")).header("cookie", &cookie);
        if let Some(token) = token {
            builder = builder.header("x-csrf-token", token);
        }
        builder.body(Body::empty()).unwrap()
    };
    assert_eq!(send(&h.admin(), delete(&id(1), None)).await.status(), 403);
    assert_eq!(
        send(&h.admin(), delete(&id(1), Some("forged")))
            .await
            .status(),
        403
    );
    assert_eq!(
        send(&h.admin(), delete("00000001", Some(&csrf)))
            .await
            .status(),
        400,
        "a prefix is not enough"
    );
    assert_eq!(count(&h, "SELECT COUNT(*) FROM devices"), 1);
    assert_eq!(
        send(&h.admin(), delete(&id(1), Some(&csrf))).await.status(),
        204
    );
    assert_eq!(count(&h, "SELECT COUNT(*) FROM devices"), 0);
    assert_eq!(count(&h, "SELECT COUNT(*) FROM device_days"), 0);
    assert_eq!(
        send(&h.admin(), delete(&id(1), Some(&csrf))).await.status(),
        404
    );
    let anonymous = Request::post(format!("/api/devices/{}/delete", id(1)))
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&h.admin(), anonymous).await.status(), 401);
}

#[tokio::test]
async fn logging_out_ends_the_session() {
    let h = harness();
    let (cookie, csrf) = login(&h).await;
    let out = Request::post("/logout")
        .header("cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    let response = send(&h.admin(), out).await;
    assert_eq!(response.status(), 303);
    assert!(
        response.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .contains("Max-Age=0")
    );
    assert_eq!(
        send(&h.admin(), get("/api/summary", Some(&cookie)))
            .await
            .status(),
        401
    );
}

/// Logins sent all at once, from `n` threads released together; their answers.
fn at_once(admin: &Arc<Admin>, n: usize, now: i64) -> Vec<Login> {
    let barrier = Arc::new(Barrier::new(n));
    let threads: Vec<_> = (0..n)
        .map(|_| {
            let (admin, barrier) = (admin.clone(), barrier.clone());
            thread::spawn(move || {
                barrier.wait();
                admin.login("wrong", "000000", now)
            })
        })
        .collect();
    threads
        .into_iter()
        .map(|thread| thread.join().unwrap())
        .collect()
}

#[test]
fn logins_sent_at_once_are_checked_one_at_a_time_and_the_lockout_holds() {
    // A hash slow enough (1 MiB, the server's own is 19 MiB) for the logins to overlap.
    let params = Params::new(1024, 1, 1, None).unwrap();
    let salt = SaltString::encode_b64(b"winer-stats-test").unwrap();
    let password_hash = Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password(PASSWORD.as_bytes(), &salt)
        .unwrap()
        .to_string();
    let admin = Arc::new(Admin::new(AdminSecrets {
        password_hash,
        totp: TOTP.to_vec(),
    }));
    let burst = at_once(&admin, 20, NOW);
    let wrong = burst
        .iter()
        .filter(|answer| **answer == Login::Wrong)
        .count();
    // One check at a time, the fifth failure locks: four "wrong" answers at most, however many
    // logins came at once, and so no more than five guesses before the lock.
    assert!(
        wrong < FAILURES as usize,
        "{wrong} logins were checked at once"
    );
    // Locked (or still being checked): no login of a second burst is checked.
    while !matches!(admin.login("wrong", "000000", NOW), Login::Locked(_)) {}
    assert!(
        at_once(&admin, 20, NOW + 1)
            .iter()
            .all(|answer| matches!(answer, Login::Locked(_))),
        "nothing is checked while the login is locked"
    );
}
