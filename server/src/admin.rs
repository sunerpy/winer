//! The owner's dashboard, on its own listener (127.0.0.1:8081, reached through Caddy's admin host
//! or an SSH tunnel): a password (argon2id) and a TOTP code, a session cookie
//! (`HttpOnly; Secure; SameSite=Strict`, 12 hours), read-only views, and one deletion by the full
//! install id a user sent by e-mail, behind a CSRF token. Five failed logins in a row lock the login
//! for 15 minutes, for everyone: no address is kept to lock one alone. One login is checked at a
//! time (an argon2id check takes 19 MiB); one that comes meanwhile is answered 429 unchecked.
//! Nothing here knows an IP.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, TryLockError},
};

use argon2::{Argon2, PasswordHash, PasswordVerifier as _};
use axum::{
    Form, Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use ring::{digest, rand::SecureRandom as _};
use serde::Deserialize;

use crate::{
    App,
    clock::{day_number, day_text},
    config::AdminSecrets,
    db::{self, By, DeviceFilter, Narrow},
    totp,
};

pub const COOKIE: &str = "winer_admin";
pub const SESSION_SECS: i64 = 12 * 3600;
pub const FAILURES: u32 = 5;
pub const LOCK_SECS: i64 = 15 * 60;
pub const CSRF_HEADER: &str = "x-csrf-token";

const LOGIN_HTML: &str = include_str!("../assets/login.html");
const DASHBOARD_HTML: &str = include_str!("../assets/dashboard.html");
const DASHBOARD_JS: &str = include_str!("../assets/dashboard.js");
const ADMIN_CSS: &str = include_str!("../assets/admin.css");

struct Session {
    expires: i64,
    csrf: String,
}

#[derive(Default)]
struct Guard {
    /// Failed logins in a row.
    failures: u32,
    locked_until: i64,
    /// The TOTP step last used: a code is taken once.
    last_step: i64,
}

pub struct Admin {
    secrets: AdminSecrets,
    /// By the SHA-256 of their token: the token itself lives in the cookie alone.
    sessions: Mutex<HashMap<String, Session>>,
    guard: Mutex<Guard>,
    /// Held while a password and a code are checked: logins sent at once neither run the
    /// process out of memory (19 MiB each) nor get more guesses past the lockout.
    checking: Mutex<()>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 32 random bytes as hex.
fn token() -> String {
    let mut bytes = [0u8; 32];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .expect("the system has randomness");
    winer_telemetry::config::encode_hex(&bytes)
}

fn hash(token: &str) -> String {
    winer_telemetry::config::encode_hex(digest::digest(&digest::SHA256, token.as_bytes()).as_ref())
}

/// How a login went.
#[derive(Debug, PartialEq, Eq)]
pub enum Login {
    /// The session's token, for the cookie.
    Ok(String),
    Wrong,
    /// Locked until this time.
    Locked(i64),
    /// Another login is being checked: this one was not.
    Busy,
}

impl Admin {
    pub fn new(secrets: AdminSecrets) -> Self {
        Self {
            secrets,
            sessions: Mutex::new(HashMap::new()),
            guard: Mutex::new(Guard::default()),
            checking: Mutex::new(()),
        }
    }

    fn locked(&self, now: i64) -> Option<i64> {
        let guard = lock(&self.guard);
        (guard.locked_until > now).then_some(guard.locked_until)
    }

    /// Checks a password and a code at `now`, unless another login is being checked.
    pub fn login(&self, password: &str, code: &str, now: i64) -> Login {
        if let Some(until) = self.locked(now) {
            return Login::Locked(until);
        }
        let _checking = match self.checking.try_lock() {
            Ok(checking) => checking,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return Login::Busy,
        };
        // The check before this one may have locked the login.
        if let Some(until) = self.locked(now) {
            return Login::Locked(until);
        }
        let password_ok = PasswordHash::new(&self.secrets.password_hash).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(password.as_bytes(), &hash)
                .is_ok()
        });
        let step = totp::verify(&self.secrets.totp, code, now);
        let mut guard = lock(&self.guard);
        match step {
            Some(step) if password_ok && step > guard.last_step => {
                guard.failures = 0;
                guard.last_step = step;
                drop(guard);
                let token = token();
                let mut sessions = lock(&self.sessions);
                sessions.retain(|_, session| session.expires > now);
                sessions.insert(
                    hash(&token),
                    Session {
                        expires: now + SESSION_SECS,
                        csrf: token_csrf(),
                    },
                );
                Login::Ok(token)
            }
            _ => {
                guard.failures += 1;
                if guard.failures >= FAILURES {
                    guard.failures = 0;
                    guard.locked_until = now + LOCK_SECS;
                    tracing::warn!(
                        "five failed admin logins in a row: the login is locked for 15 minutes"
                    );
                    return Login::Locked(guard.locked_until);
                }
                Login::Wrong
            }
        }
    }

    /// The CSRF token of the session `cookie` names, if it is live at `now`.
    fn session(&self, headers: &HeaderMap, now: i64) -> Option<String> {
        let token = cookie(headers)?;
        let sessions = lock(&self.sessions);
        let session = sessions.get(&hash(&token))?;
        (session.expires > now).then(|| session.csrf.clone())
    }

    fn logout(&self, headers: &HeaderMap) {
        if let Some(token) = cookie(headers) {
            lock(&self.sessions).remove(&hash(&token));
        }
    }
}

fn token_csrf() -> String {
    token()
}

/// The session token in the request's cookies.
fn cookie(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, value)| value.to_owned())
        .filter(|value| value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub fn session_cookie(token: &str) -> String {
    format!("{COOKIE}={token}; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age={SESSION_SECS}")
}

fn cleared_cookie() -> String {
    format!("{COOKIE}=; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=0")
}

pub fn router(app: Arc<App>) -> Router {
    Router::new()
        .route("/login", get(login_page).post(login))
        .route("/logout", post(logout))
        .route("/", get(dashboard))
        .route(
            "/assets/admin.css",
            get(|| async { asset(ADMIN_CSS, "text/css; charset=utf-8") }),
        )
        .route(
            "/assets/dashboard.js",
            get(|| async { asset(DASHBOARD_JS, "text/javascript; charset=utf-8") }),
        )
        .route("/api/summary", get(summary))
        .route("/api/online", get(online))
        .route("/api/daily", get(daily))
        .route("/api/dist", get(dist))
        .route("/api/devices", get(devices))
        .route("/api/devices.csv", get(devices_csv))
        .route("/api/devices/{id}/delete", post(delete_device))
        .layer(middleware::map_response(security_headers))
        .with_state(app)
}

/// No external asset, no frame, no referrer, nothing cached.
async fn security_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    for (name, value) in [
        (
            "content-security-policy",
            "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'",
        ),
        ("x-frame-options", "DENY"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("cache-control", "no-store"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

fn asset(body: &'static str, kind: &'static str) -> Response {
    ([(header::CONTENT_TYPE, kind)], body).into_response()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn login_html(message: &str) -> Html<String> {
    Html(LOGIN_HTML.replace("{{message}}", &escape(message)))
}

async fn login_page() -> Response {
    login_html("").into_response()
}

#[derive(Deserialize)]
struct LoginForm {
    password: String,
    code: String,
}

async fn login(State(app): State<Arc<App>>, Form(form): Form<LoginForm>) -> Response {
    let now = app.clock.now();
    let answer = {
        let app = app.clone();
        tokio::task::spawn_blocking(move || app.admin.login(&form.password, &form.code, now)).await
    };
    match answer {
        Ok(Login::Ok(token)) => {
            let mut response = Redirect::to("/").into_response();
            if let Ok(value) = HeaderValue::from_str(&session_cookie(&token)) {
                response.headers_mut().insert(header::SET_COOKIE, value);
            }
            response
        }
        Ok(Login::Locked(_)) => (
            StatusCode::TOO_MANY_REQUESTS,
            login_html("连续失败 5 次，登录已锁定 15 分钟。"),
        )
            .into_response(),
        Ok(Login::Busy) => (
            StatusCode::TOO_MANY_REQUESTS,
            login_html("正在核对另一次登录，请过几秒再试。"),
        )
            .into_response(),
        Ok(Login::Wrong) | Err(_) => {
            (StatusCode::UNAUTHORIZED, login_html("密码或验证码不对。")).into_response()
        }
    }
}

/// The CSRF token in `X-CSRF-Token` matches the session's.
fn csrf_ok(headers: &HeaderMap, expected: &str) -> bool {
    headers
        .get(CSRF_HEADER)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|given| totp::same(given.as_bytes(), expected.as_bytes()))
}

async fn logout(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    let now = app.clock.now();
    let Some(csrf) = app.admin.session(&headers, now) else {
        return Redirect::to("/login").into_response();
    };
    if !csrf_ok(&headers, &csrf) {
        return StatusCode::FORBIDDEN.into_response();
    }
    app.admin.logout(&headers);
    let mut response = Redirect::to("/login").into_response();
    if let Ok(value) = HeaderValue::from_str(&cleared_cookie()) {
        response.headers_mut().insert(header::SET_COOKIE, value);
    }
    response
}

async fn dashboard(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    match app.admin.session(&headers, app.clock.now()) {
        Some(csrf) => Html(DASHBOARD_HTML.replace("{{csrf}}", &csrf)).into_response(),
        None => Redirect::to("/login").into_response(),
    }
}

/// The API's answer without a session.
fn signed_out() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": "signedOut" })),
    )
        .into_response()
}

fn failed(error: rusqlite::Error) -> Response {
    tracing::error!(%error, "a dashboard query failed");
    StatusCode::INTERNAL_SERVER_ERROR.into_response()
}

/// `''` is no filter.
fn given(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

macro_rules! session_or_401 {
    ($app:expr, $headers:expr) => {
        if $app.admin.session(&$headers, $app.clock.now()).is_none() {
            return signed_out();
        }
    };
}

async fn summary(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    session_or_401!(app, headers);
    app.rejects.flush(&app.db).await;
    let now = app.clock.now();
    let (path, backups) = (app.db.path().to_owned(), app.backups.clone());
    let mut quarantined: Vec<String> = app.quarantine.iter().cloned().collect();
    quarantined.sort();
    match app
        .db
        .call(move |conn| db::summary(conn, now, &path, &backups))
        .await
    {
        Ok(summary) => Json(serde_json::json!({
            "summary": summary,
            "quarantined": quarantined,
            "today": day_text(day_number(now)),
        }))
        .into_response(),
        Err(error) => failed(error),
    }
}

#[derive(Deserialize)]
struct OnlineQuery {
    hours: Option<i64>,
}

async fn online(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<OnlineQuery>,
) -> Response {
    session_or_401!(app, headers);
    let now = app.clock.now();
    let hours = query.hours.unwrap_or(24).clamp(1, 168);
    match app
        .db
        .call(move |conn| db::online_samples(conn, now, hours))
        .await
    {
        Ok(samples) => Json(samples).into_response(),
        Err(error) => failed(error),
    }
}

#[derive(Deserialize)]
struct TrendQuery {
    days: Option<i64>,
    by: Option<String>,
    version: Option<String>,
    os: Option<String>,
}

impl TrendQuery {
    fn narrow(&self) -> Narrow {
        Narrow {
            version: given(self.version.clone()),
            os: given(self.os.clone()),
        }
    }
}

async fn daily(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<TrendQuery>,
) -> Response {
    session_or_401!(app, headers);
    let now = app.clock.now();
    let days = query.days.unwrap_or(30).clamp(1, 365);
    let narrow = query.narrow();
    match app
        .db
        .call(move |conn| db::daily_series(conn, now, days, &narrow))
        .await
    {
        Ok(series) => Json(series).into_response(),
        Err(error) => failed(error),
    }
}

async fn dist(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<TrendQuery>,
) -> Response {
    session_or_401!(app, headers);
    let Some(by) = query.by.as_deref().and_then(By::parse) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let now = app.clock.now();
    let days = query.days.unwrap_or(30).clamp(1, 365);
    let narrow = query.narrow();
    match app
        .db
        .call(move |conn| db::distribution(conn, now, days, by, &narrow))
        .await
    {
        Ok(dist) => Json(dist).into_response(),
        Err(error) => failed(error),
    }
}

#[derive(Deserialize)]
struct DevicesQuery {
    prefix: Option<String>,
    status: Option<String>,
    version: Option<String>,
    os: Option<String>,
    region: Option<String>,
    since: Option<String>,
    page: Option<i64>,
}

impl DevicesQuery {
    /// The filter, or `None` for a prefix that is not up to eight hex digits.
    fn filter(self) -> Option<(DeviceFilter, i64)> {
        let prefix = given(self.prefix).map(|prefix| prefix.to_ascii_lowercase());
        if prefix.as_ref().is_some_and(|prefix| {
            prefix.len() > 8 || !prefix.bytes().all(|b| b.is_ascii_hexdigit())
        }) {
            return None;
        }
        Some((
            DeviceFilter {
                prefix,
                status: given(self.status),
                version: given(self.version),
                os: given(self.os),
                region: given(self.region),
                since: given(self.since),
            },
            self.page.unwrap_or(1).clamp(1, 100_000),
        ))
    }
}

async fn devices(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<DevicesQuery>,
) -> Response {
    session_or_401!(app, headers);
    let Some((filter, page)) = query.filter() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let now = app.clock.now();
    match app
        .db
        .call(move |conn| db::devices(conn, now, &filter, page))
        .await
    {
        Ok(page) => Json(page).into_response(),
        Err(error) => failed(error),
    }
}

/// A CSV cell: quoted, and a leading `=`, `+`, `-` or `@` defused for spreadsheets.
fn cell(value: &str) -> String {
    let value = if value.starts_with(['=', '+', '-', '@']) {
        format!("'{value}")
    } else {
        value.to_owned()
    };
    format!("\"{}\"", value.replace('"', "\"\""))
}

fn beijing(ts: i64) -> String {
    let local = ts + 8 * 3600;
    let seconds = local.rem_euclid(86_400);
    format!(
        "{} {:02}:{:02}",
        day_text(day_number(ts)),
        seconds / 3600,
        seconds % 3600 / 60
    )
}

async fn devices_csv(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<DevicesQuery>,
) -> Response {
    session_or_401!(app, headers);
    let Some((filter, _)) = query.filter() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let now = app.clock.now();
    match app
        .db
        .call(move |conn| db::devices_all(conn, now, &filter))
        .await
    {
        Ok(rows) => {
            let mut csv = String::from(
                "id_prefix,version,os,region,lang,os_lang,client,first_seen,last_seen,last_event,beats,suspect,online\n",
            );
            for row in rows {
                let fields = [
                    cell(&row.id),
                    cell(&row.version),
                    cell(&row.os),
                    cell(&row.region),
                    cell(&row.lang),
                    cell(&row.os_lang),
                    u8::from(row.client).to_string(),
                    cell(&beijing(row.first_seen)),
                    cell(&beijing(row.last_seen)),
                    cell(&row.last_event),
                    row.beats.to_string(),
                    u8::from(row.suspect).to_string(),
                    u8::from(row.online).to_string(),
                ];
                csv.push_str(&fields.join(","));
                csv.push('\n');
            }
            let name = format!(
                "attachment; filename=\"winer-devices-{}.csv\"",
                day_text(day_number(now))
            );
            let mut response =
                ([(header::CONTENT_TYPE, "text/csv; charset=utf-8")], csv).into_response();
            if let Ok(value) = HeaderValue::from_str(&name) {
                response
                    .headers_mut()
                    .insert(header::CONTENT_DISPOSITION, value);
            }
            response
        }
        Err(error) => failed(error),
    }
}

/// A deletion a user asked for by e-mail, by the full install id the admin typed in.
async fn delete_device(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let Some(csrf) = app.admin.session(&headers, app.clock.now()) else {
        return signed_out();
    };
    if !csrf_ok(&headers, &csrf) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let id = id.trim().to_ascii_lowercase();
    if !winer_telemetry::valid_id(&id) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match app.db.call(move |conn| db::delete_device(conn, &id)).await {
        Ok(true) => {
            tracing::info!("a device's records were deleted on its user's request");
            StatusCode::NO_CONTENT.into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(error) => failed(error),
    }
}
