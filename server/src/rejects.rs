//! Refused reports, counted by day and reason alone, never by address: in memory, written to the
//! `rejects` table every minute (and at shutdown, and before the dashboard reads them), so a flood
//! of refusals costs no write each.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
};

use crate::{clock::day_of, db::Db};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    /// Not from Caddy: the socket's peer is not 127.0.0.1.
    NotProxied,
    /// No `X-Winer-Client-IP`, more than one, or not an address.
    ClientIp,
    TooLarge,
    RateIp,
    Clock,
    Signature,
    Replay,
    Schema,
    Quarantined,
    /// An install id's `start` past six an hour, or a `beat` within five minutes: dropped.
    DeviceRate,
    /// A new install id past its IP's limit: written, as suspect.
    NewDeviceLimit,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotProxied => "not_proxied",
            Self::ClientIp => "client_ip",
            Self::TooLarge => "too_large",
            Self::RateIp => "rate_ip",
            Self::Clock => "clock",
            Self::Signature => "signature",
            Self::Replay => "replay",
            Self::Schema => "schema",
            Self::Quarantined => "quarantined",
            Self::DeviceRate => "device_rate",
            Self::NewDeviceLimit => "new_device_limit",
        }
    }
}

#[derive(Default)]
pub struct Rejects {
    pending: Mutex<HashMap<(String, Reason), i64>>,
}

impl Rejects {
    fn lock(&self) -> MutexGuard<'_, HashMap<(String, Reason), i64>> {
        self.pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn add(&self, reason: Reason, now: i64) {
        *self.lock().entry((day_of(now), reason)).or_default() += 1;
    }

    /// Writes what is pending; kept for the next time when the write fails.
    pub async fn flush(&self, db: &Db) {
        let pending: Vec<((String, Reason), i64)> = self.lock().drain().collect();
        if pending.is_empty() {
            return;
        }
        let rows: Vec<(String, &'static str, i64)> = pending
            .iter()
            .map(|((day, reason), n)| (day.clone(), reason.as_str(), *n))
            .collect();
        let written = db
            .call(move |conn| {
                for (day, reason, n) in &rows {
                    crate::db::add_rejects(conn, day, &[(reason, *n)])?;
                }
                Ok(())
            })
            .await;
        if let Err(error) = written {
            tracing::warn!(%error, "reject counts not written; kept for the next flush");
            let mut kept = self.lock();
            for (key, n) in pending {
                *kept.entry(key).or_default() += n;
            }
        }
    }
}
