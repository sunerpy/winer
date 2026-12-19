//! `winer-stats`:
//!
//! - `serve --config <config.toml>`: the two listeners and the jobs, until SIGTERM or Ctrl-C;
//! - `daily --config <config.toml>`: the daily job once, now;
//! - `hash-password`: an argon2id hash of the password read from stdin, for `admin.argon2`;
//! - `totp-secret`: a new TOTP secret, written to the file named, and the `otpauth://` URI to
//!   enrol it with, printed once to the terminal (never to a log).

use std::{
    io::{self, BufRead as _, Write as _},
    net::SocketAddr,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
};

use argon2::{Argon2, PasswordHasher as _, password_hash::SaltString};
use ring::rand::SecureRandom as _;
use winer_stats::{
    App, admin,
    clock::SystemClock,
    config::{self, Config},
    db::Db,
    ip2region::Xdb,
    limits::Limits,
    rejects::Rejects,
    report, totp,
};

const USAGE: &str = "usage: winer-stats serve --config <config.toml>
       winer-stats daily --config <config.toml>
       winer-stats hash-password            (reads the password from stdin)
       winer-stats totp-secret <file>       (writes the secret there, prints the URI once)";

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(io::stderr)
        .with_target(false)
        .with_ansi(false)
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["serve", "--config", path] => run(Path::new(path), false),
        ["daily", "--config", path] => run(Path::new(path), true),
        ["hash-password"] => hash_password(),
        ["totp-secret", file] => totp_secret(Path::new(file)),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn app(path: &Path) -> Result<(Config, Arc<App>), String> {
    let config = Config::load(path).map_err(|error| error.to_string())?;
    let dir = path.parent().unwrap_or(Path::new(".")).to_owned();
    let masters = config::load_masters(&config, &dir).map_err(|error| error.to_string())?;
    let secrets = config::load_admin(&config, &dir).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(&config.state_dir)
        .map_err(|error| format!("{}: {error}", config.state_dir.display()))?;
    let db = Db::open(&config.state_dir.join("stats.db")).map_err(|error| error.to_string())?;
    let regions = match &config.ip2region {
        Some(file) => match Xdb::open(file) {
            Ok(xdb) => Some(xdb),
            Err(error) => {
                tracing::warn!(%error, "no IP database: every region is empty until it is installed");
                None
            }
        },
        None => {
            tracing::warn!("no IP database configured: every region is empty");
            None
        }
    };
    let app = Arc::new(App {
        clock: Arc::new(SystemClock),
        db,
        masters,
        quarantine: config.quarantined(),
        limits: Limits::default(),
        regions,
        rejects: Rejects::default(),
        admin: admin::Admin::new(secrets),
        backups: config.state_dir.join("backups"),
    });
    Ok((config, app))
}

fn run(path: &Path, daily_only: bool) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime.block_on(async {
        let (config, app) = app(path)?;
        if daily_only {
            let report = app.daily().await.map_err(|error| error.to_string())?;
            println!(
                "{}: {} device(s) deleted, backup {}",
                report.day,
                report.deleted,
                report
                    .backup
                    .map_or("failed".into(), |path| path.display().to_string())
            );
            return Ok(());
        }
        serve(config, app).await
    })
}

async fn serve(config: Config, app: Arc<App>) -> Result<(), String> {
    let bind = |address: SocketAddr| async move {
        tokio::net::TcpListener::bind(address)
            .await
            .map_err(|error| format!("port {}: {error}", address.port()))
    };
    let reports = bind(config.report_listen).await?;
    let admin = bind(config.admin_listen).await?;
    tracing::info!(
        report_port = config.report_listen.port(),
        admin_port = config.admin_listen.port(),
        masters = app.masters.len(),
        quarantined = app.quarantine.len(),
        "winer-stats listening on loopback"
    );
    winer_stats::spawn_jobs(app.clone());
    let reports = axum::serve(
        reports,
        report::router(app.clone()).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown());
    let admin = axum::serve(admin, admin::router(app.clone())).with_graceful_shutdown(shutdown());
    let (reports, admin) = tokio::join!(reports, admin);
    app.rejects.flush(&app.db).await;
    tracing::info!("winer-stats stopped");
    reports.and(admin).map_err(|error| error.to_string())
}

async fn shutdown() {
    let interrupt = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("SIGTERM can be watched");
        tokio::select! {
            _ = interrupt => {}
            _ = terminate.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = interrupt.await;
}

fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0u8; N];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "the system gave no randomness".to_owned())?;
    Ok(bytes)
}

fn hash_password() -> Result<(), String> {
    eprint!("password: ");
    let _ = io::stderr().flush();
    let mut password = String::new();
    io::stdin()
        .lock()
        .read_line(&mut password)
        .map_err(|error| error.to_string())?;
    let password = password.trim_end_matches(['\r', '\n']);
    if password.chars().count() < 12 {
        return Err("use a password of 12 characters or more".into());
    }
    let salt = SaltString::encode_b64(&random::<16>()?).map_err(|error| error.to_string())?;
    let hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|error| error.to_string())?;
    println!("{hash}");
    Ok(())
}

fn totp_secret(file: &Path) -> Result<(), String> {
    let secret = random::<20>()?;
    write_private(file, &format!("{}\n", totp::base32_encode(&secret)))?;
    println!("Enrol this in an authenticator app (shown once, not logged):");
    println!("{}", totp::uri(&secret, "admin"));
    Ok(())
}

/// Writes a secret readable by its owner alone.
fn write_private(path: &Path, text: &str) -> Result<(), String> {
    let path: PathBuf = path.to_owned();
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options
        .open(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    file.write_all(text.as_bytes())
        .map_err(|error| format!("{}: {error}", path.display()))
}
