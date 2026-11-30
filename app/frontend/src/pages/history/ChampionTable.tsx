// History › 英雄: each champion's games among those loaded, the most played first. The numbers are
// the list's own scope as far as it applies to champions: the mode, the time, custom games hidden
// or not, remakes left out. A row narrows the game list to its champion.
import { relativeTime } from "@winer/shared";

import { ChampionIcon } from "../../game/icons";
import { KdaValue, WinRate } from "../../game/stats";
import { cx } from "../../lib/cx";
import { useLanguage, useT } from "../../lib/i18n";
import { useCatalog } from "../../lib/store";
import type { ChampionRow } from "./records";

export function ChampionTable({
  rows,
  fill = false,
  onPick,
}: {
  rows: readonly ChampionRow[];
  /** Fill the pane it sits in and scroll inside it, the head staying put. */
  fill?: boolean;
  /** A row chosen: its champion's games. */
  onPick?: (championId: number) => void;
}) {
  const t = useT();
  const language = useLanguage();
  const catalog = useCatalog();
  const now = Date.now();
  const head =
    "sticky top-0 bg-surface px-2 py-1.5 text-left text-[11px] font-medium text-fg-subtle";
  const cell = "px-2 py-1.5";
  return (
    <div
      className={cx("overflow-x-auto", fill && "min-h-0 flex-1 overflow-y-auto overscroll-contain")}
    >
      <table className="w-full min-w-[560px] border-collapse text-[12.5px]">
        <caption className="sr-only">{t("history.champions")}</caption>
        <thead>
          <tr className="border-b border-border">
            <th scope="col" className={head}>
              {t("history.champ.champion")}
            </th>
            <th scope="col" className={head}>
              {t("history.champ.games")}
            </th>
            <th scope="col" className={head}>
              {t("history.champ.winRate")}
            </th>
            <th scope="col" className={head}>
              KDA
            </th>
            <th scope="col" className={head}>
              {t("history.champ.score")}
            </th>
            <th scope="col" className={head}>
              MVP / SVP
            </th>
            <th scope="col" className={head}>
              {t("history.champ.last")}
            </th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr
              key={row.championId}
              // The whole row answers a pointer; its name is the button for the keyboard.
              onClick={onPick && (() => onPick(row.championId))}
              className={cx(
                "border-b border-border last:border-b-0",
                onPick && "cursor-pointer hover-wash",
              )}
            >
              <th scope="row" className={`${cell} text-left font-medium text-fg`}>
                {onPick ? (
                  <button
                    type="button"
                    title={t("history.champ.pick")}
                    className="flex items-center gap-2 text-left hover:text-accent-text"
                  >
                    <ChampionIcon id={row.championId} size={24} />
                    {catalog?.champions.get(row.championId)?.name ?? `#${row.championId}`}
                  </button>
                ) : (
                  <span className="flex items-center gap-2">
                    <ChampionIcon id={row.championId} size={24} />
                    {catalog?.champions.get(row.championId)?.name ?? `#${row.championId}`}
                  </span>
                )}
              </th>
              <td className={`${cell} mono`}>{row.games}</td>
              <td className={cell}>
                <WinRate wins={row.wins} games={row.games} />
              </td>
              <td className={cell}>
                <KdaValue kills={row.kills} deaths={row.deaths} assists={row.assists} />
              </td>
              <td className={`${cell} mono`}>{row.score === null ? "—" : row.score.toFixed(1)}</td>
              <td className={`${cell} mono`}>
                {row.mvp} / {row.svp}
              </td>
              <td className={`${cell} text-fg-muted`}>{relativeTime(row.last, now, language)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
