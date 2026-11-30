//! The `lcu` protocol: champion, item and profile icons straight from the connected client.
//!
//! The window cannot fetch them itself: the LCU wants a token and presents a certificate only
//! winer trusts. On Windows the window addresses `http://lcu.localhost/<path>`, elsewhere
//! `lcu://localhost/<path>`; either way `<path>` is the asset path the catalog carries.
//!
//! A share card draws these images on a canvas, and the window may export a canvas only when
//! every image on it was loaded with CORS (`crossOrigin`). So an asset names the page that asked
//! for it as allowed to read it, when that page is winer's own, and no other page.

use std::sync::Arc;

use tauri::{
    Manager, Runtime, UriSchemeContext, UriSchemeResponder,
    http::{HeaderValue, Request, Response, StatusCode, Uri, header},
};
use winer_core::{Asset, CoreError, Service};

/// The origins of winer's own pages as Tauri serves them: `http://tauri.localhost` on Windows,
/// `tauri://localhost` on macOS and Linux. Both are accepted everywhere: only pages in winer's own
/// webview reach this protocol, and on each platform the other origin is no page's.
const APP_ORIGINS: [&str; 2] = ["http://tauri.localhost", "tauri://localhost"];
/// The dev server a window built without `custom-protocol` loads (`devUrl` in tauri.conf.json).
const DEV_ORIGIN: &str = "http://localhost:7419";

pub(crate) fn protocol<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let Some(service) = context
        .app_handle()
        .try_state::<Service>()
        .map(|service| service.inner().clone())
    else {
        return responder.respond(status(StatusCode::SERVICE_UNAVAILABLE));
    };
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|origin| origin.to_str().ok());
    // `dev` is tauri-build's: the window loads the dev server (no custom-protocol), whatever the
    // profile, so `tauri dev --release` still reads its images and a debug bundle does not.
    let allowed = allowed_origin(origin, cfg!(dev));
    let path = asset_path(request.uri()).to_owned();
    tauri::async_runtime::spawn(async move {
        responder.respond(answer(service.asset(&path).await, allowed));
    });
}

/// The asset path a request names, and nothing else of it: the query the share renderer adds
/// (`?share=1`, so the webview does not reuse an image a page loaded without CORS) never reaches
/// the service, whose path check is the only gate to the LCU.
fn asset_path(uri: &Uri) -> &str {
    uri.path()
}

/// The origin a served asset lets read it: the request's, when that is one of winer's own pages,
/// or the dev server's while the window loads it (`dev`). Any other page is named nothing, and
/// neither is a request without an origin: an `<img>` loaded without CORS, which needs no header.
fn allowed_origin(origin: Option<&str>, dev: bool) -> Option<&'static str> {
    let origin = origin?;
    APP_ORIGINS
        .into_iter()
        .chain(dev.then_some(DEV_ORIGIN))
        .find(|own| *own == origin)
}

/// The answer to a request for an asset; only a served one names an origin. Every answer varies
/// by origin: an icon the page showed without CORS is cached without the header, and must not be
/// what a canvas's request for the same path is given, nor the other way round.
fn answer(
    asset: Result<Arc<Asset>, CoreError>,
    allowed: Option<&'static str>,
) -> Response<Vec<u8>> {
    let asset = match asset {
        Ok(asset) => asset,
        Err(error) => {
            return status(match error {
                CoreError::Invalid(_) => StatusCode::BAD_REQUEST,
                CoreError::NotConnected => StatusCode::SERVICE_UNAVAILABLE,
                CoreError::Lcu(error) if error.is_not_found() => StatusCode::NOT_FOUND,
                _ => StatusCode::BAD_GATEWAY,
            });
        }
    };
    let mut response = Response::builder()
        .header(header::CONTENT_TYPE, asset.content_type.as_str())
        .header(header::CACHE_CONTROL, "max-age=86400, immutable")
        .header(header::VARY, "Origin");
    if let Some(origin) = allowed {
        response = response.header(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    }
    response
        .body(asset.bytes.clone())
        .unwrap_or_else(|_| status(StatusCode::INTERNAL_SERVER_ERROR))
}

/// An empty answer, varying by origin as every answer does.
fn status(code: StatusCode) -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = code;
    response
        .headers_mut()
        .insert(header::VARY, HeaderValue::from_static("Origin"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICON: &str = "/lol-game-data/assets/v1/champion-icons/103.png";

    fn icon() -> Arc<Asset> {
        Arc::new(Asset {
            content_type: "image/png".into(),
            bytes: vec![0x89, b'P', b'N', b'G'],
        })
    }

    /// The origin an answer lets read it.
    fn allows(response: &Response<Vec<u8>>) -> Option<&str> {
        let origin = response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)?;
        Some(origin.to_str().unwrap())
    }

    #[test]
    fn only_winer_s_own_pages_may_read_an_asset_back() {
        for own in ["http://tauri.localhost", "tauri://localhost"] {
            assert_eq!(allowed_origin(Some(own), false), Some(own), "{own}");
            assert_eq!(allowed_origin(Some(own), true), Some(own), "{own}");
        }
        // The dev server only while the window loads it.
        let dev = "http://localhost:7419";
        assert_eq!(allowed_origin(Some(dev), true), Some(dev));
        assert_eq!(allowed_origin(Some(dev), false), None);
        for foreign in [
            "https://example.com",
            "http://tauri.localhost.example.com",
            "https://tauri.localhost",
            "http://tauri.localhost:8080",
            "http://localhost:7420",
            "http://lcu.localhost",
            "null",
            "",
        ] {
            assert_eq!(allowed_origin(Some(foreign), true), None, "{foreign}");
        }
        assert_eq!(allowed_origin(None, true), None, "no origin");
    }

    #[test]
    fn a_served_asset_names_the_allowed_origin_and_every_answer_varies_by_it() {
        let shared = answer(Ok(icon()), Some("http://tauri.localhost"));
        assert_eq!(shared.status(), StatusCode::OK);
        assert_eq!(allows(&shared), Some("http://tauri.localhost"));
        assert_eq!(shared.headers()[header::VARY], "Origin");
        assert_eq!(shared.headers()[header::CONTENT_TYPE], "image/png");
        assert_eq!(shared.body(), &icon().bytes);

        let plain = answer(Ok(icon()), None);
        assert_eq!(plain.status(), StatusCode::OK);
        assert_eq!(allows(&plain), None);
        assert_eq!(plain.headers()[header::VARY], "Origin");

        for (error, code) in [
            (CoreError::Invalid(ICON.into()), StatusCode::BAD_REQUEST),
            (CoreError::NotConnected, StatusCode::SERVICE_UNAVAILABLE),
            (CoreError::Remote(ICON.into()), StatusCode::BAD_GATEWAY),
        ] {
            let failed = answer(Err(error), Some("http://tauri.localhost"));
            assert_eq!(failed.status(), code);
            assert_eq!(allows(&failed), None, "only a served asset names one");
            assert_eq!(failed.headers()[header::VARY], "Origin");
        }
        let unavailable = status(StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(unavailable.headers()[header::VARY], "Origin");
    }

    #[test]
    fn the_service_is_asked_for_the_path_alone() {
        // wry hands a Windows request over as `lcu://localhost/…` too; either way the query the
        // share renderer adds stays behind.
        for url in [
            format!("lcu://localhost{ICON}?share=1"),
            format!("http://lcu.localhost{ICON}?share=1"),
        ] {
            let uri: Uri = url.parse().unwrap();
            assert_eq!(asset_path(&uri), ICON, "{url}");
        }
    }
}
