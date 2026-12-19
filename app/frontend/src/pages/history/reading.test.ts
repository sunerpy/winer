import type { MatchPage, MatchSummary } from "@winer/shared";
import { describe, expect, it } from "vitest";

import { mayRead, mergeTop } from "./reading";

const games = (...ids: number[]) => ids.map((gameId) => ({ gameId }) as MatchSummary);
const page = (ids: number[], next = ids.length): MatchPage => ({
  puuid: "p",
  begin: 0,
  next,
  games: games(...ids),
  hasMore: true,
  source: "server",
  checkedAt: null,
  unconfirmed: false,
  partial: false,
});

/** A row as the core scored it. */
const scored = (gameId: number, score: number) =>
  ({ gameId, line: { score } }) as unknown as MatchSummary;
const scores = (rows: MatchSummary[] | undefined) =>
  rows?.map((row) => [row.gameId, row.line?.score ?? null]);

describe("reading a cached list again", () => {
  const before = { games: games(9, 8, 7, 6), next: 50 };

  it("keeps the list when the newest games are the same", () => {
    expect(mergeTop(before, page([9, 8, 7, 6]))).toEqual({
      games: games(9, 8, 7, 6),
      next: 50,
      added: [],
    });
  });

  it("takes the rows the page read again holds, scored as the core scores them now", () => {
    // Read before the client's champion list came, the roles unknown: 6.5, where they are 7.2.
    const stale = { games: [scored(9, 6.5), scored(8, 4.1), scored(7, 5.0)], next: 50 };
    const again = { ...page([9, 8]), games: [scored(9, 7.2), scored(8, 4.1)] };
    expect(scores(mergeTop(stale, again)?.games)).toEqual([
      [9, 7.2],
      [8, 4.1],
      [7, 5.0],
    ]);
    const played = { ...page([10, 9]), games: [scored(10, 8.0), scored(9, 7.2)] };
    const merged = mergeTop(stale, played);
    expect(scores(merged?.games)).toEqual([
      [10, 8.0],
      [9, 7.2],
      [8, 4.1],
      [7, 5.0],
    ]);
    expect(merged).toMatchObject({ next: 51, added: [10] });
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

describe("asking for the next request", () => {
  const ready = { connected: true, error: null, loading: false, due: true, inFlight: false };

  it("asks when something is due and nothing is on its way", () => {
    expect(mayRead(ready)).toBe(true);
    expect(mayRead({ ...ready, due: false })).toBe(false);
    expect(mayRead({ ...ready, connected: false })).toBe(false);
    expect(mayRead({ ...ready, error: new Error("busy") }), "a failure stops reading").toBe(false);
    expect(mayRead({ ...ready, inFlight: true, loading: true })).toBe(false);
  });

  it("waits for a landed answer to be drawn before asking again", () => {
    // The answer has landed and let go of the request, but this render is still the one that
    // started it: what it holds is not yet what the answer says, so a second request for the
    // same newest page would go out beside the first.
    expect(mayRead({ ...ready, loading: true })).toBe(false);
  });
});
