//! The main window: shown from anywhere, and hidden rather than closed while the tray holds the app.

use tauri::{App, AppHandle, Manager, Runtime, WebviewWindowBuilder, Window, WindowEvent};
use winer_core::Service;

pub(crate) const MAIN: &str = "main";

/// wry's own browser arguments, restated: passing any replaces them (`docs/platform-notes.md`).
const WRY_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";
/// The WebView's page cache at most (`--disk-cache-size`, one of WebView2's documented flags).
/// The window's own pages and pictures come through winer's protocols, which WebView2 does not
/// cache on disk (measured empty after a day of use), so this only bounds what anything else would
/// leave there.
pub(crate) const DISK_CACHE_BYTES: u64 = 32 * 1024 * 1024;

/// What the window's WebView starts with; a QA build adds the DevTools port.
fn browser_args(devtools_port: Option<&str>) -> String {
    let mut args = format!("{WRY_ARGS} --disk-cache-size={DISK_CACHE_BYTES}");
    if let Some(port) = devtools_port {
        args.push_str(&format!(" --remote-debugging-port={port}"));
    }
    args
}

/// What every WebView of this run starts with: the main window's and the match details panel's
/// (`details`) share one browser process, which refuses a WebView asking for other arguments
/// (`HRESULT_FROM_WIN32(ERROR_INVALID_STATE)`).
pub(crate) fn browser_args_now() -> String {
    #[allow(unused_mut)]
    let mut devtools_port = None::<String>;
    #[cfg(feature = "qa")]
    if let Ok(port) = std::env::var("WINER_DEVTOOLS_PORT") {
        devtools_port = Some(port);
    }
    browser_args(devtools_port.as_deref())
}

/// What the WeGame login window's WebView starts with (`wegame`): its folder is its own, so it has
/// a browser process of its own too, which never opens the QA build's DevTools port.
pub(crate) fn isolated_browser_args() -> String {
    browser_args(None)
}

/// Builds the main window from its `tauri.conf.json` entry (`create: false` there), so it can have
/// browser arguments the config cannot express.
pub(crate) fn create<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == MAIN)
        .cloned()
        .expect("tauri.conf.json declares the main window");
    #[cfg(feature = "qa")]
    if let Ok(port) = std::env::var("WINER_DEVTOOLS_PORT") {
        tracing::warn!(%port, "QA build: WebView2 DevTools port open");
    }
    WebviewWindowBuilder::from_config(app.handle(), &config)?
        .additional_browser_args(&browser_args_now())
        .build()
        .map(drop)
}

pub(crate) fn show<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// The windows a close asked of only hides, whatever the settings say: the match details panel
/// and the post-game report have no close button of the system's, and the WeGame login window's
/// close button keeps its page loaded, and the login with it. None of them ends winer.
fn hides_on_close(label: &str) -> bool {
    [
        crate::details::LABEL,
        crate::postgame::LABEL,
        crate::wegame::LABEL,
    ]
    .contains(&label)
}

/// The close button's contract: with "close to tray" on, the window hides and the process stays
/// (acceptance asserts `IsWindowVisible` going false with the process alive, not an exit). A close
/// asked of the windows of [`hides_on_close`] some other way (Alt+F4 on a report clicked) only
/// hides them; the report then goes as its page would have closed it.
pub(crate) fn on_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if hides_on_close(window.label()) {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = window.hide();
            if window.label() == crate::postgame::LABEL {
                crate::postgame::close(window.app_handle(), None);
            }
        }
        return;
    }
    if let WindowEvent::CloseRequested { api, .. } = event {
        let close_to_tray = window
            .app_handle()
            .try_state::<Service>()
            .is_none_or(|service| service.settings().general.close_to_tray);
        if close_to_tray {
            api.prevent_close();
            // Hidden, it is no longer above the game the hotkey pinned it over.
            crate::hotkey::unpin(window.app_handle());
            let _ = window.hide();
        } else {
            window.app_handle().exit(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_webview_starts_with_wrys_arguments_and_a_bounded_page_cache() {
        assert_eq!(
            browser_args(None),
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
             --disk-cache-size=33554432"
        );
        assert_eq!(
            browser_args(Some("9333")),
            format!("{} --remote-debugging-port=9333", browser_args(None))
        );
        assert!(
            !isolated_browser_args().contains("remote-debugging"),
            "the WeGame window never opens the DevTools port"
        );
    }

    #[test]
    fn a_close_asked_of_the_panel_the_report_or_the_wegame_window_only_hides_it() {
        for label in ["details", "postgame", "wegame"] {
            assert!(hides_on_close(label), "{label}");
        }
        assert!(
            !hides_on_close(MAIN),
            "the main window follows close to tray"
        );
    }
}
