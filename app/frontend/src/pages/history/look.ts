// How the History page words and colours a game's result and score, the same in its list rows and
// in the selected game's head.
import type { Award, MatchSummary } from "@winer/shared";

import type { Translate } from "../../lib/i18n";

export type Outcome = "win" | "loss" | "remake";

/** A game's result as the player had it: an Arena place, the first four counting as a win. */
export function outcome(game: MatchSummary, t: Translate): { tone: Outcome; word: string } {
  const line = game.line;
  if (line.remake) return { tone: "remake", word: t("common.remake") };
  if (line.placement !== null)
    return {
      tone: line.placement <= 4 ? "win" : "loss",
      word: t("history.placement", { n: line.placement }),
    };
  return line.win
    ? { tone: "win", word: t("history.victory") }
    : { tone: "loss", word: t("history.defeat") };
}

/** A score's colour, as the scoreboard's: the MVP's in the accent, a high one in `fg`, a low one
 *  faint. */
export function scoreTone(score: number, award: Award | null): string {
  if (award === "mvp") return "text-accent-text";
  if (score >= 7.5) return "text-fg";
  if (score < 4.5) return "text-fg-subtle";
  return "text-fg-muted";
}
