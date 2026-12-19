//! Typing the callout and the Quick chat page's lines, the post-game sentences (赛后喊话) among them,
//! into the game's own chat, which has no API to post to: synthesized key presses into the game's
//! window (Windows `SendInput`). The modifiers held come up ahead of every batch of keys, Enter
//! opens the team chat, the text goes in at once as Unicode characters (whatever the keyboard
//! layout or input method), Enter sends it, one message at a time; a message to everyone starts
//! with `/all `. It is opt-in (`automation.callout.inGame`, `comeback.inGame`) and only ever types
//! into the game's window while that already is the foreground window: winer never brings it
//! there, and stops at the first batch of keys it finds anything else in front. Nor does it type
//! into a game that runs with more rights than winer: the system would drop every key, and say
//! nothing.
//!
//! What is typed, and when, is planned and carried out here on a [`Keyboard`], without touching
//! the system, and tested on every platform; `imp` is the system's keyboard on Windows and types
//! nothing elsewhere.

// The plan is carried out on Windows only; elsewhere it is still compiled for its tests.
#![cfg_attr(not(windows), allow(dead_code))]

use std::time::{Duration, Instant};

use tracing::info;
use winer_core::view::{CalloutSkip, ComebackPlace, NoticeKind};

/// The game's executable: its window is the only one typed into.
const GAME_EXE: &str = "League of Legends.exe";

/// The longest message typed at once, in UTF-16 units. The game cuts a longer message off where
/// its chat's limit is, which was not measured (players report 150 to 230 characters); a line
/// longer than this goes out as two messages instead, well within it.
pub(crate) const MESSAGE_LIMIT: usize = 80;

/// What a message to everyone in the game starts with: the game's chat takes it for the channel and
/// sends the rest to all (not measured on Tencent's servers). It counts toward [`MESSAGE_LIMIT`]
/// like the rest of the message.
pub(crate) const ALL_CHAT: &str = "/all ";

/// The modifiers' own keys, either side of each, as typing lifts them ([`lifts`]): the virtual key,
/// the scan code it goes with (the right-hand Ctrl and Alt and both Windows keys are extended keys),
/// and whether it is extended. `GetAsyncKeyState` tells the sides apart by these virtual keys. No
/// other key matters: one held from before the shortcut does not repeat, since only the last key
/// pressed does, the shortcut's own, whose repeats the hook takes from the game (`game_keys`), so
/// Space held for the camera, Tab for the scoreboard, or F22, which some software kept down on the
/// owner's PC (2026-12-05), stays as it is.
pub(crate) const MODIFIER_KEYS: [(u16, u16, bool); 8] = [
    (0xA0, 0x2A, false), // left Shift
    (0xA1, 0x36, false), // right Shift
    (0xA2, 0x1D, false), // left Ctrl
    (0xA3, 0x1D, true),  // right Ctrl
    (0xA4, 0x38, false), // left Alt
    (0xA5, 0x38, true),  // right Alt
    (0x5B, 0x5B, true),  // left Windows
    (0x5C, 0x5C, true),  // right Windows
];

/// A virtual key no key has ("Unassigned", learn.microsoft.com, "Virtual-Key Codes"), pressed and
/// released before Alt or Windows is lifted so that neither comes up alone. The hook took the
/// shortcut's own key from the game, so to Windows the user pressed Alt or Windows and nothing
/// after it: Windows opens Start when Windows comes up so, and a window's menu takes the keyboard
/// when Alt does. AutoHotkey masks a hotkey's Alt and Windows the same way (`#MenuMaskKey`, where
/// `vkE8` is the usual choice). What the game makes of the key is not measured
/// (`docs/platform-notes.md`).
const MASK_KEY: u16 = 0xE8;

/// How long typing waits before its first Enter, `since` the last Enter typed before it (`None`:
/// none yet): two lines keep [`Pause::Message`] apart whatever sent them (two presses, two
/// shortcuts, the callout), as two messages of one line do. A short custom spacing
/// (`comeback.spacing`, 0.1 s at least) would otherwise let the next Enter land in a chat box still
/// open, and the characters after it reach the game as key presses.
pub(crate) fn floor_wait(since: Option<Duration>) -> Duration {
    since.map_or(Duration::ZERO, |since| {
        Pause::Message.duration().saturating_sub(since)
    })
}

/// When winer last typed into the game, for the next line's [`floor_wait`]: its last Enter, or the
/// key it stopped at.
#[derive(Debug, Default)]
pub(crate) struct Floor {
    last: Option<Instant>,
}

impl Floor {
    /// How long the next line waits at `now` before its first Enter.
    pub(crate) fn wait(&self, now: Instant) -> Duration {
        floor_wait(self.last.map(|at| now.saturating_duration_since(at)))
    }

    /// What came of a line at `now`: one that pressed any key counts, one that typed nothing does
    /// not.
    pub(crate) fn record(&mut self, typed: Typed, now: Instant) {
        if !matches!(typed, Typed::Nothing(_)) {
            self.last = Some(now);
        }
    }
}

/// Enter's virtual key and scan code. The scan code goes along: a game reading the keyboard by
/// scan code would otherwise see a key without one.
const VK_RETURN: u16 = 0x0D;
const ENTER_SCAN: u16 = 0x1C;
/// `KEYBDINPUT` flags.
const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
const KEYEVENTF_KEYUP: u32 = 0x0002;
const KEYEVENTF_UNICODE: u32 = 0x0004;

/// The key events that lift `down`, the modifiers' own keys down as a batch of typing is about to
/// go (any other virtual key is not one, and stays as it is): each one's key-up, in
/// [`MODIFIER_KEYS`]' order, after a press of [`MASK_KEY`] when Alt or Windows is among them. Shift
/// still down with an Enter would open the chat to everyone, and Ctrl, Alt or Windows would make a
/// shortcut of it (Alt+Enter leaves full screen). Typing lifts them rather than wait for them to
/// come up: the owner holds Ctrl between presses of Ctrl+1, and on 2026-12-05 every such press
/// waited 1.5 s for it and typed nothing. They are never pressed again, since the user may have let
/// go meanwhile: one the user still holds reads as up until they let go (`game_keys` still counts
/// it for the next press of a combination).
pub(crate) fn lifts(down: &[u16]) -> Vec<KeyEvent> {
    let lifted: Vec<KeyEvent> = MODIFIER_KEYS
        .iter()
        .filter(|(vk, ..)| down.contains(vk))
        .map(|&(vk, scan, extended)| KeyEvent {
            vk,
            scan,
            flags: KEYEVENTF_KEYUP | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 },
        })
        .collect();
    let masked = lifted
        .iter()
        .any(|event| matches!(event.vk, 0xA4 | 0xA5 | 0x5B | 0x5C));
    let mask = [0, KEYEVENTF_KEYUP].map(|flags| KeyEvent {
        vk: MASK_KEY,
        scan: 0,
        flags,
    });
    mask.into_iter().filter(|_| masked).chain(lifted).collect()
}

/// One step of typing a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stroke {
    /// Enter, pressed and released: it opens the team chat, and sends what was typed into it.
    Enter,
    /// One character, typed as itself (`KEYEVENTF_UNICODE`) rather than as a key of the layout.
    Char(char),
    /// A wait before the next stroke.
    Pause(Pause),
}

/// The deliberate waits between strokes, as the typing measured in a WeGame game on 2026-11-03 had
/// them; none is measured any shorter. Synthesized key presses arrive faster than any hand types,
/// and the game takes its input frame by frame: these give the chat box the frames it needs to open
/// and close. A message's text goes in as one batch, with no wait between its characters ([`plan`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pause {
    /// After the Enter that opens the chat: the box opens on a later frame, and a character that
    /// arrived before it would reach the game as a key press (Q, W, E and R cast spells).
    Open,
    /// Before the Enter that sends: the text is in the box by then.
    Send,
    /// Between two messages: the chat box has closed again before the next Enter opens it. An
    /// Enter while it was still open would close it, and the text after it would reach the game
    /// as key presses.
    Message,
    /// The user's own wait between two messages of the post-game sentences (赛后喊话's 每句间隔),
    /// two sentences or two pieces of a long one, after [`Self::Message`]: on top of it, never
    /// instead of it.
    Gap(Duration),
}

impl Pause {
    pub(crate) fn duration(self) -> Duration {
        match self {
            Self::Open => Duration::from_millis(150),
            Self::Send => Duration::from_millis(80),
            Self::Message => Duration::from_millis(600),
            Self::Gap(gap) => gap,
        }
    }
}

/// The messages `lines` are typed as, to the team or, with `all`, to everyone: control characters
/// out (a typed carriage return is an Enter), blank lines dropped, a line longer than a message
/// cut in pieces. A message to everyone is [`ALL_CHAT`] and a piece short enough for the two to
/// fit [`MESSAGE_LIMIT`] together, so every piece of a long line carries its own.
pub(crate) fn messages(lines: &[String], all: bool) -> Vec<String> {
    let prefix = if all { ALL_CHAT } else { "" };
    let limit = MESSAGE_LIMIT - prefix.encode_utf16().count();
    lines
        .iter()
        .map(|line| line.chars().filter(|c| !c.is_control()).collect::<String>())
        .flat_map(|line| chunks(&line, limit))
        .map(|piece| format!("{prefix}{piece}"))
        .collect()
}

/// `line` in pieces of at most `limit` UTF-16 units, each cut after the last space or punctuation
/// mark that leaves it at least half full, else at the limit; never inside a character.
pub(crate) fn chunks(line: &str, limit: usize) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut rest = line.trim();
    while !rest.is_empty() {
        // `end` is where the limit falls, `cut` the last good break before it.
        let (mut units, mut end, mut cut) = (0, rest.len(), None);
        for (index, character) in rest.char_indices() {
            if units + character.len_utf16() > limit {
                end = index;
                break;
            }
            units += character.len_utf16();
            if breaks_after(character) && units * 2 >= limit {
                cut = Some(index + character.len_utf8());
            }
        }
        if end == rest.len() {
            pieces.push(rest.to_owned());
            break;
        }
        // A limit narrower than the first character still takes that character.
        let at = match cut.unwrap_or(end) {
            0 => rest.chars().next().map_or(rest.len(), char::len_utf8),
            at => at,
        };
        pieces.push(rest[..at].trim_end().to_owned());
        rest = rest[at..].trim_start();
    }
    pieces
}

/// A piece may end after this character: a space, or punctuation that closes a phrase.
fn breaks_after(character: char) -> bool {
    character.is_whitespace() || "，、；：。！？）」】,;:.!?)".contains(character)
}

/// Every stroke that types `message` into the team chat and sends it: Enter, the box's time to open,
/// the characters one after another with no wait between them, the time for them to land, and Enter.
pub(crate) fn strokes(message: &str) -> Vec<Stroke> {
    let mut strokes = vec![Stroke::Enter, Stroke::Pause(Pause::Open)];
    strokes.extend(message.chars().map(Stroke::Char));
    strokes.extend([Stroke::Pause(Pause::Send), Stroke::Enter]);
    strokes
}

/// One step of typing: key events the system takes as one batch (`SendInput`), or a wait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Keys(Vec<KeyEvent>),
    Pause(Pause),
}

/// What typing `messages` does, message by message: each one's strokes as steps, the keys between
/// two pauses in one batch, so a message's text goes in at once; every message after the first
/// opening with [`Pause::Message`], so the chat box has closed before its Enter. The modifiers are
/// lifted as each batch goes ([`type_steps`]).
pub(crate) fn plan(messages: &[String]) -> Vec<Vec<Step>> {
    messages
        .iter()
        .enumerate()
        .map(|(index, message)| {
            let mut steps: Vec<Step> = (index > 0)
                .then_some(Step::Pause(Pause::Message))
                .into_iter()
                .collect();
            let mut keys = Vec::new();
            for stroke in strokes(message) {
                if let Stroke::Pause(pause) = stroke {
                    if !keys.is_empty() {
                        steps.push(Step::Keys(std::mem::take(&mut keys)));
                    }
                    steps.push(Step::Pause(pause));
                } else {
                    keys.extend(key_events(stroke));
                }
            }
            if !keys.is_empty() {
                steps.push(Step::Keys(keys));
            }
            steps
        })
        .collect()
}

/// What typing the post-game sentences `lines` (赛后喊话) does, sentence by sentence: each one's
/// messages to everyone (`/all `), as [`plan`] has them (a sentence longer than a message goes out
/// as more than one), and every message after the first, whether the next sentence or the next
/// piece of one, opening with [`Pause::Message`] and then the user's [`Pause::Gap`] of `gap`. A
/// blank sentence is dropped. One list of steps a sentence, so typing counts the sentences that
/// went out whole.
pub(crate) fn plan_lines(lines: &[String], gap: Duration) -> Vec<Vec<Step>> {
    lines
        .iter()
        .map(|line| plan(&messages(std::slice::from_ref(line), true)).concat())
        .filter(|steps| !steps.is_empty())
        .enumerate()
        .map(|(index, steps)| {
            (index > 0)
                .then_some(Step::Pause(Pause::Message))
                .into_iter()
                .chain(steps)
                .flat_map(|step| {
                    let then = (step == Step::Pause(Pause::Message))
                        .then_some(Step::Pause(Pause::Gap(gap)));
                    std::iter::once(step).chain(then)
                })
                .collect()
        })
        .collect()
}

/// One keyboard event as `SendInput` takes it: `KEYBDINPUT`'s virtual key, scan code and flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct KeyEvent {
    pub(crate) vk: u16,
    pub(crate) scan: u16,
    pub(crate) flags: u32,
}

/// The events a stroke is made of: a key down, then up; for a character, a down and an up for each
/// of its UTF-16 units (two for one outside the Basic Multilingual Plane). A pause has none.
pub(crate) fn key_events(stroke: Stroke) -> Vec<KeyEvent> {
    match stroke {
        Stroke::Enter => vec![
            KeyEvent {
                vk: VK_RETURN,
                scan: ENTER_SCAN,
                flags: 0,
            },
            KeyEvent {
                vk: VK_RETURN,
                scan: ENTER_SCAN,
                flags: KEYEVENTF_KEYUP,
            },
        ],
        Stroke::Char(character) => character
            .encode_utf16(&mut [0; 2])
            .iter()
            .flat_map(|&unit| {
                [
                    KeyEvent {
                        vk: 0,
                        scan: unit,
                        flags: KEYEVENTF_UNICODE,
                    },
                    KeyEvent {
                        vk: 0,
                        scan: unit,
                        flags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    },
                ]
            })
            .collect(),
        Stroke::Pause(_) => Vec::new(),
    }
}

/// Whether `path`, a process's executable, is the game's.
pub(crate) fn is_game(path: &str) -> bool {
    path.rsplit(['\\', '/'])
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case(GAME_EXE))
}

/// What came of typing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Typed {
    /// Every message went out.
    Sent(u32),
    /// Nothing was typed, for this reason.
    Nothing(CalloutSkip),
    /// The typing stopped part of the way, for `reason`; `sent` messages had gone out.
    Stopped { sent: u32, reason: CalloutSkip },
}

/// The activity feed's entry for `typed`, the callout.
pub(crate) fn notice(typed: Typed) -> NoticeKind {
    match typed {
        Typed::Sent(lines) => NoticeKind::TypedInGame { lines },
        Typed::Nothing(reason) => NoticeKind::CalloutSkipped { reason },
        Typed::Stopped { sent, reason } => NoticeKind::TypingStopped {
            lines: sent,
            reason,
        },
    }
}

/// How many messages of `typed` reached the chat.
pub(crate) fn sent(typed: Typed) -> u32 {
    match typed {
        Typed::Sent(messages) | Typed::Stopped { sent: messages, .. } => messages,
        Typed::Nothing(_) => 0,
    }
}

/// The activity feed's entry for `typed`, the post-game sentences (赛后喊话): `total` of them were to
/// go out, each counted once it went out whole.
pub(crate) fn post_game_notice(typed: Typed, total: u32) -> NoticeKind {
    match typed {
        Typed::Sent(lines) => NoticeKind::PostGameSent { lines },
        Typed::Nothing(reason) => NoticeKind::PostGameSkipped { reason },
        Typed::Stopped { sent, reason } => NoticeKind::PostGameStopped {
            sent,
            total,
            reason,
        },
    }
}

/// The activity feed's entry for `typed`, a line of the Quick chat page for the team's chat or, with
/// `all`, everyone's: quick message `message` (counted from 1), or for `None` a random line.
pub(crate) fn comeback_notice(typed: Typed, all: bool, message: Option<u8>) -> NoticeKind {
    let place = if all {
        ComebackPlace::All
    } else {
        ComebackPlace::Team
    };
    match typed {
        Typed::Sent(messages) => NoticeKind::ComebackSent {
            place,
            messages,
            message,
        },
        Typed::Nothing(reason) => NoticeKind::ComebackSkipped {
            place,
            reason,
            message,
            spacing_ms: None,
        },
        Typed::Stopped { sent, reason } => NoticeKind::ComebackStopped {
            place,
            sent,
            reason,
            message,
        },
    }
}

/// The system as typing uses it ([`type_steps`]): `imp`'s on Windows, a recording in the tests.
pub(crate) trait Keyboard {
    /// Whether the game's window is still the foreground window.
    fn in_front(&mut self) -> bool;
    /// The modifiers' own keys ([`MODIFIER_KEYS`]) down now, by the system's reading.
    fn modifiers_down(&mut self) -> Vec<u16>;
    /// Sends `events` as one batch, so nothing gets between a key's down and up: whether the system
    /// took every one of them.
    fn send(&mut self, events: &[KeyEvent]) -> bool;
    /// Waits out `pause`.
    fn wait(&mut self, pause: Pause);
}

/// Types `plan` ([`plan`], or [`plan_lines`] for the post-game sentences) on `keyboard`, one list of
/// steps at a time: the count it returns is of the lists that went out whole (a message, or a
/// post-game sentence). Before every batch of keys it checks that the game's window is still in
/// front, then reads the modifiers' own keys and puts the key-ups that lift the ones down ahead of
/// the batch ([`lifts`]): those held as the shortcut was pressed come up before the first Enter,
/// and one the user presses while the line is typed (the game's Shift, or the shortcut's own
/// pressed again) before the next batch, so that no Enter typed is a Shift+Enter or an Alt+Enter.
/// Once anything else is in front, or the system refuses a batch, nothing more is typed.
pub(crate) fn type_steps(plan: Vec<Vec<Step>>, keyboard: &mut impl Keyboard) -> Typed {
    let (mut sent, mut pressed) = (0, false);
    for steps in plan {
        for step in steps {
            let keys = match step {
                Step::Pause(pause) => {
                    keyboard.wait(pause);
                    continue;
                }
                Step::Keys(keys) => keys,
            };
            let reason = if keyboard.in_front() {
                let down = keyboard.modifiers_down();
                if !down.is_empty() {
                    info!(lifted = ?named(&down), "lifting the modifiers held");
                }
                let mut batch = lifts(&down);
                batch.extend(keys);
                if keyboard.send(&batch) {
                    pressed = true;
                    continue;
                }
                CalloutSkip::Blocked
            } else {
                CalloutSkip::NotInFront
            };
            info!(sent, ?reason, "typing into the game's chat stopped");
            return if pressed {
                Typed::Stopped { sent, reason }
            } else {
                Typed::Nothing(reason)
            };
        }
        sent += 1;
    }
    Typed::Sent(sent)
}

/// Virtual keys as the log names them (`0xa2`).
fn named(keys: &[u16]) -> Vec<String> {
    keys.iter().map(|key| format!("{key:#04x}")).collect()
}

/// Types `lines` into the game's chat, the team's or, with `all`, everyone's, if the game's window
/// is the foreground window now and the game runs with no more rights than winer; the modifiers
/// down are lifted ahead of every batch of keys ([`type_steps`]). Blocks for as long as the typing
/// takes (about a quarter of a second a message, and [`Pause::Message`] between two): call it off
/// the main thread and off the async runtime.
pub(crate) fn type_lines(lines: &[String], all: bool) -> Typed {
    imp::type_plan(plan(&messages(lines, all)), all)
}

/// Types the post-game sentences `lines` (赛后喊话) into the game's chat for everyone, in order,
/// each its own message (a long one in pieces), `gap` more between every two messages than the
/// [`Pause::Message`] they keep anyway ([`plan_lines`]); as [`type_lines`] types, under the same
/// checks, and blocking as long. Returns the activity feed's entry, the sentences counted
/// ([`post_game_notice`]).
pub(crate) fn type_post_game(lines: &[String], gap: Duration) -> NoticeKind {
    let plan = plan_lines(lines, gap);
    let total = u32::try_from(plan.len()).unwrap_or(u32::MAX);
    post_game_notice(imp::type_plan(plan, true), total)
}

/// Whether the game's window is the foreground window now (`game_keys` asks).
#[cfg(windows)]
pub(crate) fn game_in_front() -> bool {
    imp::game_in_front().is_some()
}

/// The game's window and its process, when that window is the foreground window: `details`
/// places its panel over it.
#[cfg(windows)]
pub(crate) fn game_window_in_front() -> Option<(windows_sys::Win32::Foundation::HWND, u32)> {
    imp::game_in_front()
}

#[cfg(windows)]
mod imp {
    #![allow(unsafe_code)]

    use std::{
        sync::{Mutex, MutexGuard, PoisonError},
        thread,
        time::Instant,
    };

    use tracing::info;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HWND},
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
                KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, SendInput, VK_LCONTROL,
                VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN,
            },
            WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
        },
    };

    use super::{CalloutSkip, KeyEvent, Keyboard, MODIFIER_KEYS, Pause, Step, Typed, is_game};
    use crate::elevation;

    // The plan's own constants are the system's.
    const _: () = assert!(
        super::VK_RETURN == VK_RETURN
            && super::KEYEVENTF_KEYUP == KEYEVENTF_KEYUP
            && super::KEYEVENTF_UNICODE == KEYEVENTF_UNICODE
            && super::KEYEVENTF_EXTENDEDKEY == KEYEVENTF_EXTENDEDKEY
    );
    const _: () = {
        let system = [
            VK_LSHIFT,
            VK_RSHIFT,
            VK_LCONTROL,
            VK_RCONTROL,
            VK_LMENU,
            VK_RMENU,
            VK_LWIN,
            VK_RWIN,
        ];
        let mut index = 0;
        while index < system.len() {
            assert!(MODIFIER_KEYS[index].0 == system[index]);
            index += 1;
        }
    };

    /// Carries out `plan` (one list of steps a message, or a post-game sentence) on the system's
    /// keyboard, `all` for everyone, if the game's window is in front and the game has no more
    /// rights than winer.
    pub(super) fn type_plan(plan: Vec<Vec<Step>>, all: bool) -> Typed {
        let Some((game, pid)) = game_in_front() else {
            return Typed::Nothing(CalloutSkip::NotInFront);
        };
        // A game started from WeGame has the client's elevation: every key would be dropped, with
        // no error to tell, and the notice would say the line went out.
        let (elevated, rights) = (elevation::is_elevated(), elevation::token_of(pid));
        if elevation::outranks(elevated, rights) {
            info!(
                elevated,
                game = ?rights,
                "the game runs with more rights than winer; nothing typed"
            );
            return Typed::Nothing(CalloutSkip::NeedsAdmin);
        }
        // After the last line's chat box has closed; then the modifiers are read as they are, and
        // lifted rather than waited for (`super::type_steps`).
        let wait = floor().wait(Instant::now());
        if !wait.is_zero() {
            thread::sleep(wait);
        }
        // Every message opens its chat box once.
        let messages = plan
            .iter()
            .flatten()
            .filter(|step| **step == Step::Pause(Pause::Open))
            .count();
        info!(
            messages,
            all,
            elevated,
            game = ?rights,
            "typing into the game's chat"
        );
        let typed = super::type_steps(plan, &mut System { game });
        floor().record(typed, Instant::now());
        typed
    }

    /// The system's keyboard, typing into the game's window `game`.
    struct System {
        game: HWND,
    }

    impl Keyboard for System {
        fn in_front(&mut self) -> bool {
            // SAFETY: no arguments; a null window is compared like any other.
            let front = unsafe { GetForegroundWindow() };
            front == self.game
        }

        fn modifiers_down(&mut self) -> Vec<u16> {
            modifiers_down()
        }

        fn send(&mut self, events: &[KeyEvent]) -> bool {
            send(events)
        }

        fn wait(&mut self, pause: Pause) {
            thread::sleep(pause.duration());
        }
    }

    /// When winer last typed into the game (`super::Floor`), across every press.
    static FLOOR: Mutex<super::Floor> = Mutex::new(super::Floor { last: None });

    fn floor() -> MutexGuard<'static, super::Floor> {
        FLOOR.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The game's window and its process, when that window is the foreground window.
    pub(super) fn game_in_front() -> Option<(HWND, u32)> {
        // SAFETY: plain Win32 calls on values checked as they come; the process handle opened
        // here is closed here, and `path` is as long as `size` says.
        unsafe {
            let window = GetForegroundWindow();
            if window.is_null() {
                return None;
            }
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
            if !named {
                return None;
            }
            let path = String::from_utf16_lossy(&path[..(size as usize).min(path.len())]);
            is_game(&path).then_some((window, pid))
        }
    }

    /// The modifiers' own keys down now, by the system's reading, for typing to lift.
    fn modifiers_down() -> Vec<u16> {
        MODIFIER_KEYS
            .iter()
            .map(|&(vk, ..)| vk)
            // SAFETY: any virtual key may be asked about; the top bit says it is down.
            .filter(|&vk| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0)
            .collect()
    }

    /// Sends `events` as one batch, so nothing gets between a key's down and up. Whether the system
    /// took every one of them.
    fn send(events: &[KeyEvent]) -> bool {
        let inputs: Vec<INPUT> = events
            .iter()
            .map(|event| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: event.vk,
                        wScan: event.scan,
                        dwFlags: event.flags,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            })
            .collect();
        // SAFETY: `inputs` holds `inputs.len()` INPUTs, each the size passed.
        let taken = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<INPUT>() as i32,
            )
        };
        taken as usize == inputs.len()
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{CalloutSkip, Step, Typed};

    pub(super) fn type_plan(_: Vec<Vec<Step>>, _all: bool) -> Typed {
        Typed::Nothing(CalloutSkip::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Types `messages` on `keyboard` as the callout and the Quick chat page's lines are typed.
    fn type_on(messages: &[String], keyboard: &mut impl Keyboard) -> Typed {
        type_steps(plan(messages), keyboard)
    }

    #[test]
    fn the_floor_counts_from_the_last_line_that_pressed_any_key() {
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let close = Pause::Message.duration();
        let mut floor = Floor::default();
        assert_eq!(floor.wait(at(0)), Duration::ZERO, "nothing typed yet");
        floor.record(Typed::Sent(1), at(0));
        assert_eq!(floor.wait(at(100)), close - Duration::from_millis(100));
        floor.record(
            Typed::Stopped {
                sent: 0,
                reason: CalloutSkip::NotInFront,
            },
            at(1_000),
        );
        assert_eq!(
            floor.wait(at(1_200)),
            close - Duration::from_millis(200),
            "stopped midway"
        );
        floor.record(Typed::Nothing(CalloutSkip::NotInFront), at(5_000));
        assert_eq!(
            floor.wait(at(5_000)),
            Duration::ZERO,
            "a line that pressed nothing leaves the last one's time"
        );
    }

    #[test]
    fn two_lines_typed_apart_keep_the_chat_boxs_close_between_them_whatever_sent_them() {
        // Two presses, two shortcuts, or the callout and a quick message: the next line's first
        // Enter waits until the last line's chat box has closed, as two messages of one line do.
        let close = Pause::Message.duration();
        assert_eq!(floor_wait(None), Duration::ZERO, "nothing typed yet");
        assert_eq!(
            floor_wait(Some(Duration::from_millis(100))),
            close - Duration::from_millis(100)
        );
        assert_eq!(floor_wait(Some(close)), Duration::ZERO);
        assert_eq!(floor_wait(Some(Duration::from_secs(3))), Duration::ZERO);
    }

    fn up(vk: u16, scan: u16, extended: bool) -> KeyEvent {
        KeyEvent {
            vk,
            scan,
            flags: KEYEVENTF_KEYUP | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 },
        }
    }

    const MASK: [KeyEvent; 2] = [
        KeyEvent {
            vk: 0xE8,
            scan: 0,
            flags: 0,
        },
        KeyEvent {
            vk: 0xE8,
            scan: 0,
            flags: KEYEVENTF_KEYUP,
        },
    ];

    #[test]
    fn typing_lifts_the_modifiers_held_and_masks_alt_and_windows() {
        assert_eq!(lifts(&[]), [], "nothing held, nothing lifted");
        assert_eq!(
            lifts(&[0xA2, 0xA0]),
            [up(0xA0, 0x2A, false), up(0xA2, 0x1D, false)],
            "Ctrl+Shift: each key up, Shift first, with no mask"
        );
        let mut alt = MASK.to_vec();
        alt.push(up(0xA4, 0x38, false));
        assert_eq!(
            lifts(&[0xA4]),
            alt,
            "Alt comes up after another key, so it is no lone Alt that opens a window's menu"
        );
        let mut win = MASK.to_vec();
        win.extend([up(0xA3, 0x1D, true), up(0x5C, 0x5C, true)]);
        assert_eq!(
            lifts(&[0x5C, 0xA3]),
            win,
            "the right-hand keys are extended keys; Windows masked so Start does not open"
        );
        assert_eq!(
            lifts(&[0x41, 0x20, 0x09, 0x85, 0x10]),
            [],
            "only the modifiers' own keys: A, Space, Tab, F22 and the either-side Shift stay"
        );
    }

    /// A keyboard that keeps what typing does to it, in order.
    #[derive(Default)]
    struct Recorded {
        /// What each read of the modifiers finds, one read after another; none once they run out.
        down: std::collections::VecDeque<Vec<u16>>,
        /// Whether the game's window is in front at each check, in turn; it is once they run out.
        front: std::collections::VecDeque<bool>,
        /// The system refuses every batch once this many have gone.
        refuses_after: Option<usize>,
        /// The batches sent and the pauses waited.
        steps: Vec<Step>,
    }

    impl Keyboard for Recorded {
        fn in_front(&mut self) -> bool {
            self.front.pop_front().unwrap_or(true)
        }

        fn modifiers_down(&mut self) -> Vec<u16> {
            self.down.pop_front().unwrap_or_default()
        }

        fn send(&mut self, events: &[KeyEvent]) -> bool {
            let sent = self
                .steps
                .iter()
                .filter(|step| matches!(step, Step::Keys(_)))
                .count();
            if self.refuses_after.is_some_and(|after| sent >= after) {
                return false;
            }
            self.steps.push(Step::Keys(events.to_vec()));
            true
        }

        fn wait(&mut self, pause: Pause) {
            self.steps.push(Step::Pause(pause));
        }
    }

    #[test]
    fn a_press_with_its_modifier_still_held_lifts_it_and_types_at_once() {
        // The owner's Ctrl+1 (2026-12-05): Ctrl held between presses, and every such press waited
        // 1.5 s for it and typed nothing. Whatever starts the typing now, a quick message, a random
        // line or the callout, left Ctrl comes up in the batch of the first Enter, with no wait;
        // the system reads it up from then on, though the user still holds it.
        let mut keyboard = Recorded {
            down: [vec![0xA2]].into(),
            ..Recorded::default()
        };
        assert_eq!(
            type_on(&["/all 集合".to_owned()], &mut keyboard),
            Typed::Sent(1)
        );
        let mut first = vec![up(0xA2, 0x1D, false)];
        first.extend(key_events(Stroke::Enter));
        assert_eq!(
            keyboard.steps[0],
            Step::Keys(first),
            "the first step, no wait before it"
        );
        assert_eq!(keyboard.steps[1], Step::Pause(Pause::Open));
        assert!(
            keyboard.steps[2..]
                .iter()
                .filter_map(|step| match step {
                    Step::Keys(keys) => Some(keys),
                    Step::Pause(_) => None,
                })
                .flatten()
                .all(|event| event.flags & KEYEVENTF_KEYUP != 0 || event.vk != 0xA2),
            "never pressed again"
        );
    }

    #[test]
    fn a_modifier_pressed_while_a_line_is_typed_comes_up_before_the_next_batch() {
        // A line in two messages, nothing held as it starts. Shift goes down in the pause between
        // the two (the user's, or the shortcut's own pressed again), and Alt before the last Enter:
        // each comes up ahead of the next batch, so no Enter is a Shift+Enter, which opens the chat
        // to everyone, nor an Alt+Enter. A modifier the system reads as up is not lifted again.
        let mut keyboard = Recorded {
            down: [vec![], vec![], vec![], vec![0xA0], vec![], vec![0xA4]].into(),
            ..Recorded::default()
        };
        let typed = type_on(&["ab".to_owned(), "c".to_owned()], &mut keyboard);
        assert_eq!(typed, Typed::Sent(2));
        let enter = key_events(Stroke::Enter);
        let mut shifted = vec![up(0xA0, 0x2A, false)];
        shifted.extend(enter.iter().copied());
        let mut alt = MASK.to_vec();
        alt.push(up(0xA4, 0x38, false));
        alt.extend(enter.iter().copied());
        let mut ab = key_events(Stroke::Char('a'));
        ab.extend(key_events(Stroke::Char('b')));
        assert_eq!(
            keyboard.steps,
            [
                Step::Keys(enter.clone()),
                Step::Pause(Pause::Open),
                Step::Keys(ab),
                Step::Pause(Pause::Send),
                Step::Keys(enter.clone()),
                Step::Pause(Pause::Message),
                Step::Keys(shifted),
                Step::Pause(Pause::Open),
                Step::Keys(key_events(Stroke::Char('c'))),
                Step::Pause(Pause::Send),
                Step::Keys(alt),
            ],
            "Shift up before the second message's Enter, Alt masked and up before the one that sends it"
        );
    }

    #[test]
    fn typing_lifts_the_modifiers_held_in_the_batch_of_the_first_enter() {
        let lines = ["ab".to_owned(), "c".to_owned()];
        let enter = key_events(Stroke::Enter);
        let mut keyboard = Recorded {
            down: [vec![0xA4, 0xA2]].into(),
            ..Recorded::default()
        };
        assert_eq!(type_on(&lines, &mut keyboard), Typed::Sent(2));
        let mut first = MASK.to_vec();
        first.extend([up(0xA2, 0x1D, false), up(0xA4, 0x38, false)]);
        first.extend(enter.iter().copied());
        let mut planned = plan(&lines).concat();
        planned[0] = Step::Keys(first);
        assert_eq!(
            keyboard.steps, planned,
            "Ctrl and Alt come up in the batch of the first Enter, and the rest goes as planned"
        );
        let mut keyboard = Recorded::default();
        assert_eq!(type_on(&lines[..1], &mut keyboard), Typed::Sent(1));
        assert_eq!(
            keyboard.steps[0],
            Step::Keys(enter),
            "nothing held: nothing to lift"
        );
    }

    #[test]
    fn typing_stops_at_the_first_batch_the_game_is_not_in_front_for_or_the_system_refuses() {
        let lines = ["ab".to_owned(), "c".to_owned()];
        // In front for the first message's three batches, not for the next one.
        let mut keyboard = Recorded {
            front: [true, true, true, false].into(),
            ..Recorded::default()
        };
        assert_eq!(
            type_on(&lines, &mut keyboard),
            Typed::Stopped {
                sent: 1,
                reason: CalloutSkip::NotInFront
            }
        );
        let mut first = plan(&lines)[0].clone();
        first.push(Step::Pause(Pause::Message));
        assert_eq!(
            keyboard.steps, first,
            "nothing typed after the first message"
        );
        let mut keyboard = Recorded {
            front: [false].into(),
            down: [vec![0xA2]].into(),
            ..Recorded::default()
        };
        assert_eq!(
            type_on(&lines, &mut keyboard),
            Typed::Nothing(CalloutSkip::NotInFront)
        );
        assert!(keyboard.steps.is_empty(), "not even the key-up");
        let mut keyboard = Recorded {
            refuses_after: Some(1),
            ..Recorded::default()
        };
        assert_eq!(
            type_on(&lines, &mut keyboard),
            Typed::Stopped {
                sent: 0,
                reason: CalloutSkip::Blocked
            },
            "refused after the first Enter"
        );
        let mut keyboard = Recorded {
            refuses_after: Some(0),
            ..Recorded::default()
        };
        assert_eq!(
            type_on(&lines, &mut keyboard),
            Typed::Nothing(CalloutSkip::Blocked)
        );
    }

    #[test]
    fn the_plan_types_each_text_at_once_and_keeps_the_pauses() {
        let enter = key_events(Stroke::Enter);
        let plan = plan(&["ab".to_owned(), "c".to_owned()]);
        assert_eq!(plan.len(), 2, "a list of steps a message");
        let mut text = key_events(Stroke::Char('a'));
        text.extend(key_events(Stroke::Char('b')));
        assert_eq!(
            plan[0],
            [
                Step::Keys(enter.clone()),
                Step::Pause(Pause::Open),
                Step::Keys(text),
                Step::Pause(Pause::Send),
                Step::Keys(enter.clone()),
            ],
            "the text goes in as one batch"
        );
        assert_eq!(
            plan[1],
            [
                Step::Pause(Pause::Message),
                Step::Keys(enter.clone()),
                Step::Pause(Pause::Open),
                Step::Keys(key_events(Stroke::Char('c'))),
                Step::Pause(Pause::Send),
                Step::Keys(enter),
            ],
            "the next message's Enter waits for the box to close"
        );
        // The pauses of the typing measured in a WeGame game (2026-11-03); none is measured shorter.
        assert_eq!(
            [Pause::Open, Pause::Send, Pause::Message].map(Pause::duration),
            [150, 80, 600].map(Duration::from_millis)
        );
        assert!(super::plan(&[]).is_empty(), "nothing to type");
    }

    #[test]
    fn a_message_is_enter_a_pause_its_characters_with_none_between_a_pause_and_enter() {
        use Pause::{Open, Send};
        assert_eq!(
            strokes("小心 a"),
            [
                Stroke::Enter,
                Stroke::Pause(Open),
                Stroke::Char('小'),
                Stroke::Char('心'),
                Stroke::Char(' '),
                Stroke::Char('a'),
                Stroke::Pause(Send),
                Stroke::Enter,
            ]
        );
    }

    #[test]
    fn enter_is_a_key_with_its_scan_code_and_a_character_is_typed_as_itself() {
        assert_eq!(
            key_events(Stroke::Enter),
            [
                KeyEvent {
                    vk: 0x0D,
                    scan: 0x1C,
                    flags: 0
                },
                KeyEvent {
                    vk: 0x0D,
                    scan: 0x1C,
                    flags: KEYEVENTF_KEYUP
                },
            ]
        );
        assert_eq!(
            key_events(Stroke::Char('战')),
            [
                KeyEvent {
                    vk: 0,
                    scan: 0x6218,
                    flags: KEYEVENTF_UNICODE
                },
                KeyEvent {
                    vk: 0,
                    scan: 0x6218,
                    flags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
                },
            ],
            "no key of the layout, so neither the input method nor Shift changes it"
        );
        let astral: Vec<u16> = key_events(Stroke::Char('😀'))
            .iter()
            .map(|event| event.scan)
            .collect();
        assert_eq!(
            astral,
            [0xD83D, 0xD83D, 0xDE00, 0xDE00],
            "a surrogate pair, each unit down and up"
        );
        assert!(key_events(Stroke::Pause(Pause::Send)).is_empty());
    }

    #[test]
    fn a_long_line_is_cut_at_a_break_into_messages_within_the_limit() {
        assert_eq!(
            chunks("小心 亚索", 80),
            ["小心 亚索"],
            "a short line stays whole"
        );
        assert_eq!(
            chunks("小心 亚索 某某：峡谷通天代，近20场胜率65%", 12),
            ["小心 亚索 某某：", "峡谷通天代，", "近20场胜率65%"],
            "cut after the marks that close a phrase"
        );
        assert_eq!(
            chunks("Watch Yasuo (Someone): Rift Demigod", 16),
            ["Watch Yasuo", "(Someone): Rift", "Demigod"],
            "at a space, the space dropped"
        );
        assert_eq!(
            chunks("一二三四五六七八九十", 4),
            ["一二三四", "五六七八", "九十"],
            "no break at all: cut at the limit"
        );
        assert_eq!(
            chunks("a，bcdefgh", 6),
            ["a，bcde", "fgh"],
            "a break too early would leave a piece mostly empty"
        );
        assert_eq!(
            chunks("ab😀", 3),
            ["ab", "😀"],
            "never inside a surrogate pair"
        );
        assert_eq!(
            chunks("😀", 1),
            ["😀"],
            "a character wider than the limit still goes"
        );
        assert!(chunks("   ", 10).is_empty());
        for piece in chunks(&"峡谷通天代，近20场胜率65%".repeat(12), MESSAGE_LIMIT) {
            assert!(piece.encode_utf16().count() <= MESSAGE_LIMIT, "{piece}");
        }
    }

    #[test]
    fn the_messages_drop_blank_lines_and_control_characters() {
        let lines = [
            "【敌方·红色方】winer 战绩鉴定".to_owned(),
            "  ".to_owned(),
            "对面\r 盖伦\n".to_owned(),
        ];
        assert_eq!(
            messages(&lines, false),
            ["【敌方·红色方】winer 战绩鉴定", "对面 盖伦"],
            "a typed carriage return would be an Enter of its own"
        );
        let long = format!("小心：{}", "近20场胜率65%，".repeat(10));
        assert!(
            messages(&[long], false).len() > 1,
            "longer than a message: more than one"
        );
    }

    #[test]
    fn only_messages_that_reached_the_chat_count_as_sent() {
        assert_eq!(sent(Typed::Sent(2)), 2);
        assert_eq!(
            sent(Typed::Stopped {
                sent: 1,
                reason: CalloutSkip::NotInFront
            }),
            1
        );
        assert_eq!(sent(Typed::Nothing(CalloutSkip::NeedsAdmin)), 0);
    }

    #[test]
    fn every_message_to_everyone_starts_with_all_and_still_fits_one_message() {
        assert_eq!(messages(&["你好".to_owned()], true), ["/all 你好"]);
        assert_eq!(
            messages(&["你好".to_owned()], false),
            ["你好"],
            "the team's chat takes the line as it is"
        );
        assert!(
            messages(&["  \r\n".to_owned()], true).is_empty(),
            "a blank line sends no lone prefix"
        );
        let full = vec!["a".repeat(MESSAGE_LIMIT)];
        assert_eq!(messages(&full, false), full, "one message to the team");
        assert_eq!(
            messages(&full, true).len(),
            2,
            "to everyone, the prefix leaves the line no room in one"
        );
        let long = vec![format!("小心：{}", "近20场胜率65%，".repeat(10))];
        let to_all = messages(&long, true);
        assert!(to_all.len() > 1, "longer than a message: more than one");
        for message in &to_all {
            assert!(message.starts_with(ALL_CHAT), "{message}");
            assert!(message.encode_utf16().count() <= MESSAGE_LIMIT, "{message}");
        }
        let pieces: Vec<&str> = to_all
            .iter()
            .filter_map(|message| message.strip_prefix(ALL_CHAT))
            .collect();
        assert_eq!(
            pieces,
            chunks(&long[0], MESSAGE_LIMIT - ALL_CHAT.encode_utf16().count()),
            "the line cut as for the team, five units shorter"
        );
        assert_eq!(
            messages(&long, false),
            chunks(&long[0], MESSAGE_LIMIT),
            "the team's pieces as before"
        );
    }

    #[test]
    fn only_the_games_executable_counts_as_the_game() {
        assert!(is_game(
            r"D:\software\lol\英雄联盟(26)\Game\League of Legends.exe"
        ));
        assert!(is_game(
            "C:/Riot Games/League of Legends/Game/league of legends.EXE"
        ));
        assert!(!is_game(
            r"D:\software\lol\英雄联盟(26)\LeagueClient\LeagueClientUx.exe"
        ));
        assert!(!is_game(r"C:\Windows\explorer.exe"));
        assert!(!is_game(""));
    }

    #[test]
    fn what_came_of_typing_is_put_in_the_activity_feed() {
        assert_eq!(notice(Typed::Sent(3)), NoticeKind::TypedInGame { lines: 3 });
        assert_eq!(
            notice(Typed::Nothing(CalloutSkip::NotInFront)),
            NoticeKind::CalloutSkipped {
                reason: CalloutSkip::NotInFront
            }
        );
        assert_eq!(
            notice(Typed::Stopped {
                sent: 1,
                reason: CalloutSkip::NotInFront
            }),
            NoticeKind::TypingStopped {
                lines: 1,
                reason: CalloutSkip::NotInFront
            }
        );
    }

    #[test]
    fn what_came_of_typing_a_comeback_is_put_in_the_activity_feed_with_its_chat() {
        assert_eq!(
            comeback_notice(Typed::Sent(2), true, None),
            NoticeKind::ComebackSent {
                place: ComebackPlace::All,
                messages: 2,
                message: None
            },
            "a long line, whole in two messages"
        );
        assert_eq!(
            comeback_notice(Typed::Sent(1), false, Some(3)),
            NoticeKind::ComebackSent {
                place: ComebackPlace::Team,
                messages: 1,
                message: Some(3)
            },
            "quick message 3"
        );
        assert_eq!(
            comeback_notice(
                Typed::Stopped {
                    sent: 1,
                    reason: CalloutSkip::NotInFront
                },
                true,
                Some(1)
            ),
            NoticeKind::ComebackStopped {
                place: ComebackPlace::All,
                sent: 1,
                reason: CalloutSkip::NotInFront,
                message: Some(1)
            },
            "a line of two messages, cut after the first"
        );
        // Every reason typing gives for pressing nothing.
        for reason in [
            CalloutSkip::NotInFront,
            CalloutSkip::NeedsAdmin,
            CalloutSkip::Blocked,
            CalloutSkip::Unsupported,
        ] {
            for (all, place) in [(false, ComebackPlace::Team), (true, ComebackPlace::All)] {
                assert_eq!(
                    comeback_notice(Typed::Nothing(reason), all, None),
                    NoticeKind::ComebackSkipped {
                        place,
                        reason,
                        message: None,
                        spacing_ms: None
                    }
                );
            }
        }
    }

    /// The messages `steps` typed, in order: each one's text goes in as one batch of characters.
    fn typed_texts(steps: &[Step]) -> Vec<String> {
        steps
            .iter()
            .filter_map(|step| match step {
                Step::Keys(keys) if keys.iter().all(|key| key.flags & KEYEVENTF_UNICODE != 0) => {
                    let units: Vec<u16> = keys
                        .iter()
                        .filter(|key| key.flags & KEYEVENTF_KEYUP == 0)
                        .map(|key| key.scan)
                        .collect();
                    Some(String::from_utf16(&units).unwrap())
                }
                _ => None,
            })
            .collect()
    }

    /// The waits `steps` keep, in order.
    fn pauses(steps: &[Step]) -> Vec<Pause> {
        steps
            .iter()
            .filter_map(|step| match step {
                Step::Pause(pause) => Some(*pause),
                Step::Keys(_) => None,
            })
            .collect()
    }

    fn post_game_lines() -> Vec<String> {
        ["gg", "大家辛苦了", "下把继续"].map(str::to_owned).to_vec()
    }

    #[test]
    fn the_post_game_sentences_go_to_everyone_in_order_the_gap_on_top_of_the_chat_boxs_close() {
        // 赛后喊话 (2026-12-16): each sentence its own message in the game's chat for everyone,
        // in the order written; between two the chat box closes first (0.6 s), then the rule's
        // 每句间隔 adds its own wait.
        let gap = Duration::from_millis(300);
        let mut keyboard = Recorded::default();
        assert_eq!(
            type_steps(plan_lines(&post_game_lines(), gap), &mut keyboard),
            Typed::Sent(3)
        );
        assert_eq!(
            typed_texts(&keyboard.steps),
            ["/all gg", "/all 大家辛苦了", "/all 下把继续"]
        );
        use Pause::{Gap, Message, Open, Send};
        assert_eq!(
            pauses(&keyboard.steps),
            [
                Open,
                Send,
                Message,
                Gap(gap),
                Open,
                Send,
                Message,
                Gap(gap),
                Open,
                Send
            ],
            "the first sentence waits for nothing, each after it for the close and the gap"
        );
        assert_eq!(
            Message.duration() + Gap(gap).duration(),
            Duration::from_millis(900),
            "from the Enter that sends a sentence to the one that opens the next"
        );
        let enter = Step::Keys(key_events(Stroke::Enter));
        assert_eq!(
            keyboard.steps.iter().filter(|step| **step == enter).count(),
            6,
            "an Enter to open and one to send, each sentence"
        );
    }

    #[test]
    fn a_long_post_game_sentence_goes_in_pieces_the_gap_between_every_two_and_counts_once() {
        // A sentence of 200 characters is more than one message: its pieces are messages the
        // game's chat may drop as readily as two sentences, so the rule's 每句间隔 keeps every two
        // messages apart, a sentence's pieces among them.
        let long = "近20场胜率65%，".repeat(10);
        let lines = [long.clone(), "  ".to_owned(), "gg".to_owned()];
        let gap = Duration::from_millis(100);
        let plan = plan_lines(&lines, gap);
        assert_eq!(plan.len(), 2, "a sentence each, the blank one dropped");
        let mut keyboard = Recorded::default();
        assert_eq!(type_steps(plan, &mut keyboard), Typed::Sent(2));
        let texts = typed_texts(&keyboard.steps);
        let pieces = messages(&[long], true);
        assert!(pieces.len() > 1, "longer than one message");
        assert_eq!(texts[..pieces.len()], pieces[..]);
        assert_eq!(texts.last().map(String::as_str), Some("/all gg"));
        for text in &texts {
            assert!(text.starts_with(ALL_CHAT), "{text}");
            assert!(text.encode_utf16().count() <= MESSAGE_LIMIT, "{text}");
        }
        use Pause::{Gap, Message, Open, Send};
        let between = [Message, Gap(gap)];
        let expected: Vec<Pause> = (0..texts.len())
            .flat_map(|index| {
                let wait: &[Pause] = if index > 0 { &between } else { &[] };
                wait.iter().copied().chain([Open, Send])
            })
            .collect();
        assert_eq!(
            pauses(&keyboard.steps),
            expected,
            "every message after the first waits for the close and then the gap"
        );
        assert!(
            plan_lines(&["  ".to_owned()], gap).is_empty(),
            "nothing to type"
        );
    }

    #[test]
    fn the_post_game_sentences_stop_at_the_first_batch_something_else_is_in_front_for() {
        // In front for the first sentence's three batches, not for the second's first: winer
        // never brings the game back, and types nothing more.
        let mut keyboard = Recorded {
            front: [true, true, true, false].into(),
            ..Recorded::default()
        };
        let typed = type_steps(
            plan_lines(&post_game_lines(), Duration::from_millis(100)),
            &mut keyboard,
        );
        assert_eq!(
            typed,
            Typed::Stopped {
                sent: 1,
                reason: CalloutSkip::NotInFront
            }
        );
        assert_eq!(typed_texts(&keyboard.steps), ["/all gg"]);
        assert_eq!(
            post_game_notice(typed, 3),
            NoticeKind::PostGameStopped {
                sent: 1,
                total: 3,
                reason: CalloutSkip::NotInFront
            }
        );
    }

    #[test]
    fn what_came_of_typing_the_post_game_sentences_is_put_in_the_activity_feed() {
        assert_eq!(
            post_game_notice(Typed::Sent(3), 3),
            NoticeKind::PostGameSent { lines: 3 }
        );
        // A game started from WeGame runs elevated: typed by a winer without the rights, every key
        // would be dropped, so nothing is typed and the feed says why.
        for reason in [
            CalloutSkip::NeedsAdmin,
            CalloutSkip::NotInFront,
            CalloutSkip::Blocked,
            CalloutSkip::Unsupported,
        ] {
            assert_eq!(
                post_game_notice(Typed::Nothing(reason), 3),
                NoticeKind::PostGameSkipped { reason }
            );
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn nothing_is_typed_off_windows() {
        for all in [false, true] {
            assert_eq!(
                type_lines(&["小心".to_owned()], all),
                Typed::Nothing(CalloutSkip::Unsupported)
            );
        }
        assert_eq!(
            type_post_game(&["gg".to_owned()], Duration::from_millis(100)),
            NoticeKind::PostGameSkipped {
                reason: CalloutSkip::Unsupported
            }
        );
    }
}
