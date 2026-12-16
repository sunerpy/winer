// Test data for the share cards' model and text tests (jsdom has no Canvas, so the tests lock what
// the cards print): one scored ranked game on the Rift, the sample game of share-spec.json, with a
// #tag, a game id and a puuid on every line that must never reach a card.
import type {
  GameData,
  MatchDetail,
  MatchSummary,
  PlayerLine,
  PlayerStanding,
  PlayerSummary,
  TeamDetail,
} from "@winer/shared";

import { type Translate, translate } from "../../../lib/i18n";
import { catalogOf } from "../../../lib/store";

export const zh: Translate = (key, params) => translate("zh-CN", key, params);
export const en: Translate = (key, params) => translate("en", key, params);

export const ME = "puuid-me-7f3a";
export const MY_NAME = "暗夜里的光";
export const MY_TAG = "10003";
export const GAME_ID = 7_351_234_567;
/** 2026-11-29 21:23, local time. */
export const STARTED = new Date(2026, 10, 29, 21, 23).getTime();

const CHAMPIONS: [number, string][] = [
  [103, "阿狸"],
  [114, "菲奥娜"],
  [5, "赵信"],
  [21, "厄运小姐"],
  [412, "锤石"],
  [875, "瑟提"],
  [104, "格雷福斯"],
  [4, "崔斯特"],
  [22, "艾希"],
  [350, "悠米"],
  [777, "永恩"],
];

const GAME_DATA: GameData = {
  champions: [
    ...CHAMPIONS.map(([id, shortName]) => ({
      id,
      name: shortName,
      shortName,
      alias: `Champion${id}`,
      icon: "",
    })),
    // A mode's copy of 阿狸 (docs/platform-notes.md): 60000 + her id, under her own name.
    { id: 60_103, name: "阿狸", shortName: "阿狸", alias: "Jade_Ahri", icon: "" },
  ],
  items: [
    { id: 3089, name: "灭世者的死亡之帽", icon: "/lol-game-data/assets/items/3089.png" },
    { id: 3340, name: "监视图腾", icon: "/lol-game-data/assets/items/3340.png" },
  ],
  spells: [
    { id: 4, name: "闪现", icon: "/lol-game-data/assets/spells/4.png" },
    { id: 14, name: "引燃", icon: "/lol-game-data/assets/spells/14.png" },
  ],
  perks: [
    { id: 8112, name: "电刑", icon: "/lol-game-data/assets/perks/8112.png" },
    { id: 8200, name: "巫术", icon: "/lol-game-data/assets/perks/8200.png" },
  ],
  augments: [
    { id: 1004, name: "法术涌动", icon: "/lol-game-data/assets/augments/1004.png", rarity: "gold" },
  ],
  queues: [
    { id: 420, name: "排位赛 单/双排", gameMode: "CLASSIC", ranked: true },
    { id: 450, name: "极地大乱斗", gameMode: "ARAM", ranked: false },
    { id: 1700, name: "斗魂竞技场", gameMode: "CHERRY", ranked: false },
  ],
  modeSpells: [],
};

export const catalog = catalogOf(GAME_DATA);

/** A line with its own #tag; the numbers default to a quiet game. */
export function player(
  puuid: string,
  championId: number,
  gameName: string,
  stats: Partial<PlayerLine> = {},
): PlayerLine {
  return {
    puuid,
    name: { gameName, tagLine: `${puuid.length}${championId}77` },
    iconId: 29,
    championId,
    championLevel: 15,
    position: null,
    role: null,
    spells: [4, 14],
    items: [3089, 0, 0, 0, 0, 0, 3340],
    augments: [],
    keystone: 8112,
    subStyle: 8200,
    kills: 2,
    deaths: 4,
    assists: 5,
    cs: 150,
    gold: 11_000,
    damage: 12_000,
    damageTaken: 15_000,
    healing: 2_000,
    healingOnTeammates: null,
    healsOnTeammates: null,
    shieldsOnTeammates: null,
    vision: 20,
    largestMultiKill: 1,
    win: false,
    remake: false,
    placement: null,
    damageShare: 0.15,
    killParticipation: 0.4,
    score: 5.0,
    grade: 4,
    award: null,
    feats: [],
    ...stats,
  };
}

/** The sharing player: 阿狸 11/2/9, 53k of damage (37%), the game's most kills, damage and gold. */
export function mine(stats: Partial<PlayerLine> = {}): PlayerLine {
  return {
    ...player(ME, 103, MY_NAME, {
      championLevel: 18,
      kills: 11,
      deaths: 2,
      assists: 9,
      cs: 262,
      gold: 20_000,
      damage: 53_000,
      damageTaken: 20_000,
      healing: 1_500,
      vision: 25,
      largestMultiKill: 3,
      win: true,
      damageShare: 0.37,
      killParticipation: 0.56,
      score: 9.2,
      grade: 0,
      award: "mvp",
      feats: ["triple", "mostKills", "mostDamage", "mostGold"],
      position: "middle",
      ...stats,
    }),
    name: { gameName: MY_NAME, tagLine: MY_TAG },
  };
}

function team(teamId: number, win: boolean, players: PlayerLine[], extra: Partial<TeamDetail>) {
  return {
    teamId,
    win,
    bans: teamId === 100 ? [157, 238, 11, 64, 266] : [121, 99, 875, 0, 84],
    kills: players.reduce((sum, line) => sum + line.kills, 0),
    gold: players.reduce((sum, line) => sum + line.gold, 0),
    towers: 0,
    dragons: 0,
    barons: 0,
    players: players.map((line) => ({ ...line, win })),
    ...extra,
  };
}

/** The game of 36 kills to 16: our side won with 88k gold to 79k, nine towers to two. */
export function sampleDetail(me: PlayerLine = mine(), mode = "CLASSIC"): MatchDetail {
  const ours = [
    player("puuid-a2", 114, "峡谷清道夫", {
      kills: 6,
      deaths: 4,
      assists: 5,
      damage: 29_000,
      gold: 18_000,
      damageTaken: 25_000,
      cs: 210,
      vision: 18,
      killParticipation: 0.31,
      score: 5.8,
      grade: 4,
    }),
    player("puuid-a3", 5, "野区观光客", {
      kills: 8,
      deaths: 3,
      assists: 12,
      damage: 22_000,
      gold: 18_100,
      damageTaken: 30_000,
      cs: 180,
      vision: 30,
      killParticipation: 0.58,
      score: 7.3,
      grade: 2,
    }),
    me,
    player("puuid-a4", 21, "补刀不漏一个", {
      kills: 10,
      deaths: 4,
      assists: 6,
      damage: 29_100,
      gold: 18_200,
      damageTaken: 15_000,
      cs: 270,
      vision: 20,
      killParticipation: 0.44,
      score: 6.1,
      grade: 3,
    }),
    player("puuid-a5", 412, "眼位守护者", {
      kills: 1,
      deaths: 3,
      assists: 21,
      damage: 11_000,
      gold: 14_000,
      damageTaken: 22_000,
      cs: 40,
      vision: 80,
      killParticipation: 0.61,
      score: 7.0,
      grade: 2,
    }),
  ];
  const theirs = [
    player("puuid-b1", 875, "对面上单", {
      kills: 5,
      deaths: 4,
      assists: 4,
      damage: 26_000,
      gold: 16_000,
      damageTaken: 33_000,
      cs: 200,
      vision: 40,
      killParticipation: 0.5,
      score: 4.7,
      grade: 5,
      award: "svp",
    }),
    player("puuid-b2", 104, "对面打野", {
      kills: 3,
      deaths: 7,
      assists: 5,
      damage: 13_000,
      gold: 16_100,
      damageTaken: 21_000,
      cs: 190,
      vision: 28,
      killParticipation: 0.5,
      score: 3.7,
      grade: 6,
    }),
    player("puuid-b3", 4, "对面中单", {
      kills: 3,
      deaths: 3,
      assists: 5,
      damage: 20_000,
      gold: 15_000,
      damageTaken: 12_000,
      cs: 220,
      vision: 15,
      killParticipation: 0.5,
      score: 4.2,
      grade: 5,
    }),
    player("puuid-b4", 22, "对面射手", {
      kills: 3,
      deaths: 5,
      assists: 7,
      damage: 28_000,
      gold: 19_000,
      damageTaken: 13_000,
      cs: 230,
      vision: 22,
      killParticipation: 0.62,
      score: 4.6,
      grade: 5,
    }),
    player("puuid-b5", 350, "对面辅助", {
      kills: 2,
      deaths: 7,
      assists: 14,
      damage: 8_500,
      gold: 13_000,
      damageTaken: 9_000,
      cs: 20,
      vision: 24,
      killParticipation: 0.9,
      score: 4.7,
      grade: 5,
    }),
  ];
  return {
    gameId: GAME_ID,
    queueId: 420,
    gameMode: mode,
    gameVersion: "16.23.712.4021",
    startedAt: STARTED,
    duration: 1902,
    teams: [
      team(100, me.win, ours, { towers: 9, dragons: 3, barons: 2 }),
      team(200, !me.win, theirs, { towers: 2 }),
    ],
  };
}

/** The history's row for `detail`: the player's own line as the list shows it. */
export function summaryOf(detail: MatchDetail, line?: PlayerLine): MatchSummary {
  const own = detail.teams.flatMap((side) => side.players).find((entry) => entry.puuid === ME);
  return {
    gameId: detail.gameId,
    queueId: detail.queueId,
    gameMode: detail.gameMode,
    startedAt: detail.startedAt,
    duration: detail.duration,
    line: line ?? own ?? mine(),
    kind: "matched",
  };
}

/** A row of the history list, `day` days before the sample game. */
export function listed(
  gameId: number,
  championId: number,
  stats: Partial<PlayerLine>,
  day = 0,
): MatchSummary {
  return {
    gameId,
    queueId: 420,
    gameMode: "CLASSIC",
    startedAt: STARTED - day * 86_400_000,
    duration: 1800,
    line: { ...mine({ championId, ...stats }), name: { gameName: MY_NAME, tagLine: MY_TAG } },
    kind: "matched",
  };
}

/** Three games picked in the list, newest first, each under a game id no card may print: an MVP
 *  阿狸 on 单双排, an SVP 菲奥娜 on ARAM, and a 永恩 penta without an award. */
export function picks(): MatchSummary[] {
  return [
    {
      ...listed(1, 103, { win: true, award: "mvp", feats: ["triple", "mostKills", "mostDamage"] }),
      gameId: GAME_ID + 1,
    },
    {
      ...listed(
        2,
        114,
        {
          win: false,
          kills: 3,
          deaths: 7,
          assists: 5,
          score: 4.6,
          grade: 5,
          award: "svp",
          feats: [],
        },
        1,
      ),
      gameId: GAME_ID + 2,
      queueId: 450,
      gameMode: "ARAM",
    },
    {
      ...listed(
        3,
        777,
        {
          win: true,
          kills: 19,
          deaths: 2,
          assists: 6,
          score: 9.2,
          grade: 0,
          award: null,
          feats: ["penta"],
        },
        2,
      ),
      gameId: GAME_ID + 3,
    },
  ];
}

/** The feats a client's own copy of a game still names: the player's own (`analysis::own_feats`). */
const OWN_FEATS = new Set(["penta", "quadra", "triple", "legendary", "firstBlood"]);

/** `picks()` as the client's own copy lists them: no score and no award, only the player's own
 *  feats. With `scored`, the games the client's scoreboard did rate keep their score and award. */
export function clientPicks(scored: readonly number[] = []): MatchSummary[] {
  return picks().map((game, index) =>
    scored.includes(index)
      ? game
      : {
          ...game,
          line: {
            ...game.line,
            score: null,
            grade: null,
            award: null,
            feats: game.line.feats.filter((feat) => OWN_FEATS.has(feat)),
          },
        },
  );
}

export const SUMMARY: PlayerSummary = {
  asOf: null,
  puuid: ME,
  name: { gameName: MY_NAME, tagLine: MY_TAG },
  level: 101,
  iconId: 4568,
  private: false,
  ranked: {
    solo: { tier: "DIAMOND", division: "II", lp: 56, wins: 176, losses: 110 },
    flex: null,
  },
  recent: {
    games: 49,
    wins: 30,
    kills: 7,
    deaths: 4,
    assists: 8,
    streak: 3,
    matches: [],
    champions: [],
    score: 8.9,
    source: "full",
    family: null,
    away: 0,
  },
};

export const STANDING: PlayerStanding = {
  scope: { listed: 60, custom: 1, bots: 0, remakes: 1 },
  rating: {
    score: 8.9,
    tier: 0,
    tiers: 5,
    label: "峡谷通天代",
    grade: null,
    title: "靠谱队友",
    quip: "这不是队友，这是系统派来的补偿机制",
  },
  band: 1,
};
