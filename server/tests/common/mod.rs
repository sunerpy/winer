//! A server in a temporary directory, on a clock the test sets, with a known master, an admin
//! password and TOTP secret, and a tiny IP database; and signed requests to it.
#![allow(dead_code, unreachable_pub)]

use std::{
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
};

use argon2::{Algorithm, Argon2, Params, PasswordHasher as _, Version, password_hash::SaltString};
use axum::{
    Router,
    body::{Body, Bytes},
    extract::connect_info::MockConnectInfo,
    http::{Request, Response},
};
use http_body_util::BodyExt as _;
use tower::ServiceExt as _;
use winer_stats::{
    App, admin,
    clock::ManualClock,
    config::{AdminSecrets, Master},
    db::Db,
    ip2region::{Xdb, build},
    limits::Limits,
    rejects::Rejects,
    report,
};
use winer_telemetry::{METHOD, PATH, derive_key_labelled, header, sign};

pub const MASTER: [u8; 32] = [0x42; 32];
pub const NOW: i64 = 1_797_072_120;
/// The test client's address (TEST-NET-3): it must never be found on disk or in a log.
pub const CLIENT_IP: &str = "203.0.113.77";
pub const PASSWORD: &str = "correct horse battery staple";
pub const TOTP: &[u8] = b"12345678901234567890";
pub const VERSION: &str = "0.0.28";

pub struct Harness {
    pub dir: tempfile::TempDir,
    pub clock: Arc<ManualClock>,
    pub app: Arc<App>,
}

/// A cheap argon2id hash, so the tests do not spend seconds on it; the server verifies with the
/// parameters the hash names.
pub fn password_hash(password: &str) -> String {
    let params = Params::new(64, 1, 1, None).unwrap();
    let salt = SaltString::encode_b64(b"winer-stats-test").unwrap();
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password(password.as_bytes(), &salt)
        .unwrap()
        .to_string()
}

pub fn harness_with(quarantine: &[&str], masters: Vec<Master>) -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(ManualClock::new(NOW));
    let db = Db::open(&dir.path().join("stats.db")).unwrap();
    let regions = Xdb::from_bytes(build(&[
        (
            Ipv4Addr::new(203, 0, 113, 0),
            Ipv4Addr::new(203, 0, 113, 255),
            "中国|浙江省|杭州市|电信|CN",
        ),
        (
            Ipv4Addr::new(198, 51, 100, 0),
            Ipv4Addr::new(198, 51, 100, 255),
            "United States|0|0|0|US",
        ),
    ]))
    .unwrap();
    let app = Arc::new(App {
        clock: clock.clone(),
        db,
        masters,
        quarantine: quarantine.iter().map(|v| (*v).to_owned()).collect(),
        limits: Limits::default(),
        regions: Some(regions),
        rejects: Rejects::default(),
        admin: admin::Admin::new(AdminSecrets {
            password_hash: password_hash(PASSWORD),
            totp: TOTP.to_vec(),
        }),
        backups: dir.path().join("backups"),
    });
    Harness { dir, clock, app }
}

pub fn harness() -> Harness {
    harness_with(
        &[],
        vec![Master {
            label: String::new(),
            bytes: MASTER,
            from: None,
            until: None,
        }],
    )
}

impl Harness {
    pub fn now(&self) -> i64 {
        winer_stats::clock::Clock::now(&*self.clock)
    }

    /// The report listener, its peer 127.0.0.1 as Caddy's always is.
    pub fn reports(&self) -> Router {
        self.reports_from(SocketAddr::from(([127, 0, 0, 1], 40_000)))
    }

    pub fn reports_from(&self, peer: SocketAddr) -> Router {
        report::router(self.app.clone()).layer(MockConnectInfo(peer))
    }

    pub fn admin(&self) -> Router {
        admin::router(self.app.clone())
    }
}

/// A random-looking install id of the test's own, `n` telling ids apart.
pub fn id(n: u32) -> String {
    format!("{n:08x}-5b1d-4c8e-9a0f-3e6b2d1c41d8")
}

pub fn body(id: &str, event: &str, version: &str) -> String {
    format!(
        r#"{{"id":"{id}","event":"{event}","version":"{version}","os":"10.0.26100","lang":"zh-CN","osLang":"zh-CN","client":true}}"#
    )
}

/// A unique nonce per call.
pub fn nonce() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!("{:032x}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// What a request carries; [`Signed::request`] makes it.
pub struct Signed {
    pub body: String,
    pub version: String,
    pub time: i64,
    pub nonce: String,
    pub label: Option<String>,
    pub master: [u8; 32],
    pub client_ip: Option<String>,
    pub extra: Vec<(String, String)>,
    pub signature: Option<String>,
}

impl Signed {
    pub fn new(body: String, time: i64) -> Self {
        Self {
            body,
            version: VERSION.to_owned(),
            time,
            nonce: nonce(),
            label: None,
            master: MASTER,
            client_ip: Some(CLIENT_IP.to_owned()),
            extra: Vec::new(),
            signature: None,
        }
    }

    pub fn request(&self) -> Request<Body> {
        let key = derive_key_labelled(&self.master, self.label.as_deref(), &self.version);
        let signature = self.signature.clone().unwrap_or_else(|| {
            sign(
                &key,
                METHOD,
                PATH,
                self.time,
                &self.nonce,
                self.body.as_bytes(),
            )
        });
        let mut builder = Request::post(PATH)
            .header("content-type", "application/json")
            .header(header::VERSION, &self.version)
            .header(header::TIME, self.time.to_string())
            .header(header::NONCE, &self.nonce)
            .header(header::SIGNATURE, signature);
        if let Some(ip) = &self.client_ip {
            builder = builder.header(header::CLIENT_IP, ip);
        }
        for (name, value) in &self.extra {
            builder = builder.header(name, value);
        }
        builder.body(Body::from(self.body.clone())).unwrap()
    }
}

/// A report of install id `n` at the harness's time.
pub fn report(h: &Harness, n: u32, event: &str) -> Request<Body> {
    Signed::new(body(&id(n), event, VERSION), h.now()).request()
}

pub async fn send(router: &Router, request: Request<Body>) -> Response<Body> {
    router.clone().oneshot(request).await.unwrap()
}

pub async fn bytes(response: Response<Body>) -> Bytes {
    response.into_body().collect().await.unwrap().to_bytes()
}

pub fn count(h: &Harness, sql: &str) -> i64 {
    h.app
        .db
        .lock()
        .query_row(sql, [], |row| row.get(0))
        .unwrap()
}

/// Logs in and returns the cookie header and the CSRF token.
pub async fn login(h: &Harness) -> (String, String) {
    let code = format!(
        "{:06}",
        winer_stats::totp::code(TOTP, (h.now() / 30) as u64)
    );
    let form = format!("password={}&code={code}", PASSWORD.replace(' ', "+"));
    let response = send(
        &h.admin(),
        Request::post("/login")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(form))
            .unwrap(),
    )
    .await;
    assert_eq!(response.status(), 303, "logged in");
    let set = response.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .to_owned();
    let cookie = set.split(';').next().unwrap().to_owned();
    let page = send(
        &h.admin(),
        Request::get("/")
            .header("cookie", &cookie)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    let html = String::from_utf8(bytes(page).await.to_vec()).unwrap();
    let csrf = html
        .split(r#"name="csrf-token" content=""#)
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap()
        .to_owned();
    (cookie, csrf)
}
