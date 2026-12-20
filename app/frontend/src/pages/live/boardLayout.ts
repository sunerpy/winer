// The Live page's board layout, the user's choice (DESIGN.md › Team board): 单排, one team at a
// time behind the team switch, or 并排对比, both teams side by side in lane pairs. A view
// preference, kept on this PC as 战绩's 每页 is (`history/paging.ts`), never in settings.json:
// 单排 for everyone until another is chosen.

export const BOARD_LAYOUTS = ["single", "pair"] as const;
export type BoardLayout = (typeof BOARD_LAYOUTS)[number];
export const BOARD_LAYOUT_KEY = "winer.live.boardLayout";

/** The layout chosen before; 单排 for none, or for one this version does not know. */
export function readBoardLayout(): BoardLayout {
  try {
    const saved = localStorage.getItem(BOARD_LAYOUT_KEY);
    return BOARD_LAYOUTS.find((layout) => layout === saved) ?? "single";
  } catch {
    return "single";
  }
}

export function saveBoardLayout(layout: BoardLayout): void {
  try {
    localStorage.setItem(BOARD_LAYOUT_KEY, layout);
  } catch {
    // A view preference only; losing it costs one click.
  }
}
