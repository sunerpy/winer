//! 赛后战报 (the post-game report): the report of the game just ended (`Service::post_game`) in a
//! small window of winer's own, flush with the bottom right corner of the work area of the
//! client's screen: against the taskbar where that is at the bottom. It comes once the core
//! announces the report (`Event::PostGame`), on the end screen, in the lobby, the queue or with no
//! client phase at all, never with the match found's dialog, in champ select or a game, which take
//! it away; nor over a program in full screen, for which it waits a while.
//!
//! The window is built as the match details panel is (`overlay.rs`): above every other, off the
//! taskbar and out of Alt+Tab, and never activated as it shows, so the keyboard stays where it was
//! (the client's chat, say). Unlike the panel it takes clicks, and a click activates it: the page's
//! clipboard wants a focused document, and only the foreground process may bring WeChat or QQ to
//! the front (`chat_apps.rs`). Its title row moves it (the page's `data-tauri-drag-region`, and
//! `core:window:allow-start-dragging` in `capabilities/postgame.json`), a drag activating it as a
//! click does; once moved it stays where the user left it for the rest of its life, and the next
//! report starts at the corner again. Made hidden as the report is announced, it shows once its
//! page has drawn and measured the report (`post_game_drawn`), and it is gone, its WebView with
//! it, when the page closes it (its timer, ✕, Esc, a share), or the phase or the switch takes it
//! away.

use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use serde::Serialize;
use tauri::{
    AppHandle, Emitter as _, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewWindow,
};
use tracing::{debug, info, warn};
use winer_core::{Service, Settings, view::Phase};

use crate::{
    overlay::{self, Area},
    window,
};

/// The report's window.
pub(crate) const LABEL: &str = "postgame";
/// The page it loads: the window's own, which draws the report alone when asked so.
const URL: &str = "index.html?postgame";
/// Its width in logical pixels, as DESIGN.md's wide toast.
const WIDTH: f64 = 372.0;
/// Its height until the page says its own: the title, the result, five lines and the buttons.
const HEIGHT: f64 = 316.0;
/// The heights a page may ask for, in logical pixels.
const HEIGHTS: (f64, f64) = (120.0, 720.0);
/// A screen taken by a program in full screen is looked at again this often, so long at most.
const RECHECK: Duration = Duration::from_secs(2);
const RECHECK_LIMIT: Duration = Duration::from_secs(60);
/// To the main window: open the share dialog of this game (更多), `{ gameId }`.
pub(crate) const OPEN_SHARE: &str = "winer://open-share";
/// To the main window: the report sent its share card out, which the Star invitation counts.
pub(crate) const SHARED: &str = "winer://shared";

pub(crate) struct PostGame {
    state: Mutex<State>,
    /// What the system says of the user now (`SHQueryUserNotificationState`). Tests stand in for
    /// it: the system answers for the session that runs them, busy in session 0, where SSH runs.
    user_state: fn() -> Option<UserState>,
}

impl Default for PostGame {
    fn default() -> Self {
        Self {
            state: Mutex::default(),
            user_state: || imp::user_state().and_then(UserState::from_quns),
        }
    }
}

#[derive(Debug, Default)]
struct State {
    /// The game the window is for, from the report's announcement to its close.
    game_id: Option<i64>,
    /// Counts the reports and the closes: a wait or a making for one that is no longer the latest
    /// stops.
    turn: u64,
    /// Where the shell put the window for the game's report, and whether the user moved it since.
    placement: Placement,
}

/// Where the shell last put the report's window and whether the user moved it since, which a new
/// height from its page goes by ([`show`]). Each report starts anew, at the corner; nothing of it
/// is stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Placement {
    /// The outer position the shell last gave the window; `None` before it first placed it.
    set: Option<PhysicalPosition<i32>>,
    /// The user moved it: it stays where they left it.
    moved: bool,
}

impl PostGame {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// What `main` hears with [`OPEN_SHARE`].
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenShare {
    game_id: i64,
}

/// Where the report may be up: the end screen, the lobby (自动再来一局 goes back to it 3 s on),
/// the queue, and no phase at all. Not the match found's dialog, champ select or a game, nor any
/// other step of a game's start or end.
fn shows_in(phase: Phase) -> bool {
    matches!(
        phase,
        Phase::EndOfGame | Phase::Lobby | Phase::Matchmaking | Phase::None
    )
}

/// Whether a report is wanted now: its switch on, in a phase it shows in.
fn wanted(settings: &Settings, phase: Phase) -> bool {
    settings.general.post_game.enabled && shows_in(phase)
}

/// The same, as the service has it now.
fn wanted_now(service: &Service) -> bool {
    wanted(&service.settings(), service.phase())
}

/// What the system says of the user (`SHQueryUserNotificationState`), in its terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UserState {
    /// The screen locked, its saver running, or another user's session in front.
    NotPresent,
    /// A program in full screen, or one the system takes for it.
    Busy,
    /// A Direct3D program in exclusive full screen.
    FullScreen,
    /// 演示模式, which the user turned on.
    Presentation,
    AcceptsNotifications,
    /// The first hour after Windows was installed.
    QuietTime,
    /// A Windows Store app in full screen.
    App,
}

impl UserState {
    /// From `QUERY_USER_NOTIFICATION_STATE`'s numbers (`QUNS_*`, 1 to 7); `None` for another.
    fn from_quns(value: i32) -> Option<Self> {
        Some(match value {
            1 => Self::NotPresent,
            2 => Self::Busy,
            3 => Self::FullScreen,
            4 => Self::Presentation,
            5 => Self::AcceptsNotifications,
            6 => Self::QuietTime,
            7 => Self::App,
            _ => return None,
        })
    }
}

/// Whether the report shows now or waits for the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Show,
    Wait,
}

/// Whether the report shows with the user as the system says (`state`; `None` when it did not
/// say), the client's window in front or not. Not over a program in full screen, the screen
/// locked, or in presentation mode; but a client's window as large as the screen may be taken for
/// a program in full screen, so with the client in front that one counts for nothing. Windows'
/// do-not-disturb (专注助手) is not among what the system says.
fn gate(state: Option<UserState>, client_in_front: bool) -> Gate {
    match state {
        None | Some(UserState::AcceptsNotifications | UserState::QuietTime | UserState::App) => {
            Gate::Show
        }
        Some(UserState::Busy | UserState::FullScreen) if client_in_front => Gate::Show,
        Some(
            UserState::Busy
            | UserState::FullScreen
            | UserState::Presentation
            | UserState::NotPresent,
        ) => Gate::Wait,
    }
}

/// The point whose screen the report goes on: the middle of the screen the client's window is on,
/// or was on before it was minimized, `client`; `None` with no client window, for the primary
/// screen, where the tray is. The client's window picks the screen and nothing else: the report
/// goes into its corner whatever the window covers.
fn screen_point(client: Option<Area>) -> Option<(f64, f64)> {
    client.map(|screen| {
        (
            (f64::from(screen.left) + f64::from(screen.right)) / 2.0,
            (f64::from(screen.top) + f64::from(screen.bottom)) / 2.0,
        )
    })
}

/// The report's size in physical pixels: [`WIDTH`] wide and `height` logical pixels tall on a
/// screen of `scale`.
fn size_on(scale: f64, height: f64) -> PhysicalSize<u32> {
    PhysicalSize::new(
        (WIDTH * scale).round() as u32,
        (height * scale).round() as u32,
    )
}

/// Where the report of `height` logical pixels goes in the work area `work` (the screen less its
/// taskbar, wherever that is) of a screen of `scale`: flush with its bottom right corner, against
/// the taskbar where that is at the bottom, with no margin.
fn place(work: Area, scale: f64, height: f64) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let size = size_on(scale, height);
    (
        PhysicalPosition::new(
            work.right - size.width as i32,
            work.bottom - size.height as i32,
        ),
        size,
    )
}

/// Whether the user moved the report: they did before, or its window, now at `now` (`None` where
/// the system did not say), is not where the shell last put it. Each of the shell's own moves
/// records where it put the window, so none of them counts, whatever the window heard of them; nor
/// does the place of a window not placed yet, made hidden wherever the system put it.
fn moved_by_user(placement: Placement, now: Option<PhysicalPosition<i32>>) -> bool {
    placement.moved || matches!((placement.set, now), (Some(set), Some(now)) if set != now)
}

/// Where the report the user moved goes for `height` logical pixels on a screen of `scale`, its
/// window now at `window`: its left and bottom edges stay where they are, so a new height grows or
/// shrinks it upward.
fn kept(window: Area, scale: f64, height: f64) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let size = size_on(scale, height);
    (
        PhysicalPosition::new(window.left, window.bottom - size.height as i32),
        size,
    )
}

/// A height the page asked for, within [`HEIGHTS`]; [`HEIGHT`] for one that is no number.
fn height_of(asked: f64) -> f64 {
    if asked.is_finite() {
        asked.clamp(HEIGHTS.0, HEIGHTS.1)
    } else {
        HEIGHT
    }
}

/// The core announced the report of game `game_id`: its window is made, hidden, once the screen is
/// free for it, and shows as its page has drawn the report ([`drawn`]). With the switch off, or in
/// a phase it does not show in, nothing is made.
pub(crate) fn on_report<R: Runtime>(app: &AppHandle<R>, game_id: i64) {
    let (Some(postgame), Some(service)) = (
        app.try_state::<PostGame>(),
        app.try_state::<Service>()
            .map(|service| service.inner().clone()),
    ) else {
        return;
    };
    if !wanted_now(&service) {
        debug!("post-game report: not wanted now");
        return;
    }
    let turn = {
        let mut state = postgame.lock();
        state.game_id = Some(game_id);
        state.turn += 1;
        // Its window starts at the corner, wherever the last report's was left.
        state.placement = Placement::default();
        state.turn
    };
    let user_state = postgame.user_state;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut waited = Duration::ZERO;
        loop {
            if !is_turn(&app, turn) || !wanted_now(&service) {
                info!("post-game report: no longer wanted before it showed");
                return;
            }
            let state = user_state();
            let in_front = service.client_pid().is_some_and(imp::in_front);
            match gate(state, in_front) {
                Gate::Show => break,
                Gate::Wait if waited >= RECHECK_LIMIT => {
                    info!(
                        ?state,
                        "post-game report: not shown, the screen stayed taken"
                    );
                    forget(&app, turn);
                    return;
                }
                Gate::Wait => {
                    if waited.is_zero() {
                        info!(?state, "post-game report: waits for the screen");
                    }
                    tokio::time::sleep(RECHECK).await;
                    waited += RECHECK;
                }
            }
        }
        let handle = app.clone();
        let made = app.run_on_main_thread(move || {
            // Made on the main thread, where its owner is, and where `close` takes it away: a
            // close asked for meanwhile comes after this, or ended the turn before it.
            if is_turn(&handle, turn)
                && handle.get_webview_window(LABEL).is_none()
                && let Err(error) = create(&handle)
            {
                warn!(%error, "the post-game report's window was not made");
            }
        });
        if let Err(error) = made {
            warn!(%error, "the main thread did not take the post-game report");
        }
    });
}

/// Whether report `turn` is still the latest, not closed since.
fn is_turn<R: Runtime>(app: &AppHandle<R>, turn: u64) -> bool {
    app.try_state::<PostGame>().is_some_and(|postgame| {
        let state = postgame.lock();
        state.turn == turn && state.game_id.is_some()
    })
}

/// Whether the window is for game `game_id`.
fn is_for<R: Runtime>(app: &AppHandle<R>, game_id: i64) -> bool {
    app.try_state::<PostGame>()
        .is_some_and(|postgame| postgame.lock().game_id == Some(game_id))
}

/// Report `turn` gave up before its window was made.
fn forget<R: Runtime>(app: &AppHandle<R>, turn: u64) {
    if let Some(postgame) = app.try_state::<PostGame>() {
        let mut state = postgame.lock();
        if state.turn == turn {
            state.game_id = None;
        }
    }
}

/// Makes the window, hidden. Unlike the match details panel's, it may be activated by a click.
/// Main thread.
fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    overlay::builder(app, LABEL, URL, WIDTH, HEIGHT).build()?;
    info!("post-game report's window ready");
    Ok(())
}

/// The page drew the report of game `game_id`, `height` logical pixels tall: the window goes to the
/// corner ([`place`]), or stays where the user moved it ([`kept`]), and shows without taking the
/// keyboard. Not for another game than the window's, nor once the phase or the switch no longer
/// wants it.
pub(crate) fn drawn<R: Runtime>(app: &AppHandle<R>, game_id: i64, height: f64) {
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || show(&handle, game_id, height_of(height)));
    if let Err(error) = queued {
        warn!(%error, "the main thread did not take the post-game report");
    }
}

/// [`drawn`]'s work. Main thread.
///
/// Where the user moved the window is told from where the shell last put it ([`Placement`]),
/// compared with the window's place now as each new height comes ([`moved_by_user`]); nothing
/// listens to the window's moves, which the shell's own placing makes too.
fn show<R: Runtime>(app: &AppHandle<R>, game_id: i64, height: f64) {
    let (Some(service), Some(postgame)) = (app.try_state::<Service>(), app.try_state::<PostGame>())
    else {
        return;
    };
    if !wanted_now(&service) {
        return;
    }
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let now = window.outer_position().ok();
    let moved = {
        let mut state = postgame.lock();
        if state.game_id != Some(game_id) {
            return;
        }
        state.placement.moved = moved_by_user(state.placement, now);
        state.placement.moved
    };
    let spot = if moved {
        where_left(&window, now, height)
    } else {
        corner(app, &service, height)
    };
    if let Some((position, size)) = spot {
        // Moved before it is sized, and once more after: a move onto a screen of another scale
        // has tao resize the window for that screen.
        let _ = window.set_position(position);
        let _ = window.set_size(size);
        let _ = window.set_position(position);
        let mut state = postgame.lock();
        if state.game_id == Some(game_id) {
            state.placement.set = Some(position);
        }
    }
    overlay::raise(&window);
    let _ = window.show();
    overlay::raise(&window);
    info!(moved, "post-game report shown");
}

/// The corner of the work area of the client's screen, or of the primary screen with no client
/// window, for the report of `height` logical pixels ([`place`]); `None` where no screen is known.
fn corner<R: Runtime>(
    app: &AppHandle<R>,
    service: &Service,
    height: f64,
) -> Option<(PhysicalPosition<i32>, PhysicalSize<u32>)> {
    let monitor = screen_point(service.client_pid().and_then(imp::client_monitor))
        .and_then(|(x, y)| app.monitor_from_point(x, y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let work = monitor.work_area();
    let work = Area {
        left: work.position.x,
        top: work.position.y,
        right: work.position.x + work.size.width as i32,
        bottom: work.position.y + work.size.height as i32,
    };
    Some(place(work, monitor.scale_factor(), height))
}

/// Where the window the user moved, now at `now`, stays for the report of `height` logical pixels
/// ([`kept`]), sized for the screen it is on now; `None` where the system did not say.
fn where_left<R: Runtime>(
    window: &WebviewWindow<R>,
    now: Option<PhysicalPosition<i32>>,
    height: f64,
) -> Option<(PhysicalPosition<i32>, PhysicalSize<u32>)> {
    let now = now?;
    let size = window.outer_size().ok()?;
    let scale = window.scale_factor().ok()?;
    let edges = Area {
        left: now.x,
        top: now.y,
        right: now.x + size.width as i32,
        bottom: now.y + size.height as i32,
    };
    Some(kept(edges, scale, height))
}

/// Takes the window away, hidden and then destroyed, if it is for `game_id` (any game's with
/// `None`): its page closed it, or the phase or the switch no longer wants it. On the main thread,
/// after a making already queued there.
pub(crate) fn close<R: Runtime>(app: &AppHandle<R>, game_id: Option<i64>) {
    if let Some(postgame) = app.try_state::<PostGame>() {
        let mut state = postgame.lock();
        if game_id.is_some_and(|game_id| state.game_id != Some(game_id)) {
            return;
        }
        state.game_id = None;
        state.turn += 1;
    }
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window(LABEL) {
            let _ = window.hide();
            if let Err(error) = window.destroy() {
                warn!(%error, "the post-game report's window did not go");
            }
        }
    });
    if let Err(error) = queued {
        warn!(%error, "the main thread did not take the post-game report away");
    }
}

/// The client's phase moved: the match found, champ select or a game takes the report away.
pub(crate) fn on_phase<R: Runtime>(app: &AppHandle<R>, phase: Phase) {
    if !shows_in(phase) {
        close(app, None);
    }
}

/// The settings changed: the switch turned off takes the report away.
pub(crate) fn on_settings<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    if !settings.general.post_game.enabled {
        close(app, None);
    }
}

/// 更多: the main window comes up and opens the share dialog of game `game_id`, and the report
/// goes. Nothing for another game than the window's.
pub(crate) fn open_share<R: Runtime>(app: &AppHandle<R>, game_id: i64) {
    if !is_for(app, game_id) {
        return;
    }
    window::show(app);
    if let Err(error) = app.emit_to(window::MAIN, OPEN_SHARE, OpenShare { game_id }) {
        warn!(%error, "the share dialog was not asked of the main window");
    }
    close(app, Some(game_id));
}

/// The report sent its share card out: the main window counts it for the Star invitation, as it
/// counts its own share dialog's.
pub(crate) fn note_shared<R: Runtime>(app: &AppHandle<R>) {
    if let Err(error) = app.emit_to(window::MAIN, SHARED, ()) {
        warn!(%error, "a share was not told to the main window");
    }
}

#[cfg(windows)]
mod imp {
    #![allow(unsafe_code)]

    use windows_sys::{
        Win32::{
            Foundation::{HWND, LPARAM, RECT},
            Graphics::Gdi::{
                GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
            },
            UI::{
                Shell::{QUERY_USER_NOTIFICATION_STATE, SHQueryUserNotificationState},
                WindowsAndMessaging::{
                    EnumWindows, GW_OWNER, GetForegroundWindow, GetWindow, GetWindowPlacement,
                    GetWindowThreadProcessId, IsWindowVisible, WINDOWPLACEMENT,
                },
            },
        },
        core::BOOL,
    };

    use super::Area;

    /// What `SHQueryUserNotificationState` says, as its number; `None` when the call failed.
    pub(super) fn user_state() -> Option<i32> {
        let mut state: QUERY_USER_NOTIFICATION_STATE = 0;
        // SAFETY: `state` is a writable value of the type the call writes.
        let result = unsafe { SHQueryUserNotificationState(&mut state) };
        (result >= 0).then_some(state)
    }

    /// The process `window` belongs to; 0 for a window gone since.
    fn pid_of(window: HWND) -> u32 {
        let mut pid = 0;
        // SAFETY: `pid` is a writable u32.
        unsafe { GetWindowThreadProcessId(window, &mut pid) };
        pid
    }

    /// Whether the foreground window is process `pid`'s.
    pub(super) fn in_front(pid: u32) -> bool {
        // SAFETY: no arguments; a null window is checked before it is used.
        let window = unsafe { GetForegroundWindow() };
        !window.is_null() && pid_of(window) == pid
    }

    /// `EnumWindows`' callback: each top-level window onto the `Vec<HWND>` that `list` points to.
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector `client_monitor` handed to EnumWindows, alive for the call.
        let list = unsafe { &mut *(list as *mut Vec<HWND>) };
        list.push(window);
        1
    }

    fn area(rect: RECT) -> Area {
        Area {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }

    /// The screen of the client's window, process `pid`'s largest visible top-level window that no
    /// other owns: the one it is on, or was on before it was minimized; `None` when it has none.
    pub(super) fn client_monitor(pid: u32) -> Option<Area> {
        let mut all: Vec<HWND> = Vec::new();
        // SAFETY: `collect` only pushes onto the vector the parameter points to, which outlives
        // the call and is used by nothing else meanwhile.
        unsafe { EnumWindows(Some(collect), &raw mut all as LPARAM) };
        // SAFETY: queries of window handles, writing only into the values passed; a window gone
        // since answers zero.
        unsafe {
            let (window, _) = all
                .into_iter()
                .filter(|&window| {
                    pid_of(window) == pid
                        && IsWindowVisible(window) != 0
                        && GetWindow(window, GW_OWNER).is_null()
                })
                .map(|window| {
                    // A minimized window's own rectangle is a sliver far off the screen.
                    let mut placement = WINDOWPLACEMENT {
                        length: size_of::<WINDOWPLACEMENT>() as u32,
                        ..WINDOWPLACEMENT::default()
                    };
                    let rect = if GetWindowPlacement(window, &mut placement) != 0 {
                        placement.rcNormalPosition
                    } else {
                        RECT::default()
                    };
                    let side = |from: i32, to: i32| i64::from(to.saturating_sub(from)).max(0);
                    (
                        window,
                        side(rect.left, rect.right) * side(rect.top, rect.bottom),
                    )
                })
                .max_by_key(|&(_, size)| size)?;
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
            if monitor.is_null() {
                return None;
            }
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(monitor, &mut info) == 0 {
                return None;
            }
            Some(area(info.rcMonitor))
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Area;

    pub(super) fn user_state() -> Option<i32> {
        None
    }

    pub(super) fn in_front(_: u32) -> bool {
        false
    }

    pub(super) fn client_monitor(_: u32) -> Option<Area> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};

    use super::*;

    /// A mock app with the core's service and the report's state, as the shell manages them, the
    /// user at a screen free for the report.
    fn app() -> (tauri::App<MockRuntime>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let app = mock_builder()
            .build(mock_context(noop_assets()))
            .expect("a mock app builds");
        app.manage(Service::new(
            dir.path().join("settings.json"),
            tauri::async_runtime::handle().inner().clone(),
        ));
        app.manage(PostGame {
            user_state: || Some(UserState::AcceptsNotifications),
            ..PostGame::default()
        });
        (app, dir)
    }

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area {
            left,
            top,
            right,
            bottom,
        }
    }

    fn at(
        left: i32,
        top: i32,
        width: u32,
        height: u32,
    ) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
        (
            PhysicalPosition::new(left, top),
            PhysicalSize::new(width, height),
        )
    }

    /// Waits up to five seconds for `done`.
    fn within_five_seconds(done: impl Fn() -> bool) -> bool {
        let start = Instant::now();
        while !done() {
            if start.elapsed() > Duration::from_secs(5) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }

    #[test]
    fn the_report_goes_flush_into_the_work_areas_bottom_right_corner() {
        // 1920×1080 at 100%, the taskbar 40 px at the bottom: against the taskbar and the right
        // edge, whatever the client's window covers.
        let work = area(0, 0, 1920, 1040);
        assert_eq!(place(work, 1.0, HEIGHT), at(1548, 724, 372, 316));
        // The page's own height.
        assert_eq!(place(work, 1.0, 334.0), at(1548, 706, 372, 334));
        // 2560×1440 at 100%.
        assert_eq!(
            place(area(0, 0, 2560, 1400), 1.0, HEIGHT),
            at(2188, 1084, 372, 316)
        );
        // 1366×768: the same width, in the corner.
        assert_eq!(
            place(area(0, 0, 1366, 728), 1.0, HEIGHT),
            at(994, 412, 372, 316)
        );
    }

    #[test]
    fn the_report_is_sized_for_its_screens_scale() {
        // 2560×1440 at 125%, a 48 px taskbar.
        assert_eq!(
            place(area(0, 0, 2560, 1392), 1.25, HEIGHT),
            at(2095, 997, 465, 395)
        );
        // 1920×1080 at 150%, a 48 px taskbar.
        assert_eq!(
            place(area(0, 0, 1920, 1032), 1.5, HEIGHT),
            at(1362, 558, 558, 474)
        );
    }

    #[test]
    fn the_report_goes_to_any_screen_whatever_its_coordinates_and_its_taskbar() {
        // A screen left of the primary one.
        let left = area(-1920, 0, 0, 1040);
        assert_eq!(place(left, 1.0, HEIGHT), at(-372, 724, 372, 316));
        // One above it.
        let above = area(0, -1080, 1920, -40);
        assert_eq!(place(above, 1.0, HEIGHT), at(1548, -356, 372, 316));
        // The taskbar on the left, at the top or on the right: only the work area says so, and
        // the report goes down to the screen's bottom edge.
        assert_eq!(
            place(area(48, 0, 1920, 1080), 1.0, HEIGHT),
            at(1548, 764, 372, 316)
        );
        assert_eq!(
            place(area(0, 40, 1920, 1080), 1.0, HEIGHT),
            at(1548, 764, 372, 316)
        );
        assert_eq!(
            place(area(0, 0, 1872, 1080), 1.0, HEIGHT),
            at(1500, 764, 372, 316)
        );
    }

    #[test]
    fn the_report_goes_on_the_clients_screen_or_with_no_client_window_on_the_primary_one() {
        assert_eq!(
            screen_point(None),
            None,
            "no client window: the primary screen"
        );
        assert_eq!(
            screen_point(Some(area(0, 0, 1920, 1080))),
            Some((960.0, 540.0))
        );
        assert_eq!(
            screen_point(Some(area(-1920, -200, 0, 880))),
            Some((-960.0, 340.0))
        );
    }

    #[test]
    fn a_report_counts_as_moved_once_it_is_not_where_the_shell_last_put_it() {
        let corner = PhysicalPosition::new(1548, 724);
        let elsewhere = PhysicalPosition::new(600, 300);
        let placed = |set, moved| Placement { set, moved };
        for (placement, now, moved, why) in [
            (
                placed(None, false),
                Some(elsewhere),
                false,
                "not placed yet: made hidden wherever the system put it",
            ),
            (placed(None, false), None, false, "not placed yet"),
            (
                placed(Some(corner), false),
                Some(corner),
                false,
                "where the shell put it",
            ),
            (
                placed(Some(corner), false),
                Some(elsewhere),
                true,
                "dragged away",
            ),
            (
                placed(Some(corner), false),
                Some(PhysicalPosition::new(1547, 724)),
                true,
                "a pixel counts",
            ),
            (
                placed(Some(corner), false),
                None,
                false,
                "the system did not say",
            ),
            (
                placed(Some(elsewhere), true),
                Some(elsewhere),
                true,
                "kept where the user left it, it stays theirs",
            ),
            (
                placed(Some(corner), true),
                Some(corner),
                true,
                "dragged back to the corner by hand, it stays theirs",
            ),
            (placed(Some(elsewhere), true), None, true, "moved before"),
        ] {
            assert_eq!(moved_by_user(placement, now), moved, "{why}");
        }
    }

    #[test]
    fn a_moved_report_keeps_its_left_and_bottom_edges_as_its_height_changes() {
        // Dragged to the middle of a screen at 100%: 已复制 makes it 18 px taller, upward.
        let window = area(600, 300, 972, 616);
        assert_eq!(kept(window, 1.0, 334.0), at(600, 282, 372, 334));
        assert_eq!(
            kept(window, 1.0, HEIGHT),
            at(600, 300, 372, 316),
            "as tall: where it is"
        );
        assert_eq!(
            kept(window, 1.0, 300.0),
            at(600, 316, 372, 300),
            "shorter: down to its bottom edge"
        );
        // On a screen left of the primary one, at 150%.
        let window = area(-1500, 300, -942, 774);
        assert_eq!(kept(window, 1.5, 334.0), at(-1500, 273, 558, 501));
    }

    #[test]
    fn a_height_the_page_asks_for_stays_within_reason() {
        assert_eq!(height_of(334.0), 334.0);
        assert_eq!(height_of(10.0), HEIGHTS.0);
        assert_eq!(height_of(5000.0), HEIGHTS.1);
        assert_eq!(height_of(f64::NAN), HEIGHT);
        assert_eq!(height_of(f64::INFINITY), HEIGHT);
    }

    #[test]
    fn the_report_shows_after_a_game_and_in_the_lobby_never_in_champ_select_or_a_game() {
        for (phase, shows) in [
            (Phase::EndOfGame, true),
            (Phase::Lobby, true),
            (Phase::Matchmaking, true),
            (Phase::None, true),
            (Phase::ReadyCheck, false),
            (Phase::ChampSelect, false),
            (Phase::GameStart, false),
            (Phase::InProgress, false),
            (Phase::Reconnect, false),
            (Phase::WaitingForStats, false),
            (Phase::PreEndOfGame, false),
            (Phase::Unknown, false),
        ] {
            assert_eq!(shows_in(phase), shows, "{phase:?}");
        }
        let mut settings = Settings::default();
        assert!(wanted(&settings, Phase::EndOfGame), "on by default");
        settings.general.post_game.enabled = false;
        assert!(!wanted(&settings, Phase::EndOfGame));
    }

    #[test]
    fn the_report_waits_for_a_screen_in_full_screen_unless_the_client_is_in_front() {
        for (value, state) in [
            (1, UserState::NotPresent),
            (2, UserState::Busy),
            (3, UserState::FullScreen),
            (4, UserState::Presentation),
            (5, UserState::AcceptsNotifications),
            (6, UserState::QuietTime),
            (7, UserState::App),
        ] {
            assert_eq!(UserState::from_quns(value), Some(state), "{value}");
        }
        assert_eq!(UserState::from_quns(0), None);
        assert_eq!(UserState::from_quns(8), None);

        use Gate::{Show, Wait};
        use UserState::*;
        for (state, client_in_front, wanted) in [
            (Some(AcceptsNotifications), false, Show),
            (Some(QuietTime), false, Show),
            (Some(App), false, Show),
            (None, false, Show),
            (Some(Busy), false, Wait),
            (Some(FullScreen), false, Wait),
            (Some(Presentation), false, Wait),
            (Some(NotPresent), false, Wait),
            // The client as large as the screen, taken for a program in full screen.
            (Some(Busy), true, Show),
            (Some(FullScreen), true, Show),
            (Some(Presentation), true, Wait),
            (Some(NotPresent), true, Wait),
        ] {
            assert_eq!(
                gate(state, client_in_front),
                wanted,
                "{state:?}, the client in front {client_in_front}"
            );
        }
    }

    #[test]
    fn with_the_switch_off_no_window_is_made() {
        let (app, _dir) = app();
        let app = app.handle();
        let service = app.state::<Service>();
        let mut settings = service.settings();
        settings.general.post_game.enabled = false;
        service.set_settings(settings).unwrap();

        on_report(app, 7);
        assert_eq!(app.state::<PostGame>().lock().game_id, None);
        assert!(app.get_webview_window(LABEL).is_none());
    }

    // The mock runtime destroys a window without telling tauri, which keeps finding it: a close
    // shows in the report's state.

    #[test]
    fn a_report_is_made_for_its_game_and_goes_with_champ_select() {
        let (app, _dir) = app();
        let app = app.handle();
        on_report(app, 7);
        assert!(
            within_five_seconds(|| app.get_webview_window(LABEL).is_some()),
            "the window made"
        );
        assert!(is_for(app, 7));

        // Another game's page, or one shown before, closes nothing, nor opens its share dialog.
        close(app, Some(8));
        open_share(app, 8);
        assert!(is_for(app, 7));

        on_phase(app, Phase::Lobby);
        on_phase(app, Phase::Matchmaking);
        assert!(is_for(app, 7), "the lobby and the queue keep it");
        on_phase(app, Phase::ChampSelect);
        assert!(!is_for(app, 7), "champ select takes it");
        assert_eq!(app.state::<PostGame>().lock().game_id, None);
    }

    #[test]
    fn the_page_closes_its_own_report_and_the_switch_turned_off_any() {
        let (app, _dir) = app();
        let app = app.handle();
        on_report(app, 7);
        assert!(within_five_seconds(|| app
            .get_webview_window(LABEL)
            .is_some()));
        close(app, Some(7));
        assert!(!is_for(app, 7));

        on_report(app, 9);
        assert!(is_for(app, 9));
        let mut settings = Settings::default();
        on_settings(app, &settings);
        assert!(is_for(app, 9), "on, it stays");
        settings.general.post_game.enabled = false;
        on_settings(app, &settings);
        assert!(!is_for(app, 9));
    }

    #[test]
    fn a_report_whose_phase_ended_before_it_was_made_is_not_made() {
        let (app, _dir) = app();
        let app = app.handle();
        let postgame = app.state::<PostGame>();
        let turn = {
            let mut state = postgame.lock();
            state.game_id = Some(7);
            state.turn += 1;
            state.turn
        };
        assert!(is_turn(app, turn));
        on_phase(app, Phase::ReadyCheck);
        assert!(!is_turn(app, turn), "the wait and the making stop");
        on_report(app, 8);
        assert!(is_turn(app, turn + 2), "the next report is its own turn");
    }

    #[test]
    fn each_report_starts_at_the_corner_again() {
        let (app, _dir) = app();
        let app = app.handle();
        on_report(app, 7);
        let moved = Placement {
            set: Some(PhysicalPosition::new(600, 300)),
            moved: true,
        };
        app.state::<PostGame>().lock().placement = moved;
        on_report(app, 8);
        assert_eq!(
            app.state::<PostGame>().lock().placement,
            Placement::default()
        );
    }
}
