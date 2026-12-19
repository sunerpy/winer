//! The desktop shell: one window, a tray icon, a global shortcut, the `lcu` asset protocol and the
//! commands the frontend calls. Everything about the League client itself lives in `winer-core`.

mod assets;
mod chat_apps;
mod commands;
mod details;
mod diagnostics;
mod elevation;
mod events;
mod game_chat;
mod game_keys;
mod hotkey;
mod logging;
mod overlay;
mod plugin_host;
mod postgame;
mod storage;
mod telemetry;
mod tray;
mod updater;
mod wegame;
mod window;

use std::{error::Error, path::PathBuf};

use tauri::{App, Manager};
use winer_core::{Service, bridge::Bridge};

/// The app's version, from the root package.json (`build.rs`).
pub(crate) const VERSION: &str = env!("WINER_VERSION");
/// The in-client plugin, embedded by `build.rs`.
pub(crate) const PLUGIN_BUNDLE: &str = include_str!(concat!(env!("OUT_DIR"), "/plugin.js"));
/// Pengu Loader's in-client DLL, which winer links into a client that has no loader yet
/// (`vendor/pengu-loader/README.md`).
pub(crate) const PENGU_CORE: &[u8] = include_bytes!("../../../vendor/pengu-loader/core.dll");
pub(crate) const PENGU_VERSION: &str = "1.1.6";
/// The release page the window may send the user to; the window never opens a URL it was given.
pub(crate) const RELEASES_URL: &str = "https://github.com/sunerpy/winer/releases";
/// winer's repository, where the Star invitation and 设置 › 关于 › 支持 winer send the user; the
/// window never opens a URL it was given.
pub(crate) const REPO_URL: &str = "https://github.com/sunerpy/winer";
/// The documentation's home; its pages are `DocsPage`'s.
pub(crate) const DOCS_URL: &str = "https://firlab.app/winer/";
/// The invitation to winer's QQ group (winer交流群, 群号 1109319256): the link its QR code holds,
/// which leads to QQ's share page for the group. Settings › About opens it; the window never
/// opens a URL it was given.
pub(crate) const COMMUNITY_URL: &str = "https://qm.qq.com/q/DV1thxtEWe";

pub(crate) struct Paths {
    pub log_dir: PathBuf,
    pub settings: PathBuf,
}

pub fn run() {
    elevation::wait_for_replaced_instance();
    // Autostart passes `--minimized`: come up in the tray, not in the user's face.
    let start_hidden = std::env::args().any(|arg| arg == "--minimized");
    let context = tauri::generate_context!();
    #[cfg(windows)]
    let context = {
        let mut context = context;
        updater::set_windows_install_mode(
            &mut context.config_mut().plugins,
            updater::windows_install_mode(tauri::utils::platform::bundle_type()),
        );
        context
    };
    tauri::Builder::default()
        // First, so a second launch hands over to the running one before anything else starts.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            window::show(app)
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(hotkey::on_shortcut)
                .build(),
        )
        .register_asynchronous_uri_scheme_protocol("lcu", assets::protocol)
        .invoke_handler(commands::handler())
        .on_window_event(window::on_event)
        .setup(move |app| setup(app, start_hidden))
        .build(context)
        .expect("winer failed to start")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // The usage statistics' `stop`, two seconds at most.
                telemetry::stop(app);
                // The history cache marks a clean end, so the next start does not look it over.
                if let Some(service) = app.try_state::<Service>() {
                    service.close_history_store();
                }
            }
        });
}

fn setup(app: &mut App, start_hidden: bool) -> Result<(), Box<dyn Error>> {
    let paths = Paths {
        log_dir: app.path().app_log_dir()?,
        settings: app.path().app_config_dir()?.join("settings.json"),
    };
    // Storage: the log within its limits (`logging.rs`), checked again once a day.
    let logs = logging::Logs::open(&paths.log_dir)?;
    app.manage(logging::init(&logs)?);
    logs.maintain();
    tracing::info!(
        version = VERSION,
        elevated = elevation::is_elevated(),
        "winer starting"
    );
    // Storage: what the last cleanup marked goes before the window's WebView starts (`storage.rs`).
    let local = app.path().app_local_data_dir()?;
    let storage = storage::Storage::new(
        logs,
        local.clone(),
        app.path().app_config_dir()?,
        std::env::temp_dir(),
    );
    storage.at_start();
    app.manage(storage);

    let service = Service::new(
        &paths.settings,
        tauri::async_runtime::handle().inner().clone(),
    );
    service.set_backup_dir(local.join(storage::BACKUPS));
    // The history cache (战绩缓存), on by default, in the local data with the backups: a copy of
    // the shard's data, never roamed.
    service.set_history_store(local.join(storage::HISTORY));
    // Before any WeGame window: the folders of logins that ended while WebView2 still held them
    // go, and with the experimental WeGame source off, its login too.
    wegame::at_start(&local, service.settings().experimental.wegame);
    // The experimental WeGame source reads its login from winer's own window (`wegame.rs`).
    service.set_wegame_session(std::sync::Arc::new(wegame::WebviewSession::new(
        app.handle().clone(),
    )));
    // The usage statistics (使用统计): in a build that sends, the install id beside the settings
    // and the one-time notice; a build without a server reads, writes and sends nothing.
    let telemetry = telemetry::Telemetry::new(
        telemetry::build_config(),
        &paths.settings.with_file_name(telemetry::FILE),
    );
    if telemetry.sends() {
        service.set_telemetry_notice(telemetry::NOTICE);
    }
    app.manage(telemetry);
    let bridge = tauri::async_runtime::block_on(Bridge::start(service.clone(), VERSION))?;
    app.manage(service.clone());
    app.manage(bridge.clone());
    app.manage(paths);
    app.manage(updater::Updater::new(
        service.settings().general.auto_update,
    ));
    app.manage(plugin_host::Host::new(local.join(storage::PENGU)));
    app.manage(hotkey::Hotkey::default());
    app.manage(details::Details::default());
    app.manage(postgame::PostGame::default());
    app.manage(wegame::Wegame::new(local.join(wegame::ROOT)));
    // On the main thread here, so it is registered before the window shows.
    hotkey::apply(app.handle(), service.settings().general.hotkey);
    // Callout: the shortcut that sends it, none by default.
    hotkey::apply_callout(app.handle(), service.settings().automation.callout.hotkey);
    // Quick chat: the two shortcuts that send a random line, the quick phrase's, each quick
    // message's and the post-game sentences', none by default.
    let settings = service.settings();
    hotkey::apply_comebacks(app.handle(), hotkey::ChatShortcuts::of(&settings));
    // Match details: its shortcut, heard in the game alone, none by default.
    hotkey::apply_details(app.handle(), settings.general.details_hotkey.clone());

    // Subscribed before the service starts: the core's events are not replayed, and the first
    // `Connected` is what sets up the loader and points the plugin at this session's bridge.
    events::forward(app.handle().clone(), service.clone(), bridge);
    service.start();
    window::create(app)?;
    // The experimental WeGame source, if it was left on: its window comes up hidden.
    wegame::follow(app.handle(), service.settings().experimental.wegame);
    tray::create(app.handle(), &service.settings())?;
    updater::check_in_background(app.handle().clone());
    telemetry::start(app.handle().clone());
    if !(start_hidden && service.settings().general.close_to_tray) {
        window::show(app.handle());
    }
    Ok(())
}
