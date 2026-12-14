//! winer's domain, independent of any window: the connection to the League client, the live
//! views built from it, the automation acting on it, and the bridge to the in-client plugin.

pub mod ability;
pub mod analysis;
pub mod augments;
pub mod automation;
pub mod backup;
pub mod bench;
pub mod bindings;
pub mod bridge;
pub mod builds;
pub mod cache;
pub mod callout;
pub mod catalog;
pub mod comeback;
pub mod diagnose;
pub mod export;
pub mod friends;
pub mod history;
pub mod history_store;
pub mod live;
pub mod loadout;
pub mod model;
pub mod net;
pub mod notes;
pub mod onboarding;
pub mod plugin;
pub mod profile;
pub mod rating;
pub mod recommend;
pub mod rewards;
pub mod role;
pub mod service;
pub mod settings;
pub mod sgp;
pub mod sqlite;
pub mod view;
pub mod wegame;

pub use service::{Asset, CoreError, Service};
pub use settings::Settings;

#[cfg(test)]
pub(crate) mod test_support {
    use std::{fs, path::Path};

    use serde::de::DeserializeOwned;
    use serde_json::Value;

    /// A file under the repository's `fixtures/`. Captured LCU fixtures wrap the response in
    /// `{ header, body }`; the body is what the client sent.
    pub(crate) fn fixture<T: DeserializeOwned>(relative: &str) -> T {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(relative);
        let bytes = fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let mut value: Value =
            serde_json::from_slice(&bytes).unwrap_or_else(|error| panic!("{relative}: {error}"));
        if let Some(body) = value
            .as_object_mut()
            .filter(|object| object.contains_key("header"))
            .and_then(|object| object.remove("body"))
        {
            value = body;
        }
        serde_json::from_value(value).unwrap_or_else(|error| panic!("{relative}: {error}"))
    }
}
