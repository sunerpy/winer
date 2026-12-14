//! winer's usage statistics (使用统计), as winer sends them and the statistics server (`server/`)
//! checks them: the one report and its fields ([`Payload`]), the per-release key ([`derive_key`]),
//! the signature over each request ([`sign`], [`verify`]) and the build's configuration
//! ([`config`]). Both sides compile this crate, so the two can never disagree on a byte; the
//! shared vectors in `vectors.json` pin the values for both and for the release workflow's Python.
//!
//! Nothing here does I/O. What it can and cannot protect is said plainly: the per-release key ships
//! inside winer.exe and can be extracted. The signature only proves a request was made with the
//! key of the version it names; the server treats every request as untrusted all the same.

pub mod config;
#[cfg(feature = "protocol")]
mod payload;
#[cfg(feature = "protocol")]
mod sign;

#[cfg(feature = "protocol")]
pub use payload::{Event, LANGS, Payload, SchemaError, lang_of, valid_dotted, valid_id};
#[cfg(feature = "protocol")]
pub use sign::{
    Key, MAX_SKEW_SECS, SignError, body_sha256, check_time, derive_key, derive_key_labelled,
    parse_timestamp, sign, signing_string, valid_nonce, verify,
};

/// The protocol's name and version, the signature's first line and the key's derivation prefix.
pub const SCHEME: &str = "winer-telemetry/v1";
/// The one request winer makes.
pub const METHOD: &str = "POST";
pub const PATH: &str = "/v1/beat";
/// The largest body the server reads; a report is under 300 bytes.
pub const MAX_BODY: usize = 2048;

/// The request headers, lowercase as HTTP/2 and the server's lookups write them.
pub mod header {
    /// The version whose key signed the request; the body's `version` must say the same.
    pub const VERSION: &str = "x-winer-version";
    /// Unix seconds when the request was signed.
    pub const TIME: &str = "x-winer-time";
    /// 128 random bits as 32 lowercase hex digits, used once.
    pub const NONCE: &str = "x-winer-nonce";
    /// Base64 of the HMAC-SHA256 over [`crate::signing_string`].
    pub const SIGNATURE: &str = "x-winer-signature";
    /// On a 401: the server's clock, in unix seconds, so a client whose clock is off can sign
    /// again once.
    pub const SERVER_TIME: &str = "x-server-time";
    /// Set by the reverse proxy in front of the server, never by a client: the TCP peer of the TLS
    /// connection. The server reads the client's address from it alone (`server/README.md`).
    pub const CLIENT_IP: &str = "x-winer-client-ip";
}
