//! The service's side of 玩家标记 (`crate::notes`, `settings::MarkSettings`): the alert when a
//! player the user marked comes into their match, the names kept current as players are met, and
//! the 玩家标记 page's list, clear, export and import.
//!
//! The alert names a marked player once a match: in champ select the user's teammates (those whose
//! identity the client hides too), once the game has loaded all ten, the enemies only with their
//! switch on. A player is counted the first time the alert covers their seat in the match, marked
//! or not: one the user marks during the match is not announced to them. A new match starts with
//! the lobby, a queue or another game id; a new connection to the same game (the client restarted
//! during it) tells no one again. The log and the notice carry counts alone: never a name, a
//! puuid, a tag or a note.

use std::collections::HashSet;

use tracing::warn;

use super::{Service, lock, now_ms};
use crate::{
    CoreError, export,
    live::{self, seat_name},
    notes::{NoteEntry, NoteError, NoteImport, NotesStatus},
    settings::MarkSettings,
    view::{
        ChampSelectView, GameView, LobbyMember, MarkedPlayer, NoticeKind, Phase, PlayerStats,
        RiotId, Seat,
    },
};

/// The players the alert has covered in the match under way (`Inner::marks_seen`), by puuid, with
/// the game's id once one is known. Kept by the service rather than the connection, so a client
/// restarted during the game tells no one again.
#[derive(Default)]
pub(super) struct SeenThisMatch {
    /// 0 while none is known: a custom champ select may give none.
    game_id: i64,
    puuids: HashSet<String>,
}

impl SeenThisMatch {
    /// The list for game `game_id`: another game than the one it holds starts it over, as a
    /// connection back only after the lobby went unseen finds. An id of 0 names no game.
    fn of(&mut self, game_id: i64) -> &mut HashSet<String> {
        if game_id != 0 {
            if self.game_id != 0 && self.game_id != game_id {
                self.puuids.clear();
            }
            self.game_id = game_id;
        }
        &mut self.puuids
    }
}

impl Service {
    /// The marked teammates of champ select whom the alert names, into `view`, and the notice for
    /// those the match has not covered yet.
    pub(super) fn mark_champ_select(&self, view: &mut ChampSelectView, rule: &MarkSettings) {
        view.marked = live::marked(&view.my_team, true, rule);
        let covered: Vec<&str> = view
            .my_team
            .iter()
            .filter(|seat| !seat.is_self)
            .filter_map(|seat| seat.puuid.as_deref())
            .collect();
        self.tell_marked(rule, view.game_id, &covered, &view.marked);
    }

    /// The marked players of the loaded game whom the alert names, into `view`: the user's team,
    /// and the enemies with their switch on. Only while it runs (`playing`): none after it.
    pub(super) fn mark_game(&self, view: &mut GameView, rule: &MarkSettings, playing: bool) {
        view.marked = Vec::new();
        if !playing {
            return;
        }
        let mine = view
            .teams
            .iter()
            .position(|team| team.iter().any(|seat| seat.is_self));
        let mut covered = Vec::new();
        for (index, team) in view.teams.iter().enumerate() {
            let ally = Some(index) == mine;
            if !ally && !rule.enemies {
                continue;
            }
            view.marked.extend(live::marked(team, ally, rule));
            covered.extend(
                team.iter()
                    .filter(|seat| !seat.is_self)
                    .filter_map(|seat| seat.puuid.as_deref()),
            );
        }
        self.tell_marked(rule, view.game_id, &covered, &view.marked);
    }

    /// Counts the seats of `covered` the match (game `game_id`) sees for the first time, and tells of the marked
    /// ones among them (`marked`), in one notice.
    fn tell_marked(
        &self,
        rule: &MarkSettings,
        game_id: i64,
        covered: &[&str],
        marked: &[MarkedPlayer],
    ) {
        if !rule.alert {
            return;
        }
        let (mut allies, mut enemies) = (0, 0);
        {
            let mut seen = lock(&self.inner.marks_seen);
            let seen = seen.of(game_id);
            for &puuid in covered {
                if !seen.insert(puuid.to_owned()) {
                    continue;
                }
                match marked.iter().find(|player| player.puuid == puuid) {
                    Some(player) if player.ally => allies += 1,
                    Some(_) => enemies += 1,
                    None => {}
                }
            }
        }
        if allies + enemies > 0 {
            self.notice(NoticeKind::MarkedPlayers { allies, enemies });
        }
    }

    /// The match is over once the client is back in the lobby, or queues again (a dodge): who it
    /// covered is forgotten.
    pub(super) fn forget_marked(&self, phase: Phase) {
        if matches!(
            phase,
            Phase::None
                | Phase::Lobby
                | Phase::Matchmaking
                | Phase::ReadyCheck
                | Phase::CheckedIntoTournament
        ) {
            *lock(&self.inner.marks_seen) = SeenThisMatch::default();
        }
    }

    /// The user's notes on the seated players, each marked player's name first made the one their
    /// seat shows now.
    pub(super) fn attach_notes<'a>(&self, seats: impl Iterator<Item = &'a mut Seat>) {
        let seats: Vec<&mut Seat> = seats.collect();
        self.rename_marked(
            seats
                .iter()
                .filter_map(|seat| Some((seat.puuid.as_deref()?, seat_name(seat)?))),
        );
        for seat in seats {
            seat.note = seat
                .puuid
                .as_deref()
                .and_then(|puuid| self.inner.notes.get(puuid));
        }
    }

    /// The lobby's notes, as [`Self::attach_notes`] gives seats theirs.
    pub(super) fn attach_lobby_notes(&self, members: &mut [LobbyMember]) {
        self.rename_marked(members.iter().filter_map(|member| {
            let name = member.name.as_ref().or(match &member.stats {
                PlayerStats::Ready(summary) => summary.name.as_ref(),
                _ => None,
            })?;
            Some((member.puuid.as_str(), name))
        }));
        for member in members {
            member.note = self.inner.notes.get(&member.puuid);
        }
    }

    /// Takes the names players were met under for their notes, and saves the file off the runtime
    /// once something changed: a few writes a match at most, as names come.
    fn rename_marked<'a>(&self, seen: impl Iterator<Item = (&'a str, &'a RiotId)>) {
        if !self.inner.notes.rename(seen) {
            return;
        }
        let service = self.clone();
        self.inner.runtime.spawn_blocking(move || {
            if let Err(error) = service.inner.notes.save() {
                warn!(%error, "a marked player's new name was not saved");
            }
        });
    }

    // ---- The 玩家标记 page ----

    pub fn player_notes_status(&self) -> NotesStatus {
        self.inner.notes.status()
    }

    /// Removes every note, the views drawn again; returns how many there were. Writes a file.
    pub fn clear_player_notes(&self) -> Result<u32, CoreError> {
        let cleared = self.inner.notes.clear()?;
        if cleared > 0 {
            self.redraw();
        }
        Ok(cleared as u32)
    }

    /// Every note as a file to keep, and how many it holds; the shell writes it.
    pub fn export_player_notes(&self) -> (u32, String) {
        let (count, text) = self.inner.notes.export(now_ms());
        (count as u32, text)
    }

    /// Merges a file the user picked (an export, or another PC's `notes.json`) into the notes: the
    /// newer note of each player wins, none is removed. Writes a file.
    pub fn import_player_notes(&self, text: &str) -> Result<NoteImport, CoreError> {
        if text.len() > export::MAX_EXPORT_BYTES {
            return Err(CoreError::Invalid(NoteError::NotNotes.to_string()));
        }
        let report = self
            .inner
            .notes
            .import(text, now_ms())
            .map_err(note_error)?;
        if report.added + report.updated > 0 {
            self.redraw();
        }
        Ok(report)
    }

    pub fn player_notes(&self) -> Vec<NoteEntry> {
        self.inner.notes.list()
    }
}

pub(super) fn note_error(error: NoteError) -> CoreError {
    match error {
        NoteError::Io(error) => CoreError::Io(error),
        other => CoreError::Invalid(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;
    use tokio::{runtime::Handle, sync::broadcast};

    use super::*;
    use crate::{
        model::{ChampSelectSession, GameflowSession},
        notes::NoteTag,
        service::{Client, Fetched, PlayerEntry, PlayerRecord, tests::quiet_client},
        view::{Event, Patch},
    };

    fn service(dir: &tempfile::TempDir) -> Service {
        Service::new(dir.path().join("settings.json"), Handle::current())
    }

    /// `client` as the service's connection, so a saved note or setting draws the views again.
    fn connect(service: &Service, client: &Client) {
        *service
            .inner
            .client
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(client.clone());
    }

    fn mark(service: &Service, puuid: &str, tag: Option<NoteTag>, text: &str) {
        service
            .set_player_note(puuid, tag, text, RiotId::new("Saved", "1"))
            .unwrap();
    }

    /// The marked players' notices sent so far.
    fn told(events: &mut broadcast::Receiver<Event>) -> Vec<(u32, u32)> {
        let mut told = Vec::new();
        while let Ok(event) = events.try_recv() {
            if let Event::Notice(notice) = event
                && let NoticeKind::MarkedPlayers { allies, enemies } = notice.kind
            {
                told.push((allies, enemies));
            }
        }
        told
    }

    /// Ranked champ select: me, a teammate the client names, one whose identity it hides
    /// (`obfuscatedPuuid`, which reverses to `hidden`'s puuid), and an unmarked one.
    fn champ_select(hidden_obfuscated: &str) -> ChampSelectSession {
        serde_json::from_value(json!({
            "gameId": 7, "queueId": 420, "localPlayerCellId": 0,
            "myTeam": [
                {"cellId": 0, "puuid": "me", "gameName": "Me", "tagLine": "1"},
                {"cellId": 1, "puuid": "ace", "gameName": "Ace", "tagLine": "2", "championId": 103},
                {"cellId": 2, "puuid": "", "obfuscatedPuuid": hidden_obfuscated,
                    "nameVisibilityType": "HIDDEN", "championPickIntent": 64},
                {"cellId": 3, "puuid": "plain", "gameName": "Plain", "tagLine": "3"}
            ],
            "theirTeam": [{"cellId": 5, "puuid": "foe", "gameName": "Foe", "tagLine": "4"}]
        }))
        .unwrap()
    }

    /// `puuid` masked as Tencent's anonymous champ select masks it (`live::stats_puuid` reverses
    /// it).
    fn obfuscated(puuid: &str) -> String {
        const MASK: [u8; 16] = [
            0x81, 0x70, 0x76, 0xa9, 0xf4, 0x51, 0x50, 0x9b, 0x95, 0x98, 0x68, 0x13, 0xce, 0x91,
            0x17, 0xe7,
        ];
        let hex: String = puuid.chars().filter(|c| *c != '-').collect();
        let bytes: Vec<String> = (0..16)
            .map(|index| {
                let byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).unwrap();
                format!("{:02x}", byte ^ MASK[index])
            })
            .collect();
        let joined = bytes.concat();
        format!(
            "{}-{}-{}-{}-{}",
            &joined[0..8],
            &joined[8..12],
            &joined[12..16],
            &joined[16..20],
            &joined[20..32]
        )
    }

    fn game(teams: serde_json::Value) -> GameflowSession {
        serde_json::from_value(json!({
            "phase": "InProgress",
            "gameData": {
                "gameId": 7, "queue": {"id": 420, "gameMode": "CLASSIC", "isRanked": true},
                "teamOne": teams[0], "teamTwo": teams[1]
            }
        }))
        .unwrap()
    }

    const HIDDEN: &str = "0a1b2c3d-4e5f-6a7b-8c9d-0e1f2a3b4c5d";

    #[tokio::test]
    async fn champ_select_names_marked_teammates_hidden_ones_too_once_a_match_and_never_an_enemy() {
        let dir = tempfile::tempdir().unwrap();
        let service = service(&dir);
        mark(&service, "ace", Some(NoteTag::Ace), "上分好队友");
        mark(&service, HIDDEN, Some(NoteTag::Weak), "");
        mark(&service, "foe", Some(NoteTag::Toxic), "");
        mark(&service, "me", Some(NoteTag::Troll), "");
        let client = quiet_client(Phase::ChampSelect);
        connect(&service, &client);
        let mut events = service.subscribe();
        service.on_champ_select(&client, Some(champ_select(&obfuscated(HIDDEN))));

        let view = service.snapshot().champ_select.expect("champ select");
        assert_eq!(
            view.marked,
            [
                MarkedPlayer {
                    puuid: "ace".into(),
                    name: RiotId::new("Ace", "2"),
                    tag: NoteTag::Ace,
                    text: "上分好队友".into(),
                    ally: true,
                    place: 2,
                    champion_id: 103,
                },
                MarkedPlayer {
                    puuid: HIDDEN.into(),
                    name: RiotId::new("Saved", "1"),
                    tag: NoteTag::Weak,
                    text: String::new(),
                    ally: true,
                    place: 3,
                    champion_id: 64,
                },
            ],
            "the user and the enemy left out; the hidden teammate under the saved name"
        );
        assert_eq!(
            view.my_team[2].note.as_ref().map(|note| note.tag),
            Some(Some(NoteTag::Weak)),
            "the hidden seat carries its mark to the plugin like any other"
        );
        assert_eq!(told(&mut events), [(2, 0)]);
        service.render(&client);
        service.on_champ_select(&client, Some(champ_select(&obfuscated(HIDDEN))));
        assert!(told(&mut events).is_empty(), "once a match");

        // Marked during the match: shown, never announced.
        mark(&service, "plain", Some(NoteTag::Toxic), "");
        let view = service.snapshot().champ_select.unwrap();
        assert_eq!(view.marked.len(), 3);
        assert!(told(&mut events).is_empty());
    }

    #[tokio::test]
    async fn the_game_names_the_team_and_the_enemies_only_with_their_switch_and_only_while_it_runs()
    {
        let dir = tempfile::tempdir().unwrap();
        let service = service(&dir);
        mark(&service, "mate", Some(NoteTag::Reliable), "");
        mark(&service, "foe", Some(NoteTag::Toxic), "抢龙");
        mark(&service, "noted", None, "只有备注");
        let client = quiet_client(Phase::InProgress);
        connect(&service, &client);
        let teams = json!([
            [
                {"puuid": "me", "championId": 1, "gameName": "Me", "tagLine": "1"},
                {"puuid": "mate", "championId": 2, "gameName": "Mate", "tagLine": "2"},
                {"puuid": "noted", "championId": 5, "gameName": "Noted", "tagLine": "5"}
            ],
            [
                {"puuid": "other", "championId": 3, "gameName": "Other", "tagLine": "3"},
                {"puuid": "foe", "championId": 4, "gameName": "Foe", "tagLine": "4"}
            ]
        ]);
        lock(&client.live).gameflow = Some(game(teams.clone()));
        let mut events = service.subscribe();
        service.patch(Patch::Phase(Phase::InProgress));
        service.render(&client);
        let marked = |service: &Service| {
            service
                .snapshot()
                .game
                .unwrap()
                .marked
                .iter()
                .map(|player| (player.puuid.clone(), player.ally, player.place))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            marked(&service),
            [("mate".into(), true, 2)],
            "the enemy waits for the switch; text alone never alerts"
        );
        assert_eq!(told(&mut events), [(1, 0)]);

        let mut settings = service.settings();
        settings.marks.enemies = true;
        service.set_settings(settings).unwrap();
        assert_eq!(
            marked(&service),
            [("mate".into(), true, 2), ("foe".into(), false, 2)]
        );
        assert_eq!(
            told(&mut events),
            [(0, 1)],
            "switched on during the game: the enemy now, the teammate not again"
        );

        // After the game the view stays, the list goes.
        lock(&client.live).phase = Phase::EndOfGame;
        service.render(&client);
        assert!(marked(&service).is_empty());

        // The next match tells again.
        service.forget_marked(Phase::Lobby);
        lock(&client.live).phase = Phase::InProgress;
        service.render(&client);
        assert_eq!(told(&mut events), [(1, 1)]);
    }

    #[tokio::test]
    async fn champ_select_and_its_game_are_one_match_and_the_rule_decides_what_alerts() {
        let dir = tempfile::tempdir().unwrap();
        let service = service(&dir);
        mark(&service, "ace", Some(NoteTag::Ace), "");
        mark(&service, "plain", Some(NoteTag::Weak), "");
        let mut settings = service.settings();
        settings.marks.alert_tags.weak = false;
        service.set_settings(settings).unwrap();
        let client = quiet_client(Phase::ChampSelect);
        connect(&service, &client);
        let mut events = service.subscribe();
        service.on_champ_select(&client, Some(champ_select(&obfuscated(HIDDEN))));
        assert_eq!(told(&mut events), [(1, 0)], "带不动 is switched off");
        assert_eq!(service.snapshot().champ_select.unwrap().marked.len(), 1);

        // The game loads: the teammate told in champ select is not told again.
        service.on_champ_select(&client, None);
        lock(&client.live).phase = Phase::GameStart;
        lock(&client.live).gameflow = Some(game(json!([
            [
                {"puuid": "me", "championId": 1, "gameName": "Me", "tagLine": "1"},
                {"puuid": "ace", "championId": 103, "gameName": "Ace", "tagLine": "2"},
                {"puuid": "plain", "championId": 7, "gameName": "Plain", "tagLine": "3"}
            ],
            []
        ])));
        service.render(&client);
        assert_eq!(service.snapshot().game.unwrap().marked.len(), 1);
        assert!(told(&mut events).is_empty());

        // The alert off: nothing named, nothing told.
        let mut settings = service.settings();
        settings.marks.alert = false;
        service.set_settings(settings).unwrap();
        service.forget_marked(Phase::Lobby);
        service.render(&client);
        assert!(service.snapshot().game.unwrap().marked.is_empty());
        assert!(told(&mut events).is_empty());
        assert_eq!(
            service.snapshot().game.unwrap().teams[0][1]
                .note
                .as_ref()
                .and_then(|note| note.tag),
            Some(NoteTag::Ace),
            "the marks still show"
        );
    }

    #[tokio::test]
    async fn a_new_connection_in_the_same_game_tells_no_one_again_and_the_next_game_does() {
        let dir = tempfile::tempdir().unwrap();
        let service = service(&dir);
        mark(&service, "mate", Some(NoteTag::Reliable), "");
        let teams = json!([
            [
                {"puuid": "me", "championId": 1, "gameName": "Me", "tagLine": "1"},
                {"puuid": "mate", "championId": 2, "gameName": "Mate", "tagLine": "2"}
            ],
            []
        ]);
        let in_game = |game_id: i64| {
            let client = quiet_client(Phase::InProgress);
            connect(&service, &client);
            let mut session = game(teams.clone());
            session.game_data.game_id = game_id;
            lock(&client.live).gameflow = Some(session);
            client
        };
        let mut events = service.subscribe();
        service.patch(Patch::Phase(Phase::InProgress));
        service.render(&in_game(7));
        assert_eq!(told(&mut events), [(1, 0)]);

        // The client restarts during the game, and winer connects to it again.
        service.render(&in_game(7));
        assert!(told(&mut events).is_empty(), "the same game");

        // Connected again only in the next game, its lobby unseen: that game tells again.
        service.render(&in_game(8));
        assert_eq!(told(&mut events), [(1, 0)]);
    }

    #[tokio::test]
    async fn a_marked_player_met_under_a_new_name_is_kept_under_it_and_nothing_else_changes() {
        let dir = tempfile::tempdir().unwrap();
        let service = service(&dir);
        mark(&service, "ace", Some(NoteTag::Ace), "x");
        mark(&service, HIDDEN, Some(NoteTag::Weak), "");
        let before = service.inner.notes.get("ace").unwrap();
        let client = quiet_client(Phase::ChampSelect);
        service.on_champ_select(&client, Some(champ_select(&obfuscated(HIDDEN))));
        // The hidden teammate's record, once it has come, names them; the seat does not.
        lock(&service.inner.players).insert(
            HIDDEN.into(),
            PlayerEntry::Ready(
                Arc::new(PlayerRecord {
                    as_of: None,
                    summoner: crate::model::Summoner {
                        puuid: HIDDEN.into(),
                        game_name: "Hidden".into(),
                        tag_line: "7".into(),
                        ..crate::model::Summoner::default()
                    },
                    ranked: None,
                    games: Vec::new(),
                    focus: None,
                    complete: true,
                }),
                Some(Fetched::at(std::time::Instant::now())),
            ),
        );
        service.render(&client);
        let ace = service.inner.notes.get("ace").unwrap();
        assert_eq!(ace.name, RiotId::new("Ace", "2"));
        assert_eq!(
            (ace.tag, ace.text.as_str(), ace.updated_at),
            (before.tag, "x", before.updated_at)
        );
        assert_eq!(
            service.inner.notes.get(HIDDEN).unwrap().name,
            RiotId::new("Hidden", "7")
        );
        let view = service.snapshot().champ_select.unwrap();
        assert_eq!(
            view.my_team[1].note.as_ref().unwrap().name,
            RiotId::new("Ace", "2"),
            "the view has the new name already"
        );
        assert_eq!(
            view.marked[1].name,
            RiotId::new("Hidden", "7"),
            "the record's name for a seat with none"
        );
        assert_eq!(
            service.inner.notes.get("plain"),
            None,
            "nobody unmarked gets a note"
        );
        // Saved off the runtime.
        let path = dir.path().join("notes.json");
        tokio::time::timeout(std::time::Duration::from_secs(10), async {
            while !std::fs::read_to_string(&path).unwrap().contains("Hidden") {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the new names reach the file");
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(
            !saved.contains("Saved"),
            "the former names are gone: {saved}"
        );
    }

    #[tokio::test]
    async fn the_page_clears_exports_and_imports_without_a_client() {
        let dir = tempfile::tempdir().unwrap();
        let service = service(&dir);
        mark(&service, "a", Some(NoteTag::Ace), "大神");
        mark(&service, "b", None, "只有备注");
        let status = service.player_notes_status();
        assert_eq!((status.count, status.limit), (2, 5000));
        let (count, file) = service.export_player_notes();
        assert_eq!(count, 2);
        assert_eq!(service.clear_player_notes().unwrap(), 2);
        assert!(service.player_notes().is_empty());
        let report = service.import_player_notes(&file).unwrap();
        assert_eq!((report.added, report.updated), (2, 0));
        assert_eq!(service.player_notes().len(), 2);
        assert!(matches!(
            service.import_player_notes("{\"general\": {}}"),
            Err(CoreError::Invalid(_))
        ));
        let huge = " ".repeat(export::MAX_EXPORT_BYTES + 1);
        assert!(matches!(
            service.import_player_notes(&huge),
            Err(CoreError::Invalid(_))
        ));
    }
}
