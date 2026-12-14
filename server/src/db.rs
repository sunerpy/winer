//! The statistics database: SQLite in WAL mode, one file. It holds install ids, versions,
//! languages, the client flag and the province, and never an IP; the tables are those of the
//! design (`notes.md`), plus `jobs`, when the daily job last ran.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

use rusqlite::{Connection, OptionalExtension as _, params, params_from_iter, types::Value};
use serde::Serialize;
use winer_telemetry::Event;

use crate::clock::{DAY, day_number, day_start, day_text};

/// A device whose last report is a `start` or a `beat` this recent is online: two beats and five
/// minutes.
pub const ONLINE_WINDOW: i64 = 25 * 60;
/// A device's records go this long after it was last seen.
pub const KEEP_DAYS: i64 = 180;
/// Daily backups kept.
pub const BACKUPS: usize = 7;
/// Devices a page of the dashboard lists.
pub const PAGE: i64 = 20;
/// Rows the CSV export holds at most.
pub const CSV_ROWS: i64 = 50_000;

/// `secure_delete` overwrites what a deletion removes with zeros, so a deleted install id stays in
/// no free page of the file; [`checkpoint`] then empties the WAL of the frames that held it.
const SCHEMA: &str = "
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
PRAGMA secure_delete = ON;
CREATE TABLE IF NOT EXISTS devices (
  id          TEXT PRIMARY KEY,
  first_seen  INTEGER NOT NULL,
  last_seen   INTEGER NOT NULL,
  last_event  TEXT NOT NULL CHECK (last_event IN ('start','beat','stop')),
  version     TEXT NOT NULL,
  os_build    TEXT NOT NULL,
  lang        TEXT NOT NULL,
  os_lang     TEXT NOT NULL,
  client      INTEGER NOT NULL,
  region      TEXT NOT NULL,
  beats       INTEGER NOT NULL DEFAULT 0,
  suspect     INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX IF NOT EXISTS devices_last_seen ON devices(last_seen);
CREATE TABLE IF NOT EXISTS device_days (
  day      TEXT NOT NULL,
  id       TEXT NOT NULL,
  version  TEXT NOT NULL,
  os_build TEXT NOT NULL,
  region   TEXT NOT NULL,
  PRIMARY KEY (day, id)
) STRICT, WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS device_days_id ON device_days(id);
CREATE TABLE IF NOT EXISTS online_samples (
  ts INTEGER PRIMARY KEY, online INTEGER NOT NULL, with_client INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS daily_stats (
  day TEXT PRIMARY KEY, dau INTEGER NOT NULL, wau INTEGER NOT NULL, mau INTEGER NOT NULL,
  new_devices INTEGER NOT NULL, peak_online INTEGER NOT NULL
) STRICT;
CREATE TABLE IF NOT EXISTS rejects (
  day TEXT NOT NULL, reason TEXT NOT NULL, n INTEGER NOT NULL, PRIMARY KEY (day, reason)
) STRICT, WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS jobs (
  name TEXT PRIMARY KEY, at INTEGER NOT NULL, deleted INTEGER NOT NULL
) STRICT;
";

/// The database, one connection behind a lock; the async side reaches it through [`Db::call`].
#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
    path: PathBuf,
}

impl Db {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            path: path.to_owned(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// `work` on the blocking pool.
    pub async fn call<T, F>(&self, work: F) -> rusqlite::Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
    {
        let db = self.clone();
        tokio::task::spawn_blocking(move || work(&db.lock()))
            .await
            .unwrap_or(Err(rusqlite::Error::InvalidQuery))
    }
}

/// One report as it is written.
#[derive(Debug, Clone)]
pub struct Record {
    pub id: String,
    pub at: i64,
    pub event: Event,
    pub version: String,
    pub os: String,
    pub lang: String,
    pub os_lang: String,
    pub client: bool,
    pub region: String,
    /// Written for a new device past its IP's limit; a known device keeps its own.
    pub suspect: bool,
}

pub fn exists(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    conn.query_row("SELECT 1 FROM devices WHERE id = ?1", [id], |_| Ok(()))
        .optional()
        .map(|found| found.is_some())
}

pub fn record(conn: &Connection, record: &Record) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO devices (id, first_seen, last_seen, last_event, version, os_build, lang, os_lang, client, region, beats, suspect)
         VALUES (?1, ?2, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
         ON CONFLICT(id) DO UPDATE SET
           last_seen = excluded.last_seen, last_event = excluded.last_event,
           version = excluded.version, os_build = excluded.os_build, lang = excluded.lang,
           os_lang = excluded.os_lang, client = excluded.client, region = excluded.region,
           beats = beats + excluded.beats",
        params![
            record.id,
            record.at,
            record.event.as_str(),
            record.version,
            record.os,
            record.lang,
            record.os_lang,
            record.client,
            record.region,
            i64::from(record.event == Event::Beat),
            record.suspect,
        ],
    )?;
    conn.execute(
        "INSERT INTO device_days (day, id, version, os_build, region) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(day, id) DO UPDATE SET version = excluded.version, os_build = excluded.os_build, region = excluded.region",
        params![
            day_text(day_number(record.at)),
            record.id,
            record.version,
            record.os,
            record.region
        ],
    )?;
    Ok(())
}

/// A deletion asked for by e-mail with the full install id: its device and its days.
pub fn delete_device(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    conn.execute("DELETE FROM device_days WHERE id = ?1", [id])?;
    let deleted = conn.execute("DELETE FROM devices WHERE id = ?1", [id])? > 0;
    checkpoint(conn)?;
    Ok(deleted)
}

/// Writes the WAL into the database and truncates it, so no older frame keeps what was deleted.
pub fn checkpoint(conn: &Connection) -> rusqlite::Result<()> {
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
}

/// Online devices, and those of them connected to the client; suspects left out.
pub fn count_online(conn: &Connection, now: i64) -> rusqlite::Result<(i64, i64)> {
    conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(client), 0) FROM devices
         WHERE last_event IN ('start','beat') AND last_seen >= ?1 AND suspect = 0",
        [now - ONLINE_WINDOW],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

/// The ten-minute sample of who is online, at the sample's own time.
pub fn sample_online(conn: &Connection, now: i64) -> rusqlite::Result<()> {
    let (online, with_client) = count_online(conn, now)?;
    conn.execute(
        "INSERT OR REPLACE INTO online_samples (ts, online, with_client) VALUES (?1, ?2, ?3)",
        params![now - now.rem_euclid(600), online, with_client],
    )?;
    Ok(())
}

/// Adds reject counts for `day`.
pub fn add_rejects(
    conn: &Connection,
    day: &str,
    counts: &[(&'static str, i64)],
) -> rusqlite::Result<()> {
    for (reason, n) in counts {
        conn.execute(
            "INSERT INTO rejects (day, reason, n) VALUES (?1, ?2, ?3)
             ON CONFLICT(day, reason) DO UPDATE SET n = n + excluded.n",
            params![day, reason, n],
        )?;
    }
    Ok(())
}

/// Distinct devices seen within days `from..=to`, suspects left out.
fn active(conn: &Connection, from: i64, to: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COUNT(DISTINCT d.id) FROM device_days d JOIN devices v ON v.id = d.id AND v.suspect = 0
         WHERE d.day >= ?1 AND d.day <= ?2",
        [day_text(from), day_text(to)],
        |row| row.get(0),
    )
}

fn new_devices(conn: &Connection, day: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT COUNT(*) FROM devices WHERE first_seen >= ?1 AND first_seen < ?2 AND suspect = 0",
        [day_start(day), day_start(day + 1)],
        |row| row.get(0),
    )
}

fn peak_online(conn: &Connection, day: i64) -> rusqlite::Result<Option<(i64, i64)>> {
    conn.query_row(
        "SELECT ts, online FROM online_samples WHERE ts >= ?1 AND ts < ?2 ORDER BY online DESC, ts ASC LIMIT 1",
        [day_start(day), day_start(day + 1)],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

/// What the daily job did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DailyReport {
    /// The day its figures were written for.
    pub day: String,
    /// Devices deleted, 180 days after they were last seen.
    pub deleted: i64,
    pub backup: Option<PathBuf>,
}

/// 03:00 in Beijing: yesterday's figures into `daily_stats`, the records of devices not seen for
/// [`KEEP_DAYS`] deleted, and a backup into `backups`, the newest [`BACKUPS`] kept.
pub fn daily(conn: &Connection, now: i64, backups: &Path) -> rusqlite::Result<DailyReport> {
    let today = day_number(now);
    let yesterday = today - 1;
    let dau = active(conn, yesterday, yesterday)?;
    let wau = active(conn, yesterday - 6, yesterday)?;
    let mau = active(conn, yesterday - 29, yesterday)?;
    let new = new_devices(conn, yesterday)?;
    let peak = peak_online(conn, yesterday)?.map_or(0, |(_, online)| online);
    conn.execute(
        "INSERT OR REPLACE INTO daily_stats (day, dau, wau, mau, new_devices, peak_online) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![day_text(yesterday), dau, wau, mau, new, peak],
    )?;
    let cutoff = now - KEEP_DAYS * DAY;
    conn.execute(
        "DELETE FROM device_days WHERE id IN (SELECT id FROM devices WHERE last_seen < ?1)",
        [cutoff],
    )?;
    let deleted = conn.execute("DELETE FROM devices WHERE last_seen < ?1", [cutoff])? as i64;
    conn.execute(
        "DELETE FROM device_days WHERE day < ?1",
        [day_text(today - KEEP_DAYS)],
    )?;
    conn.execute(
        "INSERT OR REPLACE INTO jobs (name, at, deleted) VALUES ('daily', ?1, ?2)",
        params![now, deleted],
    )?;
    checkpoint(conn)?;
    let backup = match backup(conn, backups, &day_text(today)) {
        Ok(path) => Some(path),
        Err(error) => {
            tracing::error!(%error, "daily backup failed");
            None
        }
    };
    Ok(DailyReport {
        day: day_text(yesterday),
        deleted,
        backup,
    })
}

/// `VACUUM INTO` a file of `day`'s, then the newest [`BACKUPS`] kept.
pub fn backup(conn: &Connection, dir: &Path, day: &str) -> rusqlite::Result<PathBuf> {
    fs::create_dir_all(dir)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
    let path = dir.join(format!("winer-stats-{day}.db"));
    let _ = fs::remove_file(&path);
    conn.execute("VACUUM INTO ?1", [path.to_string_lossy()])?;
    let mut names = backup_names(dir);
    names.sort();
    let excess = names.len().saturating_sub(BACKUPS);
    for name in &names[..excess] {
        let _ = fs::remove_file(dir.join(name));
    }
    Ok(path)
}

/// The backups in `dir`, by name (which sorts by day).
pub fn backup_names(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .filter(|name| name.starts_with("winer-stats-") && name.ends_with(".db"))
                .collect()
        })
        .unwrap_or_default()
}

// ---- The dashboard's reads ----

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Peak {
    pub ts: i64,
    pub online: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub now: i64,
    pub registered: i64,
    pub suspect: i64,
    pub online: i64,
    pub online_with_client: i64,
    pub peak_today: Option<Peak>,
    pub dau: i64,
    /// The same weekday a week before.
    pub dau_week_ago: i64,
    pub wau: i64,
    pub mau: i64,
    pub new_today: i64,
    pub new_yesterday: i64,
    pub rejects: Vec<Count>,
    pub storage: Storage,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    pub key: String,
    pub n: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Storage {
    pub db_bytes: u64,
    pub devices: i64,
    pub last_daily: Option<i64>,
    pub last_deleted: Option<i64>,
    pub backups: usize,
    pub newest_backup: Option<String>,
}

pub fn summary(
    conn: &Connection,
    now: i64,
    db_path: &Path,
    backups: &Path,
) -> rusqlite::Result<Summary> {
    let today = day_number(now);
    let count = |sql: &str| -> rusqlite::Result<i64> { conn.query_row(sql, [], |row| row.get(0)) };
    let registered = count("SELECT COUNT(*) FROM devices WHERE suspect = 0")?;
    let suspect = count("SELECT COUNT(*) FROM devices WHERE suspect = 1")?;
    let (online, online_with_client) = count_online(conn, now)?;
    let mut rejects = Vec::new();
    {
        let mut statement = conn.prepare(
            "SELECT reason, SUM(n) FROM rejects WHERE day >= ?1 GROUP BY reason ORDER BY SUM(n) DESC",
        )?;
        let rows = statement.query_map([day_text(today - 29)], |row| {
            Ok(Count {
                key: row.get(0)?,
                n: row.get(1)?,
            })
        })?;
        for row in rows {
            rejects.push(row?);
        }
    }
    let job: Option<(i64, i64)> = conn
        .query_row(
            "SELECT at, deleted FROM jobs WHERE name = 'daily'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let mut names = backup_names(backups);
    names.sort();
    let db_bytes = [
        db_path.to_owned(),
        PathBuf::from(format!("{}-wal", db_path.display())),
    ]
    .iter()
    .filter_map(|path| fs::metadata(path).ok())
    .map(|meta| meta.len())
    .sum();
    Ok(Summary {
        now,
        registered,
        suspect,
        online,
        online_with_client,
        peak_today: peak_online(conn, today)?.map(|(ts, online)| Peak { ts, online }),
        dau: active(conn, today, today)?,
        dau_week_ago: active(conn, today - 7, today - 7)?,
        wau: active(conn, today - 6, today)?,
        mau: active(conn, today - 29, today)?,
        new_today: new_devices(conn, today)?,
        new_yesterday: new_devices(conn, today - 1)?,
        rejects,
        storage: Storage {
            db_bytes,
            devices: registered + suspect,
            last_daily: job.map(|(at, _)| at),
            last_deleted: job.map(|(_, deleted)| deleted),
            backups: names.len(),
            newest_backup: names.last().cloned(),
        },
    })
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub ts: i64,
    pub online: i64,
    pub with_client: i64,
}

pub fn online_samples(conn: &Connection, now: i64, hours: i64) -> rusqlite::Result<Vec<Sample>> {
    let mut statement = conn
        .prepare("SELECT ts, online, with_client FROM online_samples WHERE ts >= ?1 ORDER BY ts")?;
    let rows = statement.query_map([now - hours * 3600], |row| {
        Ok(Sample {
            ts: row.get(0)?,
            online: row.get(1)?,
            with_client: row.get(2)?,
        })
    })?;
    rows.collect()
}

/// What the trend and distribution charts are narrowed to.
#[derive(Debug, Clone, Default)]
pub struct Narrow {
    pub version: Option<String>,
    pub os: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub day: String,
    pub dau: i64,
    pub new_devices: i64,
}

/// Each of the last `days` days, today last: devices seen and new devices. Days the device records
/// still cover are counted from them; older ones come from `daily_stats`.
pub fn daily_series(
    conn: &Connection,
    now: i64,
    days: i64,
    narrow: &Narrow,
) -> rusqlite::Result<Vec<Day>> {
    let today = day_number(now);
    let first = today - days + 1;
    let mut filter = String::new();
    let mut values: Vec<Value> = vec![Value::Text(day_text(first))];
    if let Some(version) = &narrow.version {
        filter.push_str(" AND d.version = ?");
        values.push(Value::Text(version.clone()));
    }
    if let Some(os) = &narrow.os {
        filter.push_str(" AND d.os_build = ?");
        values.push(Value::Text(os.clone()));
    }
    let mut live: BTreeMap<String, i64> = BTreeMap::new();
    {
        let sql = format!(
            "SELECT d.day, COUNT(*) FROM device_days d JOIN devices v ON v.id = d.id AND v.suspect = 0
             WHERE d.day >= ?{filter} GROUP BY d.day"
        );
        let mut statement = conn.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(values.iter()), |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (day, n) = row?;
            live.insert(day, n);
        }
    }
    let mut new: BTreeMap<i64, i64> = BTreeMap::new();
    {
        let mut filter = String::new();
        let mut values: Vec<Value> = vec![Value::Integer(day_start(first))];
        if let Some(version) = &narrow.version {
            filter.push_str(" AND version = ?");
            values.push(Value::Text(version.clone()));
        }
        if let Some(os) = &narrow.os {
            filter.push_str(" AND os_build = ?");
            values.push(Value::Text(os.clone()));
        }
        let sql =
            format!("SELECT first_seen FROM devices WHERE first_seen >= ? AND suspect = 0{filter}");
        let mut statement = conn.prepare(&sql)?;
        let rows =
            statement.query_map(params_from_iter(values.iter()), |row| row.get::<_, i64>(0))?;
        for row in rows {
            *new.entry(day_number(row?)).or_default() += 1;
        }
    }
    let covered = today - KEEP_DAYS + 1;
    let mut out = Vec::new();
    for day in first..=today {
        let text = day_text(day);
        let (dau, new_devices) =
            if day >= covered || narrow.version.is_some() || narrow.os.is_some() {
                (
                    live.get(&text).copied().unwrap_or(0),
                    new.get(&day).copied().unwrap_or(0),
                )
            } else {
                conn.query_row(
                    "SELECT dau, new_devices FROM daily_stats WHERE day = ?1",
                    [&text],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?
                .unwrap_or((0, 0))
            };
        out.push(Day {
            day: text,
            dau,
            new_devices,
        });
    }
    Ok(out)
}

/// What a distribution is by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Version,
    Os,
    Region,
    Lang,
}

impl By {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "version" => Some(Self::Version),
            "os" => Some(Self::Os),
            "region" => Some(Self::Region),
            "lang" => Some(Self::Lang),
            _ => None,
        }
    }

    fn column(self) -> &'static str {
        match self {
            Self::Version => "version",
            Self::Os => "os_build",
            Self::Region => "region",
            Self::Lang => "lang",
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Distribution {
    /// Devices seen within the days asked, each once with its latest values.
    pub total: i64,
    pub rows: Vec<Count>,
}

pub fn distribution(
    conn: &Connection,
    now: i64,
    days: i64,
    by: By,
    narrow: &Narrow,
) -> rusqlite::Result<Distribution> {
    let mut filter = String::new();
    let mut values: Vec<Value> = vec![Value::Integer(now - days * DAY)];
    if let Some(version) = &narrow.version {
        filter.push_str(" AND version = ?");
        values.push(Value::Text(version.clone()));
    }
    if let Some(os) = &narrow.os {
        filter.push_str(" AND os_build = ?");
        values.push(Value::Text(os.clone()));
    }
    let base = format!("FROM devices WHERE last_seen >= ? AND suspect = 0{filter}");
    let total = conn.query_row(
        &format!("SELECT COUNT(*) {base}"),
        params_from_iter(values.iter()),
        |row| row.get(0),
    )?;
    let column = by.column();
    let mut statement = conn.prepare(&format!(
        "SELECT {column}, COUNT(*) AS n {base} GROUP BY {column} ORDER BY n DESC, {column} LIMIT 20"
    ))?;
    let rows = statement.query_map(params_from_iter(values.iter()), |row| {
        Ok(Count {
            key: row.get(0)?,
            n: row.get(1)?,
        })
    })?;
    Ok(Distribution {
        total,
        rows: rows.collect::<rusqlite::Result<_>>()?,
    })
}

/// The device list's filters.
#[derive(Debug, Clone, Default)]
pub struct DeviceFilter {
    /// The start of an install id, up to eight hex digits.
    pub prefix: Option<String>,
    /// `online`, `offline`, `suspect`, or all.
    pub status: Option<String>,
    pub version: Option<String>,
    pub os: Option<String>,
    pub region: Option<String>,
    /// First seen on or after this Beijing day (`YYYY-MM-DD`).
    pub since: Option<String>,
}

/// A device as the dashboard lists it: the install id's first eight digits alone.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRow {
    pub id: String,
    pub version: String,
    pub os: String,
    pub region: String,
    pub lang: String,
    pub os_lang: String,
    pub client: bool,
    pub first_seen: i64,
    pub last_seen: i64,
    pub last_event: String,
    pub beats: i64,
    pub suspect: bool,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevicePage {
    pub total: i64,
    pub page: i64,
    pub page_size: i64,
    pub rows: Vec<DeviceRow>,
}

fn device_where(filter: &DeviceFilter, now: i64) -> (String, Vec<Value>) {
    let mut sql = String::from(" WHERE 1 = 1");
    let mut values = Vec::new();
    if let Some(prefix) = &filter.prefix {
        // Hex digits alone, so the pattern holds no wildcard of its own.
        sql.push_str(" AND id LIKE ?");
        values.push(Value::Text(format!("{prefix}%")));
    }
    let online = format!(
        "last_event IN ('start','beat') AND last_seen >= {}",
        now - ONLINE_WINDOW
    );
    match filter.status.as_deref() {
        Some("online") => sql.push_str(&format!(" AND suspect = 0 AND {online}")),
        Some("offline") => sql.push_str(&format!(" AND suspect = 0 AND NOT ({online})")),
        Some("suspect") => sql.push_str(" AND suspect = 1"),
        _ => {}
    }
    for (column, value) in [
        ("version", &filter.version),
        ("os_build", &filter.os),
        ("region", &filter.region),
    ] {
        if let Some(value) = value {
            sql.push_str(&format!(" AND {column} = ?"));
            values.push(Value::Text(value.clone()));
        }
    }
    if let Some(day) = filter.since.as_deref().and_then(parse_day) {
        sql.push_str(" AND first_seen >= ?");
        values.push(Value::Integer(day_start(day)));
    }
    (sql, values)
}

/// `YYYY-MM-DD` as a day number.
pub fn parse_day(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let (y, m, d) = (
        parts.next()?.parse::<i64>().ok()?,
        parts.next()?.parse::<i64>().ok()?,
        parts.next()?.parse::<i64>().ok()?,
    );
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Days from civil (Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let day = era * 146_097 + doe - 719_468;
    (day_text(day) == text).then_some(day)
}

fn device_row(row: &rusqlite::Row<'_>, now: i64) -> rusqlite::Result<DeviceRow> {
    let id: String = row.get(0)?;
    let last_seen: i64 = row.get(8)?;
    let last_event: String = row.get(9)?;
    let suspect: bool = row.get(11)?;
    Ok(DeviceRow {
        id: id.chars().take(8).collect(),
        version: row.get(1)?,
        os: row.get(2)?,
        region: row.get(3)?,
        lang: row.get(4)?,
        os_lang: row.get(5)?,
        client: row.get(6)?,
        first_seen: row.get(7)?,
        online: !suspect && last_event != "stop" && last_seen >= now - ONLINE_WINDOW,
        last_seen,
        last_event,
        beats: row.get(10)?,
        suspect,
    })
}

const DEVICE_COLUMNS: &str = "id, version, os_build, region, lang, os_lang, client, first_seen, last_seen, last_event, beats, suspect";

pub fn devices(
    conn: &Connection,
    now: i64,
    filter: &DeviceFilter,
    page: i64,
) -> rusqlite::Result<DevicePage> {
    let (sql, values) = device_where(filter, now);
    let total = conn.query_row(
        &format!("SELECT COUNT(*) FROM devices{sql}"),
        params_from_iter(values.iter()),
        |row| row.get(0),
    )?;
    let page = page.max(1);
    let mut statement = conn.prepare(&format!(
        "SELECT {DEVICE_COLUMNS} FROM devices{sql} ORDER BY last_seen DESC, id LIMIT {PAGE} OFFSET {}",
        (page - 1) * PAGE
    ))?;
    let rows = statement.query_map(params_from_iter(values.iter()), |row| device_row(row, now))?;
    Ok(DevicePage {
        total,
        page,
        page_size: PAGE,
        rows: rows.collect::<rusqlite::Result<_>>()?,
    })
}

pub fn devices_all(
    conn: &Connection,
    now: i64,
    filter: &DeviceFilter,
) -> rusqlite::Result<Vec<DeviceRow>> {
    let (sql, values) = device_where(filter, now);
    let mut statement = conn.prepare(&format!(
        "SELECT {DEVICE_COLUMNS} FROM devices{sql} ORDER BY last_seen DESC, id LIMIT {CSV_ROWS}"
    ))?;
    let rows = statement.query_map(params_from_iter(values.iter()), |row| device_row(row, now))?;
    rows.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_797_350_400 + 15 * 3600; // 2026-12-16 15:00 Beijing

    fn record(id: &str, at: i64, event: Event) -> Record {
        Record {
            id: id.into(),
            at,
            event,
            version: "0.0.28".into(),
            os: "10.0.26100".into(),
            lang: "zh-CN".into(),
            os_lang: "zh-CN".into(),
            client: true,
            region: "广东省".into(),
            suspect: false,
        }
    }

    fn db() -> (tempfile::TempDir, Db) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("stats.db")).unwrap();
        (dir, db)
    }

    #[test]
    fn a_device_is_online_for_twenty_five_minutes_after_a_start_or_beat() {
        let (_dir, db) = db();
        let conn = db.lock();
        super::record(&conn, &record("a", NOW, Event::Start)).unwrap();
        super::record(&conn, &record("b", NOW - ONLINE_WINDOW - 1, Event::Beat)).unwrap();
        super::record(&conn, &record("c", NOW, Event::Stop)).unwrap();
        let mut suspect = record("d", NOW, Event::Beat);
        suspect.suspect = true;
        super::record(&conn, &suspect).unwrap();
        assert_eq!(count_online(&conn, NOW).unwrap(), (1, 1));
        assert_eq!(
            count_online(&conn, NOW + ONLINE_WINDOW + 1).unwrap(),
            (0, 0)
        );
        super::record(&conn, &record("a", NOW + 600, Event::Beat)).unwrap();
        let beats: i64 = conn
            .query_row("SELECT beats FROM devices WHERE id = 'a'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(beats, 1);
    }

    #[test]
    fn a_deleted_device_leaves_its_install_id_in_no_file() {
        let (dir, db) = db();
        let conn = db.lock();
        let asked = "7f3c9a2e-5b1d-4c8e-9a0f-3e6b2d1c41d8";
        let expired = "0a1b2c3d-5b1d-4c8e-9a0f-3e6b2d1c41d8";
        super::record(&conn, &record(asked, NOW, Event::Start)).unwrap();
        super::record(
            &conn,
            &record(expired, NOW - KEEP_DAYS * DAY - 1, Event::Start),
        )
        .unwrap();
        for n in 0..50 {
            super::record(&conn, &record(&format!("kept-{n}"), NOW, Event::Start)).unwrap();
        }
        assert!(delete_device(&conn, asked).unwrap());
        let holds = |file: &Path, id: &str| {
            fs::read(file).is_ok_and(|data| data.windows(id.len()).any(|w| w == id.as_bytes()))
        };
        for file in ["stats.db", "stats.db-wal"] {
            assert!(
                !holds(&dir.path().join(file), asked),
                "{file} holds the id deleted on request"
            );
        }
        let backups = dir.path().join("backups");
        assert_eq!(daily(&conn, NOW, &backups).unwrap().deleted, 1);
        let files = [
            dir.path().join("stats.db"),
            dir.path().join("stats.db-wal"),
            backups.join(format!("winer-stats-{}.db", day_text(day_number(NOW)))),
        ];
        assert!(files[2].exists(), "the backup was written");
        for file in &files {
            for id in [asked, expired] {
                assert!(!holds(file, id), "{} still holds {id}", file.display());
            }
        }
        assert!(exists(&conn, "kept-7").unwrap());
    }

    #[test]
    fn days_parse_back() {
        assert_eq!(parse_day("2026-12-16"), Some(day_number(NOW)));
        assert_eq!(parse_day("2026-02-30"), None);
        assert_eq!(parse_day("2026-12"), None);
        assert_eq!(parse_day("x"), None);
    }

    #[test]
    fn the_daily_job_writes_yesterday_deletes_the_long_gone_and_keeps_seven_backups() {
        let (dir, db) = db();
        let conn = db.lock();
        let yesterday = NOW - DAY;
        super::record(&conn, &record("kept", yesterday, Event::Start)).unwrap();
        super::record(
            &conn,
            &record("gone", NOW - KEEP_DAYS * DAY - 1, Event::Beat),
        )
        .unwrap();
        sample_online(&conn, yesterday).unwrap();
        let backups = dir.path().join("backups");
        for day in 0..9 {
            fs::create_dir_all(&backups).unwrap();
            fs::write(backups.join(format!("winer-stats-2026-11-0{day}.db")), b"").unwrap();
        }
        let report = daily(&conn, NOW, &backups).unwrap();
        assert_eq!(report.day, day_text(day_number(yesterday)));
        assert_eq!(report.deleted, 1);
        assert!(!exists(&conn, "gone").unwrap() && exists(&conn, "kept").unwrap());
        let gone_days: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM device_days WHERE id = 'gone'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(gone_days, 0);
        let (dau, new, peak): (i64, i64, i64) = conn
            .query_row(
                "SELECT dau, new_devices, peak_online FROM daily_stats WHERE day = ?1",
                [&report.day],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!((dau, new, peak), (1, 1, 1));
        let mut names = backup_names(&backups);
        names.sort();
        assert_eq!(names.len(), BACKUPS);
        assert_eq!(
            names.last().unwrap(),
            &format!("winer-stats-{}.db", day_text(day_number(NOW)))
        );
        let restored = Connection::open(report.backup.unwrap()).unwrap();
        assert!(
            exists(&restored, "kept").unwrap(),
            "the backup opens and holds the data"
        );
    }
}
