//! `POST /v1/beat`, winer's reports, and `GET /healthz`. The listener is on 127.0.0.1 alone, so its
//! peer is always Caddy; Caddy puts the TLS connection's own peer in `X-Winer-Client-IP` and drops
//! every forwarding header a client could send (`deploy/Caddyfile`). The address is used for the
//! limits and the province, held in memory within the limits' window, and never written: no log
//! line, error body or table holds it.
//!
//! The checks, the cheap ones first, each refusal counted by its reason alone:
//! the peer, the address, the size (413), the IP's pace (429), the clock (401 with
//! `X-Server-Time`), the signature (401 with `X-Server-Time`), the nonce (409), the report's form
//! (400), the version's quarantine (204, not stored), the install id's pace (204, not stored), the
//! IP's new install ids (past the limit, stored as suspect); then the write (204).

use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
};

use axum::{
    Router,
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, State, rejection::BytesRejection},
    http::{HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use winer_telemetry::{METHOD, PATH, Payload, check_time, derive_key_labelled, header, verify};

use crate::{App, db, rejects::Reason};

pub fn router(app: Arc<App>) -> Router {
    Router::new()
        .route(PATH, post(beat))
        .route("/healthz", get(healthz))
        .layer(DefaultBodyLimit::max(winer_telemetry::MAX_BODY))
        .with_state(app)
}

fn status(code: StatusCode) -> Response {
    code.into_response()
}

/// A 401 that tells the client the server's time, so a PC whose clock is off can sign again.
fn unauthorized(now: i64) -> Response {
    let mut response = status(StatusCode::UNAUTHORIZED);
    if let Ok(value) = HeaderValue::from_str(&now.to_string()) {
        response.headers_mut().insert(header::SERVER_TIME, value);
    }
    response
}

/// The client's address, from Caddy's header alone: exactly one, and an IP; an IPv4 address Caddy
/// wrote in its IPv6 form (`::ffff:203.0.113.7`) is the IPv4 one.
fn client_ip(headers: &HeaderMap) -> Option<IpAddr> {
    let mut values = headers.get_all(header::CLIENT_IP).iter();
    let value = values.next()?;
    if values.next().is_some() {
        return None;
    }
    value
        .to_str()
        .ok()?
        .trim()
        .parse::<IpAddr>()
        .ok()
        .map(|ip| ip.to_canonical())
}

fn text<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name)?.to_str().ok()
}

async fn beat(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Response {
    let now = app.clock.now();
    if peer.ip() != IpAddr::V4(Ipv4Addr::LOCALHOST) {
        app.rejects.add(Reason::NotProxied, now);
        return status(StatusCode::FORBIDDEN);
    }
    let Some(ip) = client_ip(&headers) else {
        app.rejects.add(Reason::ClientIp, now);
        return status(StatusCode::BAD_REQUEST);
    };
    let body = match body {
        Ok(body) => body,
        Err(rejection) => {
            app.rejects.add(Reason::TooLarge, now);
            return if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
                status(StatusCode::PAYLOAD_TOO_LARGE)
            } else {
                status(StatusCode::BAD_REQUEST)
            };
        }
    };
    if !app.limits.allow_request(ip, now) {
        app.rejects.add(Reason::RateIp, now);
        return status(StatusCode::TOO_MANY_REQUESTS);
    }
    let (Some(version), Some(timestamp), Some(nonce), Some(signature)) = (
        text(&headers, header::VERSION),
        text(&headers, header::TIME).and_then(winer_telemetry::parse_timestamp),
        text(&headers, header::NONCE),
        text(&headers, header::SIGNATURE),
    ) else {
        app.rejects.add(Reason::Signature, now);
        return unauthorized(now);
    };
    if check_time(timestamp, now).is_err() {
        app.rejects.add(Reason::Clock, now);
        return unauthorized(now);
    }
    if !winer_telemetry::valid_dotted(version) || !winer_telemetry::valid_nonce(nonce) {
        app.rejects.add(Reason::Signature, now);
        return unauthorized(now);
    }
    // Each master for the versions it signs alone: after a rotation a leaked old master cannot
    // pose as a later release.
    let signed = app
        .masters
        .iter()
        .filter(|m| m.signs(version))
        .any(|master| {
            let key = derive_key_labelled(&master.bytes, Some(&master.label), version);
            verify(&key, METHOD, PATH, timestamp, nonce, &body, signature).is_ok()
        });
    if !signed {
        app.rejects.add(Reason::Signature, now);
        return unauthorized(now);
    }
    if !app.limits.first_use(nonce, now) {
        app.rejects.add(Reason::Replay, now);
        return status(StatusCode::CONFLICT);
    }
    let Ok(payload) = Payload::parse(&body, version) else {
        app.rejects.add(Reason::Schema, now);
        return status(StatusCode::BAD_REQUEST);
    };
    if app.quarantine.contains(&payload.version) {
        app.rejects.add(Reason::Quarantined, now);
        return status(StatusCode::NO_CONTENT);
    }
    if !app.limits.allow_event(&payload.id, payload.event, now) {
        app.rejects.add(Reason::DeviceRate, now);
        return status(StatusCode::NO_CONTENT);
    }
    let region = app
        .regions
        .as_ref()
        .map(|regions| regions.region_of(ip))
        .unwrap_or_default();
    let limits = app.clone();
    let written = app
        .db
        .call(move |conn| {
            let new = !db::exists(conn, &payload.id)?;
            // The IP counts a new install id here, and is let go of with the closure.
            let suspect = new && !limits.limits.allow_new_device(ip, now);
            db::record(
                conn,
                &db::Record {
                    id: payload.id,
                    at: now,
                    event: payload.event,
                    version: payload.version,
                    os: payload.os,
                    lang: payload.lang,
                    os_lang: payload.os_lang,
                    client: payload.client,
                    region,
                    suspect,
                },
            )?;
            Ok(suspect)
        })
        .await;
    match written {
        Ok(suspect) => {
            if suspect {
                app.rejects.add(Reason::NewDeviceLimit, now);
            }
            status(StatusCode::NO_CONTENT)
        }
        Err(error) => {
            tracing::error!(%error, "a report was not written");
            status(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

/// For the machine's own monitoring, on 127.0.0.1; Caddy does not pass it on.
async fn healthz(State(app): State<Arc<App>>) -> Response {
    match app
        .db
        .call(|conn| conn.query_row("SELECT 1", [], |_| Ok(())))
        .await
    {
        Ok(()) => (StatusCode::OK, "ok\n").into_response(),
        Err(_) => status(StatusCode::SERVICE_UNAVAILABLE),
    }
}
