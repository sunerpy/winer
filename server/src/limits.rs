//! The limits, all in memory and none written anywhere: requests and new install ids per IP, the
//! nonces seen, and each install id's own pace. An IP is held only inside its window and never
//! longer than [`IP_HOLD`]; the sweep ([`Limits::sweep`], every [`SWEEP_EVERY`]) removes it. An
//! IPv6 address counts by its /64, which one subscriber holds whole.

use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, Ipv6Addr},
    sync::{Mutex, MutexGuard},
};

use winer_telemetry::Event;

/// The window of the per-IP limits.
pub const IP_WINDOW: i64 = 600;
/// How often the sweep runs.
pub const SWEEP_EVERY: i64 = 5;
/// The longest an IP stays in memory: its window less one sweep, so the sweep that removes it
/// comes before ten minutes are up.
pub const IP_HOLD: i64 = IP_WINDOW - SWEEP_EVERY;
/// Requests one IP may make within the window: internet cafés and campuses share one address.
pub const IP_REQUESTS: u32 = 300;
/// New install ids one IP may bring within the window; more are written as suspect.
pub const IP_NEW_DEVICES: u32 = 20;
/// How long a nonce is remembered: a request is within the signature's ± 5 minutes for ten minutes
/// of the server's clock, both ends included, and its nonce is held one second past them.
pub const NONCE_TTL: i64 = 2 * winer_telemetry::MAX_SKEW_SECS + 1;
/// `start`s one install id may send within an hour.
pub const STARTS_PER_HOUR: usize = 6;
/// A `beat` this soon after the install id's last `start` or `beat` is dropped.
pub const BEAT_GAP: i64 = 300;
const HOUR: i64 = 3600;

#[derive(Clone, Copy)]
struct Window {
    start: i64,
    count: u32,
}

#[derive(Default)]
struct Pace {
    starts: VecDeque<i64>,
    last: Option<i64>,
}

#[derive(Default)]
struct Inner {
    requests: HashMap<IpAddr, Window>,
    new_devices: HashMap<IpAddr, Window>,
    nonces: HashMap<String, i64>,
    paces: HashMap<String, Pace>,
}

#[derive(Default)]
pub struct Limits {
    inner: Mutex<Inner>,
}

/// What a per-IP limit counts by: an IPv4 address, or an IPv6 address's /64.
fn counted(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(_) => ip,
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from(u128::from(v6) & !u128::from(u64::MAX))),
    }
}

/// Counts one more in `ip`'s window at `now`; whether it stays within `limit`.
fn count(windows: &mut HashMap<IpAddr, Window>, ip: IpAddr, now: i64, limit: u32) -> bool {
    let window = windows.entry(counted(ip)).or_insert(Window {
        start: now,
        count: 0,
    });
    if now - window.start >= IP_HOLD {
        *window = Window {
            start: now,
            count: 0,
        };
    }
    window.count = window.count.saturating_add(1);
    window.count <= limit
}

impl Limits {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// One more request from `ip`: whether it is within [`IP_REQUESTS`].
    pub fn allow_request(&self, ip: IpAddr, now: i64) -> bool {
        count(&mut self.lock().requests, ip, now, IP_REQUESTS)
    }

    /// A new install id from `ip`: whether it is within [`IP_NEW_DEVICES`] (else it is suspect).
    pub fn allow_new_device(&self, ip: IpAddr, now: i64) -> bool {
        count(&mut self.lock().new_devices, ip, now, IP_NEW_DEVICES)
    }

    /// Whether `nonce` is used for the first time; it is remembered for [`NONCE_TTL`].
    pub fn first_use(&self, nonce: &str, now: i64) -> bool {
        let mut inner = self.lock();
        match inner.nonces.get(nonce) {
            Some(&seen) if now - seen < NONCE_TTL => false,
            _ => {
                inner.nonces.insert(nonce.to_owned(), now);
                true
            }
        }
    }

    /// Whether install id `id`'s `event` at `now` keeps its pace: at most [`STARTS_PER_HOUR`]
    /// `start`s an hour, no `beat` within [`BEAT_GAP`] of its last `start` or `beat`. `stop` always
    /// does.
    pub fn allow_event(&self, id: &str, event: Event, now: i64) -> bool {
        let mut inner = self.lock();
        let pace = inner.paces.entry(id.to_owned()).or_default();
        match event {
            Event::Start => {
                while pace.starts.front().is_some_and(|&at| now - at >= HOUR) {
                    pace.starts.pop_front();
                }
                if pace.starts.len() >= STARTS_PER_HOUR {
                    return false;
                }
                pace.starts.push_back(now);
                pace.last = Some(now);
                true
            }
            Event::Beat => {
                if pace.last.is_some_and(|last| now - last < BEAT_GAP) {
                    return false;
                }
                pace.last = Some(now);
                true
            }
            Event::Stop => true,
        }
    }

    /// Lets go of every IP at the end of its hold, every nonce past its time and every install
    /// id quiet for an hour.
    pub fn sweep(&self, now: i64) {
        let mut inner = self.lock();
        inner
            .requests
            .retain(|_, window| now - window.start < IP_HOLD);
        inner
            .new_devices
            .retain(|_, window| now - window.start < IP_HOLD);
        inner.nonces.retain(|_, seen| now - *seen < NONCE_TTL);
        inner.paces.retain(|_, pace| {
            pace.last.is_some_and(|last| now - last < HOUR)
                || pace.starts.back().is_some_and(|&at| now - at < HOUR)
        });
    }

    /// How many IPs are held now, in either limit.
    pub fn ips_held(&self) -> usize {
        let inner = self.lock();
        inner.requests.len() + inner.new_devices.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_797_072_120;

    fn ip(last: u8) -> IpAddr {
        IpAddr::from([203, 0, 113, last])
    }

    #[test]
    fn an_ip_may_make_three_hundred_requests_in_ten_minutes() {
        let limits = Limits::default();
        for _ in 0..IP_REQUESTS {
            assert!(limits.allow_request(ip(1), NOW));
        }
        assert!(!limits.allow_request(ip(1), NOW + 10));
        assert!(limits.allow_request(ip(2), NOW + 10), "another address");
        assert!(limits.allow_request(ip(1), NOW + IP_HOLD), "a new window");
    }

    #[test]
    fn no_ip_is_held_ten_minutes() {
        let limits = Limits::default();
        limits.allow_request(ip(1), NOW);
        limits.allow_new_device(ip(1), NOW);
        let mut at = NOW;
        while at < NOW + IP_WINDOW {
            limits.sweep(at);
            at += SWEEP_EVERY;
        }
        assert_eq!(limits.ips_held(), 0, "gone by {}", at - NOW);
        limits.allow_request(ip(1), NOW);
        limits.sweep(NOW + IP_HOLD - 1);
        assert_eq!(limits.ips_held(), 1, "kept within its window");
    }

    #[test]
    fn an_ipv6_address_counts_by_its_64_bit_prefix() {
        // Anyone given a /64 holds 2^64 addresses: a new one for each request is no new client.
        let v6 = |text: &str| text.parse::<IpAddr>().unwrap();
        let limits = Limits::default();
        for n in 0..IP_REQUESTS {
            assert!(limits.allow_request(v6(&format!("2001:db8:1:2::{n:x}")), NOW));
        }
        assert!(!limits.allow_request(v6("2001:db8:1:2:ffff:ffff:ffff:ffff"), NOW));
        assert!(
            limits.allow_request(v6("2001:db8:1:3::1"), NOW),
            "another /64"
        );
        for n in 0..IP_NEW_DEVICES {
            assert!(limits.allow_new_device(v6(&format!("2001:db8:1:2::{n:x}:1")), NOW));
        }
        assert!(!limits.allow_new_device(v6("2001:db8:1:2:abcd::"), NOW));
        assert_eq!(limits.ips_held(), 3, "one entry for each /64 and limit");
    }

    #[test]
    fn past_twenty_new_ids_an_ip_brings_suspects() {
        let limits = Limits::default();
        for _ in 0..IP_NEW_DEVICES {
            assert!(limits.allow_new_device(ip(1), NOW));
        }
        assert!(!limits.allow_new_device(ip(1), NOW));
        assert!(limits.allow_new_device(ip(1), NOW + IP_HOLD));
    }

    #[test]
    fn a_nonce_is_used_once() {
        let limits = Limits::default();
        assert!(limits.first_use("a", NOW));
        assert!(!limits.first_use("a", NOW + NONCE_TTL - 1));
        limits.sweep(NOW + NONCE_TTL);
        assert!(limits.first_use("a", NOW + NONCE_TTL));
    }

    #[test]
    fn each_install_id_keeps_its_pace() {
        let limits = Limits::default();
        for n in 0..STARTS_PER_HOUR as i64 {
            assert!(limits.allow_event("d", Event::Start, NOW + n));
        }
        assert!(
            !limits.allow_event("d", Event::Start, NOW + 10),
            "a seventh start"
        );
        assert!(
            limits.allow_event("d", Event::Start, NOW + HOUR),
            "an hour on"
        );
        assert!(!limits.allow_event("d", Event::Beat, NOW + HOUR + BEAT_GAP - 1));
        assert!(limits.allow_event("d", Event::Beat, NOW + HOUR + BEAT_GAP));
        assert!(!limits.allow_event("d", Event::Beat, NOW + HOUR + BEAT_GAP + 60));
        assert!(limits.allow_event("d", Event::Stop, NOW + HOUR + BEAT_GAP + 61));
        assert!(
            limits.allow_event("e", Event::Beat, NOW),
            "another install id"
        );
    }
}
