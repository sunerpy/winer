//! The two approved origins publish the same signed Windows installer. A failed transfer
//! may change the origin once, never the version, signature or installer.

use std::time::Duration;

use reqwest::{ClientBuilder, Url, redirect};
use tauri_plugin_updater::{Error, Result};
use winer_core::settings::UpdateSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Cloudflare,
    Github,
}

impl From<UpdateSource> for Source {
    fn from(setting: UpdateSource) -> Self {
        match setting {
            UpdateSource::Auto => Self::Cloudflare,
            UpdateSource::Github => Self::Github,
        }
    }
}

impl Source {
    pub(super) fn manifest(self) -> &'static str {
        match self {
            Self::Cloudflare => "https://download.firlab.app/winer/latest.json",
            Self::Github => "https://github.com/sunerpy/winer/releases/latest/download/latest.json",
        }
    }

    pub(super) fn installer(self, version: &str) -> Result<Url> {
        // The release pipeline publishes stable x64 NSIS installers only.
        if version.split('.').count() != 3
            || !version
                .split('.')
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(Error::InvalidUpdaterFormat);
        }
        let base = match self {
            Self::Cloudflare => "https://download.firlab.app/winer",
            Self::Github => "https://github.com/sunerpy/winer/releases/download",
        };
        Ok(Url::parse(&format!(
            "{base}/v{version}/winer_{version}_x64-setup.exe"
        ))?)
    }

    pub(super) fn check_timeout(self) -> Duration {
        match self {
            Self::Cloudflare => Duration::from_secs(10),
            Self::Github => Duration::from_secs(30),
        }
    }

    /// A valid no-update result is final. Signature and URL failures are final too.
    pub(super) async fn request<T, F, Fut>(self, mut send: F) -> Result<T>
    where
        F: FnMut(Self) -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        match send(self).await {
            Err(
                Error::Reqwest(_)
                | Error::Network(_)
                | Error::ReleaseNotFound
                | Error::Serialization(_)
                | Error::TargetsNotFound(_)
                | Error::TargetNotFound(_),
            ) if self == Self::Cloudflare => {
                tracing::warn!("Cloudflare update request failed, retrying through GitHub");
                send(Self::Github).await
            }
            response => response,
        }
    }
}

// R2 uses direct object URLs. Only GitHub needs redirects, to resolve releases/latest and
// then a temporary signed URL on its asset CDN. Do not log those URLs.
fn allowed_redirect(first: &Url, next: &Url) -> bool {
    first.host_str() == Some("github.com")
        && next.scheme() == "https"
        && next.port().is_none()
        && next.username().is_empty()
        && next.password().is_none()
        && match next.host_str() {
            Some("github.com") => next.path().starts_with("/sunerpy/winer/releases/download/"),
            Some(
                "release-assets.githubusercontent.com"
                | "objects.githubusercontent.com"
                | "github-releases.githubusercontent.com",
            ) => true,
            _ => false,
        }
}

pub(super) fn configure(client: ClientBuilder) -> ClientBuilder {
    // The plugin reuses this callback for the manifest and the installer, including a retry.
    client
        .https_only(true)
        .connect_timeout(Duration::from_secs(8))
        .read_timeout(Duration::from_secs(20))
        .redirect(redirect::Policy::custom(|attempt| {
            let history = attempt.previous();
            if history.len() <= 5
                && history
                    .first()
                    .is_some_and(|url| allowed_redirect(url, attempt.url()))
            {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Source::{Cloudflare, Github};
    use std::future::ready;

    #[tokio::test]
    async fn healthy_mirrors_including_no_update_never_contact_github() {
        for available in [None, Some("0.0.31")] {
            let mut calls = vec![];
            let answer = Source::from(UpdateSource::default())
                .request(|source| {
                    calls.push(source);
                    ready(Ok(available))
                })
                .await
                .unwrap();
            assert_eq!(calls, [Cloudflare]);
            assert_eq!(answer, available);
        }
    }

    #[tokio::test]
    async fn a_failed_manifest_or_transfer_retries_once_but_manual_github_never_uses_r2() {
        for first_error in [
            Error::ReleaseNotFound,
            Error::Network("timeout".into()),
            Error::Serialization(serde_json::from_str::<String>("{").unwrap_err()),
        ] {
            let mut replies = [Err(first_error), Ok(31)].into_iter();
            let mut calls = vec![];
            let answer = Cloudflare
                .request(|source| {
                    calls.push(source);
                    ready(replies.next().unwrap())
                })
                .await
                .unwrap();
            assert_eq!(calls, [Cloudflare, Github]);
            assert_eq!(answer, 31);
        }
        for start in [UpdateSource::Auto, UpdateSource::Github] {
            let mut calls = vec![];
            let result = Source::from(start)
                .request(|source| {
                    calls.push(source);
                    ready(Err::<(), _>(Error::Network("unavailable".into())))
                })
                .await;
            assert!(result.is_err());
            if start == UpdateSource::Auto {
                assert_eq!(calls, [Cloudflare, Github]);
            } else {
                assert_eq!(calls, [Github]);
            }
        }
    }

    #[tokio::test]
    async fn a_bad_signature_or_unsafe_asset_is_not_a_transport_failure() {
        for error in [
            Error::SignatureUtf8("bad".into()),
            Error::InvalidUpdaterFormat,
            Error::InsecureTransportProtocol,
        ] {
            let mut calls = vec![];
            let mut one = Some(error);
            let result = Cloudflare
                .request(|source| {
                    calls.push(source);
                    ready(Err::<(), _>(one.take().unwrap()))
                })
                .await;
            assert!(result.is_err());
            assert_eq!(calls, [Cloudflare]);
        }
    }

    #[test]
    fn a_transfer_retry_is_for_the_exact_same_version_on_github() {
        let asset = "v0.0.31/winer_0.0.31_x64-setup.exe";
        for (source, root) in [
            (Cloudflare, "https://download.firlab.app/winer"),
            (Github, "https://github.com/sunerpy/winer/releases/download"),
        ] {
            assert_eq!(
                source.installer("0.0.31").unwrap().as_str(),
                format!("{root}/{asset}")
            );
            for invalid in [
                "../0.0.31",
                "0.0",
                "0..31",
                "0.0.31-rc",
                "v0.0.31",
                "0.0.31?x",
            ] {
                assert!(source.installer(invalid).is_err());
            }
        }
    }

    #[test]
    fn only_github_may_redirect_to_its_https_release_storage() {
        let cloud = Url::parse(Cloudflare.manifest()).unwrap();
        let github = Url::parse(Github.manifest()).unwrap();
        let storage =
            Url::parse("https://release-assets.githubusercontent.com/asset?temporary=1").unwrap();
        assert!(allowed_redirect(&github, &storage));
        assert!(!allowed_redirect(&cloud, &storage));
        assert!(allowed_redirect(
            &github,
            &Github.installer("0.0.30").unwrap()
        ));
        for url in [
            "http://release-assets.githubusercontent.com/file",
            "https://github.com/other/repo",
            "https://release-assets.githubusercontent.com:444/asset",
            "https://user@github.com/sunerpy/winer/releases/download/asset",
            "https://github.com.invalid/asset",
        ] {
            assert!(!allowed_redirect(&github, &Url::parse(url).unwrap()));
        }
    }
}
