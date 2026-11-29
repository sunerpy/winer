import type { MatchPage, MatchSummary } from "@winer/shared";
import { describe, expect, it } from "vitest";

import { mergeTop } from "./reading";

const games = (...ids: number[]) => ids.map((gameId) => ({ gameId }) as MatchSummary);
const page = (ids: number[], next = ids.length): MatchPage => ({
  puuid: "p",
  begin: 0,
  next,
  games: games(...ids),
  hasMore: true,
  source: "server",
});

describe("reading a cached list again", () => {
  const before = { games: games(9, 8, 7, 6), next: 50 };

  it("keeps the list when the newest games are the same", () => {
    expect(mergeTop(before, page([9, 8, 7, 6]))).toBe("same");
  });

  it("puts new games on top of what was read, every later page moved down by as many", () => {
    expect(mergeTop(before, page([11, 10, 9, 8, 7, 6]))).toEqual({
      games: games(11, 10, 9, 8, 7, 6),
      next: 52,
      added: [11, 10],
    });
  });

  it("starts over when the page no longer reaches the games read", () => {
    expect(mergeTop(before, page([13, 12, 11, 10]))).toBeNull();
    expect(mergeTop(before, page([10, 9, 7, 6])), "a game gone from between").toBeNull();
  });
});
