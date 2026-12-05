//! Typing the callout and the Comebacks page's lines into the game's own chat, which has no API to
//! post to: synthesized key presses into the game's window (Windows `SendInput`). Enter opens the
//! team chat, the text goes in as Unicode characters (whatever the keyboard layout or input
//! method), Enter sends it, one message at a time; a message to everyone starts with `/all `. It
//! is opt-in (`automation.callout.inGame`, `comeback.inGame`) and only ever types into the game's
//! window while that already is the foreground window: winer never brings it there, and stops at
//! the first key press it finds anything else in front. Nor does it type into a game that runs
//! with more rights than winer: the system would drop every key, and say nothing.
//!
//! What is typed, and when, is planned here without touching the system and tested on every
//! platform; `imp` carries the plan out on Windows and does nothing elsewhere.

// The plan is carried out on Windows only; elsewhere it is still compiled for its tests.
#![cfg_attr(not(windows), allow(dead_code))]

use std::time::{Duration, Instant};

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

/// Whether typing waits for virtual key `key` to come up before it starts: the modifiers alone.
/// Shift with the first Enter opens the chat to everyone; Ctrl, Alt and Windows make shortcuts of
/// letters and of Enter (Alt+Enter leaves full screen). Any other key down was pressed before the
/// shortcut, and only the last key pressed repeats, the shortcut's own, whose repeats the hook
/// takes from the game (`game_keys`): Space held for the camera, Tab for the scoreboard, or F22,
/// which some software kept down on the owner's PC (2026-12-05), stops no line.
fn changes_typing(key: i32) -> bool {
    matches!(key, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

/// How typing deals with the modifiers (`changes_typing`) still down as it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeldKeys {
    /// A press: they are the shortcut's, about to come up. Typing waits for them, and types nothing
    /// if one is still down after the wait (`KeysHeld`).
    Wait,
    /// Holding to repeat (`hold`): the shortcut stays held while its lines go out, so its modifiers
    /// stay down. Typing lifts them instead ([`lifts`]) and never presses them again: the user
    /// still holds them, and the system reads them up until the user lets go.
    Lift,
}

/// The modifiers' own keys, either side of each, as holding to repeat lifts them: the virtual key,
/// the scan code it goes with (the right-hand Ctrl and Alt and both Windows keys are extended keys),
/// and whether it is extended. `GetAsyncKeyState` tells the sides apart by these virtual keys.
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
/// shortcuts, a hold and a press, the callout), as two messages of one press do. A quick enough
/// spacing (`comeback.holdRepeat`) would otherwise let the next Enter land in a chat box still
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

/// The key events that lift `down`, the modifiers' own keys down as typing starts in hold to repeat
/// (any other virtual key is not one, and stays as it is): each one's key-up, in
/// [`MODIFIER_KEYS`]' order, after a press of [`MASK_KEY`] when Alt or Windows is among them. Shift
/// still down with the first Enter would open the chat to everyone, and Ctrl, Alt or Windows would
/// make a shortcut of it (Alt+Enter leaves full screen).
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

/// The deliberate waits between strokes. Synthesized key presses arrive faster than any hand
/// types, and the game takes its input frame by frame: these give it the frames it needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pause {
    /// After the Enter that opens the chat: the box opens on a later frame, and a character that
    /// arrived before it would reach the game as a key press (Q, W, E and R cast spells).
    Open,
    /// Between two characters, so a frame that takes several drops none.
    Char,
    /// Before the Enter that sends: the last characters are in the box by then.
    Send,
    /// Between two messages: the chat box has closed again before the next Enter opens it. An
    /// Enter while it was still open would close it, and the text after it would reach the game
    /// as key presses.
    Message,
}

impl Pause {
    pub(crate) fn duration(self) -> Duration {
        Duration::from_millis(match self {
            Self::Open => 150,
            Self::Char => 8,
            Self::Send => 80,
            Self::Message => 600,
        })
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

/// Every stroke that types `message` into the team chat and sends it.
pub(crate) fn strokes(message: &str) -> Vec<Stroke> {
    let mut strokes = vec![Stroke::Enter, Stroke::Pause(Pause::Open)];
    for (index, character) in message.chars().enumerate() {
        if index > 0 {
            strokes.push(Stroke::Pause(Pause::Char));
        }
        strokes.push(Stroke::Char(character));
    }
    strokes.extend([Stroke::Pause(Pause::Send), Stroke::Enter]);
    strokes
}

/// One step of typing: key events the system takes as one batch (`SendInput`), or a wait.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Keys(Vec<KeyEvent>),
    Pause(Pause),
}

/// What typing `messages` does, message by message: each one's strokes as steps, every message
/// after the first opening with [`Pause::Message`], so the chat box has closed before its Enter.
/// `lift` (hold to repeat's [`lifts`]) goes in the first batch, ahead of the first Enter.
pub(crate) fn plan(messages: &[String], lift: &[KeyEvent]) -> Vec<Vec<Step>> {
    let mut lift = lift.to_vec();
    messages
        .iter()
        .enumerate()
        .map(|(index, message)| {
            let opening = (index > 0).then_some(Step::Pause(Pause::Message));
            let strokes = strokes(message).into_iter().map(|stroke| match stroke {
                Stroke::Pause(pause) => Step::Pause(pause),
                stroke => {
                    let mut keys = std::mem::take(&mut lift);
                    keys.extend(key_events(stroke));
                    Step::Keys(keys)
                }
            });
            opening.into_iter().chain(strokes).collect()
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

/// Types `lines` into the game's chat, the team's or, with `all`, everyone's, if the game's window
/// is the foreground window now and the game runs with no more rights than winer; the modifiers
/// still down are waited for or lifted, as `keys` says. Blocks for as long as the typing takes
/// (about half a second a message): call it off the main thread and off the async runtime.
pub(crate) fn type_lines(lines: &[String], all: bool, keys: HeldKeys) -> Typed {
    imp::type_messages(&messages(lines, all), all, keys)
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
        time::{Duration, Instant},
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

    use super::{CalloutSkip, HeldKeys, KeyEvent, MODIFIER_KEYS, Step, Typed, is_game};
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

    /// The shortcut fires while its keys are still down: typing waits this long at most for them to
    /// come up, checking this often.
    const RELEASE_WAIT: Duration = Duration::from_millis(1500);
    const RELEASE_POLL: Duration = Duration::from_millis(15);

    pub(super) fn type_messages(messages: &[String], all: bool, keys: HeldKeys) -> Typed {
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
        // After the last line's chat box has closed; then the modifiers are read as they are.
        let wait = floor().wait(Instant::now());
        if !wait.is_zero() {
            thread::sleep(wait);
        }
        let lift = match keys {
            HeldKeys::Wait => {
                let held = held_keys();
                if !held.is_empty() {
                    let keys: Vec<String> = held.iter().map(|key| format!("{key:#04x}")).collect();
                    info!(?keys, "a key was still down after the wait; nothing typed");
                    return Typed::Nothing(CalloutSkip::KeysHeld);
                }
                Vec::new()
            }
            HeldKeys::Lift => super::lifts(&modifiers_down()),
        };
        info!(
            messages = messages.len(),
            all,
            elevated,
            game = ?rights,
            lifted = lift.len(),
            "typing into the game's chat"
        );
        let (mut sent, mut pressed) = (0, false);
        for steps in super::plan(messages, &lift) {
            for step in steps {
                let keys = match step {
                    Step::Pause(pause) => {
                        thread::sleep(pause.duration());
                        continue;
                    }
                    Step::Keys(keys) => keys,
                };
                // Checked before every batch: once anything else is in front, nothing more is
                // typed, the modifiers to lift among it.
                // SAFETY: no arguments; a null window is compared like any other.
                let reason = if unsafe { GetForegroundWindow() } != game {
                    CalloutSkip::NotInFront
                } else if send(&keys) {
                    pressed = true;
                    continue;
                } else {
                    CalloutSkip::Blocked
                };
                info!(sent, ?reason, "typing into the game's chat stopped");
                let typed = if pressed {
                    Typed::Stopped { sent, reason }
                } else {
                    Typed::Nothing(reason)
                };
                floor().record(typed, Instant::now());
                return typed;
            }
            sent += 1;
        }
        let typed = Typed::Sent(sent);
        floor().record(typed, Instant::now());
        typed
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

    /// The modifiers (`changes_typing`) still down after waiting [`RELEASE_WAIT`] at most for every
    /// one to come up, by virtual key; none once they have. Shift still held with the first Enter
    /// would open the chat to everyone, not the team.
    fn held_keys() -> Vec<i32> {
        let deadline = Instant::now() + RELEASE_WAIT;
        loop {
            // The modifiers, all from Backspace up; below it are the mouse buttons.
            // SAFETY: any virtual key may be asked about; the top bit says it is down.
            let held: Vec<i32> = (0x08..=0xFE)
                .filter(|&key| super::changes_typing(key))
                .filter(|&key| unsafe { GetAsyncKeyState(key) } < 0)
                .collect();
            if held.is_empty() || Instant::now() >= deadline {
                return held;
            }
            thread::sleep(RELEASE_POLL);
        }
    }

    /// The modifiers' own keys down now, by the system's reading, for hold to repeat to lift.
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
    use super::{CalloutSkip, HeldKeys, Typed};

    pub(super) fn type_messages(_: &[String], _all: bool, _: HeldKeys) -> Typed {
        Typed::Nothing(CalloutSkip::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        // Two presses, two shortcuts, or a hold and a press: the next line's first Enter waits
        // until the last line's chat box has closed, as two messages of one press do.
        let close = Pause::Message.duration();
        assert_eq!(floor_wait(None), Duration::ZERO, "nothing typed yet");
        assert_eq!(
            floor_wait(Some(Duration::from_millis(100))),
            close - Duration::from_millis(100)
        );
        assert_eq!(floor_wait(Some(close)), Duration::ZERO);
        assert_eq!(floor_wait(Some(Duration::from_secs(3))), Duration::ZERO);
    }

    #[test]
    fn typing_waits_for_the_modifiers_alone() {
        // Shift with the first Enter opens the chat to everyone; Ctrl, Alt and Windows make
        // shortcuts of letters and of Enter (Alt+Enter leaves full screen). A key held down from
        // before the shortcut does not repeat: only the last key pressed does, the shortcut's own,
        // whose repeats the hook takes from the game. So Space held for the camera, Tab for the
        // scoreboard, or F22 that some software held down on the owner's PC (2026-12-05) does
        // not stop a line.
        let waited: Vec<i32> = (0..=0xFF).filter(|&key| changes_typing(key)).collect();
        assert_eq!(
            waited,
            [
                0x10, 0x11, 0x12, 0x5B, 0x5C, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5
            ]
        );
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
    fn holding_to_repeat_lifts_the_modifiers_held_and_masks_alt_and_windows() {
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
        assert_eq!(lifts(&[0x41, 0x10]), [], "only the modifiers' own keys");
        for vk in MODIFIER_KEYS.map(|(vk, ..)| vk) {
            assert!(
                changes_typing(i32::from(vk)),
                "{vk:#04x}: a key typing waits for when it does not lift it"
            );
        }
    }

    #[test]
    fn the_plan_types_each_message_in_batches_and_lets_the_chat_box_close_between_them() {
        let enter = key_events(Stroke::Enter);
        let lift = lifts(&[0xA4]);
        let plan = plan(&["ab".to_owned(), "c".to_owned()], &lift);
        assert_eq!(plan.len(), 2, "a list of steps a message");
        let mut first = lift.clone();
        first.extend(enter.iter().copied());
        assert_eq!(
            plan[0],
            [
                Step::Keys(first),
                Step::Pause(Pause::Open),
                Step::Keys(key_events(Stroke::Char('a'))),
                Step::Pause(Pause::Char),
                Step::Keys(key_events(Stroke::Char('b'))),
                Step::Pause(Pause::Send),
                Step::Keys(enter.clone()),
            ],
            "the modifiers come up in the batch of the first Enter, and never go down again"
        );
        assert_eq!(
            plan[1],
            [
                Step::Pause(Pause::Message),
                Step::Keys(enter.clone()),
                Step::Pause(Pause::Open),
                Step::Keys(key_events(Stroke::Char('c'))),
                Step::Pause(Pause::Send),
                Step::Keys(enter.clone()),
            ],
            "the next message's Enter waits for the box to close"
        );
        assert_eq!(Pause::Message.duration(), Duration::from_millis(600));
        assert_eq!(
            super::plan(&["ab".to_owned()], &[])[0][0],
            Step::Keys(enter),
            "a press waits for the modifiers instead: nothing to lift"
        );
        assert!(super::plan(&[], &lift).is_empty(), "nothing to type");
    }

    #[test]
    fn a_message_is_enter_the_characters_a_pause_apart_and_enter() {
        use Pause::{Char, Open, Send};
        assert_eq!(
            strokes("小心 a"),
            [
                Stroke::Enter,
                Stroke::Pause(Open),
                Stroke::Char('小'),
                Stroke::Pause(Char),
                Stroke::Char('心'),
                Stroke::Pause(Char),
                Stroke::Char(' '),
                Stroke::Pause(Char),
                Stroke::Char('a'),
                Stroke::Pause(Send),
                Stroke::Enter,
            ]
        );
        assert!(
            Pause::Open.duration() > Pause::Char.duration()
                && Pause::Message.duration() > Pause::Open.duration(),
            "the chat box needs longer to open and close than a character to arrive"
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
            CalloutSkip::KeysHeld,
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

    #[cfg(not(windows))]
    #[test]
    fn nothing_is_typed_off_windows() {
        for all in [false, true] {
            for keys in [HeldKeys::Wait, HeldKeys::Lift] {
                assert_eq!(
                    type_lines(&["小心".to_owned()], all, keys),
                    Typed::Nothing(CalloutSkip::Unsupported)
                );
            }
        }
    }
}
