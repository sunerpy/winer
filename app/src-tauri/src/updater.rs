//! Signed updates, driven from Rust. The window only renders [`UpdateStatus`]; it never touches
//! the updater plugin itself.
//!
//! With `general.autoUpdate` on (the default) winer looks on its own: [`FIRST_CHECK`] after start,
//! then every [`CHECK_EVERY`], and at once when the switch is turned on. A look downloads and
//! verifies what it finds and stops at [`UpdateStatus::Ready`]; the title bar then offers the
//! restart, and only the user's click installs. A check by hand that finds an update downloads it
//! the same way while the switch is on. Off, winer asks the update server only when the user checks.

mod source;

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use reqwest::Url;
#[cfg(any(windows, test))]
use tauri::utils::config::{BundleType, PluginConfig};
use tauri::{AppHandle, Emitter as _, Manager, Runtime};
use tauri_plugin_updater::{Error as UpdateError, Update, UpdaterExt as _};
use tokio::sync::Notify;
use tracing::{info, warn};
use winer_core::{
    Service,
    settings::UpdateSource,
    view::{ErrorCode, IpcError, UpdateStatus},
};

use self::source::{Source, invalid_signature};

use crate::{VERSION, events};

/// Download progress is published at most once per this many bytes, and always at the end.
const PROGRESS_STEP: u64 = 512 * 1024;
/// The first check on its own waits this long after start, so it never competes with start-up.
const FIRST_CHECK: Duration = Duration::from_secs(20);
/// Between checks on its own while winer keeps running.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

enum Pending {
    /// Found by a manifest check, not downloaded yet.
    Available(Update, UpdateSource),
    /// Downloaded and signature-verified. The bytes stay in memory until the user restarts.
    Ready { update: Update, bytes: Vec<u8> },
}

#[derive(Default)]
pub(crate) struct Updater {
    status: Mutex<UpdateStatus>,
    busy: AtomicBool,
    /// What the last check found, or what was downloaded since, kept so Install does not ask the
    /// server twice.
    pending: Mutex<Option<Pending>>,
    /// How the last check went, the quiet ones included: those leave `status` alone.
    last_check: Mutex<Option<LastCheck>>,
    /// `general.autoUpdate` as last read: winer looks for updates on its own and downloads them.
    auto: AtomicBool,
    /// Wakes the looks on their own when the switch is turned on.
    wake: Notify,
}

/// One check for updates as the self-check reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LastCheck {
    /// Epoch milliseconds.
    pub at: i64,
    pub ok: bool,
}

impl Updater {
    /// With the switch as the settings have it at start.
    pub(crate) fn new(auto: bool) -> Self {
        Self {
            auto: AtomicBool::new(auto),
            ..Self::default()
        }
    }

    /// The settings changed: keep the switch, and look at once when it was just turned on.
    pub(crate) fn follow(&self, on: bool) {
        let was = self.auto.swap(on, Ordering::AcqRel);
        if on && !was {
            self.wake.notify_one();
        }
    }

    /// The looks on their own: `look` runs [`FIRST_CHECK`] after start and [`CHECK_EVERY`] after
    /// each one while the switch is on, and at once when it is turned on; never while it is off.
    async fn looks<F, Fut>(&self, mut look: F)
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = ()>,
    {
        let mut wait = FIRST_CHECK;
        loop {
            // Either the time is up or the switch was just turned on.
            let _ = tokio::time::timeout(wait, self.wake.notified()).await;
            if self.auto.load(Ordering::Acquire) {
                look().await;
            }
            wait = CHECK_EVERY;
        }
    }

    pub(crate) fn status(&self) -> UpdateStatus {
        self.status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub(crate) fn last_check(&self) -> Option<LastCheck> {
        *self
            .last_check
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn checked(&self, ok: bool) {
        *self
            .last_check
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) =
            Some(LastCheck { at: now_ms(), ok });
    }

    /// A changed preference invalidates a cached manifest. An already verified installer
    /// remains usable offline and never triggers another request.
    fn take_pending(&self, preference: UpdateSource) -> Option<Pending> {
        self.pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
            .filter(|cached| !matches!(cached, Pending::Available(_, previous) if *previous != preference))
    }

    fn begin(&self) -> Result<(), IpcError> {
        if self.busy.swap(true, Ordering::AcqRel) {
            return Err(IpcError {
                code: ErrorCode::Busy,
                message: "an update is already running".into(),
            });
        }
        Ok(())
    }

    fn publish<R: Runtime>(&self, app: &AppHandle<R>, status: UpdateStatus) {
        let mut current = self
            .status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *current = status.clone();
        let _ = app.emit(events::UPDATE, status);
    }

    /// Ends a run. The slot is freed before the final status goes out, so a window reacting to
    /// it (Up to date → Install) is never refused as busy.
    fn finish<R: Runtime>(&self, app: &AppHandle<R>, status: UpdateStatus) {
        let mut current = self
            .status
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.busy.store(false, Ordering::Release);
        *current = status.clone();
        let _ = app.emit(events::UPDATE, status);
    }
}

/// Select exactly one endpoint per attempt. A plugin check only selects a manifest, so
/// the installer can still fail independently later. The installer is pinned to the source that
/// answered ([`Source::pin_installer`]): GitHub's manifest names R2's installer, and the GitHub
/// preference still downloads from GitHub.
async fn find<R: Runtime>(
    app: &AppHandle<R>,
    preference: UpdateSource,
) -> Result<Option<Update>, UpdateError> {
    Source::from(preference)
        .request(|source| async move {
            let found = app
                .updater_builder()
                .endpoints(vec![source.manifest().parse()?])?
                .timeout(source.check_timeout())
                .configure_client(source::configure)
                .build()?
                .check()
                .await?;
            let Some(update) = found else {
                return Ok(None);
            };
            pinned(source, update).map(Some)
        })
        .await
}

/// An update `source`'s manifest announced, as `find` keeps it: signed, its installer pinned to
/// `source`.
fn pinned(source: Source, mut update: Update) -> Result<Update, UpdateError> {
    if update.signature.trim().is_empty() {
        return Err(UpdateError::InvalidUpdaterFormat);
    }
    update.download_url = source.pin_installer(&update.download_url, &update.version)?;
    Ok(update)
}

fn available(update: &Update) -> UpdateStatus {
    UpdateStatus::Available {
        version: update.version.clone(),
        current: update.current_version.clone(),
        notes: update.body.clone().filter(|notes| !notes.trim().is_empty()),
        date: update.date.map(|date| date.date().to_string()),
    }
}

/// The looks on their own for as long as winer runs ([`Updater::looks`]).
pub(crate) fn check_in_background<R: Runtime>(app: AppHandle<R>) {
    tauri::async_runtime::spawn(async move {
        app.state::<Updater>().looks(|| look(&app)).await;
    });
}

/// The settings changed: follow `general.autoUpdate` ([`Updater::follow`]).
pub(crate) fn follow<R: Runtime>(app: &AppHandle<R>, on: bool) {
    if let Some(updater) = app.try_state::<Updater>() {
        updater.follow(on);
    }
}

/// One look on its own: the manifest is asked unless an update is known already, and what it finds
/// is downloaded and verified, ending at [`UpdateStatus::Ready`]. A look never installs, and never
/// interrupts a check or an install the user started. While it asks, the window shows
/// [`UpdateStatus::Checking`]; a failed check puts back the status from before and shows no error,
/// and a failed download leaves the update found. The next look tries again.
async fn look<R: Runtime>(app: &AppHandle<R>) {
    let updater = app.state::<Updater>();
    if matches!(
        updater.status(),
        UpdateStatus::Downloading { .. }
            | UpdateStatus::Ready { .. }
            | UpdateStatus::Installing { .. }
    ) || updater.begin().is_err()
    {
        return;
    }
    let preference = app.state::<Service>().settings().general.update_source;
    let known = updater.take_pending(preference);
    let update = match known {
        Some(Pending::Available(update, _)) => update,
        // Downloaded already: the restart is the user's.
        Some(ready @ Pending::Ready { .. }) => {
            *updater
                .pending
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(ready);
            updater.busy.store(false, Ordering::Release);
            return;
        }
        None => {
            info!("checking for updates on its own");
            let previous = updater.status();
            updater.publish(app, UpdateStatus::Checking);
            let found = find(app, preference).await;
            updater.checked(found.is_ok());
            match found {
                Ok(Some(update)) => {
                    info!(version = %update.version, "update available");
                    updater.publish(app, available(&update));
                    update
                }
                Ok(None) => {
                    updater.finish(
                        app,
                        UpdateStatus::UpToDate {
                            version: VERSION.into(),
                            checked_at: now_ms(),
                        },
                    );
                    return;
                }
                Err(error) => {
                    warn!(error = %update_message(&error), "background update check failed");
                    updater.finish(app, previous);
                    return;
                }
            }
        }
    };
    let version = update.version.clone();
    match download(app, &updater, &update).await {
        Ok(bytes) => {
            info!(%version, "update downloaded and verified in the background");
            *updater
                .pending
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) =
                Some(Pending::Ready { update, bytes });
            updater.finish(app, UpdateStatus::Ready { version });
        }
        Err(error) => {
            warn!(%version, error = %update_message(&error), "background update download failed");
            if invalid_signature(&error) {
                updater.finish(
                    app,
                    UpdateStatus::Failed {
                        message: update_message(&error),
                    },
                );
                return;
            }
            let status = available(&update);
            *updater
                .pending
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) =
                Some(Pending::Available(update, preference));
            updater.finish(app, status);
        }
    }
}

/// Downloads `update` and verifies its signature, publishing the progress on the way. It starts
/// at the source `find` pinned the installer to; a retry keeps the version and the signature.
async fn download<R: Runtime>(
    app: &AppHandle<R>,
    updater: &Updater,
    update: &Update,
) -> Result<Vec<u8>, tauri_plugin_updater::Error> {
    first_source(update)?
        .download(&update.version, |_, url| async move {
            download_once(app, updater, &attempt(update, url)).await
        })
        .await
}

/// Where `download` starts: the source `find` pinned the installer to, never the preference.
fn first_source(update: &Update) -> Result<Source, UpdateError> {
    Source::of_installer(&update.download_url, &update.version)
}

/// `update` downloaded from `url`. The body has no total time limit, so a slow connection
/// finishes as long as data keeps arriving; [`source::configure`] stops one that goes quiet.
fn attempt(update: &Update, url: Url) -> Update {
    let mut attempt = update.clone();
    attempt.download_url = url;
    attempt.timeout = None;
    attempt
}

async fn download_once<R: Runtime>(
    app: &AppHandle<R>,
    updater: &Updater,
    update: &Update,
) -> Result<Vec<u8>, UpdateError> {
    let version = update.version.clone();
    let (mut received, mut published) = (0u64, 0u64);
    updater.publish(
        app,
        UpdateStatus::Downloading {
            version: version.clone(),
            received: 0,
            total: None,
        },
    );
    update
        .download(
            |chunk, total| {
                received += chunk as u64;
                if received - published >= PROGRESS_STEP || Some(received) == total {
                    published = received;
                    updater.publish(
                        app,
                        UpdateStatus::Downloading {
                            version: version.clone(),
                            received,
                            total,
                        },
                    );
                }
            },
            || {},
        )
        .await
}

pub(crate) async fn check<R: Runtime>(app: &AppHandle<R>) -> Result<UpdateStatus, IpcError> {
    let updater = app.state::<Updater>();
    updater.begin()?;
    updater
        .pending
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();
    updater.publish(app, UpdateStatus::Checking);
    let preference = app.state::<Service>().settings().general.update_source;
    let found = find(app, preference).await;
    updater.checked(found.is_ok());
    let status = match found {
        Ok(Some(update)) => {
            info!(version = %update.version, "update available");
            let status = available(&update);
            *updater
                .pending
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) =
                Some(Pending::Available(update, preference));
            status
        }
        Ok(None) => UpdateStatus::UpToDate {
            version: VERSION.into(),
            checked_at: now_ms(),
        },
        Err(error) => {
            warn!(error = %update_message(&error), "update check failed");
            UpdateStatus::Failed {
                message: update_message(&error),
            }
        }
    };
    updater.finish(app, status.clone());
    // Switched on, an update found by hand downloads as one found on its own does.
    if matches!(status, UpdateStatus::Available { .. }) && updater.auto.load(Ordering::Acquire) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move { look(&app).await });
    }
    Ok(status)
}

/// First intent downloads and verifies an available update, stopping at [`UpdateStatus::Ready`].
/// A second explicit intent installs those same bytes and restarts. On Windows the installer takes
/// over and this process exits inside `install`.
pub(crate) async fn install<R: Runtime>(app: &AppHandle<R>) -> Result<(), IpcError> {
    let updater = app.state::<Updater>();
    updater.begin()?;
    let preference = app.state::<Service>().settings().general.update_source;
    let pending = updater.take_pending(preference);
    if pending.is_none() {
        updater.publish(app, UpdateStatus::Checking);
    }
    let pending = match pending {
        Some(pending) => pending,
        None => match find(app, preference).await {
            Ok(Some(update)) => Pending::Available(update, preference),
            Ok(None) => {
                updater.finish(
                    app,
                    UpdateStatus::UpToDate {
                        version: VERSION.into(),
                        checked_at: now_ms(),
                    },
                );
                return Ok(());
            }
            Err(error) => {
                updater.finish(
                    app,
                    UpdateStatus::Failed {
                        message: update_message(&error),
                    },
                );
                return Ok(());
            }
        },
    };

    let (update, bytes) = match pending {
        Pending::Ready { update, bytes } => (update, bytes),
        Pending::Available(update, _) => {
            let version = update.version.clone();
            let bytes = match download(app, &updater, &update).await {
                Ok(bytes) => bytes,
                Err(error) => {
                    updater.finish(
                        app,
                        UpdateStatus::Failed {
                            message: update_message(&error),
                        },
                    );
                    return Ok(());
                }
            };
            *updater
                .pending
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) =
                Some(Pending::Ready { update, bytes });
            updater.finish(app, UpdateStatus::Ready { version });
            return Ok(());
        }
    };

    let version = update.version.clone();
    updater.publish(
        app,
        UpdateStatus::Installing {
            version: version.clone(),
        },
    );
    info!(%version, "installing update");
    let installed = tauri::async_runtime::spawn_blocking(move || update.install(bytes)).await;
    match installed {
        Ok(Ok(())) => app.restart(),
        Ok(Err(error)) => updater.finish(
            app,
            UpdateStatus::Failed {
                message: update_message(&error),
            },
        ),
        Err(error) => updater.finish(
            app,
            UpdateStatus::Failed {
                message: error.to_string(),
            },
        ),
    }
    Ok(())
}

/// NSIS current-user updates can run without UI; MSI and unknown bundle types stay passive so a
/// per-machine package can still show its UAC prompt.
#[cfg(any(windows, test))]
pub(crate) fn windows_install_mode(bundle: Option<BundleType>) -> &'static str {
    match bundle {
        Some(BundleType::Nsis) => "quiet",
        _ => "passive",
    }
}

/// The updater plugin deserializes its config once at startup, so the bundle-specific mode must be
/// written into the context before the builder runs.
#[cfg(any(windows, test))]
pub(crate) fn set_windows_install_mode(plugins: &mut PluginConfig, mode: &str) {
    let Some(updater) = plugins
        .0
        .get_mut("updater")
        .and_then(|value| value.as_object_mut())
    else {
        return;
    };
    let windows = updater
        .entry("windows")
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    if !windows.is_object() {
        *windows = serde_json::Value::Object(serde_json::Map::new());
    }
    windows
        .as_object_mut()
        .expect("windows updater config is an object")
        .insert("installMode".into(), mode.into());
}

// An error from the GitHub CDN can include a signed URL. Keep it out of the UI and logs.
fn update_message(error: &UpdateError) -> String {
    match error {
        _ if invalid_signature(error) => "update signature verification failed".into(),
        UpdateError::Reqwest(e) if e.is_timeout() => "update request timed out".into(),
        UpdateError::Reqwest(e) if e.is_connect() => {
            "could not connect to the update server".into()
        }
        UpdateError::Reqwest(e) if e.is_decode() => "invalid update response".into(),
        UpdateError::Reqwest(_) => "update request failed".into(),
        _ => describe(error),
    }
}

/// The whole cause chain: the plugin's own message is only its outermost line.
fn describe(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        let line = cause.to_string();
        if !text.contains(&line) {
            text.push_str(": ");
            text.push_str(&line);
        }
        source = cause.source();
    }
    text
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

#[cfg(test)]
mod tests {
    use std::{error::Error, fmt};

    use std::{cell::RefCell, time::Duration};

    use super::{
        CHECK_EVERY, FIRST_CHECK, Updater, describe, set_windows_install_mode, windows_install_mode,
    };
    use tauri::utils::config::{BundleType, PluginConfig};
    use tokio::time::{Instant, sleep};

    const HOUR: Duration = Duration::from_secs(60 * 60);

    /// Runs the updater's looks on its own for `span` while `drive` moves the switch, and returns
    /// when each look ran, from the start.
    async fn looks_within(
        updater: &Updater,
        span: Duration,
        drive: impl Future<Output = ()>,
    ) -> Vec<Duration> {
        let start = Instant::now();
        let seen = RefCell::new(Vec::new());
        let looks = updater.looks(|| {
            seen.borrow_mut().push(start.elapsed());
            std::future::ready(())
        });
        let until = async {
            drive.await;
            sleep(span.saturating_sub(start.elapsed())).await;
        };
        tokio::select! {
            () = looks => unreachable!("the looks never end"),
            () = until => {}
        }
        seen.into_inner()
    }

    #[tokio::test(start_paused = true)]
    async fn switched_on_it_looks_soon_after_start_then_every_few_hours() {
        let updater = Updater::new(true);
        let looks = looks_within(&updater, 13 * HOUR, async {}).await;
        assert_eq!(
            looks,
            [
                FIRST_CHECK,
                FIRST_CHECK + CHECK_EVERY,
                FIRST_CHECK + 2 * CHECK_EVERY
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn switched_off_it_never_looks_on_its_own() {
        let updater = Updater::new(false);
        assert_eq!(
            looks_within(&updater, 13 * HOUR, async {}).await,
            [Duration::ZERO; 0]
        );
        // Settings that change something else leave it off.
        let updater = Updater::new(false);
        let looks = looks_within(&updater, 13 * HOUR, async {
            sleep(HOUR).await;
            updater.follow(false);
        })
        .await;
        assert_eq!(looks, [Duration::ZERO; 0]);
    }

    #[tokio::test(start_paused = true)]
    async fn turned_on_it_looks_at_once_and_turned_off_it_stops() {
        let updater = Updater::new(false);
        let looks = looks_within(&updater, 10 * HOUR, async {
            sleep(HOUR).await;
            updater.follow(true);
            // Saved again with the switch still on: no second look.
            sleep(HOUR).await;
            updater.follow(true);
        })
        .await;
        assert_eq!(looks, [HOUR, HOUR + CHECK_EVERY]);

        let updater = Updater::new(true);
        let looks = looks_within(&updater, 13 * HOUR, async {
            sleep(HOUR).await;
            updater.follow(false);
        })
        .await;
        assert_eq!(looks, [FIRST_CHECK], "none after it went off");
    }

    #[derive(Debug)]
    struct Outer(Inner);
    #[derive(Debug)]
    struct Inner;

    impl fmt::Display for Outer {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("error sending request")
        }
    }

    impl fmt::Display for Inner {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("connection refused")
        }
    }

    impl Error for Inner {}

    impl Error for Outer {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            Some(&self.0)
        }
    }

    #[test]
    fn a_malformed_signature_has_a_stable_message_without_the_signature_bytes() {
        let error = super::UpdateError::SignatureUtf8("untrusted signature".into());
        assert_eq!(
            super::update_message(&error),
            "update signature verification failed"
        );
    }

    #[test]
    fn the_cause_chain_is_kept() {
        assert_eq!(
            describe(&Outer(Inner)),
            "error sending request: connection refused"
        );
    }
    #[test]
    fn nsis_updates_are_quiet_but_msi_and_unknown_packages_stay_passive() {
        assert_eq!(windows_install_mode(Some(BundleType::Nsis)), "quiet");
        assert_eq!(windows_install_mode(Some(BundleType::Msi)), "passive");
        assert_eq!(windows_install_mode(None), "passive");
    }

    #[test]
    fn cloudflare_and_github_are_the_only_configured_update_endpoints_in_that_order() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(
            config["plugins"]["updater"]["endpoints"],
            serde_json::json!([
                super::Source::Cloudflare.manifest(),
                super::Source::Github.manifest()
            ])
        );
    }

    /// An update as the plugin announces it, from a manifest served once on loopback.
    fn announced(installer: &str) -> tauri_plugin_updater::Update {
        use std::io::{Read as _, Write as _};
        use tauri::test::{mock_builder, mock_context, noop_assets};
        use tauri_plugin_updater::UpdaterExt as _;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/latest.json", listener.local_addr().unwrap());
        let entry = serde_json::json!({ "url": installer, "signature": "c2lnbmF0dXJl" });
        let body = serde_json::json!({
            "version": "9.9.9",
            "platforms": { "windows-x86_64": entry, "windows-x86_64-nsis": entry },
        })
        .to_string();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let _ = stream.read(&mut request).unwrap();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        });
        let mut context = mock_context(noop_assets());
        context.config_mut().plugins.0.insert(
            "updater".into(),
            serde_json::json!({ "pubkey": "a2V5", "endpoints": [] }),
        );
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(context)
            .expect("a mock app with the updater builds");
        let update = tauri::async_runtime::block_on(async {
            app.updater_builder()
                .endpoints(vec![endpoint.parse().unwrap()])
                .unwrap()
                .target("windows-x86_64")
                .timeout(Duration::from_secs(10))
                .build()
                .unwrap()
                .check()
                .await
        })
        .expect("the loopback manifest is read")
        .expect("9.9.9 is newer");
        server.join().unwrap();
        update
    }

    #[test]
    fn an_installer_download_has_no_total_time_limit() {
        let r2 = super::Source::Cloudflare.installer("9.9.9").unwrap();
        let github = super::Source::Github.installer("9.9.9").unwrap();
        let mut update = announced(r2.as_str());
        // Whatever set it before, a 25 KB/s connection must still finish a 10 MB installer.
        update.timeout = Some(Duration::from_secs(300));
        let attempt = super::attempt(&update, github.clone());
        assert_eq!(attempt.timeout, None);
        assert_eq!(attempt.download_url, github);
        assert_eq!(attempt.signature, update.signature);
        assert_eq!(attempt.version, "9.9.9");
    }

    /// `find` for `preference`, each source asked answering with the next of `replies`, then
    /// `download`'s first source: (the sources asked, the installer kept, the first source).
    fn found(
        preference: super::UpdateSource,
        replies: Vec<Result<tauri_plugin_updater::Update, super::UpdateError>>,
    ) -> (Vec<super::Source>, super::Url, super::Source) {
        let mut replies = replies.into_iter();
        let mut asked = vec![];
        let update =
            tauri::async_runtime::block_on(super::Source::from(preference).request(|source| {
                asked.push(source);
                std::future::ready(
                    replies
                        .next()
                        .unwrap()
                        .and_then(|update| super::pinned(source, update)),
                )
            }))
            .expect("the update is kept");
        let first = super::first_source(&update).expect("a pinned installer has a source");
        (asked, update.download_url, first)
    }

    #[test]
    fn find_pins_the_installer_and_download_starts_at_the_source_that_answered() {
        use super::{
            Source::{Cloudflare, Github},
            UpdateError, UpdateSource,
        };
        let r2 = Cloudflare.installer("9.9.9").unwrap();
        let github = Github.installer("9.9.9").unwrap();
        // GitHub's manifest names R2's installer since releases point it there.
        let cases = [
            (
                "the github preference",
                UpdateSource::Github,
                vec![Ok(announced(r2.as_str()))],
                vec![Github],
                &github,
                Github,
            ),
            (
                "auto after a failed R2 manifest",
                UpdateSource::Auto,
                vec![
                    Err(UpdateError::ReleaseNotFound),
                    Ok(announced(r2.as_str())),
                ],
                vec![Cloudflare, Github],
                &github,
                Github,
            ),
            (
                "auto answered by R2",
                UpdateSource::Auto,
                vec![Ok(announced(r2.as_str()))],
                vec![Cloudflare],
                &r2,
                Cloudflare,
            ),
            (
                "auto answered by R2, naming GitHub's installer",
                UpdateSource::Auto,
                vec![Ok(announced(github.as_str()))],
                vec![Cloudflare],
                &r2,
                Cloudflare,
            ),
        ];
        for (case, preference, replies, asked, installer, first) in cases {
            assert_eq!(
                found(preference, replies),
                (asked, installer.clone(), first),
                "{case}"
            );
        }
        // An unsigned update is refused, from either source.
        for source in [Cloudflare, Github] {
            let mut unsigned = announced(r2.as_str());
            unsigned.signature = " ".into();
            assert!(matches!(
                super::pinned(source, unsigned),
                Err(UpdateError::InvalidUpdaterFormat)
            ));
        }
    }

    #[test]
    fn the_install_mode_is_patched_before_the_plugin_reads_its_config() {
        let mut plugins = PluginConfig::default();
        plugins.0.insert(
            "updater".into(),
            serde_json::json!({
                "pubkey": "key",
                "endpoints": ["https://example.invalid/latest.json"],
                "windows": { "installMode": "passive" }
            }),
        );
        set_windows_install_mode(&mut plugins, "quiet");
        let config: tauri_plugin_updater::Config =
            serde_json::from_value(plugins.0["updater"].clone()).unwrap();
        assert_eq!(config.windows.unwrap().install_mode.to_string(), "quiet");
    }
}
