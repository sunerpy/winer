import type { MatchSummary, PlayerLine } from "@winer/shared";
import { describe, expect, it } from "vitest";

import { type Translate, translate } from "../../lib/i18n";
import {
  type Filters,
  NO_FILTERS,
  awardsUnknown,
  championOf,
  countFor,
  filtersFrom,
  modeOf,
  moreCount,
  narrowed,
  passes,
  scopeParts,
  scopeWords,
  shareScope,
  since,
  suggestions,
  sums,
} from "./filters";

const t: Translate = (key, params) => translate("zh-CN", key, params);

/** 2026-11-29 21:00 on the local clock. */
const NOW = new Date(2026, 10, 29, 21, 0).getTime();
const HOUR = 3_600_000;
const SCOPE = { hideCustom: true, now: NOW };

function game(
  gameId: number,
  {
    queueId = 420,
    kind = "matched",
    startedAt = NOW - gameId * HOUR,
    line = {},
  }: {
    queueId?: number;
    kind?: MatchSummary["kind"];
    startedAt?: number;
    line?: Partial<PlayerLine>;
  } = {},
): MatchSummary {
  return {
    gameId,
    queueId,
    gameMode: queueId === 2400 ? "KIWI" : queueId === 450 ? "ARAM" : "CLASSIC",
    startedAt,
    duration: 1800,
    kind,
    line: {
      championId: 103,
      kills: 5,
      deaths: 5,
      assists: 5,
      win: true,
      remake: false,
      score: 6,
      award: null,
      feats: [],
      ...line,
    } as PlayerLine,
  };
}

const ids = (games: readonly MatchSummary[]) => games.map((entry) => entry.gameId);
const filtered = (games: readonly MatchSummary[], filters: Partial<Filters>, scope = SCOPE) =>
  ids(games.filter((entry) => passes(entry, { ...NO_FILTERS, ...filters }, scope)));

describe("history filters", () => {
  const games = [
    game(1, { line: { win: true, award: "mvp", feats: ["penta", "mostDamage"] } }),
    game(2, { queueId: 440, line: { win: false, award: "svp", feats: ["triple"] } }),
    game(3, { queueId: 2400, line: { win: true, championId: 64, feats: ["legendary"] } }),
    game(4, { queueId: 430, line: { win: false, championId: 64 } }),
    game(5, { line: { remake: true, win: false, score: null, feats: ["afk"] } }),
    game(6, { queueId: 3220, kind: "custom", line: { win: true, award: "mvp" } }),
    game(7, { queueId: 870, kind: "bots", line: { win: true, feats: ["firstBlood"] } }),
    game(8, { queueId: 450, startedAt: NOW - 10 * 24 * HOUR, line: { win: true } }),
  ];

  it("sorts each queue into its mode, the rest into 其他", () => {
    expect(games.map(modeOf)).toEqual([
      "ranked",
      "ranked",
      "aram",
      "normal",
      "ranked",
      "other",
      "other",
      "aram",
    ]);
  });

  it("narrows by every group at once, any choice within 评价 and 高光 being enough", () => {
    expect(filtered(games, {}), "custom games hidden by the setting").toEqual([
      1, 2, 3, 4, 5, 7, 8,
    ]);
    expect(filtered(games, {}, { ...SCOPE, hideCustom: false })).toEqual([1, 2, 3, 4, 5, 6, 7, 8]);
    expect(filtered(games, { mode: "ranked" })).toEqual([1, 2, 5]);
    expect(filtered(games, { mode: "aram", result: "win" })).toEqual([3, 8]);
    expect(filtered(games, { awards: ["mvp", "svp"] })).toEqual([1, 2]);
    expect(filtered(games, { awards: ["mvp"], mode: "ranked" })).toEqual([1]);
    expect(filtered(games, { highlights: ["penta", "legendary"] })).toEqual([1, 3]);
    expect(filtered(games, { highlights: ["firstBlood"], mode: "other" })).toEqual([7]);
    expect(filtered(games, { champion: 64 })).toEqual([3, 4]);
    expect(filtered(games, { champion: 64, result: "loss", mode: "normal" })).toEqual([4]);
    expect(filtered(games, { time: "week" }), "ten days ago is past the week").toEqual([
      1, 2, 3, 4, 5, 7,
    ]);
  });

  it("shows a remake only while 结果, 评价 and 高光 are open, and never counts it", () => {
    expect(filtered(games, { mode: "ranked" })).toContain(5);
    expect(filtered(games, { result: "loss" }), "a remake is no loss").toEqual([2, 4]);
    expect(filtered(games, { highlights: ["penta"] })).not.toContain(5);
    const totals = sums(games.slice(0, 5));
    expect(totals).toMatchObject({ rows: 5, games: 4, remakes: 1, wins: 2, mvp: 1, svp: 1 });
    expect(totals.kills, "the remake's kills are not counted").toBe(20);
    expect(totals.score).toBe(6);
  });

  it("counts each choice as the other groups leave the list, the setting included", () => {
    const ranked: Filters = { ...NO_FILTERS, mode: "ranked" };
    // Every mode is counted as if 模式 were open, the other groups as they are.
    const byMode = (filters: Filters, mode: Filters["mode"]) =>
      countFor(games, filters, SCOPE, "mode", (entry) => mode === "all" || modeOf(entry) === mode);
    expect(byMode(ranked, "aram")).toBe(2);
    expect(byMode({ ...ranked, result: "win" }, "aram")).toBe(2);
    expect(byMode({ ...ranked, result: "loss" }, "aram"), "no lost ARAM").toBe(0);
    expect(byMode(ranked, "other"), "the custom game stays hidden").toBe(1);
    const wins = countFor(games, ranked, SCOPE, "result", (entry) => entry.line.win);
    expect(wins, "a ranked win, whatever 结果 holds").toBe(1);
    const svp = countFor(
      games,
      { ...NO_FILTERS, result: "win" },
      SCOPE,
      "awards",
      (entry) => entry.line.award === "svp",
    );
    expect(svp, "won games hold no SVP").toBe(0);
  });

  it("counts 今天 from local midnight and 近 7 天 from midnight six days back", () => {
    expect(since("all", NOW)).toBe(0);
    expect(new Date(since("today", NOW))).toEqual(new Date(2026, 10, 29));
    expect(new Date(since("week", NOW))).toEqual(new Date(2026, 10, 23));
    const lateLastNight = game(9, { startedAt: new Date(2026, 10, 28, 23, 59).getTime() });
    expect(passes(lateLastNight, { ...NO_FILTERS, time: "today" }, SCOPE)).toBe(false);
    expect(passes(lateLastNight, { ...NO_FILTERS, time: "week" }, SCOPE)).toBe(true);
  });

  it("takes a mode's copy of a champion for the champion", () => {
    expect(championOf(60103)).toBe(103);
    expect(championOf(103)).toBe(103);
    const copy = game(10, { line: { championId: 60103 } });
    expect(passes(copy, { ...NO_FILTERS, champion: 103 }, SCOPE)).toBe(true);
  });

  it("lets a game from the client's copy pass 高光 but no MVP or SVP", () => {
    // The client's own list has the player's line alone: no score, no award, only the feats a
    // line earns by itself (analysis.rs, own_feats).
    const client = [
      game(11, { line: { score: null, award: null, feats: ["penta", "legendary"] } }),
      game(12, { line: { score: null, award: null, feats: ["firstBlood"] } }),
    ];
    expect(filtered(client, { awards: ["mvp", "svp"] })).toEqual([]);
    expect(filtered(client, { highlights: ["penta", "firstBlood"] })).toEqual([11, 12]);
    expect(awardsUnknown(client, "client")).toBe(true);
    expect(awardsUnknown(client, "server")).toBe(false);
    expect(awardsUnknown(games, "client"), "a game with an award has awards").toBe(false);
    expect(sums(client).score).toBeNull();
  });

  it("says which choices narrow, and how many 更多 holds", () => {
    expect(narrowed(NO_FILTERS)).toBe(false);
    expect(narrowed({ ...NO_FILTERS, champion: 1 })).toBe(true);
    expect(moreCount(NO_FILTERS)).toBe(0);
    expect(moreCount({ ...NO_FILTERS, time: "week", highlights: ["penta", "triple"] })).toBe(3);
    expect(moreCount({ ...NO_FILTERS, mode: "ranked", awards: ["mvp"] })).toBe(0);
  });

  it("says the scope in words, the remakes left out", () => {
    const parts = scopeParts(
      {
        ...NO_FILTERS,
        mode: "ranked",
        time: "week",
        champion: 103,
        result: "win",
        awards: ["mvp"],
        highlights: ["penta"],
      },
      t,
      "阿狸",
    );
    expect(parts).toEqual(["排位", "近 7 天", "阿狸", "胜利", "MVP", "五杀"]);
    expect(scopeWords(parts.slice(0, 2), 38, 1, t)).toBe(
      "排位 · 近 7 天 下的 38 场，不含 1 场重开",
    );
    expect(scopeWords([], 161, 0, t)).toBe("已读取的全部 161 场");
    expect(shareScope(parts.slice(0, 2), 27, 28, t)).toBe("排位 · 近 7 天 · 27 场（不含重开）");
    expect(shareScope([], 159, 161, t)).toBe("已读取的全部 161 场");
  });

  it("takes back the filters a list was left with, and drops what it does not know", () => {
    expect(filtersFrom(undefined)).toEqual(NO_FILTERS);
    expect(
      filtersFrom({
        filter: "aram",
        result: "loss",
        awards: ["svp", "bogus"],
        champion: 64,
        time: "today",
        highlights: ["triple", "mostDamage"],
      }),
    ).toEqual({
      mode: "aram",
      result: "loss",
      awards: ["svp"],
      champion: 64,
      time: "today",
      highlights: ["triple"],
    });
    expect(filtersFrom({ filter: "nope", time: "yesterday", result: "draw" })).toEqual(NO_FILTERS);
  });

  it("offers to drop the conditions that would bring the most games back", () => {
    const empty: Filters = { ...NO_FILTERS, mode: "ranked", highlights: ["legendary"] };
    expect(filtered(games, empty)).toEqual([]);
    const offered = suggestions(games, empty, SCOPE);
    expect(offered.map((entry) => [entry.drop, entry.gain])).toEqual([
      [{ highlight: "legendary" }, 3],
      [{ group: "mode" }, 1],
    ]);
    expect(offered[0]?.filters).toEqual({ ...empty, highlights: [] });
    expect(suggestions(games, NO_FILTERS, SCOPE), "nothing to drop").toEqual([]);
  });
});
