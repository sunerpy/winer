//! winer's statistics server (`winer-stats`): takes the usage reports winer sends
//! (`crates/telemetry`), keeps the devices, their days and the counts in SQLite without any IP,
//! and serves the owner's read-only dashboard. `README.md` says how to run it; `deploy/` holds the
//! Caddy and systemd files.

use std::{collections::HashSet, path::PathBuf, sync::Arc, time::Duration};

pub mod admin;
pub mod clock;
pub mod config;
pub mod db;
pub mod ip2region;
pub mod limits;
pub mod rejects;
pub mod report;
pub mod totp;

use clock::Clock;

/// Everything the two listeners share.
pub struct App {
    pub clock: Arc<dyn Clock>,
    pub db: db::Db,
    pub masters: Vec<config::Master>,
    pub quarantine: HashSet<String>,
    pub limits: limits::Limits,
    pub regions: Option<ip2region::Xdb>,
    pub rejects: rejects::Rejects,
    pub admin: admin::Admin,
    /// Where the daily backups go.
    pub backups: PathBuf,
}

impl App {
    /// The daily job now: yesterday's figures, the expired records, the backup.
    pub async fn daily(&self) -> rusqlite::Result<db::DailyReport> {
        self.rejects.flush(&self.db).await;
        let now = self.clock.now();
        let backups = self.backups.clone();
        self.db
            .call(move |conn| db::daily(conn, now, &backups))
            .await
    }
}

/// The work that runs on its own while the server runs: the limits' sweep, the reject counts'
/// flush, the ten-minute online sample and the daily job at 03:00 Beijing time.
pub fn spawn_jobs(app: Arc<App>) {
    let sweep = app.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(limits::SWEEP_EVERY as u64));
        loop {
            tick.tick().await;
            sweep.limits.sweep(sweep.clock.now());
        }
    });
    let flush = app.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));
        loop {
            tick.tick().await;
            flush.rejects.flush(&flush.db).await;
        }
    });
    let sample = app.clone();
    tokio::spawn(async move {
        loop {
            let now = sample.clock.now();
            let next = now - now.rem_euclid(600) + 600;
            tokio::time::sleep(Duration::from_secs((next - now) as u64)).await;
            let at = sample.clock.now();
            if let Err(error) = sample
                .db
                .call(move |conn| db::sample_online(conn, at))
                .await
            {
                tracing::error!(%error, "the online sample was not written");
            }
        }
    });
    tokio::spawn(async move {
        loop {
            let now = app.clock.now();
            let next = clock::next_daily(now);
            tokio::time::sleep(Duration::from_secs((next - now) as u64)).await;
            match app.daily().await {
                Ok(report) => tracing::info!(
                    day = %report.day,
                    deleted = report.deleted,
                    backup = report.backup.is_some(),
                    "daily job done"
                ),
                Err(error) => tracing::error!(%error, "the daily job failed"),
            }
        }
    });
}
