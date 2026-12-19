//! Core events to the window, and the few things the shell does itself when they arrive.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter as _, Manager as _, Runtime};
use tokio::sync::broadcast::error::RecvError;
use tracing::{debug, info, warn};
use winer_core::{
    Service, Settings,
    bridge::Bridge,
    view::{CheckStatus, Connection, Event, NoticeKind, Patch},
};

use crate::{
    details, diagnostics, elevation, hotkey, plugin_host, postgame, tray, updater, wegame, window,
};

/// Every core [`Event`], unchanged.
pub(crate) const EVENT: &str = "winer://event";
/// The window missed events and must read the snapshot again.
pub(crate) const RESYNC: &str = "winer://resync";
/// A new [`winer_core::view::UpdateStatus`].
pub(crate) const UPDATE: &str = "winer://update";
/// A new [`winer_core::view::HotkeyStatus`].
pub(crate) const HOTKEY: &str = "winer://hotkey";
/// The [`winer_core::plugin::PluginStatus`] once the set-up on a client's connection is done: the
/// window read it as the connection came, possibly before the set-up ended.
pub(crate) const PLUGIN: &str = "winer://plugin";

/// Whether this run has told the window that another program launches the client.
static FOREIGN_TOLD: AtomicBool = AtomicBool::new(false);

/// A client back on another version than the last one seen gets the self-check once: an update is
/// when routes go missing and automation stops working. Failures are logged one by one and told in
/// one notice.
async fn self_check_after_update<R: Runtime>(
    app: &AppHandle<R>,
    service: &Service,
    bridge: &Bridge,
) {
    let version = match service.note_client_version().await {
        Ok(Some(version)) => version,
        Ok(None) => return,
        Err(error) => {
            debug!(%error, "the client's version was not read");
            return;
        }
    };
    let report = diagnostics::run(app, service, bridge).await;
    let failed: Vec<_> = report
        .checks
        .iter()
        .filter(|check| check.status == CheckStatus::Fail)
        .collect();
    for check in &failed {
        warn!(
            id = ?check.id,
            reason = ?check.reason,
            failure = ?check.failure,
            detail = ?check.detail,
            "self-check failed after the client updated"
        );
    }
    if failed.is_empty() {
        info!(%version, "self-check passed after the client updated");
    } else {
        service.report(NoticeKind::DiagnosticsFailed {
            version,
            failed: u32::try_from(failed.len()).unwrap_or(u32::MAX),
        });
    }
}

/// Whether `settings` have winer type into the game: the callout's shortcut, a random line's, a
/// quick message's or the post-game sentences', with typing into the game switched on beside it.
/// Without a shortcut, or with the switch off, nothing is typed, and champ select's chat needs no
/// rights.
fn types_in_game(settings: &Settings) -> bool {
    let (callout, comeback) = (&settings.automation.callout, &settings.comeback);
    let quick = comeback
        .messages
        .iter()
        .any(|message| message.hotkey.is_some());
    (callout.in_game && callout.hotkey.is_some())
        || (comeback.in_game
            && (comeback.hotkey.is_some()
                || comeback.all_hotkey.is_some()
                || quick
                || comeback.post_game.hotkey.is_some()))
}

/// Whether `settings` have winer hear a key meant for the game: match details' shortcut, which
/// only the game's keyboard hook hears.
fn hears_in_game(settings: &Settings) -> bool {
    settings.general.details_hotkey.is_some()
}

/// A game the client starts runs with the client's rights. The system drops every key a process
/// with fewer types into it (`game_chat`), and a keyboard hook of such a process hears none of the
/// keys meant for it (UIPI, after Microsoft's integrity mechanism design; measured only with winer
/// elevated). With typing into the game, or a key heard there, set up under `settings` and a
/// connected client that outranks winer, winer asks ahead of the game to restart elevated: once
/// per run, and a refusal is final, as for an elevated client.
fn elevate_for_the_game<R: Runtime>(app: &AppHandle<R>, service: &Service, settings: &Settings) {
    if elevation::asked() || !(types_in_game(settings) || hears_in_game(settings)) {
        return;
    }
    let Some(pid) = service.client_pid() else {
        return;
    };
    let (elevated, client) = (elevation::is_elevated(), elevation::token_of(pid));
    if elevation::outranks(elevated, client) {
        info!(
            ?client,
            "the client outranks winer, and so will the games it starts"
        );
        elevation::ask_once(app, "the game will run elevated");
    }
}

pub(crate) fn forward<R: Runtime>(app: AppHandle<R>, service: Service, bridge: Bridge) {
    let mut events = service.subscribe();
    tauri::async_runtime::spawn(async move {
        loop {
            match events.recv().await {
                Ok(event) => {
                    react(&app, &service, &bridge, &event);
                    if let Err(error) = app.emit(EVENT, &event) {
                        warn!(%error, "event not delivered to the window");
                    }
                }
                Err(RecvError::Lagged(missed)) => {
                    warn!(missed, "the window fell behind; asking it to resync");
                    // What the missed events would have set up follows the state as it is now:
                    // the shortcuts from the settings, the game's keyboard hook from the phase.
                    let settings = Event::Settings(Box::new(service.settings()));
                    react(&app, &service, &bridge, &settings);
                    hotkey::on_phase(&app, service.phase());
                    details::on_phase(&app, service.phase());
                    postgame::on_phase(&app, service.phase());
                    let _ = app.emit(RESYNC, ());
                }
                Err(RecvError::Closed) => break,
            }
        }
    });
}

fn react<R: Runtime>(app: &AppHandle<R>, service: &Service, bridge: &Bridge, event: &Event) {
    match event {
        // A client came up: set up the loader and the plugin, and point it at this session's
        // bridge. A loader linked just now, or a plugin written over the one the interface loaded,
        // starts with the client's interface, which is restarted for it once the client has
        // finished starting with the player idle (`plugin_host::start_loader`); otherwise it
        // starts with the client's next launch.
        // Only an administrator can create the link: without those rights winer restarts
        // elevated, as for an elevated client, and the elevated copy links on its connection.
        // It restarts elevated too when it is to type into the games of a client that outranks it.
        Event::Update(update)
            if matches!(
                update.patch,
                Patch::Connection(Connection::Connected { .. })
            ) =>
        {
            let (app, service, bridge) = (app.clone(), service.clone(), bridge.clone());
            tauri::async_runtime::spawn(async move {
                let outcome = {
                    let (app, service, bridge) = (app.clone(), service.clone(), bridge.clone());
                    tauri::async_runtime::spawn_blocking(move || {
                        let host = app.state::<plugin_host::Host>();
                        let outcome = plugin_host::refresh(&service, &bridge, &host);
                        let status = plugin_host::status(&service, &bridge, &host);
                        if let Err(error) = app.emit(PLUGIN, &status) {
                            warn!(%error, "the plugin's status did not reach the window");
                        }
                        outcome
                    })
                    .await
                    .unwrap_or_default()
                };
                if outcome.needs_elevation {
                    elevation::ask_once(&app, "only an administrator can link the loader");
                }
                elevate_for_the_game(&app, &service, &service.settings());
                // A loader linked just now, or a plugin written over the one the running interface
                // loaded: the interface starts again for it once the player is idle.
                if let Some(what) = outcome.reload_for() {
                    plugin_host::start_loader(&service, what);
                }
                if let Some(program) = outcome.foreign
                    && !FOREIGN_TOLD.swap(true, Ordering::Relaxed)
                {
                    service.report(NoticeKind::ForeignLoader {
                        program,
                        yielded: outcome.yielded,
                    });
                }
                self_check_after_update(&app, &service, &bridge).await;
            });
        }
        // The client runs elevated and winer does not: restart elevated rather than ask first.
        Event::Update(update)
            if matches!(update.patch, Patch::Connection(Connection::AccessDenied)) =>
        {
            elevation::ask_once(app, "the client runs elevated");
        }
        Event::Settings(settings) => {
            tray::sync(app, settings);
            hotkey::apply(app, settings.general.hotkey.clone());
            // Callout: its own shortcut.
            hotkey::apply_callout(app, settings.automation.callout.hotkey.clone());
            // Quick chat: its two random-line shortcuts, the quick phrase's, the messages' and the
            // post-game sentences'.
            hotkey::apply_comebacks(app, hotkey::ChatShortcuts::of(settings));
            // Match details: its shortcut, heard in the game, and its panel during one.
            hotkey::apply_details(app, settings.general.details_hotkey.clone());
            details::on_settings(app, settings);
            // 赛后战报: turned off, the report shown goes.
            postgame::on_settings(app, settings);
            // Typing into the game, set up just now while connected to a client that outranks
            // winer: its games will too.
            elevate_for_the_game(app, service, settings);
            // Updates on their own: turned on, winer looks at once.
            updater::follow(app, settings.general.auto_update);
            // The experimental WeGame source: its window as it comes on, everything gone as it goes
            // off (a restore of the settings, say; the settings page logs out first itself).
            wegame::follow(app, settings.experimental.wegame);
        }
        // Social: a click in the client asked for a player's history, which the window opens.
        Event::OpenHistory { .. } => window::show(app),
        // 赛后战报: the report of the game just ended is read; its window comes up.
        Event::PostGame { game_id } => postgame::on_report(app, *game_id),
        Event::Update(update) => {
            if let Patch::Phase(phase) = update.patch {
                hotkey::on_phase(app, phase);
                details::on_phase(app, phase);
                postgame::on_phase(app, phase);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_shortcut_with_typing_into_the_game_on_types_into_the_game() {
        let mut settings = Settings::default();
        assert!(!types_in_game(&settings), "nothing by default");
        settings.automation.callout.in_game = true;
        assert!(!types_in_game(&settings), "no shortcut to press");
        settings.automation.callout.hotkey = Some("Alt+3".into());
        assert!(types_in_game(&settings));

        let mut settings = Settings::default();
        settings.comeback.all_hotkey = Some("Alt+4".into());
        assert!(
            !types_in_game(&settings),
            "a comeback goes to champ select's chat only"
        );
        settings.comeback.in_game = true;
        assert!(types_in_game(&settings), "the all-chat shortcut alone");
        settings.comeback.all_hotkey = None;
        settings.comeback.hotkey = Some("Alt+5".into());
        assert!(types_in_game(&settings), "the team's alone");
        settings.comeback.hotkey = None;
        assert!(!types_in_game(&settings), "the switch without a shortcut");
        settings.comeback.messages = vec![winer_core::settings::QuickMessage {
            text: "集合".into(),
            hotkey: None,
            all: false,
        }];
        assert!(!types_in_game(&settings), "a message without a shortcut");
        settings.comeback.messages[0].hotkey = Some("Alt+1".into());
        assert!(types_in_game(&settings), "a quick message's shortcut alone");
        settings.comeback.in_game = false;
        assert!(!types_in_game(&settings), "and only with the switch on");

        // 赛后喊话 is typed into the game alone: its shortcut needs the rights a game started from
        // WeGame has, with the same switch on.
        let mut settings = Settings::default();
        settings.comeback.post_game.hotkey = Some("Ctrl+Alt+G".into());
        assert!(!types_in_game(&settings), "typing into the game off");
        settings.comeback.in_game = true;
        assert!(types_in_game(&settings), "the post-game shortcut alone");
    }

    #[test]
    fn match_details_hears_its_key_in_the_game_only_once_set() {
        let mut settings = Settings::default();
        assert!(!hears_in_game(&settings), "off by default");
        settings.general.details_hotkey = Some("Ctrl+Backquote".into());
        assert!(hears_in_game(&settings));
        assert!(!types_in_game(&settings), "it types nothing");
    }
}
