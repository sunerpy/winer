//! Match history from the shard's own server (SGP). The Tencent client's LCU answers every page of `/lol-match-history` with the one window it fetched last,
//! never more than twenty games and whatever range was asked; SGP pages through the player's whole
//! history and sends all ten players of each game (measured on NJ100, 2026-10-05).
//!
//! Its game is a different shape from the LCU's (flat participants with their Riot IDs, runes nested
//! by tree) and is turned into the LCU's here, so the analysis reads one shape.

use std::time::Duration;

use reqwest::header::{ACCEPT, AUTHORIZATION, USER_AGENT};
use serde::Deserialize;

use crate::{
    diagnose::failure_of,
    model::{Game, Participant, ParticipantIdentity, Player, Stats, Team, TeamBan, Timeline},
    net,
    view::CheckFailure,
};

/// Fifty games, the most one page asks for, are about 6.5 MB.
const TIMEOUT: Duration = Duration::from_secs(20);

/// The Tencent shards with a server here ([`base`]), in the order a lookup lists them.
pub const PLATFORMS: [&str; 8] = [
    "HN1", "HN10", "TJ100", "TJ101", "NJ100", "GZ100", "CQ100", "BGP2",
];

/// The match-history server of a Tencent shard. Other platforms have none here.
pub fn base(platform_id: &str) -> Option<&'static str> {
    Some(match platform_id.to_ascii_uppercase().as_str() {
        "HN1" => "https://hn1-k8s-sgp.lol.qq.com:21019",
        "HN10" => "https://hn10-k8s-sgp.lol.qq.com:21019",
        "TJ100" => "https://tj100-sgp.lol.qq.com:21019",
        "TJ101" => "https://tj101-sgp.lol.qq.com:21019",
        "NJ100" => "https://nj100-sgp.lol.qq.com:21019",
        "GZ100" => "https://gz100-sgp.lol.qq.com:21019",
        "CQ100" => "https://cq100-sgp.lol.qq.com:21019",
        "BGP2" => "https://bgp2-k8s-sgp.lol.qq.com:21019",
        _ => return None,
    })
}

/// The shard named by the entitlements issuer (`http://nj100-bcs-internal.lol.qq.com:28088` →
/// `NJ100`), for when chat has not said.
pub fn platform_of_issuer(issuer: &str) -> Option<String> {
    let host = issuer.split("://").nth(1)?;
    let shard = host.split(['-', '.', ':', '/']).next()?;
    (!shard.is_empty()).then(|| shard.to_ascii_uppercase())
}

/// The client's own match-history user agent, on the running client's version
/// (`16.19.8217343+branch…`), or the documented one when the version is unknown.
pub fn user_agent(game_version: &str) -> String {
    let version = game_version.split('+').next().unwrap_or_default().trim();
    let version = if version.is_empty() {
        "14.13.596.7996"
    } else {
        version
    };
    format!("LeagueOfLegendsClient/{version} (rcp-be-lol-match-history)")
}

/// The version of [`trim`]'s rules, kept beside every game the history cache stores
/// (`history_store`): a game kept under an older one lacks what a newer rule keeps.
pub const TRIM_VERSION: i64 = 1;

/// One page as the server sent it, turned into the LCU's shape: an entry per place in the history,
/// `None` where the server listed a game it never recorded. A short page is the last.
#[derive(Debug, Default, PartialEq)]
pub struct Page {
    pub entries: Vec<Option<Game>>,
    /// Beside each entry, the game's JSON as the server sent it less what winer never reads
    /// ([`trim`]), for the history cache to keep; empty unless the page was read to be kept
    /// ([`history`] with `keep`).
    pub kept: Vec<Option<Vec<u8>>>,
}

impl Page {
    /// The entries, each with what is kept of its game, if anything.
    pub fn into_places(self) -> impl Iterator<Item = (Option<Game>, Option<Vec<u8>>)> {
        let mut kept = self.kept.into_iter();
        self.entries
            .into_iter()
            .map(move |entry| (entry, kept.next().flatten()))
    }
}

/// What the history cache keeps of a game the server sent (its `json`): everything but what winer
/// never reads, each participant's `missions`, every `*Pings` count and `PlayerScore0`–`11`, and
/// every challenge but `immobilizeAndKillWithAlly`. A game of Hextech ARAM drops from 131 KB to
/// 35 KB (5 KB deflated); read back through [`kept_game`], it is the same game.
pub fn trim(game: &mut serde_json::Value) {
    let participants = game
        .get_mut("participants")
        .and_then(serde_json::Value::as_array_mut);
    for participant in participants.into_iter().flatten() {
        let Some(participant) = participant.as_object_mut() else {
            continue;
        };
        participant.retain(|key, _| {
            key != "missions" && !key.ends_with("Pings") && !key.starts_with("PlayerScore")
        });
        if let Some(challenges) = participant
            .get_mut("challenges")
            .and_then(serde_json::Value::as_object_mut)
        {
            challenges.retain(|key, _| key == "immobilizeAndKillWithAlly");
        }
    }
}

/// A game the history cache kept ([`trim`]'s JSON), in the LCU's shape, as a page read from the
/// server turns it; `None` for anything else.
pub fn kept_game(json: &[u8]) -> Option<Game> {
    serde_json::from_slice::<SgpGame>(json).ok()?.into_game()
}

/// Why a page did not come.
#[derive(Debug, PartialEq)]
pub enum Failure {
    /// The server answered that it could not put the page together now (502, 503 or 504). Under
    /// load it gives up on a page as soon as one of its games is slow to read, so a smaller page
    /// may still come through (GZ100, 2026-10-11: ten games or more failed every time, single
    /// games mostly came).
    Busy(String),
    Other(String),
}

impl Failure {
    /// What went wrong, in the server's or the connection's words.
    pub fn into_message(self) -> String {
        match self {
            Self::Busy(message) | Self::Other(message) => message,
        }
    }
}

/// A request that failed: too busy where the server answered 502, 503 or 504, otherwise as it came.
fn failure(error: reqwest::Error) -> Failure {
    let busy = error
        .status()
        .is_some_and(|status| matches!(status.as_u16(), 502..=504));
    let message = error.without_url().to_string();
    if busy {
        Failure::Busy(message)
    } else {
        Failure::Other(message)
    }
}

/// `count` games of `puuid`'s from the `begin`-th newest, with the client's own access token: of
/// every queue, or of `queue` alone, which the server keeps apart with `tag=q_<queue>` (one tag a
/// request; two return nothing, `docs/platform-notes.md`). With `keep`, each game also comes as
/// the history cache keeps it ([`Page::kept`]), and is read from that, as a kept one is.
#[allow(clippy::too_many_arguments)]
pub async fn history(
    base: &str,
    token: &str,
    user_agent: &str,
    puuid: &str,
    queue: Option<i64>,
    begin: u32,
    count: u32,
    keep: bool,
) -> Result<Page, Failure> {
    let response = request(base, token, user_agent, puuid, queue, begin, count)
        .map_err(Failure::Other)?
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(failure)?;
    let body = response
        .bytes()
        .await
        .map_err(|error| Failure::Other(error.to_string()))?;
    if keep {
        return kept_page(&body).map_err(|error| Failure::Other(error.to_string()));
    }
    let history: History =
        serde_json::from_slice(&body).map_err(|error| Failure::Other(error.to_string()))?;
    Ok(history.into_page())
}

/// A page's games trimmed for the history cache ([`trim`]), and each read from what is kept of it,
/// so a game read now and one read back from the cache are the same game.
pub(crate) fn kept_page(body: &[u8]) -> serde_json::Result<Page> {
    #[derive(Deserialize)]
    struct Raw {
        #[serde(default)]
        games: Vec<RawEntry>,
    }
    #[derive(Deserialize)]
    struct RawEntry {
        #[serde(default)]
        json: serde_json::Value,
    }
    let raw: Raw = serde_json::from_slice(body)?;
    let mut page = Page::default();
    for mut entry in raw.games {
        trim(&mut entry.json);
        let json = serde_json::to_vec(&entry.json)?;
        match kept_game(&json) {
            Some(game) => {
                page.entries.push(Some(game));
                page.kept.push(Some(json));
            }
            None => {
                page.entries.push(None);
                page.kept.push(None);
            }
        }
    }
    Ok(page)
}

/// A summoner on the explicitly selected shard, using its league-session bearer.
pub(crate) async fn summoner_by_puuid(
    base: &str,
    token: &str,
    user_agent: &str,
    platform: &str,
    puuid: &str,
) -> Result<Option<crate::model::Summoner>, String> {
    let path = format!("/summoner-ledge/v1/regions/{platform}/summoners/puuids");
    let body = serde_json::to_vec(&[puuid]).map_err(|e| e.to_string())?;
    let Some(value) = identity_request(base, token, user_agent, &path, Some(body))
        .await
        .map_err(Failure::into_message)?
    else {
        return Ok(None);
    };
    let values = value
        .as_array()
        .ok_or_else(|| "the summoner server did not return a list".to_owned())?;
    values
        .iter()
        .find(|v| v.get("puuid").and_then(|v| v.as_str()) == Some(puuid))
        .cloned()
        .map(decode_summoner)
        .transpose()
}

async fn identity_request(
    base: &str,
    token: &str,
    user_agent: &str,
    path: &str,
    body: Option<Vec<u8>>,
) -> Result<Option<serde_json::Value>, Failure> {
    let http = net::client().map_err(Failure::Other)?;
    let url = format!("{base}{path}");
    let request = match body {
        Some(body) => http
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body),
        None => http.get(url),
    };
    let response = request
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header(USER_AGENT, user_agent)
        .header(ACCEPT, "application/json")
        .timeout(TIMEOUT)
        .send()
        .await
        .map_err(failure)?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let bytes = response
        .error_for_status()
        .map_err(failure)?
        .bytes()
        .await
        .map_err(failure)?;
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| Failure::Other(e.to_string()))
}

fn decode_summoner(value: serde_json::Value) -> Result<crate::model::Summoner, String> {
    let mut summoner: crate::model::Summoner =
        serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
    if summoner.summoner_level == 0 {
        summoner.summoner_level = value.get("level").and_then(|v| v.as_i64()).unwrap_or(0);
    }
    if summoner.summoner_id == 0 {
        summoner.summoner_id = value.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
    }
    if summoner.game_name.is_empty()
        && let Some(name) = value.get("name").and_then(|v| v.as_str())
    {
        let (name, tag) = name.rsplit_once('#').unwrap_or((name, ""));
        summoner.game_name = name.to_owned();
        if summoner.tag_line.is_empty() {
            summoner.tag_line = tag.to_owned();
        }
    }
    if summoner.puuid.is_empty() {
        return Err("the summoner server returned no player identity".into());
    }
    Ok(summoner)
}

/// A scoreboard not retained by a history page, fetched from its own shard rather than the LCU.
/// Refused as too busy, as a page is (502, 503 or 504), it says so ([`Failure::Busy`]).
pub(crate) async fn game(
    base: &str,
    token: &str,
    user_agent: &str,
    platform: &str,
    game_id: i64,
) -> Result<Game, Failure> {
    let other = |message: &str| Failure::Other(message.to_owned());
    let path = format!("/match-history-query/v1/products/lol/{platform}_{game_id}/SUMMARY");
    let value = identity_request(base, token, user_agent, &path, None)
        .await?
        .ok_or_else(|| other("this game's scoreboard was not found on the selected server"))?;
    let entry: Entry = serde_json::from_value(value).map_err(|e| Failure::Other(e.to_string()))?;
    let game = entry
        .json
        .into_game()
        .ok_or_else(|| other("the game has not been recorded"))?;
    if game.game_id != game_id {
        return Err(other("the scoreboard belongs to a different game"));
    }
    Ok(game)
}

/// Whether the server answers one game of `puuid`'s, for the self-check: how it failed, without
/// the request (whose address holds the puuid).
pub async fn probe(
    base: &str,
    token: &str,
    user_agent: &str,
    puuid: &str,
) -> Result<(), CheckFailure> {
    let response = request(base, token, user_agent, puuid, None, 0, 1)
        .map_err(|_| CheckFailure::Other)?
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| failure_of(&error))?;
    let body = response.bytes().await.map_err(|error| failure_of(&error))?;
    serde_json::from_slice::<History>(&body).map_err(|_| CheckFailure::Decode)?;
    Ok(())
}

fn request(
    base: &str,
    token: &str,
    user_agent: &str,
    puuid: &str,
    queue: Option<i64>,
    begin: u32,
    count: u32,
) -> Result<reqwest::RequestBuilder, String> {
    let tag = queue
        .map(|queue| format!("&tag=q_{queue}"))
        .unwrap_or_default();
    let url = format!(
        "{base}/match-history-query/v1/products/lol/player/{puuid}/SUMMARY?startIndex={begin}&count={count}{tag}"
    );
    Ok(net::client()?
        .get(url)
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .header(USER_AGENT, user_agent)
        .header(ACCEPT, "application/json")
        .timeout(TIMEOUT))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct History {
    games: Vec<Entry>,
}

impl History {
    pub(crate) fn into_page(self) -> Page {
        Page {
            entries: self
                .games
                .into_iter()
                .map(|entry| entry.json.into_game())
                .collect(),
            kept: Vec::new(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Entry {
    json: SgpGame,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SgpGame {
    game_id: i64,
    game_creation: i64,
    game_duration: i64,
    game_mode: String,
    game_type: String,
    queue_id: i64,
    map_id: i64,
    game_version: String,
    participants: Vec<SgpParticipant>,
    teams: Vec<SgpTeam>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SgpParticipant {
    participant_id: i64,
    puuid: String,
    riot_id_game_name: String,
    riot_id_tagline: String,
    summoner_id: i64,
    profile_icon: i64,
    team_id: i64,
    champion_id: i64,
    champ_level: i64,
    spell1_id: i64,
    spell2_id: i64,
    lane: String,
    role: String,
    team_position: String,
    win: bool,
    kills: i64,
    deaths: i64,
    assists: i64,
    total_minions_killed: i64,
    neutral_minions_killed: i64,
    gold_earned: i64,
    total_damage_dealt_to_champions: i64,
    physical_damage_dealt_to_champions: i64,
    magic_damage_dealt_to_champions: i64,
    true_damage_dealt_to_champions: i64,
    total_damage_taken: i64,
    damage_self_mitigated: i64,
    damage_dealt_to_objectives: i64,
    #[serde(rename = "timeCCingOthers")]
    time_ccing_others: i64,
    vision_score: i64,
    total_heal: i64,
    total_heals_on_teammates: Option<i64>,
    total_damage_shielded_on_teammates: Option<i64>,
    /// About a hundred and thirty figures, of which the score reads one (`Challenges`).
    challenges: Option<Challenges>,
    role_bound_item: i64,
    item0: i64,
    item1: i64,
    item2: i64,
    item3: i64,
    item4: i64,
    item5: i64,
    item6: i64,
    perks: Perks,
    largest_multi_kill: i64,
    penta_kills: i64,
    quadra_kills: i64,
    triple_kills: i64,
    double_kills: i64,
    largest_killing_spree: i64,
    first_blood_kill: bool,
    turret_kills: i64,
    was_afk: bool,
    game_ended_in_early_surrender: bool,
    subteam_placement: i64,
    player_augment1: i64,
    player_augment2: i64,
    player_augment3: i64,
    player_augment4: i64,
    player_augment5: i64,
    player_augment6: i64,
}

/// What winer reads of a line's `challenges`.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Challenges {
    #[serde(
        rename = "immobilizeAndKillWithAlly",
        deserialize_with = "crate::model::count"
    )]
    immobilize_and_kill_with_ally: Option<i64>,
}

/// Runes nested by tree, where the LCU flattens them.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Perks {
    styles: Vec<PerkStyle>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct PerkStyle {
    /// `primaryStyle` or `subStyle`.
    description: String,
    style: i64,
    selections: Vec<PerkSelection>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct PerkSelection {
    perk: i64,
}

impl Perks {
    fn style(&self, description: &str, position: usize) -> Option<&PerkStyle> {
        self.styles
            .iter()
            .find(|style| style.description == description)
            .or_else(|| self.styles.get(position))
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SgpTeam {
    team_id: i64,
    win: bool,
    bans: Vec<SgpBan>,
    objectives: Objectives,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SgpBan {
    champion_id: i64,
    pick_turn: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Objectives {
    baron: Objective,
    dragon: Objective,
    tower: Objective,
    inhibitor: Objective,
    rift_herald: Objective,
    horde: Objective,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Objective {
    kills: i64,
}

impl SgpGame {
    /// The LCU's shape of the same game; `None` for an entry the server sent without one (a game
    /// left before it was recorded comes back with id 0 and no players).
    fn into_game(self) -> Option<Game> {
        if self.game_id <= 0 {
            return None;
        }
        let (participants, participant_identities) = self
            .participants
            .into_iter()
            .map(SgpParticipant::split)
            .unzip();
        Some(Game {
            game_id: self.game_id,
            game_creation: self.game_creation,
            game_duration: self.game_duration,
            game_mode: self.game_mode,
            game_type: self.game_type,
            queue_id: self.queue_id,
            map_id: self.map_id,
            game_version: self.game_version,
            participants,
            participant_identities,
            teams: self.teams.into_iter().map(SgpTeam::into_team).collect(),
        })
    }
}

impl SgpParticipant {
    /// The LCU keeps who played apart from how they played.
    fn split(self) -> (Participant, ParticipantIdentity) {
        let primary = self.perks.style("primaryStyle", 0);
        let keystone = primary
            .and_then(|style| style.selections.first())
            .map_or(0, |selection| selection.perk);
        let primary_style = primary.map_or(0, |style| style.style);
        let sub_style = self
            .perks
            .style("subStyle", 1)
            .map_or(0, |style| style.style);
        let identity = ParticipantIdentity {
            participant_id: self.participant_id,
            player: Player {
                puuid: self.puuid,
                game_name: self.riot_id_game_name,
                tag_line: self.riot_id_tagline,
                summoner_id: self.summoner_id,
                profile_icon: self.profile_icon,
                platform_id: String::new(),
            },
        };
        let participant = Participant {
            participant_id: self.participant_id,
            team_id: self.team_id,
            champion_id: self.champion_id,
            spell1_id: self.spell1_id,
            spell2_id: self.spell2_id,
            timeline: Timeline {
                lane: self.lane,
                role: self.role,
            },
            team_position: self.team_position,
            stats: Stats {
                win: self.win,
                kills: self.kills,
                deaths: self.deaths,
                assists: self.assists,
                champ_level: self.champ_level,
                total_minions_killed: self.total_minions_killed,
                neutral_minions_killed: self.neutral_minions_killed,
                gold_earned: self.gold_earned,
                total_damage_dealt_to_champions: self.total_damage_dealt_to_champions,
                physical_damage_dealt_to_champions: self.physical_damage_dealt_to_champions,
                magic_damage_dealt_to_champions: self.magic_damage_dealt_to_champions,
                true_damage_dealt_to_champions: self.true_damage_dealt_to_champions,
                total_damage_taken: self.total_damage_taken,
                damage_self_mitigated: self.damage_self_mitigated,
                damage_dealt_to_objectives: self.damage_dealt_to_objectives,
                time_ccing_others: self.time_ccing_others,
                vision_score: self.vision_score,
                total_heal: self.total_heal,
                total_heals_on_teammates: self.total_heals_on_teammates,
                total_damage_shielded_on_teammates: self.total_damage_shielded_on_teammates,
                immobilize_and_kill_with_ally: self
                    .challenges
                    .and_then(|challenges| challenges.immobilize_and_kill_with_ally),
                role_bound_item: self.role_bound_item,
                item0: self.item0,
                item1: self.item1,
                item2: self.item2,
                item3: self.item3,
                item4: self.item4,
                item5: self.item5,
                item6: self.item6,
                perk0: keystone,
                perk_primary_style: primary_style,
                perk_sub_style: sub_style,
                largest_multi_kill: self.largest_multi_kill,
                penta_kills: self.penta_kills,
                quadra_kills: self.quadra_kills,
                triple_kills: self.triple_kills,
                double_kills: self.double_kills,
                largest_killing_spree: self.largest_killing_spree,
                first_blood_kill: self.first_blood_kill,
                turret_kills: self.turret_kills,
                was_afk: self.was_afk,
                game_ended_in_early_surrender: self.game_ended_in_early_surrender,
                subteam_placement: self.subteam_placement,
                player_augment1: self.player_augment1,
                player_augment2: self.player_augment2,
                player_augment3: self.player_augment3,
                player_augment4: self.player_augment4,
                player_augment5: self.player_augment5,
                player_augment6: self.player_augment6,
            },
        };
        (participant, identity)
    }
}

impl SgpTeam {
    fn into_team(self) -> Team {
        let objectives = self.objectives;
        Team {
            team_id: self.team_id,
            win: if self.win { "Win" } else { "Fail" }.to_owned(),
            bans: self
                .bans
                .into_iter()
                .map(|ban| TeamBan {
                    champion_id: ban.champion_id,
                    pick_turn: ban.pick_turn,
                })
                .collect(),
            baron_kills: objectives.baron.kills,
            dragon_kills: objectives.dragon.kills,
            tower_kills: objectives.tower.kills,
            inhibitor_kills: objectives.inhibitor.kills,
            rift_herald_kills: objectives.rift_herald.kills,
            horde_kills: objectives.horde.kills,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{analysis, test_support::fixture};

    #[test]
    fn tencent_shards_have_a_server_and_their_issuer_names_them() {
        assert_eq!(base("NJ100"), Some("https://nj100-sgp.lol.qq.com:21019"));
        assert_eq!(base("hn1"), Some("https://hn1-k8s-sgp.lol.qq.com:21019"));
        assert_eq!(base("NA1"), None);
        assert_eq!(base(""), None);
        assert_eq!(
            platform_of_issuer("http://nj100-bcs-internal.lol.qq.com:28088").as_deref(),
            Some("NJ100")
        );
        assert_eq!(platform_of_issuer("not a url"), None);
        assert_eq!(
            user_agent("16.19.8217343+branch.releases-16-19.code.publictencent.content.release"),
            "LeagueOfLegendsClient/16.19.8217343 (rcp-be-lol-match-history)"
        );
        assert!(user_agent("").contains("/14.13.596.7996 "));
    }

    /// What the server answers to one request, from a socket on this machine.
    async fn answered(status: &str, body: &'static str) -> Result<Page, Failure> {
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let head = format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        );
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0u8; 2048];
            let _ = stream.read(&mut request).unwrap();
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(body.as_bytes()).unwrap();
        });
        let base = format!("http://127.0.0.1:{port}");
        let answer = history(&base, "token", "agent", "PUUID", None, 0, 50, false).await;
        server.join().unwrap();
        answer
    }

    /// GZ100, 2026-10-11: under load the server gives up on a page as soon as one of its games is
    /// slow to read, and says so with a 503.
    #[tokio::test]
    async fn a_server_too_busy_for_the_page_says_so_apart_from_other_failures() {
        let busy = answered(
            "503 Service Unavailable",
            r#"{"status":{"message":"Service Unavailable - Connection retries limit exceeded. Response timed out.","status_code":503}}"#,
        )
        .await;
        assert!(matches!(busy, Err(Failure::Busy(_))), "{busy:?}");
        let refused = answered("401 Unauthorized", "{}").await;
        assert!(matches!(refused, Err(Failure::Other(_))), "{refused:?}");
        let empty = answered("200 OK", r#"{"games":[]}"#).await;
        assert_eq!(empty, Ok(Page::default()));
    }

    #[test]
    fn a_page_from_the_server_describes_its_game_as_the_client_does() {
        let page = fixture::<History>("live/responses/sgp-match-history-summary.json").into_page();
        let [Some(from_server)] = page.entries.as_slice() else {
            panic!("one game expected, got {:?}", page.entries.len());
        };
        let kinds = analysis::QueueKinds::new();
        // The same game as the client's own `/lol-match-history/v1/games/{id}` sends it.
        let from_client: Game = fixture("live/responses/match-history-game-sgp-twin.json");
        assert_eq!(from_server.game_id, from_client.game_id);
        // Only the server's copy says what each player healed and shielded on teammates, and how
        // many kills each joined after immobilizing the champion (its `challenges`, which it
        // writes as decimals); set those aside and the two describe the game alike.
        assert_eq!(
            from_server
                .participants
                .iter()
                .map(|row| row.stats.immobilize_and_kill_with_ally)
                .collect::<Vec<_>>(),
            [15, 6, 22, 17, 9, 0, 23, 26, 25, 0].map(Some)
        );
        let mut set_aside = from_server.clone();
        for row in &mut set_aside.participants {
            assert!(row.stats.healing_on_teammates().is_some());
            row.stats.total_heals_on_teammates = None;
            row.stats.total_damage_shielded_on_teammates = None;
            row.stats.immobilize_and_kill_with_ally = None;
        }
        assert!(from_client.participants.iter().all(|row| {
            row.stats.healing_on_teammates().is_none()
                && row.stats.immobilize_and_kill_with_ally.is_none()
        }));
        let roles = crate::role::Roles::new();
        assert_eq!(
            analysis::match_detail(&set_aside, &roles),
            analysis::match_detail(&from_client, &roles)
        );
        assert_eq!(
            analysis::match_summary("PUUID-0010", &set_aside, &roles, &kinds),
            analysis::match_summary("PUUID-0010", &from_client, &roles, &kinds)
        );
        let line = analysis::match_summary("PUUID-0010", from_server, &roles, &kinds)
            .expect("the player is in the game")
            .line;
        assert_eq!(
            (line.kills, line.deaths, line.assists, line.cs),
            (14, 12, 45, 62)
        );
        assert_eq!(line.augments.len(), 4);
        // The whole game is there, so the summary carries what only the whole game knows.
        let detail = analysis::match_detail(from_server, &crate::role::Roles::new());
        let scored = detail
            .teams
            .iter()
            .flat_map(|team| &team.players)
            .find(|player| player.puuid == "PUUID-0010")
            .unwrap();
        assert_eq!(
            (line.score, line.award, line.grade, &line.feats),
            (scored.score, scored.award, scored.grade, &scored.feats)
        );
        assert!(
            detail
                .teams
                .iter()
                .flat_map(|team| &team.players)
                .any(|player| player.feats.contains(&crate::view::Feat::MostKills)),
            "somebody led the game in kills"
        );
        assert!(line.score.is_some() && line.damage_share.is_some());
        let mvp = detail
            .teams
            .iter()
            .flat_map(|team| &team.players)
            .find(|player| player.award == Some(crate::view::Award::Mvp))
            .unwrap();
        assert_eq!(
            analysis::match_summary(&mvp.puuid, from_server, &roles, &kinds)
                .unwrap()
                .line
                .award,
            Some(crate::view::Award::Mvp)
        );
    }

    #[test]
    fn an_entry_without_a_game_counts_toward_the_page_but_is_not_a_game() {
        let history: History = serde_json::from_value(serde_json::json!({
            "games": [
                {"metadata": {"private": true}, "json": {"gameId": 0, "participants": []}},
                {"json": {"gameId": 7, "queueId": 2400, "participants": [
                    {"participantId": 1, "puuid": "a", "teamId": 100, "win": true,
                     "perks": {"styles": [
                         {"description": "primaryStyle", "style": 8100, "selections": [{"perk": 8112}]},
                         {"description": "subStyle", "style": 8300, "selections": []}
                     ]}}
                ], "teams": [{"teamId": 100, "win": true, "objectives": {"tower": {"kills": 3}}}]}}
            ]
        }))
        .unwrap();
        let page = history.into_page();
        let [None, Some(game)] = page.entries.as_slice() else {
            panic!("an empty place, then a game: {:?}", page.entries);
        };
        let stats = &game.participants[0].stats;
        assert_eq!(
            (stats.perk0, stats.perk_primary_style, stats.perk_sub_style),
            (8112, 8100, 8300)
        );
        assert_eq!(
            game.identity(1).map(|player| player.puuid.as_str()),
            Some("a")
        );
        assert_eq!(
            (game.teams[0].win.as_str(), game.teams[0].tower_kills),
            ("Win", 3)
        );
    }

    /// The history cache keeps each game trimmed (`history_store`): read back, it is the game the
    /// whole answer describes, every field winer reads included, at a quarter of the size or less.
    #[test]
    fn a_trimmed_game_reads_back_as_the_whole_answer_does() {
        for path in [
            "live/responses/sgp-match-history-summary.json",
            "live/responses/sgp-match-history-healing.json",
        ] {
            let body = std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../fixtures")
                    .join(path),
            )
            .unwrap();
            let whole = serde_json::from_slice::<History>(&body)
                .unwrap()
                .into_page();
            let kept = kept_page(&body).unwrap();
            assert_eq!(kept.entries, whole.entries, "{path}");
            assert_eq!(kept.kept.len(), kept.entries.len());
            let json = kept.kept[0].as_deref().unwrap();
            assert_eq!(kept_game(json).as_ref(), whole.entries[0].as_ref());
            let raw: serde_json::Value = serde_json::from_slice(&body).unwrap();
            let sent = serde_json::to_vec(&raw["games"][0]["json"]).unwrap();
            // The summary's game carries its missions and every challenge: a quarter is left.
            let most = if path.ends_with("summary.json") {
                sent.len() / 3
            } else {
                sent.len()
            };
            assert!(
                json.len() < most,
                "{path}: {} of {}",
                json.len(),
                sent.len()
            );
            let trimmed: serde_json::Value = serde_json::from_slice(json).unwrap();
            let row = trimmed["participants"][0].as_object().unwrap();
            assert!(!row.contains_key("missions") && !row.contains_key("PlayerScore0"));
            assert!(!row.keys().any(|key| key.ends_with("Pings")));
            assert!(row.contains_key("totalHealsOnTeammates") && row.contains_key("perks"));
            if let Some(challenges) = row.get("challenges").and_then(|value| value.as_object()) {
                assert_eq!(
                    challenges.keys().collect::<Vec<_>>(),
                    ["immobilizeAndKillWithAlly"]
                );
            } else {
                assert!(
                    path.ends_with("healing.json"),
                    "{path}: the summary has challenges"
                );
            }
        }
    }

    #[test]
    fn a_kept_page_keeps_a_place_without_a_game_as_an_empty_one() {
        let body = serde_json::to_vec(&serde_json::json!({
            "games": [
                {"json": {"gameId": 0, "participants": []}},
                {"json": {"gameId": 9, "participants": [{"puuid": "a", "allInPings": 3}]}}
            ]
        }))
        .unwrap();
        let page = kept_page(&body).unwrap();
        assert!(page.entries[0].is_none() && page.kept[0].is_none());
        assert_eq!(page.entries[1].as_ref().map(|game| game.game_id), Some(9));
        let places: Vec<_> = page.into_places().collect();
        assert!(
            places[1]
                .1
                .as_deref()
                .is_some_and(|json| !json.windows(5).any(|w| w == b"Pings"))
        );
        assert_eq!(kept_game(b"not json"), None);
    }

    fn reply_once(status: &str, body: &str) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let status = status.to_owned();
        let body = body.to_owned();
        let task = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut bytes = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let read = stream.read(&mut chunk).unwrap();
                if read == 0 {
                    break;
                }
                bytes.extend_from_slice(&chunk[..read]);
                if let Some(end) = bytes.windows(4).position(|b| b == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&bytes[..end]).to_ascii_lowercase();
                    let length = head
                        .lines()
                        .find_map(|l| {
                            l.strip_prefix("content-length:")
                                .and_then(|n| n.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if bytes.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
            String::from_utf8(bytes).unwrap()
        });
        (base, task)
    }

    #[tokio::test]
    async fn cross_region_summoner_post_uses_selected_shard_and_maps_its_real_shape() {
        let (base, server) = reply_once(
            "200 OK",
            r#"[{"id":42,"puuid":"player","name":"","profileIconId":7215,"level":533,"privacy":"PUBLIC"}]"#,
        );
        let shown = summoner_by_puuid(&base, "test-session", "test-agent", "HN1", "player")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            (
                shown.summoner_id,
                shown.summoner_level,
                shown.profile_icon_id
            ),
            (42, 533, 7215)
        );
        let request = server.join().unwrap();
        assert!(
            request.starts_with("POST /summoner-ledge/v1/regions/HN1/summoners/puuids HTTP/1.1")
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer test-session")
        );
        assert!(request.ends_with(r#"["player"]"#));
    }

    #[tokio::test]
    async fn cross_region_summoner_auth_failure_is_an_error_and_hides_request_identity() {
        let (base, server) = reply_once("403 Forbidden", r#"{"error":"forbidden"}"#);
        let error = summoner_by_puuid(&base, "test-session", "test-agent", "HN1", "private-player")
            .await
            .unwrap_err();
        server.join().unwrap();
        assert!(error.contains("403"));
        assert!(!error.contains("private-player"));
        assert!(!error.contains("test-session"));
        assert!(!error.contains(&base));
    }

    #[tokio::test]
    async fn cross_region_game_uses_the_target_prefixed_id_and_unwraps_the_summary() {
        let (base, server) = reply_once(
            "200 OK",
            r#"{"metadata":{},"json":{"gameId":77,"gameMode":"ARAM","participants":[{"puuid":"p","participantId":1,"championId":1}]}}"#,
        );
        let shown = game(&base, "test-entitlement", "test-agent", "GZ100", 77)
            .await
            .unwrap();
        assert_eq!(
            (
                shown.game_id,
                shown.game_mode.as_str(),
                shown.participants.len()
            ),
            (77, "ARAM", 1)
        );
        let request = server.join().unwrap();
        assert!(
            request
                .starts_with("GET /match-history-query/v1/products/lol/GZ100_77/SUMMARY HTTP/1.1")
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer test-entitlement")
        );
        let (base, server) = reply_once("200 OK", r#"{"json":{"gameId":99}}"#);
        let other = game(&base, "t", "u", "HN1", 77).await;
        assert!(
            matches!(&other, Err(Failure::Other(message)) if message.contains("different game")),
            "{other:?}"
        );
        server.join().unwrap();
    }

    /// One game is refused as too busy as a page is (502, 503 or 504), apart from other failures.
    #[tokio::test]
    async fn a_game_the_server_is_too_busy_for_says_so_apart_from_other_failures() {
        for status in [
            "502 Bad Gateway",
            "503 Service Unavailable",
            "504 Gateway Timeout",
        ] {
            let (base, server) = reply_once(status, r#"{"status":{"status_code":503}}"#);
            let refused = game(&base, "t", "u", "GZ100", 77).await;
            assert!(
                matches!(&refused, Err(Failure::Busy(_))),
                "{status}: {refused:?}"
            );
            server.join().unwrap();
        }
        let (base, server) = reply_once("500 Internal Server Error", "{}");
        let failed = game(&base, "t", "u", "GZ100", 77).await;
        assert!(matches!(&failed, Err(Failure::Other(_))), "{failed:?}");
        server.join().unwrap();
    }

    /// The ability radar reads one queue at a time: the server keeps a queue apart by its tag
    /// (254 pages on 2026-12-05 held only the queue asked for), and the whole history without one.
    #[tokio::test]
    async fn a_queues_page_asks_the_server_for_that_queue_by_its_tag() {
        let (base, server) = reply_once(
            "200 OK",
            r#"{"games":[{"json":{"gameId":5,"queueId":2400,"participants":[
                {"participantId":1,"puuid":"p","physicalDamageDealtToChampions":40608,
                 "magicDamageDealtToChampions":80084,"trueDamageDealtToChampions":1958}]}}]}"#,
        );
        let page = history(&base, "t", "u", "p", Some(2400), 50, 50, false)
            .await
            .unwrap();
        let request = server.join().unwrap();
        assert!(
            request.starts_with(
                "GET /match-history-query/v1/products/lol/player/p/SUMMARY?startIndex=50&count=50&tag=q_2400 HTTP/1.1"
            ),
            "{request}"
        );
        let [Some(game)] = page.entries.as_slice() else {
            panic!("one game: {:?}", page.entries);
        };
        let stats = &game.participants[0].stats;
        assert_eq!(
            (
                stats.physical_damage_dealt_to_champions,
                stats.magic_damage_dealt_to_champions,
                stats.true_damage_dealt_to_champions
            ),
            (40608, 80084, 1958)
        );

        let (base, server) = reply_once("200 OK", r#"{"games":[]}"#);
        history(&base, "t", "u", "p", None, 0, 20, false)
            .await
            .unwrap();
        let request = server.join().unwrap();
        assert!(
            request.starts_with(
                "GET /match-history-query/v1/products/lol/player/p/SUMMARY?startIndex=0&count=20 HTTP/1.1"
            ),
            "{request}"
        );
    }
}
