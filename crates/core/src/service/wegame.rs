//! The experimental WeGame source (`crate::wegame`) as the service runs it: the shell's word on the
//! login, the lookups the champ select and game views queue for their seats (the user's own team
//! first, the user first; in champ select that team alone), and the figures each seat then shows.
//! Every answer draws the views again; one that stops the source changes the snapshot's status.

use std::{sync::Arc, time::Instant};

use tokio::time::sleep;

use super::{Client, Service, lock};
use crate::{
    live,
    view::{Patch, PlayerStats, Seat, WegameStatus},
    wegame::{Ran, Wanted, WegameCheck, WegameSession},
};

/// The players of `seats` to look up, in the order given with the user first, each by the Riot
/// ID winer reads for them (their record's, else the seat's own): a hidden champ select seat is
/// looked up as any other, though the views do not name it. A seat without a player is passed
/// over.
pub(super) fn wanted<'a>(seats: impl IntoIterator<Item = &'a Seat>) -> Vec<Wanted> {
    let mut wanted: Vec<(bool, Wanted)> = seats
        .into_iter()
        .filter_map(|seat| {
            let puuid = seat.puuid.clone()?;
            let record = match &seat.stats {
                PlayerStats::Ready(summary) => summary.name.clone(),
                _ => None,
            };
            let riot_id = record.or_else(|| seat.name.clone())?;
            Some((seat.is_self, Wanted { puuid, riot_id }))
        })
        .collect();
    // Stable: the others keep their order.
    wanted.sort_by_key(|(me, _)| !me);
    wanted.into_iter().map(|(_, wanted)| wanted).collect()
}

impl Service {
    /// The shell's WeGame login (`app/src-tauri/src/wegame.rs`), named once as it starts.
    pub fn set_wegame_session(&self, session: Arc<dyn WegameSession>) {
        self.inner.wegame.set_session(session);
    }

    /// The shell's word on the WeGame login: logged in once the window's login is confirmed, logged
    /// out as the feature starts or the user logs out. Nothing while the feature is off.
    pub fn set_wegame_status(&self, status: WegameStatus) {
        if !self.settings().experimental.wegame {
            return;
        }
        if self.inner.wegame.set_status(status, Instant::now()) {
            self.wegame_changed();
            // A human check met as the login was confirmed: its pause shows now, and ends.
            if let Some(wait) = self.inner.wegame.pause_left(Instant::now()) {
                self.resume_wegame_after(wait);
            }
        }
    }

    /// The WeGame login's status as the snapshot shows it; `None` while the feature is off.
    pub fn wegame_status(&self) -> Option<WegameStatus> {
        self.inner.wegame.status()
    }

    /// The feature went off, or the user is logging out: nothing more is asked, an answer still out
    /// is dropped, and the snapshot shows no status until the shell names one again.
    pub fn wegame_stop(&self) {
        if self.inner.wegame.stop() {
            self.wegame_changed();
        }
    }

    /// Whether the login just made in the window works: one search for the signed-in player, apart
    /// from any game's requests. Without a client to name the player, nothing is asked
    /// ([`WegameCheck::Unchecked`]): the shell takes the cookie alone, unless the login had expired.
    pub async fn wegame_confirm(&self) -> WegameCheck {
        let me = lock(&self.inner.state)
            .me
            .as_ref()
            .and_then(|me| me.name.clone());
        let Some(me) = me else {
            return WegameCheck::Unchecked;
        };
        let check = self.inner.wegame.confirm(&me).await;
        if check == WegameCheck::Incompatible {
            self.wegame_changed();
        }
        check
    }

    fn wegame_changed(&self) {
        self.patch(Patch::Wegame(self.inner.wegame.status()));
        self.redraw();
    }

    /// Gives each of `seats` (in the order to look them up) what WeGame records of its player's
    /// champion, with the feature `on`; with `look_up`, queues those whose figures are due first.
    pub(super) fn careers(
        &self,
        client: &Client,
        game_id: i64,
        on: bool,
        look_up: bool,
        seats: Vec<&mut Seat>,
    ) {
        if !on {
            for seat in seats {
                seat.career = None;
            }
            return;
        }
        if look_up {
            let wanted = wanted(seats.iter().map(|seat| &**seat));
            let workers =
                self.inner
                    .wegame
                    .want(game_id, &client.platform_id, &wanted, Instant::now());
            self.start_wegame(workers);
        }
        live::attach_careers(seats.into_iter(), |puuid, champion| {
            self.inner.wegame.career(puuid, champion)
        });
    }

    /// Starts `workers` that take the source's queued lookups until there are none.
    fn start_wegame(&self, workers: usize) {
        for _ in 0..workers {
            let service = self.clone();
            self.spawn(async move {
                while let Some(job) = service.inner.wegame.next_job() {
                    let ran = service.inner.wegame.run(job, Instant::now()).await;
                    service.after_wegame(ran);
                }
            });
        }
    }

    /// Lifts the pause WeGame asked for once `wait` is over.
    fn resume_wegame_after(&self, wait: std::time::Duration) {
        let service = self.clone();
        self.spawn(async move {
            sleep(wait).await;
            if service.inner.wegame.resume(Instant::now()) {
                service.wegame_changed();
            }
        });
    }

    fn after_wegame(&self, ran: Ran) {
        if let Some(wait) = ran.paused_for {
            self.resume_wegame_after(wait);
        }
        if ran.status_changed {
            self.wegame_changed();
        } else if ran.wrote {
            self.redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::runtime::Handle;

    use super::*;
    use crate::view::{CareerLookup, Event, PlayerSummary, Ranked, RecentForm, RiotId, Seat};

    fn riot_id(name: &str, tag: &str) -> RiotId {
        RiotId {
            game_name: name.into(),
            tag_line: tag.into(),
        }
    }

    fn seat(puuid: Option<&str>, name: Option<RiotId>, record: Option<RiotId>) -> Seat {
        Seat {
            puuid: puuid.map(Into::into),
            name,
            champion_id: 103,
            intent: false,
            position: None,
            spells: [4, 14],
            is_self: false,
            premade: None,
            premade_inferred: false,
            note: None,
            autofilled: false,
            stats: match record {
                Some(name) => PlayerStats::Ready(Box::new(PlayerSummary {
                    as_of: None,
                    puuid: puuid.unwrap_or_default().into(),
                    name: Some(name),
                    level: 30,
                    icon_id: 29,
                    private: false,
                    ranked: Ranked::default(),
                    recent: RecentForm::default(),
                })),
                None => PlayerStats::Loading,
            },
            rating: None,
            cell_id: None,
            pick: None,
            ranked_record: None,
            career: None,
        }
    }

    #[test]
    fn lookups_go_in_the_seats_order_with_the_user_first_by_the_riot_id_winer_reads() {
        let mut me = seat(Some("me"), Some(riot_id("我", "1")), None);
        me.is_self = true;
        let seats = [
            seat(Some("a"), Some(riot_id("甲", "2")), None),
            // A hidden champ select seat: no name shown, its record's read.
            seat(Some("b"), None, Some(riot_id("乙", "3"))),
            me,
            // No player to look up, nor a name to look up by.
            seat(None, Some(riot_id("丙", "4")), None),
            seat(Some("d"), None, None),
            // The record's Riot ID before the seat's.
            seat(
                Some("e"),
                Some(riot_id("戊", "5")),
                Some(riot_id("戊新", "6")),
            ),
        ];
        let wanted: Vec<(String, RiotId)> = wanted(&seats)
            .into_iter()
            .map(|wanted| (wanted.puuid, wanted.riot_id))
            .collect();
        assert_eq!(
            wanted,
            [
                ("me".to_owned(), riot_id("我", "1")),
                ("a".to_owned(), riot_id("甲", "2")),
                ("b".to_owned(), riot_id("乙", "3")),
                ("e".to_owned(), riot_id("戊新", "6")),
            ]
        );
    }

    #[tokio::test]
    async fn the_source_has_no_status_and_no_figures_while_the_feature_is_off() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        let mut events = service.subscribe();
        service.set_wegame_status(WegameStatus::LoggedIn);
        assert_eq!(service.snapshot().wegame, None, "off by default");
        let client = super::super::tests::quiet_client(crate::view::Phase::ChampSelect);
        let mut seats = [seat(Some("a"), Some(riot_id("甲", "2")), None)];
        seats[0].career = Some(CareerLookup::Loading);
        service.careers(&client, 1, false, true, seats.iter_mut().collect());
        assert_eq!(seats[0].career, None);

        let mut settings = service.settings();
        settings.experimental.wegame = true;
        service.set_settings(settings).unwrap();
        service.set_wegame_status(WegameStatus::LoggedOut);
        assert_eq!(service.snapshot().wegame, Some(WegameStatus::LoggedOut));
        service.set_wegame_status(WegameStatus::LoggedIn);
        assert_eq!(service.snapshot().wegame, Some(WegameStatus::LoggedIn));
        let mut patches = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let Event::Update(update) = event
                && let Patch::Wegame(status) = update.patch
            {
                patches.push(status);
            }
        }
        assert_eq!(
            patches,
            [Some(WegameStatus::LoggedOut), Some(WegameStatus::LoggedIn)]
        );

        // Logged in but not looking up (a game that has ended): only what is known, nothing yet.
        let mut seats = [seat(Some("a"), Some(riot_id("甲", "2")), None)];
        service.careers(&client, 1, true, false, seats.iter_mut().collect());
        assert_eq!(seats[0].career, None, "not looked up: nothing known");

        service.wegame_stop();
        assert_eq!(service.snapshot().wegame, None);
    }

    #[tokio::test]
    async fn the_login_check_needs_the_signed_in_player_to_search_for() {
        let dir = tempfile::tempdir().unwrap();
        let service = Service::new(dir.path().join("settings.json"), Handle::current());
        assert_eq!(service.wegame_confirm().await, WegameCheck::Unchecked);
    }
}
