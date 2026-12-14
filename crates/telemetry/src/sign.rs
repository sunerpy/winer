//! The per-release key and the request's signature.
//!
//! - key = HMAC-SHA256(master, `winer-telemetry/v1/` + version): each release has its own, so a key
//!   extracted from 0.0.28 can only pose as 0.0.28. A rotated master adds a label
//!   (`winer-telemetry/v1/k2/` + version, [`derive_key_labelled`]).
//! - signature = Base64(HMAC-SHA256(key, the scheme, the method, the path, the timestamp, the nonce
//!   and the body's SHA-256 in hex, joined by `\n`)).

use std::fmt;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::{digest, hmac};

use crate::SCHEME;

/// How far a request's timestamp may be from the server's clock, either way.
pub const MAX_SKEW_SECS: i64 = 300;

/// A per-release key: 32 bytes. Its `Debug` never shows them.
#[derive(Clone, PartialEq, Eq)]
pub struct Key([u8; 32]);

impl Key {
    pub fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// 64 hex digits, either case.
    pub fn from_hex(text: &str) -> Option<Self> {
        let bytes = crate::config::decode_hex32(text)?;
        Some(Self(bytes))
    }

    pub fn to_hex(&self) -> String {
        crate::config::encode_hex(&self.0)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(..)")
    }
}

/// Why a request's signature is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignError {
    /// The timestamp is more than [`MAX_SKEW_SECS`] from the server's clock.
    Clock,
    /// Not Base64 of 32 bytes, or not the HMAC of this request with this key.
    Signature,
}

impl fmt::Display for SignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Clock => "the timestamp is outside the allowed window",
            Self::Signature => "the signature does not match",
        })
    }
}

impl std::error::Error for SignError {}

/// The key of `version`, derived from `master`.
pub fn derive_key(master: &[u8], version: &str) -> Key {
    derive_key_labelled(master, None, version)
}

/// The key of `version` for a master that carries `label` (`k2` after a rotation; none for the
/// first): `winer-telemetry/v1/k2/0.0.30`.
pub fn derive_key_labelled(master: &[u8], label: Option<&str>, version: &str) -> Key {
    let message = match label {
        Some(label) if !label.is_empty() => format!("{SCHEME}/{label}/{version}"),
        _ => format!("{SCHEME}/{version}"),
    };
    let tag = hmac::sign(
        &hmac::Key::new(hmac::HMAC_SHA256, master),
        message.as_bytes(),
    );
    let mut bytes = [0u8; 32];
    bytes.copy_from_slice(tag.as_ref());
    Key(bytes)
}

/// The body's SHA-256, as 64 lowercase hex digits.
pub fn body_sha256(body: &[u8]) -> String {
    crate::config::encode_hex(digest::digest(&digest::SHA256, body).as_ref())
}

/// What is signed: the scheme, the method, the path, the timestamp, the nonce and the body's
/// SHA-256, one a line.
pub fn signing_string(
    method: &str,
    path: &str,
    timestamp: i64,
    nonce: &str,
    body: &[u8],
) -> String {
    format!(
        "{SCHEME}\n{method}\n{path}\n{timestamp}\n{nonce}\n{}",
        body_sha256(body)
    )
}

/// The `X-Winer-Signature` of a request.
pub fn sign(
    key: &Key,
    method: &str,
    path: &str,
    timestamp: i64,
    nonce: &str,
    body: &[u8],
) -> String {
    let message = signing_string(method, path, timestamp, nonce, body);
    let tag = hmac::sign(
        &hmac::Key::new(hmac::HMAC_SHA256, &key.0),
        message.as_bytes(),
    );
    STANDARD.encode(tag.as_ref())
}

/// Whether `signature` is this request's with `key`, compared in constant time.
pub fn verify(
    key: &Key,
    method: &str,
    path: &str,
    timestamp: i64,
    nonce: &str,
    body: &[u8],
    signature: &str,
) -> Result<(), SignError> {
    let tag = STANDARD
        .decode(signature.trim())
        .map_err(|_| SignError::Signature)?;
    if tag.len() != 32 {
        return Err(SignError::Signature);
    }
    let message = signing_string(method, path, timestamp, nonce, body);
    hmac::verify(
        &hmac::Key::new(hmac::HMAC_SHA256, &key.0),
        message.as_bytes(),
        &tag,
    )
    .map_err(|_| SignError::Signature)
}

/// Whether a request signed at `timestamp` is within [`MAX_SKEW_SECS`] of `now`.
pub fn check_time(timestamp: i64, now: i64) -> Result<(), SignError> {
    if timestamp.abs_diff(now) <= MAX_SKEW_SECS.unsigned_abs() {
        Ok(())
    } else {
        Err(SignError::Clock)
    }
}

/// `X-Winer-Time`: plain decimal unix seconds, at most 12 digits.
pub fn parse_timestamp(text: &str) -> Option<i64> {
    (!text.is_empty() && text.len() <= 12 && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

/// `X-Winer-Nonce`: 32 lowercase hex digits.
pub fn valid_nonce(nonce: &str) -> bool {
    nonce.len() == 32
        && nonce
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::{METHOD, PATH};

    /// `vectors.json`, which the server's tests and the release workflow's Python check too.
    fn vectors() -> Value {
        serde_json::from_str(include_str!("../vectors.json")).unwrap()
    }

    fn text(vectors: &Value, name: &str) -> String {
        vectors[name].as_str().unwrap().to_owned()
    }

    fn master(vectors: &Value) -> Vec<u8> {
        crate::config::decode_hex32(&text(vectors, "master"))
            .unwrap()
            .to_vec()
    }

    #[test]
    fn the_shared_vectors_hold() {
        let v = vectors();
        let version = text(&v, "version");
        let key = derive_key(&master(&v), &version);
        assert_eq!(key.to_hex(), text(&v, "key"));
        assert_eq!(
            derive_key_labelled(&master(&v), Some("k2"), &version).to_hex(),
            text(&v, "keyK2")
        );
        assert_eq!(
            derive_key_labelled(&master(&v), Some(""), &version),
            key,
            "an empty label is the first master's"
        );
        let body = text(&v, "body");
        assert_eq!(body_sha256(body.as_bytes()), text(&v, "bodySha256"));
        let timestamp = v["timestamp"].as_i64().unwrap();
        let nonce = text(&v, "nonce");
        assert_eq!(text(&v, "method"), METHOD);
        assert_eq!(text(&v, "path"), PATH);
        assert_eq!(
            signing_string(METHOD, PATH, timestamp, &nonce, body.as_bytes()),
            format!(
                "winer-telemetry/v1\nPOST\n/v1/beat\n{timestamp}\n{nonce}\n{}",
                text(&v, "bodySha256")
            )
        );
        let signature = sign(&key, METHOD, PATH, timestamp, &nonce, body.as_bytes());
        assert_eq!(signature, text(&v, "signature"));
        assert_eq!(
            verify(
                &key,
                METHOD,
                PATH,
                timestamp,
                &nonce,
                body.as_bytes(),
                &signature
            ),
            Ok(())
        );
        let k2 = derive_key_labelled(&master(&v), Some("k2"), &version);
        assert_eq!(
            sign(&k2, METHOD, PATH, timestamp, &nonce, body.as_bytes()),
            text(&v, "signatureK2")
        );
    }

    #[test]
    fn a_key_of_another_version_or_master_does_not_verify() {
        let v = vectors();
        let body = text(&v, "body");
        let (timestamp, nonce) = (v["timestamp"].as_i64().unwrap(), text(&v, "nonce"));
        let signature = text(&v, "signature");
        let other_version = derive_key(&master(&v), "0.0.29");
        assert_eq!(
            verify(
                &other_version,
                METHOD,
                PATH,
                timestamp,
                &nonce,
                body.as_bytes(),
                &signature
            ),
            Err(SignError::Signature)
        );
        let other_master = derive_key(&[7u8; 32], &text(&v, "version"));
        assert_eq!(
            verify(
                &other_master,
                METHOD,
                PATH,
                timestamp,
                &nonce,
                body.as_bytes(),
                &signature
            ),
            Err(SignError::Signature)
        );
    }

    #[test]
    fn any_altered_byte_is_refused() {
        let v = vectors();
        let key = derive_key(&master(&v), &text(&v, "version"));
        let body = text(&v, "body").into_bytes();
        let (timestamp, nonce) = (v["timestamp"].as_i64().unwrap(), text(&v, "nonce"));
        let signature = text(&v, "signature");
        for at in 0..body.len() {
            let mut altered = body.clone();
            altered[at] ^= 0x01;
            assert_eq!(
                verify(&key, METHOD, PATH, timestamp, &nonce, &altered, &signature),
                Err(SignError::Signature),
                "body byte {at}"
            );
        }
        let ok = |method: &str, path: &str, timestamp: i64, nonce: &str, signature: &str| {
            verify(&key, method, path, timestamp, nonce, &body, signature)
        };
        assert_eq!(
            ok("GET", PATH, timestamp, &nonce, &signature),
            Err(SignError::Signature)
        );
        assert_eq!(
            ok(METHOD, "/v1/forget", timestamp, &nonce, &signature),
            Err(SignError::Signature)
        );
        assert_eq!(
            ok(METHOD, PATH, timestamp + 1, &nonce, &signature),
            Err(SignError::Signature)
        );
        let other_nonce = nonce.replace('9', "8");
        assert_eq!(
            ok(METHOD, PATH, timestamp, &other_nonce, &signature),
            Err(SignError::Signature)
        );
        let mut tag = STANDARD.decode(&signature).unwrap();
        tag[31] ^= 0x80;
        assert_eq!(
            ok(METHOD, PATH, timestamp, &nonce, &STANDARD.encode(&tag)),
            Err(SignError::Signature)
        );
        assert_eq!(
            ok(METHOD, PATH, timestamp, &nonce, "not base64!"),
            Err(SignError::Signature)
        );
        assert_eq!(
            ok(METHOD, PATH, timestamp, &nonce, &STANDARD.encode([0u8; 16])),
            Err(SignError::Signature),
            "a short tag"
        );
        assert_eq!(
            ok(METHOD, PATH, timestamp, &nonce, ""),
            Err(SignError::Signature)
        );
    }

    #[test]
    fn a_stale_or_future_timestamp_outside_five_minutes_is_refused() {
        let now = 1_797_072_120;
        assert_eq!(check_time(now, now), Ok(()));
        assert_eq!(check_time(now - 300, now), Ok(()));
        assert_eq!(check_time(now + 300, now), Ok(()));
        assert_eq!(check_time(now - 301, now), Err(SignError::Clock));
        assert_eq!(check_time(now + 301, now), Err(SignError::Clock));
        assert_eq!(check_time(0, now), Err(SignError::Clock));
        assert_eq!(check_time(i64::MAX, now), Err(SignError::Clock));
    }

    #[test]
    fn timestamps_and_nonces_have_one_spelling() {
        assert_eq!(parse_timestamp("1797072120"), Some(1_797_072_120));
        for bad in ["", "-1", "+1", "1e9", "17970721200000", " 1"] {
            assert_eq!(parse_timestamp(bad), None, "{bad:?}");
        }
        assert!(valid_nonce("9c1f0e7a4b2d6c83e5a1f04b7d9e2c16"));
        assert!(!valid_nonce("9C1F0E7A4B2D6C83E5A1F04B7D9E2C16"));
        assert!(!valid_nonce("9c1f0e7a4b2d6c83e5a1f04b7d9e2c1"));
        assert!(!valid_nonce("9c1f0e7a4b2d6c83e5a1f04b7d9e2c1g"));
    }

    #[test]
    fn a_key_never_shows_in_debug_output() {
        let key = Key::new([0xab; 32]);
        assert_eq!(format!("{key:?}"), "Key(..)");
        assert_eq!(Key::from_hex(&key.to_hex()), Some(key));
    }
}
