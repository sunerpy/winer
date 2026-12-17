//! What winer's windows above every other share: the match details panel (`details.rs`) and the
//! post-game report (`postgame.rs`). Each is built hidden, without a frame, a resize border or a
//! shadow, kept above the others, on the main window's browser process; built with
//! `focused(false)`, every `show()` is `ShowWindow(SW_SHOWNOACTIVATE)` and its page never takes the
//! focus as it loads (tauri 2.11.5, tao 0.35.3). One hidden window of winer's own owns them all,
//! which keeps them off the taskbar and out of Alt+Tab: tao gives every window without an owner
//! `WS_EX_APPWINDOW`, and rewrites the style at each show. Owned by the main window instead, they
//! would be taken off the top whenever the main window is (`hotkey::unpin`), and hidden while that
//! one is minimized.

use tauri::{Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder, window::Color};

use crate::window;

/// The main window's own background, painted before the page is.
pub(crate) const BACKGROUND: Color = Color(0x0b, 0x11, 0x18, 0xff);

/// An area of the screen in physical pixels: its edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Area {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

/// A window above every other, labelled `label`, loading `url`, `width` by `height` logical
/// pixels, owned by winer's hidden window: built hidden, and never activated as it shows.
pub(crate) fn builder<'a, R: Runtime, M: Manager<R>>(
    manager: &'a M,
    label: &str,
    url: &str,
    width: f64,
    height: f64,
) -> WebviewWindowBuilder<'a, R, M> {
    let builder = WebviewWindowBuilder::new(manager, label, WebviewUrl::App(url.into()))
        .title("winer")
        .inner_size(width, height)
        .visible(false)
        // Every show is SW_SHOWNOACTIVATE, and the page does not take the focus as it loads.
        .focused(false)
        .always_on_top(true)
        // Without it tao puts the window on the taskbar as it makes it.
        .skip_taskbar(true)
        .decorations(false)
        // Nor a resize border, whose drag would start a move loop that takes the focus.
        .resizable(false)
        .shadow(false)
        .background_color(BACKGROUND)
        // The same as the main window's: one browser process serves every WebView of winer's
        // own, and refuses one that asks for other arguments.
        .additional_browser_args(&window::browser_args_now());
    imp::owned(builder)
}

/// Puts `window` at the top of the windows kept above the others, without activating it or moving
/// its owner: tao sets the place once, as the window is made.
pub(crate) fn raise<R: Runtime>(window: &WebviewWindow<R>) {
    imp::raise(window);
}

#[cfg(windows)]
mod imp {
    #![allow(unsafe_code)]

    use std::{ptr::null, sync::OnceLock};

    use tauri::{Runtime, WebviewWindow, WebviewWindowBuilder};
    use tracing::warn;
    use windows_sys::Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
            SWP_NOSIZE, SetWindowPos, WS_EX_TOOLWINDOW, WS_POPUP,
        },
    };

    /// The windows' owner, made once and never shown, as a window handle's address: `None` when
    /// the system refused it.
    static OWNER: OnceLock<Option<usize>> = OnceLock::new();

    /// `builder` owned by a window of winer's own that is never shown. Main thread: the owner is
    /// that thread's, as the windows it owns are.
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
                warn!(error = %std::io::Error::last_os_error(), "winer's windows above the others have no owner");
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

    pub(super) fn raise<R: Runtime>(window: &WebviewWindow<R>) {
        if let Ok(hwnd) = window.hwnd() {
            // SAFETY: the window's own handle, alive while `window` is.
            unsafe {
                SetWindowPos(
                    hwnd.0,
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
}

#[cfg(not(windows))]
mod imp {
    use tauri::{Runtime, WebviewWindow, WebviewWindowBuilder};

    pub(super) fn owned<R: Runtime, M: tauri::Manager<R>>(
        builder: WebviewWindowBuilder<'_, R, M>,
    ) -> WebviewWindowBuilder<'_, R, M> {
        builder
    }

    pub(super) fn raise<R: Runtime>(_: &WebviewWindow<R>) {}
}
