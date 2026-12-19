//! The user's marks on other players (玩家标记, 我的备注 up to 0.0.27): a tag and a line of text,
//! kept on this PC only and shown wherever the player appears (champ select, the game, the lobby,
//! their history). A marked player coming into the user's match is told once a match
//! (`settings::MarkSettings`, `Service::alert_marks`). A mark follows the other player's puuid, so
//! it stays across the user's own accounts. Nothing here ever goes into a chat message, a share
//! card or the usage statistics.
//!
//! `notes.json` stays a file every winer since 0.0.11 reads (`notes/v0027.rs`). Those read it with
//! serde's defaults: a field they do not know is ignored, but a `tag` outside their four fails the
//! whole file, which they then move aside and start empty. So a tag from 0.0.28 on is written
//! as the nearest of the four in `tag` ([`NoteTag::legacy`]) and itself in `mark`: 大神 is
//! `"tag": "reliable", "mark": "ace"`, which an older winer shows as 靠谱. One that saves the file
//! again keeps only the fields it knows, so its 大神 come back as 靠谱; no mark is lost. This
//! version reads a tag or a mark it does not know as none, the text kept.

use std::{
    collections::BTreeMap,
    fs, io,
    path::PathBuf,
    sync::{Mutex, MutexGuard},
};

use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use crate::{settings::write_atomic, view::RiotId};

/// Notes kept at most; past it a new player's note is refused rather than an old one dropped.
/// 5000 lists in 100 pages of 50, and the file stays far below an export's 10 MB.
pub const MAX_NOTES: usize = 5000;
/// Characters in a note's text at most.
pub const MAX_TEXT: usize = 200;
/// What an exported file says it is (`NoteStore::export`).
pub const EXPORT_FORMAT: &str = "winer-player-marks";
/// The version of the exported file's form.
const EXPORT_VERSION: u32 = 1;
/// Characters in a puuid at most: Riot's are 78, Tencent's 36.
const MAX_ID: usize = 128;

/// The user's verdict on a player, in the window's words 大神 / 靠谱 / 带不动 / 喷子 / 演员. 带不动
/// was 坑 up to 0.0.27, under the same stored value `weak`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum NoteTag {
    /// 大神, from 0.0.28 on: written as `reliable` with `mark: "ace"` (see the module).
    Ace,
    Reliable,
    Weak,
    Toxic,
    Troll,
}

impl NoteTag {
    pub const ALL: [Self; 5] = [
        Self::Ace,
        Self::Reliable,
        Self::Weak,
        Self::Toxic,
        Self::Troll,
    ];

    /// The tag a winer up to 0.0.27 reads in this one's place: one of its four.
    pub fn legacy(self) -> Self {
        match self {
            Self::Ace => Self::Reliable,
            other => other,
        }
    }

    fn parse(value: &str) -> Option<Self> {
        serde_json::from_value(serde_json::Value::String(value.to_owned())).ok()
    }
}

/// A note as the window and the plugin see it; `notes.json` writes it as a [`StoredNote`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PlayerNote {
    pub tag: Option<NoteTag>,
    pub text: String,
    /// The Riot ID the player had when last seen with the note (saved, or met in a match), for
    /// the list of notes. Never an earlier one: a new name takes its place.
    pub name: Option<RiotId>,
    /// Epoch milliseconds of the last save; meeting the player under a new name leaves it.
    pub updated_at: i64,
}

/// A note with the player it is on, for the list of notes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NoteEntry {
    pub puuid: String,
    pub note: PlayerNote,
}

/// What an import did (`NoteStore::import`), entry by entry of the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NoteImport {
    /// Players this PC had no note on.
    pub added: u32,
    /// Notes the file had newer than this PC's.
    pub updated: u32,
    /// Notes this PC had as new as the file's, or newer: kept as they are.
    pub skipped: u32,
    /// Entries that are no note: no player, neither a tag nor text, a text too long.
    pub invalid: u32,
    /// New players left out, the store holding [`MAX_NOTES`].
    pub full: u32,
}

/// An export written (`export_player_notes`): the file's name in Downloads and the notes in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NoteExport {
    pub file: String,
    pub count: u32,
}

/// The store at a glance, for the 玩家标记 page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NotesStatus {
    pub count: u32,
    /// [`MAX_NOTES`] and [`MAX_TEXT`].
    pub limit: u32,
    pub text_limit: u32,
    /// The file did not parse when winer started: it was moved to `notes.json.invalid`, and the
    /// notes started empty.
    pub moved_aside: bool,
    /// The file could not be read when winer started (or not moved aside): nothing is saved this
    /// run, so it is never overwritten.
    pub unreadable: bool,
}

/// Why a note was not saved, or a file not imported.
#[derive(Debug, thiserror::Error)]
pub enum NoteError {
    #[error("a note holds {MAX_TEXT} characters at most")]
    TooLong,
    #[error("winer keeps {MAX_NOTES} notes at most; delete some first")]
    Full,
    #[error("this file is not winer's player marks")]
    NotNotes,
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// A note in `notes.json` and in an exported file, in the form every winer since 0.0.11 reads (see
/// the module): `tag` one of the four tags 0.0.27 knows, or null; a later tag in `mark`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredNote {
    #[serde(default, deserialize_with = "lenient")]
    tag: Option<NoteTag>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    mark: Option<NoteTag>,
    #[serde(default)]
    text: String,
    #[serde(default)]
    name: Option<RiotId>,
    updated_at: i64,
}

/// A tag by its name; a name this version does not know, or no name, is none.
fn lenient<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<NoteTag>, D::Error> {
    Ok(
        match Option::<serde_json::Value>::deserialize(deserializer)? {
            Some(serde_json::Value::String(name)) => NoteTag::parse(&name),
            _ => None,
        },
    )
}

impl From<&PlayerNote> for StoredNote {
    fn from(note: &PlayerNote) -> Self {
        let tag = note.tag.map(NoteTag::legacy);
        Self {
            tag,
            mark: note.tag.filter(|_| note.tag != tag),
            text: note.text.clone(),
            name: note.name.clone(),
            updated_at: note.updated_at,
        }
    }
}

impl From<StoredNote> for PlayerNote {
    fn from(stored: StoredNote) -> Self {
        Self {
            tag: stored.mark.or(stored.tag),
            text: stored.text,
            name: stored.name,
            updated_at: stored.updated_at,
        }
    }
}

/// The exported file.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportFile<'a> {
    format: &'static str,
    version: u32,
    exported_at: i64,
    marks: Vec<ExportEntry<'a>>,
}

#[derive(Serialize)]
struct ExportEntry<'a> {
    puuid: &'a str,
    #[serde(flatten)]
    note: StoredNote,
}

/// How opening the file went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opened {
    /// Read, or there was none.
    Read,
    MovedAside,
    Unreadable,
}

/// `notes.json`, beside the settings. Writes are atomic, as the settings' are.
pub struct NoteStore {
    path: PathBuf,
    notes: Mutex<BTreeMap<String, PlayerNote>>,
    opened: Opened,
}

impl NoteStore {
    /// Reads `path`; a missing file is an empty one, and a file that does not parse is moved aside
    /// rather than overwritten. One that cannot be read, or moved aside, is left as it is, and
    /// nothing is written over it this run.
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let (notes, opened) = match fs::read(&path) {
            Ok(bytes) => match read_notes(&bytes) {
                Ok(notes) => (notes, Opened::Read),
                Err(error) => {
                    let aside = path.with_extension("json.invalid");
                    tracing::warn!(%error, aside = %aside.display(), "notes file is invalid, starting empty");
                    let opened = match fs::rename(&path, aside) {
                        Ok(()) => Opened::MovedAside,
                        Err(error) => {
                            tracing::warn!(%error, "notes file not moved aside, saving nothing");
                            Opened::Unreadable
                        }
                    };
                    (BTreeMap::new(), opened)
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                (BTreeMap::new(), Opened::Read)
            }
            Err(error) => {
                tracing::warn!(%error, "notes file is unreadable, starting empty and saving nothing");
                (BTreeMap::new(), Opened::Unreadable)
            }
        };
        Self {
            path,
            notes: Mutex::new(notes),
            opened,
        }
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, PlayerNote>> {
        self.notes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn get(&self, puuid: &str) -> Option<PlayerNote> {
        self.lock().get(puuid).cloned()
    }

    pub fn status(&self) -> NotesStatus {
        NotesStatus {
            count: self.lock().len() as u32,
            limit: MAX_NOTES as u32,
            text_limit: MAX_TEXT as u32,
            moved_aside: self.opened == Opened::MovedAside,
            unreadable: self.opened == Opened::Unreadable,
        }
    }

    /// Saves the note on `puuid`, the text trimmed. A note with neither a tag nor text is removed,
    /// and `None` returned. With no `name` (a seat whose identity the client hides, its record not
    /// read) the name kept stays.
    pub fn set(
        &self,
        puuid: &str,
        tag: Option<NoteTag>,
        text: &str,
        name: Option<RiotId>,
        now: i64,
    ) -> Result<Option<PlayerNote>, NoteError> {
        let text = text.trim();
        if text.chars().count() > MAX_TEXT {
            return Err(NoteError::TooLong);
        }
        let mut notes = self.lock();
        if tag.is_none() && text.is_empty() {
            if notes.contains_key(puuid) {
                let mut kept = notes.clone();
                kept.remove(puuid);
                self.write(&kept)?;
                *notes = kept;
            }
            return Ok(None);
        }
        if !notes.contains_key(puuid) && notes.len() >= MAX_NOTES {
            return Err(NoteError::Full);
        }
        let note = PlayerNote {
            tag,
            text: text.to_owned(),
            name: name.or_else(|| notes.get(puuid).and_then(|note| note.name.clone())),
            updated_at: now,
        };
        let mut kept = notes.clone();
        kept.insert(puuid.to_owned(), note.clone());
        self.write(&kept)?;
        *notes = kept;
        Ok(Some(note))
    }

    /// Removes the note on `puuid`; returns whether there was one.
    pub fn delete(&self, puuid: &str) -> io::Result<bool> {
        let mut notes = self.lock();
        if !notes.contains_key(puuid) {
            return Ok(false);
        }
        let mut kept = notes.clone();
        kept.remove(puuid);
        self.write(&kept)?;
        *notes = kept;
        Ok(true)
    }

    /// Removes every note, in one write; returns how many there were.
    pub fn clear(&self) -> io::Result<usize> {
        let mut notes = self.lock();
        let count = notes.len();
        if count > 0 {
            self.write(&BTreeMap::new())?;
            notes.clear();
        }
        Ok(count)
    }

    /// Every note, the newest first.
    pub fn list(&self) -> Vec<NoteEntry> {
        let mut entries: Vec<NoteEntry> = self
            .lock()
            .iter()
            .map(|(puuid, note)| NoteEntry {
                puuid: puuid.clone(),
                note: note.clone(),
            })
            .collect();
        entries.sort_by(|a, b| {
            b.note
                .updated_at
                .cmp(&a.note.updated_at)
                .then_with(|| a.puuid.cmp(&b.puuid))
        });
        entries
    }

    /// Takes each player's name as `seen` has it, in memory: a note on a player met under another
    /// Riot ID than the one kept is named by the new one, the old one gone, its time left as it
    /// was. Returns whether a name changed; the caller then [`save`](Self::save)s, off the runtime.
    pub fn rename<'a>(&self, seen: impl IntoIterator<Item = (&'a str, &'a RiotId)>) -> bool {
        let mut notes = self.lock();
        let mut changed = false;
        for (puuid, name) in seen {
            if let Some(note) = notes.get_mut(puuid)
                && note.name.as_ref() != Some(name)
            {
                note.name = Some(name.clone());
                changed = true;
            }
        }
        changed
    }

    /// Writes the notes as they are in memory.
    pub fn save(&self) -> io::Result<()> {
        let notes = self.lock();
        self.write(&notes)
    }

    /// Every note as a file to keep or take to another PC, the notes in the form `notes.json`
    /// keeps them (see the module), and how many it holds.
    pub fn export(&self, now: i64) -> (usize, String) {
        let notes = self.lock();
        let file = ExportFile {
            format: EXPORT_FORMAT,
            version: EXPORT_VERSION,
            exported_at: now,
            marks: notes
                .iter()
                .map(|(puuid, note)| ExportEntry {
                    puuid,
                    note: note.into(),
                })
                .collect(),
        };
        let text = serde_json::to_string_pretty(&file).expect("notes serialize");
        (notes.len(), text)
    }

    /// Merges a file of notes into these, in one write: an exported file, or a `notes.json` copied
    /// from another PC. Each player's newer note wins, by when it was saved; a note is never
    /// removed. A file that holds no note at all is refused. A note's time is kept between 1970
    /// and `now`.
    pub fn import(&self, text: &str, now: i64) -> Result<NoteImport, NoteError> {
        let entries = read_import(text)?;
        let mut report = NoteImport::default();
        let mut notes = self.lock();
        let mut kept = notes.clone();
        for entry in entries {
            let Some((puuid, mut note)) = entry.and_then(|entry| valid(entry, now)) else {
                report.invalid += 1;
                continue;
            };
            match kept.get(&puuid) {
                Some(current) if current.updated_at >= note.updated_at => report.skipped += 1,
                Some(current) => {
                    note.name = note.name.or_else(|| current.name.clone());
                    kept.insert(puuid, note);
                    report.updated += 1;
                }
                None if kept.len() >= MAX_NOTES => report.full += 1,
                None => {
                    kept.insert(puuid, note);
                    report.added += 1;
                }
            }
        }
        if report.added + report.updated > 0 {
            self.write(&kept)?;
            *notes = kept;
        }
        Ok(report)
    }

    fn write(&self, notes: &BTreeMap<String, PlayerNote>) -> io::Result<()> {
        if self.opened == Opened::Unreadable {
            return Err(io::Error::other(
                "notes.json could not be read when winer started; restart winer to change marks",
            ));
        }
        let stored: BTreeMap<&str, StoredNote> = notes
            .iter()
            .map(|(puuid, note)| (puuid.as_str(), note.into()))
            .collect();
        write_atomic(
            &self.path,
            &serde_json::to_vec_pretty(&stored).expect("notes serialize"),
        )
    }
}

fn read_notes(bytes: &[u8]) -> serde_json::Result<BTreeMap<String, PlayerNote>> {
    let stored: BTreeMap<String, StoredNote> = serde_json::from_slice(bytes)?;
    Ok(stored
        .into_iter()
        .map(|(puuid, note)| (puuid, note.into()))
        .collect())
}

/// The entries of a file to import, each a player and their note, or `None` where it is no note.
fn read_import(text: &str) -> Result<Vec<Option<(String, PlayerNote)>>, NoteError> {
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| NoteError::NotNotes)?;
    let serde_json::Value::Object(object) = value else {
        return Err(NoteError::NotNotes);
    };
    let note = |value: serde_json::Value| StoredNote::deserialize(value).ok().map(PlayerNote::from);
    let entries: Vec<Option<(String, PlayerNote)>> = if object.contains_key("format") {
        // An exported file.
        if object.get("format").and_then(serde_json::Value::as_str) != Some(EXPORT_FORMAT) {
            return Err(NoteError::NotNotes);
        }
        let Some(serde_json::Value::Array(marks)) = object.get("marks") else {
            return Err(NoteError::NotNotes);
        };
        marks
            .iter()
            .map(|entry| {
                let puuid = entry.get("puuid")?.as_str()?.to_owned();
                Some((puuid, note(entry.clone())?))
            })
            .collect()
    } else {
        // `notes.json` itself: player to note.
        let entries: Vec<_> = object
            .into_iter()
            .map(|(puuid, value)| note(value).map(|note| (puuid, note)))
            .collect();
        if !entries.is_empty() && entries.iter().all(Option::is_none) {
            return Err(NoteError::NotNotes);
        }
        entries
    };
    Ok(entries)
}

/// An imported entry as the store keeps it, or `None` where it is no note: an id that is none, a
/// text too long, neither a tag nor text. The text is trimmed, an empty name none, and the time
/// one no clock gives taken as `now` (later than it: past what a date can show, or ahead of this
/// PC, where it would win every later merge) or as 1970 (before it).
fn valid((puuid, note): (String, PlayerNote), now: i64) -> Option<(String, PlayerNote)> {
    let id = !puuid.is_empty()
        && puuid.len() <= MAX_ID
        && puuid
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let text = note.text.trim();
    if !id || text.chars().count() > MAX_TEXT || (note.tag.is_none() && text.is_empty()) {
        return None;
    }
    let note = PlayerNote {
        text: text.to_owned(),
        name: note
            .name
            .and_then(|name| RiotId::new(&name.game_name, &name.tag_line)),
        updated_at: note.updated_at.clamp(0, now.max(0)),
        ..note
    };
    Some((puuid, note))
}

#[cfg(test)]
#[allow(dead_code, unreachable_pub)]
mod v0027;

#[cfg(test)]
mod tests {
    use super::*;

    /// The clock of an import: later than every note's time here.
    const NOW: i64 = 1_000;

    fn name(game_name: &str) -> Option<RiotId> {
        RiotId::new(game_name, "1")
    }

    fn note(tag: Option<NoteTag>, text: &str, updated_at: i64) -> PlayerNote {
        PlayerNote {
            tag,
            text: text.into(),
            name: None,
            updated_at,
        }
    }

    #[test]
    fn notes_round_trip_and_an_empty_one_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.json");
        let store = NoteStore::open(&path);
        let saved = store
            .set(
                "p1",
                Some(NoteTag::Weak),
                "  抢龙不看小地图 ",
                name("Ann"),
                5,
            )
            .unwrap()
            .unwrap();
        assert_eq!(saved.text, "抢龙不看小地图", "the text is trimmed");
        store.set("p2", None, "好人", name("Bo"), 9).unwrap();
        let again = NoteStore::open(&path);
        assert_eq!(again.get("p1"), Some(saved));
        assert_eq!(
            again
                .list()
                .iter()
                .map(|entry| entry.puuid.as_str())
                .collect::<Vec<_>>(),
            ["p2", "p1"],
            "the newest first"
        );
        assert_eq!(again.set("p2", None, "   ", None, 10).unwrap(), None);
        assert_eq!(NoteStore::open(&path).get("p2"), None, "removed on disk");
        assert!(again.delete("p1").unwrap());
        assert!(!again.delete("p1").unwrap());
        assert!(NoteStore::open(&path).list().is_empty());
    }

    #[test]
    fn a_long_text_or_a_full_store_is_refused_and_a_bad_file_moved_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.json");
        let store = NoteStore::open(&path);
        let long = "字".repeat(MAX_TEXT + 1);
        assert!(matches!(
            store.set("p", None, &long, None, 1),
            Err(NoteError::TooLong)
        ));
        assert!(
            store
                .set("p", None, &"字".repeat(MAX_TEXT), None, 1)
                .is_ok(),
            "characters, not bytes"
        );
        {
            let mut notes = store.lock();
            for index in 0..MAX_NOTES - 1 {
                notes.insert(format!("x{index}"), note(None, "t", 0));
            }
        }
        assert!(matches!(
            store.set("new", Some(NoteTag::Toxic), "", None, 2),
            Err(NoteError::Full)
        ));
        assert!(
            store.set("p", Some(NoteTag::Toxic), "", None, 2).is_ok(),
            "a note already kept can still change"
        );

        fs::write(&path, b"{ not json").unwrap();
        let moved = NoteStore::open(&path);
        assert!(moved.list().is_empty());
        assert!(path.with_extension("json.invalid").exists());
        let status = moved.status();
        assert!(status.moved_aside && !status.unreadable, "{status:?}");
        assert_eq!(
            (status.count, status.limit, status.text_limit),
            (0, 5000, 200)
        );
        assert!(
            moved.set("p", Some(NoteTag::Ace), "", None, 3).is_ok(),
            "a file moved aside is not overwritten: notes go on"
        );
    }

    #[test]
    fn the_five_tags_are_written_in_the_form_0_0_28_reads_and_read_back_as_they_were() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.json");
        let store = NoteStore::open(&path);
        for (index, tag) in NoteTag::ALL.into_iter().enumerate() {
            store
                .set(&format!("p{index}"), Some(tag), "t", name("N"), 1)
                .unwrap();
        }
        let written: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let fields = |puuid: &str| {
            let entry = &written[puuid];
            (entry["tag"].clone(), entry.get("mark").cloned())
        };
        assert_eq!(
            fields("p0"),
            ("reliable".into(), Some("ace".into())),
            "大神 is 靠谱 to an older winer, itself in `mark`"
        );
        assert_eq!(fields("p1"), ("reliable".into(), None));
        assert_eq!(
            fields("p2"),
            ("weak".into(), None),
            "带不动 keeps the value 坑 had"
        );
        assert_eq!(fields("p3"), ("toxic".into(), None));
        assert_eq!(fields("p4"), ("troll".into(), None));
        let again = NoteStore::open(&path);
        for (index, tag) in NoteTag::ALL.into_iter().enumerate() {
            assert_eq!(again.get(&format!("p{index}")).unwrap().tag, Some(tag));
        }
    }

    #[test]
    fn a_file_this_version_wrote_opens_in_0_0_28_with_every_note() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.json");
        let store = NoteStore::open(&path);
        for (index, tag) in NoteTag::ALL.into_iter().enumerate() {
            store
                .set(
                    &format!("p{index}"),
                    Some(tag),
                    "备注",
                    name("N"),
                    10 + index as i64,
                )
                .unwrap();
        }
        store.set("text", None, "只有备注", None, 20).unwrap();
        assert!(store.rename([("p0", &RiotId::new("New", "2").unwrap())]));
        store.save().unwrap();
        let invalid = path.with_extension("json.invalid");

        // The very code 0.0.27 runs (`notes/v0027.rs`).
        let old = v0027::NoteStore::open(&path);
        assert!(!invalid.exists(), "not moved aside");
        let listed = old.list();
        assert_eq!(listed.len(), 6, "every note: {listed:?}");
        let tag = |puuid: &str| old.get(puuid).unwrap().tag;
        assert_eq!(
            tag("p0"),
            Some(v0027::NoteTag::Reliable),
            "大神 shows as 靠谱"
        );
        assert_eq!(tag("p1"), Some(v0027::NoteTag::Reliable));
        assert_eq!(tag("p2"), Some(v0027::NoteTag::Weak));
        assert_eq!(tag("p3"), Some(v0027::NoteTag::Toxic));
        assert_eq!(tag("p4"), Some(v0027::NoteTag::Troll));
        assert_eq!(tag("text"), None);
        assert_eq!(old.get("p0").unwrap().text, "备注");
        assert_eq!(old.get("p0").unwrap().name, RiotId::new("New", "2"));

        // 0.0.27 saving a note writes the file again with its own fields only: the 大神 it never
        // knew are 靠谱 when this version reads them back, and nothing is lost.
        old.set("p3", Some(v0027::NoteTag::Troll), "换了", None, 30)
            .unwrap();
        let back = NoteStore::open(&path);
        assert_eq!(back.list().len(), 6);
        assert_eq!(back.get("p0").unwrap().tag, Some(NoteTag::Reliable));
        assert_eq!(back.get("p2").unwrap().tag, Some(NoteTag::Weak));
        assert_eq!(back.get("p3").unwrap().text, "换了");
        assert!(!invalid.exists());

        // And what 0.0.27 wrote from the start opens here as it was.
        let fresh = dir.path().join("old.json");
        let old = v0027::NoteStore::open(&fresh);
        old.set("a", Some(v0027::NoteTag::Weak), "坑", name("A"), 1)
            .unwrap();
        assert_eq!(
            NoteStore::open(&fresh).get("a"),
            Some(PlayerNote {
                tag: Some(NoteTag::Weak),
                text: "坑".into(),
                name: name("A"),
                updated_at: 1,
            })
        );
    }

    #[test]
    fn a_tag_or_mark_this_version_does_not_know_reads_as_none_and_keeps_the_text() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.json");
        fs::write(
            &path,
            r#"{
                "a": {"tag": "legend", "text": "以后的标记", "name": null, "updatedAt": 1},
                "b": {"tag": "toxic", "mark": "legend", "text": "", "name": null, "updatedAt": 2},
                "c": {"tag": 3, "mark": null, "text": "x", "updatedAt": 3, "seen": 4},
                "d": {"text": "没有标记", "updatedAt": 4}
            }"#,
        )
        .unwrap();
        let store = NoteStore::open(&path);
        assert!(!path.with_extension("json.invalid").exists());
        assert_eq!(store.get("a"), Some(note(None, "以后的标记", 1)));
        assert_eq!(
            store.get("b").unwrap().tag,
            Some(NoteTag::Toxic),
            "a mark it does not know falls back to the tag"
        );
        assert_eq!(store.get("c"), Some(note(None, "x", 3)));
        assert_eq!(store.get("d"), Some(note(None, "没有标记", 4)));
        assert!(!store.status().moved_aside);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        // A folder where the file should be: reading it fails, and not for want of a file.
        let path = dir.path().join("notes.json");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("inside"), "kept").unwrap();
        let store = NoteStore::open(&path);
        assert!(store.status().unreadable);
        assert!(matches!(
            store.set("p", Some(NoteTag::Ace), "", None, 1),
            Err(NoteError::Io(_))
        ));
        assert!(store.clear().is_ok(), "nothing to clear writes nothing");
        assert!(matches!(
            store.import(r#"{"p": {"tag": "weak", "text": "", "updatedAt": 1}}"#, NOW),
            Err(NoteError::Io(_))
        ));
        assert!(store.save().is_err());
        assert_eq!(fs::read_to_string(path.join("inside")).unwrap(), "kept");
    }

    #[test]
    fn clearing_removes_every_note_in_one_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.json");
        let store = NoteStore::open(&path);
        assert_eq!(store.clear().unwrap(), 0);
        assert!(!path.exists(), "nothing to clear writes nothing");
        store.set("a", Some(NoteTag::Ace), "", None, 1).unwrap();
        store.set("b", None, "x", None, 2).unwrap();
        assert_eq!(store.clear().unwrap(), 2);
        assert!(store.list().is_empty());
        assert!(NoteStore::open(&path).list().is_empty(), "on disk too");
    }

    #[test]
    fn a_name_met_in_a_match_replaces_the_kept_one_and_leaves_the_time() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.json");
        let store = NoteStore::open(&path);
        store
            .set("a", Some(NoteTag::Weak), "", name("Old"), 5)
            .unwrap();
        store.set("b", None, "x", None, 6).unwrap();
        let new = RiotId::new("New", "9").unwrap();
        assert!(
            !store.rename([("a", &RiotId::new("Old", "1").unwrap())]),
            "the same name changes nothing"
        );
        assert!(
            !store.rename([("nobody", &new)]),
            "a player without a note gets none"
        );
        assert!(store.rename([("a", &new), ("b", &new)]));
        assert_eq!(store.get("a").unwrap().name, Some(new.clone()));
        assert_eq!(
            store.get("a").unwrap().updated_at,
            5,
            "the time is the save's"
        );
        assert_eq!(store.get("b").unwrap().name, Some(new.clone()));
        assert_eq!(store.get("nobody"), None);
        assert_eq!(
            NoteStore::open(&path).get("a").unwrap().name,
            name("Old"),
            "memory only, until saved"
        );
        store.save().unwrap();
        let saved = NoteStore::open(&path).get("a").unwrap();
        assert_eq!((saved.name, saved.updated_at), (Some(new), 5));
        assert!(
            !fs::read_to_string(&path).unwrap().contains("Old"),
            "no former name is kept"
        );
    }

    #[test]
    fn an_export_imports_into_another_pc_merging_by_the_time_of_each_note() {
        let dir = tempfile::tempdir().unwrap();
        let here = NoteStore::open(dir.path().join("here.json"));
        here.set("ace", Some(NoteTag::Ace), "大神", name("A"), 10)
            .unwrap();
        here.set("weak", Some(NoteTag::Weak), "新的", name("W"), 30)
            .unwrap();
        here.set("same", Some(NoteTag::Toxic), "", None, 5).unwrap();
        let (count, file) = here.export(99);
        assert_eq!(count, 3);
        let value: serde_json::Value = serde_json::from_str(&file).unwrap();
        assert_eq!(value["format"], EXPORT_FORMAT);
        assert_eq!(value["version"], 1);
        assert_eq!(value["exportedAt"], 99);
        assert_eq!(value["marks"][0]["puuid"], "ace");
        assert_eq!(
            (&value["marks"][0]["tag"], &value["marks"][0]["mark"]),
            (&"reliable".into(), &"ace".into()),
            "the file's notes are in the downgrade-safe form too"
        );

        let there = NoteStore::open(dir.path().join("there.json"));
        there
            .set("weak", Some(NoteTag::Troll), "旧的", name("W0"), 20)
            .unwrap();
        there
            .set("same", Some(NoteTag::Reliable), "", None, 5)
            .unwrap();
        there.set("newer", None, "只在这台", None, 1).unwrap();
        there.set("ace", None, "这台更新", None, 50).unwrap();
        let report = there.import(&file, NOW).unwrap();
        assert_eq!(
            report,
            NoteImport {
                added: 0,
                updated: 1,
                skipped: 2,
                invalid: 0,
                full: 0,
            }
        );
        assert_eq!(there.get("weak").unwrap().text, "新的", "the newer wins");
        assert_eq!(
            there.get("same").unwrap().tag,
            Some(NoteTag::Reliable),
            "as new is kept"
        );
        assert_eq!(there.get("ace").unwrap().text, "这台更新");
        assert!(there.get("newer").is_some(), "an import never removes");
        let fresh = NoteStore::open(dir.path().join("fresh.json"));
        assert_eq!(fresh.import(&file, NOW).unwrap().added, 3);
        assert_eq!(fresh.list(), here.list(), "a whole copy");
        assert_eq!(
            NoteStore::open(dir.path().join("fresh.json")).list(),
            here.list(),
            "on disk"
        );
        assert_eq!(
            fresh.import(&file, NOW).unwrap().skipped,
            3,
            "again, nothing is newer"
        );
    }

    #[test]
    fn an_import_takes_a_copied_notes_file_skips_what_is_no_note_and_refuses_another_file() {
        let dir = tempfile::tempdir().unwrap();
        let old = v0027::NoteStore::open(dir.path().join("old.json"));
        old.set("a", Some(v0027::NoteTag::Weak), "坑", name("A"), 1)
            .unwrap();
        let copied = fs::read_to_string(dir.path().join("old.json")).unwrap();
        let store = NoteStore::open(dir.path().join("notes.json"));
        assert_eq!(
            store.import(&copied, NOW).unwrap().added,
            1,
            "0.0.27's own file"
        );
        assert_eq!(store.get("a").unwrap().tag, Some(NoteTag::Weak));

        let long = "字".repeat(MAX_TEXT + 1);
        let file = serde_json::json!({
            "format": EXPORT_FORMAT, "version": 2, "exportedAt": 1,
            "marks": [
                {"puuid": "b", "tag": "ace", "text": " 好 ", "name": {"gameName": "", "tagLine": "1"},
                    "updatedAt": 2, "later": true},
                {"puuid": "c", "tag": null, "text": "  ", "updatedAt": 2},
                {"puuid": "../d", "tag": "weak", "text": "", "updatedAt": 2},
                {"puuid": "e", "tag": "weak", "text": long, "updatedAt": 2},
                {"tag": "weak", "text": "", "updatedAt": 2},
                {"puuid": "f", "tag": "weak"},
                "nonsense"
            ]
        })
        .to_string();
        let report = store.import(&file, NOW).unwrap();
        assert_eq!((report.added, report.invalid), (1, 6), "{report:?}");
        assert_eq!(
            store.get("b"),
            Some(PlayerNote {
                tag: Some(NoteTag::Ace),
                text: "好".into(),
                name: None,
                updated_at: 2,
            }),
            "a tag the file names plainly reads too; the text is trimmed, an empty name none"
        );

        for other in [
            "",
            "[]",
            "not json",
            r#"{"format": "something-else", "marks": []}"#,
            r#"{"format": "winer-player-marks"}"#,
            r#"{"general": {"language": "zhCn"}, "appearance": {"theme": "dark"}}"#,
        ] {
            assert!(
                matches!(store.import(other, NOW), Err(NoteError::NotNotes)),
                "{other:?}"
            );
        }
        assert_eq!(
            store.import("{}", NOW).unwrap(),
            NoteImport::default(),
            "an empty notes file"
        );
        assert_eq!(store.list().len(), 2, "nothing refused changed anything");
    }

    #[test]
    fn an_import_keeps_each_time_between_1970_and_now() {
        // Past what a date can show (the list's dates would fail), or ahead of this PC's clock (it
        // would win every later merge): taken as the import's now; before 1970 as 1970.
        let dir = tempfile::tempdir().unwrap();
        let store = NoteStore::open(dir.path().join("notes.json"));
        let file = serde_json::json!({
            "format": EXPORT_FORMAT,
            "marks": [
                {"puuid": "far", "tag": "weak", "text": "", "updatedAt": 9_000_000_000_000_000_i64},
                {"puuid": "ahead", "tag": "weak", "text": "", "updatedAt": 4_102_444_800_000_i64},
                {"puuid": "before", "tag": "weak", "text": "", "updatedAt": i64::MIN},
                {"puuid": "fine", "tag": "weak", "text": "", "updatedAt": 50}
            ]
        })
        .to_string();
        assert_eq!(store.import(&file, 100).unwrap().added, 4);
        let times: Vec<(String, i64)> = store
            .list()
            .into_iter()
            .map(|entry| (entry.puuid, entry.note.updated_at))
            .collect();
        assert_eq!(
            times,
            [
                ("ahead".into(), 100),
                ("far".into(), 100),
                ("fine".into(), 50),
                ("before".into(), 0)
            ]
        );
        // Another PC's change made after the import wins.
        let later = serde_json::json!({
            "format": EXPORT_FORMAT,
            "marks": [{"puuid": "ahead", "tag": "toxic", "text": "", "updatedAt": 150}]
        })
        .to_string();
        assert_eq!(store.import(&later, 200).unwrap().updated, 1);
        assert_eq!(store.get("ahead").unwrap().tag, Some(NoteTag::Toxic));
    }

    #[test]
    fn a_save_with_no_name_keeps_the_name_kept() {
        // A seat whose identity the client hides, its record not read: no name to give.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.json");
        let store = NoteStore::open(&path);
        store
            .set("a", Some(NoteTag::Weak), "", name("Foo"), 5)
            .unwrap();
        let saved = store
            .set("a", Some(NoteTag::Toxic), "改了", None, 6)
            .unwrap()
            .unwrap();
        assert_eq!(saved.name, name("Foo"));
        assert_eq!(NoteStore::open(&path).get("a").unwrap().name, name("Foo"));
        let renamed = store
            .set("a", Some(NoteTag::Toxic), "", name("Bar"), 7)
            .unwrap()
            .unwrap();
        assert_eq!(
            renamed.name,
            name("Bar"),
            "a name given still takes its place"
        );
        assert_eq!(
            store.set("new", None, "x", None, 8).unwrap().unwrap().name,
            None
        );
    }

    #[test]
    fn an_import_fills_the_store_no_further_than_its_limit() {
        let dir = tempfile::tempdir().unwrap();
        let store = NoteStore::open(dir.path().join("notes.json"));
        {
            let mut notes = store.lock();
            for index in 0..MAX_NOTES - 1 {
                notes.insert(format!("x{index}"), note(None, "t", 0));
            }
        }
        let file = serde_json::json!({
            "format": EXPORT_FORMAT,
            "marks": [
                {"puuid": "new1", "tag": "weak", "text": "", "updatedAt": 1},
                {"puuid": "new2", "tag": "weak", "text": "", "updatedAt": 1},
                {"puuid": "x0", "tag": "weak", "text": "", "updatedAt": 1}
            ]
        })
        .to_string();
        let report = store.import(&file, NOW).unwrap();
        assert_eq!(
            (report.added, report.full, report.updated),
            (1, 1, 1),
            "{report:?}"
        );
        assert_eq!(store.list().len(), MAX_NOTES);
    }
}
