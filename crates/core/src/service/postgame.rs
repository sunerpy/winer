//! 赛后战报 (the post-game report): once the end screen of a game matched against other players
//! comes up, the game's scoreboard is read here, scored as History scores it, and announced
//! (`Event::PostGame`); the shell shows it in a small window of winer's own (`postgame.rs` there)
//! and the window reads it with `get_post_game`.
//!
//! The scoreboard is the shard's server's copy, the one History's lists are scored from, read
//! again a few times while the game is not on the server yet ([`READS`]). From [`CLIENT_FROM`] on,
//! the client's own copy stands in for a server that still cannot answer, and the report says so:
//! that copy says nothing of healing and shielding on teammates, so a support's and a tank's scores
//! may differ from History's. After [`GIVE_UP`] without either, nothing is shown: without the
//! scores, the report would say no more than the client's own end screen.
//!
//! One report a game, by its id, remembered in memory alone: a winer started again on the same end
//! screen may show it again. The next match found, champ select, a game, the client going, another
//! account or the switch turned off stop the reads at once, the one under way dropped with its
//! requests: champ select reads ten players' histories from the same server. The report of the
//! game ended stays until the next match, champ select or game; the client going leaves it, so a
//! report shown can still be shared.

use std::{sync::Arc, time::Duration};

use tokio::time::{Instant, sleep, sleep_until, timeout_at};
use tracing::{debug, info};

use super::{Client, ClientCopy, CoreError, GAMEFLOW, ScoreboardSource, Service, lock, shard};
use crate::{
    analysis::{self, QueueKinds},
    live,
    model::{self, Game, GameflowSession},
    role::Roles,
    view::{Event, GameKind, MatchDetail, MatchSummary, ModeFamily, Phase, PostGameView},
};

/// When each read of the scoreboard is due, from the end screen's start. A read that runs past
/// the next one's turn has that one start as it ends.
pub(super) const READS: [Duration; 6] = [
    Duration::from_secs(0),
    Duration::from_secs(3),
    Duration::from_secs(8),
    Duration::from_secs(15),
    Duration::from_secs(25),
    Duration::from_secs(40),
];
/// From when the client's own copy may stand in for the server's.
pub(super) const CLIENT_FROM: Duration = Duration::from_secs(20);
/// When the reads give up, the one under way too.
pub(super) const GIVE_UP: Duration = Duration::from_secs(60);
/// How often a read under way looks whether the reads must stop, to be dropped then with its
/// requests: a server busy at peak keeps one going, try after try, for up to a minute.
const STOP_CHECK: Duration = Duration::from_millis(250);

/// The report of the game just ended, and what the reads for one go by (`Inner::post_game`).
#[derive(Default)]
pub(super) struct PostGameState {
    /// Changes when the reads under way must stop: one that finds it changed announces nothing.
    generation: u64,
    /// The game a report was last started for: it is not read again.
    handled: Option<i64>,
    /// The report read, until the next match, champ select or game.
    view: Option<PostGameView>,
}

/// When the read after `done` of them starts, from the end screen's start, the reads before having
/// ended `elapsed` in: at its turn ([`READS`]), or as the last one ends, whichever is later. `None`
/// once every turn is taken, or [`GIVE_UP`] has come.
pub(super) fn next_read(done: usize, elapsed: Duration) -> Option<Duration> {
    let at = (*READS.get(done)?).max(elapsed);
    (at < GIVE_UP).then_some(at)
}

/// Whether the client's own copy may stand in for the server's, `elapsed` after the end screen
/// started.
pub(super) fn client_allowed(elapsed: Duration) -> bool {
    elapsed >= CLIENT_FROM
}

/// The phases that stop the reads and take the report away: the next match found, champ select
/// and a game.
fn stops(phase: Phase) -> bool {
    matches!(phase, Phase::ReadyCheck | Phase::ChampSelect) || phase.in_game()
}

/// Whether the game the gameflow session `data` holds gets a report, before anything is read: one
/// that `me` played in (not one watched), matched against other players (not a custom game, nor
/// one against the computer by the catalog's `kinds`), and played between two sides
/// ([`live::has_sides`]): not Arena, whose eight teams of two have no team of five, nor Swarm,
/// one team against the computer's waves though its queues are filed as PvP. A session that names
/// neither team leaves who played to the scoreboard read ([`report_of`]).
pub(super) fn qualifies(data: &model::GameData, me: &str, kinds: &QueueKinds) -> bool {
    let mut players = data.team_one.iter().chain(&data.team_two).peekable();
    let named = players.peek().is_some();
    let played = !me.is_empty() && (!named || players.any(|player| player.puuid == me));
    played
        && data.game_id > 0
        && !data.is_custom_game
        && !matches!(
            kinds.get(&data.queue.id),
            Some(GameKind::Custom | GameKind::Bots)
        )
        && live::has_sides(&data.queue.game_mode)
}

/// `me`'s line and the scoreboard of `game`, scored with `roles`, when the game read is one the
/// report covers: two teams, each with players (not a mode of one, even where its record lists a
/// second team row), against other players by the game's own type and the catalog's `kinds`, not
/// Arena, and scored, as a remake is not.
pub(super) fn report_of(
    me: &str,
    game: &Game,
    roles: &Roles,
    kinds: &QueueKinds,
) -> Option<(MatchSummary, MatchDetail)> {
    // A client's page of one player has that row stand for anyone's: not here.
    game.participant_of(me)?;
    let summary = analysis::match_summary(me, game, roles, kinds)?;
    let detail = analysis::match_detail(game, roles);
    let fits = detail.teams.len() == 2
        && detail.teams.iter().all(|team| !team.players.is_empty())
        && summary.kind == GameKind::Matched
        && ModeFamily::of(&detail.game_mode) != ModeFamily::Arena
        && !summary.line.remake
        && summary.line.score.is_some();
    fits.then_some((summary, detail))
}

/// One read of a report's scoreboard: the game and where it came from, the client's copy standing
/// in only where `copy` allows it by the time the server has failed. The connected client and its
/// shard's server are [`Connected`]'s; the tests use their own.
pub(super) trait Scoreboards {
    fn read(
        &self,
        game_id: i64,
        copy: ClientCopy,
    ) -> impl Future<Output = Result<(Arc<Game>, ScoreboardSource), CoreError>> + Send;
}

/// The scoreboard as History's reads it, for `me` on `client`.
struct Connected {
    service: Service,
    client: Client,
    me: String,
}

impl Scoreboards for Connected {
    async fn read(
        &self,
        game_id: i64,
        copy: ClientCopy,
    ) -> Result<(Arc<Game>, ScoreboardSource), CoreError> {
        self.service
            .scoreboard(&self.client, &self.me, game_id, copy, shard(&self.client))
            .await
    }
}

impl Service {
    /// The phase moved from `previous` to `phase` on `client`: the end screen starts the report of
    /// the game just ended, the next match, champ select and a game stop it.
    pub(super) fn follow_post_game(&self, client: &Client, previous: Phase, phase: Phase) {
        if stops(phase) {
            self.stop_post_game();
        } else if phase == Phase::EndOfGame && previous != Phase::EndOfGame {
            let scoreboards = Connected {
                service: self.clone(),
                client: client.clone(),
                me: lock(&client.live).me.clone(),
            };
            self.start_post_game(client, scoreboards);
        }
    }

    /// Starts the report of the game ended on `client`, its scoreboard read from `scoreboards`, in
    /// the background. With the switch off nothing is read, the client not asked.
    fn start_post_game(
        &self,
        client: &Client,
        scoreboards: impl Scoreboards + Send + Sync + 'static,
    ) {
        if !self.settings().general.post_game.enabled {
            return;
        }
        let (me, session) = {
            let live = lock(&client.live);
            (live.me.clone(), live.gameflow.clone())
        };
        let generation = lock(&self.inner.post_game).generation;
        let (service, client, started) = (self.clone(), client.clone(), Instant::now());
        self.spawn(async move {
            service
                .report_post_game(&client, &me, session, generation, started, scoreboards)
                .await;
        });
    }

    /// Stops the reads under way and takes the report away.
    pub(super) fn stop_post_game(&self) {
        let mut state = lock(&self.inner.post_game);
        state.generation = state.generation.wrapping_add(1);
        state.view = None;
    }

    /// 赛后战报: the report of the game just ended, once read; `None` before, and from the next
    /// match found, champ select or game on.
    pub fn post_game(&self) -> Option<PostGameView> {
        lock(&self.inner.post_game).view.clone()
    }

    /// QA: the report of game `game_id`, read as History's scoreboard reads it, made the current
    /// one and announced as if the game had just ended, so its window can be looked at without
    /// playing one. The shell offers it in a QA build alone (`qa_post_game`).
    pub async fn replay_post_game(&self, game_id: i64) -> Result<(), CoreError> {
        let client = self.client()?;
        let me = lock(&client.live).me.clone();
        self.scope_account(&me);
        let (game, source) = self
            .scoreboard(&client, &me, game_id, ClientCopy::Allowed, shard(&client))
            .await?;
        self.same_account(&client, &me)?;
        let view = post_game_view(&client, &me, &game, source)
            .ok_or_else(|| CoreError::Invalid("not a game the post-game report covers".into()))?;
        lock(&self.inner.post_game).view = Some(view);
        let _ = self.inner.events.send(Event::PostGame { game_id });
        Ok(())
    }

    /// Whether the reads of the report started at `generation` for `me` on `client` may go on: not
    /// stopped, the switch on, the same client and account.
    fn post_game_current(&self, client: &Client, me: &str, generation: u64) -> bool {
        lock(&self.inner.post_game).generation == generation
            && self.settings().general.post_game.enabled
            && self.same_account(client, me).is_ok()
    }

    /// Ends once the reads of the report started at `generation` for `me` on `client` may not go
    /// on ([`Self::post_game_current`]), looked at every [`STOP_CHECK`].
    async fn post_game_stopped(&self, client: &Client, me: &str, generation: u64) {
        loop {
            sleep(STOP_CHECK).await;
            if !self.post_game_current(client, me, generation) {
                return;
            }
        }
    }

    /// The report of the game in the gameflow `session` (read now when the connection has none
    /// yet), for `me` on `client`, the end screen having started at `started`: read from
    /// `scoreboards` at [`READS`]' turns until it comes or [`GIVE_UP`], and announced unless it
    /// was stopped meanwhile.
    async fn report_post_game(
        &self,
        client: &Client,
        me: &str,
        session: Option<GameflowSession>,
        generation: u64,
        started: Instant,
        scoreboards: impl Scoreboards,
    ) {
        let session = match session {
            Some(session) => Some(session),
            // A connection that starts on the end screen has not heard the session yet.
            None => client
                .lcu
                .get_optional::<GameflowSession>(GAMEFLOW)
                .await
                .ok()
                .flatten(),
        };
        let Some(data) = session.map(|session| session.game_data) else {
            debug!("post-game report: no gameflow session");
            return;
        };
        let game_id = data.game_id;
        {
            let mut state = lock(&self.inner.post_game);
            if state.generation != generation || game_id <= 0 || state.handled == Some(game_id) {
                return;
            }
            state.handled = Some(game_id);
        }
        let catalog = lock(&client.data).clone().unwrap_or_default();
        if !qualifies(&data, me, &catalog.kinds) {
            info!(
                game_id,
                queue_id = data.queue.id,
                "post-game report: not a game it covers"
            );
            return;
        }
        self.scope_account(me);
        let deadline = started + GIVE_UP;
        let mut reads = 0;
        let mut failure = None;
        let read = loop {
            let Some(at) = next_read(reads, started.elapsed()) else {
                break None;
            };
            sleep_until(started + at).await;
            if !self.post_game_current(client, me, generation) {
                debug!(game_id, reads, "post-game report: stopped");
                return;
            }
            reads += 1;
            let read = timeout_at(
                deadline,
                scoreboards.read(game_id, ClientCopy::After(started)),
            );
            let answer = tokio::select! {
                answer = read => answer,
                () = self.post_game_stopped(client, me, generation) => {
                    debug!(game_id, reads, "post-game report: stopped during a read");
                    return;
                }
            };
            match answer {
                Ok(Ok(read)) => break Some(read),
                Ok(Err(error)) => failure = Some(error.to_string()),
                Err(_) => break None,
            }
        };
        let Some((game, source)) = read else {
            info!(
                game_id,
                reads,
                error = failure.as_deref().unwrap_or("-"),
                "post-game report: no scoreboard in 60 s"
            );
            return;
        };
        info!(
            game_id,
            after_ms = started.elapsed().as_millis() as u64,
            source = match source {
                ScoreboardSource::Kept => "kept",
                ScoreboardSource::Server => "server",
                ScoreboardSource::Client | ScoreboardSource::StandIn => "client",
            },
            reads,
            "post-game report: scoreboard read"
        );
        if !self.post_game_current(client, me, generation) {
            debug!(game_id, "post-game report: stopped");
            return;
        }
        let Some(view) = post_game_view(client, me, &game, source) else {
            info!(game_id, "post-game report: not a game it covers");
            return;
        };
        {
            let mut state = lock(&self.inner.post_game);
            if state.generation != generation {
                return;
            }
            state.view = Some(view);
        }
        let _ = self.inner.events.send(Event::PostGame { game_id });
    }
}

/// The report of `game`, read from `source`, for `me` on `client`, scored with the catalog as it is
/// now; `None` for a game the report does not cover ([`report_of`]).
fn post_game_view(
    client: &Client,
    me: &str,
    game: &Game,
    source: ScoreboardSource,
) -> Option<PostGameView> {
    let catalog = lock(&client.data).clone().unwrap_or_default();
    let (summary, detail) = report_of(me, game, &catalog.roles, &catalog.kinds)?;
    Some(PostGameView {
        game: summary,
        detail,
        from_client: source == ScoreboardSource::StandIn,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use tokio::sync::broadcast;

    use super::*;
    use crate::{
        model::{GamePlayer, GameQueue},
        service::tests::{
            CLIENT_COPY, HEALER, connected, first_roles, fixture_text, healer_client,
            healing_entry, healing_game, quiet_client, server_stand_in, stand_in, stand_in_shard,
        },
    };

    fn s(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    /// The end screen's gameflow session of `game`, `me` on its first team.
    fn session_of(game: &Game, me: &str) -> GameflowSession {
        let player = |puuid: &str| GamePlayer {
            puuid: puuid.into(),
            ..GamePlayer::default()
        };
        GameflowSession {
            phase: "EndOfGame".into(),
            game_data: model::GameData {
                game_id: game.game_id,
                queue: GameQueue {
                    id: game.queue_id,
                    game_mode: game.game_mode.clone(),
                    map_id: 12,
                    is_ranked: false,
                },
                team_one: vec![player(me), player("mate")],
                team_two: vec![player("foe")],
                ..model::GameData::default()
            },
        }
    }

    /// A service connected to a client that never answers, on the end screen of `game` as
    /// [`HEALER`], the session heard: what the reads need besides the scoreboard.
    fn ended(dir: &tempfile::TempDir, game: &Game) -> (Service, Client) {
        let client = quiet_client(Phase::EndOfGame);
        {
            let mut live = lock(&client.live);
            live.me = HEALER.into();
            live.gameflow = Some(session_of(game, HEALER));
        }
        (connected(dir, client.clone()), client)
    }

    /// A stand-in for the reads, which keeps when each came (from `started`) and whether the
    /// client's copy could have stood in by the time the server failed: the server's copy from
    /// `server_from` on (never with `None`), else the client's wherever allowed while `client`.
    struct Fake {
        game: Arc<Game>,
        server_from: Option<Duration>,
        client: bool,
        started: Instant,
        reads: Arc<Mutex<Vec<(Duration, bool)>>>,
    }

    impl Fake {
        fn new(game: &Game, server_from: Option<Duration>, client: bool) -> Self {
            Self {
                game: Arc::new(game.clone()),
                server_from,
                client,
                started: Instant::now(),
                reads: Arc::default(),
            }
        }

        /// The reads so far, in whole seconds.
        fn seen(reads: &Mutex<Vec<(Duration, bool)>>) -> Vec<(u64, bool)> {
            lock(reads)
                .iter()
                .map(|(at, allowed)| (at.as_secs(), *allowed))
                .collect()
        }
    }

    impl Scoreboards for Fake {
        async fn read(
            &self,
            _: i64,
            copy: ClientCopy,
        ) -> Result<(Arc<Game>, ScoreboardSource), CoreError> {
            let at = self.started.elapsed();
            let allowed = copy.allows();
            lock(&self.reads).push((at, allowed));
            if self.server_from.is_some_and(|from| at >= from) {
                Ok((self.game.clone(), ScoreboardSource::Server))
            } else if allowed && self.client {
                Ok((self.game.clone(), ScoreboardSource::StandIn))
            } else {
                Err(CoreError::Unavailable(
                    "the match-history server is busy".into(),
                ))
            }
        }
    }

    /// The reads through `service`'s scoreboard, the shard's server at `base`.
    struct AtStandIn {
        service: Service,
        client: Client,
        base: &'static str,
    }

    impl Scoreboards for AtStandIn {
        async fn read(
            &self,
            game_id: i64,
            copy: ClientCopy,
        ) -> Result<(Arc<Game>, ScoreboardSource), CoreError> {
            let base = self.base;
            self.service
                .scoreboard(&self.client, HEALER, game_id, copy, async move {
                    Some(Ok(stand_in_shard(base)))
                })
                .await
        }
    }

    /// The games whose report was announced within `within`.
    async fn announced(events: &mut broadcast::Receiver<Event>, within: Duration) -> Vec<i64> {
        let mut games = Vec::new();
        let _ = tokio::time::timeout(within, async {
            loop {
                match events.recv().await {
                    Ok(Event::PostGame { game_id }) => games.push(game_id),
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
        })
        .await;
        games
    }

    /// The next game whose report is announced, within ten seconds.
    async fn next_report(events: &mut broadcast::Receiver<Event>) -> i64 {
        tokio::time::timeout(s(10), async {
            loop {
                match events.recv().await {
                    Ok(Event::PostGame { game_id }) => return game_id,
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(broadcast::error::RecvError::Closed) => panic!("the service went"),
                }
            }
        })
        .await
        .expect("a report announced")
    }

    /// The reports announced already, without waiting.
    fn announced_now(events: &mut broadcast::Receiver<Event>) -> usize {
        std::iter::from_fn(|| events.try_recv().ok())
            .filter(|event| matches!(event, Event::PostGame { .. }))
            .count()
    }

    #[test]
    fn post_game_qualifies() {
        let game = healing_game();
        let none = QueueKinds::new();
        let data = session_of(&game, HEALER).game_data;
        assert!(qualifies(&data, HEALER, &none), "Hextech ARAM, matched");
        for (mode, ranked) in [
            ("CLASSIC", true),
            ("CLASSIC", false),
            ("SWIFTPLAY", false),
            ("ARAM", false),
            ("KIWI", false),
            ("URF", false),
        ] {
            let mut data = data.clone();
            data.queue.game_mode = mode.into();
            data.queue.is_ranked = ranked;
            assert!(qualifies(&data, HEALER, &none), "{mode}, ranked {ranked}");
        }
        let mut arena = data.clone();
        arena.queue.game_mode = "CHERRY".into();
        assert!(
            !qualifies(&arena, HEALER, &none),
            "Arena: eight teams of two"
        );
        let mut swarm = data.clone();
        swarm.queue.game_mode = "STRAWBERRY".into();
        assert!(
            !qualifies(&swarm, HEALER, &none),
            "Swarm: one team against the computer's waves, though its queues are PvP"
        );
        let mut custom = data.clone();
        custom.is_custom_game = true;
        assert!(!qualifies(&custom, HEALER, &none), "a custom game");
        for kind in [GameKind::Custom, GameKind::Bots] {
            let kinds = QueueKinds::from([(data.queue.id, kind)]);
            assert!(!qualifies(&data, HEALER, &kinds), "the catalog's {kind:?}");
        }
        let matched = QueueKinds::from([(data.queue.id, GameKind::Matched)]);
        assert!(qualifies(&data, HEALER, &matched));
        assert!(
            !qualifies(&data, "PUUID-0099", &none),
            "watched, not played"
        );
        let mut unnamed = data.clone();
        unnamed.team_one.clear();
        unnamed.team_two.clear();
        assert!(
            qualifies(&unnamed, HEALER, &none),
            "a session without its teams: the scoreboard says who played"
        );
        assert!(!qualifies(&data, "", &none), "no player signed in");
        let mut no_id = data.clone();
        no_id.game_id = 0;
        assert!(!qualifies(&no_id, HEALER, &none), "no game");

        // The scoreboard read.
        let roles = first_roles();
        let (summary, detail) = report_of(HEALER, &game, &roles, &none).expect("the healer's game");
        assert_eq!(
            (summary.game_id, detail.game_id),
            (game.game_id, game.game_id)
        );
        assert_eq!(summary.line.puuid, HEALER);
        assert_eq!(detail.teams.len(), 2);
        assert!(summary.line.score.is_some());
        let mut one_team = game.clone();
        for participant in &mut one_team.participants {
            participant.team_id = 100;
        }
        one_team.teams.retain(|team| team.team_id == 100);
        assert!(
            report_of(HEALER, &one_team, &roles, &none).is_none(),
            "a mode of one team"
        );
        let mine = game.participant_of(HEALER).unwrap().team_id;
        let mut empty_side = game.clone();
        empty_side
            .participants
            .retain(|participant| participant.team_id == mine);
        assert_eq!(empty_side.teams.len(), 2);
        assert!(
            report_of(HEALER, &empty_side, &roles, &none).is_none(),
            "a mode of one team whose record lists a second team without players"
        );
        let mut remake = game.clone();
        remake.game_duration = 180;
        assert!(
            report_of(HEALER, &remake, &roles, &none).is_none(),
            "a remake is not scored"
        );
        let mut custom = game.clone();
        custom.game_type = "CUSTOM_GAME".into();
        assert!(
            report_of(HEALER, &custom, &roles, &none).is_none(),
            "custom"
        );
        let bots = QueueKinds::from([(game.queue_id, GameKind::Bots)]);
        assert!(
            report_of(HEALER, &game, &roles, &bots).is_none(),
            "against the computer"
        );
        let mut arena = game.clone();
        arena.game_mode = "CHERRY".into();
        assert!(report_of(HEALER, &arena, &roles, &none).is_none(), "Arena");
        assert!(
            report_of("PUUID-0099", &game, &roles, &none).is_none(),
            "not in the game"
        );
    }

    #[test]
    fn the_reads_come_at_0_3_8_15_25_and_40_s_the_clients_copy_from_20_s_and_none_from_60_s() {
        for (done, at) in [(0, 0), (1, 3), (2, 8), (3, 15), (4, 25), (5, 40)] {
            assert_eq!(next_read(done, Duration::ZERO), Some(s(at)), "read {done}");
            assert_eq!(next_read(done, s(at)), Some(s(at)), "read {done}, on time");
        }
        assert_eq!(
            next_read(4, s(35)),
            Some(s(35)),
            "the last read ran past this one's turn: it starts as that one ends"
        );
        assert_eq!(next_read(6, s(41)), None, "every turn taken");
        assert_eq!(next_read(5, s(60)), None, "60 s gone");
        assert_eq!(next_read(5, s(75)), None);
        assert!(!client_allowed(Duration::ZERO));
        assert!(!client_allowed(Duration::from_millis(19_999)));
        assert!(client_allowed(s(20)));
        assert!(client_allowed(s(40)));
    }

    #[tokio::test]
    async fn a_report_read_from_the_server_is_announced_once_and_its_scoreboard_kept() {
        let game = healing_game();
        let id = game.game_id;
        let (base, served) = server_stand_in(vec![(200, healing_entry())]);
        let games_path = format!("/lol-match-history/v1/games/{id}");
        let (credentials, asked) = stand_in(vec![(games_path, fixture_text(CLIENT_COPY))]);
        let client = healer_client(credentials);
        lock(&client.live).gameflow = Some(session_of(&game, HEALER));
        let dir = tempfile::tempdir().unwrap();
        let service = connected(&dir, client.clone());
        let mut events = service.subscribe();

        let scoreboards = AtStandIn {
            service: service.clone(),
            client: client.clone(),
            base,
        };
        service.start_post_game(&client, scoreboards);
        assert_eq!(next_report(&mut events).await, id);
        let report = service.post_game().expect("the report");
        assert!(!report.from_client);
        assert_eq!(report.game.game_id, id);
        assert_eq!(report.game.line.puuid, HEALER);
        assert!(report.game.line.score.is_some());
        assert_eq!(
            report.detail.teams.len(),
            2,
            "both teams, for the share card"
        );
        assert_eq!(
            *lock(&served),
            [format!(
                "GET /match-history-query/v1/products/lol/GZ100_{id}/SUMMARY"
            )]
        );
        assert!(lock(&asked).is_empty(), "nothing asked of the client");
        assert!(
            lock(&service.inner.history).game(HEALER, id).is_some(),
            "kept: History's scoreboard and share dialog read it from there"
        );
        assert_eq!(announced_now(&mut events), 0, "once");
    }

    #[tokio::test]
    async fn the_clients_copy_stands_in_only_once_allowed_and_is_not_kept() {
        let game = healing_game();
        let id = game.game_id;
        let games_path = format!("/lol-match-history/v1/games/{id}");
        let (credentials, asked) = stand_in(vec![(games_path.clone(), fixture_text(CLIENT_COPY))]);
        let client = healer_client(credentials);
        let dir = tempfile::tempdir().unwrap();
        let service = connected(&dir, client.clone());
        service.scope_account(HEALER);
        let refused = || async {
            Some(Err(CoreError::Unavailable(
                "the match-history server is busy".into(),
            )))
        };

        let early = service
            .scoreboard(
                &client,
                HEALER,
                id,
                ClientCopy::After(Instant::now()),
                refused(),
            )
            .await;
        assert!(matches!(early, Err(CoreError::Unavailable(_))), "{early:?}");
        assert!(
            lock(&asked).is_empty(),
            "the client is not asked before 20 s"
        );

        let (read, source) = service
            .scoreboard(&client, HEALER, id, ClientCopy::Allowed, refused())
            .await
            .unwrap();
        assert_eq!((read.game_id, source), (id, ScoreboardSource::StandIn));
        assert_eq!(*lock(&asked), [games_path]);
        assert!(
            lock(&service.inner.history).game(HEALER, id).is_none(),
            "not kept: the next look asks the server again"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_cannot_answer_gives_way_to_the_clients_copy_from_20_s() {
        let game = healing_game();
        let dir = tempfile::tempdir().unwrap();
        let (service, client) = ended(&dir, &game);
        let mut events = service.subscribe();
        let fake = Fake::new(&game, None, true);
        let reads = fake.reads.clone();

        service.start_post_game(&client, fake);
        assert_eq!(announced(&mut events, s(120)).await, [game.game_id]);
        assert_eq!(
            Fake::seen(&reads),
            [(0, false), (3, false), (8, false), (15, false), (25, true)],
            "the server alone until 20 s"
        );
        assert!(service.post_game().expect("the report").from_client);

        // The report stays in the lobby and the queue, and goes with the next match found.
        for phase in [Phase::Lobby, Phase::Matchmaking] {
            service.follow_post_game(&client, Phase::EndOfGame, phase);
            assert!(service.post_game().is_some(), "{phase:?}");
        }
        service.follow_post_game(&client, Phase::Matchmaking, Phase::ReadyCheck);
        assert_eq!(service.post_game(), None);
    }

    #[tokio::test(start_paused = true)]
    async fn the_server_answering_later_is_waited_for() {
        let game = healing_game();
        let dir = tempfile::tempdir().unwrap();
        let (service, client) = ended(&dir, &game);
        let mut events = service.subscribe();
        let fake = Fake::new(&game, Some(s(10)), true);
        let reads = fake.reads.clone();

        service.start_post_game(&client, fake);
        assert_eq!(announced(&mut events, s(120)).await, [game.game_id]);
        assert_eq!(
            Fake::seen(&reads),
            [(0, false), (3, false), (8, false), (15, false)]
        );
        assert!(!service.post_game().expect("the report").from_client);
    }

    #[tokio::test(start_paused = true)]
    async fn the_same_game_again_is_neither_read_nor_announced_again() {
        let game = healing_game();
        let dir = tempfile::tempdir().unwrap();
        let (service, client) = ended(&dir, &game);
        let mut events = service.subscribe();
        service.start_post_game(&client, Fake::new(&game, Some(Duration::ZERO), false));
        assert_eq!(announced(&mut events, s(120)).await, [game.game_id]);

        let again = Fake::new(&game, Some(Duration::ZERO), false);
        let reads = again.reads.clone();
        service.start_post_game(&client, again);
        assert_eq!(announced(&mut events, s(120)).await, Vec::<i64>::new());
        assert!(lock(&reads).is_empty(), "not read again");
    }

    #[tokio::test(start_paused = true)]
    async fn no_scoreboard_in_60_s_announces_nothing() {
        let game = healing_game();
        let dir = tempfile::tempdir().unwrap();
        let (service, client) = ended(&dir, &game);
        let mut events = service.subscribe();
        let fake = Fake::new(&game, None, false);
        let reads = fake.reads.clone();

        service.start_post_game(&client, fake);
        assert_eq!(announced(&mut events, s(120)).await, Vec::<i64>::new());
        let at: Vec<u64> = Fake::seen(&reads).iter().map(|(at, _)| *at).collect();
        assert_eq!(at, [0, 3, 8, 15, 25, 40]);
        assert_eq!(service.post_game(), None);
    }

    /// The ways the reads stop, by name ([`stop_reads`]).
    const STOPS: [&str; 4] = [
        "champ select",
        "the client gone",
        "another account",
        "switched off",
    ];

    /// Stops the reads for `service` on `client` the way `stop` names.
    fn stop_reads(service: &Service, client: &Client, stop: &str) {
        match stop {
            "champ select" => {
                service.follow_post_game(client, Phase::EndOfGame, Phase::ChampSelect);
            }
            "the client gone" => {
                *service
                    .inner
                    .client
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            }
            "another account" => lock(&client.live).me = "PUUID-0099".into(),
            "switched off" => {
                let mut settings = service.settings();
                settings.general.post_game.enabled = false;
                service.set_settings(settings).unwrap();
            }
            other => panic!("no such stop: {other}"),
        }
    }

    /// How many reads started, ran to their end, and went, whether they ended or were dropped.
    #[derive(Debug, Default, PartialEq, Eq)]
    struct UnderWay {
        started: usize,
        ended: usize,
        gone: usize,
    }

    /// Counts a read gone as it is dropped, at its end or before.
    struct Gone(Arc<Mutex<UnderWay>>);

    impl Drop for Gone {
        fn drop(&mut self) {
            lock(&self.0).gone += 1;
        }
    }

    /// A server that takes `takes` to refuse each read, as one trying again while busy does.
    struct Slow {
        takes: Duration,
        seen: Arc<Mutex<UnderWay>>,
    }

    impl Scoreboards for Slow {
        async fn read(
            &self,
            _: i64,
            _: ClientCopy,
        ) -> Result<(Arc<Game>, ScoreboardSource), CoreError> {
            lock(&self.seen).started += 1;
            let _gone = Gone(self.seen.clone());
            tokio::time::sleep(self.takes).await;
            lock(&self.seen).ended += 1;
            Err(CoreError::Unavailable(
                "the match-history server is busy".into(),
            ))
        }
    }

    /// The read under way when the reads stop is dropped, its requests with it: nothing asks the
    /// server, nor the client, on through champ select.
    #[tokio::test(start_paused = true)]
    async fn the_read_under_way_is_dropped_as_the_reads_stop() {
        let game = healing_game();
        for stop in STOPS {
            let dir = tempfile::tempdir().unwrap();
            let (service, client) = ended(&dir, &game);
            let mut events = service.subscribe();
            let slow = Slow {
                takes: s(30),
                seen: Arc::default(),
            };
            let seen = slow.seen.clone();
            service.start_post_game(&client, slow);
            tokio::time::sleep(s(5)).await;
            assert_eq!(
                *lock(&seen),
                UnderWay {
                    started: 1,
                    ..UnderWay::default()
                },
                "{stop}: the first read under way"
            );

            stop_reads(&service, &client, stop);
            tokio::time::sleep(s(1)).await;
            let dropped = UnderWay {
                started: 1,
                ended: 0,
                gone: 1,
            };
            assert_eq!(*lock(&seen), dropped, "{stop}: dropped within a second");
            assert_eq!(
                announced(&mut events, s(120)).await,
                Vec::<i64>::new(),
                "{stop}"
            );
            assert_eq!(*lock(&seen), dropped, "{stop}: no read after it");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn champ_select_the_client_gone_another_account_or_the_switch_off_stop_the_reads() {
        let game = healing_game();
        for stop in STOPS {
            let dir = tempfile::tempdir().unwrap();
            let (service, client) = ended(&dir, &game);
            let mut events = service.subscribe();
            // The server would answer the read at 15 s.
            let fake = Fake::new(&game, Some(s(10)), false);
            let reads = fake.reads.clone();
            service.start_post_game(&client, fake);
            tokio::time::sleep(s(5)).await;
            assert_eq!(lock(&reads).len(), 2, "{stop}: the reads at 0 s and 3 s");

            stop_reads(&service, &client, stop);
            assert_eq!(
                announced(&mut events, s(120)).await,
                Vec::<i64>::new(),
                "{stop}"
            );
            assert_eq!(lock(&reads).len(), 2, "{stop}: no read after it");
            assert_eq!(service.post_game(), None, "{stop}");
        }
    }

    #[tokio::test]
    async fn with_the_switch_off_nothing_is_asked_of_the_client() {
        // No session heard yet: a report would ask the client for it first.
        let (credentials, asked) = stand_in(vec![]);
        let client = healer_client(credentials);
        let dir = tempfile::tempdir().unwrap();
        let service = connected(&dir, client.clone());
        let mut settings = service.settings();
        settings.general.post_game.enabled = false;
        service.set_settings(settings.clone()).unwrap();

        service.follow_post_game(&client, Phase::PreEndOfGame, Phase::EndOfGame);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(lock(&asked).is_empty(), "{:?}", lock(&asked));

        // On, the same end screen asks for the session at once.
        settings.general.post_game.enabled = true;
        service.set_settings(settings).unwrap();
        service.follow_post_game(&client, Phase::PreEndOfGame, Phase::EndOfGame);
        tokio::time::timeout(s(10), async {
            while !lock(&asked).iter().any(|path| path == GAMEFLOW) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the session asked for");
    }

    /// winer started on the end screen, or connected to a client that came back to it: the first
    /// phase it sees starts the report, the session read from the client. On a shard without a
    /// server here the client's copy is the shard's own, kept as History keeps it.
    #[tokio::test]
    async fn the_end_screen_as_the_first_phase_seen_starts_the_report() {
        let game = healing_game();
        let id = game.game_id;
        let session = serde_json::json!({
            "phase": "EndOfGame",
            "gameData": {
                "gameId": id,
                "queue": {"id": game.queue_id, "gameMode": "KIWI"},
                "teamOne": [{"puuid": HEALER}],
                "teamTwo": [{"puuid": "PUUID-0099"}],
            },
        });
        let games_path = format!("/lol-match-history/v1/games/{id}");
        let (credentials, asked) = stand_in(vec![
            (GAMEFLOW.into(), session.to_string()),
            (games_path.clone(), fixture_text(CLIENT_COPY)),
        ]);
        let mut client = healer_client(credentials);
        client.platform_id = "NA1".into();
        let dir = tempfile::tempdir().unwrap();
        let service = connected(&dir, client.clone());
        let mut events = service.subscribe();

        // As a connection's first phase: from `None`.
        service.on_phase(&client, Phase::EndOfGame).await;
        assert_eq!(next_report(&mut events).await, id);
        let report = service.post_game().expect("the report");
        assert!(!report.from_client, "the shard's own copy here");
        assert!(lock(&service.inner.history).game(HEALER, id).is_some());
        let reads = |asked: &[String]| asked.iter().filter(|path| **path == games_path).count();
        assert_eq!(reads(&lock(&asked)), 1);

        // The end screen heard again, or once more after the lobby: nothing new.
        service.on_phase(&client, Phase::EndOfGame).await;
        service.on_phase(&client, Phase::Lobby).await;
        service.on_phase(&client, Phase::EndOfGame).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(announced_now(&mut events), 0);
        assert_eq!(reads(&lock(&asked)), 1, "not read again");
        assert!(
            service.post_game().is_some(),
            "still the report in the lobby"
        );
        service.on_phase(&client, Phase::ChampSelect).await;
        assert_eq!(service.post_game(), None, "gone with champ select");
    }

    #[tokio::test]
    async fn a_qa_replay_makes_any_game_the_report() {
        let game = healing_game();
        let id = game.game_id;
        let games_path = format!("/lol-match-history/v1/games/{id}");
        let (credentials, _) = stand_in(vec![(games_path, fixture_text(CLIENT_COPY))]);
        let mut client = healer_client(credentials);
        client.platform_id = "NA1".into();
        let dir = tempfile::tempdir().unwrap();
        let service = connected(&dir, client);
        let mut events = service.subscribe();

        service.replay_post_game(id).await.unwrap();
        assert_eq!(next_report(&mut events).await, id);
        assert_eq!(service.post_game().expect("the report").game.game_id, id);
    }
}
