//! Champ select and the running game, as the window and the plugin draw them.

use std::collections::HashMap;

use crate::{
    analysis, automation,
    callout::{self, Ranking},
    model::{ChampSelectPlayer, ChampSelectSession, GamePlayer, GameflowSession, Lobby},
    rating,
    settings::MarkSettings,
    view::{
        CareerLookup, ChampSelectView, GameView, LanePreference, LobbyMember, LobbyView,
        MarkedPlayer, Mastery, Phase, PlayerStats, Position, RiotId, Seat, SeatRating, Side,
        TimerView,
    },
};

/// Fills in each seat's champion stats and ranked record from its player's summary, once that has
/// arrived (`analysis::pick_stats`, `analysis::ranked_record`). `mastery` is a player's mastery of a
/// champion as known now; `record` the ranked queue the game shows records of. A seat whose stats
/// have not arrived, or are hidden, gets neither.
pub fn attach_picks<'a>(
    seats: impl Iterator<Item = &'a mut Seat>,
    mastery: impl Fn(&str, i64) -> Option<Mastery>,
    record: Option<analysis::RecordQueue>,
) {
    for seat in seats {
        let (pick, ranked_record) = match &seat.stats {
            PlayerStats::Ready(summary) => (
                analysis::pick_stats(
                    &summary.recent,
                    seat.champion_id,
                    mastery(&summary.puuid, seat.champion_id),
                ),
                record.and_then(|queue| analysis::ranked_record(&summary.ranked, queue)),
            ),
            _ => (None, None),
        };
        seat.pick = pick;
        seat.ranked_record = ranked_record;
    }
}

/// Gives each seat what WeGame records of its player's champion, as `career` knows it now (the
/// experimental source, `crate::wegame`); a seat without a player gets nothing.
pub fn attach_careers<'a>(
    seats: impl Iterator<Item = &'a mut Seat>,
    career: impl Fn(&str, i64) -> Option<CareerLookup>,
) {
    for seat in seats {
        seat.career = seat
            .puuid
            .as_deref()
            .and_then(|puuid| career(puuid, seat.champion_id));
    }
}

// ---- 玩家标记: who the alert names ----

/// The marked players of one team as drawn (`seats`, their notes attached) whom the alert names
/// under `rule`: those with a tag it covers, the user left out; none while it is off. `ally`: the
/// team is the user's. A seat whose identity the client hides counts as any other (the owner's
/// choice, 2026-12-16).
pub fn marked(seats: &[Seat], ally: bool, rule: &MarkSettings) -> Vec<MarkedPlayer> {
    if !rule.alert {
        return Vec::new();
    }
    seats
        .iter()
        .enumerate()
        .filter(|(_, seat)| !seat.is_self)
        .filter_map(|(index, seat)| {
            let puuid = seat.puuid.clone()?;
            let note = seat.note.as_ref()?;
            let tag = note.tag.filter(|&tag| rule.alert_tags.covers(tag))?;
            Some(MarkedPlayer {
                puuid,
                name: seat_name(seat).cloned().or_else(|| note.name.clone()),
                tag,
                text: note.text.clone(),
                ally,
                place: u8::try_from(index + 1).unwrap_or(u8::MAX),
                champion_id: seat.champion_id,
            })
        })
        .collect()
}

/// The Riot ID a seat's player goes by now: the seat's own, else their record's (a seat whose
/// identity the client hides has only that).
pub fn seat_name(seat: &Seat) -> Option<&RiotId> {
    seat.name.as_ref().or(match &seat.stats {
        PlayerStats::Ready(summary) => summary.name.as_ref(),
        _ => None,
    })
}

/// Modes not played between a blue and a red side: Arena's pairs and Swarm's co-op.
const SIDELESS_MODES: [&str; 2] = ["CHERRY", "STRAWBERRY"];

/// Whether `mode` (`CLASSIC`, `ARAM`, `KIWI`, …) is played between a blue and a red side. An unknown
/// mode is taken to be.
pub fn has_sides(mode: &str) -> bool {
    !SIDELESS_MODES
        .iter()
        .any(|sideless| mode.eq_ignore_ascii_case(sideless))
}

fn side(team: i64) -> Option<Side> {
    match team {
        1 => Some(Side::Blue),
        2 => Some(Side::Red),
        _ => None,
    }
}

/// The puuids whose stats a champ select view needs, local player included.
pub fn champ_select_puuids(session: &ChampSelectSession) -> Vec<String> {
    session
        .my_team
        .iter()
        .chain(&session.their_team)
        .filter_map(stats_puuid)
        .collect()
}

pub fn game_puuids(session: &GameflowSession) -> Vec<String> {
    let data = &session.game_data;
    data.team_one
        .iter()
        .chain(&data.team_two)
        .map(|player| player.puuid.clone())
        .filter(|puuid| !puuid.is_empty())
        .collect()
}

/// Tencent's anonymous champ select XORs the PUUID's sixteen bytes with this fixed mask. The
/// construction is the one in Sona's `deobfuscateChampSelectPuuid` (WJZ-P/sona, 69dc21e).
const CHAMP_SELECT_PUUID_MASK: [u8; 16] = [
    0x81, 0x70, 0x76, 0xa9, 0xf4, 0x51, 0x50, 0x9b, 0x95, 0x98, 0x68, 0x13, 0xce, 0x91, 0x17, 0xe7,
];
const HEX: &[u8; 16] = b"0123456789abcdef";

/// The identity whose stats a champ select seat can query. Anonymous seats carry no plain PUUID,
/// but their obfuscated one reverses with the same XOR; a malformed one stays hidden.
fn stats_puuid(player: &ChampSelectPlayer) -> Option<String> {
    if !player.puuid.is_empty() {
        return Some(player.puuid.clone());
    }
    player
        .name_visibility_type
        .eq_ignore_ascii_case("HIDDEN")
        .then(|| deobfuscate_champ_select_puuid(&player.obfuscated_puuid))
        .flatten()
}

fn deobfuscate_champ_select_puuid(obfuscated: &str) -> Option<String> {
    let normalized = obfuscated.trim();
    let bytes = normalized.as_bytes();
    if normalized.len() != 36
        || bytes.iter().enumerate().any(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte != b'-'
            } else {
                !byte.is_ascii_hexdigit()
            }
        })
    {
        return None;
    }

    let source = normalized.replace('-', "");
    let mut puuid = String::with_capacity(36);
    for (index, mask) in CHAMP_SELECT_PUUID_MASK.into_iter().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            puuid.push('-');
        }
        let source = u8::from_str_radix(&source[index * 2..index * 2 + 2], 16).ok()?;
        let decoded = source ^ mask;
        puuid.push(HEX[usize::from(decoded >> 4)] as char);
        puuid.push(HEX[usize::from(decoded & 0x0f)] as char);
    }
    Some(puuid)
}

/// Rates every seat of one team by recent form: a grade of its own where the ranking is absolute,
/// otherwise the team split into as many tiers as there are names, best first.
fn rate(seats: &mut [Seat], ranking: &Ranking, game_id: i64) {
    let names = &ranking.names;
    if names.is_empty() {
        return;
    }
    let scores: Vec<Option<f64>> = seats
        .iter()
        .map(|seat| match &seat.stats {
            PlayerStats::Ready(summary) => rating::form_score(&summary.recent),
            _ => None,
        })
        .collect();
    let tiers = if ranking.absolute {
        scores
            .iter()
            .map(|score| score.map(|score| rating::grade(score, &rating::FORM_GRADES)))
            .collect()
    } else {
        rating::tiers(&scores, names.len())
    };
    let count = names.len() as u8;
    for ((seat, score), tier) in seats.iter_mut().zip(&scores).zip(tiers) {
        let tier = tier.map(|tier| tier.min(count - 1));
        let grade = ranking.absolute.then_some(tier).flatten();
        // The title leans the way its tier does.
        let title = match (&seat.stats, tier) {
            (PlayerStats::Ready(summary), Some(tier)) if ranking.titles => {
                rating::form_title(&summary.recent, rating::lean(tier, count, grade))
                    .map(|title| callout::title_name(title, ranking.language).to_owned())
            }
            _ => None,
        };
        let puuid = seat.puuid.clone().unwrap_or_default();
        seat.rating = score.zip(tier).map(|(score, tier)| SeatRating {
            score,
            tier,
            tiers: count,
            label: names[usize::from(tier)].clone(),
            grade,
            title,
            quip: ranking.quip(tier, &puuid, game_id),
        });
    }
}

/// The champ select as drawn, for a queue of `mode`. `callout` is left empty: its lines need the
/// catalog and settings.
pub fn champ_select_view(
    session: &ChampSelectSession,
    stats: impl Fn(&str) -> PlayerStats,
    ranking: &Ranking,
    mode: &str,
) -> ChampSelectView {
    let seat = |player: &ChampSelectPlayer| {
        let puuid = stats_puuid(player);
        let champion_id = if player.champion_id > 0 {
            player.champion_id
        } else {
            player.champion_pick_intent
        };
        Seat {
            stats: puuid.as_deref().map_or(PlayerStats::Hidden, &stats),
            name: puuid
                .as_ref()
                .and_then(|_| RiotId::new(&player.game_name, &player.tag_line)),
            puuid,
            champion_id,
            intent: player.champion_id == 0 && player.champion_pick_intent > 0,
            position: Position::parse(&player.assigned_position),
            spells: [player.spell1_id, player.spell2_id],
            is_self: player.cell_id == session.local_player_cell_id,
            premade: None,
            premade_inferred: false,
            autofilled: false,
            note: None,
            rating: None,
            cell_id: Some(player.cell_id),
            pick: None,
            ranked_record: None,
            career: None,
        }
    };
    let mut my_team: Vec<&ChampSelectPlayer> = session.my_team.iter().collect();
    my_team.sort_by_key(|player| player.cell_id);
    let mut their_team: Vec<&ChampSelectPlayer> = session.their_team.iter().collect();
    their_team.sort_by_key(|player| player.cell_id);

    let timer = &session.timer;
    let ends_at = if timer.is_infinite || timer.internal_now_in_epoch_ms == 0 {
        0
    } else {
        timer.internal_now_in_epoch_ms + timer.adjusted_time_left_in_phase.max(0)
    };

    let mut my_team: Vec<Seat> = my_team.into_iter().map(seat).collect();
    let mut their_team: Vec<Seat> = their_team.into_iter().map(seat).collect();
    rate(&mut my_team, ranking, session.game_id);
    rate(&mut their_team, ranking, session.game_id);

    ChampSelectView {
        game_id: session.game_id,
        queue_id: session.queue_id,
        timer: TimerView {
            phase: timer.phase.clone(),
            ends_at,
            total_ms: timer.total_time_in_phase,
        },
        my_team,
        their_team,
        my_bans: session
            .bans
            .my_team_bans
            .iter()
            .copied()
            .filter(|&id| id > 0)
            .collect(),
        their_bans: session
            .bans
            .their_team_bans
            .iter()
            .copied()
            .filter(|&id| id > 0)
            .collect(),
        bench_enabled: session.bench_enabled,
        bench: session
            .bench_champions
            .iter()
            .map(|bench| bench.champion_id)
            .filter(|&id| id > 0)
            .collect(),
        rerolls_remaining: session.rerolls_remaining.max(0),
        callout: Vec::new(),
        side: session
            .local_player()
            .and_then(|player| side(player.team))
            .filter(|_| has_sides(mode)),
        recommendations: Vec::new(),
        loadout: None,
        marked: Vec::new(),
    }
}

/// Both teams of the loaded game; `None` before the gameflow session names them. `callout` and
/// `ally_callout` are left empty: their lines need the catalog and settings.
pub fn game_view(
    session: &GameflowSession,
    me: &str,
    stats: impl Fn(&str) -> PlayerStats,
    ranking: &Ranking,
) -> Option<GameView> {
    let data = &session.game_data;
    if data.team_one.is_empty() && data.team_two.is_empty() {
        return None;
    }
    let selections: HashMap<&str, [i64; 2]> = data
        .player_champion_selections
        .iter()
        .map(|selection| {
            (
                selection.puuid.as_str(),
                [selection.spell1_id, selection.spell2_id],
            )
        })
        .collect();
    let mut next_group = 0u8;
    let teams = [&data.team_one, &data.team_two]
        .into_iter()
        .map(|team| {
            let parties = premade_parties(team, &mut next_group);
            team.iter()
                .map(|player| {
                    let puuid = (!player.puuid.is_empty()).then(|| player.puuid.clone());
                    Seat {
                        stats: puuid.as_deref().map_or(PlayerStats::Hidden, &stats),
                        name: RiotId::new(&player.game_name, &player.tag_line),
                        champion_id: player.champion_id,
                        intent: false,
                        position: Position::parse(&player.selected_position),
                        spells: selections
                            .get(player.puuid.as_str())
                            .copied()
                            .unwrap_or_default(),
                        is_self: !me.is_empty() && player.puuid == me,
                        premade: parties.get(&player.team_participant_id).copied(),
                        premade_inferred: false,
                        autofilled: false,
                        note: None,
                        puuid,
                        rating: None,
                        cell_id: None,
                        pick: None,
                        ranked_record: None,
                        career: None,
                    }
                })
                .collect::<Vec<_>>()
        })
        .map(|mut seats| {
            rate(&mut seats, ranking, data.game_id);
            seats
        })
        .collect();
    Some(GameView {
        game_id: data.game_id,
        queue_id: data.queue.id,
        teams,
        sides: has_sides(&data.queue.game_mode),
        callout: Vec::new(),
        ally_callout: Vec::new(),
        marked: Vec::new(),
    })
}

// ---- Social: the lobby, and the party it leaves for champ select ----

/// The phases in which the client shows the lobby: in it, searching, and the match-found dialog
/// over it.
pub fn shows_lobby(phase: Phase) -> bool {
    matches!(phase, Phase::Lobby | Phase::Matchmaking | Phase::ReadyCheck)
}

/// The lanes the local player (`me`) asked for in `lobby`, for the champ select that follows.
pub fn preferences_of(lobby: &Lobby, me: &str) -> automation::LanePreferences {
    let mut lanes = Vec::new();
    if let Some(member) = lobby
        .members
        .iter()
        .find(|member| !me.is_empty() && member.puuid == me)
    {
        for lane in [
            &member.first_position_preference,
            &member.second_position_preference,
        ]
        .into_iter()
        .filter_map(|preference| LanePreference::parse(preference))
        {
            if !lanes.contains(&lane) {
                lanes.push(lane);
            }
        }
    }
    automation::LanePreferences {
        queue_id: lobby.game_config.queue_id,
        lanes,
    }
}

/// The members of `lobby` whose stats the lobby view needs; bots have none.
pub fn lobby_puuids(lobby: &Lobby) -> Vec<String> {
    lobby
        .members
        .iter()
        .filter(|member| !member.is_bot && !member.puuid.is_empty())
        .map(|member| member.puuid.clone())
        .collect()
}

/// The party a lobby makes for champ select: every member, unless the lobby is a custom game's,
/// where everyone in it plays, on both teams.
pub fn party_of(lobby: &Lobby) -> Vec<String> {
    if lobby.game_config.is_custom {
        return Vec::new();
    }
    lobby_puuids(lobby)
}

/// The lobby as drawn, `me` marked, each member with the stats known now.
pub fn lobby_view(lobby: &Lobby, me: &str, stats: impl Fn(&str) -> PlayerStats) -> LobbyView {
    let members = lobby
        .members
        .iter()
        .filter(|member| !member.is_bot && !member.puuid.is_empty())
        .map(|member| {
            let stats = stats(&member.puuid);
            let summary = match &stats {
                PlayerStats::Ready(summary) => Some(summary),
                _ => None,
            };
            let mut positions = Vec::with_capacity(2);
            for lane in [
                &member.first_position_preference,
                &member.second_position_preference,
            ]
            .into_iter()
            .filter_map(|preference| LanePreference::parse(preference))
            {
                if !positions.contains(&lane) {
                    positions.push(lane);
                }
            }
            LobbyMember {
                name: RiotId::new(&member.game_name, &member.tag_line)
                    .or_else(|| summary.and_then(|summary| summary.name.clone())),
                icon_id: if member.summoner_icon_id > 0 {
                    member.summoner_icon_id
                } else {
                    summary.map_or(0, |summary| summary.icon_id)
                },
                is_self: !me.is_empty() && member.puuid == me,
                leader: member.is_leader,
                positions,
                score: summary.and_then(|summary| rating::form_score(&summary.recent)),
                puuid: member.puuid.clone(),
                stats,
                note: None,
            }
        })
        .collect();
    LobbyView {
        queue_id: lobby.game_config.queue_id,
        custom: lobby.game_config.is_custom,
        members,
    }
}

/// Marks the seats of the local player's party as premade 1, where two or more of it sit in the
/// team: champ select does not say who queued together, the lobby before it did.
pub fn mark_party(seats: &mut [Seat], party: &[String]) {
    let ours = |seat: &Seat| {
        seat.puuid
            .as_ref()
            .is_some_and(|puuid| party.contains(puuid))
    };
    if seats.iter().filter(|seat| ours(seat)).count() < 2 {
        return;
    }
    for seat in seats.iter_mut().filter(|seat| ours(seat)) {
        seat.premade = Some(1);
    }
}

/// Marks the parties read from the players' games (`analysis::infer_parties`), numbered after the
/// ones the seats carry already and flagged as inferred.
pub fn mark_inferred(seats: &mut [Seat], groups: &[Vec<usize>]) {
    let mut next = seats
        .iter()
        .filter_map(|seat| seat.premade)
        .max()
        .unwrap_or(0);
    for group in groups {
        next = next.saturating_add(1);
        for &index in group {
            if let Some(seat) = seats.get_mut(index) {
                seat.premade = Some(next);
                seat.premade_inferred = true;
            }
        }
    }
}

/// Party ids shared by two or more players, numbered in order across both teams.
fn premade_parties(team: &[GamePlayer], next: &mut u8) -> HashMap<i64, u8> {
    let mut sizes: Vec<(i64, usize)> = Vec::new();
    for player in team.iter().filter(|player| player.team_participant_id > 0) {
        match sizes
            .iter_mut()
            .find(|(id, _)| *id == player.team_participant_id)
        {
            Some((_, size)) => *size += 1,
            None => sizes.push((player.team_participant_id, 1)),
        }
    }
    sizes
        .into_iter()
        .filter(|&(_, size)| size > 1)
        .map(|(id, _)| {
            *next += 1;
            (id, *next)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        test_support::fixture,
        view::{PlayerSummary, Ranked, RecentForm},
    };

    fn ranking() -> Ranking {
        Ranking {
            set: crate::settings::TierSet::Custom,
            names: vec!["上".into(), "中".into(), "下".into()],
            absolute: false,
            language: crate::settings::Language::ZhCn,
            titles: false,
        }
    }

    #[test]
    fn a_captured_ban_pick_session_becomes_a_view() {
        let session: ChampSelectSession =
            fixture("lcu-rest/lol-champ-select-v1-session--champ-select-ban-pick.json");
        let view = champ_select_view(&session, |_| PlayerStats::Loading, &ranking(), "ARAM");
        assert_eq!(view.my_team.len(), session.my_team.len());
        assert_eq!(view.queue_id, 3110);
        assert_eq!(view.timer.phase, "BAN_PICK");
        assert_eq!(
            view.timer.ends_at,
            session.timer.internal_now_in_epoch_ms + session.timer.adjusted_time_left_in_phase
        );
        let me = view
            .my_team
            .iter()
            .find(|seat| seat.is_self)
            .expect("the local player has a seat");
        assert_eq!(me.position, Some(Position::Top));
        assert_eq!(me.stats, PlayerStats::Loading);
    }

    #[test]
    fn anonymous_puuids_reverse_the_fixed_champ_select_mask() {
        assert_eq!(
            deobfuscate_champ_select_puuid("  8161549A-B004-36EC-1D01-C2A8024CF918\n"),
            Some("00112233-4455-6677-8899-aabbccddeeff".to_owned())
        );
        for malformed in [
            "",
            "not-a-uuid",
            "8161549ab00436ec1d01c2a8024cf918",
            "8161549ab-004-36ec-1d01-c2a8024cf918",
            "8161549a-b004-36ec-1d01-c2a8024cf91g",
            "8161549a-b004-36ec-1d01-c2a8024cf9180",
        ] {
            assert_eq!(
                deobfuscate_champ_select_puuid(malformed),
                None,
                "{malformed}"
            );
        }
    }

    #[test]
    fn recoverable_hidden_players_get_stats_but_malformed_identities_stay_hidden() {
        const REAL: &str = "00112233-4455-6677-8899-aabbccddeeff";
        let session: ChampSelectSession = serde_json::from_value(serde_json::json!({
            "myTeam": [
                {
                    "cellId": 0,
                    "puuid": "",
                    "nameVisibilityType": "HIDDEN",
                    "obfuscatedPuuid": "8161549a-b004-36ec-1d01-c2a8024cf918"
                },
                {
                    "cellId": 1,
                    "puuid": "",
                    "nameVisibilityType": "HIDDEN",
                    "obfuscatedPuuid": "malformed"
                },
                {
                    "cellId": 2,
                    "puuid": "plain-puuid",
                    "nameVisibilityType": "HIDDEN",
                    "obfuscatedPuuid": "malformed"
                }
            ]
        }))
        .unwrap();
        assert_eq!(
            champ_select_puuids(&session),
            vec![REAL.to_owned(), "plain-puuid".to_owned()]
        );

        let view = champ_select_view(
            &session,
            |puuid| PlayerStats::Failed {
                message: puuid.to_owned(),
            },
            &ranking(),
            "CLASSIC",
        );
        assert_eq!(view.my_team[0].puuid.as_deref(), Some(REAL));
        assert_eq!(
            view.my_team[0].stats,
            PlayerStats::Failed {
                message: REAL.to_owned()
            }
        );
        assert_eq!(view.my_team[1].stats, PlayerStats::Hidden);
        assert_eq!(view.my_team[2].puuid.as_deref(), Some("plain-puuid"));
        assert_eq!(
            view.my_team[2].stats,
            PlayerStats::Failed {
                message: "plain-puuid".to_owned()
            }
        );
    }

    #[test]
    fn intents_show_until_a_pick_replaces_them_and_hidden_players_get_no_stats() {
        let session: ChampSelectSession = serde_json::from_value(serde_json::json!({
            "localPlayerCellId": 1,
            "myTeam": [
                {"cellId": 1, "championId": 0, "championPickIntent": 64, "puuid": "a", "gameName": "Ann", "tagLine": "1"},
                {"cellId": 0, "championId": 157, "championPickIntent": 64, "puuid": "b", "gameName": "Bo", "tagLine": "2"},
                {"cellId": 2, "puuid": "", "nameVisibilityType": "HIDDEN"}
            ]
        }))
        .unwrap();
        let view = champ_select_view(
            &session,
            |puuid| PlayerStats::Failed {
                message: puuid.to_owned(),
            },
            &ranking(),
            "CLASSIC",
        );
        let ids: Vec<i64> = view.my_team.iter().map(|seat| seat.champion_id).collect();
        assert_eq!(ids, vec![157, 64, 0], "seats are in cell order");
        assert!(!view.my_team[0].intent && view.my_team[1].intent);
        assert!(view.my_team[1].is_self);
        assert_eq!(view.my_team[2].stats, PlayerStats::Hidden);
        assert_eq!(view.my_team[2].name, None);
        assert_eq!(
            champ_select_puuids(&session),
            vec!["a".to_owned(), "b".to_owned()]
        );
    }

    #[test]
    fn players_sharing_a_party_id_are_marked_premade() {
        let session: GameflowSession = serde_json::from_value(serde_json::json!({
            "phase": "InProgress",
            "gameData": {
                "gameId": 7, "queue": {"id": 420},
                "teamOne": [
                    {"puuid": "a", "championId": 1, "teamParticipantId": 10},
                    {"puuid": "b", "championId": 2, "teamParticipantId": 10},
                    {"puuid": "c", "championId": 3, "teamParticipantId": 11}
                ],
                "teamTwo": [
                    {"puuid": "d", "championId": 4, "teamParticipantId": 20},
                    {"puuid": "e", "championId": 5, "teamParticipantId": 20}
                ],
                "playerChampionSelections": [{"puuid": "a", "spell1Id": 4, "spell2Id": 14}]
            }
        }))
        .unwrap();
        let view = game_view(&session, "c", |_| PlayerStats::Loading, &ranking()).unwrap();
        let groups: Vec<Vec<Option<u8>>> = view
            .teams
            .iter()
            .map(|team| team.iter().map(|seat| seat.premade).collect())
            .collect();
        assert_eq!(
            groups,
            vec![vec![Some(1), Some(1), None], vec![Some(2), Some(2)]]
        );
        assert_eq!(view.teams[0][0].spells, [4, 14]);
        assert!(view.teams[0][2].is_self);
        assert!(view.sides, "a game of an unnamed mode has sides");
        assert_eq!(game_puuids(&session).len(), 5);
    }

    #[test]
    fn rated_teammates_get_standings_and_the_bench_comes_through() {
        let session: ChampSelectSession = serde_json::from_value(serde_json::json!({
            "localPlayerCellId": 0,
            "benchEnabled": true,
            "benchChampions": [{"championId": 22, "isPriority": false}, {"championId": 0}],
            "rerollsRemaining": 1,
            "myTeam": [
                {"cellId": 0, "puuid": "a", "gameName": "A"},
                {"cellId": 1, "puuid": "b", "gameName": "B"},
                {"cellId": 2, "puuid": "c", "gameName": "C"}
            ]
        }))
        .unwrap();
        let stats = |puuid: &str| {
            let wins = match puuid {
                "a" => 15,
                "b" => 5,
                _ => return PlayerStats::Loading,
            };
            let recent = RecentForm {
                games: 20,
                wins,
                kills: 5.0,
                deaths: 5.0,
                assists: 5.0,
                score: Some(f64::from(wins) / 2.0),
                ..RecentForm::default()
            };
            PlayerStats::Ready(Box::new(PlayerSummary {
                as_of: None,
                puuid: puuid.into(),
                name: None,
                level: 1,
                icon_id: 1,
                private: false,
                ranked: Ranked::default(),
                recent,
            }))
        };
        let view = champ_select_view(&session, stats, &ranking(), "KIWI");
        let tiers: Vec<Option<(u8, u8)>> = view
            .my_team
            .iter()
            .map(|seat| {
                seat.rating
                    .as_ref()
                    .map(|rating| (rating.tier, rating.tiers))
            })
            .collect();
        assert_eq!(tiers, vec![Some((0, 3)), Some((2, 3)), None]);
        assert_eq!(view.my_team[0].rating.as_ref().unwrap().label, "上");
        assert_eq!(
            view.my_team[0].rating.as_ref().unwrap().grade,
            None,
            "a place in the team is not a grade"
        );
        assert_eq!(
            (
                view.bench_enabled,
                view.bench.clone(),
                view.rerolls_remaining
            ),
            (true, vec![22], 1)
        );
    }

    #[test]
    fn the_local_team_is_on_the_side_its_team_number_names_where_the_mode_has_sides() {
        let side = |team: i64, mode: &str| {
            let session: ChampSelectSession = serde_json::from_value(serde_json::json!({
                "localPlayerCellId": 7,
                "myTeam": [{"cellId": 7, "team": team, "puuid": "a"}]
            }))
            .unwrap();
            champ_select_view(&session, |_| PlayerStats::Loading, &ranking(), mode).side
        };
        assert_eq!(side(1, "ARAM"), Some(Side::Blue));
        assert_eq!(side(2, "KIWI"), Some(Side::Red));
        assert_eq!(side(2, ""), Some(Side::Red), "an unknown mode has sides");
        assert_eq!(side(2, "CHERRY"), None, "Arena has none");
        assert_eq!(side(0, "CLASSIC"), None);
        let captured: ChampSelectSession =
            fixture("lcu-rest/lol-champ-select-v1-session--champ-select-ban-pick.json");
        let view = champ_select_view(&captured, |_| PlayerStats::Loading, &ranking(), "CLASSIC");
        assert_eq!(view.side, Some(Side::Blue));
    }

    #[test]
    fn absolute_grades_rate_each_player_on_their_own_and_titles_come_along() {
        let session: ChampSelectSession = serde_json::from_value(serde_json::json!({
            "localPlayerCellId": 0,
            "myTeam": [
                {"cellId": 0, "puuid": "a", "gameName": "A"},
                {"cellId": 1, "puuid": "b", "gameName": "B"}
            ]
        }))
        .unwrap();
        // Two equally strong players: ranked against each other one would be "best", the other
        // "worst"; graded, both earn the same grade.
        let stats = |puuid: &str| {
            PlayerStats::Ready(Box::new(PlayerSummary {
                as_of: None,
                puuid: puuid.into(),
                name: None,
                level: 1,
                icon_id: 1,
                private: false,
                ranked: Ranked::default(),
                recent: RecentForm {
                    games: 20,
                    wins: 15,
                    kills: 8.0,
                    deaths: 3.0,
                    assists: 10.0,
                    streak: 4,
                    score: Some(9.0),
                    ..RecentForm::default()
                },
            }))
        };
        let grades = Ranking {
            set: crate::settings::TierSet::Grades,
            names: (0..8).map(|grade| format!("g{grade}")).collect(),
            absolute: true,
            language: crate::settings::Language::ZhCn,
            titles: true,
        };
        let view = champ_select_view(&session, stats, &grades, "CLASSIC");
        let rated: Vec<(u8, String, Option<String>)> = view
            .my_team
            .iter()
            .map(|seat| {
                let rating = seat.rating.as_ref().unwrap();
                (rating.tier, rating.label.clone(), rating.title.clone())
            })
            .collect();
        assert_eq!(rated[0], rated[1]);
        assert_eq!(rated[0].0, 1, "an S");
        assert_eq!(rated[0].2.as_deref(), Some("版本答案"));
        assert_eq!(
            view.my_team[0].rating.as_ref().unwrap().grade,
            Some(1),
            "a grade says it is one"
        );
    }

    fn ready(puuid: &str, wins: u32) -> PlayerStats {
        PlayerStats::Ready(Box::new(PlayerSummary {
            as_of: None,
            puuid: puuid.into(),
            name: Some(RiotId {
                game_name: format!("{puuid}-summoner"),
                tag_line: "9".into(),
            }),
            level: 1,
            icon_id: 7,
            private: false,
            ranked: Ranked::default(),
            recent: RecentForm {
                games: 20,
                wins,
                kills: 5.0,
                deaths: 5.0,
                assists: 5.0,
                score: Some(f64::from(wins) / 2.0),
                ..RecentForm::default()
            },
        }))
    }

    fn lobby(custom: bool) -> Lobby {
        serde_json::from_value(serde_json::json!({
            "gameConfig": {"queueId": 420, "gameMode": "CLASSIC", "isCustom": custom},
            "members": [
                {"puuid": "me", "gameName": "Me", "gameTag": "1", "summonerIconId": 29, "isLeader": true,
                 "firstPositionPreference": "MIDDLE", "secondPositionPreference": "FILL"},
                {"puuid": "mate", "summonerIconId": 0, "firstPositionPreference": "UTILITY",
                 "secondPositionPreference": "UTILITY"},
                {"puuid": "", "isBot": true, "summonerIconId": 1},
                {"puuid": "late", "gameName": "Late", "tagLine": "2", "firstPositionPreference": "UNSELECTED"}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn the_local_players_lanes_are_kept_from_the_lobby() {
        assert_eq!(
            preferences_of(&lobby(false), "me"),
            automation::LanePreferences {
                queue_id: 420,
                lanes: vec![LanePreference::Middle, LanePreference::Fill],
            }
        );
        assert!(
            preferences_of(&lobby(false), "late").lanes.is_empty(),
            "UNSELECTED is no lane"
        );
        assert!(preferences_of(&lobby(false), "").lanes.is_empty());
        assert_eq!(
            preferences_of(&lobby(false), "mate").lanes,
            [LanePreference::Utility],
            "one lane asked twice"
        );
    }

    #[test]
    fn a_lobby_shows_its_members_with_their_lanes_form_and_score() {
        let stats = |puuid: &str| match puuid {
            "me" => ready("me", 15),
            "mate" => ready("mate", 5),
            _ => PlayerStats::Loading,
        };
        let view = lobby_view(&lobby(false), "me", stats);
        assert_eq!((view.queue_id, view.custom), (420, false));
        let members: Vec<(&str, bool, bool, Vec<LanePreference>)> = view
            .members
            .iter()
            .map(|member| {
                (
                    member.puuid.as_str(),
                    member.is_self,
                    member.leader,
                    member.positions.clone(),
                )
            })
            .collect();
        assert_eq!(
            members,
            vec![
                (
                    "me",
                    true,
                    true,
                    vec![LanePreference::Middle, LanePreference::Fill]
                ),
                ("mate", false, false, vec![LanePreference::Utility]),
                ("late", false, false, vec![]),
            ],
            "the bot is left out, a lane asked for twice counts once"
        );
        assert_eq!(view.members[0].name.as_ref().unwrap().game_name, "Me");
        assert_eq!(
            view.members[1].name.as_ref().unwrap().game_name,
            "mate-summoner",
            "a member the lobby does not name is named by their summary"
        );
        assert_eq!(view.members[1].icon_id, 7);
        assert_eq!(view.members[2].name.as_ref().unwrap().tag_line, "2");
        let scores: Vec<Option<f64>> = view.members.iter().map(|member| member.score).collect();
        assert!(scores[0] > scores[1] && scores[1].is_some() && scores[2].is_none());
        assert_eq!(view.members[2].stats, PlayerStats::Loading);
        assert_eq!(lobby_puuids(&lobby(false)), ["me", "mate", "late"]);
    }

    #[test]
    fn each_seat_gets_its_players_figures_for_its_champion() {
        let seat = |puuid: Option<&str>, champion_id: i64| Seat {
            puuid: puuid.map(Into::into),
            name: None,
            champion_id,
            intent: false,
            position: None,
            spells: [0, 0],
            is_self: false,
            premade: None,
            premade_inferred: false,
            autofilled: false,
            note: None,
            stats: PlayerStats::Hidden,
            rating: None,
            cell_id: None,
            pick: None,
            ranked_record: None,
            career: Some(CareerLookup::Failed),
        };
        let mut seats = [seat(Some("a"), 103), seat(Some("b"), 64), seat(None, 1)];
        attach_careers(seats.iter_mut(), |puuid, champion| {
            (puuid == "a").then_some(CareerLookup::Found {
                total: u32::try_from(champion).unwrap(),
                wins: 1,
                season_total: None,
                season_wins: None,
            })
        });
        assert_eq!(
            seats[0].career,
            Some(CareerLookup::Found {
                total: 103,
                wins: 1,
                season_total: None,
                season_wins: None
            })
        );
        assert_eq!(seats[1].career, None, "nothing known");
        assert_eq!(seats[2].career, None, "no player");
    }

    #[test]
    fn champ_select_marks_the_party_the_lobby_made_and_a_custom_lobby_makes_none() {
        let seat = |puuid: &str| Seat {
            puuid: Some(puuid.into()),
            name: None,
            champion_id: 1,
            intent: false,
            position: None,
            spells: [0, 0],
            is_self: false,
            premade: None,
            premade_inferred: false,
            autofilled: false,
            note: None,
            stats: PlayerStats::Loading,
            rating: None,
            cell_id: None,
            pick: None,
            ranked_record: None,
            career: None,
        };
        let party = party_of(&lobby(false));
        let mut team = vec![seat("me"), seat("stranger"), seat("mate")];
        let mut inferred = team.clone();
        inferred[0].premade = Some(1);
        mark_inferred(&mut inferred, &[vec![1, 2]]);
        assert_eq!(
            inferred
                .iter()
                .map(|seat| (seat.premade, seat.premade_inferred))
                .collect::<Vec<_>>(),
            [(Some(1), false), (Some(2), true), (Some(2), true)],
            "an inferred party takes the number after the known ones"
        );
        mark_party(&mut team, &party);
        let marks: Vec<Option<u8>> = team.iter().map(|seat| seat.premade).collect();
        assert_eq!(marks, vec![Some(1), None, Some(1)]);

        let mut alone = vec![seat("me"), seat("stranger")];
        mark_party(&mut alone, &party);
        assert!(
            alone.iter().all(|seat| seat.premade.is_none()),
            "one of the party in the team is no premade"
        );
        assert!(party_of(&lobby(true)).is_empty());
        assert!(shows_lobby(Phase::Matchmaking) && !shows_lobby(Phase::ChampSelect));
    }

    #[test]
    fn an_empty_gameflow_session_has_no_game() {
        assert_eq!(
            game_view(
                &GameflowSession::default(),
                "",
                |_| PlayerStats::Loading,
                &ranking()
            ),
            None
        );
    }

    fn played_with(matches: &[(i64, bool)], ranked: Ranked) -> impl Fn(&str) -> PlayerStats {
        let matches: Vec<crate::view::RecentMatch> = matches
            .iter()
            .enumerate()
            .map(|(index, &(champion_id, win))| crate::view::RecentMatch {
                game_id: index as i64,
                queue_id: 420,
                champion_id,
                win,
                remake: false,
                kills: 0,
                deaths: 0,
                assists: 0,
                started_at: 0,
                score: None,
                away: false,
            })
            .collect();
        move |puuid: &str| {
            PlayerStats::Ready(Box::new(PlayerSummary {
                as_of: None,
                puuid: puuid.into(),
                name: None,
                level: 1,
                icon_id: 1,
                private: false,
                ranked: ranked.clone(),
                recent: RecentForm {
                    games: matches.len() as u32,
                    wins: matches.iter().filter(|game| game.win).count() as u32,
                    matches: matches.clone(),
                    ..RecentForm::default()
                },
            }))
        }
    }

    #[test]
    fn seats_get_their_champions_games_mastery_and_record_hidden_players_included() {
        const REAL: &str = "00112233-4455-6677-8899-aabbccddeeff";
        let session: ChampSelectSession = serde_json::from_value(serde_json::json!({
            "myTeam": [
                {
                    "cellId": 0,
                    "puuid": "",
                    "championId": 64,
                    "nameVisibilityType": "HIDDEN",
                    "obfuscatedPuuid": "8161549a-b004-36ec-1d01-c2a8024cf918"
                },
                {"cellId": 1, "puuid": "bo", "championId": 0, "championPickIntent": 157},
                {"cellId": 2, "puuid": "cy", "championId": 0},
                {"cellId": 3, "puuid": "", "nameVisibilityType": "HIDDEN", "obfuscatedPuuid": "malformed"}
            ]
        }))
        .unwrap();
        let ranked = Ranked {
            solo: Some(crate::view::Rank {
                tier: crate::view::Tier::Gold,
                division: Some("I".into()),
                lp: 10,
                wins: 30,
                losses: 20,
            }),
            flex: None,
        };
        let stats = played_with(&[(64, true), (64, false), (157, true), (1, true)], ranked);
        let mut view = champ_select_view(&session, stats, &ranking(), "CLASSIC");
        let mastery = Mastery {
            level: 9,
            points: 52_000,
            last_played: 7,
        };
        attach_picks(
            view.my_team.iter_mut(),
            |puuid, champion| match (puuid, champion) {
                (REAL, 64) => Some(mastery),
                ("bo", _) => Some(Mastery::default()),
                _ => None,
            },
            Some(analysis::RecordQueue::Solo),
        );
        let hidden = &view.my_team[0];
        assert_eq!(hidden.name, None, "the seat carries no name of its own");
        let pick = hidden
            .pick
            .as_ref()
            .expect("a hidden player's pick, as their form");
        assert_eq!(
            (pick.champion_id, pick.games, pick.wins, pick.window),
            (64, 2, 1, 4)
        );
        assert_eq!(pick.mastery, Some(mastery));
        assert_eq!(
            hidden
                .ranked_record
                .as_ref()
                .and_then(|record| record.rank.as_ref())
                .map(|rank| rank.wins),
            Some(30)
        );
        let intent = view.my_team[1].pick.as_ref().unwrap();
        assert_eq!(
            (intent.champion_id, intent.games, intent.mastery),
            (157, 1, Some(Mastery::default())),
            "a declared intent is the seat's champion; read, but no points with it"
        );
        assert_eq!(view.my_team[2].pick, None, "no champion yet");
        assert!(
            view.my_team[2].ranked_record.is_some(),
            "the record goes with the rank"
        );
        assert_eq!(view.my_team[3].stats, PlayerStats::Hidden);
        assert_eq!(
            (&view.my_team[3].pick, &view.my_team[3].ranked_record),
            (&None, &None)
        );

        // Stats that have not arrived carry neither, and nothing is kept from an earlier call.
        for seat in &mut view.my_team {
            seat.stats = PlayerStats::Loading;
        }
        attach_picks(view.my_team.iter_mut(), |_, _| Some(mastery), None);
        assert!(
            view.my_team
                .iter()
                .all(|seat| seat.pick.is_none() && seat.ranked_record.is_none())
        );
    }

    #[test]
    fn a_game_without_a_record_queue_shows_picks_but_no_records() {
        let session: GameflowSession = serde_json::from_value(serde_json::json!({
            "gameData": {
                "gameId": 9,
                "queue": {"id": 2400, "gameMode": "KIWI"},
                "teamOne": [{"puuid": "me", "championId": 64}],
                "teamTwo": [{"puuid": "", "championId": 157}]
            }
        }))
        .unwrap();
        let stats = played_with(&[(64, true)], Ranked::default());
        let mut view = game_view(&session, "me", stats, &ranking()).unwrap();
        attach_picks(view.teams.iter_mut().flatten(), |_, _| None, None);
        let mine = view.teams[0][0].pick.as_ref().unwrap();
        assert_eq!(
            (mine.games, mine.mastery),
            (1, None),
            "mastery not read yet"
        );
        assert_eq!(view.teams[0][0].ranked_record, None);
        assert_eq!(
            view.teams[1][0].stats,
            PlayerStats::Hidden,
            "no puuid in the game"
        );
        assert_eq!(view.teams[1][0].pick, None);
    }
}
