import { afterEach, describe, expect, it } from "vitest";

import {
  PAGE_SIZE_KEY,
  edgeOf,
  fitRows,
  follow,
  pageCount,
  pageOf,
  readPageSize,
  rowsPerPage,
  savePageSize,
  stepFrom,
} from "./paging";

const list = (...ids: number[]) => ids.map((gameId) => ({ gameId }));

describe("history paging", () => {
  afterEach(() => localStorage.removeItem(PAGE_SIZE_KEY));

  it("keeps the page size chosen, 自动 for anything else", () => {
    expect(readPageSize(), "nothing saved yet").toBe("auto");
    localStorage.setItem(PAGE_SIZE_KEY, "25");
    expect(readPageSize(), "a size saved before 自动 existed is kept").toBe("25");
    localStorage.setItem(PAGE_SIZE_KEY, "30");
    expect(readPageSize()).toBe("auto");
    savePageSize("auto");
    expect(localStorage.getItem(PAGE_SIZE_KEY)).toBe("auto");
    savePageSize("50");
    expect(readPageSize()).toBe("50");
  });

  it("fits as many 56px rows, hairline included, as a body with no padding shows whole, five at least", () => {
    // The column's body at 1240×800, 1366×768, 1440×900 and 1920×1080 (design-spec.json).
    expect([474, 442, 574, 754].map(fitRows)).toEqual([8, 7, 10, 13]);
    // A body exactly ten or eleven rows tall shows them all: nothing is kept back for padding.
    expect(fitRows(560)).toBe(10);
    expect(fitRows(559)).toBe(9);
    expect(fitRows(616)).toBe(11);
    expect(fitRows(120)).toBe(5);
    expect(rowsPerPage("auto", 8, false)).toBe(8);
    expect(rowsPerPage("auto", 8, true), "one column pages by ten").toBe(10);
    expect(rowsPerPage("15", 8, false)).toBe(15);
  });

  it("numbers pages from one, one page at least", () => {
    expect(pageCount(0, 10)).toBe(1);
    expect(pageCount(161, 10)).toBe(17);
    expect(pageOf(0, 10)).toBe(1);
    expect(pageOf(9, 10)).toBe(1);
    expect(pageOf(10, 10)).toBe(2);
  });

  it("keeps a selection the filters still show, on its page, or takes the first game", () => {
    const shown = list(9, 8, 7, 6, 5, 4, 3, 2, 1);
    expect(follow(shown, 3, 4)).toEqual({ selected: 3, page: 2 });
    expect(follow(shown, 42, 4), "filtered out: page 1, its first game").toEqual({
      selected: 9,
      page: 1,
    });
    expect(follow(shown, null, 4)).toEqual({ selected: 9, page: 1 });
    expect(follow([], 3, 4), "nothing left: nothing selected").toEqual({ selected: null, page: 1 });
    // A page size that changes keeps the selection on screen.
    expect(follow(shown, 3, 2).page).toBe(4);
  });

  it("steps across pages and stops at either end", () => {
    const shown = list(9, 8, 7, 6, 5);
    expect(stepFrom(shown, 7, 1)).toBe(6);
    expect(stepFrom(shown, 7, -1)).toBe(8);
    expect(stepFrom(shown, 9, -1), "the newest has none newer").toBe(9);
    expect(stepFrom(shown, 5, 1), "the oldest read has none older").toBe(5);
    expect(stepFrom(shown, null, 1)).toBe(9);
    expect(stepFrom([], null, 1)).toBeNull();
  });

  it("finds a page's first and last game, none past the games read", () => {
    const shown = list(9, 8, 7, 6, 5);
    expect(edgeOf(shown, 2, 2, "first")).toBe(7);
    expect(edgeOf(shown, 2, 2, "last")).toBe(6);
    expect(edgeOf(shown, 3, 2, "last"), "a short last page").toBe(5);
    expect(edgeOf(shown, 4, 2, "first"), "a page not read yet").toBeNull();
  });
});
