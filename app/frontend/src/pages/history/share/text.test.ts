import type { MatchDetail } from "@winer/shared";
import { describe, expect, it } from "vitest";

import {
  ME,
  MY_NAME,
  MY_TAG,
  STANDING,
  STARTED,
  SUMMARY,
  catalog,
  clientPicks,
  en,
  listed,
  mine,
  picks,
  sampleDetail,
  summaryOf,
  zh,
} from "./fixtures";
import {
  type GameContext,
  type PickedContext,
  type RecordContext,
  boardCard,
  matchCard,
  pickedCard,
  recordCard,
} from "./model";
import { shareText } from "./text";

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
      listed(4, 777, { win: true, score: 9.2, grade: 0, award: "svp", kills: 19 }, 2),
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

function lines(detail: MatchDetail) {
  return detail.teams.flatMap((team) => team.players);
}

describe("share text", () => {
  it("writes a game as share-spec.json's example", () => {
    const card = matchCard(context());
    expect(card && shareText(card, zh)).toBe(
      [
        "【胜利】单双排 · 阿狸 11/2/9 · KDA 10 · 评分 9.2（S+ 峡谷通天代）· MVP",
        "评价：对面五个人举报代练的水平",
        "全场输出、击杀、经济第一 · 三杀 · 杀人最多 · 伤害 53k（37%）· 参团 56% · 31分42秒 · 2026-11-29 21:23",
        "—— 暗夜里的光 · winer 战绩",
      ].join("\n"),
    );
  });

  it("puts a title and its reason on their own line, and no verdict", () => {
    const dean = mine({
      win: false,
      kills: 4,
      deaths: 5,
      assists: 7,
      damageShare: 0.32,
      score: 7.6,
      grade: 2,
      award: "svp",
      feats: [],
    });
    const card = matchCard(context({ detail: sampleDetail(dean), showMine: false }));
    expect(card && shareText(card, zh)).toBe(
      [
        "【失败】单双排 · 阿狸 4/5/7 · KDA 2.2 · 评分 7.6（A 峡谷公务员）· SVP",
        "称号：院长——输了，但伤害占全队三成以上",
        "评价：不一定惊艳，但该干的活全干了",
        "伤害 53k（32%）· 参团 56% · 31分42秒 · 2026-11-29 21:23",
        "—— winer 战绩",
      ].join("\n"),
    );
  });

  it("writes the full game with the player's side first", () => {
    const card = boardCard(context());
    expect(card && shareText(card, zh)).toBe(
      [
        "【胜利】单双排 · 击杀 36:16 · 经济 88k:79k · 推塔 9:2 · 31分42秒 · 2026-11-29 21:23",
        "我方：菲奥娜 6/4/5 5.8、赵信 8/3/12 7.3、暗夜里的光（阿狸） 11/2/9 9.2 MVP、厄运小姐 10/4/6 6.1、锤石 1/3/21 7.0",
        "对方：瑟提 5/4/4 4.7 SVP、格雷福斯 3/7/5 3.7、崔斯特 3/3/5 4.2、艾希 3/5/7 4.6、悠米 2/7/14 4.7",
        "—— 暗夜里的光 · winer 战绩",
      ].join("\n"),
    );
  });

  it("writes the recent record for its scope, with the standing under its own", () => {
    expect(shareText(recordCard(recent()), zh)).toBe(
      [
        "【winer 战绩】排位 · 近 7 天 · 5 场（不含重开）",
        "3 胜 2 负 · 胜率 60% · KDA 11 · 平均评分 7.4 · 3 连胜 · MVP 2 · SVP 1 · 五杀 1 · 四杀 1",
        "近期战力 S 8.9 峡谷通天代（近 49 场 · 所有模式）· 称号：靠谱队友 · 评价：这不是队友，这是系统派来的补偿机制",
        "最佳一局：阿狸 11/2/9 · 评分 9.2（S+）· MVP · 11-28",
        "常用：阿狸 3 场 67%、永恩 1 场 100%、菲奥娜 1 场 0%",
        "—— 暗夜里的光 · winer 战绩",
      ].join("\n"),
    );
  });

  it("speaks English with the English words", () => {
    const card = matchCard(context({ t: en, language: "en" }));
    const text = card ? shareText(card, en) : "";
    expect(text.split("\n")[0]).toBe(
      "[Victory] Solo/Duo · 阿狸 11/2/9 · KDA 10 · Score 9.2 (S+ Rift Demigod) · MVP",
    );
    expect(text).toContain("1st in damage, kills, gold · ");
    expect(text).toContain("Damage 53k (37%) · KP 56% · 31m 42s · 2026-11-29 21:23");
    expect(text.split("\n").at(-1)).toBe("— 暗夜里的光 · winer history");
  });

  it("never writes a #tag, a game id, a puuid or a name the switches leave out", () => {
    const detail = sampleDetail();
    const texts = [
      matchCard(context({ showMine: false, showOthers: true })),
      boardCard(context({ showMine: false })),
      recordCard(recent({ showMine: false })),
    ].map((card) => (card ? shareText(card, zh) : ""));
    const secrets = [
      String(detail.gameId),
      ...lines(detail).map((line) => line.puuid),
      ...lines(detail).flatMap((line) => (line.name ? [line.name.tagLine] : [])),
      ...lines(detail).flatMap((line) => (line.name ? [line.name.gameName] : [])),
    ];
    expect(secrets).toContain(MY_NAME);
    for (const text of texts) {
      expect(text).not.toBe("");
      for (const secret of secrets) expect(text).not.toContain(secret);
    }
    const named = boardCard(context({ showMine: false, showOthers: true }));
    expect(named && shareText(named, zh)).toContain("对面上单（瑟提） 5/4/4 4.7 SVP");
  });

  it("writes the picked games as their sum and then one line a game", () => {
    expect(shareText(pickedCard(chosen()), zh)).toBe(
      [
        "【精选战绩】3 场 · 2 胜 1 负 · 胜率 67% · KDA 4.8 · 平均评分 7.7 · MVP 1 · SVP 1",
        "11-29 胜 单双排 · 阿狸 11/2/9 · 评分 9.2（S+）· MVP · 三杀 · 杀人最多",
        "11-28 负 极地大乱斗 · 菲奥娜 3/7/5 · 评分 4.6（D）· SVP",
        "11-27 胜 单双排 · 永恩 19/2/6 · 评分 9.2（S+）· 五杀",
        "—— 暗夜里的光 · winer 战绩",
      ].join("\n"),
    );
    expect(shareText(pickedCard(chosen({ t: en, language: "en" })), en).split("\n")).toEqual([
      "[Picked games] 3 games · 2W 1L · Win rate 67% · KDA 4.8 · Avg score 7.7 · MVP 1 · SVP 1",
      "11-29 W Solo/Duo · 阿狸 11/2/9 · Score 9.2 (S+) · MVP · Triple kill · Most kills",
      "11-28 L ARAM · 菲奥娜 3/7/5 · Score 4.6 (D) · SVP",
      "11-27 W Solo/Duo · 永恩 19/2/6 · Score 9.2 (S+) · Penta kill",
      "— 暗夜里的光 · winer history",
    ]);
  });

  it("writes no MVP, SVP or score the client's own copy of the games does not have", () => {
    expect(shareText(pickedCard(chosen({ games: clientPicks(), awardsKnown: false })), zh)).toBe(
      [
        "【精选战绩】3 场 · 2 胜 1 负 · 胜率 67% · KDA 4.8 · 平均评分 —",
        "11-29 胜 单双排 · 阿狸 11/2/9 · 三杀",
        "11-28 负 极地大乱斗 · 菲奥娜 3/7/5",
        "11-27 胜 单双排 · 永恩 19/2/6 · 五杀",
        "—— 暗夜里的光 · winer 战绩",
      ].join("\n"),
    );
    // Awards the client's scoreboard did give are counted and named as usual.
    const scored = shareText(pickedCard(chosen({ games: clientPicks([0]) })), zh).split("\n");
    expect(scored[0]).toBe(
      "【精选战绩】3 场 · 2 胜 1 负 · 胜率 67% · KDA 4.8 · 平均评分 9.2 · MVP 1 · SVP 0",
    );
    expect(scored[1]).toBe("11-29 胜 单双排 · 阿狸 11/2/9 · 评分 9.2（S+）· MVP · 三杀 · 杀人最多");
  });

  it("never writes a picked game's id, the #tag or a hidden name", () => {
    const text = shareText(pickedCard(chosen({ showMine: false })), zh);
    for (const secret of [MY_TAG, ME, MY_NAME, ...picks().map((game) => String(game.gameId))])
      expect(text).not.toContain(secret);
    expect(text.split("\n").at(-1)).toBe("—— winer 战绩");
  });
});
