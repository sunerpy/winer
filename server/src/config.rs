//! `config.toml` and the secrets it names. The secrets are files systemd hands the service
//! (`LoadCredential=`, under `$CREDENTIALS_DIRECTORY`); a relative path is read there, or beside
//! the config file when the server runs outside systemd. No error message quotes a secret.

use std::{
    collections::HashSet,
    fmt, fs, io,
    net::SocketAddr,
    path::{Path, PathBuf},
};

use serde::Deserialize;

/// `config.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Where winer's reports arrive, from Caddy alone: a loopback address.
    #[serde(default = "report_listen")]
    pub report_listen: SocketAddr,
    /// The dashboard, from Caddy or an SSH tunnel: a loopback address.
    #[serde(default = "admin_listen")]
    pub admin_listen: SocketAddr,
    /// The database and its backups (systemd's `StateDirectory`).
    pub state_dir: PathBuf,
    /// ip2region's `ip2region_v4.xdb` (`deploy/fetch-ip2region.sh`). Without it every region is
    /// `''`.
    #[serde(default)]
    pub ip2region: Option<PathBuf>,
    /// Versions whose reports are answered 204 and not stored: a release whose key is abused.
    #[serde(default)]
    pub quarantine: Vec<String>,
    /// The masters the per-release keys derive from: the first one without a label, and after a
    /// rotation the new one with `label = "k2"` beside the old until no one runs its versions,
    /// each for its own versions alone (`until` on the old, `from` on the new).
    pub keys: Vec<KeyFile>,
    /// The admin's argon2id password hash (`winer-stats hash-password`).
    #[serde(default = "password_file")]
    pub admin_password_file: PathBuf,
    /// The admin's TOTP secret in base32 (`winer-stats totp-secret`).
    #[serde(default = "totp_file")]
    pub admin_totp_file: PathBuf,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyFile {
    #[serde(default)]
    pub label: String,
    pub file: PathBuf,
    /// The first version this master signs, if not every one before `until`.
    #[serde(default)]
    pub from: Option<String>,
    /// The last version this master signs: after a rotation, the last one released with it, so a
    /// leaked master cannot pose as a later release.
    #[serde(default)]
    pub until: Option<String>,
}

fn report_listen() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 8080))
}

fn admin_listen() -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], 8081))
}

fn password_file() -> PathBuf {
    "admin.argon2".into()
}

fn totp_file() -> PathBuf {
    "admin.totp".into()
}

/// A master: 32 bytes, its label and the versions it signs (`None`: no bound). `Debug` never shows
/// the bytes.
pub struct Master {
    pub label: String,
    pub bytes: [u8; 32],
    pub from: Option<VersionOrder>,
    pub until: Option<VersionOrder>,
}

/// A version as four numbers, a missing one 0, so `0.0.9` < `0.0.30` < `0.1`.
pub type VersionOrder = [u32; 4];

/// `version`'s order, if it is dotted numbers.
pub fn version_order(version: &str) -> Option<VersionOrder> {
    if !winer_telemetry::valid_dotted(version) {
        return None;
    }
    let mut order = [0; 4];
    for (slot, part) in order.iter_mut().zip(version.split('.')) {
        *slot = part.parse().ok()?;
    }
    Some(order)
}

impl Master {
    /// Whether this master signs `version`'s reports.
    pub fn signs(&self, version: &str) -> bool {
        version_order(version).is_some_and(|order| {
            self.from.is_none_or(|from| order >= from)
                && self.until.is_none_or(|until| order <= until)
        })
    }
}

impl fmt::Debug for Master {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Master({:?})", self.label)
    }
}

/// The admin's secrets.
pub struct AdminSecrets {
    /// An argon2id PHC string.
    pub password_hash: String,
    pub totp: Vec<u8>,
}

impl fmt::Debug for AdminSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AdminSecrets(..)")
    }
}

#[derive(Debug)]
pub enum ConfigError {
    Read(PathBuf, io::Error),
    Parse(String),
    /// A listener on an address other than loopback.
    NotLoopback(&'static str),
    NoKeys,
    /// A key file that is not 64 hex digits; the file is named, never its content.
    Key(PathBuf),
    DuplicateLabel(String),
    /// A `[[keys]]`'s `from` or `until` that is not a version, by its label.
    KeyVersions(String),
    Password(PathBuf),
    Totp(PathBuf),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(path, error) => write!(f, "{}: {error}", path.display()),
            Self::Parse(error) => write!(f, "config.toml: {error}"),
            Self::NotLoopback(name) => write!(
                f,
                "{name} must be a loopback address: the server is reached through Caddy alone"
            ),
            Self::NoKeys => f.write_str("config.toml names no [[keys]]"),
            Self::Key(path) => write!(f, "{}: not 64 hexadecimal digits", path.display()),
            Self::DuplicateLabel(label) => write!(f, "two [[keys]] are labelled {label:?}"),
            Self::KeyVersions(label) => write!(
                f,
                "the [[keys]] labelled {label:?}: from and until are versions such as 0.0.30"
            ),
            Self::Password(path) => write!(f, "{}: not an argon2id PHC string", path.display()),
            Self::Totp(path) => write!(
                f,
                "{}: not a base32 secret of 16 bytes or more",
                path.display()
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text =
            fs::read_to_string(path).map_err(|error| ConfigError::Read(path.into(), error))?;
        let config: Self =
            toml::from_str(&text).map_err(|error| ConfigError::Parse(error.to_string()))?;
        if !config.report_listen.ip().is_loopback() {
            return Err(ConfigError::NotLoopback("report_listen"));
        }
        if !config.admin_listen.ip().is_loopback() {
            return Err(ConfigError::NotLoopback("admin_listen"));
        }
        if config.keys.is_empty() {
            return Err(ConfigError::NoKeys);
        }
        let mut labels = HashSet::new();
        for key in &config.keys {
            if !labels.insert(key.label.as_str()) {
                return Err(ConfigError::DuplicateLabel(key.label.clone()));
            }
        }
        Ok(config)
    }

    pub fn quarantined(&self) -> HashSet<String> {
        self.quarantine.iter().cloned().collect()
    }
}

/// Where a secret named `path` is: as given when absolute, else under `$CREDENTIALS_DIRECTORY`,
/// else beside the config file.
pub fn secret_path(path: &Path, config_dir: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_owned();
    }
    match std::env::var_os("CREDENTIALS_DIRECTORY") {
        Some(dir) => Path::new(&dir).join(path),
        None => config_dir.join(path),
    }
}

fn read_secret(path: &Path) -> Result<String, ConfigError> {
    fs::read_to_string(path)
        .map(|text| text.trim().to_owned())
        .map_err(|error| ConfigError::Read(path.into(), error))
}

/// The masters, each from its file.
pub fn load_masters(config: &Config, config_dir: &Path) -> Result<Vec<Master>, ConfigError> {
    config
        .keys
        .iter()
        .map(|key| {
            let bound = |version: &Option<String>| match version {
                None => Ok(None),
                Some(version) => version_order(version)
                    .map(Some)
                    .ok_or_else(|| ConfigError::KeyVersions(key.label.clone())),
            };
            let (from, until) = (bound(&key.from)?, bound(&key.until)?);
            let path = secret_path(&key.file, config_dir);
            let text = read_secret(&path)?;
            let bytes = winer_telemetry::Key::from_hex(&text).ok_or(ConfigError::Key(path))?;
            Ok(Master {
                label: key.label.clone(),
                bytes: *bytes.as_bytes(),
                from,
                until,
            })
        })
        .collect()
}

/// The admin's password hash and TOTP secret.
pub fn load_admin(config: &Config, config_dir: &Path) -> Result<AdminSecrets, ConfigError> {
    let password_path = secret_path(&config.admin_password_file, config_dir);
    let password_hash = read_secret(&password_path)?;
    if !password_hash.starts_with("$argon2id$")
        || argon2::PasswordHash::new(&password_hash).is_err()
    {
        return Err(ConfigError::Password(password_path));
    }
    let totp_path = secret_path(&config.admin_totp_file, config_dir);
    let totp = crate::totp::base32_decode(&read_secret(&totp_path)?)
        .filter(|secret| secret.len() >= 16)
        .ok_or(ConfigError::Totp(totp_path))?;
    Ok(AdminSecrets {
        password_hash,
        totp,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn a_config_needs_loopback_listeners_and_a_key() {
        let dir = tempfile::tempdir().unwrap();
        let ok = write(
            dir.path(),
            "ok.toml",
            "state_dir = \"/var/lib/winer-stats\"\nquarantine = [\"0.0.30\"]\n[[keys]]\nfile = \"master.key\"\n",
        );
        let config = Config::load(&ok).unwrap();
        assert_eq!(config.report_listen, report_listen());
        assert!(config.quarantined().contains("0.0.30"));
        let public = write(
            dir.path(),
            "public.toml",
            "report_listen = \"0.0.0.0:8080\"\nstate_dir = \"/x\"\n[[keys]]\nfile = \"m\"\n",
        );
        assert!(matches!(
            Config::load(&public),
            Err(ConfigError::NotLoopback("report_listen"))
        ));
        let none = write(dir.path(), "none.toml", "state_dir = \"/x\"\nkeys = []\n");
        assert!(matches!(Config::load(&none), Err(ConfigError::NoKeys)));
        let unknown = write(
            dir.path(),
            "unknown.toml",
            "state_dir = \"/x\"\nlog = true\n[[keys]]\nfile = \"m\"\n",
        );
        assert!(matches!(Config::load(&unknown), Err(ConfigError::Parse(_))));
    }

    #[test]
    fn a_master_signs_the_versions_its_bounds_name_compared_by_number() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "master.key", &"ab".repeat(32));
        let load = |bounds: &str| {
            let config = Config::load(&write(
                dir.path(),
                "c.toml",
                &format!("state_dir = \"/x\"\n[[keys]]\nfile = \"master.key\"\n{bounds}"),
            ))
            .unwrap();
            load_masters(&config, dir.path()).map(|mut masters| masters.remove(0))
        };
        let any = load("").unwrap();
        assert!(any.signs("0.0.1") && any.signs("9.9.9"));
        let old = load("until = \"0.0.30\"\n").unwrap();
        assert!(old.signs("0.0.30") && old.signs("0.0.9") && old.signs("0.0.30.0"));
        assert!(!old.signs("0.0.31") && !old.signs("0.1") && !old.signs("0.0.30.1"));
        let new = load("from = \"0.0.31\"\n").unwrap();
        assert!(new.signs("0.0.31") && new.signs("1.0") && !new.signs("0.0.30"));
        assert!(!new.signs("0.0.31-qa"), "not a version");
        assert!(matches!(
            load("until = \"latest\"\n"),
            Err(ConfigError::KeyVersions(_))
        ));
    }

    #[test]
    fn a_bad_key_file_is_named_and_its_content_never_shown() {
        let dir = tempfile::tempdir().unwrap();
        let secret = "not-a-key-but-secret-all-the-same";
        write(dir.path(), "master.key", secret);
        let config = Config::load(&write(
            dir.path(),
            "c.toml",
            "state_dir = \"/x\"\n[[keys]]\nfile = \"master.key\"\n",
        ))
        .unwrap();
        let error = load_masters(&config, dir.path()).unwrap_err();
        assert!(matches!(error, ConfigError::Key(_)));
        assert!(!error.to_string().contains(secret));
        write(dir.path(), "master.key", &format!("{}\n", "ab".repeat(32)));
        let masters = load_masters(&config, dir.path()).unwrap();
        assert_eq!(masters[0].bytes, [0xab; 32]);
        assert_eq!(
            format!("{masters:?}"),
            r#"[Master("")]"#,
            "the bytes never show"
        );
    }
}
