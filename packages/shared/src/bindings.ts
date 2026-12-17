// Generated from crates/core by `UPDATE_BINDINGS=1 cargo test -p winer-core bindings`. Do not edit.

export type Snapshot = { 
/**
 * The revision of the last patch applied; updates at or below it are stale.
 */
rev: number, connection: Connection, me: Me | null, phase: Phase, champSelect: ChampSelectView | null, game: GameView | null, 
/**
 * `None` until the client has listed the friends once.
 */
friends: FriendsView | null, 
/**
 * The party, while the client shows the lobby (in it, in queue, match found).
 */
lobby: LobbyView | null, 
/**
 * The experimental WeGame source (`wegame`): its login as winer knows it; `None` while the
 * feature is off.
 */
wegame: WegameStatus | null, };

export type Update = { rev: number, patch: Patch, };

export type Patch = { "key": "connection", "value": Connection } | { "key": "me", "value": Me | null } | { "key": "phase", "value": Phase } | { "key": "champSelect", "value": ChampSelectView | null } | { "key": "game", "value": GameView | null } | { "key": "friends", "value": FriendsView | null } | { "key": "lobby", "value": LobbyView | null } | { "key": "wegame", "value": WegameStatus | null };

export type Event = { "type": "update", "data": Update } | { "type": "notice", "data": Notice } | { "type": "settings", "data": Settings } | { "type": "gameData" } | { "type": "openHistory", "data": { puuid: string, } } | { "type": "postGame", "data": { gameId: number, } };

export type Connection = { "status": "searching" } | { "status": "accessDenied" } | { "status": "connecting", port: number, } | { "status": "connected", port: number, platformId: string, };

export type Phase = "None" | "Lobby" | "Matchmaking" | "CheckedIntoTournament" | "ReadyCheck" | "ChampSelect" | "GameStart" | "FailedToLaunch" | "InProgress" | "Reconnect" | "WaitingForStats" | "PreEndOfGame" | "EndOfGame" | "TerminatedInError" | "Unknown";

export type RiotId = { gameName: string, tagLine: string, };

export type Me = { puuid: string, name: RiotId | null, level: number, iconId: number, ranked: Ranked, };

export type Tier = "IRON" | "BRONZE" | "SILVER" | "GOLD" | "PLATINUM" | "EMERALD" | "DIAMOND" | "MASTER" | "GRANDMASTER" | "CHALLENGER";

export type Rank = { tier: Tier, 
/**
 * `I`–`IV`; absent from Master upwards.
 */
division: string | null, lp: number, wins: number, losses: number, };

export type Ranked = { solo: Rank | null, flex: Rank | null, };

export type Position = "top" | "jungle" | "middle" | "bottom" | "utility";

export type ChampSelectView = { gameId: number, queueId: number, timer: TimerView, myTeam: Array<Seat>, theirTeam: Array<Seat>, myBans: Array<number>, theirBans: Array<number>, 
/**
 * ARAM's shared bench, and whether this mode has one.
 */
benchEnabled: boolean, bench: Array<number>, rerollsRemaining: number, 
/**
 * The callout as it would be sent now, one chat line per rated teammate.
 */
callout: Array<string>, 
/**
 * The local team's side; `None` where the mode has none (Arena, Swarm).
 */
side: Side | null, 
/**
 * Champions worth considering for the local player's pick, best first (`recommend`); empty
 * where suggestions do not apply or are switched off.
 */
recommendations: Array<Recommendation>, 
/**
 * The local player's champion's runes and spells (`loadout::LoadoutView`); absent where the
 * kind of game has none to choose, or before a champion is in hand. Boxed: it is the largest
 * part of the view, and the view travels inside every update.
 */
loadout?: LoadoutView, 
/**
 * The marked teammates the alert names (`settings::MarkSettings`), those whose identity the
 * client hides among them; empty while the alert is off. Never an enemy: the alert waits for
 * the game to load for those, and the plugin draws this list in the client.
 */
marked: Array<MarkedPlayer>, };

export type TimerView = { phase: string, 
/**
 * Epoch milliseconds at which the phase ends; zero when it never does.
 */
endsAt: number, totalMs: number, };

export type GameView = { gameId: number, queueId: number, 
/**
 * In the client's order: on a map of two sides, blue first.
 */
teams: Array<Array<Seat>>, 
/**
 * The teams are the blue and the red side; Arena's and Swarm's are not.
 */
sides: boolean, 
/**
 * The in-game callout's enemy lines as they would be typed now: the enemy to watch and the one
 * to go after (`callout::game_lines`); empty where there is nobody to talk about.
 */
callout: Array<string>, 
/**
 * The team's own lines, every rated teammate by champion (`callout::ally_lines`); empty
 * likewise.
 */
allyCallout: Array<string>, 
/**
 * The marked players the alert names while the game is loaded and running
 * (`settings::MarkSettings`): the user's team, and the enemies when that switch is on; empty
 * while the alert is off, and after the game. Drawn in winer's window and the match details
 * panel only, never in the client.
 */
marked: Array<MarkedPlayer>, };

export type Seat = { 
/**
 * Absent for hidden players (enemies before load, anonymised ranked lobbies) and bots.
 */
puuid: string | null, name: RiotId | null, championId: number, 
/**
 * The champion shown is a declared intent, not a pick.
 */
intent: boolean, position: Position | null, spells: [number, number], isSelf: boolean, 
/**
 * Players sharing a number came as one premade party.
 */
premade: number | null, 
/**
 * The party was read from the players' recent games together (`analysis::infer_parties`),
 * not from the lobby or the game: likely, not certain.
 */
premadeInferred: boolean, 
/**
 * The user's own note on the player (`notes`).
 */
note: PlayerNote | null, 
/**
 * The local player was sent to a lane they did not ask for (`automation::autofilled`).
 */
autofilled: boolean, stats: PlayerStats, 
/**
 * Recent form and the tier it earns within the team; absent until stats arrive.
 */
rating: SeatRating | null, 
/**
 * The seat's cell in champ select (`ChampSelectPlayer::cell_id`), which a quick phrase names
 * (`Service::send_phrase`); absent in a running game.
 */
cellId?: number, 
/**
 * How the player has done with the champion on the seat (`analysis::pick_stats`); absent until
 * stats arrive, and while the seat has no champion.
 */
pick?: PickStats, 
/**
 * The ranked queue the game is ranked by and the player's rank and record in it
 * (`analysis::ranked_record`), shown in place of their best rank; absent where the game is not
 * one of the Rift's against players, and, in a game outside ranked, where the player has no
 * ranked games.
 */
rankedRecord?: RankedRecord, 
/**
 * WeGame's record of the player with the champion on the seat (`wegame`), or why there is
 * none; absent while the experimental source is off, logged out, expired or paused, and while
 * the seat has no champion. In champ select only the user's own team has one.
 */
career?: CareerLookup, };

export type MarkedPlayer = { puuid: string, 
/**
 * The seat's Riot ID, else the one their record has, else the one the mark was saved under.
 */
name: RiotId | null, tag: NoteTag, 
/**
 * The note's text; may be empty.
 */
text: string, 
/**
 * On the user's team.
 */
ally: boolean, 
/**
 * The seat's place in its team as drawn, counted from 1: champ select's floor (楼层).
 */
place: number, championId: number, };

export type PickStats = { championId: number, 
/**
 * Counted games with the champion within the window, remakes left out.
 */
games: number, wins: number, 
/**
 * The window's counted games (`RecentForm::games`): zero where the player has none of the kind
 * of game being played.
 */
window: number, 
/**
 * Absent while the player's mastery is not read, or could not be.
 */
mastery: Mastery | null, };

export type Mastery = { 
/**
 * Zero, with no points, where the player has never earned any with the champion: the client
 * lists only champions with points.
 */
level: number, points: number, 
/**
 * Epoch milliseconds of the champion's last game; zero where there is none.
 */
lastPlayed: number, };

export type RankedQueue = "solo" | "flex";

export type RankedRecord = { queue: RankedQueue, 
/**
 * The player's rank in that queue with its wins and losses, from the client's ranked data;
 * absent where they are unranked in it.
 */
rank: Rank | null, };

export type SeatRating = { 
/**
 * 0–10, see `rating::form_score`.
 */
score: number, 
/**
 * 0 is the best of `tiers` tiers.
 */
tier: number, tiers: number, 
/**
 * The tier's name in the user's words (`峡谷公务员` by default).
 */
label: string, 
/**
 * The grade, 0 (S+) to 7 (F), when the scheme grades on fixed bands instead of ranking the
 * team (峡谷八档); it is then the same number as `tier`.
 */
grade: number | null, 
/**
 * What recent games say beyond the tier (`版本答案`), when titles are on and one applies.
 */
title: string | null, 
/**
 * A line about the tier for the chat and the tooltip (`稳得离谱，能C还能活`).
 */
quip: string | null, };

export type PlayerStats = { "state": "loading" } | { "state": "hidden" } | { "state": "failed", message: string, } | { "state": "ready" } & PlayerSummary;

export type PlayerSummary = { puuid: string, name: RiotId | null, level: number, iconId: number, 
/**
 * The profile is private: rank and history are not shown to others.
 */
private: boolean, ranked: Ranked, recent: RecentForm, 
/**
 * Worked out from what this machine kept (`history_store`) without the server confirming the
 * newest games now (no client, or the server too busy): when they were last confirmed, epoch
 * milliseconds. `None` while it is up to date.
 */
asOf: number | null, };

export type RecentForm = { 
/**
 * Counted games: remakes are left out of every figure below.
 */
games: number, wins: number, kills: number, deaths: number, assists: number, 
/**
 * `+n` for n wins in a row, `-n` for n losses.
 */
streak: number, 
/**
 * Newest first.
 */
matches: Array<RecentMatch>, 
/**
 * Most played first.
 */
champions: Array<ChampionForm>, 
/**
 * The recent strength, 0–10 (`rating::strength`); absent without a counted game.
 */
score: number | null, 
/**
 * How the counted games were scored; absent when none could be.
 */
source: FormSource | null, 
/**
 * The kind of game the figures were narrowed to, the one being played; absent when they read
 * every kind (`analysis::recent_form`).
 */
family: ModeFamily | null, 
/**
 * Counted games in which someone else left or idled, which weigh less in the strength.
 */
away: number, };

export type RecentMatch = { gameId: number, queueId: number, championId: number, win: boolean, remake: boolean, kills: number, deaths: number, assists: number, 
/**
 * Epoch milliseconds.
 */
startedAt: number, 
/**
 * 0–10, the game's score as the strength reads it: the scoreboard's, against the game's other
 * players, or against the mode's average line where only this player's row is known
 * (`RecentForm::source`). Absent for a remake and a mode with no average.
 */
score: number | null, 
/**
 * Someone else in the game left or idled (the shard's server says so).
 */
away: boolean, };

export type FormSource = "full" | "lite";

export type ModeFamily = "rift" | "aram" | "arena" | "other";

export type ChampionForm = { championId: number, games: number, wins: number, };

export type MatchPage = { puuid: string, begin: number, 
/**
 * Where the next page starts: after the places this one holds, which are fewer than were
 * asked for while the shard's server is too busy for that many.
 */
next: number, games: Array<MatchSummary>, 
/**
 * The page came back as full as it was asked of its source, so there may be more.
 */
hasMore: boolean, source: HistorySource, 
/**
 * Some of the page came from the history kept on this machine (`history_store`): when the
 * player's newest games were last confirmed with the server, epoch milliseconds. `None` for a
 * page read just now, all of it, from the server or the client.
 */
checkedAt: number | null, 
/**
 * The newest games could not be confirmed now (no client, or the server too busy for them):
 * newer games than those kept may exist.
 */
unconfirmed: boolean, 
/**
 * The places kept on this machine end here before the history does, and there is no client
 * to read on from: `next` is how many there are.
 */
partial: boolean, };

export type HistorySource = "server" | "client";

export type Side = "blue" | "red";

export type MatchSummary = { gameId: number, queueId: number, gameMode: string, startedAt: number, 
/**
 * Seconds.
 */
duration: number, line: PlayerLine, 
/**
 * Against players, against the computer, or a custom game (`analysis::game_kind`).
 */
kind: GameKind, };

export type MatchDetail = { gameId: number, queueId: number, gameMode: string, gameVersion: string, startedAt: number, duration: number, teams: Array<TeamDetail>, };

export type PostGameView = { 
/**
 * The local player's line, with the game's kind, which the share card's queue name reads.
 */
game: MatchSummary, 
/**
 * Both teams, as History's scoreboard holds them: the report shows the user's own team alone,
 * while the share card the user picks may show both.
 */
detail: MatchDetail, 
/**
 * The scoreboard is the client's own copy, read because the shard's server had none in time:
 * it says nothing of healing and shielding on teammates, so a support's and a tank's scores,
 * and the award, may differ from what History shows of the game later.
 */
fromClient: boolean, };

export type TeamDetail = { teamId: number, win: boolean, bans: Array<number>, kills: number, gold: number, towers: number, dragons: number, barons: number, players: Array<PlayerLine>, };

export type PlayerLine = { puuid: string, name: RiotId | null, iconId: number, championId: number, championLevel: number, position: Position | null, 
/**
 * What the line played in this game (`role::game_role`), shown as a chip; absent where the
 * client's catalog does not name the champion's role.
 */
role: Role | null, spells: [number, number], items: [number, number, number, number, number, number, number], 
/**
 * Arena and Hextech ARAM augments, in the order picked.
 */
augments: Array<number>, keystone: number, subStyle: number, kills: number, deaths: number, assists: number, cs: number, gold: number, damage: number, damageTaken: number, 
/**
 * Healing done, the champion's own included, as the client's scoreboard shows it.
 */
healing: number, 
/**
 * Healing and shielding on teammates, which a support's score counts (`rating`); absent where
 * the game came from the client's own documents, which do not carry it. With the shields it
 * can pass `healing`, which counts none: the two parts below say so.
 */
healingOnTeammates: number | null, 
/**
 * Its two parts: the healing on teammates and the damage shielded on them.
 */
healsOnTeammates: number | null, shieldsOnTeammates: number | null, vision: number, largestMultiKill: number, win: boolean, remake: boolean, 
/**
 * Arena placement, 1–8.
 */
placement: number | null, 
/**
 * Share of the team's damage to champions, 0–1. Only a full scoreboard knows the team.
 */
damageShare: number | null, 
/**
 * Kills plus assists over the team's kills, 0–1.
 */
killParticipation: number | null, 
/**
 * 0–10, see `rating::game_scores`; absent for remakes and single-player pages.
 */
score: number | null, 
/**
 * The score's grade on `rating::GAME_GRADES`, 0 (S+) to 7 (F).
 */
grade: number | null, award: Award | null, 
/**
 * What the line did that a badge names, most telling first (see [`Feat`]).
 */
feats: Array<Feat>, };

export type Award = "mvp" | "svp";

export type Feat = "afk" | "penta" | "quadra" | "legendary" | "triple" | "mostKills" | "mostDamage" | "firstBlood" | "mostTowers" | "mostAssists" | "mostHealing" | "mostGold" | "mostTaken" | "mostCs" | "double";

export type GameData = { champions: Array<ChampionInfo>, items: Array<AssetInfo>, spells: Array<AssetInfo>, 
/**
 * Runes and rune styles together; their ids never collide.
 */
perks: Array<AssetInfo>, 
/**
 * Arena and Hextech ARAM augments.
 */
augments: Array<AugmentInfo>, queues: Array<QueueInfo>, 
/**
 * The summoner spells each kind of game offers (`catalog::mode_spells`), for the 我的方案 dialog.
 */
modeSpells: Array<ModeSpells>, };

export type ChampionInfo = { id: number, 
/**
 * As the client shows it (`黑暗之女` in zh_CN).
 */
name: string, 
/**
 * The short form (`安妮`); the same as `name` where the locale has none.
 */
shortName: string, alias: string, icon: string, };

export type AssetInfo = { id: number, name: string, 
/**
 * An LCU asset path, served to the window through the `lcu` protocol.
 */
icon: string, };

export type AugmentInfo = { id: number, name: string, icon: string, rarity: Rarity | null, };

export type Rarity = "silver" | "gold" | "prismatic";

export type AugmentDetail = { id: number, description: string, };

export type QueueInfo = { id: number, name: string, gameMode: string, ranked: boolean, };

export type Notice = { 
/**
 * Epoch milliseconds.
 */
at: number, kind: NoticeKind, };

export type NoticeKind = { "kind": "accepted" } | { "kind": "declared", championId: number, } | { "kind": "picked", championId: number, locked: boolean, } | { "kind": "banned", championId: number, } | { "kind": "playedAgain" } | { "kind": "swapped", championId: number, } | { "kind": "calledOut", lines: number, } | { "kind": "presenceRestored", availability: string, } | { "kind": "presenceRefused" } | { "kind": "foreignLoader", program: string, yielded: boolean, } | { "kind": "diagnosticsFailed", version: string, failed: number, } | { "kind": "failed", action: string, message: string, } | { "kind": "detailsFullScreen" } | { "kind": "loadoutApplied", championId: number, runes: LoadoutOrigin | null, spells: LoadoutOrigin | null, 
/**
 * Runes were to go up, but no page could take them.
 */
noPage: boolean, 
/**
 * Halves the player changed themselves for the champion, or put up from a panel, and
 * still had: left as they are.
 */
kept: Array<LoadoutPart>, } | { "kind": "itemSetWritten", championId: number, origin: LoadoutOrigin, } | { "kind": "itemSetsFull" } | { "kind": "rewardsClaimed", claimed: number, left: number, } | { "kind": "rewardsFailed", failed: number, } | { "kind": "typedInGame", lines: number, } | { "kind": "typingStopped", lines: number, reason: CalloutSkip, } | { "kind": "calloutSkipped", reason: CalloutSkip, } | { "kind": "comebackSent", place: ComebackPlace, messages: number, message: number | null, } | { "kind": "comebackStopped", place: ComebackPlace, sent: number, reason: CalloutSkip, message: number | null, } | { "kind": "comebackSkipped", place: ComebackPlace, reason: CalloutSkip, message: number | null, spacingMs: number | null, } | { "kind": "phraseSent", trigger: PhraseTrigger, } | { "kind": "phraseSkipped", reason: PhraseSkip, trigger: PhraseTrigger, spacingMs: number | null, } | { "kind": "postGameSent", lines: number, } | { "kind": "postGameStopped", sent: number, total: number, reason: CalloutSkip, } | { "kind": "postGameSkipped", reason: CalloutSkip, } | { "kind": "markedPlayers", allies: number, enemies: number, };

export type PlayerProfile = { puuid: string, name: RiotId | null, level: number, iconId: number, private: boolean, ranked: Ranked, 
/**
 * The other shard the player was found on (`HN1`); `None` for the connected client's own.
 */
region: string | null, 
/**
 * Other shards that hold the same account too, as a lookup lists them.
 */
otherRegions: Array<string>, };

export type Presence = { 
/**
 * `chat`, `away`, `dnd`, `mobile` or `offline`.
 */
availability: string, statusMessage: string, };

export type AppInfo = { version: string, 
/**
 * The process runs elevated; required to read an elevated client's credentials.
 */
elevated: boolean, logDir: string, settingsPath: string, 
/**
 * The licences of the third-party components shipped inside winer (`THIRD_PARTY_NOTICES.md`).
 */
notices: string, };

export type UpdateStatus = { "state": "idle" } | { "state": "checking" } | { "state": "upToDate", version: string, checkedAt: number, } | { "state": "available", version: string, current: string, notes: string | null, date: string | null, } | { "state": "downloading", version: string, received: number, total: number | null, } | { "state": "ready", version: string, } | { "state": "installing", version: string, } | { "state": "failed", message: string, };

export type ExportFormat = "csv" | "json" | "png";

export type NoteTag = "ace" | "reliable" | "weak" | "toxic" | "troll";

export type PlayerNote = { tag: NoteTag | null, text: string, 
/**
 * The Riot ID the player had when last seen with the note (saved, or met in a match), for
 * the list of notes. Never an earlier one: a new name takes its place.
 */
name: RiotId | null, 
/**
 * Epoch milliseconds of the last save; meeting the player under a new name leaves it.
 */
updatedAt: number, };

export type NoteEntry = { puuid: string, note: PlayerNote, };

export type NoteImport = { 
/**
 * Players this PC had no note on.
 */
added: number, 
/**
 * Notes the file had newer than this PC's.
 */
updated: number, 
/**
 * Notes this PC had as new as the file's, or newer: kept as they are.
 */
skipped: number, 
/**
 * Entries that are no note: no player, neither a tag nor text, a text too long.
 */
invalid: number, 
/**
 * New players left out, the store holding [`MAX_NOTES`].
 */
full: number, };

export type NoteExport = { file: string, count: number, };

export type NotesStatus = { count: number, 
/**
 * [`MAX_NOTES`] and [`MAX_TEXT`].
 */
limit: number, textLimit: number, 
/**
 * The file did not parse when winer started: it was moved to `notes.json.invalid`, and the
 * notes started empty.
 */
movedAside: boolean, 
/**
 * The file could not be read when winer started (or not moved aside): nothing is saved this
 * run, so it is never overwritten.
 */
unreadable: boolean, };

export type StarMoment = "firstSuccess" | "longUse" | "shared";

export type ManifestEntry = { version: string, highlights: boolean, };

export type WhatsNewDue = { 
/**
 * The versions to introduce, newest first; empty when nothing is due.
 */
versions: Array<string>, 
/**
 * The version seen last, when more than one is introduced: 自 0.0.25 以来的新功能.
 */
since: string | null, 
/**
 * Versions with features may lie before those listed: 更早的版本见完整更新说明.
 */
earlier: boolean, };

export type OnboardingView = { whatsNew: WhatsNewDue, 
/**
 * The overview's 开始使用 card: a new install, before its first game and its ✕.
 */
welcome: boolean, days: number, games: number, 
/**
 * 前往 GitHub Star was clicked (设置 › 关于 then thanks).
 */
starOpened: boolean, 
/**
 * The Star was opened: no prompt ever again.
 */
starStopped: boolean, 
/**
 * The moments the caps allow now; the window adds the phase, the focus and the run.
 */
starMoments: Array<StarMoment>, 
/**
 * The usage statistics' notice is due: this build sends, and its notice was not shown yet.
 * It goes before the introduction (`shell/prompts.ts`).
 */
telemetryNotice: boolean, 
/**
 * The WeChat card's caps allow it now; the window adds the phase, the focus and the run.
 */
wechat: boolean, };

export type Recommendation = { championId: number, 
/**
 * -1 to 1.
 */
score: number, reasons: Array<RecommendReason>, };

export type RecommendReason = { "kind": "counters", championId: number, win: number, } | { "kind": "counteredBy", championId: number, win: number, } | { "kind": "tier", tier: number, } | { "kind": "played", games: number, wins: number, } | { "kind": "inPickList" } | { "kind": "noData" };

export type DiagnosticsReport = { 
/**
 * Epoch milliseconds.
 */
at: number, 
/**
 * The client's version, when the client answered.
 */
clientVersion: string | null, checks: Array<Check>, };

export type Check = { id: CheckId, status: CheckStatus, reason: CheckReason, detail: string | null, 
/**
 * How a request failed, for the reasons that come from one.
 */
failure: CheckFailure | null, tookMs: number, };

export type CheckId = "client" | "routes" | "sgp" | "sourceTencent" | "sourceOpgg" | "sourceAramgg" | "plugin" | "hotkey" | "updater";

export type CheckStatus = "ok" | "warn" | "fail" | "unknown" | "skipped";

export type CheckReason = "fine" | "notConnected" | "noServer" | "sourceOff" | "unreachable" | "listUnavailable" | "routesMissing" | "foreignLoader" | "pluginOff" | "loaderInactive" | "pluginStale" | "bridgeIdle" | "noHotkey" | "hotkeyRefused" | "neverChecked" | "checkFailed";

export type CheckFailure = { "kind": "timeout" } | { "kind": "connect" } | { "kind": "status", code: number, } | { "kind": "decode" } | { "kind": "other" };

export type IpcError = { code: ErrorCode, message: string, };

export type ErrorCode = "notConnected" | "notFound" | "invalid" | "busy" | "client" | "unavailable" | "full" | "stale" | "unsupported" | "internal";

export type FriendsView = { 
/**
 * In game first (the longest-running game first), then champ select, in queue, the rest.
 * Offline friends are left out: nothing shows them, and a long list would ride along with
 * every patch.
 */
friends: Array<FriendView>, };

export type FriendView = { puuid: string, name: RiotId | null, iconId: number, 
/**
 * `chat`, `away`, `dnd` or `mobile`, as the client shows it beside the name.
 */
availability: string, status: FriendStatus, 
/**
 * Friends in one game, or one party, share a number from 1, which picks the colour they are
 * drawn in; a friend playing without other friends has none.
 */
group: number | null, };

export type FriendStatus = { "state": "outOfGame" } | { "state": "inQueue", mode: string, queueId: number, since: number, } | { "state": "champSelect", mode: string, queueId: number, since: number, } | { "state": "inGame", mode: string, queueId: number, 
/**
 * When the game started, epoch milliseconds; zero when the presence does not say.
 */
startedAt: number, 
/**
 * The game can be spectated.
 */
observable: boolean, };

export type LobbyView = { queueId: number, 
/**
 * A custom game's lobby, where everyone in it plays, on both teams.
 */
custom: boolean, 
/**
 * In the lobby's order, the local player among them; bots are left out.
 */
members: Array<LobbyMember>, };

export type LobbyMember = { puuid: string, name: RiotId | null, iconId: number, isSelf: boolean, leader: boolean, 
/**
 * The lanes asked for, first choice first; empty in queues without positions.
 */
positions: Array<LanePreference>, stats: PlayerStats, 
/**
 * Recent form, 0–10 (`rating::form_score`), once the stats are in.
 */
score: number | null, 
/**
 * The user's own note on the player (`notes`).
 */
note: PlayerNote | null, };

export type LanePreference = "top" | "jungle" | "middle" | "bottom" | "utility" | "fill";

export type HotkeyStatus = { 
/**
 * The combination the settings name (`Alt+Backquote`); `None` while the shortcut is off.
 */
shortcut: string | null, 
/**
 * The system has it registered for winer right now.
 */
active: boolean, 
/**
 * Let go while the settings record a new combination.
 */
suspended: boolean, 
/**
 * Why the system refused it, in its own words; usually another program holds the combination.
 */
error: string | null, 
/**
 * The second shortcut, which sends the callout; let go and taken back together with this one.
 */
callout: CalloutHotkeyStatus, 
/**
 * The one that sends a comeback to the team (`comeback.hotkey`).
 */
comeback: CalloutHotkeyStatus, 
/**
 * The one that sends a comeback to everyone in the game (`comeback.all_hotkey`).
 */
comebackAll: CalloutHotkeyStatus, 
/**
 * The one that sends the first quick phrase to the teammate asked to trade
 * (`comeback.phrase_hotkey`).
 */
phrase: CalloutHotkeyStatus, 
/**
 * Each quick message's (`comeback.messages[i].hotkey`), in their order: always
 * `ComebackSettings::QUICK_LIMIT` of them, a slot without a message holding none.
 */
messages: Array<CalloutHotkeyStatus>, 
/**
 * The post-game sentences' (`comeback.post_game.hotkey`, 赛后喊话).
 */
postGame: CalloutHotkeyStatus, };

export type Settings = { appearance: Appearance, general: General, automation: Automation, plugin: PluginSettings, profile: ProfileSettings, 
/**
 * The build panel and where its numbers come from (`builds`).
 */
builds: BuildSettings, 
/**
 * History: what the history lists show.
 */
history: HistorySettings, 
/**
 * The Comebacks page (反击): the user's lines, their two shortcuts and the downloaded library;
 * and the Phrases page's (快捷语) quick phrases, their shortcut and the trade's messages, kept
 * here where 0.0.19 saved them (`comeback`).
 */
comeback: ComebackSettings, 
/**
 * 玩家标记: the alert when a player the user marked comes into their match, and the marks in
 * the client (`notes`). Set on that page alone.
 */
marks: MarkSettings, 
/**
 * The experimental switches, each on its feature's page (对局 › WeGame 生涯数据): what is off
 * until the user turns it on, having read what it risks.
 */
experimental: ExperimentalSettings, };

export type Appearance = { theme: Theme, accent: Accent, density: Density, 
/**
 * Base font size in px, 12–16.
 */
fontSize: number, reduceMotion: boolean, };

export type Theme = "system" | "light" | "dark" | "graphite" | "hextech";

export type Accent = "default" | "gold" | "blue" | "teal" | "green" | "orange" | "pink" | "purple";

export type Density = "comfortable" | "compact";

export type General = { 
/**
 * Closing the window keeps winer in the tray.
 */
closeToTray: boolean, language: Language, 
/**
 * Fetch what Hextech ARAM's augments do from ARAM.GG; without it they show name and icon only.
 */
augmentDetails: boolean, 
/**
 * The roast titles beside a grade (`rating::FormTitle` and the scoreboard's own).
 */
titles: boolean, 
/**
 * The global shortcut that shows and hides the window, in [`normalize_hotkey`]'s form; `None`
 * turns it off. A file without the field gets the default; `null` keeps it off.
 */
hotkey: string | null, 
/**
 * winer checks for updates on its own and downloads what it finds; the title bar then offers
 * the restart that installs it. Off, it asks the update server only when the user checks.
 */
autoUpdate: boolean, 
/**
 * The shortcut that shows both teams above the game (对局详情), in [`normalize_hotkey`]'s form;
 * `None`, the default, turns it off. Heard only while a game runs with its window in front,
 * through the game's keyboard hook, and never registered with the system: outside the game
 * the combination stays every other program's. Never one another shortcut holds.
 */
detailsHotkey: string | null, 
/**
 * Whether the panel shows while the shortcut is held, or from one press to the next.
 */
detailsMode: DetailsMode, 
/**
 * 赛后战报: the report of each game just ended, in a small window of winer's own.
 */
postGame: PostGameSettings, };

export type DetailsMode = "hold" | "toggle";

export type PostGameSettings = { 
/**
 * 每局结束后弹出赛后战报. On by default (the owner's choice, 2026-12-17), for a file from
 * before it too.
 */
enabled: boolean, 
/**
 * 自动收起: the seconds the report stays before it goes, one of
 * [`PostGameSettings::HIDE_AFTER`]; the pointer over it holds it.
 */
hideAfter: number, };

export type Language = "zh-CN" | "en";

export type Automation = { accept: AcceptRule, pick: PickRule, ban: BanRule, 
/**
 * Return to the lobby after the post-game screen.
 */
playAgain: boolean, callout: CalloutRule, bench: BenchRule, 
/**
 * The kinds of game each rule acts in; a switched-on rule does nothing elsewhere.
 */
scopes: Scopes, 
/**
 * Runes and summoner spells set up once a champion is the player's: the user's own setup, and
 * the recommendation where that switch is on (`loadout`).
 */
loadout: LoadoutRule, 
/**
 * Experimental: write winer's item set for a champion once it is locked in (`loadout`).
 */
itemSets: boolean, 
/**
 * Claim the rewards that need no choice after connecting and after each game (`rewards`).
 * Not scoped by mode: the rewards are the account's.
 */
claimRewards: boolean, };

export type AcceptRule = { enabled: boolean, 
/**
 * Wait this long before accepting, so a match found by accident can still be declined.
 */
delayMs: number, };

export type PickRule = { enabled: boolean, 
/**
 * Lock the pick in; otherwise only hover it and leave the lock to the user.
 */
lockIn: boolean, 
/**
 * Show the first choice as an intent during the planning phase.
 */
declareIntent: boolean, champions: ChampionPool, 
/**
 * Sent to a lane the player did not ask for (补位), pick from that lane's own list only, never
 * from `any`: a list for any lane was chosen for the lanes the player plays.
 */
skipWhenFilled: boolean, };

export type BanRule = { enabled: boolean, champions: ChampionPool, };

export type CalloutRule = { 
/**
 * Send once per champ select, as soon as every teammate's stats are in.
 */
auto: boolean, 
/**
 * Hold the automatic callout until [`Self::delay_ms`] after champ select opened; lines ready
 * only later go as soon as they are.
 */
delay: boolean, delayMs: number, audience: Audience, 
/**
 * How a callout to the team goes out: one message, or a message a line.
 */
delivery: CalloutDelivery, includeSelf: boolean, 
/**
 * Sent before the players' lines, as written; empty sends none.
 */
header: string, 
/**
 * One line per player, with `{standing}`, `{seat}` (the place in champ select's list: `1L`,
 * `P1`), `{name}`, `{champion}`, `{games}`, `{winRate}`, `{kda}`, `{score}`, `{title}` and
 * `{quip}`; a value left blank (a hidden name) takes the brackets around it with it. Empty
 * means the language's default (`callout::template`); the Chinese default uses seat → tier
 * → data columns and omits free-form names, titles and quips.
 */
template: string, 
/**
 * How the team is split, and what the tiers are called.
 */
tiers: TierSet, 
/**
 * The user's own tier names, best first, for `TierSet::Custom`: two to five, blanks skipped.
 */
customTiers: Array<string>, 
/**
 * The global shortcut that sends the callout, in [`normalize_hotkey`]'s form: in champ select
 * the team's lines go to its chat, as 发送到队伍 sends them; while the game runs, with
 * [`Self::in_game`] on, the lines [`Self::game_teams`] chooses are typed into the game's chat.
 * `None`, the default, holds no combination, and the window's own combination is never taken.
 */
hotkey: string | null, 
/**
 * While the game runs, the shortcut types the in-game lines into the game's team chat with
 * synthesized key presses: the game's chat has no API. Off by default, since third-party input
 * into the game may break its terms.
 */
inGame: boolean, 
/**
 * The line about the enemy to watch, with the placeholders of `template`; empty means the
 * language's default (`callout::watch_template`).
 */
watchTemplate: string, 
/**
 * The line about the enemy to go after; empty means `callout::target_template`.
 */
targetTemplate: string, 
/**
 * The line about each teammate in the game, with the placeholders of `template`; empty means
 * the language's default (`callout::ally_template`), which names the champion.
 */
allyTemplate: string, 
/**
 * Whose lines a press of the shortcut types in the game.
 */
gameTeams: GameTeams, 
/**
 * The default line of each player (`callout::template`) and of each teammate in the game
 * (`callout::ally_template`): one short line to compare, or emoji, title and quip as well.
 */
style: CalloutStyle, };

export type Audience = "team" | "me";

export type CalloutDelivery = "block" | "lines";

export type TierSet = "riftFive" | "grades" | "horseUniverse" | "horses" | "horsesFive" | "rift" | "custom";

export type BenchRule = { enabled: boolean, 
/**
 * Best first.
 */
champions: Array<number>, };

export type Scopes = { accept: Array<Mode>, pick: Array<Mode>, ban: Array<Mode>, 
/**
 * Where the callout goes out by itself; sending it by hand works everywhere.
 */
callout: Array<Mode>, bench: Array<Mode>, playAgain: Array<Mode>, loadout: Array<Mode>, itemSets: Array<Mode>, };

export type Mode = "ranked" | "normal" | "aram" | "hextech" | "arena" | "other";

export type ChampionPool = { any: Array<number>, top: Array<number>, jungle: Array<number>, middle: Array<number>, bottom: Array<number>, utility: Array<number>, };

export type PluginSettings = { 
/**
 * Whenever a client connects: link the loader winer ships unless one is already linked,
 * install the plugin, and keep both current. Off, winer only keeps an installed plugin current.
 */
auto: boolean, 
/**
 * The teammate panel in champ select.
 */
teamPanel: boolean, 
/**
 * Hide the esports pop-ups, and put a short note in place of the home page's news and events
 * hub; the note brings the hub back until the client restarts.
 */
hidePromotions: boolean, 
/**
 * In the client's own champ select, a click on an ARAM bench champion swaps at once: the
 * plugin lifts the cooldown and winer carries the swap out.
 */
benchNoCooldown: boolean, 
/**
 * Pengu Loader's directory, when it cannot be found from the client.
 */
loaderDir: string | null, 
/**
 * Experimental, off by default: while another program launches the client through IFEO (Pengu
 * Loader 1.2, still a test build), link no loader of winer's own, write nothing into the
 * configured folder and keep up only a loader the client links already. Off, such a program
 * is only reported.
 */
penguIfeo: boolean, 
/**
 * In the client's friends list: the mode and running time of a friend's game, and one colour
 * for the friends playing together.
 */
friendStatus: boolean, 
/**
 * In the client's lobby: each member's recent form above their banner, and a click that opens
 * their history in winer.
 */
lobbyPanel: boolean, 
/**
 * A click on a player in the client's lobby or champ select shows their latest games in a
 * panel over the client page; off, the click opens their history in winer's window.
 */
historyInClient: boolean, 
/**
 * In the client's champ select, a panel at the bottom right with the runes and spells the
 * player has, winer's recommendation and their own setup, and buttons that set them up.
 */
loadoutPanel: boolean, 
/**
 * 每次选人自动展开: that panel starts unfolded at each champ select; off, folded, a click on its
 * head unfolding it. Either way what the user does with it lasts that champ select only.
 */
loadoutPanelOpen: boolean, };

export type MarkSettings = { 
/**
 * 进对局时提醒: tell the user once in winer's window (a toast, the activity feed, the 对局
 * page's banner) and in the client's champ select (with `highlight`): their teammates in champ
 * select, those whose identity the client hides too, and once the game has loaded the ten. On
 * by default.
 */
alert: boolean, 
/**
 * 提醒哪些标记: the tags that alert; all five by default. A note with text alone never does.
 */
alertTags: MarkTags, 
/**
 * 对面的玩家也提醒: the enemies too, once the game has loaded, and only in winer's window and the
 * match details panel, never in the client. Off by default.
 */
enemies: boolean, 
/**
 * 在客户端里高亮和提醒: in the client (the plugin), the rows of marked teammates in champ
 * select, the marked lobby members, and the panel of marked teammates the alert names. On by
 * default.
 */
highlight: boolean, };

export type MarkTags = { ace: boolean, reliable: boolean, weak: boolean, toxic: boolean, troll: boolean, };

export type ProfileSettings = { rankDisguise: RankDisguise, presence: PresenceRule, };

export type RankDisguise = { enabled: boolean, queue: DisguiseQueue, tier: Tier, 
/**
 * Not shown from Master up, which have no divisions.
 */
division: Division, };

export type DisguiseQueue = "solo" | "flex";

export type Division = "I" | "II" | "III" | "IV";

export type PresenceRule = { remember: boolean, 
/**
 * `chat`, `away`, `mobile` or `offline`: the states the client takes from winer.
 */
availability: string, 
/**
 * Put back as well when set; `None` leaves the client's own.
 */
statusMessage: string | null, 
/**
 * While the mobile state is chosen and no message of the user's own is set, the status
 * message says 手机在线: the Tencent client names that state 在线分组, while friends read a
 * status message as written, in quotation marks (`docs/platform-notes.md`). Another state
 * takes it away again. Off by default.
 */
mobileMessage: boolean, };

export type SkinChoice = { id: number, championId: number, 
/**
 * As the client names it; a base skin carries the champion's title (`九尾妖狐`).
 */
name: string, owned: boolean, base: boolean, 
/**
 * LCU asset paths, served to the window through the `lcu` protocol.
 */
tile: string, splash: string, };

export type ChallengeProfile = { 
/**
 * The tokens in the profile's slots, left to right: three at most.
 */
tokens: Array<ChallengeToken>, title: TitleChoice | null, 
/**
 * Every challenge with a level, the highest first: what a slot can hold.
 */
challenges: Array<ChallengeToken>, titles: Array<TitleChoice>, 
/**
 * The banner the profile shows, as the id of one of `banners`: empty for the default.
 */
banner: string, 
/**
 * What the banner can be (`banner_choices`); empty when the client lists no banners.
 */
banners: Array<BannerChoice>, };

export type ChallengeToken = { id: number, name: string, description: string, 
/**
 * `None` for a token the client describes without a level.
 */
level: Tier | null, 
/**
 * The token at its level, an LCU asset path; empty when the client names none.
 */
icon: string, };

export type TitleChoice = { 
/**
 * The title's `itemId`, which is what the client takes.
 */
id: number, name: string, };

export type BannerChoice = { 
/**
 * What `bannerAccent` takes; empty for the default.
 */
id: string, kind: BannerKind, 
/**
 * As the client names it; empty for the default and the rank banner.
 */
name: string, 
/**
 * An LCU asset path; banners are drawn 580 × 1480.
 */
art: string, };

export type BannerKind = "default" | "rank" | "event";

export type Crest = { kind: string, level: number, };

export type IconChange = { previous: number, current: number, };

export type CrestChange = { previous: Crest, current: Crest, };

export type RewardsView = { grants: Array<PendingGrant>, 
/**
 * Grants with nothing to choose.
 */
claimable: number, 
/**
 * Grants that wait for the player to pick.
 */
choices: number, };

export type PendingGrant = { id: string, title: string, 
/**
 * When the client granted it, as the client wrote it (ISO 8601); empty when it did not say.
 */
created: string, rewards: Array<GrantReward>, 
/**
 * How many of the rewards the player takes: all of them where `max` covers them all.
 */
min: number, max: number, };

export type GrantReward = { id: string, title: string, quantity: number, 
/**
 * A game-data path; empty when the client has no picture.
 */
icon: string, };

export type GrantChoice = { grantId: string, rewardIds: Array<string>, };

export type ClaimReport = { 
/**
 * Grants the client read back as handed out.
 */
claimed: number, failed: Array<ClaimFailure>, 
/**
 * Grants the client took but had not handed out when winer stopped waiting.
 */
processing: number, 
/**
 * Grants still waiting for the player afterwards.
 */
left: number, 
/**
 * Champ select or a game began, and the rest waits for later.
 */
stopped: boolean, };

export type ClaimFailure = { grantId: string, 
/**
 * Empty for a grant that no longer waits: the window names it from its own list.
 */
title: string, reason: ClaimFailed, };

export type ClaimFailed = { "kind": "refused", message: string, } | { "kind": "failed" } | { "kind": "invalid" } | { "kind": "gone" };

export type BackupInfo = { 
/**
 * The name of its file, and the order it was made in.
 */
id: number, 
/**
 * Epoch milliseconds when the settings were read from the client.
 */
takenAt: number, 
/**
 * Bytes on disk.
 */
size: number, channels: Array<BackupChannel>, };

export type BackupChannel = "general" | "hotkeys";

export type PluginStatus = { loaderDir: string | null, 
/**
 * The loader is linked into the connected client, so plugins load with it.
 */
active: boolean, 
/**
 * The loader is the one winer ships, kept in winer's own data folder.
 */
managed: boolean, 
/**
 * The version of the loader winer ships.
 */
bundledLoader: string, 
/**
 * The client's `version.dll` is a file of something else, so winer links no loader there.
 */
occupied: boolean, 
/**
 * Why the last automatic setup did not finish, as the system put it.
 */
setupError: string | null, 
/**
 * That setup failed because only an administrator can link the loader into the client, and
 * winer runs without those rights: restarting it elevated once creates the link.
 */
needsElevation: boolean, installedVersion: string | null, bundledVersion: string, 
/**
 * The installed plugin is byte-for-byte this build's bundle. Two builds can share a version.
 */
current: boolean, 
/**
 * Plugin contexts connected to the bridge right now.
 */
connected: number, 
/**
 * The file name of a program Windows starts in place of the client's interface (IFEO's
 * `Debugger`, the way Pengu Loader 1.2 loads itself). While one does, winer links no loader
 * of its own and keeps up only one the client links already.
 */
foreignActivation: string | null, };

export type BridgeMessage = { "type": "hello", version: string, snapshot: Snapshot, settings: Settings, } | { "type": "event", event: Event, } | { "type": "historyResult", requestId: number, page: PanelHistory | null, error: IpcError | null, } | { "type": "loadoutResult", requestId: number, done: LoadoutDone | null, error: IpcError | null, };

export type PluginMessage = { "type": "hello", version: string, context: string, } | { "type": "log", level: LogLevel, message: string, } | { "type": "benchSwap", championId: number, } | { "type": "openHistory", puuid: string, } | { "type": "history", puuid: string, requestId: number, } | { "type": "loadout", requestId: number, target: LoadoutTarget, action: LoadoutAction, };

export type LogLevel = "debug" | "info" | "warn" | "error";

export type LoadoutRule = { 
/**
 * 自动应用我的方案: the user's own setup goes up. On by default.
 */
applyMine: boolean, 
/**
 * 没有我的方案时用推荐: the recommendation goes up where the user saved no setup, and for the
 * half a setup lacks. Off by default.
 */
recommended: boolean, };

export type BuildSettings = { 
/**
 * Off, the panel is hidden and nothing is fetched.
 */
enabled: boolean, 
/**
 * Where Summoner's Rift numbers come from.
 */
riftSource: RiftSource, 
/**
 * Where ARAM's numbers come from, or nowhere.
 */
aramSource: ModeSource, 
/**
 * Where Arena's numbers come from, or nowhere.
 */
arenaSource: ModeSource, 
/**
 * Hextech ARAM asks ARAM.GG when Tencent has no numbers; off, Tencent's are the only ones.
 */
hextechFallback: boolean, 
/**
 * Champ select on the Rift shows champions worth considering (`recommend`); shown only.
 */
recommend: boolean, };

export type RiftSource = "tencent" | "opGg";

export type ModeSource = "opGg" | "off";

export type LoadoutSummary = { 
/**
 * Setups of the user's own (我的方案), one a champion, kind of game and lane.
 */
presets: number, 
/**
 * `loadouts.json`, where winer up to 0.0.24 remembered each game's setup by itself: `None`
 * where there is no such file, else how many setups it holds (0 for one that does not read).
 * Nothing reads it to set anything up any more.
 */
legacy: number | null, };

export type PageOutcome = "written" | "noPage";

export type LoadoutView = { gameId: number, 
/**
 * The champion held, or hovered before it is.
 */
championId: number, mode: Mode, 
/**
 * The lane assigned on the Rift.
 */
lane: Position | null, 
/**
 * The champion is the player's for the game (locked in, or handed out), not only hovered.
 */
held: boolean, 
/**
 * Taken from one counter for the whole run, the next one whenever anything else here
 * changes: no two views with other contents share one.
 */
revision: number, 
/**
 * What the rule sets up once the champion is the player's, so the panels promise no more.
 */
auto: LoadoutAuto, 
/**
 * The kind of game takes a rune page ([`takes_runes`]): in Hextech ARAM the panels show the
 * spells, augments and items, and nothing sets runes.
 */
takesRunes: boolean, current: LoadoutCurrent, 
/**
 * The user's own setup for the champion, kind of game and lane (我的方案).
 */
mine: Setup | null, 
/**
 * The lane `mine` was saved for; `None` for the one every lane falls back to (saved with no
 * lane assigned) and off the Rift.
 */
mineLane: Position | null, recommendation: RecommendationState, 
/**
 * What winer set up for this champion in this champ select, by itself or when asked.
 */
applied: AppliedLoadout | null, 
/**
 * The runes, styles and spells the view names, with their names and icons: the client's
 * panel has no catalog of its own.
 */
assets: Array<AssetInfo>, };

export type LoadoutCurrent = { 
/**
 * The client's current rune page, where it is a full one; `None` until it has been read.
 */
runes: RunePage | null, 
/**
 * Its name: `winer · 烬`, or one of the player's.
 */
page: string, spells: [number, number], };

export type LoadoutAuto = "off" | "mine" | "mineOrRecommended";

export type AugmentPick = { id: number, 
/**
 * Silver, gold or prismatic, as the client's catalog has it: the panel draws its ring so.
 */
rarity: Rarity, tier: AugmentTier | null, 
/**
 * The share of the champion's games that took it, 0–1.
 */
pick: number | null, 
/**
 * What it does, in words, where ARAM.GG's descriptions are on (`Service::augment_details`).
 */
description: string | null, };

export type Setup = { 
/**
 * `None` where there was no full page to keep.
 */
runes: RunePage | null, spells: [number, number] | null, 
/**
 * The item set kept with it, written as winer's item set for the champion once it is locked
 * in. `None` where there was none to keep, and in setups saved before items were (up to
 * 0.0.27), whose file has no such field.
 */
items: ItemBuild | null, 
/**
 * Epoch milliseconds the user saved it at.
 */
savedAt: number, };

export type ItemBuild = { blocks: Array<ItemBlock>, };

export type ItemBlock = { 
/**
 * What the client shows over the block (its `type`): `核心装备 · 腾讯 101 16.19`.
 */
name: string, items: Array<ItemCount>, };

export type ItemCount = { id: number, count: number, };

export type PresetKey = { championId: number, mode: Mode, lane: Position | null, };

export type SavedSetup = { key: PresetKey, setup: Setup, };

export type SetupUpdate = { setups: Array<SavedSetup>, 
/**
 * The current rune page went in. Not where the kind of game takes none (Hextech ARAM), nor
 * while the page is not a full one: the runes saved stay then.
 */
runes: boolean, 
/**
 * The two spells held went in.
 */
spells: boolean, };

export type ModeSpells = { mode: Mode, spells: Array<number>, };

export type RecommendationState = { "state": "loading" } | { "state": "ready", recommendation: LoadoutRecommendation, } | { "state": "off" } | { "state": "nothing" } | { "state": "failed", message: string, };

export type LoadoutRecommendation = { runes: Array<RuneOption>, spells: Array<SpellOption>, 
/**
 * Where the rune pages come from; `None` while there are none.
 */
runesFrom: RecommendedBy | null, spellsFrom: RecommendedBy | null, 
/**
 * The source's patch, `16.19`; empty where it says none or the client's pages are used.
 */
patch: string, 
/**
 * Hextech ARAM: the champion's augments, best first, at most [`ADVICE_AUGMENTS`].
 */
augments: Array<AugmentPick>, 
/**
 * Hextech ARAM: core builds, most taken first, at most [`ADVICE_BUILDS`], and boots.
 */
core: Array<ItemOption>, boots: Array<ItemOption>, 
/**
 * Where the augments and items come from.
 */
buildFrom: RecommendedBy | null, };

export type RecommendedBy = "tencent" | "opGg" | "aramGg" | "client";

export type LoadoutOrigin = "mine" | "recommended" | "client" | "yours";

export type AppliedLoadout = { 
/**
 * `None` where winer set no runes.
 */
runes: LoadoutOrigin | null, spells: LoadoutOrigin | null, 
/**
 * Runes were to go up, but no page could take them (`PageOutcome::NoPage`).
 */
noPage: boolean, };

export type LoadoutPart = "runes" | "spells";

export type LoadoutTarget = { gameId: number, championId: number, revision: number, };

export type LoadoutAction = { "kind": "applyRunes", index: number, } | { "kind": "applySpells", index: number, } | { "kind": "applyMine" } | { "kind": "saveMine" } | { "kind": "restoreRecommended" } | { "kind": "writeItemSet" };

export type LoadoutDone = { runes: PageOutcome | null, spells: boolean, 
/**
 * winer's item set was written.
 */
itemSet: boolean, 
/**
 * The items did not go up, the client's list of item sets being full; the runes and spells
 * did.
 */
itemSetsFull: boolean, 
/**
 * Back to recommended left the client's item sets as they were, and why; `None` where it
 * wrote winer's recommended set or tried to, and for the other requests.
 */
itemsLeft: ItemsLeft | null, };

export type ItemsLeft = "noItemSets" | "buildsOff" | "noBuild";

export type BuildSource = "tencent" | "tencentHextech" | "opGg" | "aramGg";

export type Build = { source: BuildSource, 
/**
 * The patch the numbers are from, `16.19`; empty where the source does not say.
 */
patch: string, championId: number, mode: Mode, 
/**
 * The lane the numbers are for, on the Rift.
 */
lane: Position | null, 
/**
 * The champion's standing on the source's own scale, 1 the best (OP.GG: 1 to 5).
 */
tier: number | null, 
/**
 * The games behind the numbers.
 */
sample: number | null, spells: Array<SpellOption>, runes: Array<RuneOption>, starting: Array<ItemOption>, boots: Array<ItemOption>, core: Array<ItemOption>, 
/**
 * Single items for the slots after the core, most taken first.
 */
late: Array<ItemOption>, skillOrders: Array<SkillOrder>, matchups: Matchups, 
/**
 * Best first.
 */
augments: Array<AugmentOption>, 
/**
 * Ids the client cannot name (an item of another patch, an unknown augment, a rune of no
 * style), left out.
 */
dropped: number, };

export type Rates = { 
/**
 * The share of the champion's games that took it, 0–1.
 */
pick: number | null, 
/**
 * The share of those games won, 0–1; in Arena, finished in the top four.
 */
win: number | null, 
/**
 * The games behind the two.
 */
games: number | null, 
/**
 * Arena: the average finish, 1 (first) to 8.
 */
placement: number | null, 
/**
 * Arena: the share of games finished first, 0–1.
 */
first: number | null, };

export type SpellOption = { spells: [number, number], rates: Rates, };

export type RunePage = { primaryStyle: number, subStyle: number, perks: Array<number>, };

export type RuneOption = { page: RunePage, rates: Rates, };

export type ItemOption = { 
/**
 * One item, or several taken together; a repeated id is bought more than once.
 */
items: Array<number>, rates: Rates, };

export type Ability = "Q" | "W" | "E" | "R";

export type SkillOrder = { 
/**
 * The basic abilities, maxed first to last.
 */
priority: Array<Ability>, 
/**
 * The ability taken at each level, from the first.
 */
sequence: Array<Ability>, rates: Rates, };

export type Matchup = { championId: number, rates: Rates, };

export type Matchups = { 
/**
 * The opponents the champion beats most often, best first.
 */
good: Array<Matchup>, 
/**
 * The ones it loses to most often, worst first.
 */
bad: Array<Matchup>, };

export type AugmentTier = "S" | "A" | "B" | "C";

export type AugmentOption = { id: number, 
/**
 * From the client's own catalog.
 */
rarity: Rarity, tier: AugmentTier | null, rates: Rates, };

export type DiskUse = { files: number, bytes: number, };

export type MemoryUse = { entries: number, imageBytes: number, };

export type StorageLimits = { 
/**
 * Log files are kept this many days, today included.
 */
logDays: number, logBytes: number, 
/**
 * One log file grows to this size; the day then goes on in another.
 */
logFileBytes: number, 
/**
 * The WebView's page cache.
 */
webviewCacheBytes: number, 
/**
 * Game settings backups.
 */
backups: number, 
/**
 * Pictures held in memory.
 */
imageBytes: number, };

export type StorageReport = { logs: DiskUse, 
/**
 * The WebView's whole folder: its caches, and what WebView2 downloads and manages itself.
 */
webview: DiskUse, 
/**
 * The caches within it (pages, scripts, shaders), which a cleanup clears.
 */
webviewCache: DiskUse, 
/**
 * A cleanup asked for the WebView's caches to go; they go at the next start.
 */
webviewClearPending: boolean, backups: DiskUse, 
/**
 * Pengu Loader and the in-client plugin.
 */
pengu: DiskUse, 
/**
 * The settings and the remembered runes and spells.
 */
settings: DiskUse, 
/**
 * Update installers left in the system's temporary folder.
 */
updates: DiskUse, 
/**
 * The WeGame login window's own WebView folder (`wegame`), which a cleanup leaves alone.
 */
wegame: DiskUse, 
/**
 * The history cache (`history_store`), which a cleanup leaves alone.
 */
history: HistoryStoreReport, memory: MemoryUse, limits: StorageLimits, };

export type CleanupReport = { 
/**
 * Every log file but the one being written.
 */
logs: DiskUse, updates: DiskUse, 
/**
 * The WebView's caches as they are now: in use while the window is open, they go at the next
 * start.
 */
webviewCache: DiskUse, memory: MemoryUse, };

export type StoredKind = "me" | "viewed" | "met";

export type StoredShare = { 
/**
 * Its part of the file, the games it alone keeps and its share of the rest.
 */
bytes: number, players: number, 
/**
 * Places kept in its players' lists.
 */
games: number, 
/**
 * Every list of the kind goes back to the start of its player's history.
 */
complete: boolean, };

export type HistoryStoreProblem = "rebuilt" | "newer" | "damaged" | "full" | "failed";

export type HistoryStoreReport = { 
/**
 * 在本机保存战绩.
 */
enabled: boolean, 
/**
 * The pages of the file in use, as SQLite counts them.
 */
bytes: number, 
/**
 * The cap the user chose.
 */
capBytes: number, me: StoredShare, viewed: StoredShare, met: StoredShare, problem: HistoryStoreProblem | null, };

export type HistoryTrim = { players: number, games: number, bytes: number, 
/**
 * Some of the user's own oldest games went too.
 */
own: boolean, };

export type StoredPlayer = { puuid: string, 
/**
 * The region the player was kept for, where it is not the account's own.
 */
platformId: string | null, name: RiotId | null, iconId: number, kind: StoredKind, 
/**
 * Places kept.
 */
games: number, 
/**
 * The list goes back to the start of the player's history.
 */
complete: boolean, 
/**
 * When the player was last shown, epoch milliseconds.
 */
usedAt: number, };

export type OfflineHistory = { viewer: string, platformId: string, players: Array<StoredPlayer>, };

export type PanelHistory = { puuid: string, 
/**
 * Newest first, at most [`PANEL_GAMES`].
 */
games: Array<PanelGame>, };

export type PanelGame = { gameId: number, queueId: number, 
/**
 * The queue's name in the client's catalog (`极地大乱斗`); empty where the catalog has none.
 */
queue: string, championId: number, win: boolean, remake: boolean, kills: number, deaths: number, assists: number, 
/**
 * Epoch milliseconds.
 */
startedAt: number, 
/**
 * Seconds.
 */
duration: number, award: Award | null, 
/**
 * Arena placement, 1–8.
 */
placement: number | null, };

export type CalloutHotkeyStatus = { 
/**
 * The combination the settings name; `None` while there is none.
 */
shortcut: string | null, 
/**
 * The system has it registered for winer right now.
 */
active: boolean, 
/**
 * Why the system refused it, in its own words.
 */
error: string | null, };

export type CalloutSkip = "notNow" | "nothingToSay" | "inGameOff" | "notInFront" | "blocked" | "unsupported" | "needsAdmin" | "noLines" | "tooSoon" | "busy";

export type GameTeams = "enemies" | "allies" | "both";

export type CalloutStyle = "compact" | "rich";

export type GameKind = "matched" | "bots" | "custom";

export type FormScope = { 
/**
 * Games in the client's list the form was read from.
 */
listed: number, 
/**
 * Custom games passed over on the way to the newest fifty.
 */
custom: number, 
/**
 * Games against the computer passed over likewise.
 */
bots: number, 
/**
 * Remakes among the games looked at: shown, never counted.
 */
remakes: number, };

export type PlayerStanding = { scope: FormScope, 
/**
 * Absent without a counted game.
 */
rating: SeatRating | null, 
/**
 * The fixed band of 峡谷八档 (`rating::FORM_GRADES`), 0 (S+) to 7 (F), the tier was read from.
 */
band: number | null, };

export type HistorySettings = { 
/**
 * Custom games stay out of the lists. On by default: practice and lobbies among friends are
 * not the games a history is opened for, and they push those down the first page.
 */
hideCustomGames: boolean, 
/**
 * Where the share dialog starts each time it opens (战绩 › 更多 › 分享图).
 */
share: ShareDefaults, 
/**
 * The history kept on this machine (设置 › 关于 › 存储空间 › 战绩缓存, `history_store`).
 */
store: HistoryStoreSettings, };

export type HistoryStoreSettings = { 
/**
 * 在本机保存战绩. On by default (the owner's choice, 2026-12-14); off, the file is removed.
 */
enabled: boolean, 
/**
 * 上限, in MB: one of [`HistoryStoreSettings::CAPS`].
 */
capMb: number, };

export type ShareDefaults = { 
/**
 * 显示我的名字 on one's own history.
 */
ownName: boolean, 
/**
 * 显示其他玩家名字: the other players on the full-game card, and the player whose history is
 * shared when it is not one's own.
 */
otherNames: boolean, 
/**
 * The card 分享这一局 opens on; a game without a full-game card (Arena) opens on the personal one.
 */
card: ShareGameCard, };

export type ShareGameCard = "personal" | "full";

export type ComebackSettings = { 
/**
 * The user's own lines, one a message: control characters out, trimmed, blanks dropped, at
 * most [`Self::LINE_LIMIT`] of [`Self::LINE_LENGTH`] characters. winer ships none.
 */
lines: Array<string>, 
/**
 * The shortcut that sends a line to the team: champ select's chat, or the game's team chat.
 * In [`normalize_hotkey`]'s form; never one the window or the callout holds.
 */
hotkey: string | null, 
/**
 * The shortcut that sends a line to everyone in the game (`/all ` before it); in champ select
 * to its chat, which only the team reads.
 */
allHotkey: string | null, 
/**
 * While the game runs, the shortcuts type the line into the game's chat with synthesized key
 * presses. Off by default, as the callout's: third-party input into the game, and abusive
 * chat, may get the account muted or banned.
 */
inGame: boolean, 
/**
 * Champ select's quick phrases (选人快捷语), each sent to one teammate from the Live page, with
 * `{seat}`, `{champion}` and `{name}`: at most [`Self::PHRASE_LIMIT`] of
 * [`Self::LINE_LENGTH`] characters. Empty means the language's own
 * (`comeback::default_phrases`).
 */
phrases: Array<string>, 
/**
 * The shortcut that sends the first quick phrase, in champ select, to the teammate the user
 * has just asked to trade champions with (交换). In [`normalize_hotkey`]'s form; never one the
 * window, the callout or the comebacks hold.
 */
phraseHotkey: string | null, 
/**
 * The library downloaded on the user's request (在线语录), and whether a press picks from it.
 */
library: LibraryRule, 
/**
 * What champ select's trades (交换) send by themselves, off by default: the first quick phrase
 * when the user asks a teammate, a thank-you once the champions are swapped.
 */
trade: TradeRule, 
/**
 * The Quick chat page's own messages (快捷消息), each sent whole by its own shortcut: at most
 * [`Self::QUICK_LIMIT`], none blank, of [`Self::LINE_LENGTH`] characters. winer ships none.
 */
messages: Array<QuickMessage>, 
/**
 * Experimental, off by default (自定义发送间隔): the interval set there spaces every line
 * instead of `comeback::SPACING`. The test build of 2026-12-06 saved the same switch as
 * `holdRepeat` (长按连发, since dropped), so that name is read too.
 */
spacing: CustomSpacing, 
/**
 * 赛后喊话 (the owner's requests of 2026-12-14 and 2026-12-16): the user's sentences, which one
 * press of its shortcut types into the game's chat for everyone, each its own message, while
 * the game runs and [`Self::in_game`] is on.
 */
postGame: PostGameRule, };

export type QuickMessage = { 
/**
 * One line: control characters out, trimmed.
 */
text: string, 
/**
 * In [`normalize_hotkey`]'s form; never one the window, the callout, the comebacks, the quick
 * phrase or an earlier message holds.
 */
hotkey: string | null, 
/**
 * In the game, to everyone (`/all ` before it) rather than the team.
 */
all: boolean, };

export type PostGameRule = { lines: Array<string>, 
/**
 * In [`normalize_hotkey`]'s form; never one the window, the callout or another chat shortcut
 * holds.
 */
hotkey: string | null, 
/**
 * Between every two messages typed (two sentences, or two pieces of a long one), on top of
 * the 0.6 s the typing keeps for the last chat box to close, within the custom spacing's
 * bounds ([`CustomSpacing::MIN_MS`] to [`CustomSpacing::MAX_MS`]); 0.1 s by default, the
 * owner's ask (2026-12-14). Whether the game's chat keeps every message that close is not
 * measured: a user who sees some missing raises it.
 */
intervalMs: number, };

export type LibraryRule = { 
/**
 * Off by default: the user turns it on after downloading, on the Comebacks page.
 */
enabled: boolean, level: LibraryLevel, };

export type LibraryLevel = "mild" | "strong" | "both";

export type ComebackPlace = "champSelect" | "team" | "all";

export type ComebackLibrary = { 
/**
 * A library is downloaded and readable.
 */
downloaded: boolean, 
/**
 * Its 口吐芬芳 (`min`) and 火力全开 (`max`) lines, after the clean-up.
 */
mild: number, strong: number, 
/**
 * When it was downloaded, in milliseconds since the epoch.
 */
fetchedAt: number | null, 
/**
 * The user changed its lines since the download: removing it loses that.
 */
edited: boolean, };

export type ComebackLibraryLines = { 
/**
 * 口吐芬芳.
 */
mild: Array<string>, 
/**
 * 火力全开.
 */
strong: Array<string>, };

export type ComebackLibrarySaved = { status: ComebackLibrary, lines: ComebackLibraryLines, };

export type PhraseSkip = "notChampSelect" | "noTrade" | "tooSoon" | "busy";

export type PhraseTrigger = "shortcut" | "asked" | "done";

export type TradeRule = { 
/**
 * When the user asks a teammate to trade, the first quick phrase goes to that teammate.
 */
onAsk: boolean, 
/**
 * When a trade the user asked for went through, [`Self::thanks`] goes to that teammate.
 */
onDone: boolean, 
/**
 * The thank-you, with the quick phrases' `{seat}`, `{champion}` (the champion the user got)
 * and `{name}`: one line of at most [`ComebackSettings::LINE_LENGTH`] characters. Empty means
 * the language's own (`comeback::default_thanks`).
 */
thanks: string, };

export type CustomSpacing = { 
/**
 * Off by default: a chat flooded by one player gets them reported.
 */
on: boolean, 
/**
 * The least time from one line's end to the next one's start, [`Self::MIN_MS`] to
 * [`Self::MAX_MS`]. In a game two lines are also at least `game_chat::Pause::Message` apart
 * (the shell's `game_chat::Floor`), whatever this says.
 */
intervalMs: number, };

export type Role = "tank" | "support" | "mage" | "assassin" | "marksman" | "fighter";

export type AbilityMode = "normal" | "swiftplay" | "solo" | "flex" | "aram" | "hextech";

export type AbilityView = { mode: AbilityMode, 
/**
 * The role drawn: the one asked for, else the one played most in the tab's counted games;
 * `None` where no counted game has a role.
 */
role: Role | null, 
/**
 * How many of the tab's newest games the card reads ([`GAMES`]).
 */
window: number, 
/**
 * The fewest counted games of the role that draw a radar ([`MIN_GAMES`]).
 */
minGames: number, 
/**
 * The counted games of the role among the tab's newest [`GAMES`].
 */
games: number, 
/**
 * The tab's counted games of every role: remakes and games the player was away in are not.
 */
total: number, 
/**
 * Each role's counted games, in the chips' order ([`ROLES`]), those without any included.
 */
roles: Array<RoleGames>, 
/**
 * The axes in [`AXES`]' order; empty under [`MIN_GAMES`] counted games, and where the sample
 * has no numbers for the tab or the role.
 */
axes: Array<AbilityAxis>, 
/**
 * The role's counted games' damage to champions by type; absent without axes or damage.
 */
damageMix: DamageMix | null, 
/**
 * The sample's mix for the role; absent without axes.
 */
averageMix: DamageMix | null, 
/**
 * The sample the average line comes from; absent where the table has no entry for the tab.
 */
sample: SampleLabel | null, };

export type RoleGames = { role: Role, games: number, };

export type AbilityAxis = { key: AbilityKey, 
/**
 * 0 to 100: the share of the tab's reference players (fifty-game averages put together from
 * the sample's games of a role, the six roles a sixth each) whose average the player's stands
 * above, fewer deaths standing higher; under fifty games read, the figure drawn toward the
 * role's average first ([`shrink`]).
 */
value: number, 
/**
 * The role's sample average on the same scale.
 */
average: number, 
/**
 * The player's figure as read, before it is drawn toward the average: a minute's (deaths for
 * survival, seconds for control), and for defence the share of the team's damage taken and
 * mitigated, 0 to 1.
 */
figure: number, 
/**
 * The role's sample average, in the same unit.
 */
averageFigure: number, };

export type AbilityKey = "kills" | "survival" | "assists" | "damage" | "defense" | "control" | "gold";

export type DamageMix = { physical: number, magic: number, true: number, };

export type SampleLabel = { 
/**
 * The sample's games of the tab's queue.
 */
games: number, 
/**
 * The sampled players whose games the sample is (the scale is over fifty-game averages put
 * together from those games, `percentile`).
 */
players: number, 
/**
 * The shard the sample was read on (`GZ100`).
 */
platform: string, 
/**
 * The day it was read (`2026-12-05`).
 */
date: string, };

export type TelemetryEvent = "start" | "beat" | "stop";

export type TelemetryOutcome = { "kind": "delivered" } | { "kind": "unreachable" } | { "kind": "refused", status: number, };

export type TelemetrySend = { 
/**
 * Epoch milliseconds.
 */
at: number, event: TelemetryEvent, outcome: TelemetryOutcome, };

export type TelemetryStatus = { 
/**
 * The statistics server, `https://host`; `None` in a build that has none and never sends.
 */
endpoint: string | null, 
/**
 * The install id (a random UUID made on the first run); `None` while nothing is sent.
 */
id: string | null, last: TelemetrySend | null, 
/**
 * The next report's body as it will be sent, byte for byte; `None` while nothing is sent.
 */
next: string | null, };

export type ExperimentalSettings = { 
/**
 * WeGame 生涯数据: each player's games on their champion as WeGame records them, read with
 * the WeGame login the user makes in winer's own window (`wegame`). Off by default.
 */
wegame: boolean, };

export type WegameStatus = { "state": "loggedOut" } | { "state": "loggedIn" } | { "state": "expired" } | { "state": "paused", until: number, } | { "state": "incompatible" };

export type CareerLookup = { "state": "loading" } | { "state": "found", total: number, wins: number, seasonTotal: number | null, seasonWins: number | null, } | { "state": "hidden" } | { "state": "notFound" } | { "state": "ambiguous" } | { "state": "overBudget" } | { "state": "failed" } | { "state": "loggedOut" } | { "state": "expired" } | { "state": "paused" } | { "state": "incompatible" };
