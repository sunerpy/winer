//! The global shortcut that summons the window while the game has the screen: the one combination
//! the settings name (`general.hotkey`), registered with the system for winer alone. Fourteen more,
//! each off by default, send something to a chat (at the end of this file): the callout
//! (`automation.callout.hotkey`), a random line to the team (`comeback.hotkey`) or to everyone
//! (`comeback.all_hotkey`), the first quick phrase to the teammate asked to trade
//! (`comeback.phrase_hotkey`), and each of the Quick chat page's ten messages
//! (`comeback.messages[i].hotkey`).
//!
//! Registration runs on the main thread, where the shortcut plugin keeps its manager: called from
//! there, the plugin acts at once instead of waiting for the event loop, so nothing here waits on
//! the main thread while it holds a lock. While a game runs, the same combinations are also heard
//! through a keyboard hook (`game_keys`): the system's shortcuts do not reach winer then. One more,
//! match details' (`general.details_hotkey`, off by default), is heard there alone: it is never
//! registered with the system, so outside the game its combination stays every other program's.

use std::{
    str::FromStr as _,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use tauri::{AppHandle, Emitter as _, Manager, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcut, Shortcut, ShortcutEvent, ShortcutState};
use tracing::{info, warn};
use winer_core::{
    CoreError, Service,
    callout::Press,
    comeback::{ComebackPress, PhrasePress},
    service::Spaced,
    settings::Audience,
    view::{
        CalloutHotkeyStatus, CalloutSkip, ComebackPlace, HotkeyStatus, NoticeKind, Phase,
        PhraseSkip, PhraseTrigger,
    },
};

use crate::{
    details, events,
    game_chat::{self, HeldKeys, Typed},
    game_keys,
    hold::{self, Next, Outcome},
    window,
};

/// The recorder lets the shortcut go while it listens; should the window never say it is done (it
/// was closed, or reloaded), the shortcut comes back after this long.
const SUSPEND_LIMIT: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(crate) struct Hotkey {
    state: Mutex<State>,
    /// The shortcut put the window above the game; it stays there until it is hidden or the game
    /// ends. Apart from the lock: the shortcut's own handler reads it.
    pinned: AtomicBool,
    /// The id of the combination each of the other shortcuts holds, in [`Action::ALL`]'s order, 0
    /// for none: the handler tells the shortcuts apart by them, without the lock.
    ids: [AtomicU32; Action::COUNT],
    /// A press of the callout's, a Quick chat line's or the quick phrase's shortcut is being
    /// carried out, a hold of one included; another press of any of them meanwhile does nothing.
    sending: AtomicBool,
    /// The Quick chat shortcut held down while hold to repeat is on (`hold`), for its key's release
    /// and for what else ends it.
    hold: hold::Slot,
}

#[derive(Default)]
struct State {
    /// The combination the settings ask for.
    wanted: Option<String>,
    /// What the system holds for winer now.
    registered: Option<Shortcut>,
    suspended: bool,
    /// Counts suspensions, so a late safety timer cannot end a newer one.
    suspension: u64,
    error: Option<String>,
    /// The other shortcuts, in [`Action::ALL`]'s order, let go while suspended like the first.
    slots: [Slot; Action::COUNT],
    /// Match details' combination, heard in the game alone ([`DETAILS_TAG`]).
    details: Option<Shortcut>,
    /// Hold to repeat is on (`comeback.hold_repeat`): a hold ends once it is not.
    hold_repeat: bool,
}

impl State {
    fn status(&self) -> HotkeyStatus {
        let [callout, comeback, comeback_all, phrase, messages @ ..] = &self.slots;
        HotkeyStatus {
            shortcut: self.wanted.clone(),
            active: self.registered.is_some(),
            suspended: self.suspended,
            error: self.error.clone(),
            callout: callout.status(),
            comeback: comeback.status(),
            comeback_all: comeback_all.status(),
            phrase: phrase.status(),
            messages: messages.iter().map(Slot::status).collect(),
        }
    }

    /// Every combination held now, as the game's keyboard hook hears it, tagged as [`heard`]
    /// reads it back: the window's 0, the others their place in [`Action::ALL`] plus one, and
    /// match details' [`DETAILS_TAG`].
    fn combos(&self) -> Vec<(game_keys::Combo, u8)> {
        std::iter::once((self.registered, 0))
            .chain(
                Action::ALL
                    .into_iter()
                    .map(|action| (self.slots[action.index()].registered, action.tag())),
            )
            .chain(std::iter::once((self.details, DETAILS_TAG)))
            .filter_map(|(shortcut, tag)| Some((game_keys::Combo::of(&shortcut?)?, tag)))
            .collect()
    }

    fn slot(&mut self, action: Action) -> &mut Slot {
        &mut self.slots[action.index()]
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A combination in the settings' spelling as the shortcut plugin reads it. Every spelling
/// `normalize_hotkey` writes parses (a test holds the two together).
fn parse(combination: &str) -> Result<Shortcut, String> {
    Shortcut::from_str(combination).map_err(|error| error.to_string())
}

/// Brings what the system holds in line with `state`: the wanted combination, or nothing while
/// suspended. Main thread only.
fn sync<R: Runtime>(app: &AppHandle<R>, state: &mut State) {
    let Some(manager) = app.try_state::<GlobalShortcut<R>>() else {
        state.error = Some("the global shortcut plugin is not running".into());
        return;
    };
    let target = match (&state.wanted, state.suspended) {
        (Some(wanted), false) => Some(parse(wanted)),
        _ => None,
    };
    let keep =
        matches!((&target, state.registered), (Some(Ok(wanted)), Some(held)) if *wanted == held);
    if !keep
        && let Some(held) = state.registered.take()
        && let Err(error) = manager.unregister(held)
    {
        warn!(%error, "the old shortcut was not released");
    }
    state.error = None;
    match target {
        None => {}
        Some(Err(error)) => state.error = Some(error),
        Some(Ok(_)) if keep => {}
        Some(Ok(shortcut)) => match manager.register(shortcut) {
            Ok(()) => {
                info!(%shortcut, "global shortcut registered");
                state.registered = Some(shortcut);
            }
            // Most often another program already holds the combination.
            Err(error) => {
                warn!(%error, %shortcut, "global shortcut refused");
                state.error = Some(error.to_string());
            }
        },
    }
}

/// Runs `work` on the main thread: at once when called there, otherwise queued without waiting.
fn on_main<R: Runtime>(app: &AppHandle<R>, work: impl FnOnce(&AppHandle<R>) + Send + 'static) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || work(&handle)) {
        warn!(%error, "the main thread did not take the shortcut's work");
    }
}

/// Changes the state on the main thread, re-syncs and announces the outcome when it moved.
fn update<R: Runtime>(
    app: &AppHandle<R>,
    change: impl FnOnce(&mut State) + Send + 'static,
) -> tokio::sync::oneshot::Receiver<HotkeyStatus> {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    on_main(app, move |app| {
        let Some(hotkey) = app.try_state::<Hotkey>() else {
            return;
        };
        let mut state = lock(&hotkey.state);
        let before = state.status();
        change(&mut state);
        // The other shortcuts let go first and take their combinations last, so the window's
        // shortcut, and each of theirs, can take one that another has just given up.
        for action in Action::ALL {
            release(app, &mut state, action);
        }
        sync(app, &mut state);
        for action in Action::ALL {
            take(app, &mut state, action, &hotkey.ids[action.index()]);
        }
        // A hold ends with the switch off, or once its shortcut holds another combination than at
        // its press, or none (the recorder lets them all go): the release it waits for may not come.
        let (ids, on) = (&hotkey.ids, state.hold_repeat);
        hotkey.hold.tell(|hold| {
            let shortcut = action_of_tag(hold.tag())
                .map_or(0, |action| ids[action.index()].load(Ordering::Acquire));
            hold.settings(on, shortcut)
        });
        let in_game = app
            .try_state::<Service>()
            .is_some_and(|service| service.phase().in_game());
        listen_in_game(app, &state, in_game);
        let status = state.status();
        drop(state);
        if status != before {
            let _ = app.emit(events::HOTKEY, &status);
        }
        let _ = sender.send(status);
    });
    receiver
}

/// Holds the combination the settings name, `None` for none. Returns at once; the outcome reaches
/// the window as a [`HotkeyStatus`] event.
pub(crate) fn apply<R: Runtime>(app: &AppHandle<R>, wanted: Option<String>) {
    drop(update(app, move |state| state.wanted = wanted));
}

/// Listens in the game for the combination the settings name for match details, `None` for none.
/// Nothing is registered with the system for it. Returns at once.
pub(crate) fn apply_details<R: Runtime>(app: &AppHandle<R>, wanted: Option<String>) {
    drop(update(app, move |state| {
        state.details = wanted
            .as_deref()
            .and_then(|combination| parse(combination).ok());
    }));
}

pub(crate) fn status<R: Runtime>(app: &AppHandle<R>) -> HotkeyStatus {
    app.try_state::<Hotkey>()
        .map(|hotkey| lock(&hotkey.state).status())
        .unwrap_or_default()
}

/// Lets the shortcut go while the settings record a new one, and takes it back after.
pub(crate) async fn suspend<R: Runtime>(app: &AppHandle<R>, suspended: bool) -> HotkeyStatus {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let changed = update(app, move |state| {
        if suspended {
            state.suspension += 1;
        }
        state.suspended = suspended;
        let _ = sender.send(state.suspension);
    });
    if suspended && let Ok(suspension) = receiver.await {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(SUSPEND_LIMIT).await;
            drop(update(&app, move |state| {
                if state.suspended && state.suspension == suspension {
                    state.suspended = false;
                }
            }));
        });
    }
    match changed.await {
        Ok(status) => status,
        Err(_) => status(app),
    }
}

/// What a press does with the window as it is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Toggle {
    Hide,
    /// Up, focused, and above everything when `pin` (a game is running).
    Show {
        pin: bool,
    },
}

/// A window in front (shown, not minimized, focused or pinned above the game) goes away; any
/// other comes up, above the game while one runs.
pub(crate) fn decide(
    visible: bool,
    minimized: bool,
    focused: bool,
    pinned: bool,
    in_game: bool,
) -> Toggle {
    if visible && !minimized && (focused || pinned) {
        Toggle::Hide
    } else {
        Toggle::Show { pin: in_game }
    }
}

/// The shortcut plugin's handler, for every one of winer's combinations: the callout's, the Quick
/// chat page's and the quick phrase's are told apart by the ids registered for them, and every
/// other press is the window's. A press comes on the main thread. Its release comes from a thread
/// of the plugin's own, which watches the key once it went down (`global-hotkey` 0.8.0 polls
/// `GetAsyncKeyState` every 50 ms) and tells when it is up: it ends a hold of it.
pub(crate) fn on_shortcut<R: Runtime>(
    app: &AppHandle<R>,
    shortcut: &Shortcut,
    event: ShortcutEvent,
) {
    let ids = app
        .try_state::<Hotkey>()
        .map(|hotkey| hotkey.ids.each_ref().map(|id| id.load(Ordering::Acquire)))
        .unwrap_or_default();
    let action = action_of(&ids, shortcut);
    match event.state {
        ShortcutState::Pressed => act(app, action),
        ShortcutState::Released => {
            if let Some(action) = action {
                released(app, action);
            }
        }
    }
}

/// What a press of `action`'s combination does; `None` is the window's. Main thread only.
fn act<R: Runtime>(app: &AppHandle<R>, action: Option<Action>) {
    match action {
        Some(Action::Callout) => call_out(app),
        Some(action) => chat(app, action),
        None => toggle(app),
    }
}

/// While a game runs (`in_game`), hears every combination held through the game's keyboard hook
/// (`game_keys`), each press carried out on the main thread as the plugin's are, and match details'
/// releases too; otherwise the hook is taken out. With the state locked, so one change at a time.
fn listen_in_game<R: Runtime>(app: &AppHandle<R>, state: &State, in_game: bool) {
    let combos = state.combos();
    game_keys::listen((in_game && !combos.is_empty()).then(|| {
        let app = app.clone();
        let press: game_keys::Press = Arc::new(move |tag, motion| match heard(tag, motion) {
            Heard::Nothing => {}
            Heard::Details => on_main(&app, move |app| details::on_key(app, motion)),
            Heard::Release(action) => on_main(&app, move |app| released(app, action)),
            Heard::Press(action) => on_main(&app, move |app| {
                info!(
                    shortcut = action.map_or("window", Action::name),
                    "a shortcut pressed in the game"
                );
                act(app, action);
            }),
        });
        (combos, press)
    }));
}

/// Match details' tag in [`State::combos`]: past every other shortcut's.
const DETAILS_TAG: u8 = Action::COUNT as u8 + 1;

/// What a key event the game's keyboard hook took is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heard {
    /// Match details' key, down, repeated or up: its panel follows each.
    Details,
    /// Another shortcut's press: `None` is the window's.
    Press(Option<Action>),
    /// A Quick chat shortcut's release: a hold of it ends.
    Release(Action),
    /// Another shortcut's repeat or release, which does nothing. The keyboard's repeats set no
    /// hold's pace: the interval does.
    Nothing,
}

/// What the key event (`motion`) of the combination tagged `tag`, as [`State::combos`] tags them,
/// is for.
fn heard(tag: u8, motion: game_keys::Motion) -> Heard {
    if tag == DETAILS_TAG {
        return Heard::Details;
    }
    let action = action_of_tag(tag);
    match motion {
        game_keys::Motion::Down => Heard::Press(action),
        game_keys::Motion::Up => action
            .filter(|action| action.holds())
            .map_or(Heard::Nothing, Heard::Release),
        game_keys::Motion::Repeat => Heard::Nothing,
    }
}

/// The action a tag of [`State::combos`] names; `None` is the window's. Match details' is not one:
/// [`heard`] tells it apart first.
fn action_of_tag(tag: u8) -> Option<Action> {
    let index = usize::from(tag.checked_sub(1)?);
    Action::ALL.get(index).copied()
}

fn toggle<R: Runtime>(app: &AppHandle<R>) {
    let Some(main) = app.get_webview_window(window::MAIN) else {
        return;
    };
    let pinned = app
        .try_state::<Hotkey>()
        .is_some_and(|hotkey| hotkey.pinned.load(Ordering::Relaxed));
    let in_game = app
        .try_state::<Service>()
        .is_some_and(|service| service.phase().in_game());
    match decide(
        main.is_visible().unwrap_or(false),
        main.is_minimized().unwrap_or(false),
        main.is_focused().unwrap_or(false),
        pinned,
        in_game,
    ) {
        Toggle::Hide => {
            unpin(app);
            let _ = main.hide();
        }
        Toggle::Show { pin } => {
            window::show(app);
            if pin {
                let _ = main.set_always_on_top(true);
                if let Some(hotkey) = app.try_state::<Hotkey>() {
                    hotkey.pinned.store(true, Ordering::Relaxed);
                }
            }
        }
    }
}

/// Takes the window off the top, if the shortcut put it there.
pub(crate) fn unpin<R: Runtime>(app: &AppHandle<R>) {
    let Some(hotkey) = app.try_state::<Hotkey>() else {
        return;
    };
    if hotkey.pinned.swap(false, Ordering::Relaxed)
        && let Some(main) = app.get_webview_window(window::MAIN)
    {
        let _ = main.set_always_on_top(false);
    }
}

/// A game started: its keyboard hook hears the shortcuts. The game is over: the hook goes, and a
/// window pinned above the game comes down to the others. A hold ends with the champ select or the
/// game it began in.
pub(crate) fn on_phase<R: Runtime>(app: &AppHandle<R>, phase: Phase) {
    if let Some(hotkey) = app.try_state::<Hotkey>() {
        listen_in_game(app, &lock(&hotkey.state), phase.in_game());
        hotkey.hold.tell(|hold| hold.phase(phase));
    }
    if !phase.in_game() {
        unpin(app);
    }
}

// ---- The shortcuts that send to a chat: the callout's, the Quick chat page's and the quick
// phrase's ----

/// The quick messages the shell holds a shortcut for, one slot each (`ComebackSettings::QUICK_LIMIT`).
const MESSAGES: usize = 10;
const _: () = assert!(MESSAGES == winer_core::settings::ComebackSettings::QUICK_LIMIT);

/// What a press of one of the other shortcuts does. Each holds a combination of its own, let go and
/// taken back with the window's, and never one another holds: the settings keep them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    /// Sends the callout (`automation.callout.hotkey`).
    Callout,
    /// Sends a random line to the team: champ select's chat, or the game's team chat
    /// (`comeback.hotkey`).
    Comeback,
    /// Sends a random line to everyone in the game; in champ select, to its chat
    /// (`comeback.all_hotkey`).
    ComebackAll,
    /// Sends the first quick phrase, in champ select, to the teammate the user has asked to trade
    /// champions with (`comeback.phrase_hotkey`).
    Phrase,
    /// Sends quick message `n`, counted from 0 (`comeback.messages[n].hotkey`): to champ select's
    /// chat, or the game's team or all chat as the message says.
    Message(u8),
}

impl Action {
    /// How many there are: the four, then a slot for each quick message.
    const COUNT: usize = 4 + MESSAGES;

    /// Every one, in the order of the slots and their ids.
    const ALL: [Self; Self::COUNT] = [
        Self::Callout,
        Self::Comeback,
        Self::ComebackAll,
        Self::Phrase,
        Self::Message(0),
        Self::Message(1),
        Self::Message(2),
        Self::Message(3),
        Self::Message(4),
        Self::Message(5),
        Self::Message(6),
        Self::Message(7),
        Self::Message(8),
        Self::Message(9),
    ];

    /// Its place in [`Self::ALL`], the slots and their ids.
    fn index(self) -> usize {
        match self {
            Self::Callout => 0,
            Self::Comeback => 1,
            Self::ComebackAll => 2,
            Self::Phrase => 3,
            Self::Message(n) => 4 + usize::from(n),
        }
    }

    /// How the game's keyboard hook names it ([`State::combos`]): its place plus one, the window's
    /// being 0.
    fn tag(self) -> u8 {
        // At most `COUNT`, far below `u8::MAX`.
        self.index() as u8 + 1
    }

    /// Whether holding its shortcut down repeats it while hold to repeat is on (`hold`): the Quick
    /// chat page's do, the callout's does not.
    fn holds(self) -> bool {
        self != Self::Callout
    }

    /// What the log calls its shortcut.
    fn name(self) -> &'static str {
        match self {
            Self::Callout => "callout",
            Self::Comeback => "random line",
            Self::ComebackAll => "all-chat random line",
            Self::Phrase => "quick phrase",
            Self::Message(_) => "quick message",
        }
    }
}

/// The combination one of the other shortcuts holds.
#[derive(Default)]
struct Slot {
    wanted: Option<String>,
    registered: Option<Shortcut>,
    error: Option<String>,
}

impl Slot {
    fn status(&self) -> CalloutHotkeyStatus {
        CalloutHotkeyStatus {
            shortcut: self.wanted.clone(),
            active: self.registered.is_some(),
            error: self.error.clone(),
        }
    }

    /// The combination to hold now: the wanted one, unless the recorder has every shortcut let go.
    fn target(&self, suspended: bool) -> Option<Result<Shortcut, String>> {
        self.wanted.as_deref().filter(|_| !suspended).map(parse)
    }
}

/// Holds the combination the settings name for the callout, `None` for none. Returns at once; the
/// outcome reaches the window as a [`HotkeyStatus`] event.
pub(crate) fn apply_callout<R: Runtime>(app: &AppHandle<R>, wanted: Option<String>) {
    drop(update(app, move |state| {
        state.slot(Action::Callout).wanted = wanted;
    }));
}

/// Holds the combinations the settings name for the Quick chat page's shortcuts: its random line's
/// to the team (`team`) and to everyone (`all`), the quick phrase's (`phrase`) and each quick
/// message's (`messages`, in their order; past the tenth they are ignored), `None` for none; and
/// whether holding one repeats it (`hold_repeat`), which ends a hold once off. Returns at once; the
/// outcome reaches the window as a [`HotkeyStatus`] event.
pub(crate) fn apply_comebacks<R: Runtime>(
    app: &AppHandle<R>,
    team: Option<String>,
    all: Option<String>,
    phrase: Option<String>,
    messages: Vec<Option<String>>,
    hold_repeat: bool,
) {
    drop(update(app, move |state| {
        state.hold_repeat = hold_repeat;
        state.slot(Action::Comeback).wanted = team;
        state.slot(Action::ComebackAll).wanted = all;
        state.slot(Action::Phrase).wanted = phrase;
        let mut messages = messages.into_iter();
        for n in 0..MESSAGES as u8 {
            state.slot(Action::Message(n)).wanted = messages.next().flatten();
        }
    }));
}

/// The quick messages' combinations in the settings, in their order, for [`apply_comebacks`].
pub(crate) fn message_hotkeys(settings: &winer_core::Settings) -> Vec<Option<String>> {
    settings
        .comeback
        .messages
        .iter()
        .map(|message| message.hotkey.clone())
        .collect()
}

/// Lets go of what `action`'s slot holds, unless it is still the combination to hold. Main thread
/// only.
fn release<R: Runtime>(app: &AppHandle<R>, state: &mut State, action: Action) {
    let suspended = state.suspended;
    let slot = state.slot(action);
    let target = slot.target(suspended);
    let keep =
        matches!((&target, slot.registered), (Some(Ok(wanted)), Some(held)) if *wanted == held);
    if !keep
        && let Some(held) = slot.registered.take()
        && let Some(manager) = app.try_state::<GlobalShortcut<R>>()
        && let Err(error) = manager.unregister(held)
    {
        warn!(%error, "the {}'s old shortcut was not released", action.name());
    }
}

/// Registers the combination `action`'s slot wants, and records its id for the handler. Main
/// thread only.
fn take<R: Runtime>(app: &AppHandle<R>, state: &mut State, action: Action, id: &AtomicU32) {
    let suspended = state.suspended;
    let slot = state.slot(action);
    let target = slot.target(suspended);
    slot.error = None;
    match target {
        None => {}
        Some(Err(error)) => slot.error = Some(error),
        Some(Ok(shortcut)) if slot.registered == Some(shortcut) => {}
        Some(Ok(shortcut)) => match app.try_state::<GlobalShortcut<R>>() {
            None => slot.error = Some("the global shortcut plugin is not running".into()),
            Some(manager) => match manager.register(shortcut) {
                Ok(()) => {
                    info!(%shortcut, "{} shortcut registered", action.name());
                    slot.registered = Some(shortcut);
                }
                Err(error) => {
                    warn!(%error, %shortcut, "{} shortcut refused", action.name());
                    slot.error = Some(error.to_string());
                }
            },
        },
    }
    id.store(
        slot.registered.map_or(0, |shortcut| shortcut.id()),
        Ordering::Release,
    );
}

/// Which of the other shortcuts `shortcut` is, by the ids registered for them (`ids`, in
/// [`Action::ALL`]'s order; 0: that one holds none). `None`: it is the window's.
fn action_of(ids: &[u32; Action::COUNT], shortcut: &Shortcut) -> Option<Action> {
    Action::ALL
        .into_iter()
        .zip(ids)
        .find(|&(_, &id)| id != 0 && id == shortcut.id())
        .map(|(action, _)| action)
}

/// A press of the callout's shortcut. What it does is the core's to say (`Service::callout_press`):
/// champ select's lines go to its chat over the client's API, as 发送到队伍 sends them; the game's
/// are typed into the game's chat here, off the main thread. What came of it goes to the activity
/// feed, since the window may be hidden behind the game. One press at a time, of this shortcut or
/// a comeback's: another one while something is going out does nothing.
fn call_out<R: Runtime>(app: &AppHandle<R>) {
    let (Some(service), Some(hotkey)) = (app.try_state::<Service>(), app.try_state::<Hotkey>())
    else {
        return;
    };
    if hotkey.sending.swap(true, Ordering::AcqRel) {
        return;
    }
    let (service, sending) = (service.inner().clone(), Sending(app.clone()));
    match service.callout_press() {
        Press::ChampSelect => {
            tauri::async_runtime::spawn(async move {
                let _sending = sending;
                service.report(match service.send_callout(Some(Audience::Team)).await {
                    Ok(lines) => NoticeKind::CalledOut { lines },
                    Err(error) => NoticeKind::Failed {
                        action: "callout".into(),
                        message: error.to_string(),
                    },
                });
            });
        }
        // The game's rights are checked as the keys are about to go (`game_chat`).
        Press::Game(lines) => {
            tauri::async_runtime::spawn_blocking(move || {
                let _sending = sending;
                service.report(game_chat::notice(game_chat::type_lines(
                    &lines,
                    false,
                    HeldKeys::Wait,
                )));
            });
        }
        Press::Skip(reason) => {
            info!(?reason, "the callout's shortcut sent nothing");
            service.report(NoticeKind::CalloutSkipped { reason });
        }
    }
}

/// A press of one of the Quick chat page's shortcuts: a random line's, to the team or everyone, the
/// quick phrase's or a quick message's. Its line goes out as the core says (`send_once`), what came
/// of it to the activity feed, since the window may be hidden behind the game. With hold to repeat
/// on (`comeback.hold_repeat`) the press starts a hold: while its key stays down, the line goes out
/// again at the switch's interval (`hold::Hold`), until the key comes up (the plugin's release in
/// champ select, the game's keyboard hook's in a game) or something else ends it. A press, hold and
/// all, is one send: another press of any of these or the callout's meanwhile does nothing. Main
/// thread only.
fn chat<R: Runtime>(app: &AppHandle<R>, action: Action) {
    let (Some(service), Some(hotkey)) = (app.try_state::<Service>(), app.try_state::<Hotkey>())
    else {
        return;
    };
    // A quick message is found by the combination its slot holds, never by its place
    // (`Service::message_press`): a press that crosses an edit sends the message it was for, or
    // nothing.
    let combination = match action {
        Action::Message(_) => {
            let Some(combination) = lock(&hotkey.state).slots[action.index()].wanted.clone() else {
                return;
            };
            Some(combination)
        }
        _ => None,
    };
    if hotkey.sending.swap(true, Ordering::AcqRel) {
        return;
    }
    // The key a hold asks about before each line after the first (`Hold::confirm`).
    let key = lock(&hotkey.state).slots[action.index()]
        .registered
        .as_ref()
        .and_then(game_keys::Combo::of)
        .map(|combo| combo.key);
    let (service, sending) = (service.inner().clone(), Sending(app.clone()));
    let rule = service.settings().comeback.hold_repeat;
    let holding = if rule.on {
        let shortcut = hotkey.ids[action.index()].load(Ordering::Acquire);
        let hold = hold::Hold::new(action.tag(), shortcut, service.phase(), Instant::now());
        // `sending` keeps a second hold from starting, so the slot is free.
        let Some(holding) = hotkey.hold.start(hold) else {
            return;
        };
        info!(
            shortcut = action.name(),
            interval_ms = rule.interval_ms,
            "a shortcut held to repeat: its line goes out again until it is let go"
        );
        Some(holding)
    } else {
        None
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(holding) = holding else {
            send_once(
                &service,
                action,
                combination.as_deref(),
                HeldKeys::Wait,
                false,
            )
            .await;
            drop(sending);
            return;
        };
        let (stop, lines) = repeat(&service, action, combination.as_deref(), key, &holding).await;
        let held = holding.with(|hold| hold.since().elapsed());
        // The slot is free before the next press can come through.
        if let Some(hotkey) = app.try_state::<Hotkey>() {
            hotkey.hold.finish(&holding);
        }
        drop(sending);
        info!(
            shortcut = action.name(),
            reason = ?stop,
            lines,
            held_ms = u64::try_from(held.as_millis()).unwrap_or(u64::MAX),
            "stopped repeating a held shortcut"
        );
    });
}

/// Sends `action`'s line, then again each time `holding` says so, until it says stop: why, and how
/// many lines went out whole. Every line lifts the modifiers held rather than wait for them, since
/// they stay down for as long as the shortcut is held (`HeldKeys::Lift`). The first line is the
/// press's and told as one; after it only a line that did not go out is told, or the activity feed
/// would fill with them.
async fn repeat(
    service: &Service,
    action: Action,
    combination: Option<&str>,
    key: Option<u16>,
    holding: &hold::Holding,
) -> (hold::Stop, u32) {
    let (mut lines, mut first) = (0, true);
    loop {
        let outcome = send_once(service, action, combination, HeldKeys::Lift, !first).await;
        first = false;
        if outcome != Outcome::NotSent {
            lines += 1;
        }
        let rule = service.settings().comeback.hold_repeat;
        let interval = rule
            .on
            .then(|| Duration::from_millis(u64::from(rule.interval_ms)));
        let mut next = holding.with(|hold| hold.sent(outcome, interval, Instant::now()));
        loop {
            match next {
                Next::Send => {
                    match holding.with(|hold| hold.confirm(|| key.is_none_or(game_keys::is_down))) {
                        Next::Stop(stop) => return (stop, lines),
                        _ => break,
                    }
                }
                Next::Wait(wait) => {
                    holding.wait(wait).await;
                    next = holding.with(|hold| hold.due(Instant::now()));
                }
                Next::Stop(stop) => return (stop, lines),
            }
        }
    }
}

/// Sends one line of `action`'s as one press of its shortcut does, and puts what came of it in the
/// activity feed; with `quiet` (a hold's lines after its first) only a line that did not go out. The
/// core decides what goes where: champ select's line is posted in its chat over the client's API,
/// the game's typed into the game's chat here, the modifiers still down waited for or lifted as
/// `keys` says, with `/all ` for everyone. Neither the feed nor the log keeps the line itself.
async fn send_once(
    service: &Service,
    action: Action,
    combination: Option<&str>,
    keys: HeldKeys,
    quiet: bool,
) -> Outcome {
    match action {
        Action::Comeback => random_line(service, false, keys, quiet).await,
        Action::ComebackAll => random_line(service, true, keys, quiet).await,
        Action::Message(_) => quick_message(service, combination, keys, quiet).await,
        Action::Phrase => quick_phrase(service, quiet).await,
        // The callout has a press of its own (`call_out`).
        Action::Callout => Outcome::NotSent,
    }
}

/// A random line to the team or, with `all`, to everyone (`Service::comeback_press`). A line that
/// reached the game's chat, whole or in part, is the one the next press neither repeats nor follows
/// within the spacing; one that sent nothing changes neither.
async fn random_line(service: &Service, all: bool, keys: HeldKeys, quiet: bool) -> Outcome {
    // Off the async runtime: the first press with the library in use reads its file.
    let decided = {
        let service = service.clone();
        tauri::async_runtime::spawn_blocking(move || service.comeback_press(all)).await
    };
    match decided {
        Ok(ComebackPress::ChampSelect { line, game_id }) => {
            let outcome = service.send_comeback(line, game_id).await;
            report_post(service, outcome, None, quiet)
        }
        // The game's rights are checked as the keys are about to go (`game_chat`).
        Ok(ComebackPress::Game { line, all }) => {
            let typed = {
                let service = service.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let typed = game_chat::type_lines(std::slice::from_ref(&line), all, keys);
                    if game_chat::sent(typed) > 0 {
                        service.comeback_went_out(&line);
                    }
                    typed
                })
                .await
            };
            report_typing(service, typed.ok(), all, None, quiet)
        }
        Ok(ComebackPress::Skip { place, reason }) => {
            info!(?place, ?reason, "a random line's shortcut sent nothing");
            service.report(NoticeKind::ComebackSkipped {
                place,
                reason,
                message: None,
                spacing_ms: too_soon_ms(reason == CalloutSkip::TooSoon, service.comeback_spacing()),
            });
            Outcome::NotSent
        }
        Err(error) => {
            warn!(%error, "a random line's shortcut was not carried out");
            Outcome::NotSent
        }
    }
}

/// The quick message the slot's `combination` names (`Service::message_press`). One that reached
/// the game's chat, whole or in part, starts the spacing; it is no random line to avoid.
async fn quick_message(
    service: &Service,
    combination: Option<&str>,
    keys: HeldKeys,
    quiet: bool,
) -> Outcome {
    let Some(combination) = combination else {
        return Outcome::NotSent;
    };
    let (number, press) = service.message_press(combination);
    // The message was removed as the combination was pressed: nothing goes out, and no other
    // line's skip is told for it.
    if number.is_none() {
        info!("a quick message's shortcut pressed as its message was removed");
        return Outcome::NotSent;
    }
    match press {
        ComebackPress::ChampSelect { line, game_id } => {
            let outcome = service.send_message(line, game_id).await;
            report_post(service, outcome, number, quiet)
        }
        ComebackPress::Game { line, all } => {
            let typed = {
                let service = service.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    let typed = game_chat::type_lines(std::slice::from_ref(&line), all, keys);
                    if game_chat::sent(typed) > 0 {
                        service.message_went_out();
                    }
                    typed
                })
                .await
            };
            report_typing(service, typed.ok(), all, number, quiet)
        }
        ComebackPress::Skip { place, reason } => {
            info!(
                ?place,
                ?reason,
                ?number,
                "a quick message's shortcut sent nothing"
            );
            service.report(NoticeKind::ComebackSkipped {
                place,
                reason,
                message: number,
                spacing_ms: too_soon_ms(reason == CalloutSkip::TooSoon, service.comeback_spacing()),
            });
            Outcome::NotSent
        }
    }
}

/// The first quick phrase, in champ select, to the teammate the user has asked to trade with
/// (`Service::phrase_press`), posted in its chat behind the spacing
/// (`Service::send_phrase_by_shortcut`).
async fn quick_phrase(service: &Service, quiet: bool) -> Outcome {
    let trigger = PhraseTrigger::Shortcut;
    let skipped = |reason: PhraseSkip| NoticeKind::PhraseSkipped {
        reason,
        trigger,
        spacing_ms: too_soon_ms(reason == PhraseSkip::TooSoon, service.comeback_spacing()),
    };
    match service.phrase_press() {
        PhrasePress::Send { game_id, cell_id } => {
            let (notice, outcome) = match service.send_phrase_by_shortcut(game_id, cell_id).await {
                Ok(Spaced::Sent) => (NoticeKind::PhraseSent { trigger }, Outcome::Posted),
                // Another post went out after the press was decided.
                Ok(Spaced::TooSoon(_)) => (skipped(PhraseSkip::TooSoon), Outcome::NotSent),
                Err(error) => (
                    NoticeKind::Failed {
                        action: "phrase".into(),
                        message: error.to_string(),
                    },
                    Outcome::NotSent,
                ),
            };
            if !(quiet && outcome == Outcome::Posted) {
                service.report(notice);
            }
            outcome
        }
        PhrasePress::Skip(reason) => {
            info!(?reason, "the quick phrase's shortcut sent nothing");
            service.report(skipped(reason));
            Outcome::NotSent
        }
    }
}

/// Puts what came of a post in champ select's chat in the activity feed (`posted`), unless it went
/// out and is `quiet`; what it was, for a hold.
fn report_post(
    service: &Service,
    outcome: Result<Spaced, CoreError>,
    message: Option<u8>,
    quiet: bool,
) -> Outcome {
    let went = matches!(outcome, Ok(Spaced::Sent));
    if !(went && quiet) {
        service.report(posted(outcome, message, service.comeback_spacing()));
    }
    if went {
        Outcome::Posted
    } else {
        Outcome::NotSent
    }
}

/// Puts what came of typing a line into the game (`None`: its thread failed) in the activity feed,
/// unless the whole line went out and is `quiet`; what it was, for a hold.
fn report_typing(
    service: &Service,
    typed: Option<Typed>,
    all: bool,
    message: Option<u8>,
    quiet: bool,
) -> Outcome {
    let Some(typed) = typed else {
        return Outcome::NotSent;
    };
    let whole = matches!(typed, Typed::Sent(_));
    if !(whole && quiet) {
        service.report(game_chat::comeback_notice(typed, all, message));
    }
    if whole {
        Outcome::Typed
    } else {
        Outcome::NotSent
    }
}

/// What came of posting a line of the Quick chat page in champ select's chat: quick message
/// `message` (counted from 1), or for `None` a random line. A too-soon skip names the spacing in
/// force (`spacing`).
fn posted(
    outcome: Result<Spaced, CoreError>,
    message: Option<u8>,
    spacing: Duration,
) -> NoticeKind {
    match outcome {
        Ok(Spaced::Sent) => NoticeKind::ComebackSent {
            place: ComebackPlace::ChampSelect,
            messages: 1,
            message,
        },
        // Another post went out after the press was decided.
        Ok(Spaced::TooSoon(_)) => NoticeKind::ComebackSkipped {
            place: ComebackPlace::ChampSelect,
            reason: CalloutSkip::TooSoon,
            message,
            spacing_ms: too_soon_ms(true, spacing),
        },
        Err(error) => NoticeKind::Failed {
            action: if message.is_some() {
                "message"
            } else {
                "comeback"
            }
            .into(),
            message: error.to_string(),
        },
    }
}

/// The spacing a too-soon skip names, in milliseconds (`too_soon`); none for any other skip.
fn too_soon_ms(too_soon: bool, spacing: Duration) -> Option<u32> {
    too_soon.then(|| u32::try_from(spacing.as_millis()).unwrap_or(u32::MAX))
}

/// The key of `action`'s combination came up: a hold of it ends (`hold::Hold::release`). From the
/// plugin's watch of the key, off the main thread, or from the game's keyboard hook through it.
fn released<R: Runtime>(app: &AppHandle<R>, action: Action) {
    if let Some(hotkey) = app.try_state::<Hotkey>() {
        hotkey.hold.tell(|hold| hold.release(action.tag()));
    }
}

/// A press of the callout's, a Quick chat line's or the quick phrase's shortcut under way: dropped
/// however the press ends, it lets the next one through.
struct Sending<R: Runtime>(AppHandle<R>);

impl<R: Runtime> Drop for Sending<R> {
    fn drop(&mut self) {
        if let Some(hotkey) = self.0.try_state::<Hotkey>() {
            hotkey.sending.store(false, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use winer_core::settings::{DEFAULT_HOTKEY, DETAILS_HOTKEY, HOTKEY_KEYS, normalize_hotkey};

    use super::*;

    #[test]
    fn every_combination_the_settings_write_is_one_the_plugin_reads() {
        let letters = ('A'..='Z').map(String::from);
        let digits = ('0'..='9').map(String::from);
        let function = (1..=24).map(|n| format!("F{n}"));
        let named = HOTKEY_KEYS.iter().map(|key| (*key).to_owned());
        for key in letters.chain(digits).chain(function).chain(named) {
            let combination = normalize_hotkey(&format!("Ctrl+Alt+Shift+Win+{key}"))
                .unwrap_or_else(|| panic!("{key} is a key the settings take"));
            assert!(parse(&combination).is_ok(), "{combination} parses");
        }
        assert_eq!(
            parse(DEFAULT_HOTKEY),
            parse("alt+Backquote"),
            "the default is Alt+`"
        );
        assert!(parse("Ctrl+Nonsense").is_err());
    }

    #[test]
    fn a_press_hides_a_window_in_front_and_brings_up_any_other() {
        // visible, minimized, focused, pinned, in game
        assert_eq!(decide(true, false, true, false, false), Toggle::Hide);
        assert_eq!(
            decide(true, false, false, true, true),
            Toggle::Hide,
            "pinned above the game counts as in front, even with the game focused"
        );
        assert_eq!(
            decide(true, false, false, false, true),
            Toggle::Show { pin: true },
            "behind the game: brought up and pinned"
        );
        assert_eq!(
            decide(false, false, false, false, false),
            Toggle::Show { pin: false }
        );
        assert_eq!(
            decide(true, true, true, false, true),
            Toggle::Show { pin: true },
            "a minimized window comes back"
        );
    }

    // ---- The shortcuts that send to a chat ----

    #[test]
    fn each_press_is_told_apart_by_the_id_registered_for_its_combination() {
        let [window, callout, team, all, phrase] =
            [DEFAULT_HOTKEY, "Ctrl+Shift+X", "Alt+3", "Alt+4", "Alt+6"].map(|combination| {
                parse(combination).unwrap_or_else(|error| panic!("{combination}: {error}"))
            });
        let distinct: std::collections::HashSet<u32> = [&window, &callout, &team, &all, &phrase]
            .iter()
            .map(|shortcut| shortcut.id())
            .collect();
        assert_eq!(distinct.len(), 5, "five combinations, five ids");
        let message = parse("Ctrl+Alt+F10").unwrap();
        let mut ids = [0; Action::COUNT];
        for (action, shortcut) in [
            (Action::Callout, &callout),
            (Action::Comeback, &team),
            (Action::ComebackAll, &all),
            (Action::Phrase, &phrase),
            (Action::Message(9), &message),
        ] {
            ids[action.index()] = shortcut.id();
        }
        assert_eq!(action_of(&ids, &callout), Some(Action::Callout));
        assert_eq!(action_of(&ids, &team), Some(Action::Comeback));
        assert_eq!(action_of(&ids, &all), Some(Action::ComebackAll));
        assert_eq!(action_of(&ids, &phrase), Some(Action::Phrase));
        assert_eq!(action_of(&ids, &message), Some(Action::Message(9)));
        assert_eq!(
            action_of(&ids, &window),
            None,
            "the window's stays the window's"
        );
        assert_eq!(
            action_of(&[0; Action::COUNT], &callout),
            None,
            "with none registered, every press is the window's"
        );
        ids[Action::Comeback.index()] = 0;
        assert_eq!(
            action_of(&ids, &team),
            None,
            "a slot that holds nothing takes no press"
        );
    }

    #[test]
    fn the_game_hears_every_combination_held_and_tells_them_apart_by_their_tags() {
        let mut state = State::default();
        assert!(state.combos().is_empty(), "nothing held, nothing heard");
        state.registered = Some(parse(DEFAULT_HOTKEY).unwrap());
        state.slot(Action::Comeback).registered = Some(parse("Alt+5").unwrap());
        state.slot(Action::Phrase).registered = Some(parse("Alt+6").unwrap());
        state.slot(Action::Message(0)).registered = Some(parse("Alt+1").unwrap());
        state.slot(Action::Message(9)).registered = Some(parse("Alt+0").unwrap());
        // Wanted but refused: the system's shortcut does not hold it, so neither does the game's.
        state.slot(Action::Callout).wanted = Some("Alt+3".into());
        let combos = state.combos();
        let tags: Vec<(u16, u8)> = combos
            .iter()
            .map(|(combo, tag)| (combo.key, *tag))
            .collect();
        assert_eq!(
            tags,
            [(0xC0, 0), (0x35, 2), (0x36, 4), (0x31, 5), (0x30, 14)]
        );
        assert_eq!(action_of_tag(0), None, "the window's");
        for (tag, action) in (1..).zip(Action::ALL) {
            assert_eq!(action.tag(), tag);
            assert_eq!(action_of_tag(tag), Some(action));
        }
        assert_eq!(action_of_tag(Action::COUNT as u8 + 1), None);
        for (index, action) in Action::ALL.into_iter().enumerate() {
            assert_eq!(action.index(), index, "{action:?} sits at its own place");
        }
    }

    #[test]
    fn match_details_is_heard_in_the_game_alone_and_told_apart_from_the_others() {
        let state = State {
            details: Some(parse(DETAILS_HOTKEY).unwrap()),
            ..State::default()
        };
        let combos = state.combos();
        assert_eq!(
            combos
                .iter()
                .map(|(combo, tag)| (combo.key, *tag))
                .collect::<Vec<_>>(),
            [(0xC0, DETAILS_TAG)],
            "heard in the game, though the system holds nothing for it"
        );
        assert!(combos[0].0.mods.ctrl && !combos[0].0.mods.alt);
        assert_eq!(state.status(), State::default().status(), "nor reports it");
        assert!(
            Action::ALL
                .into_iter()
                .all(|action| action.tag() != DETAILS_TAG),
            "a tag of its own"
        );
        use game_keys::Motion::{Down, Repeat, Up};
        assert_eq!(heard(DETAILS_TAG, Down), Heard::Details);
        assert_eq!(heard(DETAILS_TAG, Repeat), Heard::Details, "its repeats");
        assert_eq!(heard(DETAILS_TAG, Up), Heard::Details, "and its release");
        assert_eq!(heard(0, Down), Heard::Press(None), "the window's");
        assert_eq!(heard(1, Down), Heard::Press(Some(Action::Callout)));
        assert_eq!(
            heard(0, Repeat),
            Heard::Nothing,
            "the others' repeats do nothing"
        );
        assert_eq!(heard(0, Up), Heard::Nothing, "nor the window's release");
    }

    #[test]
    fn a_too_soon_skip_names_the_spacing_in_force_and_no_other_skip_does() {
        let half = Duration::from_millis(500);
        assert_eq!(
            posted(
                Ok(Spaced::TooSoon(Duration::from_millis(80))),
                Some(2),
                half
            ),
            NoticeKind::ComebackSkipped {
                place: ComebackPlace::ChampSelect,
                reason: CalloutSkip::TooSoon,
                message: Some(2),
                spacing_ms: Some(500),
            },
            "the interval of hold to repeat, not what was left of it"
        );
        assert_eq!(
            posted(
                Ok(Spaced::TooSoon(Duration::from_secs(1))),
                None,
                winer_core::comeback::SPACING
            ),
            NoticeKind::ComebackSkipped {
                place: ComebackPlace::ChampSelect,
                reason: CalloutSkip::TooSoon,
                message: None,
                spacing_ms: Some(3000),
            }
        );
        assert_eq!(
            posted(Ok(Spaced::Sent), None, half),
            NoticeKind::ComebackSent {
                place: ComebackPlace::ChampSelect,
                messages: 1,
                message: None
            }
        );
        assert_eq!(too_soon_ms(false, half), None);
        assert_eq!(too_soon_ms(true, Duration::from_millis(100)), Some(100));
    }

    #[test]
    fn a_quick_chat_shortcuts_release_is_heard_in_the_game_for_its_hold() {
        use game_keys::Motion::{Down, Repeat, Up};
        let chat = [
            Action::Comeback,
            Action::ComebackAll,
            Action::Phrase,
            Action::Message(0),
            Action::Message(9),
        ];
        for action in chat {
            assert!(action.holds(), "{action:?} repeats while held");
            assert_eq!(heard(action.tag(), Up), Heard::Release(action));
            assert_eq!(
                heard(action.tag(), Repeat),
                Heard::Nothing,
                "the keyboard's repeats set no pace"
            );
            assert_eq!(heard(action.tag(), Down), Heard::Press(Some(action)));
        }
        assert!(
            !Action::Callout.holds(),
            "the callout's is no Quick chat shortcut"
        );
        assert_eq!(heard(Action::Callout.tag(), Up), Heard::Nothing);
        assert_eq!(heard(0, Up), Heard::Nothing, "the window's");
        assert_eq!(heard(DETAILS_TAG, Up), Heard::Details);
    }

    #[test]
    fn a_shortcut_holds_its_combination_unless_the_recorder_lets_go_of_all() {
        let slot = Slot {
            wanted: Some("Ctrl+Shift+X".into()),
            ..Slot::default()
        };
        assert_eq!(slot.target(false), Some(parse("Ctrl+Shift+X")));
        assert_eq!(
            slot.target(true),
            None,
            "let go while a combination is recorded"
        );
        assert_eq!(Slot::default().target(false), None);
        let nonsense = Slot {
            wanted: Some("Ctrl+Nonsense".into()),
            ..Slot::default()
        };
        assert!(matches!(nonsense.target(false), Some(Err(_))));
        assert_eq!(
            slot.status(),
            CalloutHotkeyStatus {
                shortcut: Some("Ctrl+Shift+X".into()),
                active: false,
                error: None
            }
        );
    }

    #[test]
    fn the_status_reports_each_shortcut_under_its_own_name() {
        let mut state = State::default();
        state.slot(Action::Callout).wanted = Some("Ctrl+Shift+X".into());
        state.slot(Action::Comeback).registered = Some(parse("Alt+3").unwrap());
        state.slot(Action::Comeback).wanted = Some("Alt+3".into());
        state.slot(Action::ComebackAll).error = Some("HotKey already registered".into());
        state.slot(Action::Phrase).wanted = Some("Alt+6".into());
        state.slot(Action::Message(2)).wanted = Some("Alt+1".into());
        state.slot(Action::Message(2)).registered = Some(parse("Alt+1").unwrap());
        let status = state.status();
        assert_eq!(status.messages.len(), MESSAGES, "every slot, set or not");
        assert_eq!(
            status.messages[2],
            CalloutHotkeyStatus {
                shortcut: Some("Alt+1".into()),
                active: true,
                error: None
            }
        );
        assert_eq!(status.messages[0], CalloutHotkeyStatus::default());
        assert_eq!(status.callout.shortcut.as_deref(), Some("Ctrl+Shift+X"));
        assert!(!status.callout.active);
        assert_eq!(
            status.comeback,
            CalloutHotkeyStatus {
                shortcut: Some("Alt+3".into()),
                active: true,
                error: None
            }
        );
        assert_eq!(
            status.comeback_all.error.as_deref(),
            Some("HotKey already registered")
        );
        assert_eq!(status.phrase.shortcut.as_deref(), Some("Alt+6"));
        assert!(!status.phrase.active);
        assert_eq!(status.shortcut, None, "the window's own is apart");
    }
}
