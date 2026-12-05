//! 长按连发, the Quick chat page's experimental hold to repeat (`settings::HoldRepeat`): while the
//! shortcut of a quick message, a random line or the quick phrase is held down, its line goes out
//! again at the interval the user set, until the key comes up. One press still sends one line.
//!
//! What a hold does next is decided by [`Hold`] from what the shell tells it: the press, what came
//! of each send, the key's release, and what else ends a hold (the phase, the settings). `hotkey`
//! carries its decisions out, one hold at a time ([`Slot`]). Pure but for the lock and the wake-up
//! the hold's task waits on, so tested without the system.

use std::{
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use tokio::sync::Notify;
use winer_core::view::Phase;

use crate::game_chat::Pause;

/// The longest a hold repeats: a release lost on the way (the key came up where winer could not
/// see it) stops here rather than never.
pub(crate) const LIMIT: Duration = Duration::from_secs(60);

/// The least time between two lines typed into the game, from one line's last Enter to the next
/// one's first, whatever the interval: the chat box has closed by then, as between two messages of
/// one line. An Enter while it is still open would close it, and the characters after it would
/// reach the game as key presses (`game_chat`).
pub(crate) fn floor() -> Duration {
    Pause::Message.duration()
}

/// Where a hold began: its end ends the hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    ChampSelect,
    /// The game's loading screen, the game itself or its reconnection: where its keyboard hook hears
    /// the key (`game_keys`).
    Game,
    /// Anywhere else, where the first line sends nothing.
    Elsewhere,
}

impl Place {
    fn of(phase: Phase) -> Self {
        if phase == Phase::ChampSelect {
            Self::ChampSelect
        } else if phase.in_game() {
            Self::Game
        } else {
            Self::Elsewhere
        }
    }
}

/// Why a hold stopped repeating.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// Its key came up.
    Released,
    /// A line went out with nothing, or only part of it: the line's own notice says why.
    NotSent,
    /// Champ select or the game it began in is over; the game's keyboard hook, which hears its key
    /// come up, goes with the game.
    Phase,
    /// The switch went off, or the shortcut holds another combination now (or none: the recorder
    /// lets every shortcut go while it listens).
    Settings,
    /// Held for [`LIMIT`].
    Limit,
}

/// What came of one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Posted in champ select's chat.
    Posted,
    /// Typed into the game's chat, whole.
    Typed,
    /// Nothing went out, or only part of the line.
    NotSent,
}

/// What the hold's task does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    /// The line goes out again, now.
    Send,
    /// Nothing until this much later, unless woken first; [`Hold::due`] says what then.
    Wait(Duration),
    /// The hold is over.
    Stop(Stop),
}

/// One hold of a shortcut, from its press on.
#[derive(Debug)]
pub(crate) struct Hold {
    tag: u8,
    /// The id its combination was registered under at the press (`Shortcut::id`), 0 for none.
    shortcut: u32,
    place: Place,
    since: Instant,
    /// When the next line is due, while the hold waits.
    due: Option<Instant>,
    released: bool,
    stopped: Option<Stop>,
}

impl Hold {
    /// The shortcut tagged `tag` (as `hotkey` tags them), registered under id `shortcut`, pressed
    /// in `phase` at `now`. Its first line goes out at once, as a press's does.
    pub(crate) fn new(tag: u8, shortcut: u32, phase: Phase, now: Instant) -> Self {
        Self {
            tag,
            shortcut,
            place: Place::of(phase),
            since: now,
            due: None,
            released: false,
            stopped: None,
        }
    }

    pub(crate) fn tag(&self) -> u8 {
        self.tag
    }

    /// When the shortcut was pressed.
    pub(crate) fn since(&self) -> Instant {
        self.since
    }

    /// The key of the shortcut tagged `tag` came up: this hold ends if it is that shortcut's, at
    /// once while it waits, after the line going out otherwise. Whether it ended.
    pub(crate) fn release(&mut self, tag: u8) -> bool {
        let ends = tag == self.tag && !self.released;
        self.released |= ends;
        ends
    }

    /// The phase is `phase` now: a hold that began in champ select ends with it, one that began in
    /// a game ends with the game. Whether it ended.
    pub(crate) fn phase(&mut self, phase: Phase) -> bool {
        Place::of(phase) != self.place && self.stop(Stop::Phase)
    }

    /// The settings were saved: the hold ends with the switch off (`on` false), or once its shortcut
    /// is registered under another id than at the press (`shortcut`, 0 for none). Whether it ended.
    pub(crate) fn settings(&mut self, on: bool, shortcut: u32) -> bool {
        (!on || shortcut != self.shortcut) && self.stop(Stop::Settings)
    }

    /// Ends the hold for `stop`, unless something ended it before. Whether this did.
    fn stop(&mut self, stop: Stop) -> bool {
        let first = self.stopped.is_none();
        if first {
            self.stopped = Some(stop);
        }
        first
    }

    /// Why the hold is over at `now`, if it is: ended, let go, or held for [`LIMIT`].
    fn over(&self, now: Instant) -> Option<Stop> {
        self.stopped
            .or(self.released.then_some(Stop::Released))
            .or((now.saturating_duration_since(self.since) >= LIMIT).then_some(Stop::Limit))
    }

    /// A line ended at `now` with `outcome`, the switch's interval being `interval` now (`None`: it
    /// is off). The next waits `interval` from now, or in a game [`floor`] if that is longer, and
    /// never past [`LIMIT`]; nothing waits after a line that did not go out.
    pub(crate) fn sent(
        &mut self,
        outcome: Outcome,
        interval: Option<Duration>,
        now: Instant,
    ) -> Next {
        self.due = None;
        if outcome == Outcome::NotSent {
            return Next::Stop(Stop::NotSent);
        }
        if let Some(stop) = self.over(now) {
            return Next::Stop(stop);
        }
        let Some(interval) = interval else {
            return Next::Stop(Stop::Settings);
        };
        let wait = if outcome == Outcome::Typed {
            interval.max(floor())
        } else {
            interval
        };
        let due = (now + wait).min(self.since + LIMIT);
        self.due = Some(due);
        Next::Wait(due.saturating_duration_since(now))
    }

    /// Before a line goes out again, the key as the system reads it now (`down`), asked in champ
    /// select only: the shortcut plugin tells a release up to its 50 ms poll late, so a short tap at
    /// a short interval would send a second line. Up there, the hold ends as let go. In a game the
    /// hook tells the release as it comes, and takes the key's own events from the system, which
    /// reads the key up throughout.
    pub(crate) fn confirm(&mut self, down: impl FnOnce() -> bool) -> Next {
        if self.place == Place::ChampSelect && !down() {
            self.released = true;
            return Next::Stop(Stop::Released);
        }
        Next::Send
    }

    /// The hold's task woke at `now`: its wait is over, or something woke it early.
    pub(crate) fn due(&mut self, now: Instant) -> Next {
        if let Some(stop) = self.over(now) {
            return Next::Stop(stop);
        }
        match self.due {
            Some(due) if now < due => Next::Wait(due - now),
            _ => {
                self.due = None;
                Next::Send
            }
        }
    }
}

/// A hold under way, shared between its task and what ends it.
#[derive(Debug)]
pub(crate) struct Holding {
    hold: Mutex<Hold>,
    /// Wakes the task out of its wait: the key came up, or something ended the hold.
    wake: Notify,
}

impl Holding {
    fn lock(&self) -> MutexGuard<'_, Hold> {
        self.hold
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// `decide` on the hold, under its lock.
    pub(crate) fn with<T>(&self, decide: impl FnOnce(&mut Hold) -> T) -> T {
        decide(&mut self.lock())
    }

    /// Waits for `wait`, or less if the hold is woken meanwhile. A wake-up that came while the
    /// task was sending ends this wait at once.
    pub(crate) async fn wait(&self, wait: Duration) {
        let _ = tokio::time::timeout(wait, self.wake.notified()).await;
    }
}

/// The hold under way, if any: one at a time, as one line goes out at a time.
#[derive(Debug, Default)]
pub(crate) struct Slot(Mutex<Option<Arc<Holding>>>);

impl Slot {
    fn lock(&self) -> MutexGuard<'_, Option<Arc<Holding>>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Starts `hold`, unless another is under way.
    pub(crate) fn start(&self, hold: Hold) -> Option<Arc<Holding>> {
        let mut slot = self.lock();
        if slot.is_some() {
            return None;
        }
        let holding = Arc::new(Holding {
            hold: Mutex::new(hold),
            wake: Notify::new(),
        });
        *slot = Some(holding.clone());
        Some(holding)
    }

    /// `holding` is over: the slot takes the next one.
    pub(crate) fn finish(&self, holding: &Arc<Holding>) {
        let mut slot = self.lock();
        if slot.as_ref().is_some_and(|held| Arc::ptr_eq(held, holding)) {
            *slot = None;
        }
    }

    /// Tells the hold under way, if any, what happened (`change`), and wakes its task when that
    /// ended it.
    pub(crate) fn tell(&self, change: impl FnOnce(&mut Hold) -> bool) {
        let Some(holding) = self.lock().clone() else {
            return;
        };
        if holding.with(change) {
            holding.wake.notify_one();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: Duration = Duration::from_millis(500);

    fn held(phase: Phase) -> (Hold, Instant) {
        let now = Instant::now();
        (Hold::new(5, 77, phase, now), now)
    }

    #[test]
    fn in_champ_select_a_key_already_up_ends_the_hold_before_another_line() {
        // The shortcut plugin polls for the release every 50 ms: a short tap at a short interval
        // would otherwise send a second line.
        let now = Instant::now();
        let mut hold = Hold::new(3, 7, Phase::ChampSelect, now);
        assert_eq!(hold.confirm(|| true), Next::Send, "still held");
        assert_eq!(hold.confirm(|| false), Next::Stop(Stop::Released));
        assert_eq!(
            hold.due(now),
            Next::Stop(Stop::Released),
            "and stays let go"
        );
        // In a game the hook tells the release, and the system reads a key it takes as up.
        let mut game = Hold::new(3, 7, Phase::InProgress, now);
        assert_eq!(game.confirm(|| false), Next::Send);
    }

    #[test]
    fn a_press_sends_at_once_and_the_next_line_waits_the_interval_after_the_last_one_ended() {
        let (mut hold, start) = held(Phase::ChampSelect);
        assert_eq!((hold.tag(), hold.since()), (5, start));
        let ended = start + Duration::from_millis(40);
        assert_eq!(
            hold.sent(Outcome::Posted, Some(HALF), ended),
            Next::Wait(HALF),
            "from the end of the post, not its start"
        );
        assert_eq!(
            hold.due(ended + Duration::from_millis(200)),
            Next::Wait(Duration::from_millis(300)),
            "woken early for nothing: the rest of the wait"
        );
        assert_eq!(hold.due(ended + HALF), Next::Send);
        assert_eq!(
            hold.sent(
                Outcome::Posted,
                Some(Duration::from_millis(100)),
                ended + HALF
            ),
            Next::Wait(Duration::from_millis(100)),
            "the interval as the switch says now"
        );
    }

    #[test]
    fn in_a_game_the_next_line_waits_for_the_chat_box_to_close_whatever_the_interval() {
        assert_eq!(floor(), Duration::from_millis(600));
        let (mut hold, start) = held(Phase::InProgress);
        let ended = start + Duration::from_millis(900);
        assert_eq!(
            hold.sent(Outcome::Typed, Some(Duration::from_millis(100)), ended),
            Next::Wait(floor()),
            "a tenth of a second asked, 600 ms kept"
        );
        assert_eq!(hold.due(ended + floor()), Next::Send);
        assert_eq!(
            hold.sent(
                Outcome::Typed,
                Some(Duration::from_secs(1)),
                ended + floor()
            ),
            Next::Wait(Duration::from_secs(1)),
            "a longer interval as it is"
        );
        let (mut posted, start) = held(Phase::ChampSelect);
        assert_eq!(
            posted.sent(Outcome::Posted, Some(Duration::from_millis(100)), start),
            Next::Wait(Duration::from_millis(100)),
            "champ select's chat has no box to close"
        );
    }

    #[test]
    fn letting_go_stops_a_wait_at_once_and_a_line_going_out_after_it() {
        let (mut hold, start) = held(Phase::ChampSelect);
        assert!(!hold.release(6), "another shortcut's key");
        assert!(hold.release(5));
        assert!(!hold.release(5), "once");
        assert_eq!(
            hold.sent(Outcome::Posted, Some(HALF), start),
            Next::Stop(Stop::Released),
            "let go while the first line went out: that line, and no other"
        );

        let (mut hold, start) = held(Phase::ChampSelect);
        assert_eq!(
            hold.sent(Outcome::Posted, Some(HALF), start),
            Next::Wait(HALF)
        );
        assert!(hold.release(5));
        assert_eq!(
            hold.due(start + Duration::from_millis(10)),
            Next::Stop(Stop::Released),
            "woken by the release, before the wait is up"
        );
    }

    #[test]
    fn a_line_that_did_not_go_out_stops_the_hold() {
        let (mut hold, start) = held(Phase::InProgress);
        assert_eq!(
            hold.sent(Outcome::NotSent, Some(HALF), start),
            Next::Stop(Stop::NotSent),
            "the game not in front, the rights, nothing to say, a post refused"
        );
        let (mut hold, start) = held(Phase::InProgress);
        assert!(hold.release(5));
        assert_eq!(
            hold.sent(Outcome::NotSent, Some(HALF), start),
            Next::Stop(Stop::NotSent),
            "what went wrong is the reason, though the key came up too"
        );
    }

    #[test]
    fn leaving_champ_select_or_the_game_stops_the_hold() {
        let (mut hold, start) = held(Phase::ChampSelect);
        assert!(!hold.phase(Phase::ChampSelect), "still there");
        assert!(hold.phase(Phase::GameStart));
        assert!(!hold.phase(Phase::None), "ended once");
        assert_eq!(
            hold.sent(Outcome::Posted, Some(HALF), start),
            Next::Stop(Stop::Phase)
        );

        let (mut hold, start) = held(Phase::InProgress);
        assert_eq!(
            hold.sent(Outcome::Typed, Some(HALF), start),
            Next::Wait(floor())
        );
        assert!(
            !hold.phase(Phase::Reconnect),
            "the game goes on, and its hook"
        );
        assert!(hold.phase(Phase::EndOfGame), "the hook is taken out");
        assert_eq!(hold.due(start), Next::Stop(Stop::Phase));

        let (mut hold, _) = held(Phase::Lobby);
        assert!(hold.phase(Phase::ChampSelect));
    }

    #[test]
    fn the_switch_turned_off_or_the_shortcut_changed_stops_the_hold() {
        let (mut hold, start) = held(Phase::ChampSelect);
        assert!(!hold.settings(true, 77), "saved, nothing of it changed");
        assert!(hold.settings(true, 78), "another combination");
        assert_eq!(hold.due(start), Next::Stop(Stop::Settings));

        let (mut hold, _) = held(Phase::ChampSelect);
        assert!(hold.settings(false, 77), "the switch off");
        let (mut hold, _) = held(Phase::ChampSelect);
        assert!(hold.settings(true, 0), "let go while the recorder listens");

        let (mut hold, start) = held(Phase::ChampSelect);
        assert_eq!(
            hold.sent(Outcome::Posted, None, start),
            Next::Stop(Stop::Settings),
            "the switch read off after a line"
        );
    }

    #[test]
    fn a_hold_never_outlasts_a_minute() {
        let (mut hold, start) = held(Phase::ChampSelect);
        let late = start + LIMIT - Duration::from_secs(1);
        assert_eq!(
            hold.sent(Outcome::Posted, Some(Duration::from_secs(3)), late),
            Next::Wait(Duration::from_secs(1)),
            "the last wait ends with the minute"
        );
        assert_eq!(hold.due(start + LIMIT), Next::Stop(Stop::Limit));

        let (mut hold, start) = held(Phase::ChampSelect);
        assert_eq!(
            hold.sent(Outcome::Posted, Some(HALF), start + LIMIT),
            Next::Stop(Stop::Limit),
            "a line that ended past the minute"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn one_hold_at_a_time_and_what_ends_it_wakes_its_task() {
        let slot = Slot::default();
        let now = Instant::now();
        let holding = slot
            .start(Hold::new(5, 77, Phase::ChampSelect, now))
            .expect("the first starts");
        assert!(
            slot.start(Hold::new(6, 78, Phase::ChampSelect, now))
                .is_none(),
            "another shortcut's press while one is held sends nothing"
        );
        assert_eq!(
            holding.with(|hold| hold.sent(Outcome::Posted, Some(HALF), now)),
            Next::Wait(HALF)
        );
        let waiting = {
            let holding = holding.clone();
            tokio::spawn(async move {
                let before = tokio::time::Instant::now();
                holding.wait(Duration::from_secs(3)).await;
                tokio::time::Instant::now() - before
            })
        };
        tokio::task::yield_now().await;
        slot.tell(|hold| hold.release(6));
        slot.tell(|hold| hold.release(5));
        assert_eq!(
            waiting.await.unwrap(),
            Duration::ZERO,
            "woken at once by the release"
        );
        assert_eq!(
            holding.with(|hold| hold.due(now)),
            Next::Stop(Stop::Released)
        );
        slot.finish(&holding);
        assert!(
            slot.start(Hold::new(6, 78, Phase::ChampSelect, now))
                .is_some(),
            "over: the next press holds"
        );
        slot.tell(|hold| hold.release(5));
    }

    #[tokio::test(start_paused = true)]
    async fn a_release_while_a_line_goes_out_ends_the_wait_that_follows() {
        let slot = Slot::default();
        let now = Instant::now();
        let holding = slot
            .start(Hold::new(5, 77, Phase::InProgress, now))
            .unwrap();
        // The key comes up while the line is still being typed, before any wait began.
        slot.tell(|hold| hold.release(5));
        assert_eq!(
            holding.with(|hold| hold.sent(Outcome::Typed, Some(HALF), now)),
            Next::Stop(Stop::Released)
        );
        // Told nothing that ends it, the wait runs its course.
        let other = Slot::default();
        let holding = other
            .start(Hold::new(5, 77, Phase::InProgress, now))
            .unwrap();
        other.tell(|hold| hold.settings(true, 77));
        let before = tokio::time::Instant::now();
        holding.wait(HALF).await;
        assert_eq!(tokio::time::Instant::now() - before, HALF);
    }
}
