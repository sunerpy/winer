//! 使用统计: a report of seven fields (`winer_telemetry::Payload`) to the author's statistics
//! server, signed with this release's key. On by default with no switch (the owner's decision,
//! 2026-12-14); the window says nothing of it (the owner's decision, 2026-12-19: no notice, no
//! row in 设置 › 关于, no word in the user's documentation).
//!
//! - **What.** The install id (a random UUID v4 made on the first run and kept in `telemetry.json`
//!   beside the settings, never derived from the hardware, the system or an account), the event,
//!   winer's version, Windows' major.minor.build, winer's and Windows' languages from a short list,
//!   and whether the client is connected. Nothing else.
//! - **When.** `start` [`FIRST`] after start, `beat` every [`EVERY`] ± [`JITTER`], `stop` at exit
//!   within [`STOP_WAIT`]. A report that fails is dropped: never retried later, never queued.
//! - **How.** `winer_core::net::client()`, direct and without the system's proxy, as the history
//!   is read. A 401 whose `X-Server-Time` shows this PC's clock is off signs once more with the
//!   server's time, and later reports keep the correction.
//! - **Which builds.** Only a release whose workflow had both secrets (`build.rs`); every other
//!   build has no server, sends nothing and makes no install id.

use std::{
    fs,
    path::Path,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};
use tracing::{debug, warn};
use winer_core::{
    Service,
    settings::{Language, write_atomic},
    view::{Connection, TelemetryEvent, TelemetryOutcome, TelemetrySend, TelemetryStatus},
};
use winer_telemetry::{
    Event, Key, METHOD, PATH, Payload, check_time, config::Config, header, lang_of, sign, valid_id,
};

use crate::VERSION;

/// The install id's file, beside the settings.
pub(crate) const FILE: &str = "telemetry.json";
/// `start` waits this long after start, clear of the update check (20 s).
pub(crate) const FIRST: Duration = Duration::from_secs(30);
/// Between two `beat`s, give or take [`JITTER`] so reports do not bunch on the hour.
pub(crate) const EVERY: Duration = Duration::from_secs(10 * 60);
pub(crate) const JITTER: Duration = Duration::from_secs(60);
/// The longest `stop` holds up winer's exit.
pub(crate) const STOP_WAIT: Duration = Duration::from_secs(2);
/// A `start` or `beat` that takes longer is given up.
const TIMEOUT: Duration = Duration::from_secs(10);

/// This build's statistics server and key, as `build.rs` handed them on; `None` for a build that
/// never sends.
pub(crate) fn build_config() -> Option<Config> {
    winer_telemetry::config::from_env(
        option_env!("WINER_TELEMETRY_KEY"),
        option_env!("WINER_TELEMETRY_ENDPOINT"),
    )
    .ok()
    .flatten()
}

/// `telemetry.json`.
#[derive(Serialize, Deserialize)]
struct IdFile {
    id: String,
}

/// A random UUID v4, lowercase; `None` if the system has no randomness to give.
pub(crate) fn new_id() -> Option<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).ok()?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = winer_telemetry::config::encode_hex(&bytes);
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

/// The install id kept in `path`. Missing, unreadable or not an id, a new one is made and written
/// (atomically); a write that fails keeps the new id for this run only.
pub(crate) fn install_id(path: &Path) -> Option<String> {
    if let Ok(bytes) = fs::read(path)
        && let Ok(file) = serde_json::from_slice::<IdFile>(&bytes)
        && valid_id(&file.id)
    {
        return Some(file.id);
    }
    let id = new_id()?;
    let bytes = serde_json::to_vec(&IdFile { id: id.clone() }).expect("the id file serializes");
    if let Err(error) = write_atomic(path, &bytes) {
        warn!(%error, "usage statistics: the install id is not written; kept for this run");
    }
    Some(id)
}

/// What a report says of the moment it is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Facts {
    /// winer's language, as the list names it.
    pub lang: &'static str,
    pub client: bool,
}

impl Facts {
    pub(crate) fn of(service: &Service) -> Self {
        Self {
            lang: match service.settings().general.language {
                Language::ZhCn => "zh-CN",
                Language::En => "en",
            },
            client: matches!(service.snapshot().connection, Connection::Connected { .. }),
        }
    }
}

/// Windows' major.minor.build (`10.0.26100`); `0.0.0` off Windows.
fn os_version() -> &'static str {
    static OS: OnceLock<String> = OnceLock::new();
    OS.get_or_init(|| imp::os_version().unwrap_or_else(|| "0.0.0".to_owned()))
}

/// Windows' display language as the list names it, or `other`.
fn os_lang() -> &'static str {
    static LANG: OnceLock<&'static str> = OnceLock::new();
    LANG.get_or_init(|| imp::ui_language().map_or("other", |tag| lang_of(&tag)))
}

/// The server and the key a sending build reports with.
struct Sender {
    key: Key,
    /// The server's origin: `https://host` (`http://127.0.0.1:port` in the tests).
    endpoint: String,
    id: String,
}

#[derive(Default)]
struct State {
    last: Option<TelemetrySend>,
    /// Seconds to add to this PC's clock, learnt from a server that said it is off.
    skew: i64,
}

/// The shell's usage statistics.
pub(crate) struct Telemetry {
    sender: Option<Sender>,
    state: Mutex<State>,
    /// `start` went out (or was tried): `stop` follows it at exit.
    started: AtomicBool,
}

impl Telemetry {
    /// A build with `config` keeps its install id in `id_file`; without it nothing is read,
    /// written or sent.
    pub(crate) fn new(config: Option<Config>, id_file: &Path) -> Self {
        let sender = config.and_then(|config| {
            let id = install_id(id_file)?;
            Some(Sender {
                key: Key::new(*config.key()),
                endpoint: config.endpoint().to_owned(),
                id,
            })
        });
        Self::with(sender)
    }

    fn with(sender: Option<Sender>) -> Self {
        Self {
            sender,
            state: Mutex::new(State::default()),
            started: AtomicBool::new(false),
        }
    }

    /// Whether this build sends.
    pub(crate) fn sends(&self) -> bool {
        self.sender.is_some()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn payload(sender: &Sender, event: Event, facts: Facts) -> Payload {
        Payload {
            id: sender.id.clone(),
            event,
            version: VERSION.to_owned(),
            os: os_version().to_owned(),
            lang: facts.lang.to_owned(),
            os_lang: os_lang().to_owned(),
            client: facts.client,
        }
    }

    /// Where the reports go, the install id, the last report and the next one byte for byte. The
    /// window no longer shows it (2026-12-19); the tests read the sender through it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn status(&self, facts: Facts) -> TelemetryStatus {
        let Some(sender) = &self.sender else {
            return TelemetryStatus {
                endpoint: None,
                id: None,
                last: None,
                next: None,
            };
        };
        let next = if self.started.load(Ordering::Acquire) {
            Event::Beat
        } else {
            Event::Start
        };
        TelemetryStatus {
            endpoint: Some(sender.endpoint.clone()),
            id: Some(sender.id.clone()),
            last: self.lock().last,
            next: Some(Self::payload(sender, next, facts).to_json()),
        }
    }

    /// Sends one report and records how it went; nothing in a build that never sends.
    pub(crate) async fn send(&self, event: Event, facts: Facts, timeout: Duration) {
        let Some(sender) = &self.sender else {
            return;
        };
        if event == Event::Start {
            self.started.store(true, Ordering::Release);
        }
        let body = Self::payload(sender, event, facts).to_json();
        let outcome = self.deliver(sender, &body, timeout).await;
        debug!(event = event.as_str(), ?outcome, "usage statistics sent");
        self.lock().last = Some(TelemetrySend {
            at: now_ms(),
            event: match event {
                Event::Start => TelemetryEvent::Start,
                Event::Beat => TelemetryEvent::Beat,
                Event::Stop => TelemetryEvent::Stop,
            },
            outcome,
        });
    }

    /// One request, and once more on a 401 that shows this PC's clock is off.
    async fn deliver(&self, sender: &Sender, body: &str, timeout: Duration) -> TelemetryOutcome {
        let Ok(client) = winer_core::net::client() else {
            return TelemetryOutcome::Unreachable;
        };
        let url = format!("{}{PATH}", sender.endpoint);
        let mut corrected = false;
        loop {
            let timestamp = now_secs() + self.lock().skew;
            let Some(nonce) = nonce() else {
                return TelemetryOutcome::Unreachable;
            };
            let signature = sign(
                &sender.key,
                METHOD,
                PATH,
                timestamp,
                &nonce,
                body.as_bytes(),
            );
            let response = client
                .post(&url)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .header(header::VERSION, VERSION)
                .header(header::TIME, timestamp.to_string())
                .header(header::NONCE, &nonce)
                .header(header::SIGNATURE, signature)
                .body(body.to_owned())
                .timeout(timeout)
                .send()
                .await;
            let response = match response {
                Ok(response) => response,
                Err(_) => return TelemetryOutcome::Unreachable,
            };
            let status = response.status();
            if status.is_success() {
                return TelemetryOutcome::Delivered;
            }
            let server_time = response
                .headers()
                .get(header::SERVER_TIME)
                .and_then(|value| value.to_str().ok())
                .and_then(winer_telemetry::parse_timestamp);
            match server_time {
                Some(server)
                    if status.as_u16() == 401
                        && !corrected
                        && check_time(timestamp, server).is_err() =>
                {
                    self.lock().skew = server - now_secs();
                    corrected = true;
                }
                _ => {
                    return TelemetryOutcome::Refused {
                        status: status.as_u16(),
                    };
                }
            }
        }
    }

    /// The reports while winer runs: `start` after [`FIRST`], then a `beat` every [`EVERY`]
    /// ± [`JITTER`], `jitter` giving each offset in milliseconds (held to ± [`JITTER`]).
    async fn schedule<F, Fut>(mut send: F, mut jitter: impl FnMut() -> i64)
    where
        F: FnMut(Event) -> Fut,
        Fut: Future<Output = ()>,
    {
        tokio::time::sleep(FIRST).await;
        send(Event::Start).await;
        let bound = JITTER.as_millis() as i64;
        loop {
            let offset = jitter().clamp(-bound, bound);
            let wait = EVERY.as_millis() as i64 + offset;
            tokio::time::sleep(Duration::from_millis(wait.unsigned_abs())).await;
            send(Event::Beat).await;
        }
    }

    /// At exit: `stop`, within [`STOP_WAIT`], once a `start` went out.
    pub(crate) async fn stop(&self, facts: Facts) {
        if !self.started.load(Ordering::Acquire) {
            return;
        }
        let _ = tokio::time::timeout(STOP_WAIT, self.send(Event::Stop, facts, STOP_WAIT)).await;
    }
}

/// A random offset within ± [`JITTER`], in milliseconds; none without randomness.
fn jitter_ms() -> i64 {
    let mut bytes = [0u8; 4];
    if getrandom::fill(&mut bytes).is_err() {
        return 0;
    }
    let span = 2 * JITTER.as_millis() as i64 + 1;
    i64::from(u32::from_le_bytes(bytes)) % span - JITTER.as_millis() as i64
}

/// 128 random bits as 32 lowercase hex digits.
fn nonce() -> Option<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).ok()?;
    Some(winer_telemetry::config::encode_hex(&bytes))
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

/// Starts the reports, in a build that sends.
pub(crate) fn start<R: Runtime>(app: AppHandle<R>) {
    if !app.state::<Telemetry>().sends() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let telemetry = app.state::<Telemetry>();
        let service = app.state::<Service>();
        Telemetry::schedule(
            |event| telemetry.send(event, Facts::of(&service), TIMEOUT),
            jitter_ms,
        )
        .await;
    });
}

/// winer exits: `stop`, holding the exit up [`STOP_WAIT`] at most.
pub(crate) fn stop<R: Runtime>(app: &AppHandle<R>) {
    let (Some(telemetry), Some(service)) =
        (app.try_state::<Telemetry>(), app.try_state::<Service>())
    else {
        return;
    };
    let facts = Facts::of(&service);
    tauri::async_runtime::block_on(telemetry.stop(facts));
}

#[cfg(windows)]
mod imp {
    #![allow(unsafe_code)]

    use windows_sys::{
        Wdk::System::SystemServices::RtlGetVersion,
        Win32::{
            Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName},
            System::SystemInformation::OSVERSIONINFOW,
        },
    };

    /// LOCALE_NAME_MAX_LENGTH.
    const LOCALE_NAME: usize = 85;

    /// RtlGetVersion's major.minor.build: the real version, which GetVersionEx hides from an
    /// executable without a compatibility manifest.
    pub(super) fn os_version() -> Option<String> {
        // SAFETY: OSVERSIONINFOW is plain data; all zeroes is a valid value.
        let mut info: OSVERSIONINFOW = unsafe { std::mem::zeroed() };
        info.dwOSVersionInfoSize = size_of::<OSVERSIONINFOW>() as u32;
        // SAFETY: `info` is an OSVERSIONINFOW with its size set, as RtlGetVersion requires.
        let status = unsafe { RtlGetVersion(&mut info) };
        (status == 0).then(|| {
            format!(
                "{}.{}.{}",
                info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber
            )
        })
    }

    /// The user's display language as a locale name (`zh-CN`).
    pub(super) fn ui_language() -> Option<String> {
        // SAFETY: takes nothing, returns a LANGID.
        let language = unsafe { GetUserDefaultUILanguage() };
        let mut name = [0u16; LOCALE_NAME];
        // SAFETY: `name` holds LOCALE_NAME characters, the length passed; the call writes at most
        // that many, with the terminating NUL, and returns how many.
        let written = unsafe {
            LCIDToLocaleName(
                u32::from(language),
                name.as_mut_ptr(),
                LOCALE_NAME as i32,
                0,
            )
        };
        let written = usize::try_from(written).ok().filter(|&n| n > 1)?;
        Some(String::from_utf16_lossy(&name[..written - 1]))
    }
}

#[cfg(not(windows))]
mod imp {
    pub(super) fn os_version() -> Option<String> {
        None
    }

    pub(super) fn ui_language() -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::RefCell,
        collections::{BTreeSet, VecDeque},
        io::{BufRead as _, BufReader, Read as _, Write as _},
        net::{TcpListener, TcpStream},
        sync::{Arc, Mutex as StdMutex},
        thread,
        time::Instant,
    };

    use tokio::time::Instant as TokioInstant;
    use winer_telemetry::{derive_key, verify};

    use super::*;

    const MASTER: [u8; 32] = [0x11; 32];
    const FACTS: Facts = Facts {
        lang: "zh-CN",
        client: true,
    };

    /// One request as the stand-in server read it.
    #[derive(Debug)]
    struct Seen {
        method: String,
        path: String,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    }

    impl Seen {
        fn header(&self, name: &str) -> Option<&str> {
            self.headers
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.as_str())
        }
    }

    /// A stand-in for the statistics server: answers each connection with the next of `answers`
    /// (status and extra headers) and keeps what it read.
    fn stand_in(
        answers: Vec<(u16, Vec<(&'static str, String)>)>,
    ) -> (String, Arc<StdMutex<Vec<Seen>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let kept = seen.clone();
        thread::spawn(move || {
            let mut answers = VecDeque::from(answers);
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let Some(request) = read_request(&mut stream) else {
                    continue;
                };
                kept.lock().unwrap().push(request);
                let (status, headers) = answers.pop_front().unwrap_or((204, Vec::new()));
                let mut head =
                    format!("HTTP/1.1 {status} X\r\ncontent-length: 0\r\nconnection: close\r\n");
                for (name, value) in headers {
                    head.push_str(&format!("{name}: {value}\r\n"));
                }
                head.push_str("\r\n");
                let _ = stream.write_all(head.as_bytes());
            }
        });
        (endpoint, seen)
    }

    fn read_request(stream: &mut TcpStream) -> Option<Seen> {
        let mut reader = BufReader::new(stream.try_clone().ok()?);
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let mut parts = line.split_whitespace();
        let (method, path) = (parts.next()?.to_owned(), parts.next()?.to_owned());
        let mut headers = Vec::new();
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).ok()?;
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            let (name, value) = line.split_once(':')?;
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
        let length: usize = headers
            .iter()
            .find(|(name, _)| name == "content-length")
            .and_then(|(_, value)| value.parse().ok())
            .unwrap_or(0);
        let mut body = vec![0u8; length];
        reader.read_exact(&mut body).ok()?;
        Some(Seen {
            method,
            path,
            headers,
            body,
        })
    }

    fn telemetry(endpoint: &str) -> Telemetry {
        Telemetry::with(Some(Sender {
            key: derive_key(&MASTER, VERSION),
            endpoint: endpoint.to_owned(),
            id: "7f3c9a2e-5b1d-4c8e-9a0f-3e6b2d1c41d8".to_owned(),
        }))
    }

    fn verified(seen: &Seen) -> Result<(), winer_telemetry::SignError> {
        verify(
            &derive_key(&MASTER, seen.header(header::VERSION).unwrap()),
            &seen.method,
            &seen.path,
            seen.header(header::TIME).unwrap().parse().unwrap(),
            seen.header(header::NONCE).unwrap(),
            &seen.body,
            seen.header(header::SIGNATURE).unwrap(),
        )
    }

    // ---- The schedule ----

    /// Runs the schedule for `span`, each beat's offset the next of `jitter` (milliseconds), and
    /// returns when each report went, from the start.
    async fn reports_within(span: Duration, jitter: Vec<i64>) -> Vec<(Event, Duration)> {
        let start = TokioInstant::now();
        let seen = RefCell::new(Vec::new());
        let mut offsets = VecDeque::from(jitter);
        let schedule = Telemetry::schedule(
            |event| {
                seen.borrow_mut().push((event, start.elapsed()));
                std::future::ready(())
            },
            move || offsets.pop_front().unwrap_or_default(),
        );
        tokio::select! {
            () = schedule => unreachable!("the reports go on while winer runs"),
            () = tokio::time::sleep(span) => {}
        }
        seen.into_inner()
    }

    #[tokio::test(start_paused = true)]
    async fn start_goes_after_thirty_seconds_then_a_beat_every_ten_minutes_give_or_take_one() {
        let reports =
            reports_within(Duration::from_secs(40 * 60), vec![-60_000, 45_000, 300_000]).await;
        assert_eq!(
            reports,
            [
                (Event::Start, FIRST),
                (Event::Beat, FIRST + EVERY - JITTER),
                (
                    Event::Beat,
                    FIRST + 2 * EVERY - JITTER + Duration::from_secs(45)
                ),
                // An offset past the jitter is held to it.
                (
                    Event::Beat,
                    FIRST + 3 * EVERY - JITTER + Duration::from_secs(45) + JITTER
                ),
            ]
        );
        assert!(
            reports.iter().all(|(event, _)| *event != Event::Stop),
            "stop goes at exit alone"
        );
    }

    #[test]
    fn the_random_offset_stays_within_a_minute() {
        for _ in 0..1000 {
            assert!(jitter_ms().abs() <= 60_000);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_goes_before_thirty_seconds() {
        assert_eq!(
            reports_within(FIRST - Duration::from_millis(1), Vec::new()).await,
            []
        );
    }

    // ---- The install id ----

    #[test]
    fn the_install_id_is_a_random_uuid_v4_kept_beside_the_settings() {
        let a = new_id().unwrap();
        let b = new_id().unwrap();
        assert!(valid_id(&a) && valid_id(&b), "{a} {b}");
        assert_ne!(a, b);

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        let id = install_id(&path).unwrap();
        assert!(path.exists(), "written on the first run");
        assert_eq!(install_id(&path).unwrap(), id, "kept");
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!(r#"{{"id":"{id}"}}"#),
            "the file holds the id alone"
        );
    }

    #[test]
    fn a_corrupt_id_file_is_replaced_and_a_failed_write_keeps_the_id_for_the_run() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        for corrupt in [&b"{not json"[..], br#"{"id":"not-a-uuid"}"#, b""] {
            fs::write(&path, corrupt).unwrap();
            let id = install_id(&path).unwrap();
            assert!(valid_id(&id));
            assert_eq!(install_id(&path).unwrap(), id, "the new one is written");
        }
        // The folder is a file: nothing can be written there.
        let blocked = dir.path().join("blocked");
        fs::write(&blocked, b"").unwrap();
        let id = install_id(&blocked.join(FILE)).unwrap();
        assert!(valid_id(&id), "an id for this run all the same");
    }

    // ---- A build that never sends ----

    #[tokio::test]
    async fn a_build_without_a_server_reads_writes_and_sends_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        let telemetry = Telemetry::new(None, &path);
        assert!(!telemetry.sends());
        telemetry.send(Event::Start, FACTS, TIMEOUT).await;
        telemetry.stop(FACTS).await;
        assert_eq!(
            telemetry.status(FACTS),
            TelemetryStatus {
                endpoint: None,
                id: None,
                last: None,
                next: None
            }
        );
        assert!(!path.exists(), "no install id is made");
        assert!(build_config().is_none(), "a test build has no server");
    }

    // ---- Against a stand-in server ----

    #[tokio::test]
    async fn a_report_is_signed_as_the_server_verifies_and_holds_the_seven_fields_alone() {
        let (endpoint, seen) = stand_in(vec![(204, Vec::new())]);
        let telemetry = telemetry(&endpoint);
        let next = telemetry.status(FACTS).next.unwrap();
        telemetry.send(Event::Start, FACTS, TIMEOUT).await;
        let seen = seen.lock().unwrap();
        let [request] = seen.as_slice() else {
            panic!("{seen:?}")
        };
        assert_eq!(
            (request.method.as_str(), request.path.as_str()),
            (METHOD, PATH)
        );
        assert_eq!(request.header(header::VERSION), Some(VERSION));
        assert_eq!(request.header("content-type"), Some("application/json"));
        assert!(winer_telemetry::valid_nonce(
            request.header(header::NONCE).unwrap()
        ));
        assert_eq!(verified(request), Ok(()));
        // Exactly the report the window showed, and nothing but its fields.
        assert_eq!(String::from_utf8_lossy(&request.body), next);
        let value: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        let fields: BTreeSet<&str> = value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            fields,
            BTreeSet::from(["id", "event", "version", "os", "lang", "osLang", "client"])
        );
        let payload = Payload::parse(&request.body, VERSION).unwrap();
        assert_eq!(payload.event, Event::Start);
        assert!(payload.client);
        let status = telemetry.status(FACTS);
        assert_eq!(
            status.last.map(|last| (last.event, last.outcome)),
            Some((TelemetryEvent::Start, TelemetryOutcome::Delivered))
        );
        assert!(
            status.next.unwrap().contains(r#""event":"beat""#),
            "a beat comes next"
        );
    }

    #[tokio::test]
    async fn a_report_holds_nothing_of_the_users_player_marks() {
        use winer_core::{notes::NoteTag, view::RiotId};
        let dir = tempfile::tempdir().unwrap();
        let unmarked = Service::new(
            dir.path().join("unmarked/settings.json"),
            tokio::runtime::Handle::current(),
        );
        let service = Service::new(
            dir.path().join("settings.json"),
            tokio::runtime::Handle::current(),
        );
        service
            .set_player_note(
                "1b2c3d4e-0000-4abc-9def-123456789abc",
                Some(NoteTag::Ace),
                "抢龙不看小地图",
                RiotId::new("MarkedName", "4242"),
            )
            .unwrap();
        assert_eq!(service.player_notes().len(), 1);
        let facts = Facts::of(&service);
        assert_eq!(
            facts,
            Facts::of(&unmarked),
            "the report's facts are the language and the connection, whatever is marked"
        );
        let report = telemetry("http://127.0.0.1:9").status(facts).next.unwrap();
        for private in [
            "1b2c3d4e",
            "抢龙",
            "MarkedName",
            "4242",
            "ace",
            "reliable",
            "mark",
            "note",
        ] {
            assert!(!report.contains(private), "{private}: {report}");
        }
        let value: serde_json::Value = serde_json::from_str(&report).unwrap();
        assert_eq!(
            value.as_object().unwrap().len(),
            7,
            "the seven fields alone: {report}"
        );
    }

    #[tokio::test]
    async fn a_clock_the_server_says_is_off_is_corrected_and_signed_once_more() {
        let server_time = now_secs() + 3 * 3600;
        let (endpoint, seen) = stand_in(vec![
            (401, vec![(header::SERVER_TIME, server_time.to_string())]),
            (204, Vec::new()),
            (204, Vec::new()),
        ]);
        let telemetry = telemetry(&endpoint);
        telemetry.send(Event::Start, FACTS, TIMEOUT).await;
        telemetry.send(Event::Beat, FACTS, TIMEOUT).await;
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 3, "the first report once more, then the beat");
        let time = |at: usize| -> i64 { seen[at].header(header::TIME).unwrap().parse().unwrap() };
        assert!(time(0).abs_diff(now_secs()) <= 5);
        for at in [1, 2] {
            assert!(
                time(at).abs_diff(server_time) <= 5,
                "the server's clock, also later"
            );
            assert_eq!(verified(&seen[at]), Ok(()));
        }
        assert_ne!(
            seen[0].header(header::NONCE),
            seen[1].header(header::NONCE),
            "a new nonce"
        );
        assert_eq!(
            telemetry.status(FACTS).last.unwrap().outcome,
            TelemetryOutcome::Delivered
        );
    }

    #[tokio::test]
    async fn a_failed_report_is_dropped_not_sent_again() {
        // Refused, a 401 with the clock right (a key the server does not take), a 401 without the
        // server's time: one request each.
        for answer in [
            (500, Vec::new()),
            (401, vec![(header::SERVER_TIME, now_secs().to_string())]),
            (401, Vec::new()),
            (429, Vec::new()),
        ] {
            let status = answer.0;
            let (endpoint, seen) = stand_in(vec![answer, (204, Vec::new())]);
            let telemetry = telemetry(&endpoint);
            telemetry.send(Event::Beat, FACTS, TIMEOUT).await;
            assert_eq!(seen.lock().unwrap().len(), 1, "{status}");
            assert_eq!(
                telemetry.status(FACTS).last.unwrap().outcome,
                TelemetryOutcome::Refused { status }
            );
        }
        // A server that is not there.
        let closed = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", closed.local_addr().unwrap());
        drop(closed);
        let telemetry = telemetry(&endpoint);
        telemetry.send(Event::Beat, FACTS, TIMEOUT).await;
        assert_eq!(
            telemetry.status(FACTS).last.unwrap().outcome,
            TelemetryOutcome::Unreachable
        );
    }

    #[tokio::test]
    async fn stop_follows_a_start_and_holds_the_exit_two_seconds_at_most() {
        let (endpoint, seen) = stand_in(Vec::new());
        let telemetry = telemetry(&endpoint);
        telemetry.stop(FACTS).await;
        assert!(seen.lock().unwrap().is_empty(), "no start, no stop");

        // A server that takes the connection and never answers.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let held = thread::spawn(move || listener.accept().map(|(stream, _)| stream));
        let telemetry = self::telemetry(&endpoint);
        telemetry.started.store(true, Ordering::Release);
        let began = Instant::now();
        telemetry.stop(FACTS).await;
        let took = began.elapsed();
        assert!(
            took >= STOP_WAIT - Duration::from_millis(100)
                && took < STOP_WAIT + Duration::from_secs(1),
            "{took:?}"
        );
        drop(held);
    }
}
