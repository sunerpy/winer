//! The command surface the window calls. Every command is `async`: a synchronous Tauri command
//! runs on the main thread and freezes the webview while it works. File work goes to the
//! blocking pool on top of that.

use tauri::{AppHandle, Manager, Runtime, ipc::Invoke};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_opener::{Opener, OpenerExt as _};
use winer_core::{
    CoreError, Service, Settings,
    ability::{AbilityMode, AbilityView},
    backup::{BackupChannel, BackupInfo},
    bridge::Bridge,
    builds::{Build, RunePage},
    export::{self, ExportFormat},
    loadout::{
        LoadoutAction, LoadoutDone, LoadoutSummary, LoadoutTarget, PageOutcome, PresetKey,
        SavedSetup, SetupUpdate,
    },
    notes::{NoteEntry, NoteExport, NoteImport, NoteTag, NotesStatus, PlayerNote},
    onboarding::{ManifestEntry, OnboardingView, StarMoment},
    plugin::PluginStatus,
    profile::{ChallengeProfile, Crest, CrestChange, IconChange, SkinChoice},
    rating::Role,
    rewards::{ClaimReport, GrantChoice, RewardsView},
    settings::{Audience, CalloutRule, General, Language, Mode},
    view::{
        AppInfo, AugmentDetail, CleanupReport, ComebackLibrary, ComebackLibraryLines,
        ComebackLibrarySaved, DiagnosticsReport, ErrorCode, GameData, HistorySource,
        HistoryStoreReport, HistoryTrim, HotkeyStatus, IpcError, MatchDetail, MatchPage,
        OfflineHistory, PlayerProfile, PlayerStanding, PlayerSummary, Position, PostGameView,
        Presence, RiotId, Snapshot, StorageReport, StoredPlayer, TelemetryStatus, UpdateStatus,
    },
};

use crate::{
    COMMUNITY_URL, Paths, RELEASES_URL, REPO_URL, VERSION,
    chat_apps::{self, ChatApp, ChatFocus},
    diagnostics, elevation, hotkey, plugin_host, postgame,
    storage::Storage,
    telemetry::{Facts, Telemetry},
    updater, wegame,
};

type Result<T> = std::result::Result<T, IpcError>;

pub(crate) fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        get_snapshot,
        get_settings,
        set_settings,
        get_game_data,
        get_match_history,
        get_stored_history,
        get_match_detail,
        get_augment_details,
        find_player,
        get_player_regions,
        get_player_summary,
        get_presence,
        set_availability,
        apply_mobile_message,
        set_status_message,
        restart_client_ui,
        send_callout,
        preview_callout,
        bench_swap,
        reroll,
        get_plugin_status,
        enable_plugin,
        disable_plugin,
        get_app_info,
        relaunch_elevated,
        reveal_logs,
        run_diagnostics,
        // Storage: what winer keeps, and the cleanup.
        get_storage,
        clear_caches,
        // The history cache (战绩缓存): within a lower cap, cleared, and what it shows offline.
        trim_history_store,
        clear_history_store,
        get_offline_history,
        find_stored_player,
        get_autostart,
        set_autostart,
        get_update_status,
        check_update,
        install_update,
        open_releases,
        open_docs,
        // The QQ group, from Settings › About.
        open_community,
        // The new-features introduction, the 开始使用 card, the Star invitation and the WeChat
        // card.
        get_onboarding,
        mark_whats_new_seen,
        dismiss_welcome,
        record_star_prompt,
        open_repo,
        record_wechat_prompt,
        wechat_followed,
        // 使用统计: its one-time notice and 设置 › 关于's read-only rows.
        mark_telemetry_notice_seen,
        telemetry_status,
        // The profile tools on the Tools page.
        get_skins,
        get_profile_background,
        set_profile_background,
        get_challenge_profile,
        set_challenge_profile,
        use_default_icon,
        set_icon,
        use_plain_crest,
        set_crest,
        // Rewards the client holds for the player.
        get_pending_rewards,
        claim_rewards,
        get_game_settings_backups,
        create_game_settings_backup,
        restore_game_settings_backup,
        delete_game_settings_backup,
        import_game_settings_backup,
        reveal_game_settings_backup,
        // Social.
        get_hotkey_status,
        suspend_hotkey,
        // Runes, spells, builds and item sets.
        get_build,
        apply_runes,
        apply_spells,
        write_item_set,
        clear_item_sets,
        get_loadout_summary,
        clear_loadouts,
        clear_loadout_presets,
        loadout_action,
        // The 我的方案 dialog (自动化 › 符文与召唤师技能 › 管理).
        list_loadout_presets,
        delete_loadout_preset,
        copy_loadout_preset,
        set_loadout_preset_spells,
        update_loadout_preset,
        // The callout typed into the game's chat.
        preview_game_callout,
        // The Phrases page's quick phrases (快捷语) and the Comebacks page's downloaded library.
        send_phrase,
        comeback_library,
        comeback_library_lines,
        edit_comeback_library,
        download_comeback_library,
        remove_comeback_library,
        // History.
        get_player_standing,
        // The ability card (能力评价) on the Overview and History pages.
        get_ability,
        // The user's notes on other players; the 玩家标记 page lists, clears, exports and imports
        // them.
        get_player_note,
        set_player_note,
        list_player_notes,
        delete_player_note,
        get_player_notes_status,
        clear_player_notes,
        export_player_notes,
        import_player_notes,
        // History: the games as a file.
        save_export,
        // A player's record that failed to load, asked for again.
        retry_player,
        // History: the refresh button, the player's newest games and record read again.
        refresh_player,
        // A share card pasted into WeChat or QQ: the apps running, and one brought to the front.
        get_chat_apps,
        focus_chat_app,
        // 赛后战报: the report of the game just ended, its window's showing and close, its 更多,
        // and its shares counted in the main window.
        get_post_game,
        post_game_drawn,
        close_post_game,
        open_post_game_share,
        note_shared,
        // A QA build's report of any game, without playing one.
        #[cfg(feature = "qa")]
        qa_post_game,
        // The experimental WeGame source's login window.
        wegame_login,
        wegame_logout,
    ]
}

fn service<R: Runtime>(app: &AppHandle<R>) -> Service {
    app.state::<Service>().inner().clone()
}

fn internal(error: impl std::fmt::Display) -> IpcError {
    IpcError {
        code: ErrorCode::Internal,
        message: error.to_string(),
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::result::Result<T, CoreError> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(internal)?
        .map_err(IpcError::from)
}

#[tauri::command]
async fn get_snapshot<R: Runtime>(app: AppHandle<R>) -> Result<Snapshot> {
    Ok(service(&app).snapshot())
}

#[tauri::command]
async fn get_settings<R: Runtime>(app: AppHandle<R>) -> Result<Settings> {
    Ok(service(&app).settings())
}

#[tauri::command]
async fn set_settings<R: Runtime>(app: AppHandle<R>, settings: Settings) -> Result<Settings> {
    let service = service(&app);
    blocking(move || service.set_settings(settings)).await
}

#[tauri::command]
async fn get_game_data<R: Runtime>(app: AppHandle<R>) -> Result<Option<GameData>> {
    Ok(service(&app).game_data().map(|data| (*data).clone()))
}

#[tauri::command]
async fn get_match_history<R: Runtime>(
    app: AppHandle<R>,
    puuid: String,
    begin: u32,
    count: u32,
    platform_id: Option<String>,
) -> Result<MatchPage> {
    let service = service(&app);
    Ok(match service.other_region(platform_id.as_deref()).await {
        Some(platform) => {
            service
                .match_history_in(&puuid, begin, count, &platform)
                .await?
        }
        None => service.match_history(&puuid, begin, count).await?,
    })
}

/// The newest page of a player the history cache keeps, from it alone and at once: the History
/// page's first sight of them, read again after as any list drawn from a cache is. `checkedAt` is
/// null for a player not kept, and for another region's, which is read as it always is.
#[tauri::command]
async fn get_stored_history<R: Runtime>(
    app: AppHandle<R>,
    puuid: String,
    platform_id: Option<String>,
) -> Result<MatchPage> {
    let service = service(&app);
    Ok(match service.other_region(platform_id.as_deref()).await {
        Some(_) => MatchPage {
            puuid,
            begin: 0,
            next: 0,
            games: Vec::new(),
            has_more: true,
            source: HistorySource::Server,
            checked_at: None,
            unconfirmed: false,
            partial: false,
        },
        None => service.match_history_as(&puuid, 0, 50, true).await?,
    })
}

#[tauri::command]
async fn get_match_detail<R: Runtime>(
    app: AppHandle<R>,
    game_id: i64,
    platform_id: Option<String>,
) -> Result<MatchDetail> {
    let service = service(&app);
    Ok(match service.other_region(platform_id.as_deref()).await {
        Some(platform) => service.match_detail_in(game_id, &platform).await?,
        None => service.match_detail(game_id).await?,
    })
}

/// What each Hextech ARAM augment does (ARAM.GG), empty while the user has switched it off.
#[tauri::command]
async fn get_augment_details<R: Runtime>(app: AppHandle<R>) -> Result<Vec<AugmentDetail>> {
    Ok((*service(&app).augment_details().await?).clone())
}

#[tauri::command]
async fn find_player<R: Runtime>(
    app: AppHandle<R>,
    riot_id: String,
    platform_id: Option<String>,
) -> Result<PlayerProfile> {
    let service = service(&app);
    Ok(match platform_id.as_deref() {
        // No shard named: the connected one first, then wherever the account plays.
        None => service.find_player_anywhere(&riot_id).await?,
        Some(platform) => match service.other_region(Some(platform)).await {
            Some(platform) => service.find_player_in(&riot_id, &platform).await?,
            None => service.find_player(&riot_id).await?,
        },
    })
}

/// The other shards holding a full Riot ID's account, for a player found on the connected one.
#[tauri::command]
async fn get_player_regions<R: Runtime>(app: AppHandle<R>, riot_id: String) -> Result<Vec<String>> {
    Ok(service(&app).player_regions(&riot_id).await?)
}

#[tauri::command]
async fn get_player_summary<R: Runtime>(
    app: AppHandle<R>,
    puuid: String,
    platform_id: Option<String>,
) -> Result<PlayerSummary> {
    let service = service(&app);
    Ok(match service.other_region(platform_id.as_deref()).await {
        Some(platform) => service.player_summary_in(&puuid, &platform).await?,
        None => service.player_summary(&puuid).await?,
    })
}

/// The ability card (能力评价) of a player: their newest games of `mode` (the tab of their newest
/// game where none is named), as `role` played them (the role they played most there for none), in
/// the region the history is shown from.
#[tauri::command]
async fn get_ability<R: Runtime>(
    app: AppHandle<R>,
    puuid: String,
    mode: Option<AbilityMode>,
    role: Option<Role>,
    platform_id: Option<String>,
) -> Result<AbilityView> {
    let service = service(&app);
    Ok(match service.other_region(platform_id.as_deref()).await {
        Some(platform) => service.ability_in(&puuid, mode, role, &platform).await?,
        None => service.ability(&puuid, mode, role).await?,
    })
}

#[tauri::command]
async fn get_presence<R: Runtime>(app: AppHandle<R>) -> Result<Presence> {
    Ok(service(&app).presence().await?)
}

/// Returns the presence afterwards: with the mobile message on, the status message follows.
#[tauri::command]
async fn set_availability<R: Runtime>(app: AppHandle<R>, availability: String) -> Result<Presence> {
    Ok(service(&app).set_availability(&availability).await?)
}

/// Puts up or takes down the mobile state's message as the switch now says; returns the presence.
#[tauri::command]
async fn apply_mobile_message<R: Runtime>(app: AppHandle<R>) -> Result<Presence> {
    Ok(service(&app).apply_mobile_message().await?)
}

#[tauri::command]
async fn set_status_message<R: Runtime>(app: AppHandle<R>, message: String) -> Result<()> {
    Ok(service(&app).set_status_message(&message).await?)
}

#[tauri::command]
async fn restart_client_ui<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    Ok(service(&app).restart_client_ui().await?)
}

/// The champ-select callout, to `audience` or the configured one; returns the lines sent.
#[tauri::command]
async fn send_callout<R: Runtime>(app: AppHandle<R>, audience: Option<Audience>) -> Result<u32> {
    Ok(service(&app).send_callout(audience).await?)
}

/// What `rule` would send under `general`, shown with the user's own form; for the settings page.
#[tauri::command]
async fn preview_callout<R: Runtime>(
    app: AppHandle<R>,
    rule: CalloutRule,
    general: General,
) -> Result<Vec<String>> {
    Ok(service(&app).preview_callout(&rule, &general).await?)
}

#[tauri::command]
async fn bench_swap<R: Runtime>(app: AppHandle<R>, champion_id: i64) -> Result<()> {
    Ok(service(&app).bench_swap(champion_id).await?)
}

#[tauri::command]
async fn reroll<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    Ok(service(&app).reroll().await?)
}

#[tauri::command]
async fn get_plugin_status<R: Runtime>(app: AppHandle<R>) -> Result<PluginStatus> {
    let (service, bridge) = (service(&app), app.state::<Bridge>().inner().clone());
    blocking(move || {
        Ok(plugin_host::status(
            &service,
            &bridge,
            &app.state::<plugin_host::Host>(),
        ))
    })
    .await
}

/// Turns the in-client features on. A loader linked just now starts with the client's interface,
/// which is restarted for it in the background once the client has finished starting with the
/// player idle (`plugin_host::start_loader`). A link only an administrator may create restarts
/// winer elevated, once per run; the status returned says so meanwhile.
#[tauri::command]
async fn enable_plugin<R: Runtime>(app: AppHandle<R>) -> Result<PluginStatus> {
    let (service, bridge) = (service(&app), app.state::<Bridge>().inner().clone());
    let (status, outcome) = {
        let (app, service) = (app.clone(), service.clone());
        blocking(move || plugin_host::enable(&service, &bridge, &app.state::<plugin_host::Host>()))
            .await?
    };
    if outcome.needs_elevation {
        elevation::ask_once(&app, "only an administrator can link the loader");
    }
    if let Some(what) = outcome.reload_for() {
        plugin_host::start_loader(&service, what);
    }
    Ok(status)
}

/// The self-check (`diagnostics`): reads only, and each check gives up after a few seconds.
#[tauri::command]
async fn run_diagnostics<R: Runtime>(app: AppHandle<R>) -> Result<DiagnosticsReport> {
    let (service, bridge) = (service(&app), app.state::<Bridge>().inner().clone());
    Ok(diagnostics::run(&app, &service, &bridge).await)
}

#[tauri::command]
async fn disable_plugin<R: Runtime>(app: AppHandle<R>) -> Result<PluginStatus> {
    let (service, bridge) = (service(&app), app.state::<Bridge>().inner().clone());
    blocking(move || plugin_host::disable(&service, &bridge, &app.state::<plugin_host::Host>()))
        .await
}

#[tauri::command]
async fn get_app_info<R: Runtime>(app: AppHandle<R>) -> Result<AppInfo> {
    let paths = app.state::<Paths>();
    Ok(AppInfo {
        version: VERSION.into(),
        elevated: elevation::is_elevated(),
        log_dir: paths.log_dir.display().to_string(),
        settings_path: paths.settings.display().to_string(),
        notices: include_str!("../../../THIRD_PARTY_NOTICES.md").into(),
    })
}

/// Restarts winer elevated. The current process exits once the user has agreed.
#[tauri::command]
async fn relaunch_elevated<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    tauri::async_runtime::spawn_blocking(elevation::relaunch_elevated)
        .await
        .map_err(internal)?
        .map_err(|error| IpcError {
            code: ErrorCode::Invalid,
            message: error.to_string(),
        })?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn reveal_logs<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    let dir = app.state::<Paths>().log_dir.clone();
    app.opener().reveal_item_in_dir(dir).map_err(internal)
}

// ---- Storage: what winer keeps, and the cleanup ----

/// What winer keeps on disk and in memory, and the limits it keeps each to.
#[tauri::command]
async fn get_storage<R: Runtime>(app: AppHandle<R>) -> Result<StorageReport> {
    let (storage, service) = (app.state::<Storage>().inner().clone(), service(&app));
    blocking(move || Ok(storage.report(&service))).await
}

/// Removes the old logs, the spent update installers and what is cached in memory, and clears the
/// WebView's caches at the next start. Returns what went.
#[tauri::command]
async fn clear_caches<R: Runtime>(app: AppHandle<R>) -> Result<CleanupReport> {
    let (storage, service) = (app.state::<Storage>().inner().clone(), service(&app));
    blocking(move || Ok(storage.clean(&service)?)).await
}

/// Brings the history cache within the cap the settings hold now, a lower one just chosen. Returns
/// what went.
#[tauri::command]
async fn trim_history_store<R: Runtime>(app: AppHandle<R>) -> Result<HistoryTrim> {
    let service = service(&app);
    blocking(move || Ok(service.trim_history_store())).await
}

/// 清除战绩缓存: everything the history cache holds, one's own games too.
#[tauri::command]
async fn clear_history_store<R: Runtime>(app: AppHandle<R>) -> Result<HistoryStoreReport> {
    let service = service(&app);
    blocking(move || {
        service.clear_history_store();
        Ok(service.history_store_report())
    })
    .await
}

/// With no client: the account last connected and the players the history cache kept most
/// recently shown; `null` while a client is connected or nothing is kept.
#[tauri::command]
async fn get_offline_history<R: Runtime>(app: AppHandle<R>) -> Result<Option<OfflineHistory>> {
    Ok(service(&app).offline_overview().await)
}

/// With no client: the player kept under `riotId`, as last read.
#[tauri::command]
async fn find_stored_player<R: Runtime>(
    app: AppHandle<R>,
    riot_id: String,
) -> Result<StoredPlayer> {
    Ok(service(&app).find_stored_player(&riot_id).await?)
}

/// 登录 WeGame: WeGame's 战绩 page in winer's own window, for the user to log in with QQ's or
/// WeChat's code; the window hides once the login is confirmed.
#[tauri::command]
async fn wegame_login<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    wegame::log_in(&app).await.map_err(internal)
}

/// 退出登录: the requests stop and the window's login data goes. Answers whether it is gone; still
/// held by WebView2 after ten seconds, it goes at a later start and is never opened again.
#[tauri::command]
async fn wegame_logout<R: Runtime>(app: AppHandle<R>) -> Result<bool> {
    let removed = wegame::log_out(&app).await;
    // With the feature still on, logged out; turned off, the status stays away.
    service(&app).set_wegame_status(winer_core::view::WegameStatus::LoggedOut);
    Ok(removed)
}

#[tauri::command]
async fn get_autostart<R: Runtime>(app: AppHandle<R>) -> Result<bool> {
    app.autolaunch().is_enabled().map_err(internal)
}

#[tauri::command]
async fn set_autostart<R: Runtime>(app: AppHandle<R>, enabled: bool) -> Result<bool> {
    let autolaunch = app.autolaunch();
    if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    }
    .map_err(internal)?;
    autolaunch.is_enabled().map_err(internal)
}

#[tauri::command]
async fn get_update_status<R: Runtime>(app: AppHandle<R>) -> Result<UpdateStatus> {
    Ok(app.state::<updater::Updater>().status())
}

#[tauri::command]
async fn check_update<R: Runtime>(app: AppHandle<R>) -> Result<UpdateStatus> {
    updater::check(&app).await
}

#[tauri::command]
async fn install_update<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    updater::install(&app).await
}

/// Opens one of winer's fixed pages in the browser: the window names a command, never a URL. An
/// app without the opener (a test's) answers an error instead.
fn open_fixed<R: Runtime>(app: &AppHandle<R>, url: &'static str) -> Result<()> {
    app.try_state::<Opener<R>>()
        .ok_or_else(|| internal("the opener is not running"))?
        .open_url(url, None::<&str>)
        .map_err(internal)
}

/// Opens the release page. The URL is built here: the window never opens one it was handed.
#[tauri::command]
async fn open_releases<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    open_fixed(&app, RELEASES_URL)
}

/// Opens the invitation to winer's QQ group (`COMMUNITY_URL`), as the release page opens: the URL
/// is fixed here.
#[tauri::command]
async fn open_community<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    open_fixed(&app, COMMUNITY_URL)
}

/// The onboarding record as the window shows it, for this version and the manifests the window
/// bundles (`winer_core::onboarding`). A new install's version, and a version of fixes alone, are
/// recorded as seen here.
#[tauri::command]
async fn get_onboarding<R: Runtime>(
    app: AppHandle<R>,
    manifests: Vec<ManifestEntry>,
) -> Result<OnboardingView> {
    let service = service(&app);
    blocking(move || Ok(service.onboarding(VERSION, &manifests))).await
}

/// The automatic introduction of this version opened: it is seen.
#[tauri::command]
async fn mark_whats_new_seen<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    let service = service(&app);
    blocking(move || {
        service.mark_whats_new_seen(VERSION);
        Ok(())
    })
    .await
}

/// The overview's 开始使用 card closed with its ✕.
#[tauri::command]
async fn dismiss_welcome<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    let service = service(&app);
    blocking(move || {
        service.dismiss_welcome();
        Ok(())
    })
    .await
}

/// A Star prompt for `moment` is about to show: whether its caps allow it now (it is then recorded
/// as shown, whatever the answer).
#[tauri::command]
async fn record_star_prompt<R: Runtime>(app: AppHandle<R>, moment: StarMoment) -> Result<bool> {
    let service = service(&app);
    blocking(move || Ok(service.ask_star(VERSION, moment))).await
}

/// The WeChat card (关注 winer 的公众号) is about to show: whether its caps allow it now for this
/// version (it is then recorded as shown, whatever the answer). 设置 › 关于's QR code never asks.
#[tauri::command]
async fn record_wechat_prompt<R: Runtime>(app: AppHandle<R>) -> Result<bool> {
    let service = service(&app);
    blocking(move || Ok(service.ask_wechat(VERSION))).await
}

/// 已关注, as the user says it: the WeChat card never comes again. winer cannot check it.
#[tauri::command]
async fn wechat_followed<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    let service = service(&app);
    blocking(move || {
        service.wechat_followed();
        Ok(())
    })
    .await
}

/// The usage statistics' one-time notice showed: it is seen, however it was closed.
#[tauri::command]
async fn mark_telemetry_notice_seen<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    let service = service(&app);
    blocking(move || {
        service.mark_telemetry_notice_seen();
        Ok(())
    })
    .await
}

/// 设置 › 关于 › 使用统计, read-only: where the reports go, the install id, the last one sent and
/// the next one byte for byte. A build without a server answers with nothing but that.
#[tauri::command]
async fn telemetry_status<R: Runtime>(app: AppHandle<R>) -> Result<TelemetryStatus> {
    let facts = Facts::of(&service(&app));
    Ok(app.state::<Telemetry>().status(facts))
}

/// Opens winer's repository for a Star, as the release page opens: the URL is fixed here. Opened,
/// it counts as clicked and no prompt comes again; a browser that did not open counts nothing.
#[tauri::command]
async fn open_repo<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    open_fixed(&app, REPO_URL)?;
    let service = service(&app);
    blocking(move || {
        service.star_opened();
        Ok(())
    })
    .await
}

/// A page of the documentation the window may open; it names a page, never a URL.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum DocsPage {
    Home,
    Rating,
    /// The overview's 开始使用 card: the quick start.
    QuickStart,
    /// 数据与隐私, from the usage statistics' notice and 设置 › 关于 › 使用统计.
    Privacy,
}

impl DocsPage {
    /// Chinese is the site's root, English sits under `en/`; the site has clean URLs, so a page
    /// is `rating`, not `rating/`.
    fn url(self, language: Language) -> String {
        let root = match language {
            Language::ZhCn => crate::DOCS_URL.to_owned(),
            Language::En => format!("{}en/", crate::DOCS_URL),
        };
        match self {
            Self::Home => root,
            Self::Rating => format!("{root}rating"),
            Self::QuickStart => format!("{root}guide/quick-start"),
            Self::Privacy => format!("{root}privacy"),
        }
    }
}

#[tauri::command]
async fn open_docs<R: Runtime>(app: AppHandle<R>, page: DocsPage) -> Result<()> {
    let language = service(&app).settings().general.language;
    app.opener()
        .open_url(page.url(language), None::<&str>)
        .map_err(internal)
}

/// Every skin of every champion, owned or not, for the profile background picker.
#[tauri::command]
async fn get_skins<R: Runtime>(app: AppHandle<R>) -> Result<Vec<SkinChoice>> {
    Ok(service(&app).skins().await?)
}

#[tauri::command]
async fn get_profile_background<R: Runtime>(app: AppHandle<R>) -> Result<Option<i64>> {
    Ok(service(&app).profile_background().await?)
}

/// Returns the background the client reports afterwards, which is the old one if it refused.
#[tauri::command]
async fn set_profile_background<R: Runtime>(
    app: AppHandle<R>,
    skin_id: i64,
) -> Result<Option<i64>> {
    Ok(service(&app).set_profile_background(skin_id).await?)
}

#[tauri::command]
async fn get_challenge_profile<R: Runtime>(app: AppHandle<R>) -> Result<ChallengeProfile> {
    Ok(service(&app).challenge_profile().await?)
}

/// The tokens in slot order, the title and the banner (empty for the default; `None` leaves it);
/// returns what the client reports afterwards.
#[tauri::command]
async fn set_challenge_profile<R: Runtime>(
    app: AppHandle<R>,
    challenge_ids: Vec<i64>,
    title_id: Option<i64>,
    banner_id: Option<String>,
) -> Result<ChallengeProfile> {
    Ok(service(&app)
        .set_challenge_profile(challenge_ids, title_id, banner_id)
        .await?)
}

/// Answers the icon before and the one the client shows afterwards.
#[tauri::command]
async fn use_default_icon<R: Runtime>(app: AppHandle<R>) -> Result<IconChange> {
    Ok(service(&app).use_default_icon().await?)
}

/// Puts an icon back, as the undo of [`use_default_icon`].
#[tauri::command]
async fn set_icon<R: Runtime>(app: AppHandle<R>, icon: i64) -> Result<IconChange> {
    Ok(service(&app).set_icon(icon).await?)
}

/// Answers the border before and the one the client reads back afterwards.
#[tauri::command]
async fn use_plain_crest<R: Runtime>(app: AppHandle<R>) -> Result<CrestChange> {
    Ok(service(&app).use_plain_crest().await?)
}

/// Puts a border back, as the undo of [`use_plain_crest`].
#[tauri::command]
async fn set_crest<R: Runtime>(app: AppHandle<R>, crest: Crest) -> Result<CrestChange> {
    Ok(service(&app).set_crest(crest).await?)
}

#[tauri::command]
async fn get_pending_rewards<R: Runtime>(app: AppHandle<R>) -> Result<RewardsView> {
    Ok(service(&app).pending_rewards().await?)
}

/// Claims every grant with nothing to choose and each of `choices`; refused from the queue to the
/// end of a game.
#[tauri::command]
async fn claim_rewards<R: Runtime>(
    app: AppHandle<R>,
    choices: Vec<GrantChoice>,
) -> Result<ClaimReport> {
    Ok(service(&app).claim_rewards(choices).await?)
}

#[tauri::command]
async fn get_game_settings_backups<R: Runtime>(app: AppHandle<R>) -> Result<Vec<BackupInfo>> {
    let service = service(&app);
    blocking(move || service.game_settings_backups()).await
}

#[tauri::command]
async fn create_game_settings_backup<R: Runtime>(app: AppHandle<R>) -> Result<BackupInfo> {
    Ok(service(&app).back_up_game_settings().await?)
}

/// Refused with `busy` outside the lobby and the home screen.
#[tauri::command]
async fn restore_game_settings_backup<R: Runtime>(
    app: AppHandle<R>,
    id: i64,
    channels: Vec<BackupChannel>,
) -> Result<()> {
    Ok(service(&app).restore_game_settings(id, channels).await?)
}

#[tauri::command]
async fn delete_game_settings_backup<R: Runtime>(app: AppHandle<R>, id: i64) -> Result<()> {
    let service = service(&app);
    blocking(move || service.delete_game_settings_backup(id)).await
}

/// A backup file the user picked in the window, as text.
#[tauri::command]
async fn import_game_settings_backup<R: Runtime>(
    app: AppHandle<R>,
    text: String,
) -> Result<BackupInfo> {
    let service = service(&app);
    blocking(move || service.import_game_settings_backup(&text)).await
}

/// Shows a backup's file in the file manager, so it can be copied elsewhere. The window names a
/// backup, never a path.
#[tauri::command]
async fn reveal_game_settings_backup<R: Runtime>(app: AppHandle<R>, id: i64) -> Result<()> {
    let service = service(&app);
    let path = blocking(move || service.game_settings_backup_path(id)).await?;
    app.opener().reveal_item_in_dir(path).map_err(internal)
}

// ---- Social ----

/// The global shortcut as the system holds it; changes arrive as `winer://hotkey` events.
#[tauri::command]
async fn get_hotkey_status<R: Runtime>(app: AppHandle<R>) -> Result<HotkeyStatus> {
    Ok(hotkey::status(&app))
}

/// Lets the shortcut go while the settings record a new combination (`true`), and takes back the
/// one the settings name (`false`).
#[tauri::command]
async fn suspend_hotkey<R: Runtime>(app: AppHandle<R>, suspended: bool) -> Result<HotkeyStatus> {
    Ok(hotkey::suspend(&app, suspended).await)
}

// Runes, spells, builds and item sets.

/// What players take on `champion_id` in a game of `mode` (and `lane`, on the Rift), from public
/// statistics; for the build panel.
#[tauri::command]
async fn get_build<R: Runtime>(
    app: AppHandle<R>,
    champion_id: i64,
    mode: Mode,
    lane: Option<Position>,
) -> Result<Build> {
    Ok(service(&app).build(champion_id, mode, lane).await?)
}

/// Writes `page` to winer's own rune page, named after `champion_id`, and makes it current.
#[tauri::command]
async fn apply_runes<R: Runtime>(
    app: AppHandle<R>,
    champion_id: i64,
    page: RunePage,
) -> Result<PageOutcome> {
    Ok(service(&app).apply_runes(champion_id, page).await?)
}

/// Takes `spells` in the champ select under way.
#[tauri::command]
async fn apply_spells<R: Runtime>(app: AppHandle<R>, spells: [i64; 2]) -> Result<()> {
    Ok(service(&app).apply_spells(spells).await?)
}

/// Writes winer's item set for the champion and kind of game into the client.
#[tauri::command]
async fn write_item_set<R: Runtime>(
    app: AppHandle<R>,
    champion_id: i64,
    mode: Mode,
    lane: Option<Position>,
) -> Result<()> {
    Ok(service(&app)
        .write_item_set(champion_id, mode, lane)
        .await?)
}

/// Takes winer's item sets, and only those, out of the client; returns how many went.
#[tauri::command]
async fn clear_item_sets<R: Runtime>(app: AppHandle<R>) -> Result<u32> {
    Ok(service(&app).clear_item_sets().await?)
}

/// The user's own setups, and the setups winer up to 0.0.24 remembered by itself.
#[tauri::command]
async fn get_loadout_summary<R: Runtime>(app: AppHandle<R>) -> Result<LoadoutSummary> {
    let service = service(&app);
    blocking(move || Ok(service.loadout_summary())).await
}

/// Deletes the setups winer up to 0.0.24 remembered by itself (`loadouts.json`).
#[tauri::command]
async fn clear_loadouts<R: Runtime>(app: AppHandle<R>) -> Result<LoadoutSummary> {
    let service = service(&app);
    blocking(move || service.clear_loadouts()).await
}

/// Forgets every setup of the user's own (我的方案).
#[tauri::command]
async fn clear_loadout_presets<R: Runtime>(app: AppHandle<R>) -> Result<LoadoutSummary> {
    let service = service(&app);
    blocking(move || service.clear_loadout_presets()).await
}

/// A request of the build panel's on champ select's runes and spells, on the view `target` names:
/// refused as `stale` once that view has changed.
#[tauri::command]
async fn loadout_action<R: Runtime>(
    app: AppHandle<R>,
    target: LoadoutTarget,
    action: LoadoutAction,
) -> Result<LoadoutDone> {
    Ok(service(&app).loadout_action(target, action).await?)
}

// The 我的方案 dialog: the user's setups one by one. Each change answers with the whole list.

/// Every setup of the user's own, with what each is for.
#[tauri::command]
async fn list_loadout_presets<R: Runtime>(app: AppHandle<R>) -> Result<Vec<SavedSetup>> {
    Ok(service(&app).loadout_presets())
}

/// Deletes the setup `key` names.
#[tauri::command]
async fn delete_loadout_preset<R: Runtime>(
    app: AppHandle<R>,
    key: PresetKey,
) -> Result<Vec<SavedSetup>> {
    let service = service(&app);
    blocking(move || service.delete_loadout_preset(key)).await
}

/// Copies the setup `from` names to another kind of game or lane, `to`, in place of any there.
#[tauri::command]
async fn copy_loadout_preset<R: Runtime>(
    app: AppHandle<R>,
    from: PresetKey,
    to: PresetKey,
) -> Result<Vec<SavedSetup>> {
    let service = service(&app);
    blocking(move || service.copy_loadout_preset(from, to)).await
}

/// Puts two other summoner spells in the setup `key` names.
#[tauri::command]
async fn set_loadout_preset_spells<R: Runtime>(
    app: AppHandle<R>,
    key: PresetKey,
    spells: [i64; 2],
) -> Result<Vec<SavedSetup>> {
    let service = service(&app);
    blocking(move || service.set_loadout_preset_spells(key, spells)).await
}

/// Takes the client's current runes, spells and items into the setup `key` names, in champ select
/// with its champion in hand; says what went in.
#[tauri::command]
async fn update_loadout_preset<R: Runtime>(
    app: AppHandle<R>,
    key: PresetKey,
) -> Result<SetupUpdate> {
    Ok(service(&app).update_loadout_preset(key).await?)
}

// The callout typed into the game's chat.

/// What the callout's shortcut would type in the game under `rule` and `general`, shown with the
/// user's own form; for the settings page.
#[tauri::command]
async fn preview_game_callout<R: Runtime>(
    app: AppHandle<R>,
    rule: CalloutRule,
    general: General,
) -> Result<Vec<String>> {
    Ok(service(&app).preview_game_callout(&rule, &general).await?)
}

// The Comebacks page (反击). Its two shortcuts are the shell's own (`hotkey`).

/// Sends quick phrase `index` to champ select's chat for the teammate in cell `cell_id` of champ
/// select `game_id`, as the board drew them: refused outside champ select (`busy`), and for another
/// champ select, the user's own cell or one not of the team (`invalid`), so a menu left open from
/// an earlier champ select sends nothing. Returns the message sent.
#[tauri::command]
async fn send_phrase<R: Runtime>(
    app: AppHandle<R>,
    index: usize,
    game_id: i64,
    cell_id: i64,
) -> Result<String> {
    Ok(service(&app).send_phrase(index, game_id, cell_id).await?)
}

/// The library downloaded on the user's request (在线语录), or that there is none; answers without
/// a client. Its file is read on first use.
#[tauri::command]
async fn comeback_library<R: Runtime>(app: AppHandle<R>) -> Result<ComebackLibrary> {
    let service = service(&app);
    blocking(move || Ok(service.comeback_library())).await
}

/// The downloaded library's lines by set, for the Comebacks page to list and edit; refused while
/// none is downloaded.
#[tauri::command]
async fn comeback_library_lines<R: Runtime>(app: AppHandle<R>) -> Result<ComebackLibraryLines> {
    let service = service(&app);
    blocking(move || service.comeback_library_lines()).await
}

/// Saves the library's two sets as the user edited them; answers its status and the lines as kept.
#[tauri::command]
async fn edit_comeback_library<R: Runtime>(
    app: AppHandle<R>,
    lines: ComebackLibraryLines,
) -> Result<ComebackLibrarySaved> {
    Ok(service(&app).edit_comeback_library(lines).await?)
}

/// Downloads the library: the window calls it only after the user has confirmed. Its switch is off
/// afterwards, so each download is opted into again; a failed one changes nothing.
#[tauri::command]
async fn download_comeback_library<R: Runtime>(app: AppHandle<R>) -> Result<ComebackLibrary> {
    Ok(service(&app).download_comeback_library().await?)
}

/// Deletes the downloaded library, its switch turned off first.
#[tauri::command]
async fn remove_comeback_library<R: Runtime>(app: AppHandle<R>) -> Result<ComebackLibrary> {
    Ok(service(&app).remove_comeback_library().await?)
}

// ---- History ----

/// What a player's form counts, and the tier, title and quip it earns on its own.
#[tauri::command]
async fn get_player_standing<R: Runtime>(
    app: AppHandle<R>,
    puuid: String,
    platform_id: Option<String>,
) -> Result<PlayerStanding> {
    let service = service(&app);
    Ok(match service.other_region(platform_id.as_deref()).await {
        Some(platform) => service.player_standing_in(&puuid, &platform).await?,
        None => service.player_standing(&puuid).await?,
    })
}

#[cfg(test)]
mod tests {
    use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};
    use winer_core::Service;

    use super::*;

    fn app() -> (tauri::App<MockRuntime>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let app = mock_builder()
            .build(mock_context(noop_assets()))
            .expect("a mock app builds");
        let service = Service::new(
            dir.path().join("settings.json"),
            tauri::async_runtime::handle().inner().clone(),
        );
        app.manage(service);
        (app, dir)
    }

    #[test]
    fn docs_pages_open_in_the_windows_language_at_their_clean_urls() {
        assert_eq!(
            DocsPage::Rating.url(Language::ZhCn),
            "https://firlab.app/winer/rating"
        );
        assert_eq!(
            DocsPage::Rating.url(Language::En),
            "https://firlab.app/winer/en/rating"
        );
        assert_eq!(
            DocsPage::Home.url(Language::En),
            "https://firlab.app/winer/en/"
        );
        assert_eq!(
            DocsPage::QuickStart.url(Language::ZhCn),
            "https://firlab.app/winer/guide/quick-start"
        );
        assert_eq!(
            DocsPage::Privacy.url(Language::En),
            "https://firlab.app/winer/en/privacy"
        );
    }

    #[test]
    fn a_build_without_a_statistics_server_shows_no_notice_and_sends_nothing() {
        let (app, dir) = app();
        app.manage(Telemetry::new(
            None,
            &dir.path().join(crate::telemetry::FILE),
        ));
        let handle = app.handle().clone();
        tauri::async_runtime::block_on(async move {
            let status = telemetry_status(handle.clone()).await.unwrap();
            assert_eq!(
                (status.endpoint, status.id, status.next),
                (None, None, None)
            );
            let view = get_onboarding(handle.clone(), Vec::new()).await.unwrap();
            assert!(!view.telemetry_notice);
            // A sending build sets its notice; seen once, it is not due again.
            handle
                .state::<Service>()
                .set_telemetry_notice(crate::telemetry::NOTICE);
            assert!(
                get_onboarding(handle.clone(), Vec::new())
                    .await
                    .unwrap()
                    .telemetry_notice
            );
            mark_telemetry_notice_seen(handle.clone()).await.unwrap();
            assert!(
                !get_onboarding(handle, Vec::new())
                    .await
                    .unwrap()
                    .telemetry_notice
            );
        });
        assert!(!dir.path().join(crate::telemetry::FILE).exists());
    }

    // ---- Onboarding ----

    #[test]
    fn the_star_page_counts_as_opened_only_once_the_browser_opened_it() {
        let (app, _dir) = app();
        let handle = app.handle().clone();
        tauri::async_runtime::block_on(async move {
            let manifests = vec![ManifestEntry {
                version: VERSION.into(),
                highlights: true,
            }];
            let view = get_onboarding(handle.clone(), manifests.clone())
                .await
                .unwrap();
            assert!(view.welcome, "a new install's directory");
            assert!(view.whats_new.versions.is_empty());
            assert!(
                !record_star_prompt(handle.clone(), StarMoment::Shared)
                    .await
                    .unwrap(),
                "never connected: never asked"
            );
            // The mock app has no opener: the page did not open, so nothing is recorded.
            assert!(open_repo(handle.clone()).await.is_err());
            assert!(
                !get_onboarding(handle.clone(), manifests.clone())
                    .await
                    .unwrap()
                    .star_opened
            );
            dismiss_welcome(handle.clone()).await.unwrap();
            mark_whats_new_seen(handle.clone()).await.unwrap();
            let view = get_onboarding(handle, manifests).await.unwrap();
            assert!(!view.star_stopped && !view.star_opened && !view.welcome);
        });
    }

    #[test]
    fn the_wechat_card_asks_through_its_commands_and_stops_when_followed() {
        let (app, dir) = app();
        let handle = app.handle().clone();
        tauri::async_runtime::block_on(async move {
            assert!(
                !get_onboarding(handle.clone(), Vec::new())
                    .await
                    .unwrap()
                    .wechat
            );
            assert!(
                !record_wechat_prompt(handle.clone()).await.unwrap(),
                "never connected: never asked"
            );
            wechat_followed(handle.clone()).await.unwrap();
            assert!(!record_wechat_prompt(handle.clone()).await.unwrap());
            assert!(!get_onboarding(handle, Vec::new()).await.unwrap().wechat);
        });
        let record = std::fs::read_to_string(dir.path().join("onboarding.json")).unwrap();
        assert!(record.contains("\"followed\": true"), "{record}");
    }

    #[test]
    fn the_repository_is_winers_own() {
        assert_eq!(REPO_URL, "https://github.com/sunerpy/winer");
        assert!(RELEASES_URL.starts_with(REPO_URL));
    }

    // ---- Storage ----

    #[test]
    fn storage_is_reported_and_cleaned_through_its_commands() {
        let (app, dir) = app();
        let logs = crate::logging::Logs::open(&dir.path().join("logs")).unwrap();
        app.manage(Storage::new(
            logs,
            dir.path().join("local"),
            dir.path().join("config"),
            dir.path().join("temp"),
        ));
        app.state::<Service>()
            .set_history_store(dir.path().join("local").join(crate::storage::HISTORY));
        let handle = app.handle().clone();
        let history = dir.path().join("local/history/history.db");
        tauri::async_runtime::block_on(async move {
            let report = get_storage(handle.clone()).await.unwrap();
            assert_eq!((report.limits.log_days, report.limits.backups), (7, 10));
            assert!(!report.webview_clear_pending);
            // The history cache, on by default, under the local data, 256 MB at most.
            assert!(report.history.enabled && report.history.bytes > 0);
            assert_eq!(report.history.cap_bytes, 256 * 1024 * 1024);
            assert!(history.exists());
            assert_eq!(
                clear_caches(handle.clone()).await.unwrap(),
                CleanupReport::default(),
                "nothing kept, nothing removed"
            );
            assert!(
                history.exists(),
                "the cleanup leaves the history cache alone"
            );
            assert_eq!(
                trim_history_store(handle.clone()).await.unwrap(),
                HistoryTrim::default()
            );
            let cleared = clear_history_store(handle.clone()).await.unwrap();
            assert!(cleared.enabled && cleared.me.games == 0);
            // No client, nothing kept: nothing to show, nobody to find.
            assert_eq!(get_offline_history(handle.clone()).await.unwrap(), None);
            assert!(find_stored_player(handle, "名字#1".into()).await.is_err());
        });
    }

    #[test]
    fn commands_resolve_the_service_from_the_app_handle() {
        let (app, _dir) = app();
        let handle = app.handle().clone();
        tauri::async_runtime::block_on(async move {
            let snapshot = get_snapshot(handle.clone()).await.unwrap();
            assert_eq!(snapshot.rev, 0);

            let mut settings = get_settings(handle.clone()).await.unwrap();
            settings.automation.accept.enabled = true;
            let saved = set_settings(handle.clone(), settings.clone())
                .await
                .unwrap();
            assert_eq!(saved, settings);
            assert!(
                get_settings(handle.clone())
                    .await
                    .unwrap()
                    .automation
                    .accept
                    .enabled
            );

            assert_eq!(get_game_data(handle.clone()).await.unwrap(), None);
            assert_eq!(
                get_hotkey_status(handle.clone()).await.unwrap(),
                HotkeyStatus::default(),
                "no shortcut state without the shell's setup"
            );
            let error = get_match_detail(handle.clone(), 1, None).await.unwrap_err();
            assert_eq!(error.code, ErrorCode::NotConnected);
            let error = find_player(handle.clone(), "  ".into(), None)
                .await
                .unwrap_err();
            assert_eq!(error.code, ErrorCode::Invalid);
            for error in [
                send_callout(handle.clone(), None).await.unwrap_err(),
                preview_callout(handle.clone(), CalloutRule::default(), General::default())
                    .await
                    .unwrap_err(),
                bench_swap(handle.clone(), 1).await.unwrap_err(),
                reroll(handle.clone()).await.unwrap_err(),
                get_build(handle.clone(), 202, Mode::Ranked, None)
                    .await
                    .unwrap_err(),
                apply_spells(handle.clone(), [4, 14]).await.unwrap_err(),
                clear_item_sets(handle.clone()).await.unwrap_err(),
                preview_game_callout(handle.clone(), CalloutRule::default(), General::default())
                    .await
                    .unwrap_err(),
                // The Phrases page: a quick phrase goes to champ select's chat.
                send_phrase(handle.clone(), 0, 1, 2).await.unwrap_err(),
                // History.
                get_player_standing(handle.clone(), "p".into(), None)
                    .await
                    .unwrap_err(),
                refresh_player(handle.clone(), "p".into(), None)
                    .await
                    .unwrap_err(),
            ] {
                assert_eq!(error.code, ErrorCode::NotConnected);
            }
            // Explicit regions use the cross-region service, with the same disconnected error.
            for error in [
                find_player(handle.clone(), "周周喵#0520".into(), Some("HN1".into()))
                    .await
                    .unwrap_err(),
                get_match_history(handle.clone(), "p".into(), 0, 20, Some("HN1".into()))
                    .await
                    .unwrap_err(),
                get_match_detail(handle.clone(), 1, Some("HN1".into()))
                    .await
                    .unwrap_err(),
                get_player_summary(handle.clone(), "p".into(), Some("HN1".into()))
                    .await
                    .unwrap_err(),
                get_player_standing(handle.clone(), "p".into(), Some("HN1".into()))
                    .await
                    .unwrap_err(),
                refresh_player(handle.clone(), "p".into(), Some("HN1".into()))
                    .await
                    .unwrap_err(),
            ] {
                assert_eq!(error.code, ErrorCode::NotConnected);
            }
            // The library is a file beside the settings: none yet, and none after its removal.
            assert_eq!(
                comeback_library(handle.clone()).await.unwrap(),
                ComebackLibrary::default()
            );
            assert_eq!(
                remove_comeback_library(handle.clone()).await.unwrap(),
                ComebackLibrary::default()
            );
            // Nothing downloaded, nothing to list or edit.
            assert_eq!(
                comeback_library_lines(handle.clone())
                    .await
                    .unwrap_err()
                    .code,
                ErrorCode::Invalid
            );
            let error = edit_comeback_library(handle.clone(), ComebackLibraryLines::default())
                .await
                .unwrap_err();
            assert_eq!(error.code, ErrorCode::Invalid);
            // The QQ group needs no client either; this app runs no opener, so nothing opens.
            let error = open_community(handle.clone()).await.unwrap_err();
            assert_eq!(error.code, ErrorCode::Internal, "{}", error.message);
            for error in [
                get_player_standing(handle.clone(), "../x".into(), None)
                    .await
                    .unwrap_err(),
                refresh_player(handle.clone(), "../x".into(), None)
                    .await
                    .unwrap_err(),
            ] {
                assert_eq!(
                    error.code,
                    ErrorCode::Invalid,
                    "an id that would leave its slot"
                );
            }
            assert_eq!(clear_loadouts(handle.clone()).await.unwrap().legacy, None);
            assert_eq!(
                clear_loadout_presets(handle.clone()).await.unwrap().presets,
                0
            );
            assert_eq!(
                get_loadout_summary(handle.clone()).await.unwrap().presets,
                0
            );
            // The 我的方案 dialog: a file of setups needs no client, taking one from it does.
            let jhin = PresetKey {
                champion_id: 202,
                mode: Mode::Ranked,
                lane: None,
            };
            assert!(
                list_loadout_presets(handle.clone())
                    .await
                    .unwrap()
                    .is_empty()
            );
            for error in [
                delete_loadout_preset(handle.clone(), jhin)
                    .await
                    .unwrap_err(),
                copy_loadout_preset(
                    handle.clone(),
                    jhin,
                    PresetKey {
                        mode: Mode::Aram,
                        ..jhin
                    },
                )
                .await
                .unwrap_err(),
                set_loadout_preset_spells(handle.clone(), jhin, [4, 7])
                    .await
                    .unwrap_err(),
            ] {
                assert_eq!(error.code, ErrorCode::Stale, "{}", error.message);
            }
            assert_eq!(
                update_loadout_preset(handle.clone(), jhin)
                    .await
                    .unwrap_err()
                    .code,
                ErrorCode::NotConnected
            );
            let target = LoadoutTarget {
                game_id: 1,
                champion_id: 202,
                revision: 1,
            };
            assert_eq!(
                loadout_action(handle, target, LoadoutAction::SaveMine)
                    .await
                    .unwrap_err()
                    .code,
                ErrorCode::NotConnected
            );
        });
    }

    #[test]
    fn the_player_marks_page_works_without_a_client() {
        let (app, dir) = app();
        let handle = app.handle().clone();
        tauri::async_runtime::block_on(async move {
            let name = RiotId::new("Ann", "1");
            set_player_note(
                handle.clone(),
                "p1".into(),
                Some(NoteTag::Ace),
                "大神".into(),
                name,
            )
            .await
            .unwrap();
            set_player_note(handle.clone(), "p2".into(), None, "备注".into(), None)
                .await
                .unwrap();
            let status = get_player_notes_status(handle.clone()).await.unwrap();
            assert_eq!(
                (status.count, status.limit, status.moved_aside),
                (2, 5000, false)
            );

            // Exported into a folder of the user's (Downloads, in the app), under a new name the
            // second time.
            let downloads = dir.path().join("Downloads");
            std::fs::create_dir(&downloads).unwrap();
            let service = handle.state::<Service>().inner().clone();
            let (first, exported) =
                write_notes_export(&service, &downloads, "winer-player-marks").unwrap();
            assert_eq!(
                exported,
                NoteExport {
                    file: "winer-player-marks.json".into(),
                    count: 2
                }
            );
            let (second, _) =
                write_notes_export(&service, &downloads, "winer-player-marks").unwrap();
            assert_ne!(first, second, "an export never overwrites");
            let text = std::fs::read_to_string(&first).unwrap();

            assert_eq!(clear_player_notes(handle.clone()).await.unwrap(), 2);
            assert!(list_player_notes(handle.clone()).await.unwrap().is_empty());
            let imported = import_player_notes(handle.clone(), text).await.unwrap();
            assert_eq!((imported.added, imported.skipped), (2, 0));
            assert_eq!(list_player_notes(handle.clone()).await.unwrap().len(), 2);
            let error = import_player_notes(handle.clone(), "{\"general\": {}}".into())
                .await
                .unwrap_err();
            assert_eq!(error.code, ErrorCode::Invalid, "{}", error.message);
            assert!(delete_player_note(handle, "p1".into()).await.unwrap());
        });
    }

    #[test]
    fn the_profile_tools_answer_without_a_client() {
        let (app, dir) = app();
        app.state::<Service>()
            .set_backup_dir(dir.path().join("game-settings"));
        let handle = app.handle().clone();
        tauri::async_runtime::block_on(async move {
            for error in [
                get_skins(handle.clone()).await.unwrap_err(),
                get_profile_background(handle.clone()).await.unwrap_err(),
                set_profile_background(handle.clone(), 103015)
                    .await
                    .unwrap_err(),
                get_challenge_profile(handle.clone()).await.unwrap_err(),
                set_challenge_profile(handle.clone(), vec![101304], None, Some("24".into()))
                    .await
                    .unwrap_err(),
                use_default_icon(handle.clone()).await.unwrap_err(),
                set_icon(handle.clone(), 7143).await.unwrap_err(),
                use_plain_crest(handle.clone()).await.unwrap_err(),
                get_pending_rewards(handle.clone()).await.unwrap_err(),
                claim_rewards(handle.clone(), Vec::new()).await.unwrap_err(),
                apply_mobile_message(handle.clone()).await.unwrap_err(),
                create_game_settings_backup(handle.clone())
                    .await
                    .unwrap_err(),
                restore_game_settings_backup(handle.clone(), 1, vec![BackupChannel::General])
                    .await
                    .unwrap_err(),
            ] {
                assert_eq!(error.code, ErrorCode::NotConnected);
            }
            // The kept snapshots are files: they list and import with no client at all.
            assert!(
                get_game_settings_backups(handle.clone())
                    .await
                    .unwrap()
                    .is_empty()
            );
            let text = r#"{"format": "winer-game-settings", "version": 1, "takenAt": 1, "inputSettings": {"GameEvents": {}}}"#;
            let imported = import_game_settings_backup(handle.clone(), text.into())
                .await
                .unwrap();
            assert_eq!(
                get_game_settings_backups(handle.clone()).await.unwrap(),
                vec![imported.clone()]
            );
            delete_game_settings_backup(handle.clone(), imported.id)
                .await
                .unwrap();
            let error = reveal_game_settings_backup(handle, imported.id)
                .await
                .unwrap_err();
            assert_eq!(error.code, ErrorCode::Invalid);
        });
    }
}

// The user's notes on other players (`winer_core::notes`).

#[tauri::command]
async fn get_player_note<R: Runtime>(
    app: AppHandle<R>,
    puuid: String,
) -> Result<Option<PlayerNote>> {
    Ok(service(&app).player_note(&puuid)?)
}

/// Neither a tag nor text removes the note. Writes a file.
#[tauri::command]
async fn set_player_note<R: Runtime>(
    app: AppHandle<R>,
    puuid: String,
    tag: Option<NoteTag>,
    text: String,
    name: Option<RiotId>,
) -> Result<Option<PlayerNote>> {
    let service = service(&app);
    blocking(move || service.set_player_note(&puuid, tag, &text, name)).await
}

#[tauri::command]
async fn list_player_notes<R: Runtime>(app: AppHandle<R>) -> Result<Vec<NoteEntry>> {
    Ok(service(&app).player_notes())
}

#[tauri::command]
async fn delete_player_note<R: Runtime>(app: AppHandle<R>, puuid: String) -> Result<bool> {
    let service = service(&app);
    blocking(move || service.delete_player_note(&puuid)).await
}

/// The notes kept, the limits, and whether the file was moved aside or could not be read at start.
#[tauri::command]
async fn get_player_notes_status<R: Runtime>(app: AppHandle<R>) -> Result<NotesStatus> {
    Ok(service(&app).player_notes_status())
}

/// Removes every note; answers how many there were. The window asks first, offering an export.
/// Writes a file.
#[tauri::command]
async fn clear_player_notes<R: Runtime>(app: AppHandle<R>) -> Result<u32> {
    let service = service(&app);
    blocking(move || service.clear_player_notes()).await
}

/// Writes every note as a JSON file into the user's Downloads, under `stem` or a new name when that
/// is taken, and shows it in Explorer, as the History page's exports go (`save_export`). The file
/// names players and their account ids: it is the user's own, and never sent anywhere.
#[tauri::command]
async fn export_player_notes<R: Runtime>(app: AppHandle<R>, stem: String) -> Result<NoteExport> {
    let dir = app.path().download_dir().map_err(internal)?;
    let service = service(&app);
    let (path, exported) = blocking(move || write_notes_export(&service, &dir, &stem)).await?;
    if let Err(error) = app.opener().reveal_item_in_dir(&path) {
        tracing::warn!(%error, "the export was not shown in Explorer");
    }
    Ok(exported)
}

fn write_notes_export(
    service: &Service,
    dir: &std::path::Path,
    stem: &str,
) -> std::result::Result<(std::path::PathBuf, NoteExport), CoreError> {
    let (count, contents) = service.export_player_notes();
    let path = export::write_export(dir, stem, ExportFormat::Json, &contents)?;
    let file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok((path, NoteExport { file, count }))
}

/// A file the user picked in the window, as text: an export, or another PC's `notes.json`, merged
/// into the notes, each player's newer note winning. Writes a file.
#[tauri::command]
async fn import_player_notes<R: Runtime>(app: AppHandle<R>, text: String) -> Result<NoteImport> {
    let service = service(&app);
    blocking(move || service.import_player_notes(&text)).await
}

/// Writes an export into the user's Downloads, under a new name when the one asked for is taken,
/// and shows it in Explorer. Returns the file's name, not its path.
#[tauri::command]
async fn save_export<R: Runtime>(
    app: AppHandle<R>,
    stem: String,
    format: ExportFormat,
    contents: String,
) -> Result<String> {
    let dir = app.path().download_dir().map_err(internal)?;
    let path = blocking(move || export::write_export(&dir, &stem, format, &contents)).await?;
    if let Err(error) = app.opener().reveal_item_in_dir(&path) {
        tracing::warn!(%error, "the export was not shown in Explorer");
    }
    Ok(path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default())
}

/// Asks again for a player whose record failed to load; nothing for one that loaded.
#[tauri::command]
async fn retry_player<R: Runtime>(app: AppHandle<R>, puuid: String) -> Result<()> {
    Ok(service(&app).retry_player(&puuid)?)
}

/// The History page's refresh: the player's newest page of games and record are asked for again
/// by the next reads, in the region the history is shown from (`platform_id`, the connected one
/// when it names none).
#[tauri::command]
async fn refresh_player<R: Runtime>(
    app: AppHandle<R>,
    puuid: String,
    platform_id: Option<String>,
) -> Result<()> {
    Ok(service(&app)
        .refresh_player(&puuid, platform_id.as_deref())
        .await?)
}

/// The chat apps running now that a share card can be pasted into, WeChat first; none off
/// Windows.
#[tauri::command]
async fn get_chat_apps() -> Result<Vec<ChatApp>> {
    tauri::async_runtime::spawn_blocking(chat_apps::running)
        .await
        .map_err(internal)
}

/// Brings a running chat app's window to the front, restored if it was minimized. Starts nothing:
/// a program winer started would run with winer's rights (`chat_apps`).
#[tauri::command]
async fn focus_chat_app(app: ChatApp) -> Result<ChatFocus> {
    tauri::async_runtime::spawn_blocking(move || chat_apps::focus(app))
        .await
        .map_err(internal)
}

/// 赛后战报: the report of the game just ended, which its window draws; `None` before one is read,
/// and from the next match found, champ select or game on.
#[tauri::command]
async fn get_post_game<R: Runtime>(app: AppHandle<R>) -> Result<Option<PostGameView>> {
    Ok(service(&app).post_game())
}

/// The report's page drew game `game_id`'s report, `height` logical pixels tall: its window goes
/// to its place and shows, without taking the keyboard.
#[tauri::command]
async fn post_game_drawn<R: Runtime>(app: AppHandle<R>, game_id: i64, height: f64) -> Result<()> {
    postgame::drawn(&app, game_id, height);
    Ok(())
}

/// The report's page closed game `game_id`'s report (its timer, ✕, Esc, a share): the window goes.
#[tauri::command]
async fn close_post_game<R: Runtime>(app: AppHandle<R>, game_id: i64) -> Result<()> {
    postgame::close(&app, Some(game_id));
    Ok(())
}

/// The report's 更多: the main window comes up and opens game `game_id`'s share dialog
/// (`winer://open-share`), and the report goes.
#[tauri::command]
async fn open_post_game_share<R: Runtime>(app: AppHandle<R>, game_id: i64) -> Result<()> {
    postgame::open_share(&app, game_id);
    Ok(())
}

/// The report sent its share card out (copied, or brought to WeChat or QQ): the main window counts
/// it for the Star invitation (`winer://shared`).
#[tauri::command]
async fn note_shared<R: Runtime>(app: AppHandle<R>) -> Result<()> {
    postgame::note_shared(&app);
    Ok(())
}

/// QA builds only: the report of game `game_id`, read as History's scoreboard reads it and
/// announced as if the game had just ended, so its window can be looked at without playing one.
#[cfg(feature = "qa")]
#[tauri::command]
async fn qa_post_game<R: Runtime>(app: AppHandle<R>, game_id: i64) -> Result<()> {
    Ok(service(&app).replay_post_game(game_id).await?)
}
