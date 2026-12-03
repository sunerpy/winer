//! Match details (对局详情): both teams above the game while its shortcut is held
//! (`general.details_hotkey`, off by default), as WeGame's own long press of ~ showed them. The
//! panel is a window of winer's own: opaque, above every other, and never the one that has the
//! keyboard, so the game stays the foreground window from the press to the release. Nothing is
//! drawn into the game, injected into it or read from it: the teams are the core's game view, as
//! the window's 对局 page shows them.
//!
//! The panel exists while a game runs with the shortcut set: made hidden as the game loads, so a
//! press shows it at once, and gone with the game. Over a game in full screen (`WindowMode` 0) it
//! shows as well: Windows' fullscreen optimizations draw most such games like a borderless window,
//! with other windows above them. A game in true exclusive full screen may leave it instead, or
//! minimize; should the game leave the front as the panel shows over it in full screen, the panel
//! goes, shows over full screen no more in this run, and the activity feed says so once a game.
//!
//! How the window keeps out of the game's way, by what tauri 2.11.5 and tao 0.35.3 do on Windows:
//! built with `focused(false)`, every `show()` is `ShowWindow(SW_SHOWNOACTIVATE)` and its page never
//! takes the focus as it loads; `focusable(false)` is `WS_EX_NOACTIVATE`, kept through every style
//! tao writes; and a hidden window of winer's own owns it, which keeps it off the taskbar and out
//! of Alt+Tab (tao gives every window without an owner `WS_EX_APPWINDOW`, and rewrites the style at
//! each show). Owned by the main window instead, it would be taken off the top whenever the main
//! window is (`hotkey::unpin`), and hidden while that one is minimized. Disabled once it is up
//! (tao's rewrite at each show clears `WS_DISABLED`), it takes no click, nor does its page: a click
//! meant for the game lands nowhere rather than giving the page the keyboard.

use std::{
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewUrl, WebviewWindowBuilder,
    window::Color,
};
use tracing::{debug, info, warn};
use winer_core::{
    Service, Settings,
    backup::WindowMode,
    settings::DetailsMode,
    view::{NoticeKind, Phase},
};

use crate::{game_keys::Motion, window};

/// The panel's window.
pub(crate) const LABEL: &str = "details";
/// The page it loads: the window's own, which draws the panel alone when asked so.
const URL: &str = "index.html?details";
/// Its size in logical pixels: the two teams side by side, five players each.
const WIDTH: f64 = 1080.0;
const HEIGHT: f64 = 560.0;
/// How often a panel that is up looks whether the game is still the foreground window.
const WATCH: Duration = Duration::from_millis(150);
/// Held, the keyboard repeats the key many times a second; a panel up this long without hearing it
/// takes its release as lost (the keyboard hook removed, say). Another key pressed meanwhile also
/// stops the repeats, so this is far longer than a glance at the panel.
const HELD_LIMIT: Duration = Duration::from_secs(15);
/// The main window's own background, painted before the page is.
const BACKGROUND: Color = Color(0x0b, 0x11, 0x18, 0xff);
/// A game in full screen that leaves the front this soon after the panel showed over it left it
/// for the panel (it left full screen, or minimized), not for the user.
const FULL_SCREEN_GRACE: Duration = Duration::from_secs(2);
/// When a panel up over a game in full screen logs how the game is doing, for the record.
const FULL_SCREEN_CHECK: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(crate) struct Details {
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    /// The panel is up.
    shown: bool,
    /// Counts the panel's showings and hidings: a watch over one that is no longer the latest
    /// stops.
    showing: u64,
    /// The game's window mode, as its settings said when last read this game.
    mode: Option<WindowMode>,
    /// A game in full screen left the front as the panel showed over it: in this run, the panel
    /// shows over full screen no more. Kept from game to game.
    full_screen_failed: bool,
    /// The full-screen notice was given in this game.
    told: bool,
    /// When the shortcut's key last went down or repeated while the panel was up.
    heard: Option<Instant>,
}

impl Details {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// What a key event of the shortcut (`motion`) does with the panel, up (`shown`) or not, under
/// `mode`: shows it (`Some(true)`), hides it (`Some(false)`) or leaves it as it is.
fn decide(mode: DetailsMode, motion: Motion, shown: bool) -> Option<bool> {
    match (mode, motion) {
        (_, Motion::Repeat) => None,
        (DetailsMode::Hold, Motion::Down) => (!shown).then_some(true),
        (DetailsMode::Hold, Motion::Up) => shown.then_some(false),
        (DetailsMode::Toggle, Motion::Down) => Some(!shown),
        (DetailsMode::Toggle, Motion::Up) => None,
    }
}

/// Whether a panel up under `mode` has gone too long without hearing its key (`heard`, at `now`).
fn lost_release(mode: DetailsMode, heard: Option<Instant>, now: Instant) -> bool {
    mode == DetailsMode::Hold && heard.is_some_and(|heard| now.duration_since(heard) > HELD_LIMIT)
}

/// Whether a game that left the front `since` the panel showed over it, in full screen or not,
/// left it for the panel.
fn left_for_the_panel(full_screen: bool, since: Duration) -> bool {
    full_screen && since <= FULL_SCREEN_GRACE
}

/// The shortcut's key did `motion` in the game, the game's window in front as it went down. Main
/// thread.
pub(crate) fn on_key<R: Runtime>(app: &AppHandle<R>, motion: Motion) {
    let Some(details) = app.try_state::<Details>() else {
        return;
    };
    if motion != Motion::Up {
        let mut state = details.lock();
        if state.shown {
            state.heard = Some(Instant::now());
        }
    }
    // Many a second while held: nothing more to do for one.
    if motion == Motion::Repeat {
        return;
    }
    let Some(service) = app.try_state::<Service>() else {
        return;
    };
    let mode = service.settings().general.details_mode;
    let shown = details.lock().shown;
    match decide(mode, motion, shown) {
        Some(true) => show(app),
        Some(false) => hide(app),
        None => {}
    }
}

/// The client's phase moved: a game that starts gets its panel, one that ends takes it away.
pub(crate) fn on_phase<R: Runtime>(app: &AppHandle<R>, phase: Phase) {
    if phase.in_game() {
        prepare(app);
    } else {
        close(app);
    }
}

/// The settings changed: the shortcut set during a game makes the panel, cleared it takes it away.
pub(crate) fn on_settings<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    if settings.general.details_hotkey.is_none() {
        close(app);
    } else if app
        .try_state::<Service>()
        .is_some_and(|service| service.phase().in_game())
    {
        prepare(app);
    }
}

/// Whether the panel is wanted now: its shortcut set and a game running.
fn wanted(service: &Service) -> bool {
    service.settings().general.details_hotkey.is_some() && service.phase().in_game()
}

/// Reads the game's window mode, then makes the panel for the game being played, hidden, unless the
/// shortcut is off or the panel is there already. With the shortcut off, nothing is read.
fn prepare<R: Runtime>(app: &AppHandle<R>) {
    let Some(service) = app
        .try_state::<Service>()
        .map(|service| service.inner().clone())
    else {
        return;
    };
    if !wanted(&service) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mode = service.game_window_mode().await.unwrap_or_else(|error| {
            debug!(%error, "the game's window mode was not read");
            None
        });
        // The shortcut may have been cleared, or the game ended, while the settings were read.
        let still = wanted(&service);
        if let Some(details) = app.try_state::<Details>() {
            details.lock().mode = mode;
        }
        if !still {
            return;
        }
        if mode == Some(WindowMode::FullScreen) {
            info!("the game runs in full screen: match details will try to show above it");
        }
        let handle = app.clone();
        let made = app.run_on_main_thread(move || {
            // Made on the main thread, where its owner is, one at a time, and where `close` takes
            // it away: a close asked for meanwhile comes after this.
            if wanted(&service)
                && handle.get_webview_window(LABEL).is_none()
                && let Err(error) = create(&handle)
            {
                warn!(%error, "the match details panel was not made");
            }
        });
        if let Err(error) = made {
            warn!(%error, "the main thread did not take the match details panel");
        }
    });
}

/// Makes the panel, hidden. Main thread.
fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(URL.into()))
        .title("winer")
        .inner_size(WIDTH, HEIGHT)
        .visible(false)
        // Every show is SW_SHOWNOACTIVATE, and the page does not take the focus as it loads.
        .focused(false)
        // WS_EX_NOACTIVATE.
        .focusable(false)
        .always_on_top(true)
        // Without it tao puts the window on the taskbar as it makes it.
        .skip_taskbar(true)
        .decorations(false)
        // Nor a resize border, whose drag would start a move loop that takes the focus.
        .resizable(false)
        .shadow(false)
        .background_color(BACKGROUND)
        // The same as the main window's: one browser process serves both, and refuses a WebView
        // that asks for other arguments.
        .additional_browser_args(&window::browser_args_now());
    imp::owned(builder).build()?;
    info!("match details panel ready");
    Ok(())
}

/// Hides and takes away the panel, if there is one; the next game reads its window mode again. On
/// the main thread, after a making already queued there: one under way is not missed.
fn close<R: Runtime>(app: &AppHandle<R>) {
    if let Some(details) = app.try_state::<Details>() {
        let mut state = details.lock();
        *state = State {
            showing: state.showing + 1,
            full_screen_failed: state.full_screen_failed,
            ..State::default()
        };
    }
    let handle = app.clone();
    let queued = app.run_on_main_thread(move || {
        if let Some(panel) = handle.get_webview_window(LABEL) {
            let _ = panel.hide();
            if let Err(error) = panel.destroy() {
                warn!(%error, "the match details panel did not go");
            }
        }
    });
    if let Err(error) = queued {
        warn!(%error, "the main thread did not take the match details panel away");
    }
}

/// Brings the panel up above the game, which keeps the keyboard. Main thread.
fn show<R: Runtime>(app: &AppHandle<R>) {
    let (Some(details), Some(service)) = (app.try_state::<Details>(), app.try_state::<Service>())
    else {
        return;
    };
    let mut state = details.lock();
    let full_screen = state.mode == Some(WindowMode::FullScreen);
    if full_screen && state.full_screen_failed {
        let tell = !std::mem::replace(&mut state.told, true);
        drop(state);
        info!("match details asked for over a game in full screen, where it made the game leave");
        if tell {
            service.report(NoticeKind::DetailsFullScreen);
        }
        // The game may have left full screen since it started.
        prepare(app);
        return;
    }
    let Some(panel) = app.get_webview_window(LABEL) else {
        drop(state);
        info!("match details asked for before its panel was made");
        prepare(app);
        return;
    };
    // The game left the front between the press and now: nothing to show the panel over.
    let Some((game, window)) = imp::game_area() else {
        return;
    };
    state.shown = true;
    state.showing += 1;
    state.heard = Some(Instant::now());
    let showing = state.showing;
    drop(state);
    let center = (
        f64::from(game.left + game.right) / 2.0,
        f64::from(game.top + game.bottom) / 2.0,
    );
    let scale = app
        .monitor_from_point(center.0, center.1)
        .ok()
        .flatten()
        .map_or(1.0, |monitor| monitor.scale_factor());
    let (position, size) = layout(game, scale);
    // Moved before it is sized, and once more after: a move onto a screen of another scale has
    // tao resize the window for that screen.
    let _ = panel.set_position(position);
    let _ = panel.set_size(size);
    let _ = panel.set_position(position);
    imp::raise(&panel);
    let _ = panel.show();
    // Once up: the style tao wrote as it showed the window let it take clicks again.
    imp::take_no_input(&panel);
    imp::raise(&panel);
    if full_screen {
        info!("match details shown over a game in full screen");
    }
    watch(
        app.clone(),
        Watched {
            showing,
            mode: service.settings().general.details_mode,
            full_screen,
            game: window,
        },
    );
}

/// Takes the panel down. Main thread.
fn hide<R: Runtime>(app: &AppHandle<R>) {
    if let Some(details) = app.try_state::<Details>() {
        let mut state = details.lock();
        state.shown = false;
        state.showing += 1;
        state.heard = None;
    }
    if let Some(panel) = app.get_webview_window(LABEL) {
        let _ = panel.hide();
    }
}

/// One showing of the panel, as its watch follows it.
#[derive(Clone, Copy)]
struct Watched {
    /// Its number ([`State::showing`]).
    showing: u64,
    mode: DetailsMode,
    /// Over a game in full screen.
    full_screen: bool,
    /// The game's window, as a handle's address.
    game: usize,
}

/// While the panel is up from `watched`'s showing, looks every [`WATCH`] whether the game is still
/// the foreground window, and takes the panel down once it is not: a release the hook never heard
/// (the secure desktop of Ctrl+Alt+Del or a consent prompt, the screen locked) cannot keep it up
/// over whatever comes in front, nor can the toggle's second press that never came. Held, it also
/// comes down once its key has gone unheard for [`HELD_LIMIT`]. Over a game in full screen, it logs
/// how the game is doing a second on, and a game that left the front within [`FULL_SCREEN_GRACE`]
/// keeps the panel off full screen from then on. Ends with the showing: hidden, or shown again.
fn watch<R: Runtime>(app: AppHandle<R>, watched: Watched) {
    let current = move |app: &AppHandle<R>| {
        app.try_state::<Details>().is_some_and(|details| {
            let state = details.lock();
            state.shown && state.showing == watched.showing
        })
    };
    let unheard = move |app: &AppHandle<R>| {
        app.try_state::<Details>()
            .is_some_and(|details| lost_release(watched.mode, details.lock().heard, Instant::now()))
    };
    let shown_at = Instant::now();
    let spawned = std::thread::Builder::new()
        .name("winer-details-watch".into())
        .spawn(move || {
            let mut checked = !watched.full_screen;
            while current(&app) {
                std::thread::sleep(WATCH);
                let in_front = imp::game_in_front();
                if !checked && shown_at.elapsed() >= FULL_SCREEN_CHECK {
                    checked = true;
                    info!(
                        in_front,
                        minimized = imp::is_minimized(watched.game),
                        "match details over a game in full screen, a second on"
                    );
                }
                let reason = if !in_front {
                    "the game left the foreground"
                } else if unheard(&app) {
                    "the shortcut's key went unheard"
                } else {
                    continue;
                };
                let since = shown_at.elapsed();
                let failed = !in_front && left_for_the_panel(watched.full_screen, since);
                let minimized = imp::is_minimized(watched.game);
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if !current(&handle) {
                        return;
                    }
                    info!(reason, "match details hidden");
                    hide(&handle);
                    if failed {
                        warn!(
                            minimized,
                            after_ms = since.as_millis() as u64,
                            "the game in full screen left the front as match details showed: \
                             not shown over full screen again in this run"
                        );
                        fail_full_screen(&handle);
                    }
                });
                return;
            }
        });
    if let Err(error) = spawned {
        warn!(%error, "the match details panel is not watched");
    }
}

/// The panel made a game in full screen leave the front: no more over full screen in this run, and
/// the activity feed says so, once a game. Main thread.
fn fail_full_screen<R: Runtime>(app: &AppHandle<R>) {
    let (Some(details), Some(service)) = (app.try_state::<Details>(), app.try_state::<Service>())
    else {
        return;
    };
    let tell = {
        let mut state = details.lock();
        state.full_screen_failed = true;
        !std::mem::replace(&mut state.told, true)
    };
    if tell {
        service.report(NoticeKind::DetailsFullScreen);
    }
}

/// The game's window, in physical pixels: its edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Area {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

/// Where the panel goes over the game's window `game`, on a screen of `scale`: across the middle,
/// a little below the top, and within the window however small it is.
fn layout(game: Area, scale: f64) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let (game_width, game_height) = (
        f64::from((game.right - game.left).max(1)),
        f64::from((game.bottom - game.top).max(1)),
    );
    let width = (WIDTH * scale).min(game_width).round();
    let height = (HEIGHT * scale).min(game_height).round();
    let left = f64::from(game.left) + ((game_width - width) / 2.0).floor();
    // A tenth of the room left above it, so the scoreboard's corner and the minimap stay clear.
    let top = f64::from(game.top) + ((game_height - height) / 10.0).floor();
    (
        PhysicalPosition::new(left as i32, top as i32),
        PhysicalSize::new(width as u32, height as u32),
    )
}

#[cfg(windows)]
mod imp {
    #![allow(unsafe_code)]

    use std::{ptr::null, sync::OnceLock};

    use tauri::{Runtime, WebviewWindow, WebviewWindowBuilder};
    use tracing::warn;
    use windows_sys::Win32::{
        Foundation::{HWND, RECT},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::EnableWindow,
            WindowsAndMessaging::{
                CreateWindowExW, GetWindowRect, HWND_TOPMOST, IsIconic, SWP_NOACTIVATE, SWP_NOMOVE,
                SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowPos, WS_EX_TOOLWINDOW, WS_POPUP,
            },
        },
    };

    use super::Area;
    use crate::game_chat;

    /// The panel's owner, made once and never shown, as a window handle's address: `None` when
    /// the system refused it.
    static OWNER: OnceLock<Option<usize>> = OnceLock::new();

    /// `builder` owned by a window of winer's own that is never shown. Main thread: the owner is
    /// that thread's, as the panel is.
    pub(super) fn owned<R: Runtime, M: tauri::Manager<R>>(
        builder: WebviewWindowBuilder<'_, R, M>,
    ) -> WebviewWindowBuilder<'_, R, M> {
        let owner = *OWNER.get_or_init(|| {
            let class: Vec<u16> = "STATIC".encode_utf16().chain([0]).collect();
            // SAFETY: a plain window of a system class, never shown; the class name outlives the
            // call, and a refusal yields null, checked here.
            let window = unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    class.as_ptr(),
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    GetModuleHandleW(null()),
                    null(),
                )
            };
            if window.is_null() {
                warn!(error = %std::io::Error::last_os_error(), "the match details panel has no owner");
                None
            } else {
                Some(window as usize)
            }
        });
        match owner {
            Some(owner) => builder.owner_raw(windows::Win32::Foundation::HWND(owner as *mut _)),
            None => builder,
        }
    }

    fn hwnd<R: Runtime>(panel: &WebviewWindow<R>) -> Option<HWND> {
        panel.hwnd().ok().map(|hwnd| hwnd.0)
    }

    /// Disabled, the window takes neither clicks nor keys, so nothing on it can take the focus.
    pub(super) fn take_no_input<R: Runtime>(panel: &WebviewWindow<R>) {
        if let Some(hwnd) = hwnd(panel) {
            // SAFETY: the panel's own window, alive while `panel` is.
            unsafe { EnableWindow(hwnd, 0) };
        }
    }

    /// Puts the panel at the top of the windows kept above the others, without activating it or
    /// moving its owner: tao sets the place once, as the window is made.
    pub(super) fn raise<R: Runtime>(panel: &WebviewWindow<R>) {
        if let Some(hwnd) = hwnd(panel) {
            // SAFETY: the panel's own window, alive while `panel` is.
            unsafe {
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                );
            }
        }
    }

    /// The game's window, when it is the foreground window: its edges, and its handle's address.
    pub(super) fn game_area() -> Option<(Area, usize)> {
        let (window, _) = game_chat::game_window_in_front()?;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: `rect` is written by the call; a window gone since yields 0, checked here.
        (unsafe { GetWindowRect(window, &mut rect) } != 0).then_some((
            Area {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            },
            window as usize,
        ))
    }

    /// Whether the window at `window`'s address is minimized; a window gone since is not.
    pub(super) fn is_minimized(window: usize) -> bool {
        // SAFETY: any handle may be asked about; one no longer a window answers 0.
        unsafe { IsIconic(window as HWND) != 0 }
    }

    pub(super) fn game_in_front() -> bool {
        game_chat::game_in_front()
    }
}

#[cfg(not(windows))]
mod imp {
    use tauri::{Runtime, WebviewWindow, WebviewWindowBuilder};

    use super::Area;

    pub(super) fn owned<R: Runtime, M: tauri::Manager<R>>(
        builder: WebviewWindowBuilder<'_, R, M>,
    ) -> WebviewWindowBuilder<'_, R, M> {
        builder
    }

    pub(super) fn take_no_input<R: Runtime>(_: &WebviewWindow<R>) {}

    pub(super) fn raise<R: Runtime>(_: &WebviewWindow<R>) {}

    pub(super) fn game_area() -> Option<(Area, usize)> {
        None
    }

    pub(super) fn is_minimized(_: usize) -> bool {
        false
    }

    pub(super) fn game_in_front() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_it_shows_until_let_go_and_toggled_one_press_shows_and_the_next_hides() {
        use DetailsMode::{Hold, Toggle};
        use Motion::{Down, Repeat, Up};
        // mode, what the key did, shown: what happens
        for (mode, motion, shown, outcome) in [
            (Hold, Down, false, Some(true)),
            (Hold, Down, true, None),
            (Hold, Repeat, true, None),
            (Hold, Repeat, false, None),
            (Hold, Up, true, Some(false)),
            (Hold, Up, false, None),
            (Toggle, Down, false, Some(true)),
            (Toggle, Down, true, Some(false)),
            (Toggle, Repeat, true, None),
            (Toggle, Up, true, None),
            (Toggle, Up, false, None),
        ] {
            assert_eq!(
                decide(mode, motion, shown),
                outcome,
                "{mode:?}, {motion:?}, shown {shown}"
            );
        }
    }

    #[test]
    fn a_full_screen_game_leaving_the_front_at_once_left_it_for_the_panel() {
        assert!(left_for_the_panel(true, Duration::from_millis(300)));
        assert!(left_for_the_panel(true, FULL_SCREEN_GRACE));
        assert!(
            !left_for_the_panel(true, Duration::from_secs(3)),
            "later, the user switched away"
        );
        assert!(
            !left_for_the_panel(false, Duration::from_millis(300)),
            "a game in a window may leave for anything"
        );
    }

    #[test]
    fn a_held_panel_whose_key_goes_unheard_too_long_takes_its_release_as_lost() {
        let start = Instant::now();
        let later = |seconds| start + Duration::from_secs(seconds);
        assert!(!lost_release(DetailsMode::Hold, Some(start), later(15)));
        assert!(lost_release(DetailsMode::Hold, Some(start), later(16)));
        assert!(
            !lost_release(DetailsMode::Toggle, Some(start), later(600)),
            "toggled, it stays until pressed again"
        );
        assert!(!lost_release(DetailsMode::Hold, None, later(600)), "not up");
    }

    #[test]
    fn the_panel_sits_across_the_middle_a_little_below_the_top_and_within_the_game() {
        let screen = Area {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        assert_eq!(
            layout(screen, 1.0),
            (PhysicalPosition::new(420, 52), PhysicalSize::new(1080, 560))
        );
        let (position, size) = layout(screen, 1.5);
        assert_eq!(size, PhysicalSize::new(1620, 840), "scaled for the screen");
        assert_eq!(position, PhysicalPosition::new(150, 24));
        let second = Area {
            left: 1920,
            top: -200,
            right: 1920 + 2560,
            bottom: -200 + 1440,
        };
        let (position, size) = layout(second, 1.25);
        assert_eq!(size, PhysicalSize::new(1350, 700));
        assert_eq!(
            position,
            PhysicalPosition::new(1920 + 605, -200 + 74),
            "on the game's own screen, wherever that one is"
        );
        let small = Area {
            left: 100,
            top: 100,
            right: 900,
            bottom: 600,
        };
        assert_eq!(
            layout(small, 1.0),
            (PhysicalPosition::new(100, 100), PhysicalSize::new(800, 500)),
            "a small game window: no larger than it"
        );
    }
}
