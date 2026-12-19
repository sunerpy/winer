// 玩家标记 on the 对局 page: one line over champ select and the game naming the players the user
// marked who are in it, as the alert names them (`ChampSelectView.marked`, `GameView.marked`): their
// place, name, mark and the note's start. It only repeats what the user wrote: no advice, no
// verdict. Closed, it stays away for the rest of that game. Elsewhere in the window the alert is a
// toast (`shell/notices.ts`).
import { riotId, type MarkedPlayer, type Seat } from "@winer/shared";
import { Bookmark, ChevronRight, X } from "lucide-react";

import { MarkChip } from "../../game/notes";
import type { Translate } from "../../lib/i18n";
import { useT } from "../../lib/i18n";
import { useCatalog, useStore } from "../../lib/store";
import { useObservable } from "../../lib/observable";
import { useShell } from "../../shell/navigation";
import { IconButton } from "../../ui";

/** The alert's words for `players`: the user's team, the other one, or both. */
export function markedTitle(players: readonly MarkedPlayer[], t: Translate): string {
  const allies = players.filter((player) => player.ally).length;
  const enemies = players.length - allies;
  const n = players.length;
  if (enemies === 0) return t("marks.notice.alert", { n });
  if (allies === 0) return t("marks.notice.enemies", { n });
  return t("marks.notice.both", { n, allies, enemies });
}

/** Whether a seat is one the alert names (the banner's, the stripe's). */
export function isMarked(seat: Seat, marked: readonly MarkedPlayer[]): boolean {
  return seat.puuid !== null && marked.some((player) => player.puuid === seat.puuid);
}

export function MarkedBanner({
  gameId,
  marked,
}: {
  gameId: number;
  marked: readonly MarkedPlayer[];
}) {
  const t = useT();
  const store = useStore();
  const catalog = useCatalog();
  const { navigate } = useShell();
  const closed = useObservable(store.marksBannerClosed);
  if (marked.length === 0 || closed === gameId) return null;
  return (
    <section
      aria-label={t("marks.banner")}
      data-marks-banner=""
      className="flex items-start gap-2.5 rounded-10 bg-surface py-2.5 pr-2 pl-3.5 shadow-[inset_3px_0_0_0_var(--info)] hairline"
    >
      <Bookmark size={16} strokeWidth={2} aria-hidden className="mt-0.5 shrink-0 text-info" />
      <div className="min-w-0 flex-1">
        <p className="text-[13px] font-medium text-fg">{markedTitle(marked, t)}</p>
        <ul className="mt-1 flex flex-wrap gap-x-[18px] gap-y-1 text-[12.5px]">
          {marked.map((player) => (
            <li key={player.puuid} className="inline-flex min-w-0 items-center gap-1.5">
              <span className="mono text-[11px] text-fg-subtle">
                {t(player.ally ? "marks.banner.ally" : "marks.banner.enemy", { n: player.place })}
              </span>
              <span className="text-fg">
                {riotId(player.name) ||
                  catalog?.champions.get(player.championId)?.shortName ||
                  t("note.unknown")}
              </span>
              <MarkChip tag={player.tag} />
              {player.text && (
                <span title={player.text} className="max-w-[210px] truncate text-fg-muted">
                  {player.text}
                </span>
              )}
            </li>
          ))}
        </ul>
      </div>
      <button
        type="button"
        onClick={() => navigate({ page: "marks" })}
        className="mt-0.5 inline-flex shrink-0 items-center gap-0.5 text-[12px] font-medium text-accent-text hover:brightness-110"
      >
        {t("marks.banner.manage")}
        <ChevronRight size={12} strokeWidth={2} aria-hidden />
      </button>
      <IconButton
        icon={X}
        size={24}
        label={t("marks.banner.close")}
        onClick={() => store.marksBannerClosed.set(gameId)}
      />
    </section>
  );
}
