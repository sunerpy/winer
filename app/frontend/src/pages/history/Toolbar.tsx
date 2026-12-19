// The History page's filter bar (DESIGN.md › History): one 28px row over both panes, 模式, 胜利 /
// 失败, MVP / SVP, 英雄, 更多 (时间, 高光, and two settings: 隐藏自定义对局 and the share card's
// defaults), the chips of what 更多 holds and 清除筛选; 对局 | 英雄 at the right. Each choice's count
// is what it would leave, the other groups as they are, over the games read; a choice that would
// leave nothing is disabled unless it is on.
import type { MatchSummary, Settings, ShareDefaults, ShareGameCard } from "@winer/shared";
import { ChevronDown, ListFilter, Search, X } from "lucide-react";
import { type ReactNode, useId, useMemo, useRef, useState } from "react";

import { ChampionIcon } from "../../game/icons";
import { WinRate } from "../../game/stats";
import { errorMessage } from "../../lib/backend";
import { cx } from "../../lib/cx";
import { useT } from "../../lib/i18n";
import { useCatalog, useSettings, useStore } from "../../lib/store";
import { Badge, Button, IconButton, Input, Popover, Segmented, Toggle, toast } from "../../ui";
import {
  AWARDS,
  type Filters,
  HIGHLIGHTS,
  type Highlight,
  MODES,
  NO_FILTERS,
  RESULTS,
  type Scope,
  TIMES,
  type TimeFilter,
  awardTest,
  awardWord,
  championOf,
  countFor,
  highlightTest,
  highlightWord,
  matcher,
  modeTest,
  modeWord,
  moreCount,
  narrowed,
  resultTest,
  resultWord,
  since,
  timeTest,
  timeWord,
} from "./filters";

/** 对局 (the list beside the game), 英雄 (the champion table) or 能力 (the ability card). */
export type View = "games" | "champions" | "ability";

/** A pill toggle, drawn as 自动化's mode pills are. */
function Pill({
  on,
  count,
  title,
  strong = false,
  locked = false,
  onClick,
  children,
}: {
  on: boolean;
  count: number;
  title: string;
  /** MVP and SVP: bold, spaced capitals. */
  strong?: boolean;
  /** Off for the moment whatever it would leave: the champion view, a client's copy. */
  locked?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-pressed={on}
      title={title}
      onClick={onClick}
      disabled={locked || (!on && count === 0)}
      className={cx(
        "h-6 rounded-pill px-2.5 text-[11.5px] whitespace-nowrap transition-colors duration-150 hairline disabled:opacity-40",
        strong && "font-semibold tracking-wide",
        on ? "bg-accent-soft font-medium text-accent-text" : "text-fg-subtle hover:text-fg",
      )}
    >
      {children}
    </button>
  );
}

function toggled<T>(list: readonly T[], value: T): T[] {
  return list.includes(value) ? list.filter((entry) => entry !== value) : [...list, value];
}

/** 英雄: only the champions played in the games the other filters leave, the most played first,
 *  then the most recent; the one chosen is always listed. */
function ChampionFilter({
  games,
  filters,
  scope,
  locked,
  onFilters,
}: {
  games: readonly MatchSummary[];
  filters: Filters;
  scope: Scope;
  locked: string | null;
  onFilters: (next: Filters) => void;
}) {
  const t = useT();
  const catalog = useCatalog();
  const anchor = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const picked = filters.champion;
  const rows = useMemo(() => {
    const rest = matcher(filters, scope, "champion");
    const counts = new Map<number, { games: number; wins: number; last: number }>();
    for (const game of games) {
      if (game.line.remake || !rest(game)) continue;
      const id = championOf(game.line.championId);
      const row = counts.get(id) ?? { games: 0, wins: 0, last: 0 };
      row.games += 1;
      if (game.line.win) row.wins += 1;
      row.last = Math.max(row.last, game.startedAt);
      counts.set(id, row);
    }
    if (picked !== null && !counts.has(picked)) counts.set(picked, { games: 0, wins: 0, last: 0 });
    return [...counts.entries()].sort((a, b) => b[1].games - a[1].games || b[1].last - a[1].last);
  }, [games, filters, scope, picked]);
  const needle = query.trim().toLowerCase();
  const found = rows.filter(([id]) => {
    if (!needle) return true;
    const champion = catalog?.champions.get(id);
    return [champion?.name, champion?.shortName, champion?.alias].some((name) =>
      name?.toLowerCase().includes(needle),
    );
  });
  const name = picked !== null ? (catalog?.champions.get(picked)?.shortName ?? `#${picked}`) : null;
  return (
    <div ref={anchor} className="flex items-center">
      <Button
        size="sm"
        variant="outline"
        aria-haspopup="dialog"
        aria-expanded={open}
        disabled={!catalog || locked !== null}
        title={locked ?? undefined}
        onClick={() => setOpen((value) => !value)}
        className={cx(
          picked !== null &&
            "rounded-r-none border-accent/45! bg-accent-soft! pl-1 text-accent-text",
        )}
      >
        {picked !== null && <ChampionIcon id={picked} size={18} className="rounded-full!" />}
        {name ?? t("history.filter.champion")}
        <ChevronDown size={12} strokeWidth={2} aria-hidden />
      </Button>
      {picked !== null && (
        <IconButton
          icon={X}
          label={t("history.filter.championClear")}
          disabled={locked !== null}
          onClick={() => onFilters({ ...filters, champion: null })}
          className="rounded-l-none border border-l-0 border-accent/45 bg-accent-soft text-accent-text!"
        />
      )}
      <Popover
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
        placement="bottom-start"
        className="w-[320px]"
        label={t("history.filter.championLabel")}
      >
        <div className="flex flex-col gap-2 p-1">
          <Input
            icon={Search}
            // A popover of one field: typing is why it was opened.
            // eslint-disable-next-line jsx-a11y/no-autofocus
            autoFocus
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder={t("history.filter.championSearch")}
            aria-label={t("history.filter.championSearch")}
          />
          <p className="px-1 text-[11px] text-fg-subtle">
            {t("history.filter.championPlayed", {
              games: games.length,
              n: rows.filter(([, row]) => row.games > 0).length,
            })}
          </p>
          <ul
            role="listbox"
            aria-label={t("history.filter.champion")}
            className="flex max-h-[320px] flex-col gap-0.5 overflow-y-auto"
          >
            {found.map(([id, row]) => (
              <li key={id} className="flex">
                <button
                  type="button"
                  role="option"
                  aria-selected={picked === id}
                  onClick={() => {
                    onFilters({ ...filters, champion: picked === id ? null : id });
                    setOpen(false);
                  }}
                  className={cx(
                    "grid h-8 w-full grid-cols-[24px_minmax(0,1fr)_auto_44px] items-center gap-2 rounded-6 px-1.5 text-left transition-colors duration-150",
                    picked === id ? "bg-accent-soft text-accent-text" : "text-fg hover-wash",
                  )}
                >
                  <ChampionIcon id={id} size={24} />
                  <span className="truncate text-[13px]">
                    {catalog?.champions.get(id)?.shortName ?? `#${id}`}
                  </span>
                  <span className="mono text-right text-[11px] text-fg-muted">
                    {t("common.games", { n: row.games })}
                  </span>
                  <WinRate wins={row.wins} games={row.games} className="text-right text-[11px]" />
                </button>
              </li>
            ))}
            {found.length === 0 && (
              <li className="px-2 py-3 text-[12px] text-fg-subtle">
                {t("history.filter.championMissing")}
              </li>
            )}
          </ul>
        </div>
      </Popover>
    </div>
  );
}

/** 更多 › 分享图: where the share dialog starts each time it opens; a switch there changes that
 *  share only. Kept in the settings, as 隐藏自定义对局 is: 清除筛选 leaves them alone. */
function ShareDefaultsSection() {
  const t = useT();
  const store = useStore();
  const share = useSettings().history.share;
  const ownName = useId();
  const otherNames = useId();
  const set = (change: Partial<ShareDefaults>) =>
    void store
      .updateSettings((settings: Settings) => ({
        ...settings,
        history: { ...settings.history, share: { ...settings.history.share, ...change } },
      }))
      .catch((error: unknown) => toast(errorMessage(error), "danger"));
  return (
    <section className="flex flex-col gap-1.5 border-t border-border pt-3">
      <h3 className="eyebrow">{t("settings.share")}</h3>
      <span
        data-setting="general.share.ownName"
        className="-mx-1 flex items-center gap-2 rounded-6 px-1 text-[12.5px] text-fg"
      >
        <Toggle
          id={ownName}
          describedBy={`${ownName}-hint`}
          checked={share.ownName}
          onChange={(next) => set({ ownName: next })}
        />
        <label htmlFor={ownName} className="cursor-pointer">
          {t("settings.share.ownName")}
        </label>
      </span>
      <p id={`${ownName}-hint`} className="text-[11px] text-fg-subtle">
        {t("settings.share.ownNameHint")}
      </p>
      <span
        data-setting="general.share.otherNames"
        className="-mx-1 flex items-center gap-2 rounded-6 px-1 text-[12.5px] text-fg"
      >
        <Toggle
          id={otherNames}
          describedBy={`${otherNames}-hint`}
          checked={share.otherNames}
          onChange={(next) => set({ otherNames: next })}
        />
        <label htmlFor={otherNames} className="cursor-pointer">
          {t("settings.share.otherNames")}
        </label>
      </span>
      <p id={`${otherNames}-hint`} className="text-[11px] text-fg-subtle">
        {t("settings.share.otherNamesHint")}
      </p>
      <span
        data-setting="general.share.card"
        className="-mx-1 flex items-center gap-2 rounded-6 px-1 text-[12.5px] text-fg"
      >
        <span className="min-w-0 flex-1">{t("settings.share.card")}</span>
        <Segmented<ShareGameCard>
          size="sm"
          label={t("settings.share.card")}
          value={share.card}
          onChange={(card) => set({ card })}
          options={[
            { value: "personal", label: t("share.card.personal") },
            { value: "full", label: t("share.card.full") },
          ]}
        />
      </span>
      <p className="text-[11px] text-fg-subtle">{t("settings.share.cardHint")}</p>
    </section>
  );
}

/** 更多: 时间, 高光, and the two settings kept here (the custom games, the share card's defaults),
 *  which 清除筛选 leaves alone. Open while `open`: a jump to one of its rows opens it too. */
function MoreFilters({
  games,
  filters,
  scope,
  hidden,
  locked,
  open,
  onOpen,
  onFilters,
  onHideCustom,
}: {
  games: readonly MatchSummary[];
  filters: Filters;
  scope: Scope;
  hidden: number;
  locked: string | null;
  open: boolean;
  onOpen: (open: boolean) => void;
  onFilters: (next: Filters) => void;
  onHideCustom: (next: boolean) => void;
}) {
  const t = useT();
  const anchor = useRef<HTMLDivElement>(null);
  const toggle = useId();
  const count = moreCount(filters);
  const start = (time: TimeFilter, n: number) => {
    if (time === "today") return t("history.filter.todaySince", { n });
    const day = new Date(since(time, scope.now));
    return t("history.filter.weekSince", {
      date: t("history.filter.date", { m: day.getMonth() + 1, d: day.getDate() }),
      n,
    });
  };
  return (
    <div ref={anchor} className="rounded-6">
      <Button
        size="sm"
        variant="outline"
        icon={ListFilter}
        aria-label={t("history.filter.moreLabel")}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => onOpen(!open)}
      >
        {t("history.filter.more")}
        {count > 0 && (
          <Badge tone="accent" className="mono h-4 px-1 text-[10.5px]">
            {count}
          </Badge>
        )}
      </Button>
      <Popover
        open={open}
        onClose={() => onOpen(false)}
        anchor={anchor}
        placement="bottom-start"
        className="max-h-[min(560px,calc(100vh-96px))] w-[320px] overflow-y-auto"
        label={t("history.filter.moreLabel")}
        focus
      >
        <div className="flex flex-col gap-3.5 p-2">
          <section className="flex flex-col gap-2">
            <h3 className="eyebrow">{t("history.filter.time")}</h3>
            <Segmented<TimeFilter>
              size="sm"
              label={t("history.filter.time")}
              value={filters.time}
              onChange={(time) => onFilters({ ...filters, time })}
              options={TIMES.map((time) => ({
                value: time,
                label: timeWord(time, t),
                title:
                  time === "all"
                    ? undefined
                    : start(
                        time,
                        countFor(games, filters, scope, "time", timeTest(time, scope.now)),
                      ),
              }))}
            />
          </section>
          <section className="flex flex-col gap-2">
            <h3 className="eyebrow">{t("history.filter.highlights")}</h3>
            <div className="flex flex-wrap gap-1" title={locked ?? undefined}>
              {HIGHLIGHTS.map((feat) => {
                const on = filters.highlights.includes(feat);
                const n = countFor(games, filters, scope, "highlights", highlightTest(feat));
                return (
                  <button
                    key={feat}
                    type="button"
                    aria-pressed={on}
                    disabled={locked !== null || (!on && n === 0)}
                    onClick={() =>
                      onFilters({
                        ...filters,
                        highlights: toggled<Highlight>(filters.highlights, feat),
                      })
                    }
                    className={cx(
                      "inline-flex h-6 items-center gap-1 rounded-pill px-2.5 text-[11.5px] transition-colors duration-150 hairline disabled:opacity-40",
                      on
                        ? "bg-accent-soft font-medium text-accent-text"
                        : "text-fg-muted hover:text-fg",
                    )}
                  >
                    {highlightWord(feat, t)}
                    <span
                      className={cx("mono text-[11px]", on ? "text-accent-text" : "text-fg-subtle")}
                    >
                      {n}
                    </span>
                  </button>
                );
              })}
            </div>
          </section>
          <section className="flex flex-col gap-1.5 border-t border-border pt-3">
            <h3 className="eyebrow">{t("history.filter.display")}</h3>
            <span
              data-setting="history.hideCustom"
              className="-mx-1 flex items-center gap-2 rounded-6 px-1 text-[12.5px] text-fg"
            >
              <Toggle id={toggle} checked={scope.hideCustom} onChange={onHideCustom} />
              <label htmlFor={toggle} className="cursor-pointer">
                {t("history.hideCustom")}
              </label>
              {hidden > 0 && (
                <span className="mono text-[11px] text-fg-subtle">
                  {t("history.hiddenCustom", { n: hidden })}
                </span>
              )}
            </span>
            <p className="text-[11px] text-fg-subtle">{t("history.filter.displayHint")}</p>
          </section>
          <ShareDefaultsSection />
        </div>
      </Popover>
    </div>
  );
}

export function Toolbar({
  games,
  filters,
  scope,
  hidden,
  noAwards,
  view,
  flow,
  more,
  onMore,
  onFilters,
  onHideCustom,
  onView,
}: {
  /** Every game read: the counts are over these. */
  games: readonly MatchSummary[];
  filters: Filters;
  scope: Scope;
  /** The custom games the setting hides from what the filters leave. */
  hidden: number;
  /** A client's copy with no awards: MVP and SVP cannot narrow it. */
  noAwards: boolean;
  view: View;
  /** One column: the bar may take two lines. */
  flow: boolean;
  /** 更多's popover is open. */
  more: boolean;
  onMore: (open: boolean) => void;
  onFilters: (next: Filters) => void;
  onHideCustom: (next: boolean) => void;
  onView: (view: View) => void;
}) {
  const t = useT();
  // The champion view sums by mode and time alone; the rest would not change it.
  const locked = view === "champions" ? t("history.filter.championView") : null;
  const chips = [
    ...(filters.time !== "all"
      ? [
          {
            key: "time",
            label: timeWord(filters.time, t),
            remove: () => onFilters({ ...filters, time: "all" }),
          },
        ]
      : []),
    ...filters.highlights.map((feat) => ({
      key: feat,
      label: highlightWord(feat, t),
      remove: () =>
        onFilters({ ...filters, highlights: filters.highlights.filter((entry) => entry !== feat) }),
    })),
  ];
  return (
    <div
      className={cx(
        "flex shrink-0 items-center justify-between",
        flow ? "flex-wrap gap-x-4 gap-y-2" : "h-7 gap-4",
      )}
    >
      {/* The ability card reads its own games by mode: none of the filters narrows it. */}
      {view === "ability" ? (
        <span />
      ) : (
        <div className={cx("flex min-w-0 items-center gap-2", flow && "flex-wrap")}>
          <Segmented
            size="sm"
            label={t("history.filter.mode")}
            value={filters.mode}
            onChange={(mode) => onFilters({ ...filters, mode })}
            options={MODES.map((mode) => {
              const n = countFor(games, filters, scope, "mode", modeTest(mode));
              return {
                value: mode,
                label: modeWord(mode, t),
                title: t("history.filter.count", { name: modeWord(mode, t), n }),
                disabled: mode !== "all" && n === 0 && filters.mode !== mode,
              };
            })}
          />
          <div
            role="group"
            aria-label={t("history.filter.result")}
            className="flex items-center gap-1"
          >
            {RESULTS.map((result) => {
              const n = countFor(games, filters, scope, "result", resultTest(result));
              return (
                <Pill
                  key={result}
                  on={filters.result === result}
                  count={n}
                  locked={locked !== null}
                  title={locked ?? t("history.filter.count", { name: resultWord(result, t), n })}
                  onClick={() =>
                    onFilters({ ...filters, result: filters.result === result ? null : result })
                  }
                >
                  {resultWord(result, t)}
                </Pill>
              );
            })}
          </div>
          <div
            role="group"
            aria-label={t("history.filter.award")}
            className="flex items-center gap-1"
          >
            {AWARDS.map((award) => {
              const n = countFor(games, filters, scope, "awards", awardTest(award));
              const why = locked ?? (noAwards ? t("history.filter.noAward") : null);
              return (
                <Pill
                  key={award}
                  strong
                  on={filters.awards.includes(award)}
                  count={n}
                  locked={why !== null}
                  title={
                    why ??
                    `${t(award === "mvp" ? "history.awardMvp" : "history.awardSvp")} · ${t("common.games", { n })}`
                  }
                  onClick={() => onFilters({ ...filters, awards: toggled(filters.awards, award) })}
                >
                  {awardWord(award)}
                </Pill>
              );
            })}
          </div>
          <ChampionFilter
            games={games}
            filters={filters}
            scope={scope}
            locked={locked}
            onFilters={onFilters}
          />
          <MoreFilters
            games={games}
            filters={filters}
            scope={scope}
            hidden={hidden}
            locked={locked}
            open={more}
            onOpen={onMore}
            onFilters={onFilters}
            onHideCustom={onHideCustom}
          />
          {chips.length > 0 && (
            <div className="hidden items-center gap-1 @[1100px]:flex">
              {chips.map((chip) => (
                <span
                  key={chip.key}
                  className="inline-flex h-6 items-center gap-0.5 rounded-pill bg-accent-soft pr-1 pl-2.5 text-[11.5px] text-accent-text"
                >
                  {chip.label}
                  <button
                    type="button"
                    aria-label={t("history.filter.remove", { name: chip.label })}
                    title={t("history.filter.remove", { name: chip.label })}
                    onClick={chip.remove}
                    className="grid size-4 place-items-center rounded-pill hover:bg-accent/20"
                  >
                    <X size={12} strokeWidth={2.25} aria-hidden />
                  </button>
                </span>
              ))}
            </div>
          )}
          {narrowed(filters) && (
            <Button size="sm" variant="link" onClick={() => onFilters(NO_FILTERS)}>
              {t("history.filter.clear")}
            </Button>
          )}
        </div>
      )}
      <Segmented<View>
        size="sm"
        label={t("history.view")}
        value={view}
        onChange={onView}
        options={[
          { value: "games", label: t("history.games") },
          { value: "champions", label: t("history.champions") },
          { value: "ability", label: t("history.ability") },
        ]}
      />
    </div>
  );
}
