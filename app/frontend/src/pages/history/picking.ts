// 多选 on the History page: games picked from the list for one card (分享所选). The picks are kept
// across pages; a filter change drops those it no longer shows, and a remake, with no score and
// nothing to share, cannot be one.
import type { MatchSummary } from "@winer/shared";

/** The most games one card takes: ten rows of 56px keep it within 960px. */
export const PICK_LIMIT = 10;

const pickable = (game: MatchSummary): boolean => !game.line.remake;

/** `picked` with `game` taken out or put in, a new set; `"full"` for one past the limit, and
 *  `picked` itself for a remake. */
export function togglePick(
  picked: ReadonlySet<number>,
  game: MatchSummary,
): ReadonlySet<number> | "full" {
  const next = new Set(picked);
  if (next.delete(game.gameId)) return next;
  if (!pickable(game)) return picked;
  if (picked.size >= PICK_LIMIT) return "full";
  return next.add(game.gameId);
}

/** 本页全选: every game of `page` that can be picked, in the page's order, as many as the limit
 *  leaves room for; `full` when some did not fit. `picked` itself when nothing was added. */
export function pickPage(
  picked: ReadonlySet<number>,
  page: readonly MatchSummary[],
): { picked: ReadonlySet<number>; full: boolean } {
  const next = new Set(picked);
  let full = false;
  for (const game of page) {
    if (next.has(game.gameId) || !pickable(game)) continue;
    if (next.size >= PICK_LIMIT) {
      full = true;
      break;
    }
    next.add(game.gameId);
  }
  return { picked: next.size === picked.size ? picked : next, full };
}

/** Whether `page` has a game 本页全选 would add. */
export function canPickPage(picked: ReadonlySet<number>, page: readonly MatchSummary[]): boolean {
  return page.some((game) => pickable(game) && !picked.has(game.gameId));
}

/** The picks `shown` still holds: `picked` itself when it holds them all. */
export function keepShown(
  picked: ReadonlySet<number>,
  shown: readonly MatchSummary[],
): ReadonlySet<number> {
  if (picked.size === 0) return picked;
  const kept = new Set(shown.filter((game) => picked.has(game.gameId)).map((game) => game.gameId));
  return kept.size === picked.size ? picked : kept;
}

/** The games picked, in the list's order: newest first. */
export function pickedGames(
  shown: readonly MatchSummary[],
  picked: ReadonlySet<number>,
): MatchSummary[] {
  return picked.size === 0 ? [] : shown.filter((game) => picked.has(game.gameId));
}
