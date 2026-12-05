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
//! An experimental switch (`general.details_full_screen_force`, off by default) does not back off:
//! over full screen the panel shows at every press and stays up with the game out of the front, up
//! to [`HELD_LIMIT`] out of it, its shortcut heard from any window meanwhile (`game_keys`); turned
//! off, it takes such a panel down. Once the panel goes, a game that left the front for it is
//! asked back once (`SetForegroundWindow`), unless winer's own window has the focus or another
//! desktop takes the input ([`bring_back`]). Over full screen, in either way, the log records what
//! is in front as the panel shows and whether the game is back in front after it goes.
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
    fmt,
    sync::{Mutex, MutexGuard},
    thread,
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

use crate::{game_keys::Motion, hotkey, window};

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
/// stops the repeats, so this is far longer than a glance at the panel. A panel kept up over a game
/// in full screen also goes once the game has been out of the front this long, held or toggled: a
/// second press that never reached the hook cannot keep it up for the rest of the game.
const HELD_LIMIT: Duration = Duration::from_secs(15);
/// The main window's own background, painted before the page is.
const BACKGROUND: Color = Color(0x0b, 0x11, 0x18, 0xff);
/// A game in full screen that leaves the front this soon after the panel showed over it left it
/// for the panel (it left full screen, or minimized), not for the user.
const FULL_SCREEN_GRACE: Duration = Duration::from_secs(2);
/// When a panel shown over a game in full screen logs what is in front a second time, for the
/// record: the first is as the watch first looks, a [`WATCH`] on.
const FULL_SCREEN_CHECK: Duration = Duration::from_secs(1);
/// How long the log waits, once the panel over a game in full screen is gone, for the game to be
/// in front again, and how often it looks.
const COME_BACK: Duration = Duration::from_secs(2);
const COME_BACK_POLL: Duration = Duration::from_millis(50);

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
    /// The showing up now: what its going does next depends on it.
    watched: Option<Watched>,
    /// Since when the game has been out of the front, as the watch of a panel kept up over full
    /// screen last saw it; `None` while it is in front.
    out_since: Option<Instant>,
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

/// What the watch sees of the game as it looks, every [`WATCH`] while the panel is up.
#[derive(Clone, Copy, Debug)]
struct Look {
    /// The game's window is the foreground window.
    in_front: bool,
    /// The shortcut's key has gone unheard too long ([`lost_release`]).
    unheard: bool,
    /// The input desktop is not winer's: the secure desktop (Ctrl+Alt+Del, a consent prompt) or
    /// the lock screen is up. Looked at only while the panel is kept up over full screen.
    elsewhere: bool,
    /// The game's window is gone. Looked at only while the panel is kept up over full screen.
    gone: bool,
    /// How long the game has been out of the front, as the watch saw it go: zero while it is in
    /// front. Followed only while the panel is kept up over full screen.
    out_for: Duration,
    /// Since the panel showed.
    since: Duration,
}

/// Why the watch takes the panel down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reason {
    LeftTheFront,
    Unheard,
    OtherDesktop,
    GameGone,
    /// Kept up over full screen, the game out of the front longer than [`HELD_LIMIT`].
    OutTooLong,
}

impl Reason {
    /// As the log says it.
    fn as_str(self) -> &'static str {
        match self {
            Self::LeftTheFront => "the game left the foreground",
            Self::Unheard => "the shortcut's key went unheard",
            Self::OtherDesktop => "the secure desktop or the lock screen came up",
            Self::GameGone => "the game's window is gone",
            Self::OutTooLong => "the game was out of the front too long",
        }
    }
}

/// What took the panel down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    /// Its key: let go, or pressed again.
    Key,
    /// The watch, for this reason.
    Watch(Reason),
    /// The experimental switch was turned off while it kept the panel up.
    SwitchedOff,
}

/// How things stood as a panel kept up over a game in full screen went.
#[derive(Clone, Copy, Debug)]
struct Went {
    cause: Cause,
    /// The game's window is the foreground window.
    in_front: bool,
    /// Another desktop takes the input ([`Look::elsewhere`]).
    elsewhere: bool,
    /// The game's window is gone.
    gone: bool,
    /// When the game last left the front, counted from the showing ([`left_at`]).
    left: Duration,
    /// winer's own window had the focus.
    winer_focused: bool,
}

/// Whether winer asks Windows to bring the game back as a panel kept up over full screen goes, or
/// why it does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Back {
    /// The game left the front for the panel: winer asks Windows to bring it back.
    Bring,
    /// The game is in front already.
    InFront,
    /// The panel went for something that brings nothing back: the game out of the front too long,
    /// the switch turned off, another desktop in front, the game's window gone.
    NotForThat,
    /// Another desktop takes the input.
    Elsewhere,
    /// The game's window is gone.
    Gone,
    /// winer's own window has the focus: the user opened it, and it keeps the keyboard.
    WinerFocused,
    /// The game left the front later than [`FULL_SCREEN_GRACE`] after the panel showed: for
    /// something the user did, which keeps the front.
    LeftLater,
}

impl Back {
    /// As the log says it.
    fn as_str(self) -> &'static str {
        match self {
            Self::Bring => "the game left the front for the panel",
            Self::InFront => "the game is in front",
            Self::NotForThat => "the panel went for something that brings nothing back",
            Self::Elsewhere => "another desktop takes the input",
            Self::Gone => "the game's window is gone",
            Self::WinerFocused => "winer's own window has the focus",
            Self::LeftLater => "the game left the front more than 2 s after the panel showed",
        }
    }
}

/// Whether to bring the game back as a panel kept up over full screen goes, as things stood then
/// (`went`): only for a press of its key, or a release of it lost on the way, with the game out of
/// the front since it left for the panel, within [`FULL_SCREEN_GRACE`] of the showing, and neither
/// winer's own window nor another desktop in front.
fn bring_back(went: Went) -> Back {
    if went.in_front {
        Back::InFront
    } else if !matches!(went.cause, Cause::Key | Cause::Watch(Reason::Unheard)) {
        Back::NotForThat
    } else if went.elsewhere {
        Back::Elsewhere
    } else if went.gone {
        Back::Gone
    } else if went.winer_focused {
        Back::WinerFocused
    } else if went.left > FULL_SCREEN_GRACE {
        Back::LeftLater
    } else {
        Back::Bring
    }
}

/// When the game last left the front, counted from the showing at `shown_at`: when the watch saw
/// it go (`out_since`), or else as the panel went (`went_at`), the watch having seen it in front
/// at its last look.
fn left_at(shown_at: Instant, out_since: Option<Instant>, went_at: Instant) -> Duration {
    out_since
        .unwrap_or(went_at)
        .saturating_duration_since(shown_at)
}

/// The watch takes the panel down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hide {
    reason: Reason,
    /// The game in full screen left the front for the panel: no more over full screen in this run.
    back_off: bool,
}

/// What one look does with a panel up over a game in full screen (`full_screen`) or not, with the
/// experimental switch on as it showed (`forced`) or off: `None` leaves it up. Off, or over a game
/// in a window, the game out of the front takes it down, as does a key unheard. On over full
/// screen, the game out of the front keeps it up and never keeps it off full screen; a key unheard,
/// another desktop in front or the game's window gone still take it down.
fn hide_now(forced: bool, full_screen: bool, look: Look) -> Option<Hide> {
    let hide = |reason, back_off| Some(Hide { reason, back_off });
    if forced && full_screen {
        return if look.gone {
            hide(Reason::GameGone, false)
        } else if look.elsewhere {
            hide(Reason::OtherDesktop, false)
        } else if look.unheard {
            hide(Reason::Unheard, false)
        } else if look.out_for > HELD_LIMIT {
            // The toggle's second press may never come (the hook removed by the system, the keys
            // of a window with more rights unheard): no longer than a held key may go unheard.
            hide(Reason::OutTooLong, false)
        } else {
            None
        };
    }
    if !look.in_front {
        hide(
            Reason::LeftTheFront,
            left_for_the_panel(full_screen, look.since),
        )
    } else if look.unheard {
        hide(Reason::Unheard, false)
    } else {
        None
    }
}

/// Whether a press over a game in full screen (`full_screen`) leaves the panel off, a game in full
/// screen having left the front for it before in this run (`failed`); the experimental switch on
/// (`forced`), it never does.
fn stays_off(full_screen: bool, failed: bool, forced: bool) -> bool {
    full_screen && failed && !forced
}

/// The shortcut's key did `motion` in the game, the game's window in front as it went down, or any
/// window while the panel is kept up over a game in full screen. Main thread.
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
        Some(false) => hide(app, Cause::Key),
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
/// The experimental switch turned off takes down a panel it keeps up over full screen.
pub(crate) fn on_settings<R: Runtime>(app: &AppHandle<R>, settings: &Settings) {
    if settings.general.details_hotkey.is_none() {
        close(app);
        return;
    }
    if !settings.general.details_full_screen_force {
        let kept = app.try_state::<Details>().and_then(|details| {
            let state = details.lock();
            state
                .watched
                .filter(|watched| state.shown && watched.kept())
                .map(|watched| watched.showing)
        });
        if let Some(showing) = kept {
            let handle = app.clone();
            let queued = app.run_on_main_thread(move || {
                if is_up(&handle, showing) {
                    info!("match details hidden: its full-screen switch was turned off");
                    hide(&handle, Cause::SwitchedOff);
                }
            });
            if let Err(error) = queued {
                warn!(%error, "the main thread did not take the match details panel down");
            }
        }
    }
    if app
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
        let kept = state.watched.is_some_and(Watched::kept);
        *state = State {
            showing: state.showing + 1,
            full_screen_failed: state.full_screen_failed,
            ..State::default()
        };
        drop(state);
        if kept {
            hotkey::details_anywhere(false);
        }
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
    let general = service.settings().general;
    let forced = general.details_full_screen_force;
    let mut state = details.lock();
    let full_screen = state.mode == Some(WindowMode::FullScreen);
    if stays_off(full_screen, state.full_screen_failed, forced) {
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
    let watched = Watched {
        showing,
        mode: general.details_mode,
        full_screen,
        forced,
        game: window,
        panel: imp::address(&panel),
        shown_at: Instant::now(),
    };
    {
        let mut state = details.lock();
        // The game ended meanwhile (`close`, off this thread): the panel is on its way out.
        if !(state.shown && state.showing == showing) {
            return;
        }
        state.watched = Some(watched);
        state.out_since = None;
        if watched.kept() {
            // The toggle's second press, or a press after a release lost, may come with another
            // window in front: the hook takes the shortcut from any window while the panel is up.
            // Under the lock, so whoever takes the showing (`hide`, `close`) undoes it.
            hotkey::details_anywhere(true);
        }
    }
    if full_screen {
        info!(forced, "match details shown over a game in full screen");
        look_again(app.clone(), watched);
    }
    watch(app.clone(), watched);
}

/// Takes the panel down, for `cause`. Main thread.
fn hide<R: Runtime>(app: &AppHandle<R>, cause: Cause) {
    let went_at = Instant::now();
    let taken = app.try_state::<Details>().and_then(|details| {
        let mut state = details.lock();
        state.shown = false;
        state.showing += 1;
        state.heard = None;
        let out_since = state.out_since.take();
        state.watched.take().map(|watched| (watched, out_since))
    });
    if let Some(panel) = app.get_webview_window(LABEL) {
        let _ = panel.hide();
    }
    let Some((watched, out_since)) = taken.filter(|(watched, _)| watched.full_screen) else {
        return;
    };
    let kept = watched.kept();
    if kept {
        hotkey::details_anywhere(false);
    }
    // The user may have opened winer's own window while the panel was up: what they do there
    // keeps the keyboard.
    let winer_focused = kept
        && app
            .get_webview_window(window::MAIN)
            .is_some_and(|main| main.is_focused().unwrap_or(false));
    after_full_screen(
        watched,
        cause,
        left_at(watched.shown_at, out_since, went_at),
        winer_focused,
    );
}

/// One showing of the panel, as its watch follows it.
#[derive(Clone, Copy, Debug)]
struct Watched {
    /// Its number ([`State::showing`]).
    showing: u64,
    mode: DetailsMode,
    /// Over a game in full screen.
    full_screen: bool,
    /// The experimental switch was on as it showed (`general.details_full_screen_force`).
    forced: bool,
    /// The game's window, as a handle's address.
    game: usize,
    /// The panel's window, as a handle's address; 0 when it was not read.
    panel: usize,
    /// When it showed.
    shown_at: Instant,
}

impl Watched {
    /// Kept up over a game in full screen, the experimental way: the game out of the front neither
    /// takes it down nor keeps it off full screen.
    fn kept(self) -> bool {
        self.forced && self.full_screen
    }
}

/// Whether the panel is still up from the showing numbered `showing`.
fn is_up<R: Runtime>(app: &AppHandle<R>, showing: u64) -> bool {
    app.try_state::<Details>().is_some_and(|details| {
        let state = details.lock();
        state.shown && state.showing == showing
    })
}

/// While the panel is up from `watched`'s showing, looks every [`WATCH`] whether the game is still
/// the foreground window, and takes the panel down once it is not: a release the hook never heard
/// (the secure desktop of Ctrl+Alt+Del or a consent prompt, the screen locked) cannot keep it up
/// over whatever comes in front, nor can the toggle's second press that never came. Held, it also
/// comes down once its key has gone unheard for [`HELD_LIMIT`]. Over a game in full screen, it logs
/// what is in front as it first looks, and a game that left the front within [`FULL_SCREEN_GRACE`]
/// keeps the panel off full screen from then on. Kept up there by the experimental switch, the game
/// out of the front leaves it up, and the watch records since when: another desktop in front, the
/// game's window gone, a key unheard and the game out of the front longer than [`HELD_LIMIT`] take
/// it down ([`hide_now`]). Ends with the showing: hidden, or shown again.
fn watch<R: Runtime>(app: AppHandle<R>, watched: Watched) {
    let current = move |app: &AppHandle<R>| is_up(app, watched.showing);
    let unheard = move |app: &AppHandle<R>| {
        app.try_state::<Details>()
            .is_some_and(|details| lost_release(watched.mode, details.lock().heard, Instant::now()))
    };
    // Where `hide` finds it, for the showing still up.
    let note_out = move |app: &AppHandle<R>, out_since: Option<Instant>| {
        if let Some(details) = app.try_state::<Details>() {
            let mut state = details.lock();
            if state.shown && state.showing == watched.showing {
                state.out_since = out_since;
            }
        }
    };
    let spawned = thread::Builder::new()
        .name("winer-details-watch".into())
        .spawn(move || {
            let kept = watched.kept();
            let mut first = watched.full_screen;
            let mut out_since: Option<Instant> = None;
            while current(&app) {
                thread::sleep(WATCH);
                if std::mem::take(&mut first) {
                    // Before anything is done about it: whatever took the front is still there.
                    log_front(watched, current(&app));
                }
                let (in_front, now) = (imp::game_in_front(), Instant::now());
                let since = watched.shown_at.elapsed();
                if kept && in_front == out_since.is_some() {
                    out_since = (!in_front).then_some(now);
                    note_out(&app, out_since);
                    let (after_ms, minimized) =
                        (since.as_millis() as u64, imp::is_minimized(watched.game));
                    if in_front {
                        info!(
                            minimized,
                            after_ms,
                            "the game in full screen is in front again with match details up"
                        );
                    } else {
                        info!(
                            minimized,
                            after_ms,
                            "the game in full screen left the front with match details up: kept up"
                        );
                    }
                }
                let look = Look {
                    in_front,
                    unheard: unheard(&app),
                    // Asked only while the panel is kept up: otherwise the game out of the front
                    // takes it down first.
                    elsewhere: kept && imp::other_desktop(),
                    gone: kept && !imp::is_window(watched.game),
                    out_for: out_since
                        .map_or(Duration::ZERO, |at| now.saturating_duration_since(at)),
                    since,
                };
                let Some(Hide { reason, back_off }) =
                    hide_now(watched.forced, watched.full_screen, look)
                else {
                    continue;
                };
                let minimized = imp::is_minimized(watched.game);
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if !current(&handle) {
                        return;
                    }
                    info!(reason = reason.as_str(), "match details hidden");
                    hide(&handle, Cause::Watch(reason));
                    if back_off {
                        warn!(
                            minimized,
                            after_ms = look.since.as_millis() as u64,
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

/// Logs what is in front again [`FULL_SCREEN_CHECK`] after the panel showed over a game in full
/// screen (`watched`), whether or not the panel is still up: what the game did next.
fn look_again<R: Runtime>(app: AppHandle<R>, watched: Watched) {
    let spawned = thread::Builder::new()
        .name("winer-details-look".into())
        .spawn(move || {
            thread::sleep(FULL_SCREEN_CHECK.saturating_sub(watched.shown_at.elapsed()));
            log_front(watched, is_up(&app, watched.showing));
        });
    if let Err(error) = spawned {
        warn!(%error, "match details takes no second look at the game in full screen");
    }
}

/// Logs what is in front of the game in full screen of `watched`'s showing, the panel still `up`
/// or not, for the record: the foreground window's process and class, whether it is the panel or
/// the game, and the game's window beside its screen. Off the keyboard hook's thread.
fn log_front(watched: Watched, up: bool) {
    let front = imp::front(watched.game, watched.panel);
    info!(
        after_ms = watched.shown_at.elapsed().as_millis() as u64,
        up,
        forced = watched.forced,
        process = front.process.as_deref().unwrap_or("-"),
        class = front.class.as_deref().unwrap_or("-"),
        panel = front.panel,
        game = front.game,
        minimized = front.minimized,
        game_rect = %Edges(front.game_rect),
        monitor = %Edges(front.monitor),
        "match details over a game in full screen: what is in front"
    );
}

/// The panel shown over a game in full screen (`watched`) went, for `cause`, the game having last
/// left the front `left` into the showing, and winer's own window focused or not
/// (`winer_focused`). Kept up there by the experimental switch, and the game out of the front since
/// it left for the panel, winer asks Windows once to bring it back (`SetForegroundWindow`; no key is
/// pressed for it) and logs the answer; otherwise it logs why not ([`bring_back`]). Either way, the
/// log says whether the game is in front within [`COME_BACK`]. On a thread of its own.
fn after_full_screen(watched: Watched, cause: Cause, left: Duration, winer_focused: bool) {
    let spawned = thread::Builder::new()
        .name("winer-details-after".into())
        .spawn(move || {
            let gone_at = Instant::now();
            let in_front = imp::game_in_front();
            if watched.kept() {
                let went = Went {
                    cause,
                    in_front,
                    elsewhere: imp::other_desktop(),
                    gone: !imp::is_window(watched.game),
                    left,
                    winer_focused,
                };
                let left_ms = left.as_millis() as u64;
                match bring_back(went) {
                    Back::Bring => {
                        let brought = imp::bring_to_front(watched.game);
                        // Brought to the front, a minimized window is still minimized.
                        let minimized = imp::is_minimized(watched.game);
                        if brought {
                            info!(
                                minimized,
                                left_ms,
                                "match details hidden: Windows brought the game back to the front"
                            );
                        } else {
                            info!(
                                minimized,
                                left_ms,
                                "match details hidden: Windows did not bring the game back to \
                                 the front"
                            );
                        }
                    }
                    other => info!(
                        why = other.as_str(),
                        ?cause,
                        left_ms,
                        "match details hidden: the game not brought back to the front"
                    ),
                }
            }
            let back = loop {
                if imp::game_in_front() {
                    break Some(gone_at.elapsed());
                }
                if gone_at.elapsed() >= COME_BACK {
                    break None;
                }
                thread::sleep(COME_BACK_POLL);
            };
            let forced = watched.forced;
            let minimized = imp::is_minimized(watched.game);
            match back {
                Some(back) => info!(
                    forced,
                    in_front_as_it_went = in_front,
                    minimized,
                    after_ms = back.as_millis() as u64,
                    "the game in full screen was in front once match details went"
                ),
                None => info!(
                    forced,
                    minimized,
                    "the game in full screen was not in front within 2 s of match details going"
                ),
            }
        });
    if let Err(error) = spawned {
        warn!(%error, "match details does not follow the game in full screen after hiding");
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

/// An area as the log writes it: left, top, right and bottom; `-` for none.
struct Edges(Option<Area>);

impl fmt::Display for Edges {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(Area {
                left,
                top,
                right,
                bottom,
            }) => write!(f, "{left},{top},{right},{bottom}"),
            None => f.write_str("-"),
        }
    }
}

/// What is in front of a game in full screen, and how its window is, as the log records it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Front {
    /// The foreground window's process, by its image's file name; `None` with no window in front,
    /// or a process that could not be read.
    process: Option<String>,
    /// The foreground window's class.
    class: Option<String>,
    /// The foreground window is the panel.
    panel: bool,
    /// The foreground window is the game's.
    game: bool,
    /// The game's window is minimized.
    minimized: bool,
    /// The game's window, and the screen it is on.
    game_rect: Option<Area>,
    monitor: Option<Area>,
}

/// The file name a process's image path ends in.
#[cfg_attr(not(windows), allow(dead_code))]
fn base_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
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
        Foundation::{CloseHandle, HWND, RECT},
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            StationsAndDesktops::{
                CloseDesktop, DESKTOP_READOBJECTS, GetThreadDesktop, GetUserObjectInformationW,
                HDESK, OpenInputDesktop, UOI_NAME,
            },
            Threading::{
                GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
            },
        },
        UI::{
            Input::KeyboardAndMouse::EnableWindow,
            WindowsAndMessaging::{
                CreateWindowExW, GetClassNameW, GetForegroundWindow, GetWindowRect,
                GetWindowThreadProcessId, HWND_TOPMOST, IsIconic, IsWindow, SWP_NOACTIVATE,
                SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetForegroundWindow, SetWindowPos,
                WS_EX_TOOLWINDOW, WS_POPUP,
            },
        },
    };

    use super::{Area, Front, base_name};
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

    /// The panel's window, as a handle's address; 0 when it was not read.
    pub(super) fn address<R: Runtime>(panel: &WebviewWindow<R>) -> usize {
        hwnd(panel).map_or(0, |hwnd| hwnd as usize)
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

    fn area(rect: RECT) -> Area {
        Area {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }

    /// The edges of `window`; `None` for a window gone.
    fn rect_of(window: HWND) -> Option<Area> {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: `rect` is written by the call; a window gone since yields 0, checked here.
        (unsafe { GetWindowRect(window, &mut rect) } != 0).then(|| area(rect))
    }

    /// The game's window, when it is the foreground window: its edges, and its handle's address.
    pub(super) fn game_area() -> Option<(Area, usize)> {
        let (window, _) = game_chat::game_window_in_front()?;
        Some((rect_of(window)?, window as usize))
    }

    /// Whether the window at `window`'s address is minimized; a window gone since is not.
    pub(super) fn is_minimized(window: usize) -> bool {
        // SAFETY: any handle may be asked about; one no longer a window answers 0.
        unsafe { IsIconic(window as HWND) != 0 }
    }

    pub(super) fn game_in_front() -> bool {
        game_chat::game_in_front()
    }

    /// Whether the window at `window`'s address still is one.
    pub(super) fn is_window(window: usize) -> bool {
        // SAFETY: any handle may be asked about.
        unsafe { IsWindow(window as HWND) != 0 }
    }

    /// What is in front now, and how the game's window, at `game`'s address, is; `panel` is the
    /// panel's address.
    pub(super) fn front(game: usize, panel: usize) -> Front {
        // SAFETY: no arguments; a null window is checked before it is used.
        let window = unsafe { GetForegroundWindow() };
        let (process, class) = if window.is_null() {
            (None, None)
        } else {
            (process_of(window), class_of(window))
        };
        Front {
            process,
            class,
            panel: !window.is_null() && window as usize == panel,
            game: !window.is_null() && window as usize == game,
            minimized: is_minimized(game),
            game_rect: rect_of(game as HWND),
            monitor: monitor_of(game as HWND),
        }
    }

    /// The file name of the image of `window`'s process; `None` when it could not be read.
    fn process_of(window: HWND) -> Option<String> {
        // SAFETY: plain calls on values checked as they come; the process opened here is closed
        // here, and `path` is as long as `size` says.
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(window, &mut pid);
            if pid == 0 {
                return None;
            }
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let mut path = [0u16; 1024];
            let mut size = path.len() as u32;
            let named = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                path.as_mut_ptr(),
                &mut size,
            ) != 0;
            CloseHandle(process);
            named.then(|| {
                let path = String::from_utf16_lossy(&path[..(size as usize).min(path.len())]);
                base_name(&path).to_owned()
            })
        }
    }

    /// The class `window` was made of.
    fn class_of(window: HWND) -> Option<String> {
        let mut name = [0u16; 256];
        // SAFETY: the call writes at most as many units as it is told `name` holds.
        let len = unsafe { GetClassNameW(window, name.as_mut_ptr(), name.len() as i32) };
        (len > 0).then(|| String::from_utf16_lossy(&name[..(len as usize).min(name.len())]))
    }

    /// The edges of the screen `window` is on, or nearest to.
    fn monitor_of(window: HWND) -> Option<Area> {
        // SAFETY: any handle may be asked about; `info` is sized as the call wants, and written
        // by it.
        unsafe {
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
            if monitor.is_null() {
                return None;
            }
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            (GetMonitorInfoW(monitor, &mut info) != 0).then(|| area(info.rcMonitor))
        }
    }

    /// Whether the desktop that takes the input is not this thread's: the secure desktop
    /// (Ctrl+Alt+Del, a consent prompt) or the lock screen, which no process of the user's may
    /// open, or a desktop of another name.
    pub(super) fn other_desktop() -> bool {
        // SAFETY: the desktop opened here is closed here; the thread's own is never closed.
        unsafe {
            let input = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
            if input.is_null() {
                return true;
            }
            let name = desktop_name(input);
            CloseDesktop(input);
            match (name, desktop_name(GetThreadDesktop(GetCurrentThreadId()))) {
                (Some(input), Some(own)) => !input.eq_ignore_ascii_case(&own),
                // Opened, and not told apart: winer's own.
                _ => false,
            }
        }
    }

    /// The name of `desktop`; `None` when it could not be read.
    fn desktop_name(desktop: HDESK) -> Option<String> {
        if desktop.is_null() {
            return None;
        }
        let mut name = [0u16; 256];
        let mut needed = 0u32;
        // SAFETY: the call writes at most as many bytes as it is told `name` holds.
        let read = unsafe {
            GetUserObjectInformationW(
                desktop,
                UOI_NAME,
                name.as_mut_ptr().cast(),
                size_of_val(&name) as u32,
                &mut needed,
            )
        } != 0;
        read.then(|| {
            let len = name
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(name.len());
            String::from_utf16_lossy(&name[..len])
        })
    }

    /// Asks Windows to make the window at `window`'s address the foreground window: whether it did.
    /// Windows refuses a process that is not in front, nor got the last input, and may flash the
    /// window's taskbar button instead; the call sets no error code to say why
    /// (learn.microsoft.com, `SetForegroundWindow`).
    pub(super) fn bring_to_front(window: usize) -> bool {
        // SAFETY: any handle may be passed.
        unsafe { SetForegroundWindow(window as HWND) != 0 }
    }
}

#[cfg(not(windows))]
mod imp {
    use tauri::{Runtime, WebviewWindow, WebviewWindowBuilder};

    use super::{Area, Front};

    pub(super) fn owned<R: Runtime, M: tauri::Manager<R>>(
        builder: WebviewWindowBuilder<'_, R, M>,
    ) -> WebviewWindowBuilder<'_, R, M> {
        builder
    }

    pub(super) fn address<R: Runtime>(_: &WebviewWindow<R>) -> usize {
        0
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

    pub(super) fn is_window(_: usize) -> bool {
        false
    }

    pub(super) fn front(_: usize, _: usize) -> Front {
        Front::default()
    }

    pub(super) fn other_desktop() -> bool {
        false
    }

    pub(super) fn bring_to_front(_: usize) -> bool {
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
    fn kept_up_over_full_screen_a_lost_release_another_desktop_the_game_gone_or_long_out_take_it_down()
     {
        let look = |in_front: bool, millis: u64| Look {
            in_front,
            unheard: false,
            elsewhere: false,
            gone: false,
            out_for: Duration::ZERO,
            since: Duration::from_millis(millis),
        };
        let hide = |reason, back_off| Some(Hide { reason, back_off });
        use Reason::{GameGone, LeftTheFront, OtherDesktop, OutTooLong, Unheard};

        // The switch off: as before. The measured run, the game gone from the front 157 ms on.
        assert_eq!(
            hide_now(false, true, look(false, 157)),
            hide(LeftTheFront, true),
            "down, and off full screen for the run"
        );
        assert_eq!(
            hide_now(false, true, look(false, 3000)),
            hide(LeftTheFront, false)
        );
        assert_eq!(
            hide_now(false, false, look(false, 157)),
            hide(LeftTheFront, false),
            "a game in a window may leave for anything"
        );
        assert_eq!(hide_now(false, true, look(true, 157)), None);
        let unheard = Look {
            unheard: true,
            ..look(true, 16_000)
        };
        assert_eq!(hide_now(false, true, unheard), hide(Unheard, false));
        let elsewhere = Look {
            elsewhere: true,
            gone: true,
            ..look(true, 157)
        };
        assert_eq!(
            hide_now(false, true, elsewhere),
            None,
            "off, only the front and the key count, as before"
        );

        // On, over a game in full screen: the game out of the front keeps it up, never backing off.
        assert_eq!(hide_now(true, true, look(false, 157)), None);
        assert_eq!(hide_now(true, true, look(false, 60_000)), None);
        assert_eq!(hide_now(true, true, look(true, 157)), None);
        assert_eq!(
            hide_now(
                true,
                true,
                Look {
                    unheard: true,
                    ..look(false, 16_000)
                }
            ),
            hide(Unheard, false),
            "a release lost still takes it down"
        );
        assert_eq!(
            hide_now(
                true,
                true,
                Look {
                    elsewhere: true,
                    ..look(false, 400)
                }
            ),
            hide(OtherDesktop, false),
            "the secure desktop or the lock screen"
        );
        assert_eq!(
            hide_now(
                true,
                true,
                Look {
                    gone: true,
                    ..look(false, 400)
                }
            ),
            hide(GameGone, false)
        );
        // Toggled, its second press lost (the hook removed, say): the game out of the front no
        // longer than a held key may go unheard.
        let out = |millis| Look {
            out_for: Duration::from_millis(millis),
            ..look(false, 60_000)
        };
        assert_eq!(hide_now(true, true, out(15_000)), None, "not yet");
        assert_eq!(
            hide_now(true, true, out(15_150)),
            hide(OutTooLong, false),
            "down, and never off full screen"
        );
        assert_eq!(
            hide_now(
                true,
                true,
                Look {
                    unheard: true,
                    ..out(16_000)
                }
            ),
            hide(Unheard, false),
            "a release lost is told as one"
        );
        // On, over a game in a window: as before.
        assert_eq!(
            hide_now(true, false, look(false, 157)),
            hide(LeftTheFront, false)
        );
    }

    #[test]
    fn the_switch_on_a_panel_shows_over_full_screen_after_the_game_left_the_front_for_it() {
        // full screen, failed before, switch on: stays off full screen
        assert!(stays_off(true, true, false));
        assert!(
            !stays_off(true, true, true),
            "on, it shows over full screen at every press"
        );
        assert!(!stays_off(true, false, false), "the first try");
        assert!(!stays_off(false, true, false), "a game in a window");
    }

    #[test]
    fn a_kept_panel_brings_the_game_back_only_when_it_left_the_front_for_the_panel() {
        let went = Went {
            cause: Cause::Key,
            in_front: false,
            elsewhere: false,
            gone: false,
            left: Duration::from_millis(150),
            winer_focused: false,
        };
        assert_eq!(
            bring_back(went),
            Back::Bring,
            "it left as the panel showed: back it comes"
        );
        assert_eq!(
            bring_back(Went {
                left: FULL_SCREEN_GRACE,
                ..went
            }),
            Back::Bring
        );
        assert_eq!(
            bring_back(Went {
                cause: Cause::Watch(Reason::Unheard),
                ..went
            }),
            Back::Bring,
            "its release lost on the way"
        );
        assert_eq!(
            bring_back(Went {
                left: FULL_SCREEN_GRACE + Duration::from_millis(1),
                ..went
            }),
            Back::LeftLater,
            "it left for something the user did"
        );
        assert_eq!(
            bring_back(Went {
                winer_focused: true,
                ..went
            }),
            Back::WinerFocused,
            "the user opened winer's own window: it keeps the keyboard"
        );
        assert_eq!(
            bring_back(Went {
                in_front: true,
                ..went
            }),
            Back::InFront
        );
        for cause in [
            Cause::Watch(Reason::OutTooLong),
            Cause::SwitchedOff,
            Cause::Watch(Reason::OtherDesktop),
            Cause::Watch(Reason::GameGone),
            Cause::Watch(Reason::LeftTheFront),
        ] {
            assert_eq!(
                bring_back(Went { cause, ..went }),
                Back::NotForThat,
                "{cause:?}"
            );
        }
        assert_eq!(
            bring_back(Went {
                elsewhere: true,
                ..went
            }),
            Back::Elsewhere,
            "nothing done behind the secure desktop or the lock screen"
        );
        assert_eq!(
            bring_back(Went { gone: true, ..went }),
            Back::Gone,
            "no game to bring"
        );
    }

    #[test]
    fn the_game_left_the_front_when_the_watch_saw_it_go_or_else_as_the_panel_went() {
        let shown = Instant::now();
        let at = |millis| shown + Duration::from_millis(millis);
        assert_eq!(
            left_at(shown, Some(at(150)), at(5_000)),
            Duration::from_millis(150),
            "seen going at the first look"
        );
        assert_eq!(
            left_at(shown, None, at(900)),
            Duration::from_millis(900),
            "gone since the last look, if at all: as the panel went"
        );
    }

    #[test]
    fn turning_the_switch_off_takes_a_kept_panel_down_and_no_other() {
        let app = tauri::test::mock_builder()
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .expect("a mock app builds");
        app.manage(Details::default());
        let up = |forced: bool| {
            let details = app.state::<Details>();
            let mut state = details.lock();
            state.shown = true;
            state.showing += 1;
            state.watched = Some(Watched {
                showing: state.showing,
                mode: DetailsMode::Toggle,
                full_screen: true,
                forced,
                game: 0,
                panel: 0,
                shown_at: Instant::now(),
            });
        };
        let shown = || app.state::<Details>().lock().shown;
        let mut settings = Settings::default();
        settings.general.details_hotkey = Some("Ctrl+Backquote".into());
        settings.general.details_full_screen_force = true;

        up(true);
        on_settings(app.handle(), &settings);
        assert!(shown(), "still on: kept up");
        settings.general.details_full_screen_force = false;
        on_settings(app.handle(), &settings);
        assert!(!shown(), "switched off: down");
        assert!(
            app.state::<Details>().lock().watched.is_none(),
            "and its showing over"
        );

        up(false);
        on_settings(app.handle(), &settings);
        assert!(shown(), "a panel the switch did not keep up stays");
    }

    #[test]
    fn the_log_names_a_process_by_its_file_and_an_area_by_its_edges() {
        assert_eq!(
            base_name(r"D:\WeGameApps\英雄联盟\Game\League of Legends.exe"),
            "League of Legends.exe"
        );
        assert_eq!(base_name(r"C:\Windows\explorer.exe"), "explorer.exe");
        assert_eq!(base_name("winer.exe"), "winer.exe", "a bare name");
        let screen = Area {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        assert_eq!(Edges(Some(screen)).to_string(), "-1920,0,0,1080");
        assert_eq!(Edges(None).to_string(), "-");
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
