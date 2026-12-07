//! The experimental WeGame source's window and login (设置 › 实验功能 › WeGame 生涯数据, off by
//! default; the requests are the core's, `winer_core::wegame`). The user logs in on WeGame's own 战绩
//! page in a window of winer's (`wegame`), with QQ's or WeChat's code; winer never sees a password,
//! and never reads a login another program keeps. The page stays loaded, hidden, while the feature
//! is on, so that its own scripts keep the login fresh, and each of the core's requests reads the
//! window's cookies for WeGame's API as it goes ([`WebviewSession`]): nothing of them is written
//! anywhere by winer, nor logged.
//!
//! The window keeps its own WebView folder, apart from the main window's, and starts without the QA
//! build's DevTools port, which so cannot reach it. It is in no capability: tauri 2.11.1 on holds
//! every IPC call of a remote page to the ACL, so WeGame's page can call none of winer's commands
//! (tauri still injects `__TAURI_INTERNALS__`, so the page can tell it runs in tauri). It goes only
//! to WeGame's, QQ's and their CDNs' pages, and opens no other window.
//!
//! Each login gets a folder of its own (`wegame\session-<ms>`, named by the file `wegame\current`):
//! the window only ever opens the one `current` names, or a new one. Logging out (or turning the
//! feature off) stops the requests, takes the window away, removes `current` and then the folders;
//! a folder WebView2 still holds stays where it is, is never loaded again, and goes at a later start.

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
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use tauri::{
    AppHandle, Manager, Runtime, Url, WebviewUrl, WebviewWindowBuilder, webview::NewWindowResponse,
};
use tracing::{info, warn};
use winer_core::{
    Service,
    settings::Language,
    view::WegameStatus,
    wegame::{API_URL, LOGIN_PAGE, WegameCheck, WegameSession},
};

use crate::window;

/// The window's label.
pub(crate) const LABEL: &str = "wegame";
/// Under the app's local data: the window's WebView folders.
pub(crate) const ROOT: &str = "wegame";
/// The file naming the folder in use.
const CURRENT: &str = "current";
const SESSION: &str = "session-";
/// How often the window's cookies are looked at while the user logs in.
const POLL: Duration = Duration::from_secs(2);
/// A login not confirmed is checked again when its cookies change, or after this.
const RECHECK: Duration = Duration::from_secs(30);
/// A folder in use is tried again this often, this long, as the window's WebView goes.
const REMOVE_RETRY: Duration = Duration::from_millis(500);
const REMOVE_FOR: Duration = Duration::from_secs(10);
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

/// Whether a login whose cookies hash to `hash` is to be checked at `now`, the last check having
/// been of `last` at the instant beside it.
pub(crate) fn check_due(last: Option<(u64, Instant)>, hash: u64, now: Instant) -> bool {
    last.is_none_or(|(checked, at)| checked != hash || now.saturating_duration_since(at) >= RECHECK)
}

/// A session folder's time, from its name.
fn stamp(name: &str) -> Option<i64> {
    let digits = name.strip_prefix(SESSION)?;
    (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// The folder `current` under `root` names, if it names one of winer's.
fn current(root: &Path) -> Option<String> {
    let name = fs::read_to_string(root.join(CURRENT)).ok()?;
    let name = name.trim();
    stamp(name).map(|_| name.to_owned())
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

/// The folder the window is to open, under `root`: the one `current` names, or else a new one,
/// named past every one there (so one that could not be removed is never opened again), which
/// `current` then names.
pub(crate) fn session_dir(root: &Path, now_ms: i64) -> io::Result<PathBuf> {
    if let Some(name) = current(root) {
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
    let kept = current(root);
    let (mut went, mut left) = (0, 0);
    for name in sessions(root) {
        if kept.as_deref() == Some(name.as_str()) {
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
    /// Making the window and taking it away go one at a time: a window made while a logout is
    /// under way could otherwise open the folder it is about to forget.
    lifecycle: tokio::sync::Mutex<()>,
}

impl Wegame {
    /// The folders under `root` (`%LOCALAPPDATA%\app.winer.desktop\wegame`).
    pub(crate) fn new(root: PathBuf) -> Self {
        Self {
            root,
            last: Mutex::new(None),
            watching: AtomicBool::new(false),
            lifecycle: tokio::sync::Mutex::new(()),
        }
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
            logged_in(&cookies).then(|| cookie_header(&cookies))
        })
    }
}

/// The window's cookies for WeGame's API; `None` without the window. On the blocking pool: on
/// Windows, reading them on the main thread, in a synchronous command or in an event handler
/// deadlocks (tauri's `cookies` documentation, wry#583).
async fn read_cookies<R: Runtime>(app: &AppHandle<R>) -> Option<Vec<(String, String)>> {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let window = app.get_webview_window(LABEL)?;
        let url = Url::parse(API_URL).ok()?;
        let cookies = window.cookies_for_url(url).ok()?;
        Some(
            cookies
                .iter()
                .map(|cookie| (cookie.name().to_owned(), cookie.value().to_owned()))
                .collect(),
        )
    })
    .await
    .ok()
    .flatten()
}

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
/// for the first request to confirm; none, or no window, is logged out.
async fn open<R: Runtime>(app: &AppHandle<R>) {
    let Some(service) = service(app) else {
        return;
    };
    let status = match ensure_window(app).await {
        Ok(())
            if read_cookies(app)
                .await
                .is_some_and(|cookies| logged_in(&cookies)) =>
        {
            WegameStatus::LoggedIn
        }
        Ok(()) => WegameStatus::LoggedOut,
        Err(error) => {
            warn!(%error, "the WeGame window was not made");
            WegameStatus::LoggedOut
        }
    };
    info!(?status, "WeGame source on");
    service.set_wegame_status(status);
}

/// The window, made hidden on the main thread unless it is there.
async fn ensure_window<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let wegame = app.try_state::<Wegame>().ok_or("no WeGame state")?;
    let _one = wegame.lifecycle.lock().await;
    let (made, answer) = tokio::sync::oneshot::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let result = if handle.get_webview_window(LABEL).is_some() {
            Ok(())
        } else {
            create(&handle)
        };
        let _ = made.send(result);
    })
    .map_err(|error| error.to_string())?;
    answer.await.map_err(|error| error.to_string())?
}

/// Makes the window, hidden, on WeGame's 战绩 page, in the folder of the current login. Main thread.
fn create<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let wegame = app.try_state::<Wegame>().ok_or("no WeGame state")?;
    let dir = session_dir(&wegame.root, now_ms()).map_err(|error| error.to_string())?;
    let url = Url::parse(LOGIN_PAGE).map_err(|error| error.to_string())?;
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
        .on_navigation(allowed)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()
        .map(drop)
        .map_err(|error| error.to_string())?;
    info!("WeGame window ready");
    Ok(())
}

/// 登录 WeGame: the window, made as the feature does unless it is there, comes up for the user to
/// log in, and its cookies are watched until a login there is confirmed (the window then hides)
/// or the user closes it.
pub(crate) async fn log_in<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    ensure_window(app).await?;
    let window = app.get_webview_window(LABEL).ok_or("no WeGame window")?;
    let _ = window.unminimize();
    window.show().map_err(|error| error.to_string())?;
    let _ = window.set_focus();
    let wegame = app.try_state::<Wegame>().ok_or("no WeGame state")?;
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
/// user (the core's `wegame_confirm`), again only when its cookies change or a while on.
async fn watch<R: Runtime>(app: &AppHandle<R>) {
    let Some(service) = service(app) else {
        return;
    };
    let mut last: Option<(u64, Instant)> = None;
    loop {
        tokio::time::sleep(POLL).await;
        let Some(window) = app.get_webview_window(LABEL) else {
            return;
        };
        // Closed by the user: hidden, the login kept.
        if !window.is_visible().unwrap_or(false) {
            return;
        }
        let Some(cookies) = read_cookies(app).await else {
            continue;
        };
        if !logged_in(&cookies) {
            continue;
        }
        let mut hasher = DefaultHasher::new();
        cookie_header(&cookies).hash(&mut hasher);
        let hash = hasher.finish();
        let now = Instant::now();
        if !check_due(last, hash, now) {
            continue;
        }
        last = Some((hash, now));
        let check = service.wegame_confirm().await;
        info!(?check, "WeGame login checked");
        match check {
            WegameCheck::Confirmed | WegameCheck::Unchecked => {
                let _ = window.hide();
                service.set_wegame_status(WegameStatus::LoggedIn);
                return;
            }
            WegameCheck::Incompatible => {
                let _ = window.hide();
                return;
            }
            WegameCheck::Expired | WegameCheck::Failed => {}
        }
    }
}

/// 退出登录, and the feature going off: ① the requests stop, ② the window goes, ③ `current` goes,
/// so that no folder is opened again, ④ the folders go, tried every half second for ten while the
/// window's WebView lets go of its files; ⑤ what is still held then stays for a later start.
/// Returns whether the login's data is gone.
pub(crate) async fn log_out<R: Runtime>(app: &AppHandle<R>) -> bool {
    let Some(wegame) = app.try_state::<Wegame>() else {
        return false;
    };
    let _one = wegame.lifecycle.lock().await;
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
    let root = wegame.root.clone();
    if let Err(error) = forget(&root) {
        warn!(%error, "WeGame's current login was not forgotten");
    }
    let until = Instant::now() + REMOVE_FOR;
    loop {
        let (went, left) = remove_old(&root);
        if left == 0 {
            info!(folders = went, "WeGame login data removed");
            return true;
        }
        if Instant::now() >= until {
            warn!(
                left,
                path = %root.display(),
                "WeGame login data still in use: it goes at a later start, and is not opened again"
            );
            return false;
        }
        tokio::time::sleep(REMOVE_RETRY).await;
    }
}

/// As winer starts, before any WeGame window: the folders of logins left behind go.
pub(crate) fn at_start(local: &Path) {
    let (went, left) = remove_old(&local.join(ROOT));
    if went + left > 0 {
        info!(went, left, "old WeGame login data removed");
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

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
            "off as winer starts"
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
    fn a_login_not_confirmed_is_checked_again_when_its_cookies_change_or_later() {
        let now = Instant::now();
        assert!(check_due(None, 1, now));
        assert!(!check_due(Some((1, now)), 1, now + POLL));
        assert!(check_due(Some((1, now)), 2, now + POLL), "new cookies");
        assert!(check_due(Some((1, now)), 1, now + RECHECK));
    }

    fn put(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"x").unwrap();
    }

    #[test]
    fn the_window_opens_the_folder_current_names_or_a_new_one_it_then_names() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(ROOT);
        let first = session_dir(&root, 1000).unwrap();
        assert_eq!(first, root.join("session-1000"));
        assert_eq!(
            fs::read_to_string(root.join(CURRENT)).unwrap(),
            "session-1000"
        );
        assert_eq!(
            session_dir(&root, 5000).unwrap(),
            first,
            "the same login next time"
        );
        // `current` naming anything but one of its folders is not followed.
        fs::write(root.join(CURRENT), "..\\..\\Default").unwrap();
        assert_eq!(session_dir(&root, 6000).unwrap(), root.join("session-6000"));
    }

    #[test]
    fn a_folder_left_behind_is_never_opened_again_even_with_the_clock_set_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(ROOT);
        // A login's folder that could not be removed, `current` gone.
        put(&root.join("session-9000").join("EBWebView/Default/Cookies"));
        let next = session_dir(&root, 1000).unwrap();
        assert_ne!(next, root.join("session-9000"));
        assert_eq!(next, root.join("session-9001"));
    }

    #[test]
    fn logging_out_removes_current_first_then_every_folder() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(ROOT);
        let old = root.join("session-1");
        put(&old.join("EBWebView/Default/Cookies"));
        let used = session_dir(&root, 2).unwrap();
        put(&used.join("EBWebView/Default/Cookies"));
        forget(&root).unwrap();
        assert!(!root.join(CURRENT).exists());
        assert!(used.exists(), "the folders go after");
        assert_eq!(remove_old(&root), (2, 0));
        assert!(!used.exists() && !old.exists());
        assert!(root.exists());
        forget(&root).unwrap();
    }

    #[test]
    fn a_start_removes_every_folder_but_currents_and_with_no_current_all() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(ROOT);
        put(&root.join("session-1/EBWebView/x"));
        put(&root.join("session-2/EBWebView/x"));
        let used = session_dir(&root, 3).unwrap();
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
        let used = session_dir(&root, 10).unwrap();
        fs::create_dir_all(&used).unwrap();
        let Some(release) = hold(&used) else {
            eprintln!("run as root: nothing holds a folder");
            return;
        };
        forget(&root).unwrap();
        assert_eq!(remove_old(&root), (0, 1));
        assert!(used.exists());
        let next = session_dir(&root, 10).unwrap();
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
}
