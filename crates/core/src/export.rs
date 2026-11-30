//! Files the window exports (match history as CSV or JSON, a share card as PNG), written into a
//! folder the shell names, the user's Downloads. The window chooses the name's stem; the
//! extension, the size and what may be in a name are decided here, and an existing file is never
//! overwritten.

use std::{
    borrow::Cow,
    fs::{self, OpenOptions},
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use ts_rs::TS;

use crate::CoreError;

/// An export's contents at most, in bytes: of UTF-8 for a CSV or JSON, of the decoded image for
/// a PNG.
pub const MAX_EXPORT_BYTES: usize = 10 * 1024 * 1024;
/// Characters in a name's stem at most.
pub const MAX_STEM: usize = 80;
/// `name (2)` … `name (99)` are tried after `name` itself.
const MAX_COPIES: u32 = 99;
/// The eight bytes every PNG file starts with.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
/// The longest base64 that can decode to `MAX_EXPORT_BYTES` or fewer: four characters for every
/// three bytes, the last group padded.
const MAX_PNG_BASE64: usize = MAX_EXPORT_BYTES.div_ceil(3) * 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ExportFormat {
    Csv,
    Json,
    /// An image the window drew, such as a share card. Its contents are the PNG in standard
    /// base64, without a `data:` prefix: IPC carries text.
    Png,
}

impl ExportFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
            Self::Png => "png",
        }
    }
}

/// Names Windows keeps for devices, with or without an extension.
const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// The stem, trimmed, when it can name a file in the folder and nothing else: no separator, no
/// character Windows refuses, no device name, no dot or space at the end.
pub fn check_stem(stem: &str) -> Result<&str, CoreError> {
    let stem = stem.trim();
    let invalid = |why: &str| Err(CoreError::Invalid(format!("not a file name: {why}")));
    let length = stem.chars().count();
    if length == 0 || length > MAX_STEM {
        return invalid("empty or too long");
    }
    if stem.chars().any(|c| {
        c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
    }) {
        return invalid("a character Windows refuses");
    }
    if stem == "." || stem == ".." || stem.ends_with('.') || stem.ends_with(' ') {
        return invalid("dots or spaces at the end");
    }
    let base = stem
        .split('.')
        .next()
        .unwrap_or(stem)
        .trim_end()
        .to_ascii_uppercase();
    let numbered = |prefix: &str| {
        base.strip_prefix(prefix)
            .is_some_and(|digit| digit.len() == 1 && matches!(digit.as_bytes()[0], b'1'..=b'9'))
    };
    if RESERVED.contains(&base.as_str()) || numbered("COM") || numbered("LPT") {
        return invalid("a device name");
    }
    Ok(stem)
}

/// Writes `contents` as `<stem>.<extension>` in `dir`, or as `<stem> (2)` and so on when that one
/// is taken; a CSV starts with a byte order mark, so Excel reads it as UTF-8, and a PNG is written
/// as the bytes its base64 holds (`decode_png`). Returns the path written. A file left half
/// written by a failure is removed.
pub fn write_export(
    dir: &Path,
    stem: &str,
    format: ExportFormat,
    contents: &str,
) -> Result<PathBuf, CoreError> {
    let stem = check_stem(stem)?;
    let bytes = match format {
        ExportFormat::Csv | ExportFormat::Json => {
            if contents.len() > MAX_EXPORT_BYTES {
                return Err(too_large());
            }
            Cow::Borrowed(contents.as_bytes())
        }
        ExportFormat::Png => Cow::Owned(decode_png(contents)?),
    };
    let extension = format.extension();
    for copy in 1..=MAX_COPIES {
        let name = if copy == 1 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem} ({copy}).{extension}")
        };
        let path = dir.join(name);
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        };
        let written = (|| -> io::Result<()> {
            if format == ExportFormat::Csv {
                file.write_all("\u{feff}".as_bytes())?;
            }
            file.write_all(&bytes)?;
            file.sync_all()
        })();
        if let Err(error) = written {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(error.into());
        }
        return Ok(path);
    }
    Err(CoreError::Invalid(format!(
        "{stem}.{extension} and {MAX_COPIES} numbered copies are all taken"
    )))
}

/// The image a PNG export's base64 holds, refused unless it starts as a PNG does and fits the cap.
/// Too long a text is refused before anything is decoded, so no more than about
/// `MAX_EXPORT_BYTES` is ever allocated for it.
fn decode_png(base64: &str) -> Result<Vec<u8>, CoreError> {
    if base64.len() > MAX_PNG_BASE64 {
        return Err(too_large());
    }
    let bytes = STANDARD
        .decode(base64)
        .map_err(|error| CoreError::Invalid(format!("not base64: {error}")))?;
    if !bytes.starts_with(&PNG_SIGNATURE) {
        return Err(CoreError::Invalid("not a PNG".into()));
    }
    if bytes.len() > MAX_EXPORT_BYTES {
        return Err(too_large());
    }
    Ok(bytes)
}

fn too_large() -> CoreError {
    CoreError::Invalid(format!(
        "an export holds {} MB at most",
        MAX_EXPORT_BYTES / 1024 / 1024
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes that start as a PNG does, which is all an export reads of one.
    fn png(rest: &[u8]) -> Vec<u8> {
        [PNG_SIGNATURE.as_slice(), rest].concat()
    }

    /// Saves `image` as a PNG export, encoded as the window sends one.
    fn save_png(dir: &Path, stem: &str, image: &[u8]) -> Result<PathBuf, CoreError> {
        write_export(dir, stem, ExportFormat::Png, &STANDARD.encode(image))
    }

    fn is_empty(dir: &Path) -> bool {
        fs::read_dir(dir).unwrap().next().is_none()
    }

    #[test]
    fn a_stem_names_a_file_in_the_folder_and_nothing_else() {
        assert_eq!(
            check_stem("  winer 战绩 Ann#1 2026-10-08 ").unwrap(),
            "winer 战绩 Ann#1 2026-10-08"
        );
        for bad in [
            "",
            "   ",
            "a/b",
            "a\\b",
            "..",
            ".",
            "name.",
            "a:b",
            "a*b",
            "a?b",
            "a\"b",
            "a|b",
            "a<b",
            "tab\there",
            "CON",
            "con",
            "nul.csv",
            "COM1",
            "lpt9",
            "Aux ",
        ] {
            assert!(check_stem(bad).is_err(), "{bad:?}");
        }
        assert!(check_stem("COM0").is_ok(), "only COM1 to COM9 are devices");
        assert!(check_stem("CONSOLE").is_ok());
        assert!(check_stem(&"字".repeat(MAX_STEM)).is_ok());
        assert!(check_stem(&"字".repeat(MAX_STEM + 1)).is_err());
    }

    #[test]
    fn an_export_never_overwrites_and_a_csv_starts_with_a_bom() {
        let dir = tempfile::tempdir().unwrap();
        let first = write_export(dir.path(), "games", ExportFormat::Csv, "a,b\n").unwrap();
        assert_eq!(first, dir.path().join("games.csv"));
        assert_eq!(fs::read(&first).unwrap(), "\u{feff}a,b\n".as_bytes());
        let second = write_export(dir.path(), "games", ExportFormat::Csv, "c\n").unwrap();
        assert_eq!(second, dir.path().join("games (2).csv"));
        assert_eq!(
            fs::read(&first).unwrap(),
            "\u{feff}a,b\n".as_bytes(),
            "the first is left as it was"
        );
        let json = write_export(dir.path(), "games", ExportFormat::Json, "[]").unwrap();
        assert_eq!(json, dir.path().join("games.json"));
        assert_eq!(fs::read_to_string(&json).unwrap(), "[]", "no mark in JSON");

        for copy in 3..=MAX_COPIES {
            fs::write(dir.path().join(format!("games ({copy}).csv")), b"").unwrap();
        }
        assert!(write_export(dir.path(), "games", ExportFormat::Csv, "x").is_err());

        let big = "x".repeat(MAX_EXPORT_BYTES + 1);
        assert!(write_export(dir.path(), "big", ExportFormat::Json, &big).is_err());
        assert!(!dir.path().join("big.json").exists());
        assert!(write_export(dir.path(), "../escape", ExportFormat::Json, "[]").is_err());
    }

    #[test]
    fn the_window_names_a_format_as_the_bindings_do() {
        let formats = [
            ("csv", ExportFormat::Csv),
            ("json", ExportFormat::Json),
            ("png", ExportFormat::Png),
        ];
        for (name, format) in formats {
            let parsed: ExportFormat = serde_json::from_value(name.into()).unwrap();
            assert_eq!(parsed, format, "{name}");
        }
    }

    #[test]
    fn a_png_is_written_as_the_bytes_its_base64_holds() {
        let dir = tempfile::tempdir().unwrap();
        let stem = "winer 战绩 阿狸 2026-11-28";
        let card = png(b"\0\0\0\rIHDR\0\0\x048\0\0\x05\xa0");
        let first = save_png(dir.path(), stem, &card).unwrap();
        assert_eq!(first, dir.path().join(format!("{stem}.png")));
        // The decoded bytes alone: no mark, nothing of the base64.
        assert_eq!(fs::read(&first).unwrap(), card);

        let other = png(b"another card");
        let second = save_png(dir.path(), stem, &other).unwrap();
        assert_eq!(second, dir.path().join(format!("{stem} (2).png")));
        assert_eq!(fs::read(&second).unwrap(), other);
        assert_eq!(fs::read(&first).unwrap(), card, "left as it was");
    }

    #[test]
    fn a_png_export_refuses_what_is_not_a_png_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let card = STANDARD.encode(png(b"card"));
        for bad in [
            // Not standard base64 on its own.
            "not base64!".to_owned(),
            format!("data:image/png;base64,{card}"),
            // Base64 of something else.
            String::new(),
            STANDARD.encode(&PNG_SIGNATURE[..7]),
            STANDARD.encode(b"GIF89a\x01\0\x01\0"),
            STANDARD.encode(b"\xff\xd8\xff\xe0\0\x10JFIF"),
        ] {
            let written = write_export(dir.path(), "card", ExportFormat::Png, &bad);
            assert!(written.is_err(), "{bad:?}");
        }
        assert!(is_empty(dir.path()));
    }

    #[test]
    fn a_png_export_holds_ten_megabytes_at_most() {
        let dir = tempfile::tempdir().unwrap();
        // Longer than the base64 of any image the cap allows, so refused before it is decoded:
        // the size is the reason given, though `!` is not base64 at all.
        let long = "!".repeat(MAX_PNG_BASE64 + 1);
        let error = write_export(dir.path(), "big", ExportFormat::Png, &long).unwrap_err();
        assert_eq!(error.to_string(), too_large().to_string());

        // Short enough as base64, a byte over the cap once decoded.
        let over = STANDARD.encode(png(&vec![0; MAX_EXPORT_BYTES + 1 - PNG_SIGNATURE.len()]));
        assert!(over.len() <= MAX_PNG_BASE64);
        let error = write_export(dir.path(), "big", ExportFormat::Png, &over).unwrap_err();
        assert_eq!(error.to_string(), too_large().to_string());
        assert!(is_empty(dir.path()));

        // The cap itself is written.
        let full = png(&vec![0; MAX_EXPORT_BYTES - PNG_SIGNATURE.len()]);
        let written = save_png(dir.path(), "full", &full).unwrap();
        let size = fs::metadata(written).unwrap().len();
        assert_eq!(size, MAX_EXPORT_BYTES as u64);
    }
}
