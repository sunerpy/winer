// A queue's name where room is short: a history row, a share card. Ranked queues by their own name,
// the rest by kind of game; the catalog's name for games against bots and anything else.
import type { GameKind } from "@winer/shared";

import type { Translate } from "./i18n";
import type { useCatalog } from "./store";

const SOLO = 420;
const FLEX = 440;

export function queueShort(
  game: { queueId: number; gameMode: string; kind: GameKind },
  catalog: ReturnType<typeof useCatalog>,
  t: Translate,
): string {
  if (game.kind === "custom") return t("queue.short.custom");
  // A game against bots is not matchmade, which 匹配 would claim: the catalog names its queue.
  if (game.kind === "bots")
    return catalog?.queues.get(game.queueId)?.name || t("common.unknownQueue");
  if (game.queueId === SOLO) return t("queue.short.solo");
  if (game.queueId === FLEX) return t("queue.short.flex");
  switch (game.gameMode.toUpperCase()) {
    case "CLASSIC":
    case "SWIFTPLAY":
      return catalog?.queues.get(game.queueId)?.ranked
        ? (catalog.queues.get(game.queueId)?.name ?? game.gameMode)
        : t("queue.short.normal");
    case "ARAM":
      return t("queue.short.aram");
    case "KIWI":
      return t("queue.short.hextech");
    case "CHERRY":
      return t("queue.short.arena");
    default:
      return catalog?.queues.get(game.queueId)?.name || game.gameMode;
  }
}
