//! The history kept on this machine (战绩缓存): the games of one's own, of the players looked at
//! on the History page and of those met in champ select, in a game or in the lobby, in one SQLite
//! file under the app's local data (`%LOCALAPPDATA%\app.winer.desktop\history\history.db`). A
//! finished game never changes, so a game kept is never read again; only a list's top grows, and
//! it is confirmed with the server by reading its newest ten ([`CHECK_PLACES`]). With no client,
//! what is kept is shown as it stood when it was last confirmed.
//!
//! What is kept belongs to the account signed in when it was read (`viewer`), as the memory
//! cache's does (`history::HistoryCache::scope`); each game once per account and shard, shared by
//! every list that holds it. Ratings, awards and form are never kept: they are worked out from the
//! games each time, so a change to the model reaches the games kept before it.
//!
//! The file is a copy of the server's data and nothing more. One made by a newer winer, or found
//! damaged after a run that did not end cleanly, is set aside and made again; a failure while it
//! is in use stops the cache for the run, and the history is read from the server as before.

use std::{
    collections::HashSet,
    fs, io,
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
};

use flate2::{Compression, read::DeflateDecoder, write::DeflateEncoder};
use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension, Transaction, params};
use tracing::{debug, info, warn};

use crate::{
    model::{Game, RankedEntry, RankedStats, Summoner},
    sgp,
    view::{
        HistoryStoreProblem, HistoryStoreReport, HistoryTrim, RiotId, StoredKind, StoredPlayer,
        StoredShare,
    },
};

/// The file's tables as this winer writes them (`PRAGMA user_version`). A later schema migrates
/// forward from each earlier one; a file of a later one than this is set aside.
pub const SCHEMA: i64 = 1;
/// Under the folder the shell names (`history`).
pub const FILE: &str = "history.db";
/// A file found damaged, kept until the next start.
pub const CORRUPT: &str = "history.db.corrupt";
/// A newer winer's file, set aside when an older one runs (a downgrade), kept until the next
/// start: nothing reads it again.
pub const NEWER: &str = "history.db.newer";
/// The newest places read to confirm a list's top: one request of ten, or ten single games while
/// the server is too busy for pages (`service::history_page`).
pub const CHECK_PLACES: u32 = 10;
/// How far down a check reads when all of the newest ten are new to the list; past it the list is
/// read again from the top, as the window's own list is when its top does not reach back
/// (`reading.ts`'s `mergeTop`).
pub const CHECK_MOST: u32 = 100;
/// A list's top is confirmed again after this long, as the memory cache's newest page is
/// (`history::NEWEST_TTL`); a player who has just finished a game is confirmed at once
/// ([`HistoryStore::expire`]).
pub const CHECK_EVERY_MS: i64 = 90_000;
/// Past the cap, players go until the file is down to this share of it.
const TRIM_TO: (u64, u64) = (9, 10);
/// The user's own oldest places removed at a time, once nobody else is left to remove.
const OWN_BATCH: i64 = 10;

const TABLES: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE games (
  viewer   TEXT    NOT NULL,
  platform TEXT    NOT NULL,
  game_id  INTEGER NOT NULL,
  created  INTEGER NOT NULL,
  queue_id INTEGER NOT NULL,
  trim     INTEGER NOT NULL,
  body     BLOB    NOT NULL,
  bytes    INTEGER NOT NULL,
  PRIMARY KEY (viewer, platform, game_id)
) WITHOUT ROWID;
CREATE TABLE players (
  viewer TEXT NOT NULL, platform TEXT NOT NULL, puuid TEXT NOT NULL,
  kind       INTEGER NOT NULL,
  game_name  TEXT, tag_line TEXT,
  name_key   TEXT,
  level INTEGER, icon_id INTEGER, private INTEGER,
  ranked     TEXT,  ranked_at INTEGER,
  listed     INTEGER NOT NULL,
  complete   INTEGER NOT NULL,
  checked_at INTEGER,
  used_at    INTEGER NOT NULL,
  PRIMARY KEY (viewer, platform, puuid)
) WITHOUT ROWID;
CREATE INDEX players_evict ON players (viewer, kind DESC, used_at);
CREATE INDEX players_name  ON players (viewer, name_key);
CREATE TABLE entries (
  viewer TEXT NOT NULL, platform TEXT NOT NULL, puuid TEXT NOT NULL,
  seq INTEGER NOT NULL, game_id INTEGER NOT NULL,
  PRIMARY KEY (viewer, platform, puuid, seq)
) WITHOUT ROWID;
CREATE INDEX entries_game ON entries (viewer, platform, game_id);
CREATE TABLE catalog (version TEXT PRIMARY KEY, body BLOB NOT NULL, saved_at INTEGER NOT NULL) WITHOUT ROWID;
";

/// Whose list, on which shard, of whom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key<'a> {
    pub viewer: &'a str,
    pub platform: &'a str,
    pub puuid: &'a str,
}

/// One place of a list as the server sent it: a game and what is kept of it ([`sgp::trim`]'s
/// JSON).
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub game_id: i64,
    pub created: i64,
    pub queue_id: i64,
    pub json: Vec<u8>,
}

/// A page read to be kept ([`sgp::Page::kept`]) as places: `None` where the server listed a game it
/// never recorded. `None` for a page with a game but nothing kept of it.
pub fn places(entries: &[Option<Game>], kept: &[Option<Vec<u8>>]) -> Option<Vec<Option<Place>>> {
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| match entry {
            None => Some(None),
            Some(game) => {
                let json = kept.get(index)?.as_ref()?;
                Some(Some(Place {
                    game_id: game.game_id,
                    created: game.game_creation,
                    queue_id: game.queue_id,
                    json: json.clone(),
                }))
            }
        })
        .collect()
}

/// What a list kept holds from a place on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    /// From the place asked for, as many as asked or as the list has: `None` where the server
    /// listed a game it never recorded.
    pub entries: Vec<Option<Game>>,
    /// Places kept in all.
    pub listed: u32,
    /// The list goes back to the start of the player's history.
    pub complete: bool,
    /// When the top was last confirmed, epoch milliseconds.
    pub checked_at: Option<i64>,
}

/// A player's list as kept, without its games.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListState {
    pub kind: StoredKind,
    pub listed: u32,
    pub complete: bool,
    pub checked_at: Option<i64>,
    pub used_at: i64,
}

/// What putting a page of the newest places on a list came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merge {
    /// Nothing was kept of the player: the page is their list now.
    Started,
    /// The list's top is the page's: nothing new.
    Same,
    /// That many new places went on top; every place kept stays as it was.
    Added(u32),
    /// The page does not reach back into the list (more than its length of new games): nothing
    /// changed. Read further down, or [`HistoryStore::replace`] the list.
    NoOverlap,
}

/// A player's identity and rank as last read, for a summary with no client.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub summoner: Summoner,
    pub ranked: Option<RankedStats>,
    pub ranked_at: Option<i64>,
}

#[derive(Debug, thiserror::Error)]
enum StoreError {
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl StoreError {
    /// Whether the store is to stop for the run, and why: a damaged file, a full disk, a file that
    /// cannot be read or written. Anything else is one request's failure.
    fn problem(&self) -> Option<HistoryStoreProblem> {
        match self {
            Self::Io(_) => Some(HistoryStoreProblem::Failed),
            Self::Sql(error) => match error.sqlite_error_code()? {
                ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase => {
                    Some(HistoryStoreProblem::Damaged)
                }
                ErrorCode::DiskFull => Some(HistoryStoreProblem::Full),
                ErrorCode::SystemIoFailure
                | ErrorCode::CannotOpen
                | ErrorCode::ReadOnly
                | ErrorCode::PermissionDenied => Some(HistoryStoreProblem::Failed),
                _ => None,
            },
        }
    }
}

type Result<T> = std::result::Result<T, StoreError>;

#[derive(Default)]
struct State {
    db: Option<Connection>,
    /// Off: the switch is off, or the file failed in a way that stops the cache for the run.
    problem: Option<HistoryStoreProblem>,
    /// Reads go on, writes do not (a full disk).
    read_only: bool,
    /// The last run did not end cleanly: [`HistoryStore::check`] looks the file over.
    unclean: bool,
}

/// The history cache. Every call into the file is a blocking one: the service makes them off its
/// runtime. Whether it is open and which tops are due are asked from the runtime too, so they
/// never wait for the connection, which a long call (a lower cap's trim) holds for seconds.
pub struct HistoryStore {
    dir: PathBuf,
    state: Mutex<State>,
    /// `State::db` is there, as of the last call that changed it.
    open: AtomicBool,
    /// It is there and takes writes (not a full disk).
    writable: AtomicBool,
    /// Lists whose top is to be confirmed at the next look, whatever its age: their player has
    /// just finished a game, or the user asked (刷新战绩).
    due: Mutex<HashSet<(String, String, String)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl HistoryStore {
    /// The cache in `dir`, its file opened or made. One that cannot be opened keeps nothing this
    /// run and says why ([`HistoryStore::problem`]).
    pub fn open(dir: impl Into<PathBuf>) -> Self {
        let store = Self::closed(dir);
        store.start();
        store
    }

    /// The cache in `dir` with nothing open: the switch is off.
    pub fn closed(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            state: Mutex::new(State::default()),
            open: AtomicBool::new(false),
            writable: AtomicBool::new(false),
            due: Mutex::default(),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self) -> PathBuf {
        self.dir.join(FILE)
    }

    /// Whether the file is open.
    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::Acquire)
    }

    /// Whether the file is open and takes writes: not after a full disk, for the rest of the run.
    pub fn is_writable(&self) -> bool {
        self.writable.load(Ordering::Acquire)
    }

    /// Says what `state` holds now to [`is_open`](Self::is_open) and
    /// [`is_writable`](Self::is_writable).
    fn publish(&self, state: &State) {
        self.open.store(state.db.is_some(), Ordering::Release);
        self.writable
            .store(state.db.is_some() && !state.read_only, Ordering::Release);
    }

    /// Stops the store for the run where `error` says the file cannot go on ([`fail`]).
    fn fail(&self, state: &mut State, error: &StoreError) {
        fail(state, error);
        self.publish(state);
    }

    /// Fails as a call does when SQLite answers `code` (`rusqlite::ffi::SQLITE_*`).
    #[cfg(test)]
    pub(crate) fn fail_with(&self, code: std::ffi::c_int) {
        let error = StoreError::Sql(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(code),
            None,
        ));
        self.fail(&mut lock(&self.state), &error);
    }

    /// What the cache has to say: made again at this start, or stopped for the run.
    pub fn problem(&self) -> Option<HistoryStoreProblem> {
        lock(&self.state).problem
    }

    /// Opens the file, or makes it; the files the last run set aside go first.
    pub fn start(&self) {
        let mut state = lock(&self.state);
        if state.db.is_some() {
            return;
        }
        let _ = fs::remove_file(self.dir.join(CORRUPT));
        let _ = fs::remove_file(self.dir.join(NEWER));
        match self.connect() {
            Ok((db, unclean, newer)) => {
                state.db = Some(db);
                state.unclean = unclean;
                state.read_only = false;
                state.problem = newer.then_some(HistoryStoreProblem::Newer);
            }
            // Not a database any longer: made again, as one the check finds damaged.
            Err(error) if error.problem() == Some(HistoryStoreProblem::Damaged) => {
                warn!(%error, "the history cache does not open as a database; making it again");
                self.rebuild(&mut state, HistoryStoreProblem::Rebuilt);
            }
            Err(error) => {
                warn!(%error, "the history cache did not open");
                state.problem = Some(error.problem().unwrap_or(HistoryStoreProblem::Failed));
            }
        }
        self.publish(&state);
    }

    /// Opens the file, setting aside a newer winer's, and readies it: the tables, the mark of a
    /// run under way, the games no list holds removed. Returns the connection, whether the last
    /// run did not end cleanly, and whether a newer file was set aside.
    fn connect(&self) -> Result<(Connection, bool, bool)> {
        fs::create_dir_all(&self.dir)?;
        let path = self.path();
        let mut db = connection(&path)?;
        let mut newer = false;
        let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let tables: i64 = db.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table'",
            [],
            |row| row.get(0),
        )?;
        if version > SCHEMA || (version == 0 && tables > 0) {
            // A later winer's tables, or tables this winer never made: a copy of the server's
            // data either way, put aside rather than read wrong.
            drop(db);
            warn!(
                version,
                "the history cache is not this winer's; setting it aside"
            );
            set_aside(&path, &self.dir.join(NEWER))?;
            db = connection(&path)?;
            newer = version > SCHEMA;
        }
        let made = migrate(&mut db)?;
        let unclean = !made && meta(&db, "clean_exit")?.as_deref() != Some("1");
        set_meta(&db, "clean_exit", "0")?;
        set_meta(&db, "trim_version", &sgp::TRIM_VERSION.to_string())?;
        let orphans = db.execute(
            "DELETE FROM games WHERE NOT EXISTS (SELECT 1 FROM entries e
               WHERE e.viewer = games.viewer AND e.platform = games.platform
                 AND e.game_id = games.game_id)",
            [],
        )?;
        if orphans > 0 {
            debug!(orphans, "games no list holds removed");
        }
        Ok((db, unclean, newer))
    }

    /// After a run that did not end cleanly, SQLite's quick check of the file, on a connection of
    /// its own so lookups go on meanwhile. A damaged file is renamed [`CORRUPT`] and made again,
    /// and [`problem`](Self::problem) says so. Returns whether the file was found sound.
    pub fn check(&self) -> bool {
        if !lock(&self.state).unclean {
            return true;
        }
        let path = self.path();
        let checked = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .and_then(|db| db.query_row("PRAGMA quick_check", [], |row| row.get::<_, String>(0)));
        let sound = match checked {
            Ok(answer) => answer == "ok",
            Err(error) => !matches!(
                StoreError::from(error).problem(),
                Some(HistoryStoreProblem::Damaged)
            ),
        };
        let mut state = lock(&self.state);
        state.unclean = false;
        if !sound {
            warn!("the history cache was found damaged; making it again");
            self.rebuild(&mut state, HistoryStoreProblem::Rebuilt);
            self.publish(&state);
        }
        sound
    }

    /// Renames a damaged file [`CORRUPT`] and makes a new one.
    fn rebuild(&self, state: &mut State, problem: HistoryStoreProblem) {
        state.db = None;
        let path = self.path();
        if let Err(error) = set_aside(&path, &self.dir.join(CORRUPT)) {
            warn!(%error, "the damaged history cache was not set aside");
        }
        match self.connect() {
            Ok((db, _, _)) => {
                state.db = Some(db);
                state.read_only = false;
                state.problem = Some(problem);
            }
            Err(error) => {
                warn!(%error, "the history cache was not made again");
                state.problem = Some(error.problem().unwrap_or(HistoryStoreProblem::Failed));
            }
        }
    }

    /// winer exits: the run ended cleanly, and the file is closed. A file found damaged meanwhile
    /// is not marked, so the next start checks it.
    pub fn close(&self) {
        let mut state = lock(&self.state);
        if let Some(db) = state.db.take()
            && state.problem != Some(HistoryStoreProblem::Damaged)
            && let Err(error) = set_meta(&db, "clean_exit", "1")
        {
            debug!(%error, "the history cache's clean exit was not marked");
        }
        self.publish(&state);
    }

    /// The switch went off: the file is closed and removed, with its WAL and the files set aside
    /// (damaged, or a newer winer's), which hold other players' games too.
    pub fn remove(&self) {
        let mut state = lock(&self.state);
        state.db = None;
        lock(&self.due).clear();
        state.problem = None;
        state.read_only = false;
        state.unclean = false;
        self.publish(&state);
        for name in [
            FILE.to_owned(),
            format!("{FILE}-wal"),
            format!("{FILE}-shm"),
            CORRUPT.to_owned(),
            NEWER.to_owned(),
        ] {
            match fs::remove_file(self.dir.join(&name)) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => warn!(%error, name, "a history cache file was not removed"),
            }
        }
        info!("the history cache was removed");
    }

    /// 清除战绩缓存: everything goes, the user's own games too, and the file starts again empty.
    pub fn clear(&self) {
        self.remove();
        self.start();
    }

    fn read<T>(&self, default: T, work: impl FnOnce(&Connection) -> Result<T>) -> T {
        let mut state = lock(&self.state);
        let Some(db) = state.db.as_ref() else {
            return default;
        };
        match work(db) {
            Ok(value) => value,
            Err(error) => {
                self.fail(&mut state, &error);
                default
            }
        }
    }

    fn write<T>(&self, default: T, work: impl FnOnce(&mut State) -> Result<T>) -> T {
        let mut state = lock(&self.state);
        if state.db.is_none() || state.read_only {
            return default;
        }
        match work(&mut state) {
            Ok(value) => value,
            Err(error) => {
                self.fail(&mut state, &error);
                default
            }
        }
    }

    /// The account last connected and its shard, whose history is shown with no client.
    pub fn last_viewer(&self) -> Option<(String, String)> {
        self.read(None, |db| {
            let viewer = meta(db, "last_viewer")?.filter(|viewer| !viewer.is_empty());
            let platform = meta(db, "last_platform")?.unwrap_or_default();
            Ok(viewer.map(|viewer| (viewer, platform)))
        })
    }

    /// `viewer` signed in, on `platform`.
    pub fn remember_viewer(&self, viewer: &str, platform: &str) {
        if viewer.is_empty() {
            return;
        }
        self.write((), |state| {
            let db = state.db.as_ref().expect("open");
            set_meta(db, "last_viewer", viewer)?;
            set_meta(db, "last_platform", &platform.to_ascii_uppercase())?;
            Ok(())
        });
    }

    /// `key`'s list as kept, without its games; `None` for a player not kept.
    pub fn state(&self, key: Key) -> Option<ListState> {
        self.read(None, |db| list_state(db, key))
    }

    /// Whether `key`'s top is to be confirmed now: never confirmed, last confirmed past
    /// [`CHECK_EVERY_MS`] before `now`, or due since its player finished a game.
    /// A confirmation after `now` is one a clock since put back made: confirmed again.
    pub fn needs_check(&self, key: Key, now: i64) -> bool {
        let due = lock(&self.due).contains(&owned(key));
        due || self.state(key).is_none_or(|list| {
            list.checked_at
                .is_none_or(|at| now < at || now - at >= CHECK_EVERY_MS)
        })
    }

    /// `puuids`' tops are to be confirmed at the next look: they have just finished a game, or the
    /// user asked for theirs again.
    pub fn expire<'a>(
        &self,
        viewer: &str,
        platform: &str,
        puuids: impl IntoIterator<Item = &'a str>,
    ) {
        let mut due = lock(&self.due);
        for puuid in puuids {
            due.insert((
                viewer.to_owned(),
                platform.to_ascii_uppercase(),
                puuid.to_owned(),
            ));
        }
    }

    /// `count` places of `key`'s list from the `begin`-th newest, as many as are kept. A game that
    /// no longer reads (damaged, or kept by a rule this winer cannot read) goes, and the list ends
    /// before it, to be read on from the server. `None` for a player not kept.
    pub fn list(&self, key: Key, begin: u32, count: u32) -> Option<Kept> {
        self.write_or_read(None, |db| read_list(db, key, begin, count))
    }

    /// Reads that may have to write (a game that no longer reads is let go); read-only, they read.
    fn write_or_read<T>(&self, default: T, work: impl FnOnce(&mut Connection) -> Result<T>) -> T {
        let mut state = lock(&self.state);
        let Some(db) = state.db.as_mut() else {
            return default;
        };
        match work(db) {
            Ok(value) => value,
            Err(error) => {
                self.fail(&mut state, &error);
                default
            }
        }
    }

    /// One game as kept for `viewer` on `platform`, for its scoreboard.
    pub fn game(&self, viewer: &str, platform: &str, game_id: i64) -> Option<Game> {
        self.read(None, |db| {
            let body: Option<Vec<u8>> = db
                .query_row(
                    "SELECT body FROM games WHERE viewer = ?1 AND platform = ?2 AND game_id = ?3",
                    params![viewer, platform, game_id],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(body.and_then(|body| decode(&body)))
        })
    }

    /// Puts the newest places the server sent of `key`'s history on top of the list kept, or makes
    /// them the list when none is ([`Merge`]); the top is confirmed as of `now` unless the page did
    /// not reach back into the list. `more`: the server may have more after the page.
    pub fn put_top(
        &self,
        key: Key,
        kind: StoredKind,
        places: &[Option<Place>],
        more: bool,
        now: i64,
    ) -> Option<Merge> {
        let merged = self.write(None, |state| {
            let db = state.db.as_mut().expect("open");
            let tx = db.transaction()?;
            let merge = put_top(&tx, key, kind, places, more, now)?;
            tx.commit()?;
            Ok(Some(merge))
        });
        if merged.is_some_and(|merge| merge != Merge::NoOverlap) {
            lock(&self.due).remove(&owned(key));
        }
        merged
    }

    /// Makes `places` `key`'s whole list, the top confirmed as of `now`: the newest places did not
    /// reach back into the list kept, which is let go.
    pub fn replace(
        &self,
        key: Key,
        kind: StoredKind,
        places: &[Option<Place>],
        more: bool,
        now: i64,
    ) {
        let done = self.write(false, |state| {
            let db = state.db.as_mut().expect("open");
            let tx = db.transaction()?;
            ensure_player(&tx, key, kind, now)?;
            let ids = drop_entries(&tx, key, None)?;
            write_places(&tx, key, places, 0)?;
            set_list(&tx, key, places.len() as u32, !more, Some(now))?;
            drop_orphans(&tx, key, &ids)?;
            tx.commit()?;
            Ok(true)
        });
        if done {
            lock(&self.due).remove(&owned(key));
        }
    }

    /// Puts older places, read from the `begin`-th newest on, at the bottom of `key`'s list, when
    /// the list ends there; a game the list holds already (a new game on top moved the server's
    /// places down by one since) is not listed twice. `more`: the server may have more after
    /// them. Returns whether they went on the list.
    pub fn put_older(
        &self,
        key: Key,
        kind: StoredKind,
        begin: u32,
        places: &[Option<Place>],
        more: bool,
        now: i64,
    ) -> bool {
        self.write(false, |state| {
            let db = state.db.as_mut().expect("open");
            let tx = db.transaction()?;
            let Some(list) = list_state(&tx, key)? else {
                return Ok(false);
            };
            if list.listed != begin {
                return Ok(false);
            }
            ensure_player(&tx, key, kind, now)?;
            let (_, bottom) = seq_range(&tx, key)?;
            let mut fresh = Vec::with_capacity(places.len());
            for place in places {
                if let Some(place) = place
                    && holds(&tx, key, place.game_id)?
                {
                    continue;
                }
                fresh.push(place.clone());
            }
            let start = bottom.map_or(0, |bottom| bottom - 1);
            write_places(&tx, key, &fresh, start)?;
            set_list(
                &tx,
                key,
                list.listed + fresh.len() as u32,
                !more,
                list.checked_at,
            )?;
            tx.commit()?;
            Ok(true)
        })
    }

    /// `key` was shown at `now` as `kind`: it goes later past the cap, and a kind only rises (one
    /// met in champ select and then opened is one looked at).
    pub fn touch(&self, key: Key, kind: StoredKind, now: i64) {
        self.write((), |state| {
            let db = state.db.as_ref().expect("open");
            db.execute(
                "UPDATE players SET kind = MIN(kind, ?4), used_at = MAX(used_at, ?5)
                 WHERE viewer = ?1 AND platform = ?2 AND puuid = ?3",
                params![key.viewer, key.platform, key.puuid, kind_value(kind), now],
            )?;
            Ok(())
        });
    }

    /// Keeps `key`'s identity and rank as just read.
    pub fn put_profile(
        &self,
        key: Key,
        kind: StoredKind,
        summoner: &Summoner,
        ranked: Option<&RankedStats>,
        now: i64,
    ) {
        self.write((), |state| {
            let db = state.db.as_mut().expect("open");
            let tx = db.transaction()?;
            ensure_player(&tx, key, kind, now)?;
            let name = (!summoner.game_name.is_empty()).then_some(summoner.game_name.as_str());
            let tag = name.map(|_| summoner.tag_line.as_str());
            let name_key = name.map(|name| name_key(name, tag.unwrap_or_default()));
            let private = summoner.privacy.eq_ignore_ascii_case("PRIVATE");
            tx.execute(
                "UPDATE players SET game_name = ?4, tag_line = ?5, name_key = ?6, level = ?7,
                   icon_id = ?8, private = ?9
                 WHERE viewer = ?1 AND platform = ?2 AND puuid = ?3",
                params![
                    key.viewer,
                    key.platform,
                    key.puuid,
                    name,
                    tag,
                    name_key,
                    summoner.summoner_level,
                    summoner.profile_icon_id,
                    private,
                ],
            )?;
            if let Some(ranked) = ranked {
                tx.execute(
                    "UPDATE players SET ranked = ?4, ranked_at = ?5
                     WHERE viewer = ?1 AND platform = ?2 AND puuid = ?3",
                    params![
                        key.viewer,
                        key.platform,
                        key.puuid,
                        ranked_json(ranked),
                        now
                    ],
                )?;
            }
            tx.commit()?;
            Ok(())
        });
    }

    /// `key`'s identity and rank as last kept; `None` without them.
    pub fn profile(&self, key: Key) -> Option<Profile> {
        self.read(None, |db| {
            let row = db
                .query_row(
                    "SELECT game_name, tag_line, level, icon_id, private, ranked, ranked_at
                     FROM players WHERE viewer = ?1 AND platform = ?2 AND puuid = ?3
                       AND game_name IS NOT NULL",
                    params![key.viewer, key.platform, key.puuid],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get::<_, Option<i64>>(2)?,
                            row.get::<_, Option<i64>>(3)?,
                            row.get::<_, Option<bool>>(4)?,
                            row.get::<_, Option<String>>(5)?,
                            row.get::<_, Option<i64>>(6)?,
                        ))
                    },
                )
                .optional()?;
            Ok(row.map(
                |(name, tag, level, icon, private, ranked, ranked_at)| Profile {
                    summoner: Summoner {
                        puuid: key.puuid.to_owned(),
                        game_name: name,
                        tag_line: tag.unwrap_or_default(),
                        summoner_level: level.unwrap_or_default(),
                        profile_icon_id: icon.unwrap_or_default(),
                        privacy: if private.unwrap_or_default() {
                            "PRIVATE"
                        } else {
                            "PUBLIC"
                        }
                        .to_owned(),
                        ..Summoner::default()
                    },
                    ranked: ranked.and_then(|text| serde_json::from_str(&text).ok()),
                    ranked_at,
                },
            ))
        })
    }

    /// The players kept for `viewer` with a name, the most recently shown first, `limit` at most.
    pub fn players(&self, viewer: &str, limit: u32) -> Vec<(String, StoredPlayer)> {
        self.read(Vec::new(), |db| {
            let mut statement = db.prepare_cached(
                "SELECT platform, puuid, kind, game_name, tag_line, icon_id, listed, complete, used_at
                 FROM players WHERE viewer = ?1 AND game_name IS NOT NULL AND listed > 0
                 ORDER BY used_at DESC LIMIT ?2",
            )?;
            let rows = statement.query_map(params![viewer, limit], stored_player)?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
        })
    }

    /// The player kept for `viewer` whose Riot ID, as last read, is `riot_id` (`name#tag`, in any
    /// case), the most recently shown of them.
    pub fn find(&self, viewer: &str, riot_id: &str) -> Option<(String, StoredPlayer)> {
        let riot_id = riot_id.trim();
        let (name, tag) = riot_id.rsplit_once('#').unwrap_or((riot_id, ""));
        let wanted = name_key(name, tag);
        self.read(None, |db| {
            Ok(db
                .query_row(
                    "SELECT platform, puuid, kind, game_name, tag_line, icon_id, listed, complete,
                       used_at
                     FROM players WHERE viewer = ?1 AND name_key = ?2 AND listed > 0
                     ORDER BY used_at DESC LIMIT 1",
                    params![viewer, wanted],
                    stored_player,
                )
                .optional()?)
        })
    }

    /// The bytes the file's pages in use hold.
    pub fn used(&self) -> u64 {
        self.read(0, used_bytes)
    }

    /// What the cache holds, by whose games they are, against `cap_bytes`. Every byte is in one
    /// kind: a game in the share of the highest kind holding it (one's own, then those looked at,
    /// then those met), the rest of the file spread as the games are.
    pub fn report(&self, cap_bytes: u64) -> HistoryStoreReport {
        let problem = self.problem();
        let mut report = self.read(HistoryStoreReport::default(), |db| {
            let used = used_bytes(db)?;
            let mut shares = [StoredShare::default(); 3];
            let mut games = [0u64; 3];
            {
                let mut statement = db.prepare_cached(
                    // `length(body)`, which is `bytes`, comes from the row's header: `bytes`, after
                    // the body, would read every game's overflow pages, the whole file.
                    "SELECT k, SUM(b) FROM (
                       SELECT length(g.body) AS b, (SELECT MIN(p.kind) FROM entries e JOIN players p
                           ON p.viewer = e.viewer AND p.platform = e.platform AND p.puuid = e.puuid
                         WHERE e.viewer = g.viewer AND e.platform = g.platform
                           AND e.game_id = g.game_id) AS k
                       FROM games g)
                     WHERE k IS NOT NULL GROUP BY k",
                )?;
                let rows = statement
                    .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
                for row in rows {
                    let (kind, bytes) = row?;
                    if let Some(slot) = games.get_mut(kind as usize) {
                        *slot = bytes.max(0) as u64;
                    }
                }
            }
            let mut statement = db.prepare_cached(
                "SELECT kind, COUNT(*), SUM(listed), MIN(complete) FROM players GROUP BY kind",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, bool>(3)?,
                ))
            })?;
            for row in rows {
                let (kind, players, listed, complete) = row?;
                if let Some(share) = shares.get_mut(kind as usize) {
                    share.players = players as u32;
                    share.games = listed as u32;
                    share.complete = complete;
                }
            }
            let total: u64 = games.iter().sum();
            for (share, bytes) in shares.iter_mut().zip(games) {
                share.bytes = if total == 0 {
                    0
                } else {
                    (u128::from(used) * u128::from(bytes) / u128::from(total)) as u64
                };
            }
            Ok(HistoryStoreReport {
                enabled: true,
                bytes: used,
                cap_bytes,
                me: shares[0],
                viewed: shares[1],
                met: shares[2],
                problem: None,
            })
        });
        report.cap_bytes = cap_bytes;
        report.problem = problem;
        report
    }

    /// Keeps the file within `cap_bytes`: past it, players go until it is down to nine tenths of
    /// it, those met in a game first, then those looked at, each kind the longest not shown first,
    /// never one `shown` now (`platform`, `puuid`); last the user's own oldest games. A game goes
    /// with the last list that holds it. Returns what went.
    pub fn trim_to(&self, cap_bytes: u64, shown: &HashSet<(String, String)>) -> HistoryTrim {
        self.write(HistoryTrim::default(), |state| {
            let db = state.db.as_mut().expect("open");
            let before = used_bytes(db)?;
            if before <= cap_bytes {
                return Ok(HistoryTrim::default());
            }
            let target = cap_bytes / TRIM_TO.1 * TRIM_TO.0;
            let mut trim = HistoryTrim::default();
            let others: Vec<(String, String, String)> = {
                let mut statement = db.prepare_cached(
                    "SELECT viewer, platform, puuid FROM players WHERE kind > 0
                     ORDER BY kind DESC, used_at ASC",
                )?;
                let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            };
            let others: Vec<_> = others
                .into_iter()
                .filter(|(_, platform, puuid)| !shown.contains(&(platform.clone(), puuid.clone())))
                .collect();
            let mut used = before;
            // One player a transaction, the file measured after each: a player's games are a few
            // kilobytes or a few megabytes, and no more go than the cap needs.
            for (viewer, platform, puuid) in &others {
                if used <= target {
                    break;
                }
                let key = Key { viewer, platform, puuid };
                let tx = db.transaction()?;
                let ids = drop_entries(&tx, key, None)?;
                tx.execute(
                    "DELETE FROM players WHERE viewer = ?1 AND platform = ?2 AND puuid = ?3",
                    params![viewer, platform, puuid],
                )?;
                trim.games += drop_orphans(&tx, key, &ids)?;
                trim.players += 1;
                tx.commit()?;
                used = used_bytes(db)?;
            }
            let own: Vec<(String, String, String)> = {
                let mut statement = db.prepare_cached(
                    "SELECT viewer, platform, puuid FROM players WHERE kind = 0 ORDER BY used_at ASC",
                )?;
                let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
                rows.collect::<rusqlite::Result<Vec<_>>>()?
            };
            for (viewer, platform, puuid) in &own {
                let key = Key { viewer, platform, puuid };
                while used > target {
                    let tx = db.transaction()?;
                    let Some(list) = list_state(&tx, key)? else {
                        break;
                    };
                    let (_, Some(bottom)) = seq_range(&tx, key)? else {
                        break;
                    };
                    let ids = drop_entries(&tx, key, Some(bottom + OWN_BATCH - 1))?;
                    let listed = list.listed.saturating_sub(ids.len() as u32);
                    set_list(&tx, key, listed, false, list.checked_at)?;
                    trim.games += drop_orphans(&tx, key, &ids)?;
                    trim.own = true;
                    tx.commit()?;
                    used = used_bytes(db)?;
                    if listed == 0 {
                        break;
                    }
                }
            }
            // The pages freed go back to the disk: the pragma frees one page a step, so it is
            // stepped to its end.
            {
                let mut vacuum = db.prepare("PRAGMA incremental_vacuum")?;
                let mut freed = vacuum.query([])?;
                while freed.next()?.is_some() {}
            }
            trim.bytes = before.saturating_sub(used);
            if trim.players > 0 || trim.games > 0 {
                info!(
                    players = trim.players,
                    games = trim.games,
                    bytes = trim.bytes,
                    "the history cache was brought within its cap"
                );
            }
            Ok(trim)
        })
    }

    /// Keeps the client's catalog documents of `version` (`catalog::documents`), the only ones kept:
    /// with no client, the games kept are named and scored from them.
    pub fn put_catalog(&self, version: &str, json: &[u8], now: i64) {
        self.write((), |state| {
            let db = state.db.as_mut().expect("open");
            if meta(db, "catalog_version")?.as_deref() == Some(version) {
                return Ok(());
            }
            let tx = db.transaction()?;
            tx.execute("DELETE FROM catalog", [])?;
            tx.execute(
                "INSERT INTO catalog (version, body, saved_at) VALUES (?1, ?2, ?3)",
                params![version, encode(json)?, now],
            )?;
            set_meta(&tx, "catalog_version", version)?;
            tx.commit()?;
            Ok(())
        });
    }

    /// The catalog documents kept, as [`put_catalog`](Self::put_catalog) was given them.
    pub fn catalog(&self) -> Option<Vec<u8>> {
        self.read(None, |db| {
            let body: Option<Vec<u8>> = db
                .query_row(
                    "SELECT body FROM catalog ORDER BY saved_at DESC LIMIT 1",
                    [],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(body.and_then(|body| inflate(&body)))
        })
    }
}

/// Stops the store for the run where `error` says the file cannot go on (`StoreError::problem`):
/// a full disk stops writes, anything worse reads too.
fn fail(state: &mut State, error: &StoreError) {
    match error.problem() {
        Some(HistoryStoreProblem::Full) => {
            warn!(%error, "the disk is full; the history cache stops writing for this run");
            state.read_only = true;
            state.problem = Some(HistoryStoreProblem::Full);
        }
        Some(problem) => {
            warn!(%error, "the history cache stops for this run");
            state.db = None;
            state.problem = Some(problem);
        }
        None => debug!(%error, "a history cache request failed"),
    }
}

fn owned(key: Key) -> (String, String, String) {
    (
        key.viewer.to_owned(),
        key.platform.to_ascii_uppercase(),
        key.puuid.to_owned(),
    )
}

fn connection(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(std::time::Duration::from_secs(5))?;
    // `auto_vacuum` takes only on a file with no tables yet, so it goes first.
    db.execute_batch(
        "PRAGMA auto_vacuum = INCREMENTAL; PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;",
    )?;
    Ok(db)
}

/// Moves `path` and its WAL out of the way to `aside`, replacing an older one there.
fn set_aside(path: &Path, aside: &Path) -> Result<()> {
    let _ = fs::remove_file(aside);
    match fs::rename(path, aside) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    for suffix in ["-wal", "-shm"] {
        let mut side = path.as_os_str().to_owned();
        side.push(suffix);
        let _ = fs::remove_file(PathBuf::from(side));
    }
    Ok(())
}

/// Makes the tables of a new file, or brings an older file's forward. Returns whether the file
/// was made just now.
fn migrate(db: &mut Connection) -> Result<bool> {
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version == 0 {
        let tx = db.transaction()?;
        tx.execute_batch(TABLES)?;
        tx.execute_batch(&format!("PRAGMA user_version = {SCHEMA}"))?;
        tx.commit()?;
        return Ok(true);
    }
    // Each later schema adds its step here, from `version` up to `SCHEMA`.
    Ok(false)
}

fn meta(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?)
}

fn set_meta(db: &Connection, key: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT INTO meta (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn used_bytes(db: &Connection) -> Result<u64> {
    let pages: i64 = db.query_row("PRAGMA page_count", [], |row| row.get(0))?;
    let free: i64 = db.query_row("PRAGMA freelist_count", [], |row| row.get(0))?;
    let size: i64 = db.query_row("PRAGMA page_size", [], |row| row.get(0))?;
    Ok(((pages - free).max(0) * size) as u64)
}

fn kind_value(kind: StoredKind) -> i64 {
    match kind {
        StoredKind::Me => 0,
        StoredKind::Viewed => 1,
        StoredKind::Met => 2,
    }
}

fn kind_of(value: i64) -> StoredKind {
    match value {
        0 => StoredKind::Me,
        1 => StoredKind::Viewed,
        _ => StoredKind::Met,
    }
}

/// A Riot ID as the offline search matches it: `name#tag`, each part trimmed, in one case, as the
/// memory cache's lookups are (`history::riot_key`).
fn name_key(name: &str, tag: &str) -> String {
    format!("{}#{}", name.trim(), tag.trim()).to_lowercase()
}

fn stored_player(row: &rusqlite::Row) -> rusqlite::Result<(String, StoredPlayer)> {
    let platform: String = row.get(0)?;
    let name: Option<String> = row.get(3)?;
    let tag: Option<String> = row.get(4)?;
    Ok((
        platform,
        StoredPlayer {
            puuid: row.get(1)?,
            platform_id: None,
            name: name.map(|game_name| RiotId {
                game_name,
                tag_line: tag.unwrap_or_default(),
            }),
            icon_id: row.get::<_, Option<i64>>(5)?.unwrap_or_default(),
            kind: kind_of(row.get(2)?),
            games: row.get::<_, i64>(6)? as u32,
            complete: row.get(7)?,
            used_at: row.get(8)?,
        },
    ))
}

/// A rank as the client sends it, for [`Profile::ranked`].
fn ranked_json(ranked: &RankedStats) -> String {
    let queues: serde_json::Map<String, serde_json::Value> = ranked
        .queue_map
        .iter()
        .map(|(queue, entry): (&String, &RankedEntry)| {
            (
                queue.clone(),
                serde_json::json!({
                    "tier": entry.tier,
                    "division": entry.division,
                    "leaguePoints": entry.league_points,
                    "wins": entry.wins,
                    "losses": entry.losses,
                    "isProvisional": entry.is_provisional,
                }),
            )
        })
        .collect();
    serde_json::json!({ "queueMap": queues }).to_string()
}

fn encode(json: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = DeflateEncoder::new(Vec::with_capacity(json.len() / 6), Compression::new(6));
    encoder.write_all(json)?;
    Ok(encoder.finish()?)
}

fn inflate(body: &[u8]) -> Option<Vec<u8>> {
    let mut json = Vec::with_capacity(body.len() * 7);
    DeflateDecoder::new(body).read_to_end(&mut json).ok()?;
    Some(json)
}

/// A game as kept, read through the same path as a page from the server (`sgp::kept_game`).
fn decode(body: &[u8]) -> Option<Game> {
    sgp::kept_game(&inflate(body)?)
}

fn list_state(db: &Connection, key: Key) -> Result<Option<ListState>> {
    Ok(db
        .query_row(
            "SELECT kind, listed, complete, checked_at, used_at FROM players
             WHERE viewer = ?1 AND platform = ?2 AND puuid = ?3",
            params![key.viewer, key.platform, key.puuid],
            |row| {
                Ok(ListState {
                    kind: kind_of(row.get(0)?),
                    listed: row.get::<_, i64>(1)? as u32,
                    complete: row.get(2)?,
                    checked_at: row.get(3)?,
                    used_at: row.get(4)?,
                })
            },
        )
        .optional()?)
}

/// The list's top and bottom places' numbers (`entries.seq`), newest the highest.
fn seq_range(db: &Connection, key: Key) -> Result<(Option<i64>, Option<i64>)> {
    Ok(db.query_row(
        "SELECT MAX(seq), MIN(seq) FROM entries WHERE viewer = ?1 AND platform = ?2 AND puuid = ?3",
        params![key.viewer, key.platform, key.puuid],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?)
}

/// Whether `key`'s list holds `game_id`.
fn holds(db: &Connection, key: Key, game_id: i64) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM entries WHERE viewer = ?1 AND platform = ?2 AND game_id = ?3
               AND puuid = ?4 LIMIT 1",
            params![key.viewer, key.platform, game_id, key.puuid],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

fn ensure_player(db: &Connection, key: Key, kind: StoredKind, now: i64) -> Result<()> {
    db.execute(
        "INSERT INTO players (viewer, platform, puuid, kind, listed, complete, used_at)
         VALUES (?1, ?2, ?3, ?4, 0, 0, ?5)
         ON CONFLICT (viewer, platform, puuid) DO UPDATE SET
           kind = MIN(kind, excluded.kind), used_at = MAX(used_at, excluded.used_at)",
        params![key.viewer, key.platform, key.puuid, kind_value(kind), now],
    )?;
    Ok(())
}

fn set_list(
    db: &Connection,
    key: Key,
    listed: u32,
    complete: bool,
    checked_at: Option<i64>,
) -> Result<()> {
    db.execute(
        "UPDATE players SET listed = ?4, complete = ?5, checked_at = ?6
         WHERE viewer = ?1 AND platform = ?2 AND puuid = ?3",
        params![
            key.viewer,
            key.platform,
            key.puuid,
            listed,
            complete,
            checked_at
        ],
    )?;
    Ok(())
}

/// Keeps each place's game, once for every list of `key`'s account and shard; a game kept by an
/// older trimming rule is kept again by this one.
fn write_games(db: &Connection, key: Key, places: &[Option<Place>]) -> Result<()> {
    let mut statement = db.prepare_cached(
        "INSERT INTO games (viewer, platform, game_id, created, queue_id, trim, body, bytes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (viewer, platform, game_id) DO UPDATE SET
           trim = excluded.trim, body = excluded.body, bytes = excluded.bytes
         WHERE games.trim < excluded.trim",
    )?;
    for place in places.iter().flatten() {
        let body = encode(&place.json)?;
        statement.execute(params![
            key.viewer,
            key.platform,
            place.game_id,
            place.created,
            place.queue_id,
            sgp::TRIM_VERSION,
            &body,
            body.len() as i64,
        ])?;
    }
    Ok(())
}

/// Lists `places` from number `top` down, the first the newest.
fn write_places(db: &Connection, key: Key, places: &[Option<Place>], top: i64) -> Result<()> {
    write_games(db, key, places)?;
    let mut statement = db.prepare_cached(
        "INSERT INTO entries (viewer, platform, puuid, seq, game_id) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for (index, place) in places.iter().enumerate() {
        let game_id = place.as_ref().map_or(0, |place| place.game_id);
        statement.execute(params![
            key.viewer,
            key.platform,
            key.puuid,
            top - index as i64,
            game_id
        ])?;
    }
    Ok(())
}

/// Removes `key`'s places, all of them or those numbered `below` and lower (its oldest). Returns
/// the games they listed.
fn drop_entries(db: &Connection, key: Key, below: Option<i64>) -> Result<Vec<i64>> {
    let mut statement = db.prepare_cached(
        "DELETE FROM entries WHERE viewer = ?1 AND platform = ?2 AND puuid = ?3 AND seq <= ?4
         RETURNING game_id",
    )?;
    let rows = statement.query_map(
        params![
            key.viewer,
            key.platform,
            key.puuid,
            below.unwrap_or(i64::MAX)
        ],
        |row| row.get::<_, i64>(0),
    )?;
    let mut ids: Vec<i64> = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    ids.sort_unstable();
    Ok(ids)
}

/// Removes the games among `ids` that no list of `key`'s account and shard holds any longer.
/// Returns how many went.
fn drop_orphans(db: &Connection, key: Key, ids: &[i64]) -> Result<u32> {
    let mut statement = db.prepare_cached(
        "DELETE FROM games WHERE viewer = ?1 AND platform = ?2 AND game_id = ?3
           AND NOT EXISTS (SELECT 1 FROM entries
             WHERE viewer = ?1 AND platform = ?2 AND game_id = ?3)",
    )?;
    let mut went = 0;
    let mut last = None;
    for &id in ids {
        if id == 0 || last == Some(id) {
            continue;
        }
        last = Some(id);
        went += statement.execute(params![key.viewer, key.platform, id])? as u32;
    }
    Ok(went)
}

fn put_top(
    tx: &Transaction,
    key: Key,
    kind: StoredKind,
    places: &[Option<Place>],
    more: bool,
    now: i64,
) -> Result<Merge> {
    let list = list_state(tx, key)?;
    let listed = list.map_or(0, |list| list.listed);
    if listed == 0 {
        ensure_player(tx, key, kind, now)?;
        let ids = drop_entries(tx, key, None)?;
        write_places(tx, key, places, 0)?;
        set_list(tx, key, places.len() as u32, !more, Some(now))?;
        drop_orphans(tx, key, &ids)?;
        return Ok(Merge::Started);
    }
    // An empty answer for a player with games kept says nothing of the list.
    if places.is_empty() {
        return Ok(Merge::NoOverlap);
    }
    let fresh: Vec<i64> = places
        .iter()
        .map(|place| place.as_ref().map_or(0, |place| place.game_id))
        .collect();
    let kept: Vec<i64> = {
        let mut statement = tx.prepare_cached(
            "SELECT game_id FROM entries WHERE viewer = ?1 AND platform = ?2 AND puuid = ?3
             ORDER BY seq DESC LIMIT ?4",
        )?;
        let rows = statement.query_map(
            params![key.viewer, key.platform, key.puuid, fresh.len() as i64],
            |row| row.get::<_, i64>(0),
        )?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    // The fewest new places after which the page's places are the list's, as far as both go,
    // a game among them.
    let added = (0..fresh.len()).find(|&added| {
        let mut real = false;
        for (page, list) in fresh[added..].iter().zip(&kept) {
            if page != list {
                return false;
            }
            real |= *page != 0;
        }
        real
    });
    let Some(added) = added else {
        return Ok(Merge::NoOverlap);
    };
    ensure_player(tx, key, kind, now)?;
    let (top, bottom) = seq_range(tx, key)?;
    let (top, bottom) = (top.unwrap_or(0), bottom.unwrap_or(0));
    write_places(tx, key, &places[..added], top + added as i64)?;
    let mut complete = list.is_some_and(|list| list.complete);
    let mut grown = listed + added as u32;
    // The whole list was compared: the page may reach past its bottom, or end with it.
    let whole = kept.len() as u32 == listed;
    let beyond = added + kept.len();
    if whole && beyond < places.len() {
        let older = &places[beyond..];
        write_places(tx, key, older, bottom - 1)?;
        grown += older.len() as u32;
        complete = !more;
    } else if whole && !more {
        complete = true;
    }
    set_list(tx, key, grown, complete, Some(now))?;
    Ok(if added == 0 {
        Merge::Same
    } else {
        Merge::Added(added as u32)
    })
}

fn read_list(db: &mut Connection, key: Key, begin: u32, count: u32) -> Result<Option<Kept>> {
    let Some(list) = list_state(db, key)? else {
        return Ok(None);
    };
    let mut kept = Kept {
        entries: Vec::new(),
        listed: list.listed,
        complete: list.complete,
        checked_at: list.checked_at,
    };
    if begin >= list.listed || count == 0 {
        return Ok(Some(kept));
    }
    let (Some(top), _) = seq_range(db, key)? else {
        return Ok(Some(kept));
    };
    let from = top - i64::from(begin);
    let rows: Vec<(i64, i64, Option<Vec<u8>>)> = {
        let mut statement = db.prepare_cached(
            "SELECT e.seq, e.game_id, g.body FROM entries e
             LEFT JOIN games g ON g.viewer = e.viewer AND g.platform = e.platform
               AND g.game_id = e.game_id
             WHERE e.viewer = ?1 AND e.platform = ?2 AND e.puuid = ?3 AND e.seq <= ?4 AND e.seq > ?5
             ORDER BY e.seq DESC",
        )?;
        let rows = statement.query_map(
            params![
                key.viewer,
                key.platform,
                key.puuid,
                from,
                from - i64::from(count)
            ],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    for (seq, game_id, body) in rows {
        if game_id == 0 {
            kept.entries.push(None);
            continue;
        }
        match body.as_deref().and_then(decode) {
            Some(game) => kept.entries.push(Some(game)),
            None => {
                // Damaged, or missing: the game goes, and the list ends before it, to be read on
                // from the server.
                warn!(game_id, "a kept game did not read; the list ends before it");
                let tx = db.transaction()?;
                tx.execute(
                    "DELETE FROM games WHERE viewer = ?1 AND platform = ?2 AND game_id = ?3",
                    params![key.viewer, key.platform, game_id],
                )?;
                let ids = drop_entries(&tx, key, Some(seq))?;
                let listed = list.listed.saturating_sub(ids.len() as u32);
                set_list(&tx, key, listed, false, list.checked_at)?;
                drop_orphans(&tx, key, &ids)?;
                tx.commit()?;
                kept.listed = listed;
                kept.complete = false;
                break;
            }
        }
    }
    Ok(Some(kept))
}

#[cfg(test)]
mod tests;
