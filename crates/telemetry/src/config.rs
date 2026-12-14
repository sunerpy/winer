//! Whether a build sends, decided once from the two values the release workflow hands the build
//! (`WINER_TELEMETRY_KEY`, `WINER_TELEMETRY_ENDPOINT`): both present and valid, the build sends to
//! that server; neither, it never sends (local, debug, fork and pull-request builds); one alone, or
//! a value of the wrong form, the build fails. `app/src-tauri/build.rs` applies it, and the shell
//! reads the result again at run time. No error names a value, so a failed build never prints the
//! key.

use std::fmt;

/// A sending build's statistics server and its per-release key.
#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    key: [u8; 32],
    endpoint: String,
}

impl Config {
    /// The per-release key.
    pub fn key(&self) -> &[u8; 32] {
        &self.key
    }

    /// The key as 64 lowercase hex digits, the form the build hands on.
    pub fn key_hex(&self) -> String {
        encode_hex(&self.key)
    }

    /// The server's origin, `https://host[:port]`, without a trailing slash.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// The host (and port) alone, as the window names the server.
    pub fn host(&self) -> &str {
        self.endpoint.trim_start_matches("https://")
    }
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("key", &"..")
            .field("endpoint", &self.endpoint)
            .finish()
    }
}

/// Why the two values make no build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// `WINER_TELEMETRY_KEY` without `WINER_TELEMETRY_ENDPOINT`.
    KeyWithoutEndpoint,
    /// `WINER_TELEMETRY_ENDPOINT` without `WINER_TELEMETRY_KEY`.
    EndpointWithoutKey,
    /// The key is not 64 hex digits.
    Key,
    /// The endpoint is not `https://` and a host, with nothing after it.
    Endpoint,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::KeyWithoutEndpoint => {
                "WINER_TELEMETRY_KEY is set without WINER_TELEMETRY_ENDPOINT; set both or neither"
            }
            Self::EndpointWithoutKey => {
                "WINER_TELEMETRY_ENDPOINT is set without WINER_TELEMETRY_KEY; set both or neither"
            }
            Self::Key => "WINER_TELEMETRY_KEY is not 64 hexadecimal digits",
            Self::Endpoint => {
                "WINER_TELEMETRY_ENDPOINT is not https:// followed by a host (and an optional port)"
            }
        })
    }
}

impl std::error::Error for ConfigError {}

/// The build's configuration from the two values; an empty value counts as absent, as GitHub
/// Actions passes a secret that is not set.
pub fn from_env(key: Option<&str>, endpoint: Option<&str>) -> Result<Option<Config>, ConfigError> {
    let key = key.filter(|value| !value.is_empty());
    let endpoint = endpoint.filter(|value| !value.is_empty());
    match (key, endpoint) {
        (None, None) => Ok(None),
        (Some(_), None) => Err(ConfigError::KeyWithoutEndpoint),
        (None, Some(_)) => Err(ConfigError::EndpointWithoutKey),
        (Some(key), Some(endpoint)) => {
            let key = decode_hex32(key).ok_or(ConfigError::Key)?;
            let endpoint = parse_endpoint(endpoint).ok_or(ConfigError::Endpoint)?;
            Ok(Some(Config { key, endpoint }))
        }
    }
}

/// `https://host[:port]` and an optional trailing slash: a host of letters, digits, `-` and `.`
/// (neither first nor last), a port of digits. Nothing else: no user, path, query or space.
fn parse_endpoint(text: &str) -> Option<String> {
    let rest = text.strip_prefix("https://")?;
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    let (host, port) = match rest.rsplit_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (rest, None),
    };
    let host_ok = !host.is_empty()
        && host.len() <= 253
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        && !host.starts_with(['.', '-'])
        && !host.ends_with(['.', '-'])
        && !host.contains("..");
    let port_ok = port.is_none_or(|port| {
        (1..=5).contains(&port.len())
            && port.bytes().all(|b| b.is_ascii_digit())
            && port.parse::<u16>().is_ok_and(|port| port > 0)
    });
    (host_ok && port_ok).then(|| format!("https://{}", rest.to_ascii_lowercase()))
}

/// 64 hex digits, either case, as 32 bytes.
pub(crate) fn decode_hex32(text: &str) -> Option<[u8; 32]> {
    let text = text.as_bytes();
    if text.len() != 64 {
        return None;
    }
    let mut bytes = [0u8; 32];
    for (at, [high, low]) in text.as_chunks::<2>().0.iter().enumerate() {
        bytes[at] = (nibble(*high)? << 4) | nibble(*low)?;
    }
    Some(bytes)
}

fn nibble(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        b'A'..=b'F' => Some(digit - b'A' + 10),
        _ => None,
    }
}

/// Lowercase hex.
pub fn encode_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(DIGITS[usize::from(byte >> 4)] as char);
        text.push(DIGITS[usize::from(byte & 0x0f)] as char);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "ca55b40d6fa5da04803f85d1b9e5157025d874e20d3a214f5ef8f3a0bdd840d0";

    #[test]
    fn both_values_make_a_sending_build() {
        let config = from_env(Some(KEY), Some("https://stats.example.com"))
            .unwrap()
            .unwrap();
        assert_eq!(config.key_hex(), KEY);
        assert_eq!(config.endpoint(), "https://stats.example.com");
        assert_eq!(config.host(), "stats.example.com");
        // Upper-case hex, a trailing slash and a port are the same server.
        let config = from_env(
            Some(&KEY.to_ascii_uppercase()),
            Some("https://Stats.Example.com:8443/"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(config.key_hex(), KEY);
        assert_eq!(config.endpoint(), "https://stats.example.com:8443");
    }

    #[test]
    fn neither_value_makes_a_build_that_never_sends() {
        assert_eq!(from_env(None, None), Ok(None));
        assert_eq!(
            from_env(Some(""), Some("")),
            Ok(None),
            "secrets that are not set"
        );
    }

    #[test]
    fn one_value_alone_fails_the_build() {
        assert_eq!(
            from_env(Some(KEY), None),
            Err(ConfigError::KeyWithoutEndpoint)
        );
        assert_eq!(
            from_env(Some(KEY), Some("")),
            Err(ConfigError::KeyWithoutEndpoint)
        );
        assert_eq!(
            from_env(None, Some("https://stats.example.com")),
            Err(ConfigError::EndpointWithoutKey)
        );
    }

    #[test]
    fn a_value_of_the_wrong_form_fails_the_build() {
        let endpoint = Some("https://stats.example.com");
        for key in [&KEY[..63], &format!("{KEY}0"), &KEY.replace('c', "g"), " "] {
            assert_eq!(
                from_env(Some(key), endpoint),
                Err(ConfigError::Key),
                "{key:?}"
            );
        }
        for endpoint in [
            "http://stats.example.com",
            "https://",
            "https:///v1/beat",
            "stats.example.com",
            "https://stats.example.com/v1/beat",
            "https://stats.example.com?x=1",
            "https://user@stats.example.com",
            "https://stats example.com",
            "https://stats.example.com:0",
            "https://stats.example.com:65536",
            "https://stats.example.com:",
            "https://.example.com",
            "https://stats..example.com",
            " https://stats.example.com",
        ] {
            assert_eq!(
                from_env(Some(KEY), Some(endpoint)),
                Err(ConfigError::Endpoint),
                "{endpoint:?}"
            );
        }
    }

    #[test]
    fn no_error_or_debug_output_names_the_key() {
        let config = from_env(Some(KEY), Some("https://stats.example.com"))
            .unwrap()
            .unwrap();
        assert!(!format!("{config:?}").contains(KEY));
        for error in [
            ConfigError::KeyWithoutEndpoint,
            ConfigError::EndpointWithoutKey,
            ConfigError::Key,
            ConfigError::Endpoint,
        ] {
            assert!(!error.to_string().contains(KEY));
        }
    }

    #[test]
    fn hex_round_trips() {
        let bytes = decode_hex32(KEY).unwrap();
        assert_eq!(encode_hex(&bytes), KEY);
        assert_eq!(decode_hex32("zz"), None);
    }
}
