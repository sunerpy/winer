// What the History page's filters let through, and the sums of what they leave (DESIGN.md ›
// History). The groups narrow each other; inside 评价 and 高光 any choice will do; 模式, 结果, 英雄
// and 时间 hold one value each. Only the games already read are filtered: nothing here asks the
// server for more. The custom-game setting is not a filter: 清除筛选 leaves it as it is.
import type { Feat, HistorySource, MatchSummary } from "@winer/shared";

import { FEATS } from "../../lib/feats";
import type { MessageKey, Translate } from "../../lib/i18n";

export const MODES = ["all", "ranked", "normal", "aram", "other"] as const;
export type ModeFilter = (typeof MODES)[number];
export const RESULTS = ["win", "loss"] as const;
export type ResultFilter = (typeof RESULTS)[number];
export const AWARDS = ["mvp", "svp"] as const;
export type AwardFilter = (typeof AWARDS)[number];
/** 高光: the feats a line earns by itself, so a game from the client's own copy has them too. The
 *  core keeps a line's best multikill only, so 三杀 means the best was a triple. */
export const HIGHLIGHTS = [
  "penta",
  "quadra",
  "triple",
  "legendary",
  "firstBlood",
] as const satisfies readonly Feat[];
export type Highlight = (typeof HIGHLIGHTS)[number];
export const TIMES = ["all", "today", "week"] as const;
export type TimeFilter = (typeof TIMES)[number];

export interface Filters {
  mode: ModeFilter;
  /** A remake is neither: it shows only while 结果 is open. */
  result: ResultFilter | null;
  awards: readonly AwardFilter[];
  /** The champion as the catalog lists it, a mode's copy taken for the champion. */
  champion: number | null;
  /** `today` from local midnight, `week` from midnight six days back. */
  time: TimeFilter;
  highlights: readonly Highlight[];
}

export const NO_FILTERS: Filters = {
  mode: "all",
  result: null,
  awards: [],
  champion: null,
  time: "all",
  highlights: [],
};

/** What narrows the list besides the filters: the custom-game setting and the moment 今天 and
 *  近 7 天 count back from. */
export interface Scope {
  hideCustom: boolean;
  now: number;
}

/** A filter group, or the custom-game setting: what a count leaves out to say what one choice in
 *  it would leave. */
export type Group = keyof Filters | "hideCustom";

const QUEUES: Record<Exclude<ModeFilter, "all" | "other">, readonly number[]> = {
  ranked: [420, 440],
  normal: [400, 430, 480, 490],
  aram: [450, 100, 2400],
};

/** The mode a game's queue belongs to; any queue not named is 其他. */
export function modeOf(game: Pick<MatchSummary, "queueId">): Exclude<ModeFilter, "all"> {
  if (QUEUES.ranked.includes(game.queueId)) return "ranked";
  if (QUEUES.normal.includes(game.queueId)) return "normal";
  if (QUEUES.aram.includes(game.queueId)) return "aram";
  return "other";
}

/** Modes play their own copy of a champion under 60000 + its id (docs/platform-notes.md): the
 *  champion for filtering and counting. */
export function championOf(id: number): number {
  return id >= 60_000 ? id - 60_000 : id;
}

/** Where `time` starts, on the local clock; 0 for all time. */
export function since(time: TimeFilter, now: number): number {
  if (time === "all") return 0;
  const start = new Date(now);
  start.setHours(0, 0, 0, 0);
  // By the calendar, not by 24-hour steps, so a change of clock between does not move it.
  if (time === "week") start.setDate(start.getDate() - 6);
  return start.getTime();
}

const won = (game: MatchSummary, result: ResultFilter) =>
  !game.line.remake && game.line.win === (result === "win");

/** A test of `filters` and `scope`, all groups but `skip`, worked out once for a whole list. */
export function matcher(
  filters: Filters,
  scope: Scope,
  skip?: Group,
): (game: MatchSummary) => boolean {
  const start = since(filters.time, scope.now);
  return (game) => {
    const line = game.line;
    if (skip !== "hideCustom" && scope.hideCustom && game.kind === "custom") return false;
    if (skip !== "mode" && filters.mode !== "all" && modeOf(game) !== filters.mode) return false;
    if (skip !== "time" && game.startedAt < start) return false;
    if (
      skip !== "champion" &&
      filters.champion !== null &&
      championOf(line.championId) !== filters.champion
    )
      return false;
    if (skip !== "result" && filters.result !== null && !won(game, filters.result)) return false;
    if (
      skip !== "awards" &&
      filters.awards.length > 0 &&
      !(line.award !== null && filters.awards.includes(line.award))
    )
      return false;
    if (
      skip !== "highlights" &&
      filters.highlights.length > 0 &&
      !filters.highlights.some((feat) => line.feats.includes(feat))
    )
      return false;
    return true;
  };
}

export function passes(game: MatchSummary, filters: Filters, scope: Scope, skip?: Group): boolean {
  return matcher(filters, scope, skip)(game);
}

/** How many games one choice in `group` would leave, the other groups as they are. */
export function countFor(
  games: readonly MatchSummary[],
  filters: Filters,
  scope: Scope,
  group: Group,
  test: (game: MatchSummary) => boolean,
): number {
  const rest = matcher(filters, scope, group);
  return games.reduce((n, game) => (rest(game) && test(game) ? n + 1 : n), 0);
}

export const resultTest = (result: ResultFilter) => (game: MatchSummary) => won(game, result);
export const awardTest = (award: AwardFilter) => (game: MatchSummary) => game.line.award === award;
export const highlightTest = (feat: Highlight) => (game: MatchSummary) =>
  game.line.feats.includes(feat);
export const modeTest = (mode: ModeFilter) => (game: MatchSummary) =>
  mode === "all" || modeOf(game) === mode;
export const timeTest = (time: TimeFilter, now: number) => {
  const start = since(time, now);
  return (game: MatchSummary) => game.startedAt >= start;
};

/** Whether anything narrows the list: what 清除筛选 would undo. */
export function narrowed(filters: Filters): boolean {
  return (
    filters.mode !== "all" ||
    filters.result !== null ||
    filters.awards.length > 0 ||
    filters.champion !== null ||
    filters.time !== "all" ||
    filters.highlights.length > 0
  );
}

/** What the 更多 popover holds that is on, for the number on its button. */
export function moreCount(filters: Filters): number {
  return (filters.time !== "all" ? 1 : 0) + filters.highlights.length;
}

/** A client's own copy of the games has no scores and no awards (`analysis::line`): MVP and SVP
 *  cannot narrow it. */
export function awardsUnknown(
  games: readonly MatchSummary[],
  source: HistorySource | null,
): boolean {
  return source === "client" && games.every((game) => game.line.award === null);
}

export interface Sums {
  /** Every game in the scope, the remakes with them. */
  rows: number;
  /** The games counted: all but the remakes, which count toward nothing (as in records.ts). */
  games: number;
  remakes: number;
  wins: number;
  kills: number;
  deaths: number;
  assists: number;
  mvp: number;
  svp: number;
  /** The average score, `null` without a scored game. */
  score: number | null;
}

export function sums(games: readonly MatchSummary[]): Sums {
  const totals: Sums = {
    rows: games.length,
    games: 0,
    remakes: 0,
    wins: 0,
    kills: 0,
    deaths: 0,
    assists: 0,
    mvp: 0,
    svp: 0,
    score: null,
  };
  let scored = 0;
  let points = 0;
  for (const { line } of games) {
    if (line.remake) {
      totals.remakes += 1;
      continue;
    }
    totals.games += 1;
    if (line.win) totals.wins += 1;
    totals.kills += line.kills;
    totals.deaths += line.deaths;
    totals.assists += line.assists;
    if (line.award === "mvp") totals.mvp += 1;
    if (line.award === "svp") totals.svp += 1;
    if (line.score !== null) {
      scored += 1;
      points += line.score;
    }
  }
  totals.score = scored > 0 ? points / scored : null;
  return totals;
}

const MODE_WORD: Record<ModeFilter, MessageKey> = {
  all: "history.all",
  ranked: "history.ranked",
  normal: "history.normal",
  aram: "history.aram",
  other: "history.other",
};
const TIME_WORD: Record<TimeFilter, MessageKey> = {
  all: "history.all",
  today: "history.filter.today",
  week: "history.filter.week",
};

export const modeWord = (mode: ModeFilter, t: Translate) => t(MODE_WORD[mode]);
export const timeWord = (time: TimeFilter, t: Translate) => t(TIME_WORD[time]);
export const resultWord = (result: ResultFilter, t: Translate) =>
  t(result === "win" ? "history.victory" : "history.defeat");
export const awardWord = (award: AwardFilter) => (award === "mvp" ? "MVP" : "SVP");
export const highlightWord = (feat: Highlight, t: Translate) => t(FEATS[feat].name);

/** The choices that narrow, in the toolbar's order: `排位 · 近 7 天 · 阿狸 · 胜利 · MVP · 五杀`. */
export function scopeParts(filters: Filters, t: Translate, championName?: string): string[] {
  return [
    filters.mode !== "all" ? modeWord(filters.mode, t) : null,
    filters.time !== "all" ? timeWord(filters.time, t) : null,
    filters.champion !== null ? (championName ?? `#${filters.champion}`) : null,
    filters.result !== null ? resultWord(filters.result, t) : null,
    ...filters.awards.map(awardWord),
    ...filters.highlights.map((feat) => highlightWord(feat, t)),
  ].filter((part): part is string => part !== null);
}

/** What a sum covers, in words (DESIGN.md: every summary names its scope): `排位 · 近 7 天 下的
 *  38 场，不含 1 场重开`, or `已读取的全部 161 场` with nothing narrowed. */
export function scopeWords(parts: readonly string[], rows: number, remakes: number, t: Translate) {
  const scope =
    parts.length > 0
      ? t("history.scopeFiltered", { scope: parts.join(" · "), n: rows })
      : t("history.scopeAll", { n: rows });
  return remakes > 0 ? scope + t("history.scopeRemakes", { n: remakes }) : scope;
}

/** 近期战绩's scope as the card prints it (share-spec.json, scopeLine): `排位 · 近 7 天 · 27 场
 *  （不含重开）`, the games counted; with nothing narrowed, every game read. */
export function shareScope(parts: readonly string[], counted: number, rows: number, t: Translate) {
  return parts.length > 0
    ? t("history.shareScope", { scope: parts.join(" · "), n: counted })
    : t("history.scopeAll", { n: rows });
}

/** The filters a list was left with (`HistoryList`), anything not known dropped. */
export function filtersFrom(
  kept:
    | {
        filter?: string;
        result?: string | null;
        awards?: readonly string[];
        champion?: number | null;
        time?: string;
        highlights?: readonly string[];
      }
    | undefined,
): Filters {
  const one = <T extends string>(values: readonly T[], value: unknown): T | undefined =>
    values.find((entry) => entry === value);
  const some = <T extends string>(values: readonly T[], list: readonly string[] | undefined) =>
    values.filter((value) => list?.includes(value));
  return {
    mode: one(MODES, kept?.filter) ?? "all",
    result: one(RESULTS, kept?.result) ?? null,
    awards: some(AWARDS, kept?.awards),
    champion:
      typeof kept?.champion === "number" && Number.isInteger(kept.champion) ? kept.champion : null,
    time: one(TIMES, kept?.time) ?? "all",
    highlights: some(HIGHLIGHTS, kept?.highlights),
  };
}

/** One condition a suggestion takes away. */
export type Drop =
  | { group: "mode" | "result" | "champion" | "time" }
  | { award: AwardFilter }
  | { highlight: Highlight };

export interface Suggestion {
  drop: Drop;
  /** The filters without it. */
  filters: Filters;
  /** The games it would bring back. */
  gain: number;
}

/** For filters that leave nothing: the conditions whose removal brings the most games back, at
 *  most `limit`, the biggest gain first. */
export function suggestions(
  games: readonly MatchSummary[],
  filters: Filters,
  scope: Scope,
  limit = 2,
): Suggestion[] {
  const drops: [Drop, Filters][] = [];
  if (filters.mode !== "all") drops.push([{ group: "mode" }, { ...filters, mode: "all" }]);
  if (filters.result !== null) drops.push([{ group: "result" }, { ...filters, result: null }]);
  for (const award of filters.awards)
    drops.push([{ award }, { ...filters, awards: filters.awards.filter((a) => a !== award) }]);
  if (filters.champion !== null)
    drops.push([{ group: "champion" }, { ...filters, champion: null }]);
  if (filters.time !== "all") drops.push([{ group: "time" }, { ...filters, time: "all" }]);
  for (const highlight of filters.highlights)
    drops.push([
      { highlight },
      { ...filters, highlights: filters.highlights.filter((feat) => feat !== highlight) },
    ]);
  const now = games.filter(matcher(filters, scope)).length;
  return drops
    .map(([drop, without]) => ({
      drop,
      filters: without,
      gain: games.filter(matcher(without, scope)).length - now,
    }))
    .filter((entry) => entry.gain > 0)
    .sort((a, b) => b.gain - a.gain)
    .slice(0, limit);
}

/** A suggestion's condition, in the words the toolbar shows it with. */
export function dropWord(drop: Drop, filters: Filters, t: Translate, championName?: string) {
  if ("award" in drop) return awardWord(drop.award);
  if ("highlight" in drop) return highlightWord(drop.highlight, t);
  switch (drop.group) {
    case "mode":
      return modeWord(filters.mode, t);
    case "result":
      return filters.result ? resultWord(filters.result, t) : "";
    case "champion":
      return championName ?? `#${filters.champion ?? ""}`;
    case "time":
      return timeWord(filters.time, t);
  }
}
