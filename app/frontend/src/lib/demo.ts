// A believable client for `pnpm dev` in a browser: one summoner in champ select with a full team,
// sixty games of history and a working settings round trip. Never part of a release bundle.
import type {
  Mastery,
  ModeFamily,
  BackupInfo,
  BannerChoice,
  CalloutRule,
  Check,
  CheckId,
  CheckReason,
  CheckStatus,
  NoteTag,
  PlayerNote,
  ChallengeProfile,
  ChallengeToken,
  ChampSelectView,
  ComebackLibrary,
  ComebackLibraryLines,
  Event,
  Feat,
  FormScope,
  FriendsView,
  GameData,
  GameKind,
  GameView,
  HotkeyStatus,
  LobbyView,
  MatchDetail,
  MatchPage,
  MatchSummary,
  OnboardingView,
  PlayerLine,
  PlayerStanding,
  PlayerSummary,
  PluginStatus,
  PostGameView,
  Presence,
  Rank,
  RecentMatch,
  Role,
  Seat,
  Settings,
  SkinChoice,
  Snapshot,
  StoredKind,
  StarMoment,
  TitleChoice,
  UpdateStatus,
} from "@winer/shared";

import type { ArgsOf, Backend, CommandName, Commands } from "./backend";
import { typedLines } from "./callout";
import { QUICK_LIMIT, fillPhrase, phrasesOf, seatLabel } from "./comeback";
import { demoAbilityHandlers } from "./demoAbility";
import {
  DEMO_AUGMENTS,
  DEMO_ITEMS,
  DEMO_MODE_SPELLS,
  DEMO_PERKS,
  DEMO_SPELLS,
  demoLoadout,
  demoLoadoutHandlers,
} from "./demoLoadout";
import { demoRewardsHandlers } from "./demoRewards";
import { demoStorageHandlers } from "./demoStorage";
import { FEAT_ORDER } from "./feats";
import { defaultScopes } from "./modes";
import { MOBILE_MESSAGE } from "./presence";
import { TIER_NAMES } from "./tiers";

const CHAMPIONS: [number, string, string, string][] = [
  [1, "黑暗之女", "安妮", "Annie"],
  [22, "寒冰射手", "艾希", "Ashe"],
  [64, "盲僧", "李青", "LeeSin"],
  [86, "德玛西亚之力", "盖伦", "Garen"],
  [103, "九尾妖狐", "阿狸", "Ahri"],
  [157, "疾风剑豪", "亚索", "Yasuo"],
  [222, "暴走萝莉", "金克丝", "Jinx"],
  [412, "魂锁典狱长", "锤石", "Thresh"],
  [238, "影流之主", "劫", "Zed"],
  [89, "曙光女神", "蕾欧娜", "Leona"],
  [11, "无极剑圣", "易", "MasterYi"],
  [121, "虚空掠夺者", "卡兹克", "Khazix"],
  [266, "暗裔剑魔", "亚托克斯", "Aatrox"],
  [99, "光辉女郎", "拉克丝", "Lux"],
  [81, "探险家", "伊泽瑞尔", "Ezreal"],
];

/** Each demo champion's first role in the client's list: the role a line plays until the core's
 *  classifier reads the game (role::game_role). */
const ROLE_OF = new Map<number, Role>([
  [1, "mage"],
  [22, "marksman"],
  [64, "fighter"],
  [86, "fighter"],
  [103, "mage"],
  [157, "fighter"],
  [222, "marksman"],
  [412, "support"],
  [238, "assassin"],
  [89, "tank"],
  [11, "assassin"],
  [121, "assassin"],
  [266, "fighter"],
  [99, "mage"],
  [81, "marksman"],
]);

const GAME_DATA: GameData = {
  champions: CHAMPIONS.map(([id, name, shortName, alias]) => ({
    id,
    name,
    shortName,
    alias,
    icon: "",
  })),
  items: DEMO_ITEMS,
  spells: DEMO_SPELLS,
  perks: DEMO_PERKS,
  augments: [
    { id: 1004, name: "回归基本功", icon: "", rarity: "prismatic" },
    { id: 2103, name: "狙神飞星", icon: "", rarity: "gold" },
    { id: 1116, name: "闪现向前", icon: "", rarity: "gold" },
    { id: 2102, name: "高压锅", icon: "", rarity: "silver" },
    ...DEMO_AUGMENTS,
  ],
  queues: [
    { id: 420, name: "排位赛 单排/双排", gameMode: "CLASSIC", ranked: true },
    { id: 440, name: "排位赛 灵活排位", gameMode: "CLASSIC", ranked: true },
    { id: 430, name: "匹配模式", gameMode: "CLASSIC", ranked: false },
    { id: 450, name: "极地大乱斗", gameMode: "ARAM", ranked: false },
    { id: 2400, name: "海克斯大乱斗", gameMode: "KIWI", ranked: false },
    // History: a custom lobby's queue and co-op vs AI, as the Tencent client names them.
    { id: 3220, name: "嚎哭深渊 全随机", gameMode: "ARAM", ranked: false },
    { id: 870, name: "入门级", gameMode: "SWIFTPLAY", ranked: false },
  ],
  modeSpells: DEMO_MODE_SPELLS,
};

/** A deterministic sequence, so the demo looks the same on every reload. */
/** One line of the demo's self-check. */
function check(
  id: CheckId,
  status: CheckStatus,
  reason: CheckReason,
  detail: string | null = null,
  tookMs = 0,
): Check {
  return { id, status, reason, detail, failure: null, tookMs };
}

function random(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state * 1_103_515_245 + 12_345) % 2_147_483_648;
    return state / 2_147_483_648;
  };
}

const NOW = Date.now();
/** The demo's Riot ID of a player on another region. */
const CROSS_REGION_ID = "周周喵#0520";
const champion = (pick: () => number) => CHAMPIONS[Math.floor(pick() * CHAMPIONS.length)]?.[0] ?? 1;

/** Stand-in for the core's score (`rating.rs`): enough to tell a good line from a bad one. */
function standIn(line: PlayerLine): number {
  const value = 3 + (line.kills + line.assists) / Math.max(1, line.deaths) + line.damage / 20_000;
  return Math.round(Math.min(10, value) * 10) / 10;
}

/** The core's single-game bands (`rating::GAME_GRADES`), S+ to E; below them F. */
const GAME_GRADES = [9, 8, 7, 6, 5, 4, 3];
const gameGrade = (score: number) => {
  const grade = GAME_GRADES.findIndex((floor) => score >= floor);
  return grade === -1 ? GAME_GRADES.length : grade;
};

const MULTIKILLS: Feat[] = ["double", "triple", "quadra", "penta"];
/** The feats a line earns on its own, here only its multikill (`analysis::own_feats`). */
const ownFeats = (line: PlayerLine): Feat[] =>
  line.largestMultiKill >= 2
    ? [MULTIKILLS[Math.min(line.largestMultiKill, 5) - 2] ?? "double"]
    : [];
const byOrder = (feats: Feat[]) =>
  [...new Set(feats)].sort((a, b) => FEAT_ORDER.indexOf(a) - FEAT_ORDER.indexOf(b));
/** The game's leads, as the core names them: the best of each stat where somebody leads. */
const LEADS: [Feat, (line: PlayerLine) => number][] = [
  ["mostKills", (line) => line.kills],
  ["mostDamage", (line) => line.damage],
  ["mostAssists", (line) => line.assists],
  ["mostHealing", (line) => line.healing],
  ["mostGold", (line) => line.gold],
  ["mostTaken", (line) => line.damageTaken],
  ["mostCs", (line) => line.cs],
];

function line(
  pick: () => number,
  puuid: string,
  name: string,
  win: boolean,
  championId: number,
): PlayerLine {
  const kills = Math.floor(pick() * 12);
  const deaths = Math.floor(pick() * 9);
  return {
    puuid,
    name: { gameName: name, tagLine: String(10_000 + Math.floor(pick() * 89_999)) },
    iconId: 29,
    championId,
    championLevel: 12 + Math.floor(pick() * 6),
    position: null,
    role: ROLE_OF.get(championId) ?? null,
    spells: [4, 14],
    items: [3031, 3006, 3094, 0, 0, 0, 3340],
    augments: [],
    keystone: 8005,
    subStyle: 8100,
    kills,
    deaths,
    assists: Math.floor(pick() * 14),
    cs: 120 + Math.floor(pick() * 120),
    gold: 9000 + Math.floor(pick() * 6000),
    damage: 9000 + Math.floor(pick() * 26_000),
    damageTaken: 12_000 + Math.floor(pick() * 15_000),
    healing: 0,
    healingOnTeammates: null,
    healsOnTeammates: null,
    shieldsOnTeammates: null,
    vision: 10 + Math.floor(pick() * 30),
    largestMultiKill: pick() > 0.85 ? 3 : 1,
    win,
    remake: false,
    placement: null,
    damageShare: null,
    killParticipation: null,
    score: null,
    grade: null,
    award: null,
    feats: [],
  };
}

/** The demo player's games of ten that stood out, so a page of their history shows the feats the
 *  core names: the numbers that earn a lead, and the feats a line earns alone. */
const STANDOUT: ({ line: Partial<PlayerLine>; own: Feat[] } | undefined)[] = [
  { line: { largestMultiKill: 3, kills: 14, damage: 52_000 }, own: [] },
  undefined,
  { line: {}, own: ["firstBlood"] },
  { line: { largestMultiKill: 2, assists: 24 }, own: [] },
  undefined,
  {
    line: { largestMultiKill: 5, kills: 19, deaths: 2, gold: 19_500, damage: 48_000 },
    own: ["legendary"],
  },
  { line: { damageTaken: 44_000 }, own: [] },
  undefined,
  { line: { largestMultiKill: 4, kills: 15, cs: 268 }, own: [] },
  { line: { kills: 16 }, own: ["firstBlood"] },
];
const DEMO_PLAYER = "demo-me";

/** One game's scoreboard, scored and awarded as the core would; the demo player's line is the
 *  one their history list shows for the game. */
function scoreboard(gameId: number): MatchDetail {
  const pick = random(gameId % 1000);
  const won = pick() > 0.45;
  const standout = STANDOUT[(gameId % 100) % STANDOUT.length];
  const team = (teamId: number, win: boolean) => ({
    teamId,
    win,
    bans: teamId === 100 ? [157, 238, 11] : [121, 266, 99],
    kills: 0,
    gold: 0,
    towers: win ? 9 : 3,
    dragons: win ? 3 : 1,
    barons: win ? 1 : 0,
    players: TEAM.map(([puuid, name, , position]) => {
      const drawn = line(
        pick,
        teamId === 100 ? puuid : `${puuid}-x`,
        teamId === 100 ? name : `${name}·对手`,
        win,
        champion(pick),
      );
      // Everyone heals themselves a little and the support heals its team; read from what was
      // drawn, so the rest of the game stays the same.
      const team = position === "utility" ? 4_000 + drawn.assists * 650 : 0;
      const played = {
        ...drawn,
        healing: 1_500 + Math.round(drawn.damageTaken / 5) + team,
        healingOnTeammates: team,
        healsOnTeammates: team,
        shieldsOnTeammates: team ? 0 : null,
      };
      if (played.puuid !== DEMO_PLAYER) return played;
      return { ...played, name: { gameName: name, tagLine: "10003" }, ...standout?.line };
    }),
  });
  const teams = [team(100, won), team(200, !won)].map((value) => {
    const kills = value.players.reduce((sum, player) => sum + player.kills, 0);
    const damage = value.players.reduce((sum, player) => sum + player.damage, 0);
    const players = value.players.map((player) => {
      const score = standIn(player);
      return {
        ...player,
        damageShare: damage > 0 ? player.damage / damage : null,
        killParticipation: kills > 0 ? Math.min(1, (player.kills + player.assists) / kills) : null,
        score,
        grade: gameGrade(score),
      };
    });
    const best = Math.max(...players.map((player) => player.score));
    return {
      ...value,
      kills,
      gold: value.players.reduce((sum, player) => sum + player.gold, 0),
      players: players.map((player, index) => ({
        ...player,
        award:
          index === players.findIndex((other) => other.score === best)
            ? value.win
              ? ("mvp" as const)
              : ("svp" as const)
            : null,
      })),
    };
  });
  const lines = teams.flatMap((team) => team.players);
  for (const [feat, read] of LEADS) {
    const best = Math.max(...lines.map(read));
    for (const line of lines) if (read(line) === best) line.feats.push(feat);
  }
  for (const line of lines) {
    const own = line.puuid === DEMO_PLAYER ? (standout?.own ?? []) : [];
    line.feats = byOrder([...ownFeats(line), ...own, ...line.feats]);
  }
  return {
    gameId,
    queueId: 420,
    gameMode: "CLASSIC",
    gameVersion: "16.19.821.7343",
    startedAt: NOW - 3_600_000,
    duration: 1745,
    teams,
  };
}

// ---- History: games form leaves out, and a player rated alone ----

/** Games of a demo player's history not played against players through matchmaking, by place:
 *  the demo player's past their first fifty, the player the search finds at the top. */
const LEFT_OUT: Record<string, Record<number, GameKind>> = {
  [DEMO_PLAYER]: { 52: "custom", 55: "bots", 60: "custom" },
  "demo-3": { 0: "custom", 3: "custom", 7: "bots" },
};

const kindOf = (puuid: string, index: number): GameKind => LEFT_OUT[puuid]?.[index] ?? "matched";

/** Sixty games to show whatever is hidden: a player's custom games come on top of them. */
function historyLength(puuid: string): number {
  return 60 + Object.values(LEFT_OUT[puuid] ?? {}).filter((kind) => kind === "custom").length;
}

/** The newest fifty games against players among `games`, and what was passed over on the way,
 *  as the core reads form (`analysis::recent_form`). */
function formGames(games: MatchSummary[]): { counted: MatchSummary[]; scope: FormScope } {
  const scope: FormScope = { listed: games.length, custom: 0, bots: 0, remakes: 0 };
  const counted: MatchSummary[] = [];
  for (const game of games) {
    if (counted.length === 50) break;
    if (game.kind === "custom") scope.custom += 1;
    else if (game.kind === "bots") scope.bots += 1;
    else counted.push(game);
  }
  return { counted, scope };
}

/** The core's form bands (`rating::FORM_GRADES`), S+ to E; below them F. */
const FORM_GRADES = [9.5, 8.5, 7, 5, 3, 1.5, 0.5];

/** The standard normal distribution's cumulative probability (Abramowitz and Stegun 7.1.26). */
function normalCdf(z: number): number {
  const x = Math.abs(z) / Math.SQRT2;
  const t = 1 / (1 + 0.3275911 * x);
  const poly =
    t *
    (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
  const erf = 1 - poly * Math.exp(-x * x);
  return z >= 0 ? 0.5 * (1 + erf) : 0.5 * (1 - erf);
}

/** Stand-in for the core's recent strength (`rating::strength`): the games' scores, the newest
 *  weighed most, pulled toward an average line, a twentieth of the win rate, then read as a share
 *  of players. */
function strengthOf(matches: RecentMatch[]): number | null {
  if (matches.length === 0) return null;
  let [total, sum, squares] = [0, 0, 0];
  matches
    .filter((game) => game.score !== null)
    .forEach((game, index) => {
      const weight = 0.97 ** index;
      total += weight;
      sum += weight * (game.score ?? 0);
      squares += weight * weight;
    });
  const average = 6;
  const games = total > 0 ? (total * total) / squares : 0;
  const confidence = games / (games + 10);
  const performance = total > 0 ? confidence * (sum / total) + (1 - confidence) * average : average;
  const wins = matches.filter((game) => game.win).length;
  const raw = 0.95 * performance + (0.05 * 10 * (wins + 5)) / (matches.length + 10);
  const share = 10 * normalCdf((raw - (0.95 * average + 0.25)) / 0.3);
  return Math.round(share * 10) / 10;
}
/** One quip per tier of the default five, from the core's own (`callout.rs`). */
const RIFT_FIVE_QUIPS = [
  "对面五个人准备举报代练",
  "稳得离谱，能C还能活",
  "无功无过，绩效合格",
  "站在哪里，哪里就有视野",
  "队友看完战绩陷入沉思",
];

type Lean = "above" | "middle" | "below";

/** Where a tier stands against its scheme's middle, as the core's `rating::lean` reads it. */
function leanOf(tier: number, tiers: number, graded: boolean): Lean {
  if (graded) return tier <= 2 ? "above" : tier >= 5 ? "below" : "middle";
  const order = 2 * tier + 1 - tiers;
  return order < 0 ? "above" : order > 0 ? "below" : "middle";
}

/** As the core's `callout::tier_emoji`: the best tier crowned, the worst done for. */
function tierEmoji(tier: number, tiers: number, graded: boolean): string {
  if (tier === 0) return "👑";
  if (tier === tiers - 1) return "💀";
  return { above: "🔥", middle: "👌", below: "😅" }[leanOf(tier, tiers, graded)];
}

/** A player rated alone as the core does it (`history::rate_alone`): the fixed band of the form
 *  score, spread over the scheme's tiers the way a team is. */
function standingOf(summary: PlayerSummary, scope: FormScope, settings: Settings): PlayerStanding {
  const form = summary.recent;
  if (form.games === 0 || form.score === null) return { scope, rating: null, band: null };
  const score = form.score;
  const found = FORM_GRADES.findIndex((floor) => score >= floor);
  const band = found === -1 ? FORM_GRADES.length : found;
  const rule = settings.automation.callout;
  const own = rule.customTiers.map((name) => name.trim()).filter(Boolean);
  const names =
    rule.tiers !== "custom"
      ? TIER_NAMES[rule.tiers]["zh-CN"]
      : own.length >= 2
        ? own
        : TIER_NAMES.horses["zh-CN"];
  const graded = rule.tiers === "grades";
  const tier = graded
    ? Math.min(band, names.length - 1)
    : Math.min(names.length - 1, Math.floor(((band + 0.5) / 8) * names.length - 1e-9));
  const lean = leanOf(tier, names.length, graded);
  const title =
    lean === "above"
      ? form.streak >= 3
        ? "版本答案"
        : "靠谱队友"
      : lean === "below"
        ? form.streak <= -3
          ? "排位慈善家"
          : "陪跑选手"
        : "正常发挥";
  return {
    scope,
    band,
    rating: {
      score,
      tier,
      tiers: names.length,
      label: names[tier] ?? "",
      grade: graded ? tier : null,
      title: settings.general.titles && form.games >= 5 ? title : null,
      quip: rule.tiers === "riftFive" ? (RIFT_FIVE_QUIPS[tier] ?? null) : null,
    },
  };
}

function history(puuid: string, name: string, seed: number, count: number): MatchSummary[] {
  const pick = random(seed);
  return Array.from({ length: count }, (_, index) => {
    const win = pick() > 0.45;
    const kind = kindOf(puuid, index);
    const drawn = [420, 2400, 430, 2400, 440][Math.floor(pick() * 5)] ?? 420;
    const queueId = kind === "custom" ? 3220 : kind === "bots" ? 870 : drawn;
    const gameId = 9_000_000_000 + seed * 100 + index;
    const own = line(pick, puuid, name, win, champion(pick));
    const score = standIn(own);
    // The demo player's games are taken from their scoreboards, as the core's summaries are; the
    // others' are drawn here, every fourth one the best of its side.
    const played =
      puuid === DEMO_PLAYER
        ? (scoreboard(gameId)
            .teams.flatMap((team) => team.players)
            .find((player) => player.puuid === puuid) ?? own)
        : {
            ...own,
            score,
            grade: gameGrade(score),
            award: index % 4 === 1 ? (win ? ("mvp" as const) : ("svp" as const)) : null,
            feats: ownFeats(own),
          };
    return {
      gameId,
      queueId,
      gameMode:
        queueId === 2400
          ? "KIWI"
          : queueId === 3220
            ? "ARAM"
            : queueId === 870
              ? "SWIFTPLAY"
              : "CLASSIC",
      startedAt: NOW - (index + 1) * 3_600_000 * (1 + pick() * 5),
      duration: 1200 + Math.floor(pick() * 900),
      // Hextech ARAM is played with augments instead of runes.
      line: queueId === 2400 ? { ...played, augments: [1004, 2103, 1116, 2102] } : played,
      kind,
    };
  });
}

/** What a demo player's form counts: their sixty newest games, as the server pages them. */
const scopeOf = (puuid: string, name: string, seed: number): FormScope =>
  formGames(history(puuid, name, seed, 60)).scope;

/** The demo's queues on the Rift; the rest it draws are Hextech ARAM. */
const RIFT_QUEUES = new Set([420, 430, 440]);

/** A demo player at a glance, their form read within `family` (every kind of game where `null`) as
 *  the core reads it for the queue being played. */
function summary(
  puuid: string,
  name: string,
  seed: number,
  rank: Rank | null,
  family: ModeFamily | null = null,
): PlayerSummary {
  const within = (game: MatchSummary) =>
    family === null || (RIFT_QUEUES.has(game.queueId) ? "rift" : "aram") === family;
  const games = formGames(history(puuid, name, seed, 60).filter(within)).counted;
  const matches: RecentMatch[] = games.map((game) => ({
    gameId: game.gameId,
    queueId: game.queueId,
    championId: game.line.championId,
    win: game.line.win,
    remake: false,
    kills: game.line.kills,
    deaths: game.line.deaths,
    assists: game.line.assists,
    startedAt: game.startedAt,
    score: game.line.score,
    away: false,
  }));
  const wins = matches.filter((game) => game.win).length;
  const first = matches[0];
  let streak = 0;
  for (const game of matches) {
    if (game.win !== first?.win) break;
    streak += 1;
  }
  const pool = new Map<number, { championId: number; games: number; wins: number }>();
  for (const game of matches) {
    const entry = pool.get(game.championId) ?? { championId: game.championId, games: 0, wins: 0 };
    entry.games += 1;
    entry.wins += game.win ? 1 : 0;
    pool.set(game.championId, entry);
  }
  const average = (pick: (game: RecentMatch) => number) =>
    matches.reduce((sum, game) => sum + pick(game), 0) / matches.length;
  return {
    puuid,
    name: { gameName: name, tagLine: String(10_000 + seed) },
    level: 80 + seed * 7,
    iconId: 29,
    private: false,
    ranked: { solo: rank, flex: null },
    recent: {
      games: matches.length,
      wins,
      kills: average((game) => game.kills),
      deaths: average((game) => game.deaths),
      assists: average((game) => game.assists),
      streak: first?.win ? streak : -streak,
      matches,
      champions: [...pool.values()].sort((a, b) => b.games - a.games).slice(0, 5),
      score: strengthOf(matches),
      source: "full",
      family,
      away: 0,
    },
    asOf: null,
  };
}

const rank = (tier: Rank["tier"], division: string | null, lp: number): Rank => ({
  tier,
  division,
  lp,
  wins: 120 + lp,
  losses: 110,
});

const TEAM: [string, string, Rank | null, Seat["position"]][] = [
  ["demo-me", "暗夜里的光", rank("DIAMOND", "II", 56), "middle"],
  ["demo-2", "峡谷清道夫", rank("EMERALD", "I", 12), "top"],
  ["demo-3", "野区观光客", rank("DIAMOND", "IV", 88), "jungle"],
  ["demo-4", "补刀不漏一个", rank("MASTER", null, 233), "bottom"],
  ["demo-5", "眼位守护者", null, "utility"],
];

/** The seed a demo player's summary is drawn from. */
const seedOf = (puuid: string): number => {
  const index = TEAM.findIndex(([id]) => id === puuid);
  return index === -1 ? puuid.length : index + 3;
};

const SUMMARIES = new Map(
  TEAM.map(([puuid, name, tierRank]) => [puuid, summary(puuid, name, seedOf(puuid), tierRank)]),
);

// ---- 赛后战报 (the post-game report) ----

/** The report the browser preview shows (`?postgame`, `?postgame&loss`; `&client` for one scored
 *  from the client's own copy): the demo player's newest ranked game won, or lost, from their
 *  history, with the demo's names. */
export function demoPostGame(result: "win" | "loss", fromClient = false): PostGameView {
  const games = history(DEMO_PLAYER, "暗夜里的光", seedOf(DEMO_PLAYER), 60);
  const game =
    games.find(
      (entry) =>
        entry.kind === "matched" && entry.queueId === 420 && entry.line.win === (result === "win"),
    ) ?? games[0];
  if (!game) throw new Error("the demo player has games");
  return { game, detail: scoreboard(game.gameId), fromClient };
}

// ---- The history cache (战绩缓存) ----

/** A page the history cache does not hold (`get_match_history` with `stored`). */
const EMPTY_PAGE: MatchPage = {
  puuid: "",
  begin: 0,
  next: 0,
  games: [],
  hasMore: true,
  source: "server",
  checkedAt: null,
  unconfirmed: false,
  partial: false,
};

/** The players the demo's history cache keeps: whose, and when each was last shown. */
const KEPT_PLAYERS: [string, StoredKind, number][] = [
  ["demo-me", "me", NOW - 40 * 60_000],
  ["demo-3", "met", NOW - 2 * 3_600_000],
  ["demo-2", "viewed", NOW - 26 * 3_600_000],
];

/** What the cache keeps of a player: how many places, and when their newest games were last
 *  confirmed; `null` for a player it does not keep. */
function keptOf(puuid: string): { places: number; checkedAt: number } | null {
  if (puuid === "demo-me")
    return { places: Number.POSITIVE_INFINITY, checkedAt: NOW - 40 * 60_000 };
  if (puuid === "demo-3") return { places: 30, checkedAt: NOW - 2 * 3_600_000 };
  if (puuid === "demo-2")
    return { places: Number.POSITIVE_INFINITY, checkedAt: NOW - 26 * 3_600_000 };
  return null;
}

/** Five players in the default five Rift tiers, as the core ranks them: one in each tier. */
const RATINGS: Seat["rating"][] = [
  {
    score: 7.4,
    tier: 0,
    tiers: 5,
    label: "峡谷通天代",
    grade: null,
    title: "版本答案",
    quip: "对面五个人准备举报代练",
  },
  {
    score: 5.2,
    tier: 2,
    tiers: 5,
    label: "峡谷公务员",
    grade: null,
    title: null,
    quip: "按时上班，准时打卡",
  },
  {
    score: 6.8,
    tier: 1,
    tiers: 5,
    label: "人形防御塔",
    grade: null,
    title: null,
    quip: "塔在人在，人在塔也在",
  },
  {
    score: 4.6,
    tier: 3,
    tiers: 5,
    label: "移动眼位",
    grade: null,
    title: "峡谷慈善家",
    quip: "站在哪里，哪里就有视野",
  },
  {
    score: 3.9,
    tier: 4,
    tiers: 5,
    label: "纯正牛马",
    grade: null,
    title: "黑白电视机资深会员",
    quip: "勤勤恳恳地给对面创造游戏体验",
  },
];

const DAY = 86_400_000;

/** Each demo seat's mastery of the champion on it; the fourth player has never played theirs. */
const MASTERIES: Mastery[] = [
  { level: 24, points: 265_400, lastPlayed: NOW - 2 * DAY },
  { level: 9, points: 61_300, lastPlayed: NOW - 6 * DAY },
  { level: 31, points: 412_345, lastPlayed: NOW - 75 * DAY },
  { level: 0, points: 0, lastPlayed: 0 },
  { level: 18, points: 190_149, lastPlayed: NOW - DAY },
];

/** A seat's champion within its player's recent form, counted as the core counts it
 *  (`analysis::pick_stats`), with the demo's mastery of it. */
function pickOf(championId: number, stats: PlayerSummary | undefined, index: number) {
  if (!stats || championId <= 0) return {};
  const played = stats.recent.matches.filter(
    (game) => game.championId === championId && !game.remake,
  );
  return {
    pick: {
      championId,
      games: played.length,
      wins: played.filter((game) => game.win).length,
      window: stats.recent.games,
      mastery: MASTERIES[index % MASTERIES.length] ?? null,
    },
  };
}

/** The demo team, each player's form read within `family` as the core reads it for the queue. */
function seats(family: ModeFamily | null): Seat[] {
  return TEAM.map(([puuid, name, tierRank, position], index) => {
    const stats = SUMMARIES.has(puuid)
      ? summary(puuid, name, seedOf(puuid), tierRank, family)
      : undefined;
    const championId = [103, 86, 64, 222, 412][index] ?? 0;
    return {
      puuid,
      name: { gameName: name, tagLine: String(10_003 + index) },
      championId,
      intent: index === 4,
      position,
      spells: [4, 14],
      isSelf: index === 0,
      // The lobby's party is 1; two others played together lately, which the core infers.
      premade: index === 3 || index === 4 ? 1 : index === 1 || index === 2 ? 2 : null,
      premadeInferred: index === 1 || index === 2,
      note: null,
      autofilled: false,
      stats: stats ? { state: "ready", ...stats } : { state: "loading" },
      rating: RATINGS[index] ?? null,
      ...pickOf(championId, stats, index),
    };
  });
}

/** Hextech ARAM: one team, a bench and a reroll, the callout already written: best tier first,
 *  each line naming the seat (the place in the team as champ select lists it) and the player. */
function champSelect(): ChampSelectView {
  return {
    gameId: 1,
    queueId: 2400,
    timer: { phase: "BAN_PICK", endsAt: Date.now() + 47_000, totalMs: 60_000 },
    // The blue side's cells, 0 to 4, in the order champ select lists the team.
    myTeam: seats("aram").map((seat, index) => ({ ...seat, cellId: index })),
    theirTeam: [],
    myBans: [],
    theirBans: [],
    benchEnabled: true,
    bench: [99, 81, 22, 157],
    rerollsRemaining: 1,
    side: "blue",
    recommendations: [],
    marked: [],
    callout: [
      "📢【蓝色方】winer 战绩鉴定",
      "1L: 👑 峡谷通天代|近50场胜率60%|KDA4.1|战力7.4",
      "3L: 🔥 人形防御塔|近50场胜率55%|KDA3.6|战力6.8",
      "2L: 👌 峡谷公务员|近50场胜率50%|KDA2.9|战力5.2",
      "4L: 😅 移动眼位|近50场胜率45%|KDA2.4|战力4.6",
      "5L: 💀 纯正牛马|近50场胜率40%|KDA2.0|战力3.9",
    ],
  };
}

// Callout: a running game, with both teams' lines the shortcut can type into the game's chat.

/** The demo team in a ranked game on the blue side against five rated players on the red side,
 *  the enemy to watch, the one to go after and the team's own lines written as the core writes
 *  them: every player by champion. */
export function demoGame(): GameView {
  const enemies: Seat[] = (
    [
      ["demo-r1", "红方上单", 157, 4, 3.4, "纯正牛马"],
      ["demo-r2", "红方打野", 121, 0, 7.6, "峡谷通天代"],
      ["demo-r3", "红方中单", 238, 2, 5.4, "峡谷公务员"],
      ["demo-r4", "红方射手", 81, 1, 6.6, "人形防御塔"],
      ["demo-r5", "红方辅助", 89, 3, 4.5, "移动眼位"],
    ] as const
  ).map(([puuid, name, championId, tier, score, label], index) => {
    const stats = summary(puuid, name, championId % 7, null, "rift");
    return {
      puuid,
      name: { gameName: name, tagLine: "20001" },
      championId,
      ...pickOf(championId, stats, index + 2),
      intent: false,
      position: null,
      spells: [4, 14],
      isSelf: false,
      premade: null,
      premadeInferred: false,
      note: null,
      autofilled: false,
      stats: { state: "ready", ...stats },
      rating: { score, tier, tiers: 5, label, grade: null, title: null, quip: null },
    };
  });
  return {
    gameId: 2,
    queueId: 420,
    // Solo/Duo: each ranked player's record goes with their rank.
    teams: [
      seats("rift").map((seat) => ({
        ...seat,
        intent: false,
        ...(seat.stats.state === "ready"
          ? { rankedRecord: { queue: "solo" as const, rank: seat.stats.ranked.solo } }
          : {}),
      })),
      enemies,
    ],
    sides: true,
    callout: [
      "【敌方·红色方】winer 战绩鉴定",
      "小心【卡兹克】|档位峡谷通天代|近50场胜率65%|KDA4.6",
      "对面【亚索】|档位纯正牛马|近50场胜率35%|可以多抓",
    ],
    // As champ select's lines, the champion in brackets where the seat and the name were.
    allyCallout: [
      "【我方·蓝色方】winer 战绩鉴定",
      "【阿狸】|档位峡谷通天代|近50场胜率60%|KDA4.1|战力7.4",
      "【李青】|档位人形防御塔|近50场胜率55%|KDA3.6|战力6.8",
      "【盖伦】|档位峡谷公务员|近50场胜率50%|KDA2.9|战力5.2",
      "【金克丝】|档位移动眼位|近50场胜率45%|KDA2.4|战力4.6",
      "【锤石】|档位纯正牛马|近50场胜率40%|KDA2.0|战力3.9",
    ],
    marked: [],
  };
}

// ---- The profile tools: a wardrobe, challenges with levels, and settings backed up before. ----

/** Skin lines the demo's champions come in, after their base skin. */
const SKIN_LINES = ["星之守护者", "源计划", "K/DA", "灵魂莲华", "西部魔影", "未来战士", "冰雪节"];

/** Every demo champion's base skin and two to four more, some owned, as the client lists them. */
const SKINS: SkinChoice[] = CHAMPIONS.flatMap(([id, title, short, alias], index) => {
  const art = (number: number) => {
    const folder = number === 0 ? "Base" : `Skin${String(number).padStart(2, "0")}`;
    const images = `/lol-game-data/assets/ASSETS/Characters/${alias}/Skins/${folder}/Images`;
    const file = alias.toLowerCase();
    return {
      tile: `${images}/${file}_splash_tile_${number}.jpg`,
      splash: `${images}/${file}_splash_centered_${number}.jpg`,
    };
  };
  const lines = SKIN_LINES.slice(index % 3, (index % 3) + 2 + (index % 3));
  return [
    { id: id * 1000, championId: id, name: title, owned: true, base: true, ...art(0) },
    ...lines.map((line, at) => ({
      id: id * 1000 + at + 1,
      championId: id,
      name: `${line} ${short}`,
      owned: (index + at) % 3 === 0,
      base: false,
      ...art(at + 1),
    })),
  ];
});

const CHALLENGE_CHOICES: ChallengeToken[] = [
  ["101304", "闪电战", "赢得【极地大乱斗】对局且对局时长低于13分钟", "MASTER"],
  ["101101", "伤害爆表", "在【极地大乱斗】中造成超过1800点每分钟伤害", "MASTER"],
  ["505005", "射手收藏家", "使用不同的射手英雄获得S-或更高评分", "DIAMOND"],
  ["505006", "辅助收藏家", "使用不同的辅助英雄获得S-或更高评分", "DIAMOND"],
  [
    "101000",
    "极地权威",
    "获取来自【极地斗士】、【极地妙手】、【极地战士】等分组中的成就进度",
    "PLATINUM",
  ],
  ["101203", "雪球大战", "在【极地大乱斗】中用雪球命中英雄", "PLATINUM"],
  ["101104", "回血不如回温泉", "在【极地大乱斗】中击杀近期获得过治疗包的对手", "GOLD"],
  ["101206", "魄罗破咯", "在【极地大乱斗】中导致一个魄罗爆炸", "BRONZE"],
].map(([id, name, description, level]) => ({
  id: Number(id),
  name: name ?? "",
  description: description ?? "",
  level: level as ChallengeToken["level"],
  icon: `/lol-game-data/assets/ASSETS/Challenges/Config/${id}/Tokens/${level}.png`,
}));

const TITLE_CHOICES: TitleChoice[] = [
  { id: 1, name: "初窥门径" },
  { id: 10120601, name: "魄罗饲养员" },
  { id: 10120303, name: "雪球狙神" },
  { id: 1435, name: "混沌代理人" },
  { id: 1436, name: "日光浴恶魔" },
];

/** The client's default banner, then the banners the demo player owns, as the core lists them. */
const BANNER_CHOICES: BannerChoice[] = [
  ["", "default", "", "default.png"],
  ["6", "event", "北极星(2023)贵族旗帜", "wn2023.png"],
  ["24", "event", "魄罗之王的旗帜", "ARAM_Banner.png"],
].map(([id, kind, name, file]) => ({
  id: id ?? "",
  kind: kind as BannerChoice["kind"],
  name: name ?? "",
  art: `/lol-game-data/assets/ASSETS/Regalia/BannerSkins/${file}`,
}));

/** What the status message becomes when the client shows `availability` with `current`, as the
 *  core's `mobile_message_for` decides it; `null` leaves it. */
function mobileMessageFor(availability: string, current: string, on: boolean): string | null {
  if (!["chat", "away", "mobile", "offline"].includes(availability)) return null;
  if (on && availability === "mobile") return current.trim() ? null : MOBILE_MESSAGE;
  return current === MOBILE_MESSAGE ? "" : null;
}

// Social: friends at play and a party in the lobby, as the core draws them.

/** Friends in game and in champ select: two in one ARAM game (group 1), one in a ranked game that
 *  can be spectated, one picking; and one at the home screen, whom the panel leaves out. */
function friends(): FriendsView {
  const now = Date.now();
  const friend = (
    puuid: string,
    gameName: string,
    status: FriendsView["friends"][number]["status"],
    group: number | null = null,
  ): FriendsView["friends"][number] => ({
    puuid,
    name: { gameName, tagLine: String(20_000 + puuid.length) },
    iconId: 29,
    availability: status.state === "outOfGame" ? "chat" : "dnd",
    status,
    group,
  });
  return {
    friends: [
      friend("friend-1", "上分小能手", {
        state: "inGame",
        mode: "排位赛 单排/双排",
        queueId: 420,
        startedAt: now - 25 * 60_000 - 12_000,
        observable: true,
      }),
      friend(
        "friend-2",
        "峡谷夜行者",
        {
          state: "inGame",
          mode: "极地大乱斗",
          queueId: 450,
          startedAt: now - 12 * 60_000 - 34_000,
          observable: false,
        },
        1,
      ),
      friend(
        "friend-3",
        "补兵机器",
        {
          state: "inGame",
          mode: "极地大乱斗",
          queueId: 450,
          startedAt: now - 12 * 60_000 - 33_000,
          observable: false,
        },
        1,
      ),
      friend("friend-4", "辅助永不死", {
        state: "champSelect",
        mode: "海克斯大乱斗",
        queueId: 2400,
        since: now - 40_000,
      }),
      friend("friend-5", "周末玩家", { state: "outOfGame" }),
    ],
  };
}

/** A party of three in a ranked lobby, the local player leading it; one member still loading. */
export function demoLobby(): LobbyView {
  const ready = (puuid: string): LobbyView["members"][number]["stats"] => {
    const stats = SUMMARIES.get(puuid);
    return stats ? { state: "ready", ...stats } : { state: "loading" };
  };
  return {
    queueId: 420,
    custom: false,
    members: [
      {
        puuid: "demo-me",
        name: { gameName: "暗夜里的光", tagLine: "10003" },
        iconId: 29,
        isSelf: true,
        leader: true,
        positions: ["middle", "fill"],
        stats: ready("demo-me"),
        score: 7.4,
        note: null,
      },
      {
        puuid: "demo-2",
        name: { gameName: "峡谷清道夫", tagLine: "10004" },
        iconId: 29,
        isSelf: false,
        leader: false,
        positions: ["top", "jungle"],
        stats: ready("demo-2"),
        score: 5.2,
        note: {
          tag: "reliable",
          text: "上次一起打团很靠谱",
          name: { gameName: "峡谷清道夫", tagLine: "10004" },
          updatedAt: Date.UTC(2026, 9, 1),
        },
      },
      {
        puuid: "demo-6",
        name: { gameName: "新来的队友", tagLine: "10009" },
        iconId: 29,
        isSelf: false,
        leader: false,
        positions: ["utility"],
        stats: { state: "loading" },
        score: null,
        note: null,
      },
    ],
  };
}

export const DEFAULT_SETTINGS: Settings = {
  appearance: {
    theme: "hextech",
    accent: "default",
    density: "comfortable",
    fontSize: 13,
    reduceMotion: false,
  },
  general: {
    closeToTray: true,
    language: "zh-CN",
    augmentDetails: true,
    titles: true,
    hotkey: "Alt+Backquote",
    autoUpdate: true,
    detailsHotkey: null,
    detailsMode: "hold",
    postGame: { enabled: true, hideAfter: 15 },
  },
  automation: {
    accept: { enabled: true, delayMs: 1500 },
    pick: {
      enabled: true,
      lockIn: true,
      declareIntent: true,
      skipWhenFilled: true,
      champions: {
        any: [103, 1],
        top: [],
        jungle: [],
        middle: [103, 238],
        bottom: [],
        utility: [],
      },
    },
    ban: {
      enabled: false,
      champions: { any: [157], top: [], jungle: [], middle: [], bottom: [], utility: [] },
    },
    playAgain: false,
    callout: {
      auto: false,
      delay: true,
      delayMs: 1500,
      audience: "team",
      delivery: "block",
      includeSelf: true,
      header: "",
      template: "",
      tiers: "riftFive",
      customTiers: [],
      hotkey: null,
      inGame: false,
      watchTemplate: "",
      targetTemplate: "",
      allyTemplate: "",
      gameTeams: "enemies",
      style: "rich",
    },
    bench: { enabled: true, champions: [103, 99, 22] },
    scopes: defaultScopes(),
    loadout: { applyMine: true, recommended: true },
    itemSets: false,
    claimRewards: false,
  },
  plugin: {
    auto: true,
    teamPanel: true,
    hidePromotions: false,
    benchNoCooldown: true,
    loaderDir: null,
    penguIfeo: false,
    friendStatus: true,
    lobbyPanel: true,
    // The history panel in the client.
    historyInClient: true,
    loadoutPanel: true,
    loadoutPanelOpen: true,
  },
  profile: {
    rankDisguise: { enabled: false, queue: "solo", tier: "DIAMOND", division: "I" },
    presence: { remember: false, availability: "chat", statusMessage: null, mobileMessage: false },
  },
  builds: {
    enabled: true,
    riftSource: "tencent",
    aramSource: "opGg",
    arenaSource: "opGg",
    hextechFallback: true,
    recommend: true,
  },
  history: {
    hideCustomGames: true,
    // Where the share dialog starts (`ShareDefaults::default`).
    share: { ownName: true, otherNames: false, card: "personal" },
    // 战绩缓存, on with 256 MB (`HistoryStoreSettings::default`).
    store: { enabled: true, capMb: 256 },
  },
  // The Quick chat page: none of the user's lines or messages, no shortcut, no library in use.
  comeback: {
    lines: [],
    hotkey: null,
    allHotkey: null,
    inGame: false,
    phrases: [],
    phraseHotkey: null,
    library: { enabled: false, level: "mild" },
    trade: { onAsk: false, onDone: false, thanks: "" },
    messages: [],
    spacing: { on: false, intervalMs: 500 },
    postGame: { lines: [], hotkey: null, intervalMs: 100 },
  },
  marks: {
    alert: true,
    alertTags: { ace: true, reliable: true, weak: true, toxic: true, troll: true },
    enemies: false,
    highlight: true,
  },
  experimental: { wegame: false },
};

/** The downloaded library's status before any download (`ComebackLibrary::default`). */
const NO_LIBRARY: ComebackLibrary = {
  downloaded: false,
  mild: 0,
  strong: 0,
  fetchedAt: null,
  edited: false,
};

/** Stand-ins for the downloaded lines: the demo ships none of the real library. */
const DEMO_LIBRARY: ComebackLibraryLines = {
  mild: Array.from({ length: 62 }, (_, n) => `示例语句 ${n + 1}`),
  strong: Array.from({ length: 7 }, (_, n) => `示例重话 ${n + 1}`),
};

/** As `comeback::edited_lines` keeps a set: spaces folded, cut to 200 characters, blanks and
 *  repeats dropped. */
function editedLines(lines: readonly string[]): string[] {
  const kept = lines
    .map((line) =>
      Array.from(line.split(/\s+/u).filter(Boolean).join(" ")).slice(0, 200).join("").trimEnd(),
    )
    .filter((line) => line !== "");
  return [...new Set(kept)].slice(0, 5000);
}

/** The tier names `rule` ranks with, best first, as the core resolves them (`callout::tier_names`):
 *  fewer than two names of the user's own stand in for none. */
function tierNames(rule: CalloutRule): string[] {
  if (rule.tiers !== "custom") return TIER_NAMES[rule.tiers]["zh-CN"];
  const own = rule.customTiers.map((name) => name.trim()).filter(Boolean);
  return own.length >= 2 ? own : TIER_NAMES.horses["zh-CN"];
}

/** The demo, in champ select; with `inGame`, in the demo game (`demoGame`), for the match details
 *  panel's page (`?details`). */
/** The onboarding record the demo starts from: nothing due, no card, no Star prompt, unless a
 *  test or the browser preview (`?whatsnew`, `?welcome`, `?star=…`) asks for one. */
export interface DemoOnboarding {
  /** The versions the automatic introduction shows, newest first. */
  whatsNew: string[];
  since: string | null;
  earlier: boolean;
  welcome: boolean;
  days: number;
  games: number;
  /** The Star moments the caps allow; a prompt shown takes them all (the fourteen days' gap). */
  starMoments: StarMoment[];
  starOpened: boolean;
  /** The usage statistics' one-time notice is due (a build that sends, not yet told). */
  telemetryNotice: boolean;
  /** The WeChat card's caps allow it; a card shown takes it (once a version), and a Star prompt
   *  shown takes it too (three days apart), as the card takes the Star's moments. */
  wechat: boolean;
  /** 已关注. */
  wechatFollowed: boolean;
}

/** The browser preview's onboarding, from its address: `?whatsnew` (0.0.28's introduction),
 *  `?welcome` (a new install's 开始使用 card), `?star=firstSuccess|longUse|shared`, `?telemetry`
 *  (the usage statistics' notice; `?telemetry=none` is a build without a server, which has none),
 *  `?wechat` (the WeChat card, idle a minute after the start). */
export function demoOnboardingFrom(search: string): Partial<DemoOnboarding> {
  const params = new URLSearchParams(search);
  const star = params.get("star");
  return {
    ...(params.has("telemetry") && params.get("telemetry") !== "none"
      ? { telemetryNotice: true }
      : {}),
    ...(params.has("whatsnew") ? { whatsNew: ["0.0.28"] } : {}),
    ...(params.has("welcome") ? { welcome: true, games: 0 } : {}),
    ...(star === "firstSuccess" || star === "longUse" || star === "shared"
      ? { starMoments: [star] }
      : {}),
    ...(params.has("wechat") ? { wechat: true } : {}),
  };
}

const DEMO_ONBOARDING: DemoOnboarding = {
  whatsNew: [],
  since: null,
  earlier: false,
  welcome: false,
  days: 9,
  games: 23,
  starMoments: [],
  starOpened: false,
  telemetryNotice: false,
  wechat: false,
  wechatFollowed: false,
};

/** The demo's usage statistics: a sending build's, its server the design's placeholder. */
const DEMO_TELEMETRY_ID = "7f3c9a2e-5b1d-4c8e-9a0f-3e6b2d1c41d8";

export function demoBackend({
  inGame = false,
  postGame,
  idle = false,
  setups = false,
  offline = false,
  kept: keptHistory = offline,
  onboarding: onboardingStart,
  telemetryServer = true,
}: {
  inGame?: boolean;
  /** At a game's end, its post-game report the one `demoPostGame` makes (`?postgame`). */
  postGame?: { result: "win" | "loss"; fromClient?: boolean };
  /** The client idle rather than in champ select: where the onboarding prompts may show. */
  idle?: boolean;
  /** A few setups of the user's own already saved (我的方案), as the browser preview shows. */
  setups?: boolean;
  /** No client: the history cache shows what it kept (`?offline` in the browser preview). */
  offline?: boolean;
  /** The history cache keeps the user's history and two players' (`?kept`; always offline). */
  kept?: boolean;
  onboarding?: Partial<DemoOnboarding>;
  /** A build with a statistics server (the release's); off, a build that never sends. */
  telemetryServer?: boolean;
} = {}): Backend {
  let onboarding: DemoOnboarding = { ...DEMO_ONBOARDING, ...onboardingStart };
  const onboardingView = (bundled: string[]): OnboardingView => ({
    whatsNew: {
      versions: onboarding.whatsNew.filter((version) => bundled.includes(version)),
      since: onboarding.since,
      earlier: onboarding.earlier,
    },
    welcome: onboarding.welcome,
    days: onboarding.days,
    games: onboarding.games,
    starOpened: onboarding.starOpened,
    starStopped: onboarding.starOpened,
    starMoments: onboarding.starOpened ? [] : onboarding.starMoments,
    telemetryNotice: telemetryServer && onboarding.telemetryNotice,
    wechat: onboarding.wechat && !onboarding.wechatFollowed,
  });
  let settings = DEFAULT_SETTINGS;
  // Browser-only sample identities; these never represent a real server lookup.
  const regionalPlayers = new Map<string, PlayerSummary>();
  const samplePlayer = (puuid: string, platformId?: string) =>
    regionalPlayers.get(`${platformId ?? ""}:${puuid}`) ?? SUMMARIES.get(puuid);
  const listeners = new Set<(event: Event) => void>();
  const updateListeners = new Set<(status: UpdateStatus) => void>();
  const hotkeyListeners = new Set<(status: HotkeyStatus) => void>();
  const emit = (event: Event) => listeners.forEach((listener) => listener(event));
  let update: UpdateStatus = { state: "upToDate", version: "0.2.0", checkedAt: NOW };
  // The shell's shortcuts: each registered whenever it is named and not let go for the recorder.
  const held = (shortcut: string | null, suspended: boolean) => ({
    shortcut,
    active: shortcut !== null && !suspended,
    error: null,
  });
  const hotkeyOf = (suspended: boolean): HotkeyStatus => ({
    ...held(settings.general.hotkey, suspended),
    suspended,
    callout: held(settings.automation.callout.hotkey, suspended),
    comeback: held(settings.comeback.hotkey, suspended),
    comebackAll: held(settings.comeback.allHotkey, suspended),
    phrase: held(settings.comeback.phraseHotkey, suspended),
    messages: Array.from({ length: QUICK_LIMIT }, (_, n) =>
      held(settings.comeback.messages[n]?.hotkey ?? null, suspended),
    ),
    postGame: held(settings.comeback.postGame.hotkey, suspended),
  });
  let hotkey = hotkeyOf(false);
  const setHotkey = (suspended: boolean) => {
    hotkey = hotkeyOf(suspended);
    hotkeyListeners.forEach((listener) => listener(hotkey));
    return hotkey;
  };
  // The Comebacks page: no library until one is downloaded.
  let library = NO_LIBRARY;
  let libraryLines: ComebackLibraryLines = { mild: [], strong: [] };
  /** As the core does after a download or a removal: the library's switch saved off. */
  const switchLibraryOff = () => {
    if (!settings.comeback.library.enabled) return;
    settings = {
      ...settings,
      comeback: {
        ...settings.comeback,
        library: { ...settings.comeback.library, enabled: false },
      },
    };
    emit({ type: "settings", data: settings });
  };
  const notes = new Map<string, PlayerNote>([
    [
      "demo-7",
      {
        tag: "weak",
        text: "上把逆风一直送，还开了投降",
        name: { gameName: "上等马", tagLine: "10010" },
        updatedAt: Date.now() - 86_400_000,
      },
    ],
  ]);
  let plugin: PluginStatus = {
    loaderDir: "C:\\Users\\Player\\AppData\\Local\\app.winer.desktop\\pengu",
    active: true,
    managed: true,
    bundledLoader: "1.1.6",
    occupied: false,
    setupError: null,
    needsElevation: false,
    installedVersion: "0.2.0",
    bundledVersion: "0.2.0",
    current: true,
    connected: 2,
    foreignActivation: null,
  };

  const snapshot: Snapshot = {
    rev: 1,
    connection: offline
      ? { status: "searching" }
      : { status: "connected", port: 62194, platformId: "HN10" },
    me: offline
      ? null
      : {
          puuid: "demo-me",
          name: { gameName: "暗夜里的光", tagLine: "10003" },
          level: 312,
          iconId: 29,
          ranked: { solo: rank("DIAMOND", "II", 56), flex: rank("PLATINUM", "I", 75) },
        },
    phase: offline
      ? "None"
      : inGame
        ? "InProgress"
        : postGame
          ? "EndOfGame"
          : idle
            ? "None"
            : "ChampSelect",
    champSelect: offline || inGame || postGame || idle ? null : champSelect(),
    game: !offline && inGame ? demoGame() : null,
    friends: offline ? null : friends(),
    // The client shows no lobby during champ select.
    lobby: null,
    // The experimental WeGame source is off.
    wegame: null,
  };
  // Champ select's runes and spells: the local player (cell 0) holds Ahri (103). A change draws
  // champ select again, as the core does.
  const loadout = demoLoadout(
    1,
    103,
    () => {
      snapshot.rev += 1;
      emit({
        type: "update",
        data: { rev: snapshot.rev, patch: { key: "champSelect", value: withLoadout() } },
      });
    },
    setups,
    () => settings.builds.enabled,
  );
  const withLoadout = (): ChampSelectView => ({ ...champSelect(), loadout: loadout.view() });

  // The profile the demo player shows, and what they backed up before.
  let presence: Presence = { availability: "chat", statusMessage: "今晚上分" };
  /** The mobile state's message, put up or taken down as the core does. */
  const followMobileMessage = (on: boolean): Presence => {
    const message = mobileMessageFor(presence.availability, presence.statusMessage, on);
    if (message !== null) presence = { ...presence, statusMessage: message };
    return presence;
  };
  let background: number | null = 103003;
  let shown = { tokens: [101304, 505005], title: 1436 as number | null, banner: "24" };
  const challengeProfile = (): ChallengeProfile => ({
    tokens: shown.tokens.flatMap((id) => CHALLENGE_CHOICES.filter((token) => token.id === id)),
    title: TITLE_CHOICES.find((title) => title.id === shown.title) ?? null,
    challenges: CHALLENGE_CHOICES,
    titles: TITLE_CHOICES,
    banner: shown.banner,
    banners: BANNER_CHOICES,
  });
  let backups: BackupInfo[] = [
    {
      id: NOW - 86_400_000,
      takenAt: NOW - 86_400_000,
      size: 8_402,
      channels: ["general", "hotkeys"],
    },
    { id: NOW - 5 * 86_400_000, takenAt: NOW - 5 * 86_400_000, size: 5_877, channels: ["hotkeys"] },
  ];
  const keep = (backup: BackupInfo) => {
    backups = [backup, ...backups].sort((a, b) => b.id - a.id).slice(0, 10);
    return backup;
  };

  setTimeout(
    () => emit({ type: "notice", data: { at: Date.now(), kind: { kind: "accepted" } } }),
    1200,
  );
  setTimeout(
    () =>
      emit({
        type: "notice",
        data: { at: Date.now(), kind: { kind: "declared", championId: 103 } },
      }),
    2400,
  );

  const handlers: { [K in CommandName]: (args: Commands[K]["args"]) => Commands[K]["result"] } = {
    get_snapshot: () => ({
      ...snapshot,
      champSelect: snapshot.champSelect && withLoadout(),
      friends: friends(),
    }),
    get_settings: () => settings,
    set_settings: ({ settings: next }) => {
      // As the core keeps quick messages: a blank one goes, with its shortcut; ten at most.
      const messages = next.comeback.messages
        .map((message) => ({ ...message, text: message.text.replace(/\s+/gu, " ").trim() }))
        .filter((message) => message.text !== "")
        .slice(0, QUICK_LIMIT);
      settings = { ...next, comeback: { ...next.comeback, messages } };
      if (
        settings.general.hotkey !== hotkey.shortcut ||
        settings.automation.callout.hotkey !== hotkey.callout.shortcut ||
        settings.comeback.hotkey !== hotkey.comeback.shortcut ||
        settings.comeback.allHotkey !== hotkey.comebackAll.shortcut ||
        settings.comeback.phraseHotkey !== hotkey.phrase.shortcut ||
        hotkey.messages.some(
          (slot, n) => (settings.comeback.messages[n]?.hotkey ?? null) !== slot.shortcut,
        )
      )
        setHotkey(hotkey.suspended);
      return settings;
    },
    get_game_data: () => GAME_DATA,
    get_stored_history: ({ puuid, platformId }): MatchPage => {
      const kept = keptHistory ? keptOf(puuid) : null;
      if (kept === null || platformId) return { ...EMPTY_PAGE, puuid };
      const all = history(
        puuid,
        samplePlayer(puuid, platformId)?.name?.gameName ?? "对手",
        puuid.length,
        historyLength(puuid),
      );
      const games = all.slice(0, Math.min(50, kept.places));
      return {
        puuid,
        begin: 0,
        next: games.length,
        games,
        hasMore: games.length < all.length,
        source: "server",
        checkedAt: kept.checkedAt,
        unconfirmed: true,
        partial: false,
      };
    },
    get_match_history: ({ puuid, begin, count, platformId }): MatchPage => {
      const all = history(
        puuid,
        samplePlayer(puuid, platformId)?.name?.gameName ?? "对手",
        puuid.length,
        historyLength(puuid),
      );
      // The history cache (战绩缓存): the user's own games, kept whole; a teammate's newest 30.
      const kept = keptHistory ? keptOf(puuid) : null;
      if (offline) {
        if (kept === null)
          throw { code: "notConnected", message: "the League client is not connected" };
        const end = Math.min(all.length, kept.places);
        const games = all.slice(begin, Math.min(end, begin + count));
        const atEnd = begin + games.length >= end;
        const partial = atEnd && end < all.length;
        return {
          puuid,
          begin,
          next: begin + games.length,
          games,
          hasMore: !atEnd,
          source: "server",
          checkedAt: kept.checkedAt,
          unconfirmed: true,
          partial,
        };
      }
      const games = all.slice(begin, begin + count);
      return {
        puuid,
        begin,
        next: begin + games.length,
        games,
        hasMore: begin + count < all.length,
        source: "server",
        checkedAt: kept ? NOW : null,
        unconfirmed: false,
        partial: false,
      };
    },
    get_match_detail: ({ gameId }) => scoreboard(gameId),
    get_augment_details: () => [
      {
        id: 1004,
        description: "你的终极技能已被封印。获得35%技能伤害、治疗效果、护盾和70技能急速。",
      },
      { id: 2103, description: "狙击敌方英雄会引发一个延迟伤害爆炸。" },
      { id: 1116, description: "你的闪现有3层充能。在120秒后，再次获得所有充能。" },
      { id: 2102, description: "每一秒，对附近的敌方英雄们施加一层可叠加的灼烧。" },
    ],
    find_player: ({ riotId, platformId }) => {
      let found = SUMMARIES.get("demo-3");
      if (!found || !riotId.includes("#"))
        throw { code: "notFound", message: `no player is called ${riotId}` };
      // A Riot ID that plays elsewhere: found on HN1, its account on TJ100 too.
      if (!platformId && riotId.trim() === CROSS_REGION_ID) {
        const split = riotId.lastIndexOf("#");
        const puuid = `demo-xr-${riotId.trim()}`;
        const name = {
          gameName: riotId.slice(0, split).trim(),
          tagLine: riotId.slice(split + 1).trim(),
        };
        for (const [region, level] of [
          ["HN1", 312],
          ["TJ100", 41],
        ] as const) {
          regionalPlayers.set(`${region}:${puuid}`, {
            ...found,
            puuid,
            name,
            level,
            ranked: { solo: null, flex: null },
          });
        }
        return {
          puuid,
          name,
          level: 312,
          iconId: found.iconId,
          private: false,
          ranked: { solo: null, flex: null },
          region: "HN1",
          otherRegions: ["TJ100"],
        };
      }
      if (platformId) {
        const split = riotId.lastIndexOf("#");
        found = {
          ...found,
          puuid: `demo-${platformId}-${riotId}`,
          name: {
            gameName: riotId.slice(0, split).trim(),
            tagLine: riotId.slice(split + 1).trim(),
          },
          ranked: { solo: null, flex: null },
        };
        regionalPlayers.set(`${platformId}:${found.puuid}`, found);
      }
      return {
        puuid: found.puuid,
        name: found.name,
        level: found.level,
        iconId: found.iconId,
        private: false,
        ranked: found.ranked,
        region: platformId ?? null,
        otherRegions: [],
      };
    },
    get_player_regions: () => [],
    get_player_summary: ({ puuid, platformId }) => {
      const player =
        samplePlayer(puuid, platformId) ??
        summary(puuid, "对手", seedOf(puuid), rank("GOLD", "III", 40));
      if (!offline) return player;
      const kept = keptOf(puuid);
      if (kept === null)
        throw { code: "notConnected", message: "the League client is not connected" };
      return { ...player, asOf: kept.checkedAt };
    },
    get_presence: () => presence,
    set_availability: ({ availability }) => {
      presence = { ...presence, availability };
      return settings.profile.presence.mobileMessage ? followMobileMessage(true) : presence;
    },
    apply_mobile_message: () => followMobileMessage(settings.profile.presence.mobileMessage),
    set_status_message: ({ message }) => {
      presence = { ...presence, statusMessage: message };
      return null;
    },
    restart_client_ui: () => null,
    send_callout: () => champSelect().callout.length,
    preview_callout: ({ rule }) => {
      const names = tierNames(rule);
      const graded = rule.tiers === "grades";
      // As the core does: the tiers take the seats in order, 1L for the best; the rich style adds
      // its emoji and sample size, while free-form details stay out.
      const lines = names.map((name, index) =>
        rule.style === "compact"
          ? `${index + 1}L: ${name}|胜率60%|KDA4.1|战力7.4`
          : `${index + 1}L: ${tierEmoji(index, names.length, graded)} ${name}|近50场胜率60%|KDA4.1|战力7.4`,
      );
      // As the core does: the side and winer's name lead the first line, the opening line after
      // in 【】, unless it opens with a bracket of its own.
      const header = rule.header.trim();
      const opening = header === "" || header.startsWith("【") ? header : `【${header}】`;
      const first = `【蓝色方】winer 战绩鉴定${opening}`;
      return [rule.style === "compact" ? first : `📢${first}`, ...lines];
    },
    bench_swap: () => null,
    reroll: () => null,
    get_plugin_status: () => plugin,
    enable_plugin: () => {
      settings = { ...settings, plugin: { ...settings.plugin, auto: true } };
      emit({ type: "settings", data: settings });
      plugin = {
        ...plugin,
        active: true,
        installedVersion: plugin.bundledVersion,
        current: true,
        connected: 2,
      };
      return plugin;
    },
    disable_plugin: () => {
      settings = { ...settings, plugin: { ...settings.plugin, auto: false } };
      emit({ type: "settings", data: settings });
      plugin = { ...plugin, active: false, installedVersion: null, current: false, connected: 0 };
      return plugin;
    },
    get_app_info: () => ({
      version: "0.2.0",
      elevated: true,
      logDir: "C:\\Users\\demo\\AppData\\Local\\app.winer.desktop\\logs",
      settingsPath: "settings.json",
      notices:
        "# Third-party notices\n\n## Pengu Loader\n\nMIT License\n\nCopyright (c) 2024 Pengu Loader",
    }),
    relaunch_elevated: () => null,
    reveal_logs: () => null,
    get_player_note: ({ puuid }) => notes.get(puuid) ?? null,
    set_player_note: ({ puuid, tag, text, name }) => {
      const trimmed = text.trim();
      if (Array.from(trimmed).length > 200) throw { code: "invalid", message: "too long" };
      if (!tag && !trimmed) {
        notes.delete(puuid);
        return null;
      }
      // As the core: no name keeps the one kept.
      const note = {
        tag,
        text: trimmed,
        name: name ?? notes.get(puuid)?.name ?? null,
        updatedAt: Date.now(),
      };
      notes.set(puuid, note);
      return note;
    },
    list_player_notes: () =>
      [...notes.entries()]
        .map(([puuid, note]) => ({ puuid, note }))
        .sort((a, b) => b.note.updatedAt - a.note.updatedAt),
    delete_player_note: ({ puuid }) => notes.delete(puuid),
    get_player_notes_status: () => ({
      count: notes.size,
      limit: 5000,
      textLimit: 200,
      movedAside: false,
      unreadable: false,
    }),
    clear_player_notes: () => {
      const count = notes.size;
      notes.clear();
      return count;
    },
    export_player_notes: ({ stem }) => ({ file: `${stem}.json`, count: notes.size }),
    // The demo merges an export's notes as they are; the core's import checks each one.
    import_player_notes: ({ text }) => {
      type Entry = PlayerNote & { puuid: string; mark?: NoteTag };
      const file = JSON.parse(text) as { format?: string; marks?: Entry[] };
      if (file.format !== "winer-player-marks" || !Array.isArray(file.marks))
        throw { code: "invalid", message: "this file is not winer's player marks" };
      const report = { added: 0, updated: 0, skipped: 0, invalid: 0, full: 0 };
      for (const { puuid, mark, tag, text: line, name, updatedAt } of file.marks) {
        const current = notes.get(puuid);
        if (current && current.updatedAt >= updatedAt) report.skipped += 1;
        else {
          report[current ? "updated" : "added"] += 1;
          notes.set(puuid, { tag: mark ?? tag, text: line, name, updatedAt });
        }
      }
      return report;
    },
    save_export: ({ stem, format }) => `${stem}.${format}`,
    retry_player: () => null,
    refresh_player: () => null,
    get_chat_apps: () => ["wechat", "qq"],
    focus_chat_app: () => "focused",
    // 赛后战报: the preview's report; its window's own commands have no window to act on.
    get_post_game: () =>
      postGame ? demoPostGame(postGame.result, postGame.fromClient ?? false) : null,
    post_game_drawn: () => null,
    close_post_game: () => null,
    open_post_game_share: () => null,
    note_shared: () => null,
    // The demo has no WeGame to log in to.
    wegame_login: () => null,
    wegame_logout: () => true,
    run_diagnostics: () => ({
      at: Date.now(),
      clientVersion: "16.19.8217343",
      checks: [
        check("client", "ok", "fine", "16.19.8217343", 12),
        check("routes", "ok", "fine", null, 140),
        check("sgp", "ok", "fine", null, 260),
        check("sourceTencent", "ok", "fine", null, 180),
        check("sourceOpgg", "skipped", "sourceOff", null, 0),
        check("sourceAramgg", "ok", "fine", null, 320),
        check("plugin", plugin.active ? "ok" : "fail", plugin.active ? "fine" : "loaderInactive"),
        check("hotkey", "ok", "fine"),
        check("updater", "unknown", "neverChecked"),
      ],
    }),
    // Storage: what winer keeps, and the cleanup.
    ...demoStorageHandlers(() => settings),
    get_offline_history: () =>
      offline
        ? {
            viewer: "demo-me",
            platformId: "HN10",
            players: KEPT_PLAYERS.map(([puuid, kind, usedAt]) => {
              const player = SUMMARIES.get(puuid);
              const kept = keptOf(puuid);
              return {
                puuid,
                platformId: null,
                name: player?.name ?? null,
                iconId: player?.iconId ?? 29,
                kind,
                games: Math.min(kept?.places ?? 0, historyLength(puuid)),
                complete: (kept?.places ?? 0) >= historyLength(puuid),
                usedAt,
              };
            }),
          }
        : null,
    find_stored_player: ({ riotId }) => {
      const wanted = riotId.replace(/\s+/g, "").toLowerCase();
      const found = KEPT_PLAYERS.find(([puuid]) => {
        const name = SUMMARIES.get(puuid)?.name;
        return name && `${name.gameName}#${name.tagLine}`.toLowerCase() === wanted;
      });
      if (!offline) throw { code: "invalid", message: "a client is connected" };
      if (!found) throw { code: "notFound", message: `no player is called ${riotId}` };
      const player = SUMMARIES.get(found[0]);
      return {
        puuid: found[0],
        platformId: null,
        name: player?.name ?? null,
        iconId: player?.iconId ?? 29,
        kind: found[1],
        games: Math.min(keptOf(found[0])?.places ?? 0, historyLength(found[0])),
        complete: (keptOf(found[0])?.places ?? 0) >= historyLength(found[0]),
        usedAt: found[2],
      };
    },
    // The ability card (能力评价).
    ...demoAbilityHandlers(),
    ...demoRewardsHandlers(snapshot.me?.iconId ?? 29),
    get_autostart: () => false,
    set_autostart: ({ enabled }) => enabled,
    get_update_status: () => update,
    check_update: () => {
      update = { state: "upToDate", version: "0.2.0", checkedAt: Date.now() };
      updateListeners.forEach((listener) => listener(update));
      return update;
    },
    install_update: () => null,
    open_releases: () => null,
    open_community: () => null,
    open_docs: () => null,
    get_onboarding: ({ manifests }) =>
      onboardingView(manifests.filter((entry) => entry.highlights).map((entry) => entry.version)),
    mark_whats_new_seen: () => {
      onboarding = { ...onboarding, whatsNew: [], since: null, earlier: false };
      return null;
    },
    dismiss_welcome: () => {
      onboarding = { ...onboarding, welcome: false };
      return null;
    },
    record_star_prompt: ({ moment }) => {
      const allowed = onboardingView([]).starMoments.includes(moment);
      if (allowed) onboarding = { ...onboarding, starMoments: [], wechat: false };
      return allowed;
    },
    open_repo: () => {
      onboarding = { ...onboarding, starOpened: true };
      return null;
    },
    record_wechat_prompt: () => {
      const allowed = onboardingView([]).wechat;
      if (allowed) onboarding = { ...onboarding, wechat: false, starMoments: [] };
      return allowed;
    },
    wechat_followed: () => {
      onboarding = { ...onboarding, wechatFollowed: true };
      return null;
    },
    mark_telemetry_notice_seen: () => {
      onboarding = { ...onboarding, telemetryNotice: false };
      return null;
    },
    telemetry_status: () =>
      telemetryServer
        ? {
            endpoint: "https://stats.example.com",
            id: DEMO_TELEMETRY_ID,
            last: { at: NOW - 3 * 60_000, event: "beat", outcome: { kind: "delivered" } },
            next: JSON.stringify({
              id: DEMO_TELEMETRY_ID,
              event: "beat",
              version: "0.0.28",
              os: "10.0.26100",
              lang: settings.general.language,
              osLang: "zh-CN",
              client: !offline,
            }),
          }
        : { endpoint: null, id: null, last: null, next: null },
    get_skins: () => SKINS,
    get_profile_background: () => background,
    // As the server does with a skin the player does not own: the background stays.
    set_profile_background: ({ skinId }) => {
      if (SKINS.some((skin) => skin.id === skinId && skin.owned)) background = skinId;
      return background;
    },
    get_challenge_profile: challengeProfile,
    // As the server does with a banner the player does not own: the banner stays.
    set_challenge_profile: ({ challengeIds, titleId, bannerId }) => {
      const banner =
        bannerId !== null && BANNER_CHOICES.some((choice) => choice.id === bannerId)
          ? bannerId
          : shown.banner;
      shown = { tokens: challengeIds.slice(0, 3), title: titleId ?? shown.title, banner };
      return challengeProfile();
    },
    get_game_settings_backups: () => backups,
    create_game_settings_backup: () => {
      const id = Math.max(Date.now(), ...backups.map((backup) => backup.id + 1));
      return keep({ id, takenAt: Date.now(), size: 8_410, channels: ["general", "hotkeys"] });
    },
    restore_game_settings_backup: () => null,
    delete_game_settings_backup: ({ id }) => {
      backups = backups.filter((backup) => backup.id !== id);
      return null;
    },
    import_game_settings_backup: ({ text }) => {
      let file: {
        format?: unknown;
        takenAt?: unknown;
        gameSettings?: unknown;
        inputSettings?: unknown;
      };
      try {
        file = JSON.parse(text) as typeof file;
      } catch {
        throw { code: "invalid", message: "not JSON" };
      }
      if (file.format !== "winer-game-settings")
        throw { code: "invalid", message: "not a winer settings backup" };
      const id = Math.max(Date.now(), ...backups.map((backup) => backup.id + 1));
      return keep({
        id,
        takenAt: typeof file.takenAt === "number" ? file.takenAt : id,
        size: text.length,
        channels: [
          ...(file.gameSettings ? (["general"] as const) : []),
          ...(file.inputSettings ? (["hotkeys"] as const) : []),
        ],
      });
    },
    reveal_game_settings_backup: () => null,
    get_hotkey_status: () => hotkey,
    suspend_hotkey: ({ suspended }) => setHotkey(suspended),
    ...demoLoadoutHandlers(() => settings, loadout),
    // Callout: as the core does, the best tier to watch and the worst to go after on the red side,
    // the user in every tier of the team on the blue side, by champion, typed as one press would.
    preview_game_callout: ({ rule }) => {
      const names = tierNames(rule);
      const enemies = [
        "【敌方·红色方】winer 战绩鉴定",
        `小心【阿狸】|档位${names[0]}|近50场胜率60%|KDA4.1`,
        `对面【阿狸】|档位${names[names.length - 1]}|近50场胜率60%|可以多抓`,
      ];
      // No emoji in the game's chat.
      const allies = [
        "【我方·蓝色方】winer 战绩鉴定",
        ...names.map((name) =>
          rule.style === "compact"
            ? `【阿狸】|档位${name}|胜率60%|KDA4.1|战力7.4`
            : `【阿狸】|档位${name}|近50场胜率60%|KDA4.1|战力7.4`,
        ),
      ];
      return typedLines(enemies, allies, rule.gameTeams);
    },
    // The Phrases page: a quick phrase for a teammate of the demo's champ select, refused as the
    // core refuses it (`Service::send_phrase`).
    send_phrase: ({ index, gameId, cellId }) => {
      const view = champSelect();
      if (gameId !== view.gameId) throw { code: "invalid", message: "that champ select is over" };
      const number = view.myTeam.findIndex((seat) => seat.cellId === cellId);
      const seat = view.myTeam[number];
      if (!seat) throw { code: "invalid", message: "no teammate sits in that cell" };
      if (seat.isSelf) throw { code: "invalid", message: "that seat is the user's own" };
      const language = settings.general.language;
      const template = phrasesOf(settings.comeback, language)[index];
      if (template === undefined) throw { code: "invalid", message: "no such quick phrase" };
      const champion = GAME_DATA.champions.find((entry) => entry.id === seat.championId);
      return fillPhrase(
        template,
        seatLabel(number + 1, language),
        champion?.shortName ?? "",
        seat.name?.gameName ?? "",
      );
    },
    comeback_library: () => library,
    // About the pinned file's counts after the clean-up; the switch goes off, to be opted into
    // again.
    download_comeback_library: () => {
      switchLibraryOff();
      libraryLines = { mild: [...DEMO_LIBRARY.mild], strong: [...DEMO_LIBRARY.strong] };
      library = {
        downloaded: true,
        mild: libraryLines.mild.length,
        strong: libraryLines.strong.length,
        fetchedAt: Date.now(),
        edited: false,
      };
      return library;
    },
    remove_comeback_library: () => {
      switchLibraryOff();
      library = NO_LIBRARY;
      libraryLines = { mild: [], strong: [] };
      return library;
    },
    comeback_library_lines: () => {
      if (!library.downloaded) {
        throw { code: "invalid", message: "no library is downloaded" };
      }
      return libraryLines;
    },
    edit_comeback_library: ({ lines }) => {
      if (!library.downloaded) {
        throw { code: "invalid", message: "no library is downloaded" };
      }
      const kept = { mild: editedLines(lines.mild), strong: editedLines(lines.strong) };
      const changed =
        kept.mild.join("\n") !== libraryLines.mild.join("\n") ||
        kept.strong.join("\n") !== libraryLines.strong.join("\n");
      libraryLines = kept;
      library = {
        ...library,
        mild: kept.mild.length,
        strong: kept.strong.length,
        edited: library.edited || changed,
      };
      return { status: library, lines: libraryLines };
    },
    // History.
    get_player_standing: ({ puuid, platformId }) => {
      if (offline && keptOf(puuid) === null)
        throw { code: "notConnected", message: "the League client is not connected" };
      const player =
        samplePlayer(puuid, platformId) ??
        summary(puuid, "对手", seedOf(puuid), rank("GOLD", "III", 40));
      const name = player.name?.gameName ?? "对手";
      return standingOf(player, scopeOf(puuid, name, seedOf(puuid)), settings);
    },
  };

  return {
    call: async <K extends CommandName>(command: K, ...args: ArgsOf<K>) => {
      await new Promise((resolve) => setTimeout(resolve, 120));
      const handler = handlers[command] as (args: Commands[K]["args"]) => Commands[K]["result"];
      return handler(args[0] as Commands[K]["args"]);
    },
    onEvent: (handler) => {
      listeners.add(handler);
      return () => listeners.delete(handler);
    },
    onResync: () => () => undefined,
    onUpdate: (handler) => {
      updateListeners.add(handler);
      return () => updateListeners.delete(handler);
    },
    onHotkey: (handler) => {
      hotkeyListeners.add(handler);
      return () => hotkeyListeners.delete(handler);
    },
    // The demo's loader is set up already: nothing to announce.
    onPlugin: () => () => undefined,
    // The preview has one window: no report to ask anything of it.
    onShared: () => () => undefined,
    onOpenShare: () => () => undefined,
  };
}
