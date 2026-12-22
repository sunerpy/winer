//! The two approved origins publish the same signed Windows installer: download.firlab.app
//! (Cloudflare R2) and GitHub. A manifest from either may name either origin's installer of its
//! own version (GitHub's names R2 since the release that added the download source); winer
//! downloads it from the origin that answered the manifest, so the GitHub preference never
//! contacts R2. A failed transfer, or an R2 installer whose signature does not verify, moves the
//! download to GitHub once, never the version or the signature.

use std::time::Duration;

use reqwest::{ClientBuilder, Url, redirect};
use tauri_plugin_updater::{Error, Result};
use tracing::{info, warn};
use winer_core::settings::UpdateSource;

/// download.firlab.app's winer directory. `mirror_r2.ORIGIN`, release.yml's `R2_PUBLIC_BASE`
/// and install.ps1 use the same address (`test_mirror_r2.py` checks).
const R2_ORIGIN: &str = "https://download.firlab.app/winer";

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
            Self::Cloudflare => R2_ORIGIN,
            Self::Github => "https://github.com/sunerpy/winer/releases/download",
        };
        Ok(Url::parse(&format!(
            "{base}/v{version}/winer_{version}_x64-setup.exe"
        ))?)
    }

    /// The installer a manifest from this source names, to be downloaded from this source. The
    /// manifest may name either approved origin's installer of its own version; anything else
    /// is refused.
    pub(super) fn pin_installer(self, named: &Url, version: &str) -> Result<Url> {
        for source in [Self::Cloudflare, Self::Github] {
            if source.installer(version)? == *named {
                return self.installer(version);
            }
        }
        Err(Error::InvalidUpdaterFormat)
    }

    /// The source a pinned installer URL ([`Self::pin_installer`]) belongs to.
    pub(super) fn of_installer(url: &Url, version: &str) -> Result<Self> {
        [Self::Cloudflare, Self::Github]
            .into_iter()
            .find(|source| source.installer(version).is_ok_and(|own| own == *url))
            .ok_or(Error::InvalidUpdaterFormat)
    }

    pub(super) fn check_timeout(self) -> Duration {
        match self {
            Self::Cloudflare => Duration::from_secs(10),
            Self::Github => Duration::from_secs(30),
        }
    }

    /// The manifest stage. A valid no-update result is final. Signature and URL failures are
    /// final too.
    pub(super) async fn request<T, F, Fut>(self, mut send: F) -> Result<T>
    where
        F: FnMut(Self) -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        match send(self).await {
            Err(error) if self == Self::Cloudflare && transient(&error) => {
                warn!("the update check on download.firlab.app failed, asking GitHub");
                send(Self::Github).await
            }
            response => response,
        }
    }

    /// The installer stage: `send` downloads and verifies this version's installer from the URL
    /// it is given. From R2, a failed transfer or a signature that does not verify tries GitHub
    /// once, with the same version and the manifest's signature.
    pub(super) async fn download<T, F, Fut>(self, version: &str, mut send: F) -> Result<T>
    where
        F: FnMut(Self, Url) -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        let attempt = |source: Self| -> Result<Url> {
            let url = source.installer(version)?;
            // The host only: GitHub answers with a signed URL on its asset storage.
            info!(
                host = url.host_str().unwrap_or_default(),
                %version,
                "downloading the update installer"
            );
            Ok(url)
        };
        match send(self, attempt(self)?).await {
            Err(error)
                if self == Self::Cloudflare && (transient(&error) || invalid_signature(&error)) =>
            {
                let reason = if invalid_signature(&error) {
                    "its signature did not verify"
                } else {
                    "the transfer failed"
                };
                warn!(%version, reason, "the installer from download.firlab.app failed, falling back to GitHub");
                send(Self::Github, attempt(Self::Github)?).await
            }
            response => response,
        }
    }
}

/// A failure of the connection or the answer, as opposed to the update's signature or URL.
fn transient(error: &Error) -> bool {
    matches!(
        error,
        Error::Reqwest(_)
            | Error::Network(_)
            | Error::ReleaseNotFound
            | Error::Serialization(_)
            | Error::TargetsNotFound(_)
            | Error::TargetNotFound(_)
    )
}

/// The downloaded bytes do not match the manifest's signature under winer's own key.
pub(super) fn invalid_signature(error: &Error) -> bool {
    matches!(
        error,
        Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_)
    )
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

    const VERSION: &str = "0.0.31";

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn the_r2_manifest_and_installers_are_under_one_origin() {
        assert_eq!(Cloudflare.manifest(), format!("{R2_ORIGIN}/latest.json"));
        assert!(
            Cloudflare
                .installer(VERSION)
                .unwrap()
                .as_str()
                .starts_with(&format!("{R2_ORIGIN}/"))
        );
    }

    #[test]
    fn pin_installer_keeps_the_source_that_answered_the_manifest() {
        let r2 = Cloudflare.installer(VERSION).unwrap();
        let github = Github.installer(VERSION).unwrap();
        // GitHub's latest.json names R2 since the release that added the download source.
        for named in [&r2, &github] {
            assert_eq!(Github.pin_installer(named, VERSION).unwrap(), github);
            assert_eq!(Cloudflare.pin_installer(named, VERSION).unwrap(), r2);
        }
    }

    #[test]
    fn pin_installer_rejects_anything_else() {
        let exe = "winer_0.0.31_x64-setup.exe";
        for named in [
            format!("https://example.com/winer/v0.0.31/{exe}"),
            "https://download.firlab.app/winer/v0.0.32/winer_0.0.32_x64-setup.exe".into(),
            format!("https://download.firlab.app/winer/v0.0.31/{exe}?x"),
            format!("https://download.firlab.app/winer/v0.0.31/{exe}#x"),
            format!("http://download.firlab.app/winer/v0.0.31/{exe}"),
            format!("https://user@download.firlab.app/winer/v0.0.31/{exe}"),
            format!("https://download.firlab.app.evil/winer/v0.0.31/{exe}"),
            format!("https://github.com/other/winer/releases/download/v0.0.31/{exe}"),
        ] {
            for source in [Cloudflare, Github] {
                assert!(
                    matches!(
                        source.pin_installer(&url(&named), VERSION),
                        Err(Error::InvalidUpdaterFormat)
                    ),
                    "{named}"
                );
            }
        }
    }

    /// The manifest stage as `find` runs it: each source asked returns `named`, pinned.
    async fn checked(
        start: Source,
        mut replies: impl Iterator<Item = Result<Url>>,
    ) -> (Vec<Source>, Url) {
        let mut asked = vec![];
        let pinned = start
            .request(|source| {
                asked.push(source);
                ready(
                    replies
                        .next()
                        .unwrap()
                        .and_then(|named| source.pin_installer(&named, VERSION)),
                )
            })
            .await
            .unwrap();
        (asked, pinned)
    }

    /// The installer stage as `download` runs it, every attempt answered by `replies`.
    async fn downloaded(
        pinned: &Url,
        mut replies: impl Iterator<Item = Result<u8>>,
    ) -> (Vec<(Source, String)>, Result<u8>) {
        let mut attempts = vec![];
        let result = Source::of_installer(pinned, VERSION)
            .unwrap()
            .download(VERSION, |source, url| {
                attempts.push((source, url.host_str().unwrap_or_default().to_owned()));
                ready(replies.next().unwrap())
            })
            .await;
        (attempts, result)
    }

    #[tokio::test]
    async fn the_github_preference_never_contacts_r2_even_when_the_manifest_names_it() {
        let names_r2 = Cloudflare.installer(VERSION);
        let (asked, pinned) =
            checked(Source::from(UpdateSource::Github), [names_r2].into_iter()).await;
        assert_eq!(asked, [Github]);
        assert_eq!(pinned, Github.installer(VERSION).unwrap());
        for error in [
            Error::Network("unavailable".into()),
            Error::SignatureUtf8("bad".into()),
        ] {
            let (attempts, result) = downloaded(&pinned, [Err(error)].into_iter()).await;
            assert!(result.is_err());
            assert_eq!(attempts, [(Github, "github.com".to_owned())]);
        }
    }

    #[tokio::test]
    async fn auto_after_a_failed_r2_manifest_downloads_from_github() {
        let replies = [Err(Error::ReleaseNotFound), Cloudflare.installer(VERSION)];
        let (asked, pinned) = checked(Cloudflare, replies.into_iter()).await;
        assert_eq!(asked, [Cloudflare, Github]);
        let (attempts, result) = downloaded(&pinned, [Ok(1)].into_iter()).await;
        assert_eq!(result.unwrap(), 1);
        assert_eq!(attempts, [(Github, "github.com".to_owned())]);
    }

    #[tokio::test]
    async fn auto_downloads_from_r2_when_r2_answered() {
        let (asked, pinned) = checked(Cloudflare, [Github.installer(VERSION)].into_iter()).await;
        assert_eq!(asked, [Cloudflare]);
        let (attempts, result) = downloaded(&pinned, [Ok(1)].into_iter()).await;
        assert_eq!(result.unwrap(), 1);
        assert_eq!(attempts, [(Cloudflare, "download.firlab.app".to_owned())]);
    }

    #[tokio::test]
    async fn a_failed_or_unverified_r2_installer_is_downloaded_once_from_github() {
        let r2 = Cloudflare.installer(VERSION).unwrap();
        for first in [
            Error::SignatureUtf8("bad".into()),
            Error::Network("Download request failed with status: 404".into()),
        ] {
            let (attempts, result) = downloaded(&r2, [Err(first), Ok(2)].into_iter()).await;
            assert_eq!(result.unwrap(), 2);
            assert_eq!(
                attempts,
                [
                    (Cloudflare, "download.firlab.app".to_owned()),
                    (Github, "github.com".to_owned())
                ]
            );
        }
        // GitHub's answer is final: no third attempt.
        let replies = [
            Err(Error::SignatureUtf8("bad".into())),
            Err(Error::SignatureUtf8("bad".into())),
        ];
        let (attempts, result) = downloaded(&r2, replies.into_iter()).await;
        assert!(matches!(result, Err(Error::SignatureUtf8(_))));
        assert_eq!(attempts.len(), 2);
        // An unsafe installer is not a transfer failure.
        let (attempts, result) =
            downloaded(&r2, [Err(Error::InvalidUpdaterFormat)].into_iter()).await;
        assert!(result.is_err());
        assert_eq!(attempts.len(), 1);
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
