//! winer's shortcuts while the game has the screen. The system's shortcuts (`RegisterHotKey`, which
//! `hotkey` registers through the shortcut plugin) never reached winer in a game on the owner's PC
//! (2026-11-03: no press logged in three games, every press in champ select and the lobby was).
//! So while a game runs, a low-level keyboard hook (`WH_KEYBOARD_LL`, as ZuAnBot listens) watches
//! for the same combinations. Only with the game's window in front, and only an exact combination:
//! that press goes to winer instead of the game, as the system's shortcut would have taken it, and
//! every other key passes untouched. Nothing about a key is logged. Kept, in memory and only while
//! the hook runs, are the press taken last and which modifiers the user holds: holding a Quick
//! chat shortcut to repeat lifts its modifiers before typing (`game_chat`), and the next press of
//! a combination still counts the ones the user has not let go of.
//!
//! Which key a combination is, and what the hook does with each key event, is decided here without
//! touching the system and tested on every platform; `imp` installs the hook on Windows and does
//! nothing elsewhere.

// Outside Windows nothing installs the hook, so only the tests use what decides for it.
#![cfg_attr(not(windows), allow(dead_code))]

use std::sync::Arc;

use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};

/// What a combination's key events are handed to: the tag its combination was given (`listen`),
/// and what the key did.
pub(crate) type Press = Arc<dyn Fn(u8, Motion) + Send + Sync>;

/// What the key of a combination taken did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Motion {
    /// It went down: the combination's press.
    Down,
    /// Held down, the keyboard repeated it.
    Repeat,
    /// It came up: the press's release.
    Up,
}

/// The modifiers held with a key, either side of each, as `RegisterHotKey` tells them apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Mods {
    pub(crate) ctrl: bool,
    pub(crate) alt: bool,
    pub(crate) shift: bool,
    pub(crate) win: bool,
}

/// One combination as the keyboard reports it: its key's virtual-key code, and its modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Combo {
    pub(crate) key: u16,
    pub(crate) mods: Mods,
}

impl Combo {
    /// `shortcut` as the hook sees it, with the virtual key the shortcut plugin registers it under;
    /// `None` for a key the settings never write.
    pub(crate) fn of(shortcut: &Shortcut) -> Option<Self> {
        Some(Self {
            key: virtual_key(shortcut.key)?,
            mods: Mods {
                ctrl: shortcut.mods.contains(Modifiers::CONTROL),
                alt: shortcut.mods.contains(Modifiers::ALT),
                shift: shortcut.mods.contains(Modifiers::SHIFT),
                win: shortcut.mods.intersects(Modifiers::SUPER | Modifiers::META),
            },
        })
    }
}

/// The virtual-key code of every key a combination in the settings may end in
/// (`settings::normalize_hotkey`), the same the shortcut plugin passes to `RegisterHotKey`.
fn virtual_key(code: Code) -> Option<u16> {
    let letters = [
        Code::KeyA,
        Code::KeyB,
        Code::KeyC,
        Code::KeyD,
        Code::KeyE,
        Code::KeyF,
        Code::KeyG,
        Code::KeyH,
        Code::KeyI,
        Code::KeyJ,
        Code::KeyK,
        Code::KeyL,
        Code::KeyM,
        Code::KeyN,
        Code::KeyO,
        Code::KeyP,
        Code::KeyQ,
        Code::KeyR,
        Code::KeyS,
        Code::KeyT,
        Code::KeyU,
        Code::KeyV,
        Code::KeyW,
        Code::KeyX,
        Code::KeyY,
        Code::KeyZ,
    ];
    let digits = [
        Code::Digit0,
        Code::Digit1,
        Code::Digit2,
        Code::Digit3,
        Code::Digit4,
        Code::Digit5,
        Code::Digit6,
        Code::Digit7,
        Code::Digit8,
        Code::Digit9,
    ];
    let function = [
        Code::F1,
        Code::F2,
        Code::F3,
        Code::F4,
        Code::F5,
        Code::F6,
        Code::F7,
        Code::F8,
        Code::F9,
        Code::F10,
        Code::F11,
        Code::F12,
        Code::F13,
        Code::F14,
        Code::F15,
        Code::F16,
        Code::F17,
        Code::F18,
        Code::F19,
        Code::F20,
        Code::F21,
        Code::F22,
        Code::F23,
        Code::F24,
    ];
    let numpad = [
        Code::Numpad0,
        Code::Numpad1,
        Code::Numpad2,
        Code::Numpad3,
        Code::Numpad4,
        Code::Numpad5,
        Code::Numpad6,
        Code::Numpad7,
        Code::Numpad8,
        Code::Numpad9,
    ];
    // VK_A..VK_Z, VK_0..VK_9, VK_F1..VK_F24 and VK_NUMPAD0..VK_NUMPAD9 each run in order.
    let in_run = |run: &[Code], first: u16| {
        run.iter()
            .position(|&key| key == code)
            .map(|index| first + index as u16)
    };
    if let Some(key) = in_run(&letters, 0x41)
        .or_else(|| in_run(&digits, 0x30))
        .or_else(|| in_run(&function, 0x70))
        .or_else(|| in_run(&numpad, 0x60))
    {
        return Some(key);
    }
    Some(match code {
        Code::Space => 0x20,
        Code::PageUp => 0x21,
        Code::PageDown => 0x22,
        Code::End => 0x23,
        Code::Home => 0x24,
        Code::ArrowLeft => 0x25,
        Code::ArrowUp => 0x26,
        Code::ArrowRight => 0x27,
        Code::ArrowDown => 0x28,
        Code::PrintScreen => 0x2C,
        Code::Insert => 0x2D,
        Code::Delete => 0x2E,
        Code::Pause => 0x13,
        Code::ScrollLock => 0x91,
        Code::NumpadMultiply => 0x6A,
        Code::NumpadAdd => 0x6B,
        Code::NumpadSubtract => 0x6D,
        Code::NumpadDecimal => 0x6E,
        Code::NumpadDivide => 0x6F,
        Code::Semicolon => 0xBA,
        Code::Equal => 0xBB,
        Code::Comma => 0xBC,
        Code::Minus => 0xBD,
        Code::Period => 0xBE,
        Code::Slash => 0xBF,
        Code::Backquote => 0xC0,
        Code::BracketLeft => 0xDB,
        Code::Backslash => 0xDC,
        Code::BracketRight => 0xDD,
        Code::Quote => 0xDE,
        _ => return None,
    })
}

/// Shift, Ctrl, Alt and the Windows keys, as one or as either side: never the key a combination
/// ends in.
fn is_modifier(key: u16) -> bool {
    matches!(key, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

/// A bit for each modifier's own key, as the hook reports it (`KBDLLHOOKSTRUCT::vkCode` tells the
/// sides apart): left and right Shift, Ctrl and Alt, then the two Windows keys; 0 for any other.
fn modifier_bit(key: u16) -> u8 {
    match key {
        0xA0..=0xA5 => 1 << (key - 0xA0),
        0x5B => 1 << 6,
        0x5C => 1 << 7,
        _ => 0,
    }
}

impl Mods {
    /// These, and the modifiers whose keys' bits `keys` holds ([`modifier_bit`]).
    fn with(self, keys: u8) -> Self {
        Self {
            shift: self.shift || keys & 0b0000_0011 != 0,
            ctrl: self.ctrl || keys & 0b0000_1100 != 0,
            alt: self.alt || keys & 0b0011_0000 != 0,
            win: self.win || keys & 0b1100_0000 != 0,
        }
    }
}

/// What the hook does with one key event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Not winer's: on to the game, untouched.
    Pass,
    /// A combination went down with the game in front: the press of the one tagged so. The game
    /// never sees the key.
    Press(u8),
    /// The key of the press taken last, held down, repeated: kept from the game too.
    Repeat(u8),
    /// The key of the press taken last came up: the release of the combination tagged so, kept
    /// from the game as its press was.
    Release(u8),
}

/// Presses outlasted at once that still tell their releases ([`Matcher`]).
const OUTLASTED: usize = 3;

/// The combinations listened for, and the key of the press taken last.
#[derive(Debug, Default)]
pub(crate) struct Matcher {
    combos: Vec<(Combo, u8)>,
    /// The key of the press taken last and its combination's tag, until the key comes up or
    /// another key goes down.
    held: Option<(u16, u8)>,
    /// Presses other keys went down over, oldest first: their repeats are no longer taken, but each
    /// key coming up is still its press's release, which match details' panel and a line held to
    /// repeat wait for. A few, since a hold can outlast another shortcut pressed over it and a key
    /// over both; past [`OUTLASTED`] the oldest goes.
    outlasted: [Option<(u16, u8)>; OUTLASTED],
    /// The modifiers' own keys the user pressed and has not let go of, as this hook saw them
    /// ([`modifier_bit`]).
    pressed: u8,
    /// Those of them a program lifted while the user holds them: holding to repeat lifts the
    /// modifiers before it types (`game_chat`) and never presses them again. The system reads them
    /// up until the user lets go, so the next press of a combination counts them from here.
    lifted: u8,
}

impl Matcher {
    pub(crate) const fn new() -> Self {
        Self {
            combos: Vec::new(),
            held: None,
            outlasted: [None; OUTLASTED],
            pressed: 0,
            lifted: 0,
        }
    }

    /// `key` went down (`down`) or up, injected by a program, winer's own typing among them: never
    /// taken. A modifier the user still holds that comes up so is lifted ([`Self::lifted`]); one
    /// that goes down so needs no lifting any more.
    pub(crate) fn injected(&mut self, key: u16, down: bool) {
        let bit = modifier_bit(key);
        if down {
            self.lifted &= !bit;
        } else {
            self.lifted |= bit & self.pressed;
        }
    }

    /// Forgets which keys are held, the presses taken among them: a hook put in again saw none of
    /// them go down, nor one of them come up while it was out.
    pub(crate) fn forget_keys(&mut self) {
        self.held = None;
        self.outlasted = [None; OUTLASTED];
        self.pressed = 0;
        self.lifted = 0;
    }

    /// Keeps `press`, which another key went down over, as the newest of the outlasted: those after
    /// the first free place move up into it, or, with none free, the oldest goes.
    fn outlast(&mut self, press: (u16, u8)) {
        let free = self.outlasted.iter().position(Option::is_none).unwrap_or(0);
        self.outlasted[free..].rotate_left(1);
        self.outlasted[OUTLASTED - 1] = Some(press);
    }

    /// Listens for `combos` from now on, each with its tag.
    pub(crate) fn set(&mut self, combos: Vec<(Combo, u8)>) {
        self.combos = combos;
    }

    /// `key` went down (`down`) or up, typed by the user, with `mods` held as the system reads them,
    /// and those lifted while still held besides. `in_front` says whether the game's window is the
    /// foreground window; it is asked only when a combination matches.
    pub(crate) fn key(
        &mut self,
        key: u16,
        down: bool,
        mods: Mods,
        in_front: impl FnOnce() -> bool,
    ) -> Verdict {
        let bit = modifier_bit(key);
        if bit != 0 {
            // The user's own modifier: down, or let go of, the system reads it as it is again.
            self.pressed = if down {
                self.pressed | bit
            } else {
                self.pressed & !bit
            };
            self.lifted &= !bit;
        }
        if !down {
            for slot in std::iter::once(&mut self.held).chain(self.outlasted.iter_mut()) {
                if let Some((held, tag)) = *slot
                    && held == key
                {
                    *slot = None;
                    return Verdict::Release(tag);
                }
            }
            return Verdict::Pass;
        }
        if let Some((held, tag)) = self.held
            && held == key
        {
            // Held down: the keyboard repeats it, and the press was taken once.
            return Verdict::Repeat(tag);
        }
        if is_modifier(key) {
            return Verdict::Pass;
        }
        // Another key ends the press, so a release lost on the way cannot hold the next one; the
        // press's own key down again is a new press.
        if let Some(press) = self.held.take() {
            self.outlast(press);
        }
        for slot in &mut self.outlasted {
            if slot.is_some_and(|(outlasted, _)| outlasted == key) {
                *slot = None;
            }
        }
        let mods = mods.with(self.lifted);
        match self
            .combos
            .iter()
            .find(|(combo, _)| combo.key == key && combo.mods == mods)
        {
            Some(&(_, tag)) if in_front() => {
                self.held = Some((key, tag));
                Verdict::Press(tag)
            }
            _ => Verdict::Pass,
        }
    }
}

/// Listens for `combos` while the game runs, each press and its release handed to `press` with its
/// combination's tag; `None`: listens for nothing, and the hook is taken out. Called with the
/// shortcuts' state locked, so one call at a time.
pub(crate) fn listen(wanted: Option<(Vec<(Combo, u8)>, Press)>) {
    imp::listen(wanted);
}

/// Whether virtual key `key` is down as the system reads it now; elsewhere than Windows, said to be.
pub(crate) fn is_down(key: u16) -> bool {
    imp::is_down(key)
}

#[cfg(windows)]
mod imp {
    #![allow(unsafe_code)]

    use std::{
        io,
        ptr::{null, null_mut},
        sync::{Mutex, MutexGuard},
        thread,
    };

    use tracing::{info, warn};
    use windows_sys::Win32::{
        Foundation::{LPARAM, LRESULT, WPARAM},
        System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
            },
            WindowsAndMessaging::{
                CallNextHookEx, GetMessageW, HC_ACTION, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG,
                PM_NOREMOVE, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
                UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN, WM_USER,
            },
        },
    };

    use super::{Combo, Matcher, Mods, Motion, Press, Verdict, is_modifier};
    use crate::game_chat;

    struct Hook {
        matcher: Matcher,
        press: Option<Press>,
        /// The hook's thread: `Some(0)` while it starts, its id once it runs.
        thread: Option<u32>,
    }

    /// Shared with the hook procedure, which has no other way to reach it.
    static HOOK: Mutex<Hook> = Mutex::new(Hook {
        matcher: Matcher::new(),
        press: None,
        thread: None,
    });

    fn lock() -> MutexGuard<'static, Hook> {
        HOOK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(super) fn listen(wanted: Option<(Vec<(Combo, u8)>, Press)>) {
        let mut hook = lock();
        let Some((combos, press)) = wanted else {
            hook.matcher.set(Vec::new());
            // A thread still starting finds no `press` and installs nothing.
            hook.press = None;
            if let Some(thread) = hook.thread.take()
                && thread != 0
            {
                // SAFETY: a plain post; one to a thread that has already ended fails harmlessly.
                unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) };
            }
            return;
        };
        hook.matcher.set(combos);
        hook.press = Some(press);
        if hook.thread.is_some() {
            return;
        }
        hook.thread = Some(0);
        hook.matcher.forget_keys();
        drop(hook);
        if let Err(error) = thread::Builder::new()
            .name("winer-game-keys".into())
            .spawn(run)
        {
            warn!(%error, "the game's keyboard listener did not start");
            lock().thread = None;
        }
    }

    pub(super) fn is_down(key: u16) -> bool {
        // SAFETY: any virtual key may be asked about; the top bit says it is down.
        unsafe { GetAsyncKeyState(i32::from(key)) < 0 }
    }

    /// The hook's thread: installs the hook, then serves it until told to quit.
    fn run() {
        // SAFETY: plain Win32 calls; `message` is written by the calls that take it, and the hook
        // procedure is a `HOOKPROC` that stays valid for the program's life.
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            // The thread's message queue, made before its id goes out, so a quit posted at once
            // is not lost.
            PeekMessageW(&mut message, null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
            let me = GetCurrentThreadId();
            {
                let mut hook = lock();
                // Taken out, or started again, while this thread started.
                if hook.press.is_none() || hook.thread != Some(0) {
                    return;
                }
                hook.thread = Some(me);
            }
            let installed =
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_key), GetModuleHandleW(null()), 0);
            if installed.is_null() {
                let error = io::Error::last_os_error();
                warn!(%error, "the game's keyboard hook was refused");
            } else {
                info!("listening for winer's shortcuts in the game");
                // The hook procedure runs inside this wait; nothing but the quit is posted here.
                while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {}
                UnhookWindowsHookEx(installed);
                info!("stopped listening for winer's shortcuts in the game");
            }
            let mut hook = lock();
            if hook.thread == Some(me) {
                hook.thread = None;
            }
        }
    }

    /// The hook procedure: as short as can be, since the system drops a hook that keeps the
    /// keyboard waiting (`LowLevelHooksTimeout`). A press or its release goes on to `press`, which
    /// only queues it.
    unsafe extern "system" fn on_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code == HC_ACTION as i32 {
            // SAFETY: for HC_ACTION, `lparam` points at the event's KBDLLHOOKSTRUCT.
            let event = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
            let (key, down) = (
                event.vkCode as u16,
                matches!(wparam as u32, WM_KEYDOWN | WM_SYSKEYDOWN),
            );
            // winer's own typing (`game_chat`) comes through here too, injected: never taken, but
            // a modifier it lifts is still held.
            if event.flags & LLKHF_INJECTED != 0 {
                if is_modifier(key) {
                    lock().matcher.injected(key, down);
                }
            } else {
                let (verdict, press) = {
                    let mut hook = lock();
                    let verdict = hook
                        .matcher
                        .key(key, down, held(), game_chat::game_in_front);
                    (verdict, hook.press.clone())
                };
                let taken = match verdict {
                    Verdict::Pass => None,
                    Verdict::Press(tag) => Some((tag, Motion::Down)),
                    Verdict::Repeat(tag) => Some((tag, Motion::Repeat)),
                    Verdict::Release(tag) => Some((tag, Motion::Up)),
                };
                if let Some((tag, motion)) = taken {
                    if let Some(press) = press {
                        press(tag, motion);
                    }
                    return 1;
                }
            }
        }
        // SAFETY: the event as it came, on to the next hook.
        unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
    }

    /// The modifiers down now. The key being reported is not counted in the keys' state yet, but
    /// every modifier pressed before it is.
    fn held() -> Mods {
        // SAFETY: any virtual key may be asked about; the top bit says it is down.
        let down = |key: u16| unsafe { GetAsyncKeyState(i32::from(key)) } < 0;
        Mods {
            ctrl: down(VK_CONTROL),
            alt: down(VK_MENU),
            shift: down(VK_SHIFT),
            win: down(VK_LWIN) || down(VK_RWIN),
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{Combo, Press};

    pub(super) fn listen(_: Option<(Vec<(Combo, u8)>, Press)>) {}

    pub(super) fn is_down(_: u16) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr as _;

    use winer_core::settings::{HOTKEY_KEYS, normalize_hotkey};

    use super::*;

    fn combo(combination: &str) -> Combo {
        let shortcut = Shortcut::from_str(combination).unwrap();
        Combo::of(&shortcut).unwrap_or_else(|| panic!("{combination} has a virtual key"))
    }

    const ALT: Mods = Mods {
        ctrl: false,
        alt: true,
        shift: false,
        win: false,
    };

    #[test]
    fn every_key_the_settings_take_has_its_virtual_key() {
        let letters = ('A'..='Z').map(String::from);
        let digits = ('0'..='9').map(String::from);
        let function = (1..=24).map(|n| format!("F{n}"));
        let named = HOTKEY_KEYS.iter().map(|key| (*key).to_owned());
        let mut keys = std::collections::HashSet::new();
        for key in letters.chain(digits).chain(function).chain(named) {
            let combination = normalize_hotkey(&format!("Alt+{key}")).unwrap();
            let combo = combo(&combination);
            assert!(!is_modifier(combo.key), "{combination} ends in a key");
            assert!(keys.insert(combo.key), "{combination} has a key of its own");
        }
        assert_eq!(combo("Alt+5").key, 0x35);
        assert_eq!(combo("Alt+Backquote").key, 0xC0, "the default, Alt+`");
        assert_eq!(combo("Ctrl+Alt+F12").key, 0x7B);
        assert_eq!(combo("Alt+Num5").key, 0x65);
        assert_eq!(combo("Alt+PageDown").key, 0x22);
        assert_eq!(
            combo("Ctrl+Shift+Super+Q").mods,
            Mods {
                ctrl: true,
                alt: false,
                shift: true,
                win: true
            }
        );
    }

    #[test]
    fn only_the_exact_combination_with_the_game_in_front_is_taken() {
        let mut matcher = Matcher::new();
        matcher.set(vec![(combo("Alt+5"), 2), (combo("Alt+3"), 1)]);
        let shift_alt = Mods { shift: true, ..ALT };
        assert_eq!(
            matcher.key(0x35, true, Mods::default(), || true),
            Verdict::Pass
        );
        assert_eq!(
            matcher.key(0x35, false, Mods::default(), || true),
            Verdict::Pass
        );
        assert_eq!(
            matcher.key(0x35, true, shift_alt, || true),
            Verdict::Pass,
            "a modifier more is another combination"
        );
        assert_eq!(matcher.key(0x34, true, ALT, || true), Verdict::Pass);
        assert_eq!(
            matcher.key(0x35, true, ALT, || false),
            Verdict::Pass,
            "with anything else in front, the system's own shortcut takes it"
        );
        assert_eq!(matcher.key(0x35, false, ALT, || false), Verdict::Pass);
        assert_eq!(matcher.key(0x33, true, ALT, || true), Verdict::Press(1));
    }

    #[test]
    fn a_press_taken_keeps_its_repeats_and_its_release_from_the_game() {
        let mut matcher = Matcher::new();
        matcher.set(vec![(combo("Alt+5"), 2)]);
        let mut asked = 0;
        assert_eq!(
            matcher.key(0x35, true, ALT, || {
                asked += 1;
                true
            }),
            Verdict::Press(2)
        );
        assert_eq!(
            matcher.key(0x35, true, ALT, || panic!("a repeat is not a press")),
            Verdict::Repeat(2)
        );
        assert_eq!(
            matcher.key(0xA4, false, Mods::default(), || true),
            Verdict::Pass,
            "Alt coming up first goes on"
        );
        assert_eq!(
            matcher.key(0x35, true, Mods::default(), || true),
            Verdict::Repeat(2),
            "repeats after Alt is let go, still the same press"
        );
        assert_eq!(
            matcher.key(0x35, false, Mods::default(), || true),
            Verdict::Release(2),
            "its release is told, and kept from the game like its press"
        );
        assert_eq!(
            matcher.key(0x35, false, ALT, || true),
            Verdict::Pass,
            "only one release"
        );
        assert_eq!(
            matcher.key(0x35, true, ALT, || true),
            Verdict::Press(2),
            "a new press"
        );
        assert_eq!(asked, 1);
        // Another key down ends the press: a release lost on the way cannot hold the next one.
        assert_eq!(
            matcher.key(0x51, true, Mods::default(), || true),
            Verdict::Pass
        );
        assert_eq!(matcher.key(0x35, true, ALT, || true), Verdict::Press(2));
        assert_eq!(
            matcher.key(0xA0, true, ALT, || true),
            Verdict::Pass,
            "a modifier down does not end it"
        );
        assert_eq!(matcher.key(0x35, true, ALT, || true), Verdict::Repeat(2));
    }

    #[test]
    fn a_held_press_keeps_its_release_though_two_more_keys_go_down_over_it() {
        let alt = Mods {
            alt: true,
            ..Mods::default()
        };
        let mut matcher = Matcher::new();
        matcher.set(vec![(combo("Alt+5"), 5), (combo("Alt+4"), 4)]);
        // Alt+5 held to repeat, Alt+4 pressed over it, then Q over both.
        assert_eq!(matcher.key(0x35, true, alt, || true), Verdict::Press(5));
        assert_eq!(matcher.key(0x34, true, alt, || true), Verdict::Press(4));
        assert_eq!(matcher.key(0x51, true, alt, || true), Verdict::Pass);
        assert_eq!(
            matcher.key(0x35, false, alt, || true),
            Verdict::Release(5),
            "the held line's release still comes, so its repeating stops"
        );
        assert_eq!(matcher.key(0x34, false, alt, || true), Verdict::Release(4));
        assert_eq!(matcher.key(0x51, false, alt, || true), Verdict::Pass);
    }

    #[test]
    fn with_more_presses_outlasted_than_kept_the_oldest_goes_and_a_held_lines_release_stays() {
        let alt = Mods {
            alt: true,
            ..Mods::default()
        };
        let mut matcher = Matcher::new();
        matcher.set((1..=5u8).map(|n| (combo(&format!("Alt+{n}")), n)).collect());
        let key = |n: u8| 0x30 + u16::from(n);
        assert_eq!(matcher.key(key(1), true, alt, || true), Verdict::Press(1));
        assert_eq!(matcher.key(key(2), true, alt, || true), Verdict::Press(2));
        assert_eq!(matcher.key(key(3), true, alt, || true), Verdict::Press(3));
        assert_eq!(matcher.key(0x51, true, alt, || true), Verdict::Pass);
        assert_eq!(
            matcher.key(key(1), false, alt, || true),
            Verdict::Release(1)
        );
        // Alt+5 held to repeat, W over it, Alt+4, then E: three outlasted are kept, 5 among them.
        assert_eq!(matcher.key(key(5), true, alt, || true), Verdict::Press(5));
        assert_eq!(matcher.key(0x57, true, alt, || true), Verdict::Pass);
        assert_eq!(matcher.key(key(4), true, alt, || true), Verdict::Press(4));
        assert_eq!(matcher.key(0x45, true, alt, || true), Verdict::Pass);
        assert_eq!(
            matcher.key(key(5), false, alt, || true),
            Verdict::Release(5),
            "the held line's release is kept"
        );
        assert_eq!(
            matcher.key(key(2), false, alt, || true),
            Verdict::Pass,
            "the oldest went"
        );
        assert_eq!(
            matcher.key(key(3), false, alt, || true),
            Verdict::Release(3)
        );
        assert_eq!(
            matcher.key(key(4), false, alt, || true),
            Verdict::Release(4)
        );
    }

    #[test]
    fn a_hook_put_in_again_takes_no_key_for_a_press_it_never_saw_end() {
        let alt = Mods {
            alt: true,
            ..Mods::default()
        };
        let mut matcher = Matcher::new();
        matcher.set(vec![(combo("Alt+1"), 6)]);
        // Held as the game ended: the hook went out before the key came up.
        assert_eq!(matcher.key(0x31, true, alt, || true), Verdict::Press(6));
        matcher.forget_keys();
        assert_eq!(
            matcher.key(0x31, true, Mods::default(), || true),
            Verdict::Pass,
            "1 alone, the next game's item, goes to the game"
        );
        assert_eq!(
            matcher.key(0x31, false, Mods::default(), || true),
            Verdict::Pass
        );
        assert_eq!(matcher.key(0x31, true, alt, || true), Verdict::Press(6));
    }

    #[test]
    fn a_held_press_is_told_when_its_key_comes_up_and_not_after_another_key_ended_it() {
        let ctrl = Mods {
            ctrl: true,
            ..Mods::default()
        };
        let mut matcher = Matcher::new();
        matcher.set(vec![(combo("Ctrl+Backquote"), 15), (combo("Alt+5"), 2)]);
        assert_eq!(matcher.key(0xC0, true, ctrl, || true), Verdict::Press(15));
        assert_eq!(
            matcher.key(0xC0, true, ctrl, || true),
            Verdict::Repeat(15),
            "held: the keyboard repeats it, told with its tag"
        );
        assert_eq!(
            matcher.key(0xA2, false, Mods::default(), || true),
            Verdict::Pass,
            "Ctrl let go first goes on to the game"
        );
        assert_eq!(
            matcher.key(0xC0, false, Mods::default(), || true),
            Verdict::Release(15),
            "the key itself coming up is the release, whatever is held with it"
        );
        assert_eq!(
            matcher.key(0xC0, false, Mods::default(), || true),
            Verdict::Pass
        );
        assert_eq!(matcher.key(0xC0, true, ctrl, || true), Verdict::Press(15));
        assert_eq!(
            matcher.key(0x51, true, ctrl, || true),
            Verdict::Pass,
            "another key goes on to the game, and ends the press"
        );
        assert_eq!(matcher.key(0x51, false, ctrl, || true), Verdict::Pass);
        assert_eq!(
            matcher.key(0xC0, false, Mods::default(), || true),
            Verdict::Release(15),
            "the key it went down over still tells its release, kept from the game"
        );
        assert_eq!(
            matcher.key(0xC0, false, Mods::default(), || true),
            Verdict::Pass,
            "once"
        );
        // Its key down again after another key is a new press, as a lost release would need.
        assert_eq!(matcher.key(0xC0, true, ctrl, || true), Verdict::Press(15));
        assert_eq!(matcher.key(0x51, true, ctrl, || true), Verdict::Pass);
        assert_eq!(matcher.key(0xC0, true, ctrl, || true), Verdict::Press(15));
        assert_eq!(
            matcher.key(0xC0, false, ctrl, || true),
            Verdict::Release(15)
        );
        assert_eq!(
            matcher.key(0xC0, false, ctrl, || true),
            Verdict::Pass,
            "the new press took the old one's place: one release for both"
        );
    }

    #[test]
    fn a_modifier_typing_lifted_while_the_user_holds_it_still_counts_for_the_next_press() {
        let mut matcher = Matcher::new();
        matcher.set(vec![(combo("Alt+5"), 2)]);
        assert_eq!(
            matcher.key(0xA4, true, Mods::default(), || true),
            Verdict::Pass,
            "left Alt goes down, on to the game"
        );
        assert_eq!(matcher.key(0x35, true, ALT, || true), Verdict::Press(2));
        // Holding to repeat lifts Alt before its first Enter: an injected key-up.
        matcher.injected(0xA4, false);
        assert_eq!(
            matcher.key(0x35, true, Mods::default(), || true),
            Verdict::Repeat(2)
        );
        assert_eq!(
            matcher.key(0x35, false, Mods::default(), || true),
            Verdict::Release(2)
        );
        assert_eq!(
            matcher.key(0x35, true, Mods::default(), || true),
            Verdict::Press(2),
            "5 again with Alt still held: the system reads Alt up, the hook knows it is held"
        );
        assert_eq!(
            matcher.key(0x35, false, Mods::default(), || true),
            Verdict::Release(2)
        );
        assert_eq!(
            matcher.key(0xA4, false, Mods::default(), || true),
            Verdict::Pass,
            "the user lets go of Alt"
        );
        assert_eq!(
            matcher.key(0x35, true, Mods::default(), || true),
            Verdict::Pass,
            "5 alone is the game's again"
        );

        // Either side of each modifier counts as it, as `RegisterHotKey` has it.
        let mut matcher = Matcher::new();
        matcher.set(vec![(combo("Ctrl+Shift+X"), 1), (combo("Super+Alt+1"), 3)]);
        for key in [0xA3, 0xA1] {
            assert_eq!(
                matcher.key(key, true, Mods::default(), || true),
                Verdict::Pass
            );
            matcher.injected(key, false);
        }
        assert_eq!(
            matcher.key(0x58, true, Mods::default(), || true),
            Verdict::Press(1),
            "right Ctrl and right Shift, both lifted"
        );
        for key in [0x5C, 0xA5] {
            matcher.key(key, true, Mods::default(), || true);
            matcher.injected(key, false);
        }
        let ctrl_shift = Mods {
            ctrl: true,
            shift: true,
            ..Mods::default()
        };
        assert_eq!(
            matcher.key(0x31, true, Mods::default(), || true),
            Verdict::Pass,
            "Ctrl and Shift are held too: another combination"
        );
        matcher.key(0xA3, false, ctrl_shift, || true);
        matcher.key(0xA1, false, ctrl_shift, || true);
        assert_eq!(
            matcher.key(0x31, true, Mods::default(), || true),
            Verdict::Press(3),
            "right Windows and right Alt, lifted, once Ctrl and Shift are let go"
        );
    }

    #[test]
    fn only_a_modifier_the_user_still_holds_counts_after_an_injected_key_up() {
        let mut matcher = Matcher::new();
        matcher.set(vec![(combo("Alt+5"), 2)]);
        matcher.injected(0xA4, false);
        assert_eq!(
            matcher.key(0x35, true, Mods::default(), || true),
            Verdict::Pass,
            "nobody held Alt: a key-up of it makes no Alt"
        );
        assert_eq!(
            matcher.key(0x35, false, Mods::default(), || true),
            Verdict::Pass
        );
        // Lifted, then pressed again by whatever injects keys: the system reads it down itself.
        matcher.key(0xA4, true, Mods::default(), || true);
        matcher.injected(0xA4, false);
        matcher.injected(0xA4, true);
        assert_eq!(
            matcher.key(0x35, true, Mods::default(), || true),
            Verdict::Pass,
            "the hook adds nothing to what the system reads"
        );
        matcher.key(0x35, false, Mods::default(), || true);
        // Injected events of other keys change nothing, and a new hook forgets every key.
        matcher.injected(0xA4, false);
        matcher.injected(0x35, false);
        matcher.injected(0x0D, true);
        assert_eq!(
            matcher.key(0x35, true, Mods::default(), || true),
            Verdict::Press(2)
        );
        matcher.key(0x35, false, Mods::default(), || true);
        matcher.forget_keys();
        assert_eq!(
            matcher.key(0x35, true, Mods::default(), || true),
            Verdict::Pass,
            "after the hook is put in again, only what the system reads"
        );
    }

    #[test]
    fn listening_for_nothing_takes_nothing() {
        let mut matcher = Matcher::new();
        assert_eq!(matcher.key(0x35, true, ALT, || true), Verdict::Pass);
        matcher.set(vec![(combo("Alt+5"), 2)]);
        matcher.set(Vec::new());
        assert_eq!(matcher.key(0x35, true, ALT, || true), Verdict::Pass);
        listen(None);
    }
}
