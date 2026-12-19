//! The report: seven fields and nothing else. Unknown fields are refused, every value is checked
//! against a narrow form, and the body's version must be the one whose key signed it.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The languages a report may name, winer's own (`zh-CN`, `en`) and the Windows display languages
/// most of its users have; anything else is sent and stored as `other`.
pub const LANGS: &[&str] = &[
    "zh-CN", "zh-TW", "zh-HK", "zh-MO", "zh-SG", "en", "en-US", "en-GB", "ja-JP", "ko-KR", "vi-VN",
    "th-TH", "ru-RU", "de-DE", "fr-FR", "es-ES", "pt-BR", "other",
];

/// When a report is sent: 30 s after start, every 10 minutes while winer runs, and at exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Event {
    Start,
    Beat,
    Stop,
}

impl Event {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Beat => "beat",
            Self::Stop => "stop",
        }
    }
}

/// One report, in the field order it is sent in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Payload {
    /// The install id: a random UUID v4 made on the first run, never derived from the hardware,
    /// the system or any account.
    pub id: String,
    pub event: Event,
    /// winer's version, as `WINER_VERSION` has it.
    pub version: String,
    /// Windows' major.minor.build, nothing finer.
    pub os: String,
    /// winer's own language, from [`LANGS`].
    pub lang: String,
    /// The Windows display language, from [`LANGS`].
    pub os_lang: String,
    /// Whether winer is connected to the League client: yes or no, nothing about which.
    pub client: bool,
}

/// Why a body is not a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemaError {
    /// Not JSON, a field missing, an unknown field or a value of the wrong type.
    Json,
    Id,
    Version,
    /// The body names another version than the one whose key signed it.
    VersionMismatch,
    Os,
    Lang,
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Json => "the body is not a report",
            Self::Id => "the id is not a UUID v4",
            Self::Version => "the version is not dotted numbers",
            Self::VersionMismatch => "the body's version is not the signed one",
            Self::Os => "the Windows version is not dotted numbers",
            Self::Lang => "a language is not on the list",
        })
    }
}

impl std::error::Error for SchemaError {}

impl Payload {
    /// The body as sent: compact JSON in the fields' order.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("a report serializes")
    }

    /// The report in `body`, signed for `signed_version`.
    pub fn parse(body: &[u8], signed_version: &str) -> Result<Self, SchemaError> {
        let payload: Self = serde_json::from_slice(body).map_err(|_| SchemaError::Json)?;
        payload.check()?;
        if payload.version != signed_version {
            return Err(SchemaError::VersionMismatch);
        }
        Ok(payload)
    }

    /// Every field in its form.
    pub fn check(&self) -> Result<(), SchemaError> {
        if !valid_id(&self.id) {
            return Err(SchemaError::Id);
        }
        if !valid_dotted(&self.version) {
            return Err(SchemaError::Version);
        }
        if !valid_dotted(&self.os) {
            return Err(SchemaError::Os);
        }
        if !LANGS.contains(&self.lang.as_str()) || !LANGS.contains(&self.os_lang.as_str()) {
            return Err(SchemaError::Lang);
        }
        Ok(())
    }
}

/// A lowercase UUID v4 as 36 characters: 8-4-4-4-12 hex digits, the version digit `4` and the
/// variant digit one of `89ab`.
pub fn valid_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(at, &byte)| match at {
            8 | 13 | 18 | 23 => byte == b'-',
            14 => byte == b'4',
            19 => matches!(byte, b'8' | b'9' | b'a' | b'b'),
            _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
        })
}

/// One to four dot-separated numbers of one to six digits each (`0.0.28`, `10.0.26100`).
pub fn valid_dotted(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    (1..=4).contains(&parts.len())
        && parts
            .iter()
            .all(|part| (1..=6).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit()))
}

/// `tag` as the list names it (`zh-cn` is `zh-CN`), or `other`.
pub fn lang_of(tag: &str) -> &'static str {
    LANGS
        .iter()
        .find(|known| known.eq_ignore_ascii_case(tag.trim()))
        .copied()
        .unwrap_or("other")
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"id":"7f3c9a2e-5b1d-4c8e-9a0f-3e6b2d1c41d8","event":"beat","version":"0.0.28","os":"10.0.26100","lang":"zh-CN","osLang":"zh-CN","client":true}"#;

    fn sample() -> Payload {
        Payload {
            id: "7f3c9a2e-5b1d-4c8e-9a0f-3e6b2d1c41d8".into(),
            event: Event::Beat,
            version: "0.0.28".into(),
            os: "10.0.26100".into(),
            lang: "zh-CN".into(),
            os_lang: "zh-CN".into(),
            client: true,
        }
    }

    #[test]
    fn a_report_is_sent_as_these_seven_fields_in_this_order() {
        assert_eq!(sample().to_json(), BODY);
        assert_eq!(Payload::parse(BODY.as_bytes(), "0.0.28"), Ok(sample()));
    }

    #[test]
    fn a_body_for_another_version_than_the_signed_one_is_refused() {
        assert_eq!(
            Payload::parse(BODY.as_bytes(), "0.0.29"),
            Err(SchemaError::VersionMismatch)
        );
    }

    #[test]
    fn an_unknown_or_missing_field_or_a_wrong_type_is_refused() {
        let extra = BODY.replace(r#""client":true"#, r#""client":true,"riotId":"x"#);
        assert_eq!(
            Payload::parse(extra.as_bytes(), "0.0.28"),
            Err(SchemaError::Json)
        );
        let missing = BODY.replace(r#","client":true"#, "");
        assert_eq!(
            Payload::parse(missing.as_bytes(), "0.0.28"),
            Err(SchemaError::Json)
        );
        let typed = BODY.replace(r#""client":true"#, r#""client":"yes""#);
        assert_eq!(
            Payload::parse(typed.as_bytes(), "0.0.28"),
            Err(SchemaError::Json)
        );
        let event = BODY.replace(r#""beat""#, r#""ping""#);
        assert_eq!(
            Payload::parse(event.as_bytes(), "0.0.28"),
            Err(SchemaError::Json)
        );
        assert_eq!(
            Payload::parse(b"not json", "0.0.28"),
            Err(SchemaError::Json)
        );
    }

    #[test]
    fn each_field_is_checked_against_its_form() {
        let with = |change: fn(&mut Payload)| {
            let mut payload = sample();
            change(&mut payload);
            payload.check()
        };
        assert_eq!(
            with(|p| p.id = "7F3C9A2E-5B1D-4C8E-9A0F-3E6B2D1C41D8".into()),
            Err(SchemaError::Id)
        );
        assert_eq!(
            with(|p| p.id = "7f3c9a2e-5b1d-1c8e-9a0f-3e6b2d1c41d8".into()),
            Err(SchemaError::Id),
            "a v1 UUID"
        );
        assert_eq!(
            with(|p| p.id = "7f3c9a2e-5b1d-4c8e-ca0f-3e6b2d1c41d8".into()),
            Err(SchemaError::Id),
            "the variant"
        );
        assert_eq!(
            with(|p| p.id = "7f3c9a2e5b1d4c8e9a0f3e6b2d1c41d8".into()),
            Err(SchemaError::Id)
        );
        assert_eq!(
            with(|p| p.version = "0.0.28-qa".into()),
            Err(SchemaError::Version)
        );
        assert_eq!(with(|p| p.version = "".into()), Err(SchemaError::Version));
        assert_eq!(
            with(|p| p.version = "1.2.3.4.5".into()),
            Err(SchemaError::Version)
        );
        assert_eq!(
            with(|p| p.os = "10.0.26100.4652 x64".into()),
            Err(SchemaError::Os)
        );
        assert_eq!(with(|p| p.os = "10..0".into()), Err(SchemaError::Os));
        assert_eq!(
            with(|p| p.lang = "zh-cn".into()),
            Err(SchemaError::Lang),
            "the list's spelling only"
        );
        assert_eq!(with(|p| p.os_lang = "tlh".into()), Err(SchemaError::Lang));
        assert_eq!(
            with(|p| p.os = "10.0.26100.4652".into()),
            Ok(()),
            "four parts are dotted numbers"
        );
    }

    #[test]
    fn a_language_off_the_list_is_other() {
        assert_eq!(lang_of("zh-cn"), "zh-CN");
        assert_eq!(lang_of("EN-us"), "en-US");
        assert_eq!(lang_of("en"), "en");
        assert_eq!(lang_of("tlh-Latn"), "other");
        assert_eq!(lang_of(""), "other");
        assert!(LANGS.iter().all(|lang| lang_of(lang) == *lang));
    }
}
