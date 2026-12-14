//! No IP reaches the disk or a log line: traffic of every kind from the test client's address
//! (accepted, refused, limited, a lockout, a deletion, the daily job and its backup), then the
//! database, its WAL, the backup, every log line and every response body are searched for the
//! address, in text and as its four bytes. The WAL is searched before the deletion too, while it
//! holds every frame the traffic wrote: a deletion and the daily job empty it.

mod common;

use std::{
    io::Write,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
};

use axum::{body::Body, http::Request};
use common::*;

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Every form of `ip` a file might hold it in.
fn forms(ip: Ipv4Addr) -> Vec<Vec<u8>> {
    let bits = u32::from(ip);
    vec![
        ip.to_string().into_bytes(),
        bits.to_string().into_bytes(),
        ip.octets().to_vec(),
        bits.to_le_bytes().to_vec(),
        format!("{bits:08x}").into_bytes(),
    ]
}

fn holds(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[tokio::test]
async fn no_ip_is_written_to_the_database_a_backup_or_a_log() {
    let captured = Captured::default();
    let writer = captured.clone();
    tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .init();

    let h = harness();
    let mut bodies = Vec::new();
    // Accepted reports, and every kind of refusal from the same address.
    for n in 0..30 {
        let response = send(&h.reports(), report(&h, n, "start")).await;
        bodies.push(bytes(response).await);
    }
    let mut forged = Signed::new(body(&id(1), "beat", VERSION), h.now());
    forged.master = [7; 32];
    bodies.push(bytes(send(&h.reports(), forged.request()).await).await);
    bodies.push(
        bytes(
            send(
                &h.reports(),
                Signed::new(body(&id(1), "beat", VERSION), h.now() - 900).request(),
            )
            .await,
        )
        .await,
    );
    let replay = Signed::new(body(&id(40), "start", VERSION), h.now());
    bodies.push(bytes(send(&h.reports(), replay.request()).await).await);
    bodies.push(bytes(send(&h.reports(), replay.request()).await).await);
    let mut bad = Signed::new(body(&id(41), "start", VERSION), h.now());
    bad.client_ip = Some(format!("{CLIENT_IP}x"));
    bodies.push(bytes(send(&h.reports(), bad.request()).await).await);
    for n in 0..300 {
        let response = send(&h.reports(), report(&h, 100 + n, "stop")).await;
        if n == 299 {
            assert_eq!(response.status(), 429, "the limit was reached");
        }
        bodies.push(bytes(response).await);
    }
    // The dashboard: a lockout, a login, every read, a deletion.
    for _ in 0..5 {
        let wrong = Request::post("/login")
            .header("content-type", "application/x-www-form-urlencoded")
            .header("x-forwarded-for", CLIENT_IP)
            .body(Body::from("password=wrong&code=000000"))
            .unwrap();
        bodies.push(bytes(send(&h.admin(), wrong).await).await);
    }
    h.clock.advance(winer_stats::admin::LOCK_SECS);
    let (cookie, csrf) = login(&h).await;
    for path in [
        "/",
        "/api/summary",
        "/api/online",
        "/api/daily",
        "/api/dist?by=region",
        "/api/devices",
        "/api/devices.csv",
    ] {
        let response = send(
            &h.admin(),
            Request::get(path)
                .header("cookie", &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
        bodies.push(bytes(response).await);
    }
    let ip: Ipv4Addr = CLIENT_IP.parse().unwrap();
    let wal = std::path::PathBuf::from(format!("{}-wal", h.app.db.path().display()));
    let frames = std::fs::read(&wal).unwrap();
    assert!(!frames.is_empty(), "the traffic is in the WAL");
    for form in forms(ip) {
        assert!(!holds(&frames, &form), "the WAL holds {form:?}");
    }
    let delete = Request::post(format!("/api/devices/{}/delete", id(3)))
        .header("cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&h.admin(), delete).await.status(), 204);
    // The day ends: figures, deletions, the backup.
    h.app.rejects.flush(&h.app.db).await;
    winer_stats::db::sample_online(&h.app.db.lock(), h.now()).unwrap();
    let report = h.app.daily().await.unwrap();
    let backup = report.backup.expect("a backup was written");

    let files = [h.app.db.path().to_owned(), backup, wal.clone()];
    for file in files.iter().filter(|file| file.exists()) {
        let data = std::fs::read(file).unwrap();
        assert!(
            !data.is_empty() || *file == wal,
            "{} is empty",
            file.display()
        );
        for form in forms(ip) {
            assert!(!holds(&data, &form), "{} holds {form:?}", file.display());
        }
    }
    let logs = captured.0.lock().unwrap().clone();
    assert!(!logs.is_empty(), "the server logged something to search");
    for form in forms(ip) {
        assert!(
            !holds(&logs, &form),
            "a log line holds {form:?}:\n{}",
            String::from_utf8_lossy(&logs)
        );
    }
    for body in &bodies {
        assert!(
            !holds(body, CLIENT_IP.as_bytes()),
            "a response holds the address"
        );
    }
    // The limits let go of it within ten minutes.
    let later = h.now() + winer_stats::limits::IP_HOLD;
    h.app.limits.sweep(later);
    assert_eq!(h.app.limits.ips_held(), 0);
}
