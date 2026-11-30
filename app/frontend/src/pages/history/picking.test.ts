import type { MatchSummary } from "@winer/shared";
import { describe, expect, it } from "vitest";

import { PICK_LIMIT, canPickPage, keepShown, pickPage, pickedGames, togglePick } from "./picking";

const game = (gameId: number, remake = false) => ({ gameId, line: { remake } }) as MatchSummary;
const games = (...ids: number[]) => ids.map((id) => game(id));
const sorted = (picked: ReadonlySet<number>) => [...picked].sort((a, b) => a - b);
const ten = () => new Set(Array.from({ length: PICK_LIMIT }, (_, n) => n + 1));

describe("多选", () => {
  it("takes ten games at most", () => {
    expect(PICK_LIMIT).toBe(10);
  });

  it("puts a game in or takes it out, never one past the limit nor a remake", () => {
    const none = new Set<number>();
    const one = togglePick(none, game(7));
    expect(one !== "full" && sorted(one)).toEqual([7]);
    const out = togglePick(new Set([7, 8]), game(7));
    expect(out !== "full" && sorted(out)).toEqual([8]);
    expect(none.size, "the picks given are left as they were").toBe(0);

    expect(togglePick(none, game(9, true)), "a remake has nothing to share").toBe(none);
    expect(togglePick(ten(), game(99))).toBe("full");
    const fewer = togglePick(ten(), game(1));
    expect(fewer !== "full" && fewer.size, "a full set still lets one go").toBe(PICK_LIMIT - 1);
  });

  it("picks a page's games as far as the limit leaves room, in the page's order", () => {
    const page = [game(1), game(2, true), ...games(3, 4)];
    const all = pickPage(new Set([4]), page);
    expect(sorted(all.picked)).toEqual([1, 3, 4]);
    expect(all.full).toBe(false);

    const nine = new Set(Array.from({ length: PICK_LIMIT - 1 }, (_, n) => 100 + n));
    const room = pickPage(nine, games(1, 3, 4));
    expect(room.picked.size).toBe(PICK_LIMIT);
    expect(room.picked.has(1), "the page's first game").toBe(true);
    expect(room.picked.has(3)).toBe(false);
    expect(room.full).toBe(true);

    const same = new Set([1, 3]);
    expect(pickPage(same, [game(1), game(2, true), game(3)])).toEqual({
      picked: same,
      full: false,
    });
  });

  it("knows whether a page has a game left to pick", () => {
    expect(canPickPage(new Set(), games(1, 2))).toBe(true);
    expect(canPickPage(new Set([1, 2]), games(1, 2))).toBe(false);
    expect(canPickPage(new Set([1]), [game(1), game(2, true)]), "a remake does not count").toBe(
      false,
    );
    expect(canPickPage(new Set(), [])).toBe(false);
  });

  it("drops the picks the games shown no longer hold", () => {
    const picked = new Set([1, 3]);
    expect(keepShown(picked, games(1, 2, 3)), "every pick still shown").toBe(picked);
    expect(sorted(keepShown(picked, games(2, 3)))).toEqual([3]);
    const none = new Set<number>();
    expect(keepShown(none, [])).toBe(none);
  });

  it("lists the games picked in the list's order, newest first", () => {
    const shown = games(9, 8, 7, 6);
    expect(pickedGames(shown, new Set([6, 8]))).toEqual([shown[1], shown[3]]);
    expect(pickedGames(shown, new Set())).toEqual([]);
  });
});
