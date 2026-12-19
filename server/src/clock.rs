//! The server's clock, in unix seconds, and Beijing's calendar (UTC+8, no daylight saving since
//! 1991), on which days, the daily job and the dashboards count.

use std::sync::atomic::{AtomicI64, Ordering};

pub trait Clock: Send + Sync {
    /// Unix seconds.
    fn now(&self) -> i64;
}

/// The system's clock.
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() as i64)
    }
}

/// A clock the tests set by hand.
pub struct ManualClock(AtomicI64);

impl ManualClock {
    pub fn new(now: i64) -> Self {
        Self(AtomicI64::new(now))
    }

    pub fn set(&self, now: i64) {
        self.0.store(now, Ordering::SeqCst);
    }

    pub fn advance(&self, seconds: i64) {
        self.0.fetch_add(seconds, Ordering::SeqCst);
    }
}

impl Clock for ManualClock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

pub const DAY: i64 = 86_400;
/// Beijing's offset from UTC.
const OFFSET: i64 = 8 * 3600;

/// The day `ts` falls on in Beijing, numbered from 1970-01-01.
pub fn day_number(ts: i64) -> i64 {
    (ts + OFFSET).div_euclid(DAY)
}

/// The first second of day `day` in Beijing.
pub fn day_start(day: i64) -> i64 {
    day * DAY - OFFSET
}

/// Day `day` as `YYYY-MM-DD` (Howard Hinnant's civil-from-days).
pub fn day_text(day: i64) -> String {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The Beijing date `ts` falls on.
pub fn day_of(ts: i64) -> String {
    day_text(day_number(ts))
}

/// The next 03:00 in Beijing after `now`.
pub fn next_daily(now: i64) -> i64 {
    let at = day_start(day_number(now)) + 3 * 3600;
    if at > now { at } else { at + DAY }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_beijings() {
        // 2026-12-15 15:59:59 UTC is 23:59:59 in Beijing; a second later it is the 16th.
        assert_eq!(day_of(1_797_350_399), "2026-12-15");
        assert_eq!(day_of(1_797_350_400), "2026-12-16");
        assert_eq!(day_text(0), "1970-01-01");
        assert_eq!(day_text(day_number(951_782_400 - OFFSET)), "2000-02-29");
        assert_eq!(day_start(day_number(1_797_350_400)), 1_797_350_400);
    }

    #[test]
    fn the_daily_job_runs_at_three_in_beijing() {
        let midnight = 1_797_350_400; // 2026-12-16 00:00 Beijing
        assert_eq!(next_daily(midnight), midnight + 3 * 3600);
        assert_eq!(next_daily(midnight + 3 * 3600), midnight + DAY + 3 * 3600);
        assert_eq!(next_daily(midnight + 3 * 3600 - 1), midnight + 3 * 3600);
    }
}
