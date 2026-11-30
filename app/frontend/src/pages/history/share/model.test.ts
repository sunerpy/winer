import type { MatchDetail, PlayerLine } from "@winer/shared";
import { describe, expect, it } from "vitest";

import {
  GAME_ID,
  ME,
  MY_NAME,
  MY_TAG,
  STANDING,
  STARTED,
  SUMMARY,
  catalog,
  clientPicks,
  listed,
  mine,
  picks,
  player,
  sampleDetail,
  summaryOf,
  zh,
} from "./fixtures";
import {
  type GameContext,
  type PickedContext,
  type RecordContext,
  boardAvailable,
  boardCard,
  matchCard,
  pickedCard,
  pickedGames,
  recordCard,
} from "./model";
import { awardsUnknown } from "../filters";
import { regionName } from "../regions";

function context(overrides: Partial<GameContext> = {}): GameContext {
  const detail = overrides.detail ?? sampleDetail();
  return {
    game: summaryOf(detail),
    detail,
    puuid: ME,
    catalog,
    titles: true,
    showMine: true,
    showOthers: false,
    region: "黑色玫瑰",
    t: zh,
    language: "zh-CN",
    ...overrides,
  };
}

function recent(overrides: Partial<RecordContext> = {}): RecordContext {
  return {
    games: [
      listed(6, 103, { win: true, score: 7.5, grade: 2, award: "mvp", feats: ["penta"] }, 0),
      listed(5, 103, { win: true, score: 9.2, grade: 0, award: "mvp" }, 1),
      listed(4, 777, { win: true, score: 9.2, grade: 0, award: "svp", kills: 19, deaths: 2 }, 2),
      listed(3, 103, { remake: true, win: false, score: null, grade: null, award: null }, 2),
      listed(2, 114, { win: false, score: 5.0, grade: 4, award: null, feats: [] }, 3),
      listed(1, 103, { win: false, score: 6.0, grade: 3, award: null, feats: ["quadra"] }, 4),
    ],
    scope: "排位 · 近 7 天 · 5 场（不含重开）",
    champion: null,
    summary: SUMMARY,
    standing: STANDING,
    crossRegion: false,
    region: "黑色玫瑰",
    showMine: true,
    awardsKnown: true,
    now: STARTED,
    catalog,
    t: zh,
    language: "zh-CN",
    ...overrides,
  };
}

function chosen(overrides: Partial<PickedContext> = {}): PickedContext {
  return {
    games: picks(),
    summary: SUMMARY,
    region: "黑色玫瑰",
    showMine: true,
    awardsKnown: true,
    now: STARTED,
    catalog,
    t: zh,
    language: "zh-CN",
    ...overrides,
  };
}

/** Every #tag, game id and puuid behind `detail`: what no card may carry. */
function secrets(detail: MatchDetail): string[] {
  const lines = detail.teams.flatMap((team) => team.players);
  return [
    String(detail.gameId),
    ...lines.map((line) => line.puuid),
    ...lines.flatMap((line) => (line.name ? [line.name.tagLine] : [])),
  ];
}

function othersNames(detail: MatchDetail): string[] {
  return detail.teams
    .flatMap((team) => team.players)
    .filter((line) => line.puuid !== ME)
    .flatMap((line) => (line.name ? [line.name.gameName] : []));
}

/** Every key anywhere in `value`. */
function keys(value: unknown): string[] {
  if (Array.isArray(value)) return value.flatMap(keys);
  if (value && typeof value === "object")
    return Object.entries(value).flatMap(([key, inner]) => [key, ...keys(inner)]);
  return [];
}

function edit(detail: MatchDetail, puuid: string, stats: Partial<PlayerLine>): MatchDetail {
  return {
    ...detail,
    teams: detail.teams.map((team) => ({
      ...team,
      players: team.players.map((line) => (line.puuid === puuid ? { ...line, ...stats } : line)),
    })),
  };
}

/** Eight duos of Arena; the sharing player's came third. */
function arena(): MatchDetail {
  const teams = Array.from({ length: 8 }, (_, squad) => {
    const placement = squad + 1;
    const players = [0, 1].map((seat) =>
      squad === 2 && seat === 0
        ? mine({ placement, win: true, damage: 40_000, award: null, feats: [] })
        : player(`puuid-c${squad}${seat}`, 114, `对手${squad}${seat}`, {
            placement,
            win: placement <= 4,
            damage: 10_000 + squad * 2_000 + seat * 500,
          }),
    );
    return {
      teamId: 100 + squad,
      win: placement <= 4,
      bans: [],
      kills: 0,
      gold: 0,
      towers: 0,
      dragons: 0,
      barons: 0,
      players,
    };
  });
  return { ...sampleDetail(), queueId: 1700, gameMode: "CHERRY", teams };
}

describe("share cards: privacy", () => {
  it("never carries a #tag, a game id, a puuid or a note, with every name switched on", () => {
    const detail = sampleDetail();
    const cards = [
      matchCard(context({ showOthers: true })),
      boardCard(context({ showOthers: true })),
      recordCard(recent()),
    ];
    for (const card of cards) {
      expect(card).not.toBeNull();
      const printed = JSON.stringify(card);
      for (const secret of secrets(detail)) expect(printed).not.toContain(secret);
      expect(printed).not.toContain(String(GAME_ID));
      expect(keys(card).filter((key) => /puuid|gameId|tag|note/i.test(key))).toEqual([]);
    }
  });

  it("prints the player's own name only while 显示我的名字 is on", () => {
    for (const card of [
      matchCard(context({ showMine: false })),
      boardCard(context({ showMine: false, showOthers: true })),
      recordCard(recent({ showMine: false })),
    ])
      expect(JSON.stringify(card)).not.toContain(MY_NAME);
    expect(matchCard(context())?.name).toBe(MY_NAME);
    expect(recordCard(recent()).name).toBe(MY_NAME);
    const own = boardCard(context())?.sides[0].rows.find((row) => row.own);
    expect(own).toMatchObject({ name: MY_NAME, named: true, championName: "阿狸" });
    expect(boardCard(context({ showMine: false }))?.sides[0].rows[2]).toMatchObject({
      name: "阿狸",
      named: false,
    });
  });

  it("prints other players' names on the full-game card alone, and only while asked", () => {
    const detail = sampleDetail();
    const personal = JSON.stringify(matchCard(context({ showOthers: true })));
    const hidden = JSON.stringify(boardCard(context({ showOthers: false })));
    for (const name of othersNames(detail)) {
      expect(personal).not.toContain(name);
      expect(hidden).not.toContain(name);
    }
    const shown = boardCard(context({ showOthers: true }));
    expect(shown?.sides[1].rows.map((row) => row.name)).toEqual([
      "对面上单",
      "对面打野",
      "对面中单",
      "对面射手",
      "对面辅助",
    ]);
  });
});

describe("share cards: the personal card", () => {
  it("prints the sample game as share-spec.json draws it", () => {
    const card = matchCard(context());
    expect(card).toMatchObject({
      art: 103,
      queue: "单双排",
      time: "2026-11-29 21:23",
      patch: "16.23",
      result: { text: "胜利", ink: "win" },
      championName: "阿狸",
      level: "18 级",
      length: "31分42秒",
      kills: "击杀 36:16",
      crest: { grade: { letter: "S+", tone: "best" }, score: "9.2" },
      award: "mvp",
      ribbon: { text: "峡谷通天代", roast: false },
      why: { text: "全场输出、击杀、经济第一", facts: true },
      evaluation: { grade: null, quip: "对面五个人举报代练的水平" },
      kda: { kills: 11, deaths: 2, assists: 9, value: "10", ink: "accent-text" },
      damage: "53k",
      damageShare: "37%",
      killParticipation: "56%",
    });
    expect(card?.medals.map((medal) => medal.text)).toEqual(["三杀", "杀人最多"]);
    expect(card?.grid.map((cell) => [cell.label, cell.value, cell.place, cell.best])).toEqual([
      ["伤害", "53k", "第1", true],
      ["承伤", "20k", "第6", false],
      ["经济", "20k", "第1", true],
      ["参团", "56%", "第5", false],
      ["补刀", "262", "第2", false],
      ["视野", "25", "第5", false],
    ]);
  });

  it("names 全场X第一 only for a sole top, and ranks a tie at the better place", () => {
    // 厄运小姐 matches the kills, 艾希 the damage: neither is the player's alone any more.
    let detail = edit(sampleDetail(), "puuid-a4", { kills: 11 });
    detail = edit(detail, "puuid-b4", { damage: 53_000 });
    const card = matchCard(context({ detail }));
    expect(card?.why).toEqual({ text: "全场经济第一 · 补刀第二 · 死亡最少", facts: true });
    expect(card?.grid[0]).toMatchObject({ label: "伤害", place: "第1", rank: 1, best: false });
    expect(card?.medals.map((medal) => medal.feat)).toEqual(["triple", "mostKills"]);
  });

  it("adds 死亡最少 only while fewer than three places leave room", () => {
    const detail = sampleDetail(mine({ kills: 4, deaths: 0, assists: 3, cs: 150 }));
    expect(matchCard(context({ detail }))?.why?.text).toBe("全场输出、经济第一 · 死亡最少");
  });

  it("falls back to the grade's band when nothing ranks in the top three", () => {
    const weak = mine({
      kills: 2,
      deaths: 8,
      assists: 5,
      damage: 9_000,
      gold: 9_000,
      damageTaken: 10_000,
      healing: 1_000,
      cs: 100,
      vision: 10,
      score: 3.1,
      grade: 6,
      award: null,
      feats: [],
      damageShare: 0.1,
    });
    const card = matchCard(context({ detail: sampleDetail(weak), titles: false }));
    expect(card?.why).toEqual({ text: "单局评级 E：评分 3.0–3.9", facts: false });
    expect(card?.ribbon).toEqual({ text: "泉水观察员", roast: false });
    expect(card?.evaluation?.quip).toBe("黑白屏时间比打游戏时间长");
  });

  it("gives a title its reason while titles are on, and the grade's name otherwise", () => {
    const dean = mine({
      win: false,
      kills: 4,
      deaths: 5,
      assists: 7,
      damageShare: 0.32,
      score: 7.6,
      grade: 2,
      award: "svp",
    });
    const detail = sampleDetail(dean);
    const titled = matchCard(context({ detail }));
    expect(titled?.result).toEqual({ text: "失败", ink: "loss" });
    expect(titled?.ribbon).toEqual({ text: "院长", roast: true });
    expect(titled?.why).toEqual({ text: "输了，但伤害占全队三成以上", facts: false });
    expect(titled?.title).toEqual({ name: "院长", why: "输了，但伤害占全队三成以上" });
    expect(titled?.evaluation).toEqual({
      grade: { text: "峡谷公务员", ink: "win" },
      quip: "不一定惊艳，但该干的活全干了",
      quoted: "「不一定惊艳，但该干的活全干了」",
    });
    const plain = matchCard(context({ detail, titles: false }));
    expect(plain?.ribbon).toEqual({ text: "峡谷公务员", roast: false });
    expect(plain?.title).toBeNull();
    expect(plain?.evaluation?.grade).toBeNull();
  });

  it("scores a game from the client's own copy by its scoreboard, not the list's row", () => {
    const detail = sampleDetail();
    // The client's list carries the player's own feats and nothing the scoreboard decides.
    const row = mine({ score: null, grade: null, award: null, feats: ["triple"] });
    const card = matchCard(context({ detail, game: summaryOf(detail, row) }));
    expect(card?.crest).toEqual({ grade: { letter: "S+", tone: "best" }, score: "9.2" });
    expect(card?.award).toBe("mvp");
  });

  it("leaves the ribbon, the reason and the quip out of a line without a score", () => {
    const detail = sampleDetail(mine({ score: null, grade: null }));
    const card = matchCard(context({ detail }));
    expect(card).toMatchObject({ crest: null, ribbon: null, why: null, evaluation: null });
    expect(card?.champion).toEqual({ kind: "champion", id: 103, initial: "阿" });
  });

  it("hides a damage share it does not know and a missing kill participation", () => {
    const detail = sampleDetail(mine({ damageShare: null, killParticipation: null }));
    const card = matchCard(context({ detail }));
    expect(card?.damageShare).toBeNull();
    expect(card?.killParticipation).toBeNull();
    expect(card?.grid[3]).toMatchObject({ label: "参团", value: "—", place: null, ratio: null });
  });

  it("reads ARAM's cells and leaves CS and vision out of its verdict", () => {
    const detail = { ...sampleDetail(mine({ damage: 9_000, gold: 9_000 }), "ARAM"), queueId: 450 };
    // Titles off: little gold and a big share of the damage would earn one.
    const card = matchCard(context({ detail, game: summaryOf(detail), titles: false }));
    expect(card?.queue).toBe("极地大乱斗");
    expect(card?.grid.map((cell) => cell.label)).toEqual([
      "伤害",
      "承伤",
      "经济",
      "参团",
      "治疗",
      "助攻",
    ]);
    // Kills alone stay first; CS would be second on the Rift.
    expect(card?.why?.text).toBe("全场击杀第一 · 死亡最少");
  });

  it("gives Arena's placement and places out of sixteen, and no full-game card", () => {
    const detail = arena();
    const card = matchCard(context({ detail, game: summaryOf(detail) }));
    expect(card?.result).toEqual({ text: "第 3 名", ink: "win" });
    expect(card?.kills).toBeNull();
    expect(card?.grid[0]).toMatchObject({ label: "伤害", place: "第1" });
    expect(card?.grid[4]?.label).toBe("治疗");
    expect(boardAvailable(detail)).toBe(false);
    expect(boardCard(context({ detail, game: summaryOf(detail) }))).toBeNull();
    expect(boardAvailable(sampleDetail())).toBe(true);
  });
});

describe("share cards: the full-game card", () => {
  it("puts the player's side first and marks the game's sole bests", () => {
    const card = boardCard(context());
    expect(card?.sides.map((side) => [side.label, side.result.text, side.kills])).toEqual([
      ["我方 · 蓝色方", "胜利", 36],
      ["对方 · 红色方", "失败", 16],
    ]);
    expect(card?.comparison.map((row) => [row.label, row.own, row.enemy, row.lead])).toEqual([
      ["经济", "88k", "79k", "own"],
      ["推塔", "9", "2", "own"],
      ["小龙", "3", "0", "own"],
      ["男爵", "2", "0", "own"],
    ]);
    expect(card?.sides[1].bans).toHaveLength(4);
    const own = card?.sides[0].rows[2];
    expect(own).toMatchObject({
      own: true,
      award: "mvp",
      grade: { letter: "S+", tone: "best" },
      score: { text: "9.2", best: true },
      damage: { text: "53k", ratio: 1, best: true },
      gold: { text: "20k", best: true },
    });
    const sett = card?.sides[1].rows[0];
    expect(sett).toMatchObject({ name: "瑟提", named: false, award: "svp" });
    expect(sett?.score).toEqual({ text: "4.7", ink: "fg-muted", best: false });
  });

  it("draws an MVP's score that is not the game's best in winer's gold", () => {
    // 瑟提, the SVP, outscores the player: the player's 9.2 is the MVP's, 瑟提's 9.5 the best.
    const base = sampleDetail();
    const detail = {
      ...base,
      teams: base.teams.map((team) => ({
        ...team,
        players: team.players.map((player) =>
          player.award === "svp" ? { ...player, score: 9.5 } : player,
        ),
      })),
    };
    const card = boardCard(context({ detail }));
    expect(card?.sides[0].rows.find((row) => row.own)?.score).toEqual({
      text: "9.2",
      ink: "brand-text",
      best: false,
    });
    expect(card?.sides[1].rows[0]?.score).toEqual({ text: "9.5", ink: "best", best: true });
  });

  it("heads the card with the player's block, read as the personal card reads the same line", () => {
    const card = boardCard(context());
    const personal = matchCard(context());
    expect(card?.player).toMatchObject({
      championName: "阿狸",
      level: "18 级",
      name: MY_NAME,
      award: "mvp",
    });
    for (const part of ["kda", "crest", "medals", "ribbon", "why", "evaluation"] as const)
      expect(card?.player?.[part], part).toEqual(personal?.[part]);
    // The personal card's six figures and places; the damage's share after its value alone.
    expect(
      card?.player?.grid.map((cell) => [cell.label, cell.value, cell.place, cell.best, cell.aside]),
    ).toEqual([
      ["伤害", "53k", "第1", true, "37%"],
      ["承伤", "20k", "第6", false, null],
      ["经济", "20k", "第1", true, null],
      ["参团", "56%", "第5", false, null],
      ["补刀", "262", "第2", false, null],
      ["视野", "25", "第5", false, null],
    ]);
    // The teams' kills lead the band, the rest as before; each part under its own eyebrow.
    expect(card?.kills).toEqual({
      label: "击杀",
      own: "36",
      enemy: "16",
      lead: "own",
      share: 0.6923,
    });
    expect(card?.words).toMatchObject({ figures: "本局表现", sides: "双方对比" });
  });

  it("names nobody in the block with 显示我的名字 off, and says nothing a missing score would", () => {
    const unnamed = boardCard(context({ showMine: false, showOthers: true }));
    expect(unnamed?.player?.name).toBeNull();
    expect(unnamed?.player?.championName).toBe("阿狸");
    const detail = sampleDetail(mine({ score: null, grade: null }));
    const card = boardCard(context({ detail, game: summaryOf(detail) }));
    expect(card?.player).toMatchObject({ crest: null, ribbon: null, why: null, evaluation: null });
    expect(card?.player?.champion).toEqual({ kind: "champion", id: 103, initial: "阿" });
    // The player's own row has no score either: the card prints — for it.
    expect(card?.sides[0].rows[2]).toMatchObject({ own: true, grade: null, score: null });
  });
});

describe("share cards: the recent card", () => {
  it("counts the scope: record, streak, best game, highlights and champions", () => {
    const card = recordCard(recent());
    expect(card).toMatchObject({
      art: 103,
      level: "101",
      region: "黑色玫瑰",
      scope: "排位 · 近 7 天 · 5 场（不含重开）",
      crest: {
        grade: { letter: "S", tone: "good" },
        score: "8.9",
        chip: "近期战力",
        scope: "近 49 场 · 所有模式",
      },
      ribbon: { text: "靠谱队友", roast: true },
      evaluation: {
        label: { text: "峡谷通天代", ink: "accent-text" },
        quip: "这不是队友，这是系统派来的补偿机制",
      },
      figures: { rate: "60%", record: "3胜 2负", games: "共 5 场", average: "7.4" },
      streak: { text: "3 连胜", ink: "win" },
      asOf: "截至 2026-11-29",
    });
    expect(card.figures.grade).toEqual({ letter: "A", tone: "good" });
    expect(card.strip.results).toEqual(["win", "win", "win", "remake", "loss", "loss"]);
    // 9.2 twice: the newer game is the best one.
    expect(card.strip.best).toBe(1);
    expect(card.best).toMatchObject({ name: "阿狸", score: "9.2", award: "mvp", date: "11-28" });
    expect(card.counts.map((count) => [count.label, count.n])).toEqual([
      ["MVP", 2],
      ["SVP", 1],
      ["五杀", 1],
      ["四杀", 1],
    ]);
    expect(card.counts[0], "the MVP's chip in winer's gold").toMatchObject({ tone: "brand" });
    expect(card.champions.map((tile) => [tile.name, tile.games, tile.rate])).toEqual([
      ["阿狸", "3 场", "67%"],
      ["永恩", "1 场", "100%"],
      ["菲奥娜", "1 场", "0%"],
    ]);
    expect(recordCard(recent({ champion: 114 })).art).toBe(114);
  });

  it("grades the card's own average when the player has no standing", () => {
    const card = recordCard(recent({ standing: null }));
    expect(card.crest).toEqual({
      grade: { letter: "A", tone: "good" },
      score: "7.4",
      chip: "平均评分",
      scope: "本卡 5 场",
    });
    expect(card.ribbon).toBeNull();
    expect(card.evaluation).toBeNull();
  });

  it("grades the average it prints: 6.96 shows as 7.0, A's floor, so the letter is A", () => {
    const games = [7.0, 6.9, 7.0, 6.9, 7.0].map((score, index) =>
      listed(index + 1, 103, { score, grade: score >= 7 ? 2 : 3 }, index),
    );
    const card = recordCard(recent({ games, standing: null }));
    expect(card.figures).toMatchObject({ average: "7.0", grade: { letter: "A", tone: "good" } });
    expect(card.crest).toMatchObject({ score: "7.0", grade: { letter: "A", tone: "good" } });
  });

  it("counts a mode's copy of a champion (60000 + its id) as the champion", () => {
    const games = [
      listed(5, 103, { win: true }, 0),
      listed(4, 60_103, { win: true }, 1),
      listed(3, 114, { win: false }, 1),
      listed(2, 60_103, { win: false }, 2),
      listed(1, 103, { win: true }, 3),
    ];
    const card = recordCard(recent({ games }));
    expect(card.champions.map((tile) => [tile.champion, tile.name, tile.games, tile.rate])).toEqual(
      [
        [{ kind: "champion", id: 103, initial: "阿" }, "阿狸", "4 场", "75%"],
        [{ kind: "champion", id: 114, initial: "菲" }, "菲奥娜", "1 场", "0%"],
      ],
    );
  });

  it("names both ranks, or says a cross-region record has none", () => {
    expect(recordCard(recent()).ranks).toEqual([
      {
        label: "单双排",
        rank: {
          tier: "DIAMOND",
          text: "钻石 II",
          lp: "56 LP",
          record: "176 胜 110 负",
          rate: "62%",
          ink: "win",
        },
        unranked: "未定级",
      },
      { label: "灵活组排", rank: null, unranked: "未定级" },
    ]);
    const across = recordCard(recent({ crossRegion: true }));
    expect(across.ranks).toBeNull();
    expect(across.crossRegion).toBe("跨区暂不提供排位信息");
  });

  it("names a region by the words the app uses for it", () => {
    expect(regionName(zh, "HN10")).toBe("黑色玫瑰");
    expect(regionName(zh, "hn1")).toBe("艾欧尼亚");
    expect(regionName(zh, "XX9")).toBe("XX9");
    expect(regionName(zh, "")).toBe("");
  });

  it("counts no MVP or SVP, and names no award, where the games cannot say", () => {
    const card = recordCard(recent({ awardsKnown: false }));
    expect(card.counts.map((count) => [count.label, count.n])).toEqual([
      ["五杀", 1],
      ["四杀", 1],
    ]);
    expect(card.best).toMatchObject({ score: "9.2", award: null });
  });
});

describe("share cards: the picked card", () => {
  it("never carries a #tag, a game id, a puuid or a note, and the name only while asked", () => {
    const games = picks();
    for (const card of [pickedCard(chosen()), pickedCard(chosen({ showMine: false }))]) {
      const printed = JSON.stringify(card);
      for (const secret of [MY_TAG, ME, ...games.map((game) => String(game.gameId))])
        expect(printed).not.toContain(secret);
      expect(keys(card).filter((key) => /puuid|gameId|tag|note/i.test(key))).toEqual([]);
    }
    expect(pickedCard(chosen()).name).toBe(MY_NAME);
    expect(JSON.stringify(pickedCard(chosen({ showMine: false })))).not.toContain(MY_NAME);
  });

  it("sums the picked games and gives each its row, newest first", () => {
    const card = pickedCard(chosen());
    expect(card).toMatchObject({
      kind: "picked",
      art: 103,
      profile: { kind: "profile", id: 4568 },
      level: "101",
      name: MY_NAME,
      region: "黑色玫瑰",
      figures: {
        wins: 2,
        losses: 1,
        record: "2胜 1负",
        games: "共 3 场",
        rate: "67%",
        rateInk: "win",
        kda: "4.8",
        average: "7.7",
        grade: { letter: "A", tone: "good" },
      },
      awards: { mvp: 1, svp: 1 },
      asOf: "截至 2026-11-29",
    });
    expect(
      card.rows.map((row) => [
        row.date,
        row.result.text,
        row.result.ink,
        row.queue,
        `${row.kills}/${row.deaths}/${row.assists}`,
        row.kda.value,
        row.grade?.letter ?? null,
        row.score,
        row.award,
        row.medals.map((medal) => medal.text),
      ]),
    ).toEqual([
      [
        "11-29",
        "胜",
        "win",
        "单双排",
        "11/2/9",
        "10",
        "S+",
        // 9.2 twice: the newer game is the best one, as on the recent card.
        { text: "9.2", ink: "best", best: true },
        "mvp",
        ["三杀", "杀人最多"],
      ],
      [
        "11-28",
        "负",
        "loss",
        "极地大乱斗",
        "3/7/5",
        "1.1",
        "D",
        { text: "4.6", ink: "fg-muted", best: false },
        "svp",
        [],
      ],
      [
        "11-27",
        "胜",
        "win",
        "单双排",
        "19/2/6",
        "13",
        "S+",
        { text: "9.2", ink: "fg", best: false },
        null,
        ["五杀"],
      ],
    ]);
    expect(card.rows[0]?.champion).toEqual({ kind: "champion", id: 103, initial: "阿" });
    expect(card.rows.map((row) => row.championName)).toEqual(["阿狸", "菲奥娜", "永恩"]);
  });

  it("keeps ten games at most, newest first, and no remake", () => {
    const games = Array.from({ length: 12 }, (_, index) =>
      listed(index + 1, 103, { remake: index === 4, score: 6 + index / 10, grade: 3 }, index),
    ).reverse();
    const kept = pickedGames(games);
    expect(kept.map((game) => game.gameId)).toEqual([1, 2, 3, 4, 6, 7, 8, 9, 10, 11]);
    expect(pickedCard(chosen({ games })).rows.map((row) => row.date)).toEqual(
      kept.map((game) => {
        const date = new Date(game.startedAt);
        return `${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
      }),
    );
  });

  it("shows awards from the server's games, MVPs and SVPs counted even when none", () => {
    const games = picks();
    const card = pickedCard(chosen({ games, awardsKnown: !awardsUnknown(games, "server") }));
    expect(card.awards).toEqual({ mvp: 1, svp: 1 });
    expect(card.rows.map((row) => row.award)).toEqual(["mvp", "svp", null]);
    const none = games.map((game) => ({ ...game, line: { ...game.line, award: null } }));
    expect(
      pickedCard(chosen({ games: none, awardsKnown: !awardsUnknown(none, "server") })).awards,
    ).toEqual({ mvp: 0, svp: 0 });
  });

  it("counts no award and prints — for a score the client's own copy does not have", () => {
    const games = clientPicks();
    const card = pickedCard(chosen({ games, awardsKnown: !awardsUnknown(games, "client") }));
    expect(card.awards).toBeNull();
    expect(card.figures).toMatchObject({ average: "—", grade: null, rate: "67%", kda: "4.8" });
    expect(card.rows.map((row) => [row.score, row.grade, row.award])).toEqual([
      [null, null, null],
      [null, null, null],
      [null, null, null],
    ]);
    // The player's own feats stay: a client's copy names them.
    expect(card.rows.map((row) => row.medals.map((medal) => medal.feat))).toEqual([
      ["triple"],
      [],
      ["penta"],
    ]);
  });

  it("shows the awards the client's scoreboard did give, the other games' scores as —", () => {
    const games = clientPicks([0]);
    const card = pickedCard(chosen({ games, awardsKnown: !awardsUnknown(games, "client") }));
    expect(card.awards).toEqual({ mvp: 1, svp: 0 });
    expect(card.rows.map((row) => [row.score?.text ?? null, row.award])).toEqual([
      ["9.2", "mvp"],
      [null, null],
      [null, null],
    ]);
    // One scored game is no "best" of several; an MVP's score is in winer's gold.
    expect(card.rows[0]?.score).toEqual({ text: "9.2", ink: "brand-text", best: false });
    expect(card.figures).toMatchObject({ average: "9.2", grade: { letter: "S+", tone: "best" } });
  });

  it("drops the awards it is told are not known, even where a game carries one", () => {
    const card = pickedCard(chosen({ awardsKnown: false }));
    expect(card.awards).toBeNull();
    expect(card.rows.map((row) => row.award)).toEqual([null, null, null]);
    expect(recordCard(recent({ games: picks(), awardsKnown: false })).counts).toEqual([
      { label: "五杀", tone: "penta", n: 1 },
    ]);
  });
});
