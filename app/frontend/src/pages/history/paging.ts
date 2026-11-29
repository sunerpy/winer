// How the History page's game list is paged (DESIGN.md › History): 每页 自动 fits one screen of
// rows, or a size chosen and remembered; the selection decides the page, and paging selects.

export const PAGE_SIZES = ["auto", "10", "15", "25", "50"] as const;
export type PageSize = (typeof PAGE_SIZES)[number];
export const PAGE_SIZE_KEY = "winer.history.pageSize";

/** The size chosen before; 自动 for none, or for one this version does not offer. */
export function readPageSize(): PageSize {
  try {
    const saved = localStorage.getItem(PAGE_SIZE_KEY);
    return PAGE_SIZES.find((size) => size === saved) ?? "auto";
  } catch {
    return "auto";
  }
}

export function savePageSize(size: PageSize): void {
  try {
    localStorage.setItem(PAGE_SIZE_KEY, size);
  } catch {
    // A view preference only; losing it costs one click.
  }
}

/** A 52px row and the 4px under it; the list's body has 4px of padding at either end. */
export const ROW_PITCH = 56;
export const MIN_ROWS = 5;
/** The rows of 自动 while the column has not been measured: what 1440×900 fits. */
export const DEFAULT_ROWS = 10;

/** 自动: as many rows as a column body `height` px tall shows whole, five at least. */
export function fitRows(height: number): number {
  return Math.max(MIN_ROWS, Math.floor((height - 4) / ROW_PITCH));
}

/** The rows a page holds: 自动 fits the column beside the game, and ten in one column, where the
 *  page scrolls anyway. */
export function rowsPerPage(size: PageSize, fit: number, flow: boolean): number {
  if (size !== "auto") return Number(size);
  return flow ? DEFAULT_ROWS : fit;
}

export function pageCount(total: number, perPage: number): number {
  return Math.max(1, Math.ceil(total / perPage));
}

/** The page holding the game at `index`, from 1. */
export function pageOf(index: number, perPage: number): number {
  return Math.floor(Math.max(0, index) / perPage) + 1;
}

interface Listed {
  gameId: number;
}

/** The selection once `shown` changed under it (a filter, the page size): kept where the filters
 *  still show it, on the page that holds it; otherwise the first game, on page 1; nothing when
 *  nothing is left. */
export function follow(
  shown: readonly Listed[],
  selected: number | null,
  perPage: number,
): { selected: number | null; page: number } {
  const at = selected === null ? -1 : shown.findIndex((game) => game.gameId === selected);
  if (at >= 0) return { selected, page: pageOf(at, perPage) };
  return { selected: shown[0]?.gameId ?? null, page: 1 };
}

/** The game `delta` places from `selected` (newer is -1), across pages, held at either end. */
export function stepFrom(
  shown: readonly Listed[],
  selected: number | null,
  delta: number,
): number | null {
  if (shown.length === 0) return null;
  const at = shown.findIndex((game) => game.gameId === selected);
  if (at < 0) return shown[0]?.gameId ?? null;
  return shown[Math.max(0, Math.min(shown.length - 1, at + delta))]?.gameId ?? null;
}

/** The first or last game of `page`, `null` while none of it is read. */
export function edgeOf(
  shown: readonly Listed[],
  page: number,
  perPage: number,
  edge: "first" | "last",
): number | null {
  const start = (page - 1) * perPage;
  const end = Math.min(shown.length, page * perPage) - 1;
  if (start > end) return null;
  return shown[edge === "first" ? start : end]?.gameId ?? null;
}
