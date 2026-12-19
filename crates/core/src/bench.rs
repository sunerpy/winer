//! When the ARAM bench lets winer take a champion (自动换心愿英雄): each champion's time on the
//! bench, champ select's phase, and the requests sent so far. Pure: the service feeds it the
//! sessions and the time, and asks it when the next request is due.
//!
//! Riot's rules (patch 14.13 notes, the League wiki, not measured on the Chinese servers): a
//! champion that comes onto the bench (rerolled or swapped there) is held for 3 s; with champion cards
//! (`allowSubsetChampionPicks`) a teammate's card stays theirs while the cards are revealed, and
//! the bench is held for 3 s once finalization begins; a player who swapped waits 3 s to swap
//! again. A request sent while a champion is held answers OK and moves nothing (the owner's PC,
//! 2026-12-11). So the requests go thick around the moment the champion should come free, and
//! thin before and after it, within a budget for each champion and for the champ select. While
//! the cards are revealed, a champion still held after a few requests may be a teammate's card:
//! the next wish is tried meanwhile, and the first comes back with finalization.

use std::collections::{HashMap, HashSet};

use tokio::time::{Duration, Instant};

use crate::model::ChampSelectSession;

/// How long a champion is held after it comes onto the bench, after finalization begins with
/// cards, and after the player's own swap.
pub const COOLDOWN: Duration = Duration::from_secs(3);
/// The thick requests start this long before a champion should come free, and go this often for
/// `BURST` after it.
pub const LEAD: Duration = Duration::from_millis(150);
pub const FAST: Duration = Duration::from_millis(150);
pub const BURST: Duration = Duration::from_millis(1500);
/// Before the thick requests, one this often, in case the bench comes free sooner than Riot says;
/// after them, one this often.
pub const PROBE: Duration = Duration::from_secs(1);
pub const SLOW: Duration = Duration::from_millis(500);
/// The requests for one champion while it stays on the bench, and for one champ select.
pub const PER_CHAMPION: u32 = 40;
pub const PER_SELECT: u32 = 100;
/// Nothing is asked this close to the end of the phase.
pub const END_MARGIN: Duration = Duration::from_secs(1);
/// While the cards are revealed, a champion asked for this often past its own hold rests until the
/// phase changes, so the next wish is tried.
pub const REVEAL_TRIES: u32 = 3;
/// A champion winer asked for that comes into hand this soon after the request is winer's swap,
/// even when another request has taken its place meanwhile.
pub const ASKED_WINDOW: Duration = Duration::from_secs(3);

const FINALIZATION: &str = "FINALIZATION";

/// What changed on the bench, for the log: `t` the milliseconds since champ select opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    Phase { phase: String, t: u64, left_ms: i64 },
    Appeared { champion: i64, t: u64 },
    Left { champion: i64, t: u64, tries: u32 },
}

/// When the next request for a champion goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    /// At this moment (now, or before it, when it is due already).
    At(Instant),
    /// Its requests, or the champ select's, are spent.
    Spent,
    /// The phase ends too soon for a request.
    Ended,
    /// While the cards are revealed: asked for enough; the next wish goes meanwhile.
    Resting,
}

/// One champ select's bench, as winer has watched it.
#[derive(Debug, Default)]
pub struct BenchWatch {
    game_id: Option<i64>,
    opened: Option<Instant>,
    /// The timer's phase, when it began, and when it ends (`None` for an endless one).
    phase: Option<(String, Instant, Option<Instant>)>,
    /// Whether the champ select deals champion cards.
    cards: bool,
    /// Each bench champion: when it came onto the bench this time.
    seen: HashMap<i64, Instant>,
    /// Each bench champion's requests this time on the bench, and when the last went.
    tries: HashMap<i64, (u32, Instant)>,
    spent: u32,
    /// When a swap of winer's or the player's last put a champion in hand.
    landed: Option<Instant>,
    /// Champions winer stopped asking for while they stay on the bench.
    given_up: HashSet<i64>,
    /// Each champion's requests this phase past its own hold, while the cards are revealed.
    reveal_tries: HashMap<i64, u32>,
    /// When each champion was last asked for this champ select, kept after it leaves the bench.
    asked: HashMap<i64, Instant>,
    /// The timer snapshot last seen (`internalNowInEpochMs`) and when winer first saw it.
    stamp: Option<(i64, Instant)>,
}

impl BenchWatch {
    /// Takes in `session`, received at `now`; returns what changed. A new champ select starts over.
    /// The timer is the client's snapshot at `internalNowInEpochMs`, which a later session may
    /// repeat unchanged: its age counts from when winer first saw it, on winer's own clock, so a
    /// PC clock set wrong changes nothing.
    pub fn observe(&mut self, session: &ChampSelectSession, now: Instant) -> Vec<Seen> {
        if self.game_id != Some(session.game_id) {
            *self = Self {
                game_id: Some(session.game_id),
                opened: Some(now),
                ..Self::default()
            };
        }
        self.cards = session.allow_subset_champion_picks;
        let mut seen = Vec::new();
        let timer = &session.timer;
        let changed = self
            .phase
            .as_ref()
            .is_none_or(|(phase, _, _)| *phase != timer.phase);
        let age = match self.stamp {
            Some((stamp, first))
                if timer.internal_now_in_epoch_ms > 0
                    && stamp == timer.internal_now_in_epoch_ms =>
            {
                i64::try_from(millis(now.saturating_duration_since(first))).unwrap_or(i64::MAX)
            }
            _ => {
                self.stamp = Some((timer.internal_now_in_epoch_ms, now));
                0
            }
        };
        let left_ms = (timer.adjusted_time_left_in_phase - age).max(0);
        let left = Duration::from_millis(u64::try_from(left_ms).unwrap_or(0));
        // No timer at all (nothing set yet) is no end; a timer run out is the end.
        let unset = timer.total_time_in_phase <= 0 && timer.adjusted_time_left_in_phase <= 0;
        let ends = (!timer.is_infinite && !unset).then(|| now + left);
        if changed {
            let into = u64::try_from(timer.total_time_in_phase - left_ms).unwrap_or(0);
            let began = now.checked_sub(Duration::from_millis(into)).unwrap_or(now);
            self.phase = Some((timer.phase.clone(), began, ends));
            self.reveal_tries.clear();
            seen.push(Seen::Phase {
                phase: timer.phase.clone(),
                t: self.since_open(now),
                left_ms: timer.adjusted_time_left_in_phase,
            });
        } else if let Some((_, _, end)) = &mut self.phase {
            *end = ends;
        }
        let offered: HashSet<i64> = session
            .bench_champions
            .iter()
            .map(|bench| bench.champion_id)
            .filter(|&id| id > 0)
            .collect();
        let mut left_bench: Vec<i64> = self
            .seen
            .keys()
            .copied()
            .filter(|id| !offered.contains(id))
            .collect();
        left_bench.sort_unstable();
        for champion in left_bench {
            self.seen.remove(&champion);
            self.given_up.remove(&champion);
            let tries = self.tries.remove(&champion).map_or(0, |(n, _)| n);
            seen.push(Seen::Left {
                champion,
                t: self.since_open(now),
                tries,
            });
        }
        let mut new: Vec<i64> = offered
            .iter()
            .copied()
            .filter(|id| !self.seen.contains_key(id))
            .collect();
        new.sort_unstable();
        for champion in new {
            self.seen.insert(champion, now);
            self.given_up.remove(&champion);
            seen.push(Seen::Appeared {
                champion,
                t: self.since_open(now),
            });
        }
        seen
    }

    /// When the next request for `champion` goes, as of `now`. The player's own click (`player`)
    /// is followed up past the champ select's budget and through the reveal.
    pub fn due(&self, champion: i64, now: Instant, player: bool) -> Due {
        let tries = self.tries.get(&champion).copied();
        if tries.is_some_and(|(n, _)| n >= PER_CHAMPION) || (!player && self.spent >= PER_SELECT) {
            return Due::Spent;
        }
        if !player && self.resting(champion) {
            return Due::Resting;
        }
        let Some((phase, began, ends)) = &self.phase else {
            return Due::At(now);
        };
        if ends.is_some_and(|ends| now + END_MARGIN >= ends) {
            return Due::Ended;
        }
        let seen = self.seen.get(&champion).copied().unwrap_or(now);
        let last = tries.map(|(_, at)| at);
        // With cards, before finalization: the card may be the player's own, free after its hold;
        // a teammate's stays theirs. One request a second.
        if self.cards && phase != FINALIZATION {
            let from = seen + COOLDOWN;
            return Due::At(last.map_or(from, |last| (last + PROBE).max(from)));
        }
        let mut open = seen + COOLDOWN;
        if self.cards {
            open = open.max(*began + COOLDOWN);
        }
        if let Some(landed) = self.landed {
            open = open.max(landed + COOLDOWN);
        }
        let thick = open.checked_sub(LEAD).unwrap_or(open);
        let Some(last) = last else {
            return Due::At(now);
        };
        if last < thick {
            return Due::At((last + PROBE).min(thick));
        }
        if last <= open + BURST {
            return Due::At(last + FAST);
        }
        Due::At(last + SLOW)
    }

    /// A request for `champion` went at `now` (the player's own, `player`, outside the champ
    /// select's budget); returns how many went for it this time.
    pub fn tried(&mut self, champion: i64, now: Instant, player: bool) -> u32 {
        if !player {
            self.spent += 1;
        }
        self.asked.insert(champion, now);
        if self.revealing()
            && self
                .seen
                .get(&champion)
                .is_some_and(|seen| now >= *seen + COOLDOWN)
        {
            *self.reveal_tries.entry(champion).or_insert(0) += 1;
        }
        let entry = self.tries.entry(champion).or_insert((0, now));
        entry.0 += 1;
        entry.1 = now;
        entry.0
    }

    /// A swap put a champion in hand at `now`: the next waits out the player's own cooldown.
    pub fn landed(&mut self, now: Instant) {
        self.landed = Some(now);
    }

    /// winer stops asking for `champion` while it stays on the bench.
    pub fn give_up(&mut self, champion: i64) {
        self.given_up.insert(champion);
    }

    pub fn given_up(&self, champion: i64) -> bool {
        self.given_up.contains(&champion)
    }

    /// Whether the cards are being revealed: cards dealt, finalization not begun.
    fn revealing(&self) -> bool {
        self.cards
            && self
                .phase
                .as_ref()
                .is_some_and(|(phase, _, _)| phase != FINALIZATION)
    }

    /// While the cards are revealed: asked for enough past its hold, so the next wish goes.
    pub fn resting(&self, champion: i64) -> bool {
        self.revealing() && self.reveal_tries.get(&champion).copied().unwrap_or(0) >= REVEAL_TRIES
    }

    /// Whether winer asked for `champion` within `ASKED_WINDOW` before `now`.
    pub fn asked_lately(&self, champion: i64, now: Instant) -> bool {
        self.asked
            .get(&champion)
            .is_some_and(|at| now.saturating_duration_since(*at) <= ASKED_WINDOW)
    }

    /// The milliseconds since champ select opened, for the log.
    pub fn since_open(&self, now: Instant) -> u64 {
        self.opened
            .map_or(0, |opened| millis(now.saturating_duration_since(opened)))
    }

    /// Since when `champion` is on the bench, for the log.
    pub fn since_seen(&self, champion: i64, now: Instant) -> Option<u64> {
        self.seen
            .get(&champion)
            .map(|seen| millis(now.saturating_duration_since(*seen)))
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// The bench champion to take: the one highest on the wishlist that ranks above what the player
/// holds, leaving out those winer gave up on and, while the cards are revealed, those resting.
pub fn pick(session: &ChampSelectSession, wishlist: &[i64], watch: &BenchWatch) -> Option<i64> {
    if !session.bench_enabled {
        return None;
    }
    let rank = |champion: i64| wishlist.iter().position(|&id| id == champion && id > 0);
    let held = session
        .local_player()
        .and_then(|me| rank(me.champion_id))
        .unwrap_or(usize::MAX);
    session
        .bench_champions
        .iter()
        .filter(|bench| !watch.given_up(bench.champion_id) && !watch.resting(bench.champion_id))
        .filter_map(|bench| Some((rank(bench.champion_id)?, bench.champion_id)))
        .filter(|&(place, _)| place < held)
        .min()
        .map(|(_, champion)| champion)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn session(
        game: i64,
        phase: &str,
        left_ms: i64,
        cards: bool,
        held: i64,
        bench: &[i64],
    ) -> ChampSelectSession {
        serde_json::from_value(json!({
            "gameId": game,
            "queueId": 450,
            "localPlayerCellId": 0,
            "benchEnabled": true,
            "allowSubsetChampionPicks": cards,
            "timer": {
                "phase": phase,
                "adjustedTimeLeftInPhase": left_ms,
                // Each phase as it begins: the time left is the whole of it.
                "totalTimeInPhase": left_ms,
                "isInfinite": false,
            },
            "myTeam": [{"cellId": 0, "championId": held}],
            "benchChampions": bench.iter().map(|id| json!({"championId": id})).collect::<Vec<_>>(),
        }))
        .unwrap()
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_champion_new_on_the_bench_is_asked_for_at_once_then_thickly_as_its_hold_ends() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        let seen = watch.observe(&session(7, "FINALIZATION", 60_000, false, 99, &[10]), t0);
        assert!(
            seen.contains(&Seen::Appeared { champion: 10, t: 0 }),
            "{seen:?}"
        );
        assert_eq!(watch.due(10, t0, false), Due::At(t0), "the first at once");
        watch.tried(10, t0, false);
        assert_eq!(
            watch.due(10, t0, false),
            Due::At(t0 + PROBE),
            "then one a second"
        );
        watch.tried(10, t0 + PROBE, false);
        watch.tried(10, t0 + PROBE * 2, false);
        assert_eq!(
            watch.due(10, t0 + PROBE * 2, false),
            Due::At(t0 + COOLDOWN - LEAD),
            "the thick requests start just before the hold ends"
        );
        let open = t0 + COOLDOWN - LEAD;
        watch.tried(10, open, false);
        assert_eq!(watch.due(10, open, false), Due::At(open + FAST));
        let late = t0 + COOLDOWN + BURST + ms(10);
        watch.tried(10, late, false);
        assert_eq!(
            watch.due(10, late, false),
            Due::At(late + SLOW),
            "thin again after the burst"
        );
    }

    #[test]
    fn with_cards_the_bench_waits_for_finalization_and_its_hold() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        watch.observe(&session(7, "BAN_PICK", 15_000, true, 99, &[10]), t0);
        // While the cards are revealed: a request a second from its own hold's end, in case the
        // card is the player's own.
        assert_eq!(watch.due(10, t0, false), Due::At(t0 + COOLDOWN));
        watch.tried(10, t0 + COOLDOWN, false);
        assert_eq!(
            watch.due(10, t0 + COOLDOWN, false),
            Due::At(t0 + COOLDOWN + PROBE)
        );
        // Finalization: the bench is held 3 s for everyone, then the thick requests.
        let fin = t0 + ms(15_000);
        let seen = watch.observe(&session(7, "FINALIZATION", 45_000, true, 99, &[10]), fin);
        assert!(
            seen.iter()
                .any(|seen| matches!(seen, Seen::Phase { phase, .. } if phase == "FINALIZATION"))
        );
        watch.tried(10, fin, false);
        assert_eq!(
            watch.due(10, fin, false),
            Due::At(fin + PROBE.min(COOLDOWN - LEAD))
        );
        let open = fin + COOLDOWN - LEAD;
        watch.tried(10, open, false);
        assert_eq!(watch.due(10, open, false), Due::At(open + FAST));
    }

    #[test]
    fn the_players_own_swap_holds_the_next_three_seconds() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        watch.observe(&session(7, "FINALIZATION", 60_000, false, 99, &[20]), t0);
        let landed = t0 + ms(10_000);
        watch.landed(landed);
        watch.tried(20, landed, false);
        assert_eq!(
            watch.due(20, landed, false),
            Due::At(landed + PROBE),
            "held: thin"
        );
        watch.tried(20, landed + ms(2_000), false);
        assert_eq!(
            watch.due(20, landed + ms(2_000), false),
            Due::At(landed + COOLDOWN - LEAD),
            "thick from the end of the player's own hold"
        );
    }

    #[test]
    fn a_champion_leaving_the_bench_starts_over_when_it_comes_back() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        watch.observe(&session(7, "FINALIZATION", 60_000, false, 99, &[10]), t0);
        watch.tried(10, t0, false);
        watch.give_up(10);
        assert!(watch.given_up(10));
        let gone = t0 + ms(2_000);
        let seen = watch.observe(&session(7, "FINALIZATION", 58_000, false, 99, &[]), gone);
        assert_eq!(
            seen,
            vec![Seen::Left {
                champion: 10,
                t: 2_000,
                tries: 1
            }]
        );
        assert!(!watch.given_up(10));
        let back = t0 + ms(4_000);
        watch.observe(&session(7, "FINALIZATION", 56_000, false, 99, &[10]), back);
        assert_eq!(
            watch.due(10, back, false),
            Due::At(back),
            "asked for at once again"
        );
        assert_eq!(watch.since_seen(10, back + ms(250)), Some(250));
        assert_eq!(watch.since_open(back), 4_000);
    }

    #[test]
    fn the_budgets_and_the_phases_end_stop_the_requests() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        watch.observe(
            &session(7, "FINALIZATION", 60_000, false, 99, &[10, 20, 30, 40]),
            t0,
        );
        for n in 0..PER_CHAMPION {
            watch.tried(10, t0 + ms(u64::from(n)), false);
        }
        assert_eq!(watch.due(10, t0 + ms(100), false), Due::Spent, "its own");
        assert!(
            matches!(watch.due(20, t0 + ms(100), false), Due::At(_)),
            "another's are not"
        );
        for n in 0..PER_CHAMPION {
            watch.tried(20, t0 + ms(u64::from(n)), false);
        }
        for n in 0..(PER_SELECT - 2 * PER_CHAMPION) {
            watch.tried(30, t0 + ms(u64::from(n)), false);
        }
        assert_eq!(
            watch.due(40, t0 + ms(100), false),
            Due::Spent,
            "the champ select's"
        );

        let mut ending = BenchWatch::default();
        ending.observe(&session(8, "FINALIZATION", 5_000, false, 99, &[10]), t0);
        assert!(matches!(ending.due(10, t0 + ms(3_000), false), Due::At(_)));
        assert_eq!(ending.due(10, t0 + ms(4_100), false), Due::Ended);
    }

    #[test]
    fn a_new_champ_select_starts_over() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        watch.observe(&session(7, "FINALIZATION", 60_000, false, 99, &[10]), t0);
        watch.give_up(10);
        let next = t0 + ms(90_000);
        let seen = watch.observe(&session(8, "FINALIZATION", 60_000, false, 99, &[10]), next);
        assert!(
            seen.contains(&Seen::Appeared { champion: 10, t: 0 }),
            "{seen:?}"
        );
        assert!(!watch.given_up(10));
        assert_eq!(watch.due(10, next, false), Due::At(next));
    }

    #[test]
    fn while_the_cards_are_revealed_a_champion_held_past_its_requests_rests_until_finalization() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        let reveal = session(7, "BAN_PICK", 15_000, true, 99, &[10, 20]);
        watch.observe(&reveal, t0);
        for n in 0..REVEAL_TRIES {
            assert!(!watch.resting(10));
            watch.tried(10, t0 + COOLDOWN + PROBE * n, false);
        }
        let later = t0 + COOLDOWN + PROBE * REVEAL_TRIES;
        assert!(watch.resting(10), "perhaps a teammate's card");
        assert_eq!(watch.due(10, later, false), Due::Resting);
        assert!(
            matches!(watch.due(10, later, true), Due::At(_)),
            "the player's own click goes on"
        );
        assert_eq!(
            pick(&reveal, &[10, 20], &watch),
            Some(20),
            "the next wish meanwhile"
        );
        let fin = t0 + ms(15_000);
        let open = session(7, "FINALIZATION", 30_000, true, 99, &[10, 20]);
        watch.observe(&open, fin);
        assert!(!watch.resting(10));
        assert_eq!(
            pick(&open, &[10, 20], &watch),
            Some(10),
            "back with finalization"
        );
    }

    #[test]
    fn requests_before_a_champions_own_hold_ends_do_not_count_towards_its_rest() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        watch.observe(&session(7, "BAN_PICK", 15_000, true, 99, &[10]), t0);
        for n in 0..REVEAL_TRIES + 2 {
            watch.tried(10, t0 + ms(500) * n, false);
        }
        assert!(!watch.resting(10));
    }

    #[test]
    fn a_timer_repeated_from_an_older_snapshot_still_ends_the_phase_on_time() {
        let t0 = Instant::now();
        let stamped = |left: i64| {
            let mut session = session(7, "FINALIZATION", left, false, 99, &[10]);
            session.timer.total_time_in_phase = 60_000;
            session.timer.internal_now_in_epoch_ms = 1_000_000;
            session
        };
        let mut watch = BenchWatch::default();
        watch.observe(&stamped(60_000), t0);
        // 50 s later the same snapshot comes again: 10 s are left, not 60.
        watch.observe(&stamped(60_000), t0 + ms(50_000));
        assert!(matches!(watch.due(10, t0 + ms(58_000), false), Due::At(_)));
        assert_eq!(watch.due(10, t0 + ms(59_100), false), Due::Ended);

        // A timer run out is the end, not an endless phase.
        let mut out = BenchWatch::default();
        out.observe(&stamped(60_000), t0);
        let mut run_out = stamped(0);
        run_out.timer.internal_now_in_epoch_ms = 1_060_000;
        out.observe(&run_out, t0 + ms(1_000));
        assert_eq!(out.due(10, t0 + ms(1_000), false), Due::Ended);

        // A phase that began before winer saw it: its start from the snapshot.
        let mut late = BenchWatch::default();
        let seen = late.observe(&stamped(40_000), t0);
        assert!(seen.contains(&Seen::Phase {
            phase: "FINALIZATION".into(),
            t: 0,
            left_ms: 40_000
        }));
        assert_eq!(
            late.phase.as_ref().map(|(_, began, _)| *began),
            t0.checked_sub(ms(20_000))
        );
    }

    #[test]
    fn the_players_own_requests_are_outside_the_champ_selects_budget() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        watch.observe(
            &session(7, "FINALIZATION", 60_000, false, 99, &[10, 20]),
            t0,
        );
        for n in 0..PER_SELECT {
            watch.tried(20 + i64::from(n % 2) * 1_000, t0, false);
        }
        assert_eq!(watch.due(10, t0, false), Due::Spent);
        assert!(matches!(watch.due(10, t0, true), Due::At(_)));
        watch.tried(10, t0, true);
        assert_eq!(watch.spent, PER_SELECT, "not counted");
    }

    #[test]
    fn a_champion_given_up_while_off_the_bench_is_asked_for_again_when_it_comes_back() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        watch.observe(&session(7, "FINALIZATION", 60_000, false, 99, &[10]), t0);
        watch.observe(
            &session(7, "FINALIZATION", 59_000, false, 10, &[99]),
            t0 + ms(1_000),
        );
        // The swap's task saw it land after the bench showed it gone.
        watch.give_up(10);
        watch.observe(
            &session(7, "FINALIZATION", 50_000, false, 20, &[10]),
            t0 + ms(10_000),
        );
        assert!(!watch.given_up(10));
    }

    #[test]
    fn a_request_is_remembered_after_its_champion_leaves_the_bench() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        watch.observe(&session(7, "FINALIZATION", 60_000, false, 99, &[10]), t0);
        watch.tried(10, t0, false);
        watch.observe(
            &session(7, "FINALIZATION", 59_000, false, 10, &[99]),
            t0 + ms(500),
        );
        assert!(watch.asked_lately(10, t0 + ms(500)));
        assert!(watch.asked_lately(10, t0 + ASKED_WINDOW));
        assert!(!watch.asked_lately(10, t0 + ASKED_WINDOW + ms(1)));
        assert!(!watch.asked_lately(99, t0 + ms(500)));
    }

    #[test]
    fn the_pick_passes_over_a_champion_given_up_for_the_next_wish() {
        let t0 = Instant::now();
        let mut watch = BenchWatch::default();
        let bench = session(7, "FINALIZATION", 60_000, false, 99, &[30, 10, 20]);
        watch.observe(&bench, t0);
        assert_eq!(pick(&bench, &[10, 20, 30], &watch), Some(10));
        watch.give_up(10);
        assert_eq!(pick(&bench, &[10, 20, 30], &watch), Some(20));
        let holding = session(7, "FINALIZATION", 60_000, false, 20, &[30, 10]);
        assert_eq!(
            pick(&holding, &[10, 20, 30], &watch),
            None,
            "10 given up, 30 below 20"
        );
        let off: ChampSelectSession =
            serde_json::from_value(json!({"benchEnabled": false})).unwrap();
        assert_eq!(pick(&off, &[10], &BenchWatch::default()), None);
    }
}
