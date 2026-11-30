//! A share card pasted into desktop WeChat or QQ. Neither takes an image from another program, nor
//! is a target of Windows' share panel (`ShowShareUIForWindow`): the window puts the image on the
//! clipboard, and winer brings the app's window to the front, where the user pastes it with Ctrl+V.
//!
//! winer often runs as administrator (`elevation.rs`), and a program it started would run with
//! those rights, whichever executable a registry entry or a path the user can write to names. So
//! winer starts nothing, opens nothing and reads no registry: it looks for the apps among the
//! processes already running and brings a window of theirs forward, which the system lets the
//! foreground process do, as winer is when its button is clicked.
//!
//! Which app an executable is, and which of its windows comes forward, is decided here without
//! touching the system and tested on every platform; `imp` asks the system on Windows and finds
//! nothing elsewhere.

// Off Windows no window is ever described.
#![cfg_attr(not(windows), allow(dead_code))]

use std::{cmp::Reverse, collections::HashSet};

use serde::{Deserialize, Serialize};

/// A desktop chat app a share card can be pasted into.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ChatApp {
    WeChat,
    Qq,
}

impl ChatApp {
    /// In the order the share dialog shows them.
    const ALL: [Self; 2] = [Self::WeChat, Self::Qq];

    /// The executables the app runs as: WeChat 3 is `WeChat.exe`, WeChat 4 `Weixin.exe`.
    fn executables(self) -> &'static [&'static str] {
        match self {
            Self::WeChat => &["WeChat.exe", "Weixin.exe"],
            Self::Qq => &["QQ.exe"],
        }
    }

    /// The app `executable`, a process's file name, is, whatever its case.
    fn of(executable: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|app| {
            app.executables()
                .iter()
                .any(|name| name.eq_ignore_ascii_case(executable))
        })
    }
}

/// What bringing a chat app forward came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ChatFocus {
    /// Its window is in front.
    Focused,
    /// It runs without a window to bring forward (it sits in the tray), or the system kept its
    /// window from the front: the user opens it from the taskbar or the tray.
    NoWindow,
    /// It does not run.
    NotRunning,
}

/// A top-level window of a chat app's, as the system describes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Window {
    /// Shown (`WS_VISIBLE`), minimized or not; a window closed to the tray is hidden.
    pub(crate) visible: bool,
    /// Owned by another window, as a dialog or a popup of it is.
    pub(crate) owned: bool,
    /// A tool window (`WS_EX_TOOLWINDOW`), which the taskbar leaves out.
    pub(crate) tool: bool,
    /// It has a title.
    pub(crate) titled: bool,
    /// Its width times its height in pixels; a minimized window's, restored.
    pub(crate) area: i64,
}

/// The window to bring forward among `windows`, in the system's order (the topmost first): of the
/// visible, unowned windows with a title and a size that are not tool windows, the largest, the
/// topmost of equals. `None` where there is none such: the app sits in the tray.
pub(crate) fn pick(windows: &[Window]) -> Option<usize> {
    windows
        .iter()
        .enumerate()
        .filter(|(_, window)| {
            window.visible && !window.owned && !window.tool && window.titled && window.area > 0
        })
        .max_by_key(|&(index, window)| (window.area, Reverse(index)))
        .map(|(index, _)| index)
}

/// The chat apps running now, WeChat first.
pub(crate) fn running() -> Vec<ChatApp> {
    apps_among(&imp::processes())
}

/// Brings `app`'s window to the front: the one [`pick`] chooses among its processes' windows,
/// restored first when minimized. Starts nothing.
pub(crate) fn focus(app: ChatApp) -> ChatFocus {
    let focus = focus_among(app, &imp::processes(), imp::windows_of, imp::bring_forward);
    tracing::info!(?app, ?focus, "bringing a chat app forward");
    focus
}

/// The apps among `processes`, each a pid and its executable's file name, WeChat first.
fn apps_among(processes: &[(u32, String)]) -> Vec<ChatApp> {
    ChatApp::ALL
        .into_iter()
        .filter(|&app| {
            processes
                .iter()
                .any(|(_, executable)| ChatApp::of(executable) == Some(app))
        })
        .collect()
}

/// [`focus`] among `processes`: `windows_of` lists the top-level windows of a set of pids, in the
/// system's order, and `bring_forward` brings one to the front, saying whether it came.
fn focus_among<H: Copy>(
    app: ChatApp,
    processes: &[(u32, String)],
    windows_of: impl FnOnce(&HashSet<u32>) -> Vec<(H, Window)>,
    bring_forward: impl FnOnce(H) -> bool,
) -> ChatFocus {
    let pids: HashSet<u32> = processes
        .iter()
        .filter(|(_, executable)| ChatApp::of(executable) == Some(app))
        .map(|&(pid, _)| pid)
        .collect();
    if pids.is_empty() {
        return ChatFocus::NotRunning;
    }
    let windows = windows_of(&pids);
    let described: Vec<Window> = windows.iter().map(|&(_, window)| window).collect();
    match pick(&described) {
        Some(index) if bring_forward(windows[index].0) => ChatFocus::Focused,
        _ => ChatFocus::NoWindow,
    }
}

#[cfg(windows)]
mod imp {
    #![allow(unsafe_code)]

    use std::collections::HashSet;

    use windows_sys::{
        Win32::{
            Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM, RECT},
            System::{
                Diagnostics::ToolHelp::{
                    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                    TH32CS_SNAPPROCESS,
                },
                RemoteDesktop::ProcessIdToSessionId,
                Threading::GetCurrentProcessId,
            },
            UI::WindowsAndMessaging::{
                EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW, GetWindowPlacement,
                GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsIconic,
                IsWindowVisible, SW_RESTORE, SetForegroundWindow, ShowWindowAsync, WINDOWPLACEMENT,
                WS_EX_TOOLWINDOW,
            },
        },
        core::BOOL,
    };

    use super::Window;

    /// The session `pid` runs in; none for a process the system will not say of.
    fn session_of(pid: u32) -> Option<u32> {
        let mut session = 0;
        // SAFETY: `session` is a writable u32.
        (unsafe { ProcessIdToSessionId(pid, &mut session) } != 0).then_some(session)
    }

    /// Every process running in winer's own session: its pid and its executable's file name.
    /// Another signed-in user's chat app has no window on this desktop to bring forward. Nothing
    /// where the system gives no snapshot.
    pub(super) fn processes() -> Vec<(u32, String)> {
        // SAFETY: takes no arguments.
        let Some(own) = session_of(unsafe { GetCurrentProcessId() }) else {
            return Vec::new();
        };
        // SAFETY: no pointers are passed; the handle is checked before use.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Vec::new();
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..PROCESSENTRY32W::default()
        };
        let mut processes = Vec::new();
        // SAFETY: `entry` is a writable PROCESSENTRY32W whose `dwSize` is set.
        let mut more = unsafe { Process32FirstW(snapshot, &mut entry) } != 0;
        while more {
            let name = &entry.szExeFile;
            let len = name
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(name.len());
            if session_of(entry.th32ProcessID) == Some(own) {
                processes.push((entry.th32ProcessID, String::from_utf16_lossy(&name[..len])));
            }
            // SAFETY: as above.
            more = unsafe { Process32NextW(snapshot, &mut entry) } != 0;
        }
        // SAFETY: the snapshot came from a successful call and is closed once.
        unsafe { CloseHandle(snapshot) };
        processes
    }

    /// The top-level windows of the processes `pids`, in the system's order (the topmost first).
    pub(super) fn windows_of(pids: &HashSet<u32>) -> Vec<(HWND, Window)> {
        let mut all: Vec<HWND> = Vec::new();
        // SAFETY: `collect` only pushes onto the vector the parameter points to, which outlives
        // the call and is used by nothing else meanwhile.
        unsafe { EnumWindows(Some(collect), &raw mut all as LPARAM) };
        all.into_iter()
            .filter(|&window| pids.contains(&pid_of(window)))
            .map(|window| (window, describe(window)))
            .collect()
    }

    /// `EnumWindows`' callback: each top-level window onto the `Vec<HWND>` that `list` points to.
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the vector `windows_of` handed to EnumWindows, alive for the call.
        let list = unsafe { &mut *(list as *mut Vec<HWND>) };
        list.push(window);
        // Go on to the next window.
        1
    }

    /// The process `window` belongs to; 0 for a window gone since.
    fn pid_of(window: HWND) -> u32 {
        let mut pid = 0;
        // SAFETY: `pid` is a writable u32.
        unsafe { GetWindowThreadProcessId(window, &mut pid) };
        pid
    }

    /// What [`super::pick`] goes by. Nothing here sends the window a message (another process's
    /// title is read from the system, not asked of the window), so an app that hangs cannot hold
    /// this up; nor is the title kept, a chat window's names a contact.
    fn describe(window: HWND) -> Window {
        // SAFETY: queries of a window handle, writing only into the buffers passed, which are as
        // large as they say; a window gone since answers zero.
        unsafe {
            let mut rect = RECT::default();
            if IsIconic(window) != 0 {
                let mut placement = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..WINDOWPLACEMENT::default()
                };
                if GetWindowPlacement(window, &mut placement) != 0 {
                    rect = placement.rcNormalPosition;
                }
            } else {
                GetWindowRect(window, &mut rect);
            }
            // One character and the terminating null: enough to tell a title is there.
            let mut title = [0u16; 2];
            let side = |from: i32, to: i32| i64::from(to.saturating_sub(from)).max(0);
            Window {
                visible: IsWindowVisible(window) != 0,
                owned: !GetWindow(window, GW_OWNER).is_null(),
                tool: GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0,
                titled: GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32) > 0,
                area: side(rect.left, rect.right) * side(rect.top, rect.bottom),
            }
        }
    }

    /// Restores `window` when it is minimized and makes it the foreground window. Whether it came
    /// to the front: the system lets only the foreground process hand the front over. An app that
    /// does not answer is left alone (it would not come up anyway), and the restore is posted, not
    /// waited for, so a window that hangs on it cannot hold the command up.
    pub(super) fn bring_forward(window: HWND) -> bool {
        // SAFETY: plain calls on a window handle; a window gone since makes them fail.
        unsafe {
            if IsHungAppWindow(window) != 0 {
                return false;
            }
            if IsIconic(window) != 0 {
                ShowWindowAsync(window, SW_RESTORE);
            }
            SetForegroundWindow(window) != 0
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::collections::HashSet;

    use super::Window;

    pub(super) fn processes() -> Vec<(u32, String)> {
        Vec::new()
    }

    pub(super) fn windows_of(_: &HashSet<u32>) -> Vec<((), Window)> {
        Vec::new()
    }

    pub(super) fn bring_forward((): ()) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_apps_and_what_came_of_them_have_the_windows_names_and_only_those() {
        assert_eq!(
            serde_json::to_value(ChatApp::ALL).unwrap(),
            json!(["wechat", "qq"])
        );
        assert_eq!(
            serde_json::from_value::<ChatApp>(json!("wechat")).unwrap(),
            ChatApp::WeChat
        );
        assert_eq!(
            serde_json::from_value::<ChatApp>(json!("qq")).unwrap(),
            ChatApp::Qq
        );
        for other in ["WeChat", "QQ", "tim", "WeChat.exe", "../qq", ""] {
            assert!(
                serde_json::from_value::<ChatApp>(json!(other)).is_err(),
                "{other} is no app"
            );
        }
        assert_eq!(
            serde_json::to_value([
                ChatFocus::Focused,
                ChatFocus::NoWindow,
                ChatFocus::NotRunning
            ])
            .unwrap(),
            json!(["focused", "noWindow", "notRunning"])
        );
    }

    fn processes(list: &[(u32, &str)]) -> Vec<(u32, String)> {
        list.iter()
            .map(|&(pid, executable)| (pid, executable.to_owned()))
            .collect()
    }

    #[test]
    fn wechat_is_either_of_its_executables_and_qq_its_own_whatever_their_case() {
        for (executable, app) in [
            ("WeChat.exe", Some(ChatApp::WeChat)),
            ("Weixin.exe", Some(ChatApp::WeChat)),
            ("WEIXIN.EXE", Some(ChatApp::WeChat)),
            ("wechat.exe", Some(ChatApp::WeChat)),
            ("QQ.exe", Some(ChatApp::Qq)),
            ("qq.EXE", Some(ChatApp::Qq)),
            // WeChat's mini programs and browser, QQ's helpers and Tencent's other apps.
            ("WeChatAppEx.exe", None),
            ("QQMusic.exe", None),
            ("QQProtect.exe", None),
            ("TIM.exe", None),
            ("QQ", None),
            ("", None),
        ] {
            assert_eq!(ChatApp::of(executable), app, "{executable}");
        }
        let running = processes(&[
            (1, "explorer.exe"),
            (2, "QQ.exe"),
            (3, "Weixin.exe"),
            (4, "QQ.exe"),
        ]);
        assert_eq!(
            apps_among(&running),
            [ChatApp::WeChat, ChatApp::Qq],
            "each once, WeChat first"
        );
        assert!(apps_among(&running[..1]).is_empty());
    }

    /// A main window of `area` pixels: shown, unowned, with a title.
    fn main(area: i64) -> Window {
        Window {
            visible: true,
            owned: false,
            tool: false,
            titled: true,
            area,
        }
    }

    #[test]
    fn the_largest_visible_unowned_titled_window_that_is_no_tool_window_comes_forward() {
        let big = 1920 * 1080;
        let hidden = Window {
            visible: false,
            ..main(big)
        };
        let owned = Window {
            owned: true,
            ..main(big)
        };
        let tool = Window {
            tool: true,
            ..main(big)
        };
        let untitled = Window {
            titled: false,
            ..main(big)
        };
        assert_eq!(pick(&[]), None);
        assert_eq!(
            pick(&[hidden, owned, tool, untitled, main(0)]),
            None,
            "closed to the tray: nothing to bring forward"
        );
        // A chat window on top of the main window, which is larger, among the app's others.
        assert_eq!(
            pick(&[
                hidden,
                main(400 * 600),
                owned,
                main(1000 * 700),
                tool,
                untitled
            ]),
            Some(3)
        );
        assert_eq!(
            pick(&[main(800 * 600), main(800 * 600)]),
            Some(0),
            "the topmost of equals"
        );
    }

    #[test]
    fn an_app_comes_forward_only_when_it_runs_and_has_a_window_to_bring() {
        let running = processes(&[(7, "WeChat.exe"), (8, "Weixin.exe"), (9, "QQ.exe")]);
        let hidden = Window {
            visible: false,
            ..main(800 * 600)
        };
        assert_eq!(
            focus_among(
                ChatApp::Qq,
                &running[..2],
                |_| unreachable!("no window is looked for"),
                |_: u8| unreachable!()
            ),
            ChatFocus::NotRunning
        );
        // Both of WeChat's executables are its processes; its main window comes forward.
        let (mut asked, mut brought) = (None, None);
        let focus = focus_among(
            ChatApp::WeChat,
            &running,
            |pids| {
                asked = Some(pids.clone());
                vec![(1, hidden), (2, main(1000 * 700))]
            },
            |window| {
                brought = Some(window);
                true
            },
        );
        assert_eq!(focus, ChatFocus::Focused);
        assert_eq!(asked, Some(HashSet::from([7, 8])));
        assert_eq!(brought, Some(2));
        assert_eq!(
            focus_among(
                ChatApp::Qq,
                &running,
                |_| vec![(1, hidden)],
                |_: u8| unreachable!("nothing to bring")
            ),
            ChatFocus::NoWindow,
            "in the tray only"
        );
        assert_eq!(
            focus_among(
                ChatApp::Qq,
                &running,
                |_| vec![(1, main(800 * 600))],
                |_| false
            ),
            ChatFocus::NoWindow,
            "the system kept it from the front: it is opened from the taskbar"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn off_windows_no_app_runs() {
        assert!(running().is_empty());
        assert_eq!(focus(ChatApp::WeChat), ChatFocus::NotRunning);
    }
}
