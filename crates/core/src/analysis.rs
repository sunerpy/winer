//! Folding LCU documents into the views: ranks, recent form and scoreboard lines.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
};

use crate::{
    model::{ChampionMastery, Game, Participant, RankedEntry, RankedStats, Stats, Summoner},
    rating::{self, Played},
    role::{self, Roles, game_role},
    view::{
        ChampionForm, Feat, FormScope, FormSource, GameKind, Mastery, MatchDetail, MatchSummary,
        ModeFamily, PickStats, PlayerLine, PlayerProfile, PlayerSummary, Position, Rank, Ranked,
        RankedQueue, RankedRecord, RecentForm, RecentMatch, RiotId, TeamDetail, Tier,
    },
};

/// Recent form covers this many games at most, newest first (the owner's choice of 2026-11-14;
/// twenty before).
pub const RECENT_GAMES: usize = 50;

/// Each queue's kind of game, by queue id, from the client's catalog (`catalog::queue_kind`).
pub type QueueKinds = HashMap<i64, GameKind>;

/// Games shorter than this count as remakes even when the surrender flag is missing.
const REMAKE_SECONDS: i64 = 240;

pub fn rank(entry: &RankedEntry) -> Option<Rank> {
    let tier = Tier::parse(&entry.tier)?;
    let division = matches!(entry.division.as_str(), "I" | "II" | "III" | "IV")
        .then(|| entry.division.clone());
    Some(Rank {
        tier,
        division,
        lp: entry.league_points,
        wins: entry.wins,
        losses: entry.losses,
    })
}

pub fn ranked(stats: &RankedStats) -> Ranked {
    let queue = |name: &str| stats.queue_map.get(name).and_then(rank);
    Ranked {
        solo: queue("RANKED_SOLO_5x5"),
        flex: queue("RANKED_FLEX_SR"),
    }
}

/// The ranked queue whose record a game shows with each player's rank ([`record_queue`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordQueue {
    Solo,
    Flex,
    /// Solo/Duo's, else Flex's where the player has no Solo/Duo games.
    SoloElseFlex,
}

/// Which ranked queue's record a game of `queue_id` shows with each player's rank: Solo/Duo (420)
/// and Flex (440) show their own; the Rift's other queues against players (draft, blind, quickplay,
/// Swiftplay, Clash) show Solo/Duo's, else Flex's; nothing else has one, ARAM, Arena, custom games and
/// games against the computer included. By queue id and the catalog's kind, never by `isRanked`:
/// the catalog calls Clash and ARAM Clash ranked as well. `game_mode` is the queue's (`CLASSIC`,
/// `SWIFTPLAY`, …), `kind` its kind in the catalog, `custom` the session's own word.
pub fn record_queue(
    queue_id: i64,
    game_mode: &str,
    kind: GameKind,
    custom: bool,
) -> Option<RecordQueue> {
    if custom || kind != GameKind::Matched {
        return None;
    }
    match queue_id {
        420 => Some(RecordQueue::Solo),
        440 => Some(RecordQueue::Flex),
        _ if ModeFamily::of(game_mode) == ModeFamily::Rift => Some(RecordQueue::SoloElseFlex),
        _ => None,
    }
}

/// The rank and record `queue` shows for a player ranked as `ranked`. A ranked game shows its own
/// queue's, unranked included, so that the player's other rank never passes for it; the Rift's
/// other games show the Solo/Duo rank the player has games in, else the Flex one, else none. An
/// unranked queue has no rank ([`rank`]), so its games are not shown either.
pub fn ranked_record(ranked: &Ranked, queue: RecordQueue) -> Option<RankedRecord> {
    let record = |rank: &Option<Rank>, queue: RankedQueue| RankedRecord {
        queue,
        rank: rank.clone(),
    };
    let played = |rank: &Option<Rank>| {
        rank.as_ref()
            .is_some_and(|rank| rank.wins + rank.losses > 0)
    };
    match queue {
        RecordQueue::Solo => Some(record(&ranked.solo, RankedQueue::Solo)),
        RecordQueue::Flex => Some(record(&ranked.flex, RankedQueue::Flex)),
        RecordQueue::SoloElseFlex if played(&ranked.solo) => {
            Some(record(&ranked.solo, RankedQueue::Solo))
        }
        RecordQueue::SoloElseFlex if played(&ranked.flex) => {
            Some(record(&ranked.flex, RankedQueue::Flex))
        }
        RecordQueue::SoloElseFlex => None,
    }
}

/// A player's champion mastery by champion, from the client's list of the champions they have
/// points with.
pub fn masteries(rows: Vec<ChampionMastery>) -> HashMap<i64, Mastery> {
    rows.into_iter()
        .map(|row| {
            let mastery = Mastery {
                level: row.champion_level,
                points: row.champion_points,
                last_played: row.last_play_time,
            };
            (row.champion_id, mastery)
        })
        .collect()
}

/// How `form`'s player has done with `champion_id` within the form's window: the counted games with
/// it, remakes left out, and how many were won, beside the window's own count. Counted from every
/// game of the window (`RecentForm::matches`), not from the five most played (`champions`). `None`
/// while the seat has no champion.
pub fn pick_stats(
    form: &RecentForm,
    champion_id: i64,
    mastery: Option<Mastery>,
) -> Option<PickStats> {
    if champion_id <= 0 {
        return None;
    }
    let (games, wins) = form
        .matches
        .iter()
        .filter(|game| game.champion_id == champion_id && !game.remake)
        .fold((0, 0), |(games, wins), game| {
            (games + 1, wins + u32::from(game.win))
        });
    Some(PickStats {
        champion_id,
        games,
        wins,
        window: form.games,
        mastery,
    })
}

pub fn riot_id(summoner: &Summoner) -> Option<RiotId> {
    RiotId::new(&summoner.game_name, &summoner.tag_line)
}

pub fn profile(summoner: &Summoner, ranked_stats: Option<&RankedStats>) -> PlayerProfile {
    PlayerProfile {
        puuid: summoner.puuid.clone(),
        name: riot_id(summoner),
        level: summoner.summoner_level,
        icon_id: summoner.profile_icon_id,
        private: summoner.privacy.eq_ignore_ascii_case("PRIVATE"),
        ranked: ranked_stats.map(ranked).unwrap_or_default(),
        region: None,
        other_regions: Vec::new(),
    }
}

/// A player at a glance. `focus` narrows the recent form to the kind of game being played
/// ([`recent_form`]).
pub fn summary(
    summoner: &Summoner,
    ranked_stats: Option<&RankedStats>,
    games: &[Game],
    catalog: &Catalog,
    focus: Option<&Focus>,
) -> PlayerSummary {
    let profile = profile(summoner, ranked_stats);
    PlayerSummary {
        as_of: None,
        recent: recent_form(&summoner.puuid, games, catalog, focus),
        puuid: profile.puuid,
        name: profile.name,
        level: profile.level,
        icon_id: profile.icon_id,
        private: profile.private,
        ranked: profile.ranked,
    }
}

/// A game left early by agreement (the surrender vote of a remake), or one too short to count.
pub(crate) fn is_remake(game: &Game, participant: &Participant) -> bool {
    participant.stats.game_ended_in_early_surrender
        || (game.game_duration > 0 && game.game_duration < REMAKE_SECONDS)
}

/// Who `game` was played against. The game's own type decides first (a custom game, whatever its
/// queue; the tutorial, which is played against the computer), then the catalog's word on its
/// queue; a queue the catalog does not list counts as one against players.
pub fn game_kind(game: &Game, kinds: &QueueKinds) -> GameKind {
    match game.game_type.to_ascii_uppercase().as_str() {
        "CUSTOM_GAME" => GameKind::Custom,
        "TUTORIAL_GAME" => GameKind::Bots,
        _ => kinds.get(&game.queue_id).copied().unwrap_or_default(),
    }
}

/// What the recent form reads from the client's catalog: each queue's kind of game, and what
/// decides each line's role for the game score (`role::Roles`).
#[derive(Clone, Copy, Debug)]
pub struct Catalog<'a> {
    pub kinds: &'a QueueKinds,
    pub roles: &'a Roles,
}

/// The kind of game a form is narrowed to, the one being played: Summoner's Rift, the two ARAMs and
/// Arena are a kind each, and every rotating mode (URF, One for All, …) is a kind of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Focus(String);

impl Focus {
    /// The focus of a game or queue of `game_mode` (`CLASSIC`, `KIWI`, `URF`, …); `None` for none.
    pub fn of(game_mode: &str) -> Option<Self> {
        let mode = game_mode.trim().to_ascii_uppercase();
        if mode.is_empty() {
            return None;
        }
        Some(Self(match ModeFamily::of(&mode) {
            ModeFamily::Rift => "CLASSIC".into(),
            ModeFamily::Aram => "ARAM".into(),
            ModeFamily::Arena => "CHERRY".into(),
            ModeFamily::Other => mode,
        }))
    }

    pub fn family(&self) -> ModeFamily {
        ModeFamily::of(&self.0)
    }

    /// Whether a game of `game_mode` is of this kind.
    pub fn covers(&self, game_mode: &str) -> bool {
        Self::of(game_mode).as_ref() == Some(self)
    }
}

/// `puuid`'s row of `game`: theirs by identity, or the only one a client's list page carries,
/// whose identity can be masked.
fn row_of<'a>(game: &'a Game, puuid: &str) -> Option<&'a Participant> {
    game.participant_of(puuid)
        .or(match game.participants.as_slice() {
            [only] => Some(only),
            _ => None,
        })
}

/// `puuid`'s recent games, newest first, folded into averages, a streak, a champion pool and a
/// strength. Only games against other players count: custom games (practice, lobbies among friends)
/// and games against the computer are passed over on the way to the newest [`RECENT_GAMES`], and
/// the remakes among those are shown but left out of every figure.
///
/// With a `focus`, the form reads that kind of game only, the newest fifty of it, and never mixes
/// in another: a player with fewer has fewer, which pulls the strength toward the average harder,
/// and one with none of it has no strength there.
///
/// Each counted game is scored for the strength ([`rating::strength`]): against its other players
/// where the game has them all, as a game from the shard's server does, else against the average
/// player of its mode ([`rating::lite_score`]).
pub fn recent_form(
    puuid: &str,
    games: &[Game],
    catalog: &Catalog,
    focus: Option<&Focus>,
) -> RecentForm {
    form(puuid, games, catalog, focus).0
}

/// Whether `games` already hold the window [`recent_form`] reads with `focus`: [`RECENT_GAMES`]
/// games against other players, of the focused kind of game where there is one. Fetching a record
/// stops here.
pub fn window_filled(games: &[Game], kinds: &QueueKinds, focus: Option<&Focus>) -> bool {
    games
        .iter()
        .filter(|game| game_kind(game, kinds) == GameKind::Matched)
        .filter(|game| focus.is_none_or(|focus| focus.covers(&game.game_mode)))
        .count()
        >= RECENT_GAMES
}

/// What [`recent_form`] reads from `games`, over every kind of game, and what it leaves out.
pub fn form_scope(puuid: &str, games: &[Game], catalog: &Catalog) -> FormScope {
    form(puuid, games, catalog, None).1
}

/// One game of a form, scored for the strength.
struct Read {
    game: RecentMatch,
    played: Played,
}

fn read(game: &Game, participant: &Participant, roles: &Roles) -> Read {
    let remake = is_remake(game, participant);
    let full = game.participants.len() > 1;
    // As shown: the scoreboard's score, healing on teammates included, which the models were
    // measured on.
    let score = if remake {
        None
    } else if full {
        let lines: Vec<rating::Line> = game
            .participants
            .iter()
            .map(|row| score_line(game, row, roles))
            .collect();
        game.participants
            .iter()
            .position(|row| std::ptr::eq(row, participant))
            .and_then(|index| {
                rating::game_scores(&lines, &game.game_mode)
                    .get(index)
                    .copied()
            })
    } else {
        rating::lite_score(
            &score_line(game, participant, roles),
            &game.game_mode,
            game.game_duration,
        )
        .map(rating::shown)
    };
    let away = game
        .participants
        .iter()
        .any(|row| !std::ptr::eq(row, participant) && row.stats.was_afk);
    let stats = &participant.stats;
    Read {
        game: RecentMatch {
            game_id: game.game_id,
            queue_id: game.queue_id,
            champion_id: participant.champion_id,
            win: stats.win,
            remake,
            kills: stats.kills,
            deaths: stats.deaths,
            assists: stats.assists,
            started_at: game.game_creation,
            score,
            away,
        },
        played: Played {
            score,
            lite: !full,
            win: stats.win,
            away,
            family: Some(ModeFamily::of(&game.game_mode)),
        },
    }
}

fn form(
    puuid: &str,
    games: &[Game],
    catalog: &Catalog,
    focus: Option<&Focus>,
) -> (RecentForm, FormScope) {
    let mut newest: Vec<&Game> = games.iter().collect();
    newest.sort_by_key(|game| Reverse(game.game_creation));
    let mut scope = FormScope {
        listed: games.len() as u32,
        ..FormScope::default()
    };
    let mut matched = Vec::with_capacity(newest.len());
    for game in newest {
        match game_kind(game, catalog.kinds) {
            GameKind::Matched => matched.push(game),
            // Counted on the way to the newest fifty, as the window over every kind goes.
            GameKind::Custom if matched.len() < RECENT_GAMES => scope.custom += 1,
            GameKind::Bots if matched.len() < RECENT_GAMES => scope.bots += 1,
            GameKind::Custom | GameKind::Bots => {}
        }
    }
    let reads = |games: &[&Game]| -> Vec<Read> {
        games
            .iter()
            .filter_map(|game| Some(read(game, row_of(game, puuid)?, catalog.roles)))
            .collect()
    };
    let games: Vec<&Game> = matched
        .into_iter()
        .filter(|game| focus.is_none_or(|focus| focus.covers(&game.game_mode)))
        .take(RECENT_GAMES)
        .collect();
    let reads = reads(&games);
    let family = focus.map(Focus::family);

    let counted: Vec<&Read> = reads.iter().filter(|read| !read.game.remake).collect();
    let total = counted.len() as u32;
    let average = |value: fn(&RecentMatch) -> i64| {
        if total == 0 {
            0.0
        } else {
            counted.iter().map(|read| value(&read.game)).sum::<i64>() as f64 / f64::from(total)
        }
    };

    let streak = match counted.first() {
        Some(first) => {
            let run = counted
                .iter()
                .take_while(|read| read.game.win == first.game.win)
                .count() as i32;
            if first.game.win { run } else { -run }
        }
        None => 0,
    };

    let mut pool: HashMap<i64, ChampionForm> = HashMap::new();
    for read in &counted {
        let form = pool.entry(read.game.champion_id).or_insert(ChampionForm {
            champion_id: read.game.champion_id,
            games: 0,
            wins: 0,
        });
        form.games += 1;
        form.wins += u32::from(read.game.win);
    }
    let mut champions: Vec<ChampionForm> = pool.into_values().collect();
    champions.sort_by(|a, b| {
        b.games
            .cmp(&a.games)
            .then(b.wins.cmp(&a.wins))
            .then(a.champion_id.cmp(&b.champion_id))
    });
    champions.truncate(5);
    scope.remakes = reads.len() as u32 - total;

    // The counted games against their modes' averages, for the title.
    let pace = rating::Pace::of(games.iter().filter_map(|game| {
        let participant = row_of(game, puuid)?;
        let average = rating::average_line(&game.game_mode)?;
        let stats = &participant.stats;
        (!is_remake(game, participant))
            .then_some(([stats.kills, stats.deaths, stats.assists], average))
    }));

    let played: Vec<Played> = counted.iter().map(|read| read.played).collect();
    let strength = rating::strength(&played);
    let scored = played.iter().filter(|game| game.score.is_some());
    let source = scored.clone().next().map(|_| {
        if scored.clone().any(|game| game.lite) {
            FormSource::Lite
        } else {
            FormSource::Full
        }
    });
    let form = RecentForm {
        games: total,
        wins: counted.iter().filter(|read| read.game.win).count() as u32,
        kills: average(|game| game.kills),
        deaths: average(|game| game.deaths),
        assists: average(|game| game.assists),
        streak,
        champions,
        score: strength.map(|strength| strength.score),
        source,
        family,
        away: counted.iter().filter(|read| read.game.away).count() as u32,
        pace,
        spread: strength.and_then(|strength| strength.spread),
        matches: reads.into_iter().map(|read| read.game).collect(),
    };
    (form, scope)
}

fn line(game: &Game, participant: &Participant, roles: &Roles) -> PlayerLine {
    let player = game.identity(participant.participant_id);
    let stats = &participant.stats;
    PlayerLine {
        puuid: player
            .map(|player| player.puuid.clone())
            .unwrap_or_default(),
        name: player.and_then(|player| RiotId::new(&player.game_name, &player.tag_line)),
        icon_id: player.map_or(0, |player| player.profile_icon),
        champion_id: participant.champion_id,
        champion_level: stats.champ_level,
        position: Position::parse(&participant.timeline.lane),
        role: game_role(game, participant, roles),
        spells: [participant.spell1_id, participant.spell2_id],
        items: stats.items(),
        augments: stats.augments(),
        keystone: stats.perk0,
        sub_style: stats.perk_sub_style,
        kills: stats.kills,
        deaths: stats.deaths,
        assists: stats.assists,
        cs: stats.total_minions_killed + stats.neutral_minions_killed,
        gold: stats.gold_earned,
        damage: stats.total_damage_dealt_to_champions,
        damage_taken: stats.total_damage_taken,
        healing: stats.total_heal,
        healing_on_teammates: stats.healing_on_teammates(),
        heals_on_teammates: stats.total_heals_on_teammates,
        shields_on_teammates: stats.total_damage_shielded_on_teammates,
        vision: stats.vision_score,
        largest_multi_kill: stats.largest_multi_kill,
        win: stats.win,
        remake: is_remake(game, participant),
        placement: (stats.subteam_placement > 0).then_some(stats.subteam_placement),
        damage_share: None,
        kill_participation: None,
        score: None,
        grade: None,
        award: None,
        feats: own_feats(stats),
    }
}

/// The feats one line earns on its own: its best multikill, a spree of eight, first blood, AFK.
fn own_feats(stats: &Stats) -> Vec<Feat> {
    let multikill = match stats.largest_multi_kill {
        5.. => Some(Feat::Penta),
        4 => Some(Feat::Quadra),
        3 => Some(Feat::Triple),
        2 => Some(Feat::Double),
        _ => None,
    };
    let mut feats: Vec<Feat> = [
        stats.was_afk.then_some(Feat::Afk),
        multikill,
        (stats.largest_killing_spree >= 8).then_some(Feat::Legendary),
        stats.first_blood_kill.then_some(Feat::FirstBlood),
    ]
    .into_iter()
    .flatten()
    .collect();
    feats.sort();
    feats
}

/// Reads the one number of a line that a lead compares.
type LeadValue = fn(&Stats) -> i64;

/// The stats a game leader is named for, and what each reads.
const LEADS: [(Feat, LeadValue); 8] = [
    (Feat::MostKills, |stats| stats.kills),
    (Feat::MostDamage, |stats| {
        stats.total_damage_dealt_to_champions
    }),
    (Feat::MostTowers, |stats| stats.turret_kills),
    (Feat::MostAssists, |stats| stats.assists),
    (Feat::MostHealing, |stats| stats.total_heal),
    (Feat::MostGold, |stats| stats.gold_earned),
    (Feat::MostTaken, |stats| stats.total_damage_taken),
    (Feat::MostCs, |stats| {
        stats.total_minions_killed + stats.neutral_minions_killed
    }),
];

/// For each lead, which participants (by position in `participants`) share the game's best; a
/// best of nothing, or one everybody shares, names nobody.
fn leads(participants: &[Participant]) -> Vec<(Feat, Vec<usize>)> {
    LEADS
        .iter()
        .filter_map(|(feat, read)| {
            let values: Vec<i64> = participants.iter().map(|p| read(&p.stats)).collect();
            let best = values.iter().copied().max()?;
            if best <= 0 || values.iter().all(|&value| value == best) {
                return None;
            }
            let leaders = (0..values.len()).filter(|&i| values[i] == best).collect();
            Some((*feat, leaders))
        })
        .collect()
}

/// What the game score reads of `participant`'s line of `game`: its numbers, and the role and the
/// Rift position the classifier reads from them (`role::decide`).
pub(crate) fn score_line(game: &Game, participant: &Participant, roles: &Roles) -> rating::Line {
    let decision = role::decide(game, participant, roles);
    let stats = &participant.stats;
    rating::Line {
        kills: stats.kills,
        deaths: stats.deaths,
        assists: stats.assists,
        damage: stats.total_damage_dealt_to_champions,
        tanked: stats.total_damage_taken + stats.damage_self_mitigated,
        gold: stats.gold_earned,
        crowd_control: stats.immobilize_and_kill_with_ally,
        healing: stats.healing_on_teammates(),
        vision: stats.vision_score,
        role: decision.role,
        position: decision.position,
        champion: participant.champion_id,
    }
}

/// One game as `puuid` played it; `None` when the game has no row for them. A client's list page
/// carries one player only, whose identity can be masked; that one row is theirs. A game with every
/// player in it (the shard's server sends those) gives the line what only the whole game knows:
/// shares, score, grade and award.
pub fn match_summary(
    puuid: &str,
    game: &Game,
    roles: &Roles,
    kinds: &QueueKinds,
) -> Option<MatchSummary> {
    let only = match game.participants.as_slice() {
        [only] => Some(only),
        _ => None,
    };
    let participant = game.participant_of(puuid).or(only)?;
    let line = if only.is_none() {
        match_detail(game, roles)
            .teams
            .into_iter()
            .flat_map(|team| team.players)
            .find(|line| line.puuid == puuid)
            .unwrap_or_else(|| line(game, participant, roles))
    } else {
        line(game, participant, roles)
    };
    Some(MatchSummary {
        game_id: game.game_id,
        queue_id: game.queue_id,
        game_mode: game.game_mode.clone(),
        started_at: game.game_creation,
        duration: game.game_duration,
        line,
        kind: game_kind(game, kinds),
    })
}

pub fn match_detail(game: &Game, roles: &Roles) -> MatchDetail {
    let mut teams: Vec<TeamDetail> = game
        .teams
        .iter()
        .map(|team| TeamDetail {
            team_id: team.team_id,
            win: team.win.eq_ignore_ascii_case("Win"),
            bans: team
                .bans
                .iter()
                .map(|ban| ban.champion_id)
                .filter(|&id| id > 0)
                .collect(),
            kills: 0,
            gold: 0,
            towers: team.tower_kills,
            dragons: team.dragon_kills,
            barons: team.baron_kills,
            players: Vec::new(),
        })
        .collect();
    // Where each participant's line landed, and what the score reads from it.
    let mut placed: Vec<(usize, usize, rating::Line)> = Vec::with_capacity(game.participants.len());
    for participant in &game.participants {
        let index = match teams
            .iter()
            .position(|team| team.team_id == participant.team_id)
        {
            Some(index) => index,
            None => {
                // Arena games list sub-teams without team rows; group them anyway.
                teams.push(TeamDetail {
                    team_id: participant.team_id,
                    win: participant.stats.win,
                    bans: Vec::new(),
                    kills: 0,
                    gold: 0,
                    towers: 0,
                    dragons: 0,
                    barons: 0,
                    players: Vec::new(),
                });
                teams.len() - 1
            }
        };
        let team = &mut teams[index];
        team.kills += participant.stats.kills;
        team.gold += participant.stats.gold_earned;
        team.players.push(line(game, participant, roles));
        placed.push((
            index,
            team.players.len() - 1,
            score_line(game, participant, roles),
        ));
    }

    // Shares need the team totals, complete only now.
    for team in &mut teams {
        let damage: i64 = team.players.iter().map(|player| player.damage).sum();
        for player in &mut team.players {
            player.damage_share = (damage > 0).then(|| player.damage as f64 / damage as f64);
            player.kill_participation = (team.kills > 0)
                .then(|| ((player.kills + player.assists) as f64 / team.kills as f64).min(1.0));
        }
    }
    // A remake says nothing about anyone: no scores, no MVP.
    let remake = game
        .participants
        .first()
        .is_some_and(|participant| is_remake(game, participant));
    if !remake {
        // Shown to a tenth, awarded as scored: of two lines shown at 7.2 the better is the MVP.
        let exact = rating::exact_scores(
            &placed.iter().map(|(_, _, line)| *line).collect::<Vec<_>>(),
            &game.game_mode,
        );
        let won: Vec<bool> = placed.iter().map(|(team, _, _)| teams[*team].win).collect();
        for (((team, slot, _), exact_score), award) in
            placed.iter().zip(&exact).zip(rating::awards(&exact, &won))
        {
            let score = rating::shown(*exact_score);
            let line = &mut teams[*team].players[*slot];
            line.score = Some(score);
            line.grade = Some(rating::grade(score, &rating::GAME_GRADES));
            line.award = award;
        }
        if game.participants.len() > 1 {
            for (feat, leaders) in leads(&game.participants) {
                for index in leaders {
                    let (team, slot, _) = placed[index];
                    teams[team].players[slot].feats.push(feat);
                }
            }
            for line in teams.iter_mut().flat_map(|team| &mut team.players) {
                line.feats.sort();
            }
        }
    } else {
        // A remake says only who was away, which is usually why it was one.
        for line in teams.iter_mut().flat_map(|team| &mut team.players) {
            line.feats.retain(|feat| *feat == Feat::Afk);
        }
    }

    MatchDetail {
        game_id: game.game_id,
        queue_id: game.queue_id,
        game_mode: game.game_mode.clone(),
        game_version: game.game_version.clone(),
        started_at: game.game_creation,
        duration: game.game_duration,
        teams,
    }
}

/// The champions `puuid` played in `lane` among `games`, with games and wins, the most played
/// first and by id among equals. Remakes and games without a lane (the client's own list, modes
/// without positions) count for nothing.
pub fn lane_champions(games: &[Game], puuid: &str, lane: Position) -> Vec<(i64, u32, u32)> {
    let mut counts: HashMap<i64, (u32, u32)> = HashMap::new();
    for game in games {
        let Some(row) = row_of(game, puuid) else {
            continue;
        };
        if is_remake(game, row) || Position::parse(&row.team_position) != Some(lane) {
            continue;
        }
        let count = counts.entry(row.champion_id).or_default();
        count.0 += 1;
        if row.stats.win {
            count.1 += 1;
        }
    }
    let mut champions: Vec<(i64, u32, u32)> = counts
        .into_iter()
        .map(|(champion, (games, wins))| (champion, games, wins))
        .collect();
    champions.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    champions
}

// ---- Premade parties in champ select, read from the players' games ----

/// A pair counts as one party once it has played this many games on one team together.
pub const PARTY_GAMES: usize = 2;
/// At least one of them among either player's newest this many games.
pub const PARTY_RECENT: usize = 10;

/// The parties champ select cannot show: groups of seats (indices into `seats`, each seat's
/// puuid, `None` for a hidden one) that played on one team together lately. Two players are linked
/// when the union of their records, each game once by its id, holds [`PARTY_GAMES`] games with
/// both of them on one team, one of them among the newest [`PARTY_RECENT`] of either record;
/// linked players make one group. Only games from the shard's server list all ten players: a
/// record of the player's own rows links no one.
///
/// The local player's lobby (`known`, the local player alone included) is certain, so its members
/// are neither linked nor linked to; without a lobby (`known` empty) every seat is read. Groups
/// come in the order of their first seat, each in seat order.
pub fn infer_parties<'a>(
    seats: &[Option<&str>],
    known: &[String],
    records: impl Fn(&str) -> Option<&'a [Game]>,
) -> Vec<Vec<usize>> {
    let open: Vec<(usize, &str)> = seats
        .iter()
        .enumerate()
        .filter_map(|(index, puuid)| Some((index, (*puuid)?)))
        .filter(|(_, puuid)| !puuid.is_empty() && !known.iter().any(|member| member == puuid))
        .collect();
    let newest = |puuid: &str| -> HashSet<i64> {
        let mut games: Vec<&Game> = records(puuid).unwrap_or_default().iter().collect();
        games.sort_by_key(|game| Reverse(game.game_creation));
        games
            .iter()
            .take(PARTY_RECENT)
            .map(|game| game.game_id)
            .collect()
    };
    let recent: Vec<HashSet<i64>> = open.iter().map(|(_, puuid)| newest(puuid)).collect();
    // Union-find over `open`.
    let mut parent: Vec<usize> = (0..open.len()).collect();
    fn root(parent: &mut [usize], mut at: usize) -> usize {
        while parent[at] != at {
            parent[at] = parent[parent[at]];
            at = parent[at];
        }
        at
    }
    for a in 0..open.len() {
        for b in a + 1..open.len() {
            let (pa, pb) = (open[a].1, open[b].1);
            let together: HashSet<i64> = records(pa)
                .unwrap_or_default()
                .iter()
                .chain(records(pb).unwrap_or_default())
                .filter(|game| same_team(game, pa, pb))
                .map(|game| game.game_id)
                .collect();
            let lately = together
                .iter()
                .any(|id| recent[a].contains(id) || recent[b].contains(id));
            if together.len() >= PARTY_GAMES && lately {
                let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
                parent[ra.max(rb)] = ra.min(rb);
            }
        }
    }
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut of_root: HashMap<usize, usize> = HashMap::new();
    for (member, &(seat, _)) in open.iter().enumerate() {
        let top = root(&mut parent, member);
        match of_root.get(&top) {
            Some(&group) => groups[group].push(seat),
            None => {
                of_root.insert(top, groups.len());
                groups.push(vec![seat]);
            }
        }
    }
    groups.retain(|group| group.len() >= 2);
    groups
}

/// Both players in `game`, on one team.
fn same_team(game: &Game, a: &str, b: &str) -> bool {
    match (game.participant_of(a), game.participant_of(b)) {
        (Some(a), Some(b)) => a.team_id > 0 && a.team_id == b.team_id,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Game `id`, created at `creation`, `blue` on team 100 and `red` on 200, as the shard's
    /// server lists them: every player with a row.
    fn party_game(id: i64, creation: i64, blue: &[&str], red: &[&str]) -> Game {
        use crate::model::{ParticipantIdentity, Player};
        let mut game = Game {
            game_id: id,
            game_creation: creation,
            ..Game::default()
        };
        let sides = blue
            .iter()
            .map(|puuid| (*puuid, 100))
            .chain(red.iter().map(|puuid| (*puuid, 200)));
        for (index, (puuid, team_id)) in sides.enumerate() {
            let participant_id = index as i64 + 1;
            game.participants.push(Participant {
                participant_id,
                team_id,
                ..Participant::default()
            });
            game.participant_identities.push(ParticipantIdentity {
                participant_id,
                player: Player {
                    puuid: puuid.into(),
                    ..Player::default()
                },
            });
        }
        game
    }

    fn parties(
        seats: &[Option<&str>],
        known: &[&str],
        records: &HashMap<&str, Vec<Game>>,
    ) -> Vec<Vec<usize>> {
        let known: Vec<String> = known.iter().map(|member| (*member).to_owned()).collect();
        infer_parties(seats, &known, |puuid| records.get(puuid).map(Vec::as_slice))
    }

    #[test]
    fn the_lanes_own_champions_come_from_the_games_with_that_lane() {
        let played = |id: i64, champion: i64, lane: &str, win: bool, duration: i64| {
            let mut game = party_game(id, id, &["me"], &["x"]);
            game.game_duration = duration;
            let row = &mut game.participants[0];
            row.champion_id = champion;
            row.team_position = lane.into();
            row.stats.win = win;
            game
        };
        let games = [
            played(1, 103, "MIDDLE", true, 1800),
            played(2, 103, "MIDDLE", false, 1800),
            played(3, 7, "MIDDLE", true, 1800),
            played(4, 103, "TOP", true, 1800),
            played(5, 99, "MIDDLE", true, 120),
            played(6, 64, "", true, 1800),
        ];
        assert_eq!(
            lane_champions(&games, "me", Position::Middle),
            [(103, 2, 1), (7, 1, 1)],
            "another lane, a remake and a game without a lane count for nothing"
        );
        assert!(lane_champions(&games, "nobody", Position::Middle).is_empty());
    }

    #[test]
    fn two_games_on_one_team_one_of_them_lately_make_a_party() {
        let records = HashMap::from([
            (
                "a",
                vec![
                    party_game(2, 200, &["a", "b"], &["x"]),
                    party_game(1, 100, &["a", "b"], &["y"]),
                ],
            ),
            ("b", vec![party_game(2, 200, &["a", "b"], &["x"])]),
        ]);
        assert_eq!(
            parties(&[Some("me"), Some("a"), None, Some("b")], &[], &records),
            [vec![1, 3]]
        );
    }

    #[test]
    fn one_game_together_opponents_or_old_games_make_no_party() {
        // The same game in both records counts once.
        let once = HashMap::from([
            ("a", vec![party_game(1, 100, &["a", "b"], &[])]),
            ("b", vec![party_game(1, 100, &["a", "b"], &[])]),
        ]);
        assert!(parties(&[Some("a"), Some("b")], &[], &once).is_empty());

        let opponents = HashMap::from([(
            "a",
            vec![
                party_game(1, 100, &["a"], &["b"]),
                party_game(2, 200, &["a"], &["b"]),
            ],
        )]);
        assert!(parties(&[Some("a"), Some("b")], &[], &opponents).is_empty());

        // Two games together, both older than either player's newest ten.
        let mut a = vec![
            party_game(1, 1, &["a", "b"], &[]),
            party_game(2, 2, &["a", "b"], &[]),
        ];
        let mut b = a.clone();
        for id in 10..20 {
            a.push(party_game(id, id * 10, &["a"], &[]));
            b.push(party_game(id + 100, id * 10, &["b"], &[]));
        }
        let old = HashMap::from([("a", a), ("b", b)]);
        assert!(parties(&[Some("a"), Some("b")], &[], &old).is_empty());
    }

    #[test]
    fn the_lobby_is_certain_and_linked_players_make_one_group() {
        let records = HashMap::from([
            (
                "b",
                vec![
                    party_game(1, 100, &["a", "b", "c"], &[]),
                    party_game(2, 200, &["a", "b"], &[]),
                    party_game(3, 300, &["b", "c"], &[]),
                ],
            ),
            (
                "me",
                vec![
                    party_game(4, 400, &["me", "d"], &[]),
                    party_game(5, 500, &["me", "d"], &[]),
                ],
            ),
        ]);
        let seats = [Some("me"), Some("a"), Some("b"), Some("c"), Some("d")];
        // b–a and b–c: one group of three; `me` came alone, so `d` is no partner of theirs.
        assert_eq!(parties(&seats, &["me"], &records), [vec![1, 2, 3]]);
        // Without a lobby, the local player is read like the others.
        assert_eq!(parties(&seats, &[], &records), [vec![0, 4], vec![1, 2, 3]]);
        // A member of the lobby is neither linked nor linked to.
        assert_eq!(
            parties(&seats, &["me", "b"], &records),
            Vec::<Vec<usize>>::new()
        );
    }

    /// The form over every kind of game, champions' roles unknown.
    fn form_of(puuid: &str, games: &[Game], kinds: &QueueKinds) -> RecentForm {
        let roles = Roles::new();
        recent_form(
            puuid,
            games,
            &Catalog {
                kinds,
                roles: &roles,
            },
            None,
        )
    }

    fn scope_of(puuid: &str, games: &[Game], kinds: &QueueKinds) -> FormScope {
        let roles = Roles::new();
        form_scope(
            puuid,
            games,
            &Catalog {
                kinds,
                roles: &roles,
            },
        )
    }
    use crate::{model::MatchList, test_support::fixture, view::Award};

    #[test]
    fn ranks_skip_unranked_queues_and_hide_meaningless_divisions() {
        let unranked = RankedEntry {
            tier: String::new(),
            division: "NA".into(),
            ..RankedEntry::default()
        };
        assert_eq!(rank(&unranked), None);
        let master = RankedEntry {
            tier: "MASTER".into(),
            division: "NA".into(),
            league_points: 120,
            ..RankedEntry::default()
        };
        assert_eq!(
            rank(&master).map(|rank| (rank.tier, rank.division, rank.lp)),
            Some((Tier::Master, None, 120))
        );
        let gold = RankedEntry {
            tier: "GOLD".into(),
            division: "II".into(),
            wins: 10,
            losses: 8,
            ..RankedEntry::default()
        };
        assert_eq!(
            rank(&gold).and_then(|rank| rank.division),
            Some("II".into())
        );
    }

    #[test]
    fn recent_form_from_a_live_ranked_history() {
        let list: MatchList = fixture("live/ranked/match-list.json");
        let puuid = list.games.games[0].participant_identities[0]
            .player
            .puuid
            .clone();
        let form = form_of(&puuid, &list.games.games, &QueueKinds::new());
        assert_eq!(form.matches.len(), 20);
        // Seven of these twenty ended inside the first minutes and must not count.
        let remakes = form.matches.iter().filter(|game| game.remake).count() as u32;
        assert!(remakes > 0);
        assert_eq!(form.games + remakes, 20);
        assert!(form.wins <= form.games);
        assert!(
            form.matches
                .windows(2)
                .all(|pair| pair[0].started_at >= pair[1].started_at),
            "newest first"
        );
        assert!(form.champions.len() <= 5);
        assert!(
            form.champions
                .iter()
                .map(|champion| champion.games)
                .sum::<u32>()
                <= form.games
        );
    }

    /// Two against two: a carry, a helper, a farmer on the other side and someone who left.
    fn duel(duration: i64) -> Game {
        let player = |id: i64, team: i64, stats: serde_json::Value| serde_json::json!({"participantId": id, "teamId": team, "championId": id, "stats": stats});
        serde_json::from_value(serde_json::json!({
            "gameId": 1, "gameDuration": duration,
            "participantIdentities": (1..=4).map(|id| serde_json::json!({"participantId": id, "player": {"puuid": format!("p{id}")}})).collect::<Vec<_>>(),
            "teams": [{"teamId": 100, "win": "Win"}, {"teamId": 200, "win": "Fail"}],
            "participants": [
                player(1, 100, serde_json::json!({"win": true, "kills": 10, "deaths": 2, "assists": 5, "largestMultiKill": 3, "largestKillingSpree": 8, "firstBloodKill": true, "turretKills": 2, "goldEarned": 15000, "totalDamageDealtToChampions": 30000, "totalDamageTaken": 20000, "totalMinionsKilled": 200})),
                player(2, 100, serde_json::json!({"win": true, "kills": 3, "deaths": 4, "assists": 12, "largestMultiKill": 1, "goldEarned": 9000, "totalDamageDealtToChampions": 10000, "totalDamageTaken": 35000, "totalMinionsKilled": 50})),
                player(3, 200, serde_json::json!({"kills": 4, "deaths": 6, "assists": 4, "largestMultiKill": 5, "turretKills": 2, "goldEarned": 11000, "totalDamageDealtToChampions": 20000, "totalDamageTaken": 15000, "totalMinionsKilled": 230, "neutralMinionsKilled": 20})),
                player(4, 200, serde_json::json!({"wasAfk": true, "deaths": 3, "goldEarned": 2000, "totalDamageDealtToChampions": 500, "totalDamageTaken": 3000, "totalMinionsKilled": 10}))
            ]
        }))
        .unwrap()
    }

    fn feats(detail: &MatchDetail) -> Vec<(String, Vec<Feat>)> {
        detail
            .teams
            .iter()
            .flat_map(|team| &team.players)
            .map(|line| (line.puuid.clone(), line.feats.clone()))
            .collect()
    }

    #[test]
    fn feats_name_a_lines_own_deeds_and_who_led_the_game() {
        use Feat::*;
        assert_eq!(
            feats(&match_detail(&duel(1800), &Roles::new())),
            vec![
                (
                    "p1".into(),
                    vec![
                        Legendary, Triple, MostKills, MostDamage, FirstBlood, MostTowers, MostGold
                    ]
                ),
                ("p2".into(), vec![MostAssists, MostTaken]),
                ("p3".into(), vec![Penta, MostTowers, MostCs],),
                ("p4".into(), vec![Afk]),
            ],
            "a tie leads together"
        );
        assert_eq!(
            feats(&match_detail(&duel(180), &Roles::new())),
            vec![
                ("p1".into(), vec![]),
                ("p2".into(), vec![]),
                ("p3".into(), vec![]),
                ("p4".into(), vec![Afk]),
            ],
            "a remake names only who was away"
        );
        let game = duel(1800);
        let summary = match_summary("p3", &game, &Roles::new(), &QueueKinds::new()).unwrap();
        assert_eq!(
            summary.line.feats,
            vec![Penta, MostTowers, MostCs],
            "a list row has them too"
        );
        let mut alone = game.clone();
        alone
            .participants
            .retain(|participant| participant.participant_id == 1);
        assert_eq!(
            match_summary("p1", &alone, &Roles::new(), &QueueKinds::new())
                .unwrap()
                .line
                .feats,
            vec![Legendary, Triple, FirstBlood],
            "one player's page leads nobody"
        );
    }

    fn game(created: i64, win: bool, kills: i64, deaths: i64, champion: i64, remake: bool) -> Game {
        serde_json::from_value(serde_json::json!({
            "gameId": created, "gameCreation": created, "gameDuration": if remake { 180 } else { 1800 },
            "participantIdentities": [{"participantId": 1, "player": {"puuid": "p"}}],
            "participants": [{"participantId": 1, "championId": champion, "stats": {"win": win, "kills": kills, "deaths": deaths, "assists": 2}}]
        }))
        .unwrap()
    }

    #[test]
    fn the_pace_reads_each_game_against_its_modes_average_and_skips_remakes() {
        let mode = |mut game: Game, mode: &str| {
            game.game_mode = mode.into();
            game
        };
        let games = [
            // Eleven deaths: a Rift game's double, an ARAM game's average.
            mode(game(4, true, 5, 11, 1, false), "KIWI"),
            mode(game(3, true, 5, 11, 1, false), "ARAM"),
            mode(game(2, false, 5, 11, 1, false), "CLASSIC"),
            mode(game(1, false, 0, 0, 1, true), "CLASSIC"),
            mode(game(0, false, 9, 9, 1, false), "CHERRY"),
        ];
        let pace = form_of("p", &games, &QueueKinds::new()).pace.unwrap();
        assert_eq!(pace.games, 3, "no remake, no mode without an average");
        assert!(
            (pace.deaths - 33.0 / (11.1 + 11.1 + 5.2)).abs() < 1e-9,
            "{pace:?}"
        );
        assert!((pace.assists - 6.0 / (25.6 + 25.6 + 7.5)).abs() < 1e-9);
        let arena = [mode(game(1, true, 9, 1, 1, false), "CHERRY")];
        assert_eq!(form_of("p", &arena, &QueueKinds::new()).pace, None);
    }

    #[test]
    fn a_game_with_every_player_is_scored_against_them_and_a_lone_row_against_its_mode() {
        let mut game = duel(1800);
        game.game_mode = "CLASSIC".into();
        let detail = match_detail(&game, &Roles::new());
        let scoreboard = detail.teams[0].players[0].score;
        let form = form_of("p1", std::slice::from_ref(&game), &QueueKinds::new());
        assert_eq!(form.matches[0].score, scoreboard, "the scoreboard's score");
        assert_eq!(form.source, Some(FormSource::Full));
        assert!(form.score.is_some());

        let mut alone = game.clone();
        alone.participants.retain(|row| row.participant_id == 1);
        let form = form_of("p1", &[alone.clone()], &QueueKinds::new());
        let line = score_line(&alone, &alone.participants[0], &Roles::new());
        assert_eq!(
            form.matches[0].score,
            rating::lite_score(&line, "CLASSIC", 1800).map(rating::shown)
        );
        assert_eq!(form.source, Some(FormSource::Lite));
        // Arena has no average: the game counts, unscored.
        alone.game_mode = "CHERRY".into();
        let form = form_of("p1", &[alone], &QueueKinds::new());
        assert_eq!(
            (form.games, form.matches[0].score, form.source),
            (1, None, None)
        );
        assert!(form.score.is_some(), "a strength from the result alone");
    }

    #[test]
    fn a_game_someone_else_left_is_marked_and_ones_own_is_not() {
        let game = duel(1800);
        let mate = form_of("p3", std::slice::from_ref(&game), &QueueKinds::new());
        assert!(mate.matches[0].away && mate.away == 1, "p4 left p3's side");
        let foe = form_of("p1", std::slice::from_ref(&game), &QueueKinds::new());
        assert!(foe.matches[0].away, "an enemy who left says as little");
        let gone = form_of("p4", &[game], &QueueKinds::new());
        assert!(
            !gone.matches[0].away && gone.away == 0,
            "leaving is the player's own"
        );
    }

    #[test]
    fn a_focus_reads_the_kind_of_game_being_played_and_never_mixes_in_another() {
        let mode = |mut game: Game, mode: &str| {
            game.game_mode = mode.into();
            game
        };
        let mut games: Vec<Game> = (0..10)
            .map(|at| mode(game(100 + at, true, 9, 1, 1, false), "CLASSIC"))
            .collect();
        games.extend((0..5).map(|at| mode(game(at, false, 1, 9, 2, false), "KIWI")));
        let catalog = Catalog {
            kinds: &QueueKinds::new(),
            roles: &Roles::new(),
        };
        let aram = recent_form("p", &games, &catalog, Focus::of("KIWI").as_ref());
        assert_eq!(
            (aram.family, aram.games, aram.wins),
            (Some(ModeFamily::Aram), 5, 0)
        );
        let rift = recent_form("p", &games, &catalog, Focus::of("CLASSIC").as_ref());
        assert_eq!((rift.family, rift.games), (Some(ModeFamily::Rift), 10));
        assert!(rift.score > aram.score);
        let every = recent_form("p", &games, &catalog, None);
        assert_eq!((every.family, every.games), (None, 15));
        // Four Arena games are few, and still only Arena's.
        games.extend((0..4).map(|at| mode(game(50 + at, true, 1, 1, 3, false), "CHERRY")));
        let arena = recent_form("p", &games, &catalog, Focus::of("CHERRY").as_ref());
        assert_eq!((arena.family, arena.games), (Some(ModeFamily::Arena), 4));
        let none = recent_form("p", &games, &catalog, Focus::of("URF").as_ref());
        assert_eq!(
            (none.family, none.games, none.score),
            (Some(ModeFamily::Other), 0, None),
            "no game of the mode, no strength in it"
        );
    }

    #[test]
    fn every_rotating_mode_is_a_kind_of_its_own_and_the_two_arams_one() {
        let urf = Focus::of("URF").unwrap();
        assert!(urf.covers("urf") && !urf.covers("ONEFORALL") && !urf.covers("CLASSIC"));
        assert_eq!(urf.family(), ModeFamily::Other);
        let aram = Focus::of("KIWI").unwrap();
        assert!(
            aram.covers("ARAM") && aram.covers("KIWI"),
            "ARAM and Hextech ARAM are one"
        );
        assert!(
            Focus::of("SWIFTPLAY").unwrap().covers("CLASSIC"),
            "swiftplay is the Rift"
        );
        assert_eq!(Focus::of(" "), None);
        let mode = |mut game: Game, mode: &str| {
            game.game_mode = mode.into();
            game
        };
        let games = [
            mode(game(3, true, 9, 1, 1, false), "URF"),
            mode(game(2, false, 1, 9, 1, false), "ONEFORALL"),
            mode(game(1, true, 9, 1, 1, false), "URF"),
        ];
        let catalog = Catalog {
            kinds: &QueueKinds::new(),
            roles: &Roles::new(),
        };
        let form = recent_form("p", &games, &catalog, Some(&urf));
        assert_eq!(
            (form.family, form.games, form.wins),
            (Some(ModeFamily::Other), 2, 2),
            "One for All is not URF"
        );
    }

    #[test]
    fn a_window_is_filled_by_the_forms_games_against_players_of_the_focused_kind() {
        let mode = |mut game: Game, mode: &str| {
            game.game_mode = mode.into();
            game
        };
        let kinds = QueueKinds::new();
        let mut games: Vec<Game> = (0..RECENT_GAMES as i64 - 1)
            .map(|at| mode(game(at, true, 1, 1, 1, false), "KIWI"))
            .collect();
        let mut custom = mode(game(100, true, 1, 1, 1, false), "KIWI");
        custom.game_type = "CUSTOM_GAME".into();
        games.push(custom);
        games.push(mode(game(110, true, 1, 1, 1, false), "CLASSIC"));
        assert!(
            !window_filled(&games, &kinds, Focus::of("ARAM").as_ref()),
            "a custom game takes no place"
        );
        assert!(
            window_filled(&games, &kinds, None),
            "a window's worth against players"
        );
        assert!(!window_filled(
            &games,
            &kinds,
            Focus::of("CLASSIC").as_ref()
        ));
        games.push(mode(game(120, false, 1, 1, 1, true), "ARAM"));
        assert!(
            window_filled(&games, &kinds, Focus::of("ARAM").as_ref()),
            "a remake is in the window, shown and not counted"
        );
    }

    #[test]
    fn games_from_the_server_are_scored_against_their_whole_lobby() {
        let page: crate::sgp::History = fixture("live/responses/sgp-match-history-summary.json");
        let games: Vec<Game> = page.into_page().entries.into_iter().flatten().collect();
        let puuid = games[0].participant_identities[0].player.puuid.clone();
        let form = form_of(&puuid, &games, &QueueKinds::new());
        assert_eq!(form.source, Some(FormSource::Full));
        assert!(
            form.matches
                .iter()
                .all(|game| game.remake || game.score.is_some()),
            "{:?}",
            form.matches
        );
    }

    /// The Hextech ARAM game of `fixtures/live/responses/`, as the shard's server sends it, and
    /// Soraka (16) and Morgana (25), its two support champions.
    fn healed_game() -> (Game, Roles) {
        let page: crate::sgp::History = fixture("live/responses/sgp-match-history-summary.json");
        let game = page
            .into_page()
            .entries
            .into_iter()
            .flatten()
            .next()
            .unwrap();
        let roles = Roles::from_champions([
            (16, vec![rating::Role::Support]),
            (25, vec![rating::Role::Support]),
        ]);
        (game, roles)
    }

    /// `game` as the client's own documents carry it: no healing on teammates.
    fn without_healing(mut game: Game) -> Game {
        for row in &mut game.participants {
            row.stats.total_heals_on_teammates = None;
            row.stats.total_damage_shielded_on_teammates = None;
        }
        game
    }

    fn line_of(detail: &MatchDetail, champion: i64) -> &PlayerLine {
        detail
            .teams
            .iter()
            .flat_map(|team| &team.players)
            .find(|line| line.champion_id == champion)
            .unwrap()
    }

    #[test]
    fn the_scoreboard_shows_the_clients_healing_and_scores_healing_on_teammates() {
        let (game, roles) = healed_game();
        let detail = match_detail(&game, &roles);
        let healing: Vec<(i64, i64, Option<i64>)> = [16, 25, 98, 119, 8]
            .map(|champion| {
                let line = line_of(&detail, champion);
                (champion, line.healing, line.healing_on_teammates)
            })
            .to_vec();
        // The healing is the client's own figure, the champion's own healing included: Vladimir
        // healed himself the most. Soraka healed teammates; Morgana shielded 7,941 and healed 658;
        // Shen shielded; Draven and Vladimir did neither.
        assert_eq!(
            healing,
            [
                (16, 60_536, Some(39_348)),
                (25, 19_956, Some(8_599)),
                (98, 50_332, Some(808)),
                (119, 10_350, Some(0)),
                (8, 163_277, Some(0)),
            ]
        );
        // Its two parts, for the window to name: Morgana's is mostly shields.
        let morgana = line_of(&detail, 25);
        assert_eq!(
            (morgana.heals_on_teammates, morgana.shields_on_teammates),
            (Some(658), Some(7_941))
        );
        let leaders = |detail: &MatchDetail| -> Vec<i64> {
            detail
                .teams
                .iter()
                .flat_map(|team| &team.players)
                .filter(|line| line.feats.contains(&Feat::MostHealing))
                .map(|line| line.champion_id)
                .collect()
        };
        assert_eq!(leaders(&detail), [8]);
        // Healing on teammates is one of a support's parts, read against what her champion
        // usually heals as one: Soraka healed 0.47 of the game's average damage to champions and
        // Morgana 0.10, where they usually heal 0.81 and 0.23, and both score lower for it.
        let plain = match_detail(&without_healing(game.clone()), &roles);
        let score = |detail: &MatchDetail, champion: i64| line_of(detail, champion).score;
        assert!(
            score(&detail, 16) < score(&plain, 16) && score(&detail, 25) < score(&plain, 25),
            "{:?} {:?}",
            (score(&detail, 16), score(&plain, 16)),
            (score(&detail, 25), score(&plain, 25))
        );
        // Three times as much would have lifted Soraka above her line without it.
        let mut generous = game.clone();
        for row in &mut generous.participants {
            if row.champion_id == 16 {
                row.stats.total_heals_on_teammates = Some(118_044);
            }
        }
        assert!(score(&match_detail(&generous, &roles), 16) > score(&plain, 16));
        // It is nobody else's part: Vladimir's own healing and Shen's shields add nothing.
        for champion in [98, 119, 8] {
            assert_eq!(
                line_of(&detail, champion).score,
                line_of(&plain, champion).score
            );
        }
        // The client's own copy has the same healing and the same lead, but nothing on teammates.
        assert!(
            plain
                .teams
                .iter()
                .flat_map(|team| &team.players)
                .all(|line| line.healing_on_teammates.is_none())
        );
        assert_eq!(line_of(&plain, 8).healing, 163_277);
        assert_eq!(leaders(&plain), [8]);
    }

    /// One game of `fixtures/rating/scoring-vectors.json` as the server sends it, and a catalog
    /// that lists its champions as the vector does, with the live items.
    fn vector_game(vector: &serde_json::Value, items: &[crate::model::Item]) -> (Game, Roles) {
        use serde_json::Value;
        let int = |input: &Value, key: &str| input.get(key).and_then(Value::as_i64).unwrap_or(0);
        let count = |input: &Value, key: &str| {
            input
                .get(key)
                .and_then(Value::as_f64)
                .map(|value| value.round() as i64)
        };
        let mut champions = Vec::new();
        let participants: Vec<Participant> = vector["players"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(index, player)| {
                let input = &player["input"];
                let listed: Vec<String> = player["championRoles"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|role| role.as_str().unwrap().to_owned())
                    .collect();
                champions.push((int(input, "championId"), role::champion_roles(&listed)));
                let slot = |index: usize| int(input, &format!("item{index}"));
                Participant {
                    participant_id: index as i64 + 1,
                    team_id: int(input, "teamId"),
                    champion_id: int(input, "championId"),
                    team_position: input["teamPosition"].as_str().unwrap_or("").to_owned(),
                    stats: Stats {
                        win: int(input, "win") == 1,
                        kills: int(input, "kills"),
                        deaths: int(input, "deaths"),
                        assists: int(input, "assists"),
                        gold_earned: int(input, "goldEarned"),
                        total_damage_dealt_to_champions: int(input, "totalDamageDealtToChampions"),
                        magic_damage_dealt_to_champions: int(input, "magicDamageDealtToChampions"),
                        total_damage_taken: int(input, "totalDamageTaken"),
                        damage_self_mitigated: int(input, "damageSelfMitigated"),
                        immobilize_and_kill_with_ally: count(
                            input,
                            "challenges.immobilizeAndKillWithAlly",
                        ),
                        total_heals_on_teammates: count(input, "totalHealsOnTeammates"),
                        total_damage_shielded_on_teammates: count(
                            input,
                            "totalDamageShieldedOnTeammates",
                        ),
                        vision_score: int(input, "visionScore"),
                        was_afk: int(input, "wasAfk") == 1,
                        role_bound_item: int(input, "roleBoundItem"),
                        item0: slot(0),
                        item1: slot(1),
                        item2: slot(2),
                        item3: slot(3),
                        item4: slot(4),
                        item5: slot(5),
                        item6: slot(6),
                        ..Stats::default()
                    },
                    ..Participant::default()
                }
            })
            .collect();
        let game = Game {
            game_id: 1,
            game_mode: vector["mode"].as_str().unwrap().to_owned(),
            game_duration: int(vector, "secs"),
            queue_id: int(vector, "queue"),
            participants,
            ..Game::default()
        };
        let mut roles = Roles::of(&[], items);
        roles.champions = champions.into_iter().collect();
        (game, roles)
    }

    #[test]
    fn every_scoring_vector_is_scored_as_the_analysis_scored_it() {
        let vectors: serde_json::Value = fixture("rating/scoring-vectors.json");
        let items: Vec<crate::model::Item> = fixture("live/static/items.json");
        let (mut lines, mut worst) = (0, 0.0f64);
        for vector in vectors["games"].as_array().unwrap() {
            let (game, roles) = vector_game(vector, &items);
            let mode = game.game_mode.as_str();
            let scored: Vec<rating::Line> = game
                .participants
                .iter()
                .map(|row| score_line(&game, row, &roles))
                .collect();
            let exact = rating::exact_scores(&scored, mode);
            let detail = match_detail(&game, &roles);
            let players = vector["players"].as_array().unwrap();
            assert_eq!(players.len(), 10);
            for (index, (participant, player)) in game.participants.iter().zip(players).enumerate()
            {
                let line = &scored[index];
                let expected = &player["expected"];
                let what = format!(
                    "{mode} {} champion {}",
                    game.game_duration, participant.champion_id
                );
                let decision = role::decide(&game, participant, &roles);
                assert_eq!(
                    decision.role.map(rating::Role::key),
                    expected["role"].as_str(),
                    "{what}"
                );
                assert_eq!(
                    decision.step.key(),
                    expected["step"].as_str().unwrap(),
                    "{what}"
                );
                assert_eq!(
                    decision.position.map_or("", Position::key),
                    expected["position"].as_str().unwrap_or(""),
                    "{what}"
                );
                worst = worst.max((exact[index] - expected["score"].as_f64().unwrap()).abs());
                let lite = rating::lite_score(line, mode, game.game_duration).unwrap();
                worst = worst.max((lite - expected["lite"].as_f64().unwrap()).abs());
                assert_eq!(
                    rating::shown(lite),
                    expected["liteShown"].as_f64().unwrap(),
                    "{what}"
                );
                // The scoreboard: shown to a tenth, graded on it, awarded as scored.
                let shown = detail
                    .teams
                    .iter()
                    .flat_map(|team| &team.players)
                    // Swiftplay lets both sides pick a champion.
                    .find(|row| {
                        row.champion_id == participant.champion_id
                            && row.win == participant.stats.win
                    })
                    .unwrap();
                assert_eq!(shown.score, expected["shown"].as_f64(), "{what}");
                assert_eq!(
                    shown
                        .grade
                        .map(|grade| rating::GRADE_LETTERS[usize::from(grade)]),
                    expected["grade"].as_str(),
                    "{what}"
                );
                let award = shown.award.map(|award| match award {
                    Award::Mvp => "MVP",
                    Award::Svp => "SVP",
                });
                assert_eq!(award, expected["award"].as_str(), "{what}");
                lines += 1;
            }
        }
        assert_eq!(lines, 300);
        assert!(worst < 1e-9, "worst difference {worst:e}");
    }

    #[test]
    fn the_strength_reads_a_game_as_the_scoreboard_scores_it() {
        let (game, roles) = healed_game();
        let soraka = line_of(&match_detail(&game, &roles), 16).clone();
        let plain = line_of(&match_detail(&without_healing(game.clone()), &roles), 16).clone();
        let catalog = Catalog {
            kinds: &QueueKinds::new(),
            roles: &roles,
        };
        let form = recent_form(&soraka.puuid, std::slice::from_ref(&game), &catalog, None);
        assert_ne!(soraka.score, plain.score);
        assert_eq!(
            form.matches[0].score, soraka.score,
            "healing on teammates included, as the models were measured"
        );
    }

    #[test]
    fn streaks_averages_and_pools_ignore_remakes() {
        let games = [
            game(5, true, 10, 0, 1, false),
            game(4, false, 0, 0, 1, true),
            game(3, true, 4, 2, 2, false),
            game(2, false, 1, 5, 1, false),
            game(1, true, 1, 1, 1, false),
        ];
        let form = form_of("p", &games, &QueueKinds::new());
        assert_eq!((form.games, form.wins, form.streak), (4, 3, 2));
        assert_eq!(form.kills, 4.0);
        assert_eq!(form.deaths, 2.0);
        assert_eq!(
            form.champions[0],
            ChampionForm {
                champion_id: 1,
                games: 3,
                wins: 2
            }
        );
        assert_eq!(form.matches.len(), 5);
        assert!(form.matches[1].remake);
    }

    #[test]
    fn custom_games_do_not_count_toward_form() {
        let mut custom = game(9, false, 0, 10, 1, false);
        custom.game_type = "CUSTOM_GAME".into();
        let form = form_of(
            "p",
            &[custom, game(5, true, 10, 0, 1, false)],
            &QueueKinds::new(),
        );
        assert_eq!((form.games, form.wins, form.matches.len()), (1, 1, 1));
        let many: Vec<Game> = (0..60).map(|at| game(at, true, 1, 1, 1, false)).collect();
        let form = form_of("p", &many, &QueueKinds::new());
        assert_eq!(form.matches.len(), 50, "the newest fifty only");
        assert_eq!(form.matches[0].started_at, 59);
    }

    #[test]
    fn an_empty_history_is_all_zero() {
        let form = form_of("p", &[], &QueueKinds::new());
        assert_eq!(
            (form.games, form.wins, form.streak, form.kills),
            (0, 0, 0, 0.0)
        );
        assert_eq!(scope_of("p", &[], &QueueKinds::new()), FormScope::default());
    }

    /// The live catalog's kinds of queue (16.19, `fixtures/live/ranked/queues.json`).
    fn live_kinds() -> QueueKinds {
        let queues: Vec<crate::model::Queue> = fixture("live/ranked/queues.json");
        queues
            .iter()
            .map(|queue| (queue.id, crate::catalog::queue_kind(queue)))
            .collect()
    }

    /// A Tencent client's own list on GZ100 (16.19, 2026-10-06): thirty games, the newest two of
    /// them custom (an all-random ARAM lobby and a Hextech ARAM one), the rest Hextech ARAM with
    /// three remakes.
    fn client_list() -> Vec<Game> {
        fixture::<MatchList>("live/history/client-list-gz100.json")
            .games
            .games
    }

    #[test]
    fn form_reads_every_game_against_players_a_short_measured_list_holds() {
        let (games, kinds) = (client_list(), live_kinds());
        let form = form_of("PUUID-0001", &games, &kinds);
        let scope = scope_of("PUUID-0001", &games, &kinds);
        assert_eq!(
            (scope.listed, scope.custom, scope.bots, scope.remakes),
            (30, 2, 0, 3)
        );
        // Thirty listed, fewer than the window: every one against players, the custom two left out.
        assert_eq!(form.matches.len(), 28);
        // The newest twenty of them showed as 10胜8负 · 56% when the window was twenty.
        assert_eq!((form.games, form.wins), (25, 13));
        assert!(
            form.matches.iter().all(|game| games
                .iter()
                .any(|listed| listed.game_id == game.game_id
                    && game_kind(listed, &kinds) == GameKind::Matched)),
            "custom games are passed over, not shown"
        );
        assert_eq!(
            form.matches.iter().filter(|game| game.remake).count(),
            3,
            "remakes are shown and not counted"
        );
    }

    #[test]
    fn games_against_the_computer_are_passed_over_like_custom_games() {
        let kinds = live_kinds();
        let mut games = client_list();
        // Co-op vs AI (VersusAi), Doom Bots (PvP, but NIGHTMARE_BOT) and the tutorial.
        games[2].queue_id = 870;
        games[3].queue_id = 4220;
        games[4].game_type = "TUTORIAL_GAME".into();
        // Thirty games more against players, older than the list's, so the window can fill.
        let (template, oldest) = (games[5].clone(), games[29].game_creation);
        for extra in 1..=30 {
            let mut older = template.clone();
            older.game_id = template.game_id + 1_000_000 + extra;
            older.game_creation = oldest - extra * 3_600_000;
            games.push(older);
        }
        assert_eq!(
            [&games[0], &games[2], &games[3], &games[4], &games[5]]
                .map(|game| game_kind(game, &kinds)),
            [
                GameKind::Custom,
                GameKind::Bots,
                GameKind::Bots,
                GameKind::Bots,
                GameKind::Matched
            ]
        );
        let form = form_of("PUUID-0001", &games, &kinds);
        let scope = scope_of("PUUID-0001", &games, &kinds);
        assert_eq!((scope.custom, scope.bots), (2, 3));
        assert_eq!(
            form.matches.len(),
            RECENT_GAMES,
            "the window reaches further back"
        );
        assert!(form.matches.iter().all(|game| {
            ![games[2].game_id, games[3].game_id, games[4].game_id].contains(&game.game_id)
        }));
        assert_eq!(form.matches[0].game_id, games[5].game_id);
        // Fifty against players, none of the five passed over among them: the fiftieth is the
        // list's 55th game.
        assert_eq!(
            form.matches.last().map(|game| game.game_id),
            Some(games[54].game_id)
        );
    }

    #[test]
    fn a_games_own_type_decides_before_its_queue() {
        let kinds = live_kinds();
        let mut custom = game(1, true, 1, 1, 1, false);
        custom.game_type = "CUSTOM_GAME".into();
        custom.queue_id = 450;
        assert_eq!(
            game_kind(&custom, &kinds),
            GameKind::Custom,
            "a custom ARAM"
        );
        let mut unlisted = game(1, true, 1, 1, 1, false);
        unlisted.queue_id = 987_654;
        assert_eq!(game_kind(&unlisted, &kinds), GameKind::Matched);
        assert_eq!(
            game_kind(&unlisted, &QueueKinds::new()),
            GameKind::Matched,
            "without a catalog"
        );
        let summary = match_summary("p", &custom, &Roles::new(), &kinds).unwrap();
        assert_eq!(summary.kind, GameKind::Custom, "a list row says it too");
    }

    #[test]
    fn match_detail_groups_ten_players_into_two_teams() {
        let game: Game = fixture("live/ranked/match-game.json");
        let detail = match_detail(&game, &Roles::new());
        assert_eq!(detail.teams.len(), 2);
        assert_eq!(
            detail
                .teams
                .iter()
                .map(|team| team.players.len())
                .sum::<usize>(),
            game.participants.len()
        );
        assert_eq!(detail.teams.iter().filter(|team| team.win).count(), 1);
        let kills: i64 = game
            .participants
            .iter()
            .map(|participant| participant.stats.kills)
            .sum();
        assert_eq!(
            detail.teams.iter().map(|team| team.kills).sum::<i64>(),
            kills
        );
    }

    #[test]
    fn a_full_scoreboard_scores_every_line_and_names_one_mvp_and_one_svp() {
        let game: Game = fixture("live/ranked/match-game.json");
        let detail = match_detail(&game, &Roles::new());
        let lines: Vec<&PlayerLine> = detail.teams.iter().flat_map(|team| &team.players).collect();
        assert!(lines.iter().all(|line| {
            line.score
                .is_some_and(|score| (0.0..=10.0).contains(&score))
        }));
        let awards = |award: Award| {
            lines
                .iter()
                .filter(|line| line.award == Some(award))
                .count()
        };
        assert_eq!((awards(Award::Mvp), awards(Award::Svp)), (1, 1));
        let mvp = lines
            .iter()
            .find(|line| line.award == Some(Award::Mvp))
            .unwrap();
        assert!(
            mvp.win
                && lines
                    .iter()
                    .filter(|line| line.win)
                    .all(|line| line.score <= mvp.score)
        );
        for team in &detail.teams {
            let share: f64 = team
                .players
                .iter()
                .filter_map(|line| line.damage_share)
                .sum();
            assert!(
                (share - 1.0).abs() < 1e-9,
                "a team's damage shares add up to one"
            );
            assert!(team.players.iter().all(|line| {
                line.kill_participation
                    .is_some_and(|kp| (0.0..=1.0).contains(&kp))
            }));
        }
    }

    #[test]
    fn a_remake_gets_no_scores() {
        let mut game: Game = fixture("live/ranked/match-game.json");
        game.game_duration = 200;
        let detail = match_detail(&game, &Roles::new());
        assert!(
            detail
                .teams
                .iter()
                .flat_map(|team| &team.players)
                .all(|line| line.score.is_none() && line.award.is_none())
        );
    }

    fn match_of(game_id: i64, champion_id: i64, win: bool, remake: bool) -> RecentMatch {
        RecentMatch {
            game_id,
            queue_id: 420,
            champion_id,
            win,
            remake,
            kills: 0,
            deaths: 0,
            assists: 0,
            started_at: 0,
            score: None,
            away: false,
        }
    }

    #[test]
    fn a_picks_games_are_its_counted_games_within_the_whole_window() {
        // Eleven games with 64: one a remake. Counted from every game, not the five most played.
        let mut matches: Vec<RecentMatch> = (0..10)
            .map(|index| match_of(index, 64, index % 3 == 0, false))
            .collect();
        matches.push(match_of(10, 64, true, true));
        matches.extend((11..20).map(|index| match_of(index, 157, true, false)));
        let form = RecentForm {
            games: 19,
            matches,
            champions: Vec::new(),
            ..RecentForm::default()
        };
        let mastery = Mastery {
            level: 12,
            points: 98_765,
            last_played: 1_795_000_000_000,
        };
        assert_eq!(
            pick_stats(&form, 64, Some(mastery)),
            Some(PickStats {
                champion_id: 64,
                games: 10,
                wins: 4,
                window: 19,
                mastery: Some(mastery),
            }),
            "the remake is left out, as the window's own count leaves it out"
        );
        let none_with = pick_stats(&form, 1, None).unwrap();
        assert_eq!(
            (none_with.games, none_with.wins, none_with.window),
            (0, 0, 19)
        );
        assert_eq!(pick_stats(&form, 0, None), None, "no champion on the seat");
        assert_eq!(
            pick_stats(&RecentForm::default(), 64, None).map(|pick| pick.window),
            Some(0),
            "a player with none of the kind of game being played"
        );
    }

    #[test]
    fn a_game_shows_the_record_of_the_ranked_queue_it_is_ranked_by_and_only_on_the_rift() {
        use GameKind::{Bots, Custom, Matched};
        let queue = |id: i64, mode: &str, kind: GameKind| record_queue(id, mode, kind, false);
        assert_eq!(queue(420, "CLASSIC", Matched), Some(RecordQueue::Solo));
        assert_eq!(queue(440, "CLASSIC", Matched), Some(RecordQueue::Flex));
        // Draft, blind, quickplay, Swiftplay and Clash (which the catalog also calls ranked).
        for (id, mode) in [
            (400, "CLASSIC"),
            (430, "CLASSIC"),
            (490, "CLASSIC"),
            (480, "SWIFTPLAY"),
            (700, "CLASSIC"),
        ] {
            assert_eq!(
                queue(id, mode, Matched),
                Some(RecordQueue::SoloElseFlex),
                "{id}"
            );
        }
        // ARAM Clash is ranked in the catalog too, and ARAM all the same.
        for (id, mode) in [
            (450, "ARAM"),
            (2400, "KIWI"),
            (720, "ARAM"),
            (1700, "CHERRY"),
            (900, "URF"),
        ] {
            assert_eq!(queue(id, mode, Matched), None, "{id}");
        }
        assert_eq!(queue(3110, "CLASSIC", Custom), None, "a custom draft");
        assert_eq!(queue(870, "SWIFTPLAY", Bots), None, "co-op vs AI");
        assert_eq!(
            record_queue(430, "CLASSIC", Matched, true),
            None,
            "the session's own word"
        );
        assert_eq!(
            queue(420, "", Matched),
            Some(RecordQueue::Solo),
            "known by its id before the catalog"
        );
        assert_eq!(queue(430, "", Matched), None, "a mode not known yet");
    }

    #[test]
    fn a_ranked_game_shows_its_own_queues_rank_and_other_games_the_one_played() {
        let rank = |tier: Tier, wins: i64, losses: i64| Rank {
            tier,
            division: Some("II".into()),
            lp: 50,
            wins,
            losses,
        };
        let ranked = Ranked {
            solo: Some(rank(Tier::Diamond, 123, 113)),
            flex: Some(rank(Tier::Silver, 3, 2)),
        };
        let record = |ranked: &Ranked, queue| {
            ranked_record(ranked, queue)
                .map(|record| (record.queue, record.rank.map(|rank| (rank.tier, rank.wins))))
        };
        assert_eq!(
            record(&ranked, RecordQueue::Solo),
            Some((RankedQueue::Solo, Some((Tier::Diamond, 123))))
        );
        assert_eq!(
            record(&ranked, RecordQueue::Flex),
            Some((RankedQueue::Flex, Some((Tier::Silver, 3))))
        );
        assert_eq!(
            record(&ranked, RecordQueue::SoloElseFlex),
            Some((RankedQueue::Solo, Some((Tier::Diamond, 123))))
        );
        let flex_only = Ranked {
            solo: Some(rank(Tier::Gold, 0, 0)),
            ..ranked.clone()
        };
        assert_eq!(
            record(&flex_only, RecordQueue::SoloElseFlex),
            Some((RankedQueue::Flex, Some((Tier::Silver, 3)))),
            "outside ranked, a rank without games this time round is passed over"
        );
        assert_eq!(
            record(&flex_only, RecordQueue::Solo),
            Some((RankedQueue::Solo, Some((Tier::Gold, 0)))),
            "a Solo/Duo game shows its own rank all the same"
        );
        let solo_only = Ranked {
            flex: None,
            ..ranked.clone()
        };
        assert_eq!(
            record(&solo_only, RecordQueue::Flex),
            Some((RankedQueue::Flex, None)),
            "unranked in Flex: a Flex game shows that, not the Solo/Duo rank"
        );
        assert_eq!(record(&Ranked::default(), RecordQueue::SoloElseFlex), None);
    }

    #[test]
    fn mastery_reads_the_clients_rows_by_champion() {
        #[derive(serde::Deserialize)]
        struct Capture {
            rows: Vec<ChampionMastery>,
        }
        let capture: Capture = crate::test_support::fixture("live/mastery/champion-mastery.json");
        let masteries = masteries(capture.rows);
        assert_eq!(masteries.len(), 4);
        assert_eq!(
            masteries.get(&157),
            Some(&Mastery {
                level: 20,
                points: 190_149,
                last_played: 1_795_438_178_000,
            })
        );
        assert_eq!(
            masteries[&166].points, 148,
            "the fewest of the player's 173 rows"
        );
        assert_eq!(
            masteries.get(&1),
            None,
            "a champion without points is not listed"
        );
    }
}
