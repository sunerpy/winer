//! The experimental WeGame source's window and login (设置 › 实验功能 › WeGame 生涯数据, off by
//! default; the requests are the core's, `winer_core::wegame`). The user logs in on WeGame's own 战绩
//! page in a window of winer's (`wegame`), with QQ's or WeChat's code; winer never sees a password,
//! and never reads a login another program keeps. The page stays loaded, hidden, while the feature
//! is on and until a logout (登录 WeGame opens it again), so that its own scripts keep the login
//! fresh, and each of the core's requests reads the
//! window's cookies for WeGame's API as it goes ([`WebviewSession`]): winer writes nothing of them
//! anywhere itself, nor logs them. It gives WeGame's session cookies an expiry ([`KEEP`]), so that
//! WebView2 keeps the login in the window's folder across a restart.
//!
//! The window keeps its own WebView folder, apart from the main window's, and starts without the QA
//! build's DevTools port, which so cannot reach it. It is in no capability: tauri 2.11.1 on holds
//! every IPC call of a remote page to the ACL, so WeGame's page can call none of winer's commands
//! (tauri still injects `__TAURI_INTERNALS__`, so the page can tell it runs in tauri). It goes only
//! to WeGame's, QQ's and their CDNs' pages, and opens no other window.
//!
//! Each login gets a folder of its own (`wegame\session-<ms>`, named by the file `wegame\current`):
//! the window only ever opens the one `current` names, or a new one, and always a new one after a
//! logout in the same run. Logging out (or turning the feature off, or starting with it off) stops
//! the requests, takes the window away, removes `current` and then every folder; a folder WebView2
//! still holds stays where it is, is never loaded again, and goes at a later start. A `current`
//! that cannot be removed counts as the login's data not gone, and the folder it names, if that
//! stays too, is marked as ended so that `current` is not followed to it again.

use std::{
    collections::hash_map::DefaultHasher,
    fs,
    future::Future,
    hash::{Hash as _, Hasher as _},
    io,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use tauri::{
    AppHandle, Manager, Runtime, Url, WebviewUrl, WebviewWindowBuilder,
    webview::{Cookie, NewWindowResponse, cookie::Expiration},
};
use tracing::{info, warn};
use winer_core::{
    Service,
    settings::Language,
    view::WegameStatus,
    wegame::{API_URL, HOME_PAGE, STATS_PAGE, WegameCheck, WegameSession},
};

use crate::window;

/// The window's label.
pub(crate) const LABEL: &str = "wegame";
/// Under the app's local data: the window's WebView folders.
pub(crate) const ROOT: &str = "wegame";
/// The file naming the folder in use.
const CURRENT: &str = "current";
const SESSION: &str = "session-";
/// In a login's folder: the login ended while `current`, naming it, could not be removed, so
/// `current` is not followed to it again, in this run or a later one.
const ENDED: &str = "ended";
/// How often the window's cookies are looked at while the user logs in.
const POLL: Duration = Duration::from_secs(2);
/// A login whose check got no answer (a network error, say) is checked again after this, unless
/// its cookies change first.
const RECHECK: Duration = Duration::from_secs(30);
/// The checks each 登录 WeGame makes at most, each one search WeGame answers. The page's own
/// cookies changing as it loads can cost one or two before the code is scanned.
const CHECKS: u32 = 5;
/// How long the stats page loads before a login is checked there.
const SETTLE: Duration = Duration::from_secs(5);
/// A folder in use is tried again this often, this long, as the window's WebView goes.
const REMOVE_RETRY: Duration = Duration::from_millis(500);
const REMOVE_FOR: Duration = Duration::from_secs(10);
/// How long a login winer finds in the window is kept on disk from then: WeGame's login cookies
/// are session cookies, which WebView2 never writes down (an `Expires` of -1), so that they went
/// as winer restarted, elevated, a minute into a login, the client running elevated (the owner's
/// PC, 2026-12-08). The owner chose 30 days; WeGame still decides how long the login works.
#[cfg_attr(not(windows), allow(dead_code))]
const KEEP: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How often the window's cookies are looked at to keep, while it is there: WeGame's page may set
/// a cookie again as a session cookie between two lookups, which would go with a restart.
const KEEP_EVERY: Duration = Duration::from_secs(30);
/// The hosts (and their subdomains) the window goes to: WeGame's, QQ's login and checks, and the
/// CDNs their pages load from.
const HOSTS: [&str; 5] = [
    "wegame.com.cn",
    "qq.com",
    "gtimg.com",
    "gtimg.cn",
    "qpic.cn",
];

/// What a change of the feature's switch does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// The feature came on: the window is made, hidden, and the login it holds read.
    Open,
    /// It went off: as logging out.
    Close,
    Nothing,
}

/// What the switch going to `now` does, the last value acted on being `last` (`None` before the
/// first, as winer starts).
pub(crate) fn transition(last: Option<bool>, now: bool) -> Action {
    match (last, now) {
        (None | Some(false), true) => Action::Open,
        (Some(true), false) => Action::Close,
        _ => Action::Nothing,
    }
}

/// Whether the window may go to `url`.
pub(crate) fn allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str().is_some_and(|host| {
            let host = host.to_ascii_lowercase();
            HOSTS.iter().any(|allowed| {
                host == *allowed
                    || host
                        .strip_suffix(allowed)
                        .is_some_and(|sub| sub.ends_with('.'))
            })
        })
}

/// The cookies' names and values.
pub(crate) fn pairs(cookies: &[Cookie<'_>]) -> Vec<(String, String)> {
    cookies
        .iter()
        .map(|cookie| (cookie.name().to_owned(), cookie.value().to_owned()))
        .collect()
}

/// Whether a cookie the API is sent, of `domain`, a session cookie or not (`session`), is one winer
/// keeps for [`KEEP`]: a session cookie of WeGame's.
pub(crate) fn kept_for(domain: &str, session: bool) -> bool {
    let domain = domain.trim_start_matches('.').to_ascii_lowercase();
    session && (domain == "wegame.com.cn" || domain.ends_with(".wegame.com.cn"))
}

/// When a cookie kept at `now` (seconds since the epoch) expires.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn kept_until(now: f64) -> f64 {
    now + KEEP.as_secs_f64()
}

/// The session cookies of WeGame's that a login in `cookies` (those the API is sent) holds, as a
/// mark that changes as one of them is set again; `None` without a login, or with none of them
/// left to keep.
pub(crate) fn unkept(cookies: &[Cookie<'_>]) -> Option<u64> {
    if !logged_in(&pairs(cookies)) {
        return None;
    }
    let mut left: Vec<(&str, &str, &str)> = cookies
        .iter()
        .filter(|cookie| {
            kept_for(
                cookie.domain().unwrap_or_default(),
                cookie.expires() == Some(Expiration::Session),
            )
        })
        .map(|cookie| {
            (
                cookie.name(),
                cookie.value(),
                cookie.domain().unwrap_or_default(),
            )
        })
        .collect();
    if left.is_empty() {
        return None;
    }
    left.sort_unstable();
    let mut hasher = DefaultHasher::new();
    left.hash(&mut hasher);
    Some(hasher.finish())
}

/// The cookies as a Cookie header.
pub(crate) fn cookie_header(cookies: &[(String, String)]) -> String {
    cookies
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join("; ")
}

/// Whether the cookies hold a login, as WeGame's own `isLogin()` decides: a `tgp_id` other than
/// `"0"`.
pub(crate) fn logged_in(cookies: &[(String, String)]) -> bool {
    cookies
        .iter()
        .any(|(name, value)| name == "tgp_id" && !value.is_empty() && value != "0")
}

/// The last check of the login in the window: its cookies' hash, when, and whether WeGame's answer
/// never came (rather than saying the login is not valid).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Checked {
    pub(crate) hash: u64,
    pub(crate) at: Instant,
    pub(crate) failed: bool,
}

/// Whether a login whose cookies hash to `hash` is to be checked at `now`, after `last`: as its
/// cookies change, or a while after a check that got no answer; the cookies WeGame said were not
/// valid are not asked about again.
pub(crate) fn check_due(last: Option<Checked>, hash: u64, now: Instant) -> bool {
    last.is_none_or(|last| {
        last.hash != hash || (last.failed && now.saturating_duration_since(last.at) >= RECHECK)
    })
}

/// What the login window's watch does after a check that found `check`, the status being
/// `status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    /// The login works: the window hides, logged in.
    LoggedIn,
    /// WeGame's API changed: the window hides; the core's status says why.
    Stop,
    /// Checked, not valid (yet): watched on.
    Again,
    /// Not checked, no client naming the user: watched on, and looked at again next time, no
    /// request having gone.
    Wait,
}

pub(crate) fn next(check: WegameCheck, status: Option<WegameStatus>) -> Next {
    match check {
        WegameCheck::Confirmed => Next::LoggedIn,
        // An expired login's cookie stays (`tgp_id` with it) as the window comes up: only a search
        // tells a new login from it, and that needs the client to name the user.
        WegameCheck::Unchecked if status == Some(WegameStatus::Expired) => Next::Wait,
        WegameCheck::Unchecked => Next::LoggedIn,
        WegameCheck::Incompatible => Next::Stop,
        WegameCheck::Expired | WegameCheck::Failed => Next::Again,
    }
}

/// The pages of WeGame's the window shows: its home page, whose top bar logs in (the 战绩 page has
/// no login of its own), and the 战绩 page, whose scripts keep the login fresh for the API (step 0:
/// every call made from the home page alone answered 8000120).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Home,
    Stats,
    /// Anything else: QQ's or WeChat's login, or a page WeGame went to.
    Other,
}

/// The page `url` is.
pub(crate) fn page_of(url: &Url) -> Page {
    let same = |page: &str| {
        Url::parse(page).is_ok_and(|page| {
            url.scheme() == page.scheme()
                && url.host_str() == page.host_str()
                && url.path() == page.path()
        })
    };
    if same(HOME_PAGE) {
        Page::Home
    } else if same(STATS_PAGE) {
        Page::Stats
    } else {
        Page::Other
    }
}

/// The login cookies' values, hashed: `tgp_*` (`tgp_id`, `tgp_biz_ticket`, …), `puin` and `pkey`,
/// which a new login replaces. The page's other cookies change as it runs.
pub(crate) fn login_signature(cookies: &[(String, String)]) -> u64 {
    let mut login: Vec<&(String, String)> = cookies
        .iter()
        .filter(|(name, _)| name.starts_with("tgp_") || name == "puin" || name == "pkey")
        .collect();
    login.sort();
    let mut hasher = DefaultHasher::new();
    login.hash(&mut hasher);
    hasher.finish()
}

/// Where the window goes after a check that found `check` and came to `step`, on `page`, a login
/// having been made in it since 登录 WeGame (`fresh`); `None`: it stays.
pub(crate) fn move_after(check: WegameCheck, step: Next, page: Page, fresh: bool) -> Option<Page> {
    match step {
        Next::LoggedIn => (page != Page::Stats).then_some(Page::Stats),
        Next::Again if check == WegameCheck::Expired && fresh => Some(match page {
            Page::Stats => Page::Home,
            Page::Home | Page::Other => Page::Stats,
        }),
        Next::Again | Next::Stop | Next::Wait => None,
    }
}

/// A session folder's time, from its name.
fn stamp(name: &str) -> Option<i64> {
    let digits = name.strip_prefix(SESSION)?;
    (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// The folder `current` under `root` names, if it names one of winer's whose login has not ended.
fn current(root: &Path) -> Option<String> {
    let name = fs::read_to_string(root.join(CURRENT)).ok()?;
    let name = name.trim();
    (stamp(name).is_some() && !root.join(name).join(ENDED).exists()).then(|| name.to_owned())
}

/// The session folders under `root`, by name.
fn sessions(root: &Path) -> Vec<String> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
        .filter(|name| stamp(name).is_some())
        .collect()
}

/// The folder the window is to open, under `root`: the one `current` names (unless its login has
/// ended) when `follow`, or else a new one, named past every one there (so one that could not be
/// removed is never opened again), which `current` then names.
pub(crate) fn session_dir(root: &Path, now_ms: i64, follow: bool) -> io::Result<PathBuf> {
    if follow && let Some(name) = current(root) {
        return Ok(root.join(name));
    }
    fs::create_dir_all(root)?;
    let newest = sessions(root).iter().filter_map(|name| stamp(name)).max();
    let stamp = newest.map_or(now_ms, |newest| now_ms.max(newest.saturating_add(1)));
    let name = format!("{SESSION}{stamp}");
    let dir = root.join(&name);
    fs::create_dir_all(&dir)?;
    let written = root.join("current.tmp");
    fs::write(&written, &name)?;
    fs::rename(&written, root.join(CURRENT))?;
    Ok(dir)
}

/// Removes `current`: from now on no folder there is opened again.
pub(crate) fn forget(root: &Path) -> io::Result<()> {
    match fs::remove_file(root.join(CURRENT)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Removes every session folder under `root` that `current` does not name. Returns how many went
/// and how many could not (still in use).
pub(crate) fn remove_old(root: &Path) -> (u32, u32) {
    remove_sessions(root, current(root).as_deref())
}

/// One try at ending the login under `root` (logging out's ③ and ④): `current` goes first, so that
/// no folder there is opened again, then every session folder, the one `current` names too (its
/// window is gone). Returns whether all of it went: `current` still there (another program holds
/// it, say) is not, and its folder, if that stays as well, is marked so that `current` is not
/// followed to it again.
pub(crate) fn end_login(root: &Path) -> bool {
    let forgot = forget(root).is_ok();
    let (_, left) = remove_sessions(root, None);
    if !forgot
        && let Some(name) = current(root)
        && root.join(&name).is_dir()
    {
        let _ = fs::write(root.join(name).join(ENDED), b"");
    }
    forgot && left == 0
}

/// Removes every session folder under `root` but `kept`. Returns how many went and how many could
/// not (still in use).
fn remove_sessions(root: &Path, kept: Option<&str>) -> (u32, u32) {
    let (mut went, mut left) = (0, 0);
    for name in sessions(root) {
        if kept == Some(name.as_str()) {
            continue;
        }
        let dir = root.join(&name);
        if fs::remove_dir_all(&dir).is_ok() || !dir.exists() {
            went += 1;
        } else {
            left += 1;
        }
    }
    (went, left)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

/// The switch as last acted on, the folders' place, and whether a login is being watched.
pub(crate) struct Wegame {
    root: PathBuf,
    last: Mutex<Option<bool>>,
    watching: AtomicBool,
    /// The checks the login window's watch may still make: [`CHECKS`] from each 登录 WeGame.
    checks: AtomicU32,
    /// The session cookies last asked to be kept ([`unkept`]): asked once, so that a failure is not
    /// tried again with every look at them.
    kept: Mutex<Option<u64>>,
    /// A login ended in this run: the next window opens a new folder, whatever `current` may still
    /// name, until it has named one.
    fresh: AtomicBool,
    /// The login cookies as 登录 WeGame found them ([`login_signature`]): a login made in the window
    /// since is one whose cookies differ.
    login_start: Mutex<Option<u64>>,
    /// Making the window and taking it away go one at a time: a window made while a logout is
    /// under way could otherwise open the folder it is about to forget. It counts the logins ended,
    /// so that a status found for one that has ended since is let go ([`Self::settle`]).
    lifecycle: tokio::sync::Mutex<u64>,
}

impl Wegame {
    /// The folders under `root` (`%LOCALAPPDATA%\app.winer.desktop\wegame`).
    pub(crate) fn new(root: PathBuf) -> Self {
        Self {
            root,
            last: Mutex::new(None),
            watching: AtomicBool::new(false),
            checks: AtomicU32::new(0),
            kept: Mutex::new(None),
            login_start: Mutex::new(None),
            fresh: AtomicBool::new(false),
            lifecycle: tokio::sync::Mutex::new(0),
        }
    }

    /// The logins ended so far, as a status for the window's login begins to be found.
    async fn era(&self) -> u64 {
        *self.lifecycle.lock().await
    }

    /// A login ends: held while it does, and every status found for it before is let go.
    async fn ending(&self) -> tokio::sync::MutexGuard<'_, u64> {
        let mut ended = self.lifecycle.lock().await;
        *ended += 1;
        ended
    }

    /// Runs `set`, a status found for the login of `era`, unless a login has ended since. Returns
    /// whether it ran.
    async fn settle(&self, era: u64, set: impl FnOnce()) -> bool {
        let ended = self.lifecycle.lock().await;
        let current = *ended == era;
        if current {
            set();
        }
        current
    }

    /// One try at ending the login ([`end_login`]); the next window then opens a new folder.
    fn end(&self) -> bool {
        self.fresh.store(true, Ordering::Release);
        end_login(&self.root)
    }

    /// The folder the next window opens ([`session_dir`]): a new one once a login has ended, unless
    /// the folder `current` names is gone already, which holds nothing then; a `current` that could
    /// not be removed could not be replaced either.
    fn folder(&self, now_ms: i64) -> io::Result<PathBuf> {
        let emptied = current(&self.root).is_some_and(|name| !self.root.join(name).exists());
        let follow = !self.fresh.load(Ordering::Acquire) || emptied;
        let dir = session_dir(&self.root, now_ms, follow)?;
        self.fresh.store(false, Ordering::Release);
        Ok(dir)
    }

    /// 登录 WeGame: the watch may make [`CHECKS`] checks again.
    fn allow_checks(&self) {
        self.checks.store(CHECKS, Ordering::Release);
    }

    /// The login cookies are as `signature` from now on: only a login made after this is fresh.
    fn begin_login(&self, signature: u64) {
        *self
            .login_start
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(signature);
    }

    /// Whether the login cookies, as `signature`, are another login's than at [`Self::begin_login`].
    fn fresh_login(&self, signature: u64) -> bool {
        self.login_start
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_none_or(|start| start != signature)
    }

    /// Whether the session cookies marked `unkept` ([`unkept`]) are to be kept now: not when there
    /// are none, nor when the same were asked to be kept last time.
    fn keep_due(&self, unkept: Option<u64>) -> bool {
        let mut kept = self
            .kept
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let due = unkept.is_some() && *kept != unkept;
        *kept = unkept;
        due
    }

    /// Whether the watch has a check left.
    fn has_check(&self) -> bool {
        self.checks.load(Ordering::Acquire) > 0
    }

    /// Takes one of the watch's checks, unless they are spent.
    fn take_check(&self) -> bool {
        self.checks
            .try_update(Ordering::AcqRel, Ordering::Acquire, |left| {
                left.checked_sub(1)
            })
            .is_ok()
    }
}

/// The login in winer's window, as the core's requests read it: the window's cookies for WeGame's
/// API, read off the main thread each time and kept nowhere.
pub(crate) struct WebviewSession<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> WebviewSession<R> {
    pub(crate) fn new(app: AppHandle<R>) -> Self {
        Self { app }
    }
}

impl<R: Runtime> WegameSession for WebviewSession<R> {
    fn cookie_header(&self) -> Pin<Box<dyn Future<Output = Option<String>> + Send + '_>> {
        Box::pin(async move {
            let cookies = read_cookies(&self.app).await?;
            keep(&self.app, &cookies);
            let cookies = pairs(&cookies);
            logged_in(&cookies).then(|| cookie_header(&cookies))
        })
    }
}

/// The window's cookies for WeGame's API; `None` without the window. On the blocking pool: on
/// Windows, reading them on the main thread, in a synchronous command or in an event handler
/// deadlocks (tauri's `cookies` documentation, wry#583).
async fn read_cookies<R: Runtime>(app: &AppHandle<R>) -> Option<Vec<Cookie<'static>>> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let window = app.get_webview_window(LABEL)?;
        let url = Url::parse(API_URL).ok()?;
        window.cookies_for_url(url).ok()
    })
    .await
    .ok()
    .flatten()
}

/// Keeps a login in `cookies` (the window's, for the API) on disk for [`KEEP`], unless the same
/// session cookies were asked to be kept last time ([`Wegame::keep_due`]).
fn keep<R: Runtime>(app: &AppHandle<R>, cookies: &[Cookie<'_>]) {
    let Some(wegame) = app.try_state::<Wegame>() else {
        return;
    };
    if !wegame.keep_due(unkept(cookies)) {
        return;
    }
    if let Some(window) = app.get_webview_window(LABEL) {
        keep_login(&window);
    }
}

/// Gives WeGame's session cookies the API is sent an expiry [`KEEP`] from now, through the
/// window's own cookie manager, each as WebView2 reads it: tauri's `set_cookie` cannot, its
/// cookie's domain losing the leading dot of `.wegame.com.cn` (cookie 0.18), which WebView2 takes
/// for another domain. Asked on the main thread; the cookies are changed as WebView2 answers.
#[cfg(windows)]
#[allow(unsafe_code)]
fn keep_login<R: Runtime>(window: &tauri::WebviewWindow<R>) {
    let done = window.with_webview(|webview| {
        use webview2_com::{
            GetCookiesCompletedHandler,
            Microsoft::Web::WebView2::Win32::{ICoreWebView2_2, ICoreWebView2CookieList},
            take_pwstr,
        };
        use windows::core::{BOOL, HSTRING, Interface as _, PCWSTR, PWSTR};
        let uri = HSTRING::from(API_URL);
        // SAFETY: COM calls on the window's own WebView, on the main thread `with_webview` runs
        // on, where WebView2 also answers; `uri` outlives the call that reads it.
        let asked = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_2>())
                .and_then(|core| core.CookieManager())
                .and_then(|manager| {
                    let changer = manager.clone();
                    let handler = GetCookiesCompletedHandler::create(Box::new(
                        move |result, list: Option<ICoreWebView2CookieList>| {
                            result?;
                            let Some(list) = list else {
                                return Ok(());
                            };
                            let mut count = 0;
                            list.Count(&mut count)?;
                            let until = kept_until(now_ms() as f64 / 1000.0);
                            let (mut kept, mut failed) = (0_u32, 0_u32);
                            for index in 0..count {
                                let changed = list.GetValueAtIndex(index).and_then(|cookie| {
                                    let mut session = BOOL::default();
                                    cookie.IsSession(&mut session)?;
                                    let mut domain = PWSTR::null();
                                    cookie.Domain(&mut domain)?;
                                    if !kept_for(&take_pwstr(domain), session.as_bool()) {
                                        return Ok(false);
                                    }
                                    cookie.SetExpires(until)?;
                                    changer.AddOrUpdateCookie(&cookie)?;
                                    Ok(true)
                                });
                                match changed {
                                    Ok(true) => kept += 1,
                                    Ok(false) => {}
                                    Err(_) => failed += 1,
                                }
                            }
                            if failed == 0 {
                                info!(kept, days = KEEP.as_secs() / 86_400, "WeGame login kept");
                            } else {
                                warn!(kept, failed, "WeGame login not kept whole");
                            }
                            Ok(())
                        },
                    ));
                    manager.GetCookies(PCWSTR::from_raw(uri.as_ptr()), &handler)
                })
        };
        if let Err(error) = asked {
            warn!(%error, "WeGame login not kept");
        }
    });
    if let Err(error) = done {
        warn!(%error, "the WeGame window's WebView was not reached to keep the login");
    }
}

#[cfg(not(windows))]
fn keep_login<R: Runtime>(_: &tauri::WebviewWindow<R>) {}

fn service<R: Runtime>(app: &AppHandle<R>) -> Option<Service> {
    app.try_state::<Service>()
        .map(|service| service.inner().clone())
}

/// The feature's switch is `on` now (the settings changed, or winer started): the window is made
/// and its login read as it comes on, and everything goes as it goes off, as logging out.
pub(crate) fn follow<R: Runtime>(app: &AppHandle<R>, on: bool) {
    let Some(wegame) = app.try_state::<Wegame>() else {
        return;
    };
    let action = {
        let mut last = wegame
            .last
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let action = transition(*last, on);
        *last = Some(on);
        action
    };
    let app = app.clone();
    match action {
        Action::Open => {
            tauri::async_runtime::spawn(async move { open(&app).await });
        }
        Action::Close => {
            tauri::async_runtime::spawn(async move {
                log_out(&app).await;
            });
        }
        Action::Nothing => {}
    }
}

/// Makes the window, hidden, and takes the login its folder holds (the last run's) as logged in,
/// for the first request to confirm; none, or no window, is logged out. A logout meanwhile has
/// the last word.
async fn open<R: Runtime>(app: &AppHandle<R>) {
    let (Some(service), Some(wegame)) = (service(app), app.try_state::<Wegame>()) else {
        return;
    };
    match ensure_window(app).await {
        Ok(era) => {
            let cookies = read_cookies(app).await.unwrap_or_default();
            keep(app, &cookies);
            let status = if logged_in(&pairs(&cookies)) {
                WegameStatus::LoggedIn
            } else {
                WegameStatus::LoggedOut
            };
            let set = wegame
                .settle(era, || service.set_wegame_status(status))
                .await;
            info!(?status, set, "WeGame source on");
        }
        Err(error) => {
            warn!(%error, "the WeGame window was not made");
            service.set_wegame_status(WegameStatus::LoggedOut);
        }
    }
}

/// The window, made hidden on the main thread unless it is there; a window made is looked at to
/// keep its login ([`keep_while_there`]). Returns the logins ended so far as it was, for
/// [`Wegame::settle`].
async fn ensure_window<R: Runtime>(app: &AppHandle<R>) -> Result<u64, String> {
    let wegame = app.try_state::<Wegame>().ok_or("no WeGame state")?;
    let ended = wegame.lifecycle.lock().await;
    let era = *ended;
    let (made, answer) = tokio::sync::oneshot::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let result = if handle.get_webview_window(LABEL).is_some() {
            Ok(false)
        } else {
            create(&handle).map(|()| true)
        };
        let _ = made.send(result);
    })
    .map_err(|error| error.to_string())?;
    let made = answer.await.map_err(|error| error.to_string())??;
    drop(ended);
    if made {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { keep_while_there(&app, era).await });
    }
    Ok(era)
}

/// Every [`KEEP_EVERY`], keeps the login in the window made in `era` ([`keep`]), until the window
/// goes or that login ends.
async fn keep_while_there<R: Runtime>(app: &AppHandle<R>, era: u64) {
    let Some(wegame) = app.try_state::<Wegame>() else {
        return;
    };
    loop {
        tokio::time::sleep(KEEP_EVERY).await;
        if wegame.era().await != era || app.get_webview_window(LABEL).is_none() {
            return;
        }
        if let Some(cookies) = read_cookies(app).await {
            keep(app, &cookies);
        }
    }
}

/// Makes the window, hidden, on WeGame's 战绩 page, in the folder of the current login. Main thread.
fn create<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let wegame = app.try_state::<Wegame>().ok_or("no WeGame state")?;
    let dir = wegame.folder(now_ms()).map_err(|error| error.to_string())?;
    let url = Url::parse(STATS_PAGE).map_err(|error| error.to_string())?;
    let english =
        service(app).is_some_and(|service| service.settings().general.language == Language::En);
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(url))
        .title(if english {
            "Log in to WeGame · winer"
        } else {
            "登录 WeGame · winer"
        })
        .inner_size(1040.0, 760.0)
        .center()
        .visible(false)
        .data_directory(dir)
        // Its own WebView, apart from the main window's: never the QA build's DevTools port.
        .additional_browser_args(&window::isolated_browser_args())
        .on_navigation(|url| {
            let go = allowed(url);
            if !go {
                info!(scheme = url.scheme(), host = ?url.host_str(), "the WeGame window may not go there");
            }
            go
        })
        .on_new_window(|url, _| {
            info!(host = ?url.host_str(), "the WeGame window opens no other window");
            NewWindowResponse::Deny
        })
        .build()
        .map(no_tracking_prevention)
        .map_err(|error| error.to_string())?;
    info!("WeGame window ready");
    Ok(())
}

/// Lets the window's pages keep the cookies of the sites they embed, as a browser does by default:
/// WebView2's tracking prevention (Balanced unless changed) may hold back those of a site met in an
/// embedded frame only, and QQ's code login keeps its own there, in a frame of WeGame's page.
#[cfg(windows)]
#[allow(unsafe_code)]
fn no_tracking_prevention<R: Runtime>(window: tauri::WebviewWindow<R>) {
    let done = window.with_webview(|webview| {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_NONE, ICoreWebView2_13, ICoreWebView2Profile3,
        };
        use windows::core::Interface as _;
        // SAFETY: COM calls on the window's own WebView, on the main thread `with_webview` runs on.
        let set = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|core| core.cast::<ICoreWebView2_13>())
                .and_then(|core| core.Profile())
                .and_then(|profile| profile.cast::<ICoreWebView2Profile3>())
                .and_then(|profile| {
                    profile.SetPreferredTrackingPreventionLevel(
                        COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_NONE,
                    )
                })
        };
        match set {
            Ok(()) => info!("the WeGame window's tracking prevention is off"),
            Err(error) => warn!(%error, "the WeGame window's tracking prevention stays"),
        }
    });
    if let Err(error) = done {
        warn!(%error, "the WeGame window's WebView was not reached");
    }
}

#[cfg(not(windows))]
fn no_tracking_prevention<R: Runtime>(_: tauri::WebviewWindow<R>) {}

/// 登录 WeGame: the window, made as the feature does unless it is there, comes up for the user to
/// log in, and its cookies are watched until a login there is confirmed (the window then hides),
/// the user closes it, or its [`CHECKS`] checks are spent.
pub(crate) async fn log_in<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    ensure_window(app).await?;
    let window = app.get_webview_window(LABEL).ok_or("no WeGame window")?;
    let wegame = app.try_state::<Wegame>().ok_or("no WeGame state")?;
    // The login as it is now (an expired one's cookies stay): only one made after this is fresh.
    let cookies = pairs(&read_cookies(app).await.unwrap_or_default());
    wegame.begin_login(login_signature(&cookies));
    // The 战绩 page has no login of its own: WeGame's home page logs in, in its top bar.
    go(&window, Page::Home);
    let _ = window.unminimize();
    window.show().map_err(|error| error.to_string())?;
    let _ = window.set_focus();
    wegame.allow_checks();
    if !wegame.watching.swap(true, Ordering::AcqRel) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            watch(&app).await;
            if let Some(wegame) = app.try_state::<Wegame>() {
                wegame.watching.store(false, Ordering::Release);
            }
        });
    }
    Ok(())
}

/// Watches the window's cookies while it is up: a login there is checked with one search for the
/// user (the core's `wegame_confirm`), again as its cookies change, or a while after a check that
/// got no answer; [`CHECKS`] at most for each 登录 WeGame. An expired login is not taken for a new
/// one without a search.
async fn watch<R: Runtime>(app: &AppHandle<R>) {
    let (Some(service), Some(wegame)) = (service(app), app.try_state::<Wegame>()) else {
        return;
    };
    let mut last: Option<Checked> = None;
    // Moved to the stats page for a check there: not before it has loaded and kept the login.
    let mut settle_until: Option<Instant> = None;
    // What the log last said of the window: its page and host, whether it holds a login, and how
    // many cookies (never their names nor values).
    let mut seen: Option<(Page, Option<String>, bool, usize)> = None;
    loop {
        tokio::time::sleep(POLL).await;
        // Taken before the window and its cookies: a logout from here on voids what they show.
        let era = wegame.era().await;
        let Some(window) = app.get_webview_window(LABEL) else {
            return;
        };
        // Closed by the user: hidden, the login kept.
        if !window.is_visible().unwrap_or(false) {
            info!("WeGame login window closed: no longer watched");
            return;
        }
        let Some(cookies) = read_cookies(app).await else {
            continue;
        };
        // Kept as soon as it is there: winer may restart before it is checked.
        keep(app, &cookies);
        let cookies = pairs(&cookies);
        let url = window.url().ok();
        let now_seen = (
            url.as_ref().map_or(Page::Other, page_of),
            url.as_ref()
                .and_then(|url| url.host_str().map(str::to_owned)),
            logged_in(&cookies),
            cookies.len(),
        );
        if seen.as_ref() != Some(&now_seen) {
            let (page, host, login, count) = &now_seen;
            info!(?page, ?host, login, cookies = count, "WeGame login window");
            seen = Some(now_seen);
        }
        if !logged_in(&cookies) {
            continue;
        }
        let mut hasher = DefaultHasher::new();
        cookie_header(&cookies).hash(&mut hasher);
        let hash = hasher.finish();
        let now = Instant::now();
        if settle_until.is_some_and(|until| now < until) || !check_due(last, hash, now) {
            continue;
        }
        if !wegame.has_check() {
            info!("WeGame login checks spent: the window stays until 登录 WeGame again");
            return;
        }
        let check = service.wegame_confirm().await;
        let step = next(check, service.wegame_status());
        // No request went: looked at again next time, the client perhaps connected by then.
        if step == Next::Wait {
            continue;
        }
        wegame.take_check();
        info!(?check, "WeGame login checked");
        last = Some(Checked {
            hash,
            at: now,
            failed: check == WegameCheck::Failed,
        });
        let page = window.url().map_or(Page::Other, |url| page_of(&url));
        let fresh = wegame.fresh_login(login_signature(&cookies));
        let moved = move_after(check, step, page, fresh);
        if let Some(to) = moved {
            info!(?page, ?to, "WeGame login window moved");
            go(&window, to);
        }
        match moved {
            // Refused on the home page: asked again on the stats page once it has loaded.
            Some(Page::Stats) if step == Next::Again => {
                last = None;
                settle_until = Some(now + SETTLE);
            }
            // Refused there too: logged in again on the home page; only a new login is checked.
            Some(Page::Home) => wegame.begin_login(login_signature(&cookies)),
            _ => {}
        }
        match step {
            Next::LoggedIn => {
                let set = wegame
                    .settle(era, || {
                        let _ = window.hide();
                        service.set_wegame_status(WegameStatus::LoggedIn);
                    })
                    .await;
                // Not after a logout while the check was out: the logout has the last word.
                if set {
                    return;
                }
            }
            Next::Stop => {
                let _ = window.hide();
                return;
            }
            Next::Again | Next::Wait => {}
        }
    }
}

/// Sends the window to `page`'s address; elsewhere is not a place to send it.
fn go<R: Runtime>(window: &tauri::WebviewWindow<R>, page: Page) {
    let address = match page {
        Page::Home => HOME_PAGE,
        Page::Stats => STATS_PAGE,
        Page::Other => return,
    };
    if let Err(error) = Url::parse(address)
        .map_err(|error| error.to_string())
        .and_then(|url| window.navigate(url).map_err(|error| error.to_string()))
    {
        warn!(%error, "the WeGame window did not go to its page");
    }
}

/// 退出登录, and the feature going off: ① the requests stop, and whatever was being found for the
/// login is let go, ② the window goes, ③ `current` goes, so that no folder is opened again, ④ the
/// folders go, tried every half second for ten while the window's WebView lets go of its files;
/// ⑤ what is still held then stays for a later start. Returns whether the login's data is gone.
pub(crate) async fn log_out<R: Runtime>(app: &AppHandle<R>) -> bool {
    let Some(wegame) = app.try_state::<Wegame>() else {
        return false;
    };
    let _ended = wegame.ending().await;
    if let Some(service) = service(app) {
        service.wegame_stop();
    }
    let (gone, answer) = tokio::sync::oneshot::channel();
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window(LABEL)
            && let Err(error) = window.destroy()
        {
            warn!(%error, "the WeGame window did not go");
        }
        let _ = gone.send(());
    });
    if queued.is_ok() {
        let _ = answer.await;
    }
    let until = Instant::now() + REMOVE_FOR;
    loop {
        if wegame.end() {
            info!("WeGame login data removed");
            return true;
        }
        if Instant::now() >= until {
            warn!(
                path = %wegame.root.display(),
                current = wegame.root.join(CURRENT).exists(),
                "WeGame login data still in use: it goes at a later start, and is not opened again"
            );
            return false;
        }
        tokio::time::sleep(REMOVE_RETRY).await;
    }
}

/// As winer starts, before any WeGame window, the feature being `on`: the folders of logins left
/// behind go; with it off (a settings file that could not be read, say, or a version that knew
/// nothing of it), the login `current` names goes too.
pub(crate) fn at_start(local: &Path, on: bool) {
    let root = local.join(ROOT);
    if on {
        // A `current` naming no login that goes on (one that ended as it stayed) goes with it.
        if current(&root).is_none()
            && let Err(error) = forget(&root)
        {
            warn!(%error, "WeGame's ended login was not forgotten");
        }
        let (went, left) = remove_old(&root);
        if went + left > 0 {
            info!(went, left, "old WeGame login data removed");
        }
    } else if root.join(CURRENT).exists() || !sessions(&root).is_empty() {
        if end_login(&root) {
            info!("WeGame login data removed, the feature being off");
        } else {
            warn!(
                path = %root.display(),
                "WeGame login data still in use: it goes at a later start, and is not opened again"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    use tauri::webview::cookie::time::OffsetDateTime;

    fn cookie(name: &str, value: &str, domain: &str, session: bool) -> Cookie<'static> {
        let built = Cookie::build((name.to_owned(), value.to_owned()))
            .domain(domain.to_owned())
            .path("/");
        if session {
            built.expires(Expiration::Session).build()
        } else {
            built
                .expires(OffsetDateTime::from_unix_timestamp(1_900_000_000).unwrap())
                .build()
        }
    }

    #[test]
    fn wegames_session_cookies_are_kept_for_thirty_days_and_no_others() {
        assert!(kept_for(".wegame.com.cn", true));
        assert!(kept_for("www.wegame.com.cn", true));
        assert!(kept_for("wegame.com.cn", true));
        assert!(kept_for(".WeGame.com.cn", true));
        assert!(!kept_for(".wegame.com.cn", false), "kept already");
        assert!(!kept_for(".qq.com", true));
        assert!(!kept_for("notwegame.com.cn", true));
        assert!(!kept_for("wegame.com.cn.example.com", true));
        assert!(!kept_for("", true));
        assert_eq!(kept_until(1_000.0), 1_000.0 + 30.0 * 24.0 * 3600.0);
    }

    #[test]
    fn a_login_with_wegame_session_cookies_left_to_keep_is_marked_by_them() {
        let login = [
            cookie("tgp_id", "7", ".wegame.com.cn", true),
            cookie("tgp_biz_ticket", "a", ".wegame.com.cn", true),
            cookie("pgv_pvid", "1", ".wegame.com.cn", false),
        ];
        let mark = unkept(&login);
        assert!(mark.is_some());
        let reordered = [login[2].clone(), login[1].clone(), login[0].clone()];
        assert_eq!(unkept(&reordered), mark, "the order changes nothing");
        let counted = [
            login[0].clone(),
            login[1].clone(),
            cookie("pgv_pvid", "2", ".wegame.com.cn", false),
        ];
        assert_eq!(unkept(&counted), mark, "nor a kept cookie's value");
        let ticket = [
            login[0].clone(),
            cookie("tgp_biz_ticket", "b", ".wegame.com.cn", true),
            login[2].clone(),
        ];
        assert!(unkept(&ticket).is_some());
        assert_ne!(unkept(&ticket), mark, "a new ticket is kept again");
        let kept = [
            cookie("tgp_id", "7", ".wegame.com.cn", false),
            cookie("tgp_biz_ticket", "a", ".wegame.com.cn", false),
        ];
        assert_eq!(unkept(&kept), None, "nothing left to keep");
        let set_again = [
            kept[0].clone(),
            kept[1].clone(),
            cookie("tgp_env", "online", ".wegame.com.cn", true),
        ];
        assert!(
            unkept(&set_again).is_some(),
            "set again as a session cookie"
        );
        let no_login = [
            cookie("tgp_id", "0", ".wegame.com.cn", true),
            cookie("pgv_pvid", "1", ".wegame.com.cn", true),
        ];
        assert_eq!(unkept(&no_login), None, "no login to keep");
        let elsewhere = [kept[0].clone(), cookie("skey", "s", ".qq.com", true)];
        assert_eq!(unkept(&elsewhere), None, "not WeGame's");
    }

    #[test]
    fn the_same_session_cookies_are_asked_to_be_kept_once() {
        let dir = tempfile::tempdir().unwrap();
        let wegame = Wegame::new(dir.path().to_owned());
        assert!(!wegame.keep_due(None));
        assert!(wegame.keep_due(Some(1)));
        assert!(!wegame.keep_due(Some(1)), "asked already: not again");
        assert!(wegame.keep_due(Some(2)));
        assert!(!wegame.keep_due(None), "kept");
        assert!(
            wegame.keep_due(Some(2)),
            "the same cookies set again as session cookies, once kept"
        );
    }

    #[test]
    fn the_window_tells_wegames_home_page_from_its_stats_page_and_the_logins() {
        let page = |url: &str| page_of(&Url::parse(url).unwrap());
        assert_eq!(page(HOME_PAGE), Page::Home);
        assert_eq!(
            page("https://www.wegame.com.cn/home/?from=nav#top"),
            Page::Home
        );
        assert_eq!(page(STATS_PAGE), Page::Stats);
        assert_eq!(
            page("https://www.wegame.com.cn/helper/lol/v2/index.html#/battle"),
            Page::Stats
        );
        assert_eq!(
            page("https://xui.ptlogin2.qq.com/cgi-bin/xlogin"),
            Page::Other
        );
        assert_eq!(page("https://www.wegame.com.cn/store/"), Page::Other);
        assert_eq!(
            page("http://www.wegame.com.cn/home/"),
            Page::Other,
            "not over plain HTTP"
        );
    }

    #[test]
    fn a_login_is_told_by_its_own_cookies_and_not_by_the_pages() {
        let jar = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            pairs
                .iter()
                .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
                .collect()
        };
        let before = jar(&[("tgp_id", "7"), ("tgp_biz_ticket", "a"), ("pgv_pvid", "1")]);
        let counted = jar(&[("pgv_pvid", "2"), ("tgp_biz_ticket", "a"), ("tgp_id", "7")]);
        assert_eq!(
            login_signature(&before),
            login_signature(&counted),
            "the page's own counters, and the order, change nothing"
        );
        let again = jar(&[("tgp_id", "7"), ("tgp_biz_ticket", "b"), ("pgv_pvid", "1")]);
        assert_ne!(
            login_signature(&before),
            login_signature(&again),
            "a new ticket"
        );
        let qq = jar(&[
            ("tgp_id", "7"),
            ("tgp_biz_ticket", "a"),
            ("puin", "9"),
            ("pkey", "k"),
        ]);
        assert_ne!(login_signature(&before), login_signature(&qq));
        assert_ne!(login_signature(&[]), login_signature(&before));
    }

    #[test]
    fn a_login_made_on_the_home_page_moves_to_the_stats_page_and_back_only_when_it_fails_there() {
        use WegameCheck::{Confirmed, Expired, Failed, Incompatible, Unchecked};
        // A login that works hides on the stats page, whose scripts keep it fresh.
        assert_eq!(
            move_after(Confirmed, Next::LoggedIn, Page::Home, true),
            Some(Page::Stats)
        );
        assert_eq!(
            move_after(Unchecked, Next::LoggedIn, Page::Other, true),
            Some(Page::Stats)
        );
        assert_eq!(
            move_after(Confirmed, Next::LoggedIn, Page::Stats, true),
            None
        );
        // Made on the home page and refused there: tried on the stats page, as in step 0.
        assert_eq!(
            move_after(Expired, Next::Again, Page::Home, true),
            Some(Page::Stats)
        );
        // Refused there too: back to log in again.
        assert_eq!(
            move_after(Expired, Next::Again, Page::Stats, true),
            Some(Page::Home)
        );
        // An old login's cookies, before any login in the window: the user is still to log in.
        assert_eq!(move_after(Expired, Next::Again, Page::Home, false), None);
        // No answer, or a changed API: nowhere.
        assert_eq!(move_after(Failed, Next::Again, Page::Home, true), None);
        assert_eq!(move_after(Incompatible, Next::Stop, Page::Home, true), None);
        assert_eq!(move_after(Unchecked, Next::Wait, Page::Home, true), None);
    }

    #[test]
    fn the_switch_opens_on_its_first_value_or_a_change_to_on_and_closes_on_one_to_off() {
        assert_eq!(transition(None, true), Action::Open, "on as winer starts");
        assert_eq!(transition(Some(true), false), Action::Close);
        assert_eq!(transition(Some(false), true), Action::Open);
        assert_eq!(transition(Some(true), true), Action::Nothing);
        assert_eq!(transition(Some(false), false), Action::Nothing);
        assert_eq!(
            transition(None, false),
            Action::Nothing,
            "off as winer starts: `at_start` has ended any login left already"
        );
    }

    #[test]
    fn the_window_goes_to_wegames_and_qqs_pages_alone() {
        let url = |text: &str| Url::parse(text).unwrap();
        for ok in [
            "https://www.wegame.com.cn/helper/lol/v2/index.html",
            "https://wegame.com.cn/",
            "https://xui.ptlogin2.qq.com/cgi-bin/xlogin?appid=1",
            "https://open.weixin.qq.com/connect/qrconnect",
            "https://captcha.gtimg.com/1/tcaptcha-frame.js",
            "https://wegame.gtimg.com/g.55555-r.c4663/lib/login.js",
            "https://thirdqq.qlogo.gtimg.cn/x.png",
            "https://p.qpic.cn/a.png",
        ] {
            assert!(allowed(&url(ok)), "{ok}");
        }
        for refused in [
            "http://www.wegame.com.cn/",
            "https://evilqq.com/",
            "https://qq.com.example.net/",
            "https://www.wegame.com.cn.example.net/",
            "https://example.com/",
            "file:///C:/Windows/win.ini",
            "data:text/html,hi",
            "javascript:alert(1)",
            "about:blank",
        ] {
            assert!(!allowed(&url(refused)), "{refused}");
        }
    }

    fn pairs(cookies: &[(&str, &str)]) -> Vec<(String, String)> {
        cookies
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn a_login_is_a_tgp_id_other_than_zero_and_its_cookies_go_as_one_header() {
        let login = pairs(&[("tgp_id", "123"), ("tgp_ticket", "T1"), ("puin", "9")]);
        assert!(logged_in(&login));
        assert_eq!(cookie_header(&login), "tgp_id=123; tgp_ticket=T1; puin=9");
        assert!(!logged_in(&pairs(&[("tgp_id", "0"), ("tgp_ticket", "T1")])));
        assert!(!logged_in(&pairs(&[("tgp_id", "")])));
        assert!(!logged_in(&pairs(&[("tgp_ticket", "T1")])));
        assert!(!logged_in(&[]));
        assert_eq!(cookie_header(&[]), "");
    }

    #[test]
    fn a_login_not_valid_is_checked_again_only_as_its_cookies_change() {
        let now = Instant::now();
        assert!(check_due(None, 1, now));
        let expired = Checked {
            hash: 1,
            at: now,
            failed: false,
        };
        assert!(!check_due(Some(expired), 1, now + POLL));
        assert!(
            !check_due(Some(expired), 1, now + RECHECK * 100),
            "the same cookies WeGame said were not valid, an hour on"
        );
        assert!(check_due(Some(expired), 2, now + POLL), "new cookies");
        // No answer came: tried again a while on.
        let failed = Checked {
            failed: true,
            ..expired
        };
        assert!(!check_due(Some(failed), 1, now + POLL));
        assert!(check_due(Some(failed), 1, now + RECHECK));
    }

    #[test]
    fn each_log_in_allows_a_few_checks_and_no_more() {
        let wegame = Wegame::new(PathBuf::from("unused"));
        assert!(
            !wegame.has_check() && !wegame.take_check(),
            "none before 登录 WeGame"
        );
        wegame.allow_checks();
        for _ in 0..CHECKS {
            assert!(wegame.has_check());
            assert!(wegame.take_check());
        }
        assert!(!wegame.has_check() && !wegame.take_check(), "spent");
        wegame.allow_checks();
        assert!(wegame.take_check(), "登录 WeGame again");
    }

    #[test]
    fn a_login_expired_is_not_taken_for_logged_in_without_a_check() {
        use WegameCheck::{Confirmed, Expired as Refused, Failed, Incompatible, Unchecked};
        let expired = Some(WegameStatus::Expired);
        // The expired login's cookie stays as the window comes up: only a search tells a new one.
        assert_eq!(next(Unchecked, expired), Next::Wait);
        assert_eq!(next(Confirmed, expired), Next::LoggedIn);
        for status in [None, Some(WegameStatus::LoggedOut)] {
            assert_eq!(next(Unchecked, status), Next::LoggedIn, "{status:?}");
        }
        assert_eq!(next(Refused, expired), Next::Again);
        assert_eq!(next(Failed, expired), Next::Again);
        assert_eq!(next(Incompatible, expired), Next::Stop);
    }

    #[test]
    fn a_status_found_for_a_login_that_ended_meanwhile_is_let_go() {
        let wegame = Wegame::new(PathBuf::from("unused"));
        tauri::async_runtime::block_on(async {
            let era = wegame.era().await;
            // A logout while the check was out.
            drop(wegame.ending().await);
            let mut set = 0;
            assert!(!wegame.settle(era, || set += 1).await);
            assert_eq!(set, 0, "the logout's status stands");
            let era = wegame.era().await;
            assert!(wegame.settle(era, || set += 1).await);
            assert_eq!(set, 1);
        });
    }

    fn put(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"x").unwrap();
    }

    #[test]
    fn the_window_opens_the_folder_current_names_or_a_new_one_it_then_names() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(ROOT);
        let first = session_dir(&root, 1000, true).unwrap();
        assert_eq!(first, root.join("session-1000"));
        assert_eq!(
            fs::read_to_string(root.join(CURRENT)).unwrap(),
            "session-1000"
        );
        assert_eq!(
            session_dir(&root, 5000, true).unwrap(),
            first,
            "the same login next time"
        );
        // `current` naming anything but one of its folders is not followed.
        fs::write(root.join(CURRENT), "..\\..\\Default").unwrap();
        assert_eq!(
            session_dir(&root, 6000, true).unwrap(),
            root.join("session-6000")
        );
    }

    #[test]
    fn a_folder_left_behind_is_never_opened_again_even_with_the_clock_set_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(ROOT);
        // A login's folder that could not be removed, `current` gone.
        put(&root.join("session-9000").join("EBWebView/Default/Cookies"));
        let next = session_dir(&root, 1000, true).unwrap();
        assert_ne!(next, root.join("session-9000"));
        assert_eq!(next, root.join("session-9001"));
    }

    #[test]
    fn ending_a_login_removes_current_and_every_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(ROOT);
        let old = root.join("session-1");
        put(&old.join("EBWebView/Default/Cookies"));
        let used = session_dir(&root, 2, true).unwrap();
        put(&used.join("EBWebView/Default/Cookies"));
        assert!(end_login(&root));
        assert!(!root.join(CURRENT).exists());
        assert!(!used.exists() && !old.exists());
        assert!(root.exists());
        assert!(end_login(&root), "nothing left to end");
        assert!(end_login(&dir.path().join("missing")));
    }

    #[test]
    fn a_start_with_the_feature_off_ends_the_login_left_and_with_it_on_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(ROOT);
        put(&root.join("session-1/EBWebView/x"));
        let used = session_dir(&root, 2, true).unwrap();
        put(&used.join("EBWebView/Default/Cookies"));
        at_start(dir.path(), true);
        assert!(
            used.join("EBWebView/Default/Cookies").exists(),
            "the login kept"
        );
        assert!(!root.join("session-1").exists());
        // Off as winer starts, the settings having been lost, say.
        at_start(dir.path(), false);
        assert!(!root.join(CURRENT).exists());
        assert!(!used.exists(), "its cookies are not left behind");
        at_start(&dir.path().join("missing"), false);
    }

    #[test]
    fn a_start_removes_every_folder_but_currents_and_with_no_current_all() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(ROOT);
        put(&root.join("session-1/EBWebView/x"));
        put(&root.join("session-2/EBWebView/x"));
        let used = session_dir(&root, 3, true).unwrap();
        put(&used.join("EBWebView/x"));
        // Not winer's: left alone.
        put(&root.join("notes/readme.txt"));
        assert_eq!(remove_old(&root), (2, 0));
        assert!(used.join("EBWebView/x").exists());
        assert!(!root.join("session-1").exists() && !root.join("session-2").exists());
        assert!(root.join("notes/readme.txt").exists());
        fs::remove_file(root.join(CURRENT)).unwrap();
        assert_eq!(remove_old(&root), (1, 0));
        assert!(!used.exists());
        assert_eq!(remove_old(&dir.path().join("missing")), (0, 0));
    }

    /// Holds `dir` the way a WebView that has not gone yet holds its folder: on Windows a file
    /// in it open without sharing its deletion, elsewhere the folder made read-only. `None` where
    /// nothing can hold it (run as root).
    fn hold(dir: &Path) -> Option<Box<dyn FnOnce()>> {
        let file = dir.join("held");
        fs::write(&file, b"x").unwrap();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt as _;
            let open = fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&file)
                .unwrap();
            Some(Box::new(move || drop(open)))
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o555)).unwrap();
            if fs::write(dir.join("probe"), b"").is_ok() {
                return None;
            }
            let dir = dir.to_owned();
            Some(Box::new(move || {
                fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
            }))
        }
    }

    #[test]
    fn a_folder_in_use_stays_but_the_next_login_gets_another() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(ROOT);
        let used = session_dir(&root, 10, true).unwrap();
        fs::create_dir_all(&used).unwrap();
        let Some(release) = hold(&used) else {
            eprintln!("run as root: nothing holds a folder");
            return;
        };
        assert!(!end_login(&root), "not reported gone");
        assert!(!root.join(CURRENT).exists());
        assert!(used.exists());
        let next = session_dir(&root, 10, true).unwrap();
        assert_ne!(next, used, "never the one left behind");
        release();
        // A later start: the old one goes, the new one stays.
        assert_eq!(remove_old(&root), (1, 0));
        assert!(!used.exists());
        assert_eq!(
            fs::read_to_string(root.join(CURRENT)).unwrap(),
            "session-11"
        );
    }

    #[test]
    #[cfg(unix)]
    fn a_login_whose_folder_went_though_current_stays_can_still_log_in_again() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(ROOT);
        let wegame = Wegame::new(root.clone());
        let used = wegame.folder(10).unwrap();
        fs::remove_dir_all(&used).unwrap();
        // `current` cannot go nor be replaced (its folder read-only), the login's folder is gone.
        fs::set_permissions(&root, fs::Permissions::from_mode(0o555)).unwrap();
        if fs::write(root.join("probe"), b"").is_ok() {
            eprintln!("run as root: nothing holds a folder");
            return;
        }
        assert!(!wegame.end(), "current stays");
        let next = wegame.folder(20);
        fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            next.unwrap(),
            used,
            "the empty place current names, as no new folder can be named"
        );
    }

    // Unix only: `hold` stands for a program holding `current` by making its folder read-only;
    // on Windows it holds a file, which keeps neither `current` nor the folder from going.
    #[test]
    #[cfg(unix)]
    fn a_login_whose_current_stays_is_not_reported_gone_nor_opened_again_now_or_later() {
        // A login ended while `current` could not be removed (another program holds it; here, its
        // folder read-only). Returns the login's folder, and what lets go of `current`.
        fn ended(wegame: &Wegame, root: &Path) -> Option<PathBuf> {
            let used = wegame.folder(10).unwrap();
            put(&used.join("EBWebView/Default/Cookies"));
            let release = hold(root)?;
            assert!(!wegame.end(), "not reported gone");
            assert!(root.join(CURRENT).exists());
            assert!(
                !matches!(wegame.folder(20), Ok(ref dir) if *dir == used),
                "not the next window's"
            );
            release();
            Some(used)
        }
        let dir = tempfile::tempdir().unwrap();

        // On in this run: the next window, once one can be made, opens a new folder.
        let root = dir.path().join("this-run").join(ROOT);
        let wegame = Wegame::new(root.clone());
        let Some(used) = ended(&wegame, &root) else {
            eprintln!("run as root: nothing holds a folder");
            return;
        };
        let next = wegame.folder(20).unwrap();
        assert_ne!(next, used);
        assert_eq!(wegame.folder(30).unwrap(), next, "and keeps to it");

        // At a later start, `current` still naming the old folder: it goes, and is not opened.
        let local = dir.path().join("later");
        let root = local.join(ROOT);
        let Some(used) = ended(&Wegame::new(root.clone()), &root) else {
            return;
        };
        at_start(&local, true);
        assert!(!used.exists());
        assert_ne!(Wegame::new(root.clone()).folder(40).unwrap(), used);
    }
}
