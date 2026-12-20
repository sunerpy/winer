// 能力评价 (DESIGN.md › Ability card): one player's newest games of one tab on seven axes, the
// games of one role against winer's own sample of that role in the tab. The Overview shows the
// signed-in player's, the History page the player shown there. A tab reads its games when it is
// chosen, so each has its own loading state and its own failure with 重试; it opens on the role
// played most there, and a role chip draws another. The core reads the games and works out every
// figure (crates/core/src/ability.rs).
import {
  percent,
  type AbilityAxis,
  type AbilityKey,
  type AbilityMode,
  type AbilityView,
  type DamageMix,
  type Role,
} from "@winer/shared";
import { ChevronRight } from "lucide-react";
import { useEffect, useState } from "react";

import { Radar } from "../../game/Radar";
import {
  ABILITY_MODES,
  AXIS_NAME,
  MODE_NAME,
  NEUTRAL_AXES,
  ROLE_NAME,
  ROLE_ORDER,
  TABLE_ROWS,
  trend,
} from "../../lib/ability";
import { errorCode } from "../../lib/backend";
import { cx } from "../../lib/cx";
import { type Translate, useLanguage, useT } from "../../lib/i18n";
import { type Catalog, useCatalog, useLive, useStore } from "../../lib/store";
import { useAsync } from "../../lib/useAsync";
import {
  Button,
  Dialog,
  EmptyState,
  ErrorNote,
  Panel,
  Segmented,
  Skeleton,
  onRadioKeys,
} from "../../ui";
import { historyFailure } from "../history/failure";
import { regionArgs, regionName } from "../history/regions";

/** A view's place among those the card has read: the read it belongs to (`readOf`), its tab and
 *  the role asked for (none: the one the core opened the tab on). */
function keyOf(read: string, mode: AbilityMode | null, role: Role | null): string {
  return `${read}|${mode ?? ""}|${role ?? ""}`;
}

/** Each catalog the window has had, numbered as it came. */
const catalogs = new WeakMap<Catalog, number>();
let catalogCount = 0;

/** The read a view belongs to: the refresh it was read after and the catalog it was read with. A
 *  client starting up may list no champions and no items at first, which tells no role; the
 *  catalog read again after it is another read, so the card is read again. */
function readOf(refresh: number, catalog: Catalog): string {
  let number = catalogs.get(catalog);
  if (number === undefined) {
    number = ++catalogCount;
    catalogs.set(catalog, number);
  }
  return `${refresh}.${number}`;
}

/** The chips: every role, each with the tab's count of it once a view has come. A role without a
 *  game cannot be chosen, unless it is the one drawn (as the history's filter pills). */
function RoleChips({
  view,
  role,
  onRole,
}: {
  view: AbilityView | undefined;
  role: Role | null;
  onRole: (role: Role) => void;
}) {
  const t = useT();
  const counts = new Map<Role, number>(
    view?.roles.map((entry) => [entry.role, entry.games] as const),
  );
  const chips = ROLE_ORDER.map((each) => ({
    value: each,
    label: t(ROLE_NAME[each]),
    count: view ? (counts.get(each) ?? 0) : null,
  }));
  const open = (chip: (typeof chips)[number]) => chip.value === role || (chip.count ?? 0) > 0;
  // The group's tab stop: the chip drawn, else the first that can be chosen.
  const stop = role ?? chips.find(open)?.value ?? null;
  return (
    <div
      role="radiogroup"
      aria-label={t("ability.roles")}
      onKeyDown={(event) =>
        onRadioKeys(
          event,
          chips.filter(open).map((chip) => chip.value),
          role,
          onRole,
        )
      }
      className="flex flex-wrap items-center gap-1.5"
    >
      {chips.map((chip) => {
        const selected = chip.value === role;
        return (
          <button
            key={chip.value}
            type="button"
            role="radio"
            data-value={chip.value}
            aria-checked={selected}
            aria-label={
              chip.count === null
                ? chip.label
                : t("ability.chip", { role: chip.label, n: chip.count })
            }
            tabIndex={chip.value === stop ? 0 : -1}
            disabled={!open(chip)}
            onClick={() => onRole(chip.value)}
            className={cx(
              "inline-flex h-6 items-center gap-1 rounded-pill px-2.5 text-[12px] whitespace-nowrap transition-colors duration-150 hairline disabled:opacity-40",
              selected
                ? "bg-accent-soft font-medium text-accent-text"
                : "text-fg-muted hover:text-fg",
            )}
          >
            {chip.label}
            {chip.count !== null && (
              <span
                className={cx("mono text-[11px]", selected ? "text-accent-text" : "text-fg-subtle")}
              >
                {chip.count}
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}

/** A figure in the reader's numbers, to `digits` decimals. */
function figure(value: number, digits: number, language: string): string {
  return value.toLocaleString(language, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
}

/** The table: the player's figure, with ↑ or ↓ where it is better or worse than the sample's (not
 *  on the two axes of how one plays), beside the sample's. */
function Figures({
  axes,
  who,
  className,
}: {
  axes: readonly AbilityAxis[];
  who: string;
  className?: string;
}) {
  const t = useT();
  const language = useLanguage();
  return (
    <table className={cx("text-[12px]", className)}>
      <caption className="sr-only">{t("ability.tableCaption", { who })}</caption>
      <thead>
        <tr className="text-[11px] text-fg-subtle">
          <th scope="col" className="pr-3 pb-1 text-left font-normal">
            {t("ability.perMinute")}
          </th>
          <th scope="col" className="pr-2 pb-1 text-right font-normal">
            {who}
          </th>
          <th scope="col" className="pb-1 text-right font-normal">
            {t("ability.average")}
          </th>
        </tr>
      </thead>
      <tbody>
        {TABLE_ROWS.map((row) => {
          const axis = axes.find((entry) => entry.key === row.key);
          if (!axis) return null;
          const direction = NEUTRAL_AXES.has(row.key)
            ? null
            : trend(axis.figure, axis.averageFigure, row.fewerIsBetter);
          const written = (value: number) =>
            row.share ? percent(value) : figure(value, row.digits, language);
          return (
            <tr key={row.key}>
              <th scope="row" className="py-[3px] pr-3 text-left font-normal text-fg-muted">
                {t(row.label)}
              </th>
              <td className="mono py-[3px] pr-2 text-right whitespace-nowrap text-fg">
                {written(axis.figure)}
                <span className="inline-block w-3 text-center">
                  {direction === "better" && (
                    <>
                      <span aria-hidden className="text-win">
                        ↑
                      </span>
                      <span className="sr-only">{t("ability.better")}</span>
                    </>
                  )}
                  {direction === "worse" && (
                    <>
                      <span aria-hidden className="text-loss">
                        ↓
                      </span>
                      <span className="sr-only">{t("ability.worse")}</span>
                    </>
                  )}
                </span>
              </td>
              <td className="mono py-[3px] text-right whitespace-nowrap text-fg-subtle">
                {written(axis.averageFigure)}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

/** What hovering an axis' label says: the figures both places come from. */
function hint(axis: AbilityAxis, t: Translate, language: string): string {
  const number = (value: number, digits: number) => figure(value, digits, language);
  const words = (key: AbilityKey, digits: number) => ({
    axis: t(AXIS_NAME[key]),
    value: number(axis.figure, digits),
    average: number(axis.averageFigure, digits),
  });
  switch (axis.key) {
    case "defense":
      return t("ability.hint.defense", {
        value: percent(axis.figure),
        average: percent(axis.averageFigure),
      });
    case "control":
      return t("ability.hint.control", words(axis.key, 2));
    case "survival":
      return t("ability.hint.deaths", words(axis.key, 2));
    case "damage":
    case "gold":
      return t("ability.hint.perMinute", words(axis.key, 0));
    case "kills":
    case "assists":
      return t("ability.hint.perMinute", words(axis.key, 2));
  }
}

const mixWords = (mix: DamageMix) => ({
  physical: percent(mix.physical),
  magic: percent(mix.magic),
  true: percent(mix.true),
});

/** 伤害构成: the role's games' damage to champions by type as one bar, the shares written out,
 *  and the sample's own under it. */
function Mix({
  mix,
  average,
  className,
}: {
  mix: DamageMix;
  average: DamageMix | null;
  className?: string;
}) {
  const t = useT();
  const parts: [keyof DamageMix, string][] = [
    ["physical", "bg-damage-physical"],
    ["magic", "bg-damage-magic"],
    ["true", "bg-damage-true"],
  ];
  return (
    <div className={cx("flex w-[210px] max-w-full flex-col gap-1", className)}>
      <p className="text-[11px] text-fg-subtle">{t("ability.mix")}</p>
      <div aria-hidden className="flex h-2 w-full overflow-hidden rounded-pill bg-inset2">
        {parts.map(([part, tone]) => (
          <span key={part} className={tone} style={{ width: `${mix[part] * 100}%` }} />
        ))}
      </div>
      <p className="text-[11px] text-fg-muted">{t("ability.mixLine", mixWords(mix))}</p>
      {average && (
        <p className="text-[11px] text-fg-subtle">{t("ability.mixAverage", mixWords(average))}</p>
      )}
    </div>
  );
}

/** The card's words for whose games and which sample: 我 or 他, the role, the tab. */
function scopeWords(view: AbilityView, isMe: boolean, t: Translate) {
  const mode = t(MODE_NAME[view.mode]);
  const role = view.role ? t(ROLE_NAME[view.role]) : "";
  return {
    who: isMe ? t("ability.me") : t("ability.them"),
    mode,
    role,
    average: `${mode} · ${role}`,
  };
}

/** The radar with its legend, the table and the mix, then the sample's footnote, in one grid. By
 *  the card's width: stacked below 600px; from 600px the table over the mix beside the radar, the
 *  footnote under a hairline across the card; from 880px three columns 48px apart, the third taking
 *  the rest of the width with the mix over the footnote, so a full-width card keeps no empty
 *  block at its right. */
function Drawn({
  view,
  isMe,
  compact = false,
}: {
  view: AbilityView;
  isMe: boolean;
  compact?: boolean;
}) {
  const t = useT();
  const language = useLanguage();
  const words = scopeWords(view, isMe, t);
  const axes = view.axes.map((axis) => ({
    label: t(AXIS_NAME[axis.key]),
    value: axis.value,
    average: axis.average,
    hint: hint(axis, t, language),
    neutral: NEUTRAL_AXES.has(axis.key),
  }));
  const values = axes
    .map((axis) =>
      t("ability.radarValue", {
        axis: axis.label,
        value: Math.round(axis.value),
        average: Math.round(axis.average),
        hint: axis.hint,
      }),
    )
    .join(t("history.rowJoin"));
  const chart = (
    <div
      className={cx(
        "flex w-full max-w-[390px] flex-col items-center gap-1",
        !compact && "@[600px]:row-start-1 @[600px]:row-end-3 @[600px]:self-center",
      )}
    >
      <Radar
        axes={axes}
        label={t("ability.radar", { scope: `${words.mode} · ${words.role}`, values })}
      />
      <div className="flex flex-wrap justify-center gap-x-4 gap-y-1 text-[12px] text-fg-muted">
        <span className="flex items-center gap-1.5">
          <span
            aria-hidden
            className="h-2 w-[18px] rounded-pill border border-accent bg-accent/55"
          />
          {t("ability.legendWho", { who: words.who, scope: words.role, n: view.games })}
        </span>
        <span className="flex items-center gap-1.5">
          <span
            aria-hidden
            className="h-2 w-[18px] rounded-pill border border-dashed border-fg-subtle"
          />
          {compact ? t("ability.average") : t("ability.legendAverage", { scope: words.average })}
        </span>
      </div>
    </div>
  );
  if (compact) return chart;
  const sample = view.sample;
  const mixed = view.damageMix !== null;
  return (
    <div className="grid justify-items-center gap-4 @[600px]:grid-cols-[minmax(0,390px)_auto] @[600px]:justify-stretch @[600px]:justify-items-start @[600px]:gap-x-6 @[880px]:grid-cols-[minmax(0,390px)_auto_minmax(0,1fr)] @[880px]:gap-x-12">
      {chart}
      {/* Beside the radar from 600px, over the mix; its own column from 880px. */}
      <Figures
        axes={view.axes}
        who={words.who}
        className={cx(
          "@[600px]:col-start-2 @[600px]:row-start-1",
          mixed ? "@[600px]:self-end" : "@[600px]:row-end-3 @[600px]:self-center",
          "@[880px]:row-end-3 @[880px]:self-center",
        )}
      />
      {view.damageMix && (
        <Mix
          mix={view.damageMix}
          average={view.averageMix}
          className="@[600px]:col-start-2 @[600px]:row-start-2 @[600px]:self-start @[880px]:col-start-3 @[880px]:row-start-1 @[880px]:self-end"
        />
      )}
      {sample && (
        <p
          className={cx(
            // Its line's width is the card's, never a part of the columns': spanning them, it would
            // widen the table's `auto` column and narrow the radar's.
            "col-span-full w-full border-t border-border pt-2 text-[11px] leading-4 text-fg-subtle [contain:inline-size]",
            // The third column's second part from 880px, under the mix (or beside the table alone).
            "@[880px]:col-start-3 @[880px]:col-end-4 @[880px]:border-t-0 @[880px]:pt-0",
            mixed
              ? "@[880px]:row-start-2 @[880px]:self-start"
              : "@[880px]:row-start-1 @[880px]:row-end-3 @[880px]:self-center",
          )}
        >
          {t("ability.footnote", {
            platform: sample.platform ? regionName(t, sample.platform) : "—",
            date: sample.date,
            games: sample.games.toLocaleString(language),
            mode: words.mode,
            players: sample.players.toLocaleString(language),
            min: view.minGames,
            window: view.window,
          })}
        </p>
      )}
    </div>
  );
}

/** What stands in for the radar while its games are read. */
function Loading({ label, chartOnly }: { label: string; chartOnly: boolean }) {
  return (
    <div aria-busy className="flex flex-col items-center gap-4 @[600px]:flex-row">
      <span className="sr-only" role="status">
        {label}
      </span>
      <Skeleton
        className={cx(chartOnly ? "size-[165px]" : "size-[240px]", "shrink-0 rounded-full!")}
      />
      {!chartOnly && (
        <div className="flex w-full max-w-[260px] flex-col gap-2">
          {[0, 1, 2, 3, 4, 5].map((row) => (
            <Skeleton key={row} className="h-3.5 w-full" />
          ))}
          <Skeleton className="mt-2 h-2 w-[210px]" />
        </div>
      )}
    </div>
  );
}

/** When the games came but draw no radar: none of the tab, no role to read, too few of the role,
 *  no sample. */
function Undrawn({ view }: { view: AbilityView }) {
  const t = useT();
  const mode = t(MODE_NAME[view.mode]);
  if (view.total === 0)
    return (
      <EmptyState compact title={t("ability.noGames", { mode })}>
        {t("ability.noGamesHint")}
      </EmptyState>
    );
  if (!view.role) return <EmptyState compact title={t("ability.noRole")} />;
  if (view.games < view.minGames)
    return (
      <EmptyState
        compact
        title={t("ability.tooFew", {
          scope: t(ROLE_NAME[view.role]),
          n: view.games,
          min: view.minGames,
        })}
      />
    );
  return <EmptyState compact title={t("ability.noSample")} />;
}

export function AbilityCard({
  puuid,
  platformId,
  isMe,
  refreshKey = 0,
  compact = false,
  className,
  spot,
}: {
  /** The player; none yet while the signed-in one is being read, which shows the card loading. */
  puuid: string | undefined;
  /** Another region than the connected one, as the History page names it. */
  platformId?: string;
  /** The signed-in player's own card says 我, another player's 他. */
  isMe: boolean;
  /** Changes when the player's games are asked for again (刷新战绩): the card reads them again. */
  refreshKey?: number;
  /** Overview: lead with the radar; keep filters and the comparison in one dialog. */
  compact?: boolean;
  className?: string;
  /** Where 新功能介绍's 去看看 lights the card up. */
  spot?: string;
}) {
  const t = useT();
  const store = useStore();
  const [details, setDetails] = useState(false);
  const catalog = useCatalog();
  // It reads the server a mode at a time: what the history cache keeps is not enough for it.
  const connected = useLive((snapshot) => snapshot.connection.status === "connected");
  // `null` until the core has opened the card on the tab of the player's newest game.
  const [mode, setMode] = useState<AbilityMode | null>(null);
  // `null` for the role the core opens a tab on: the one played most there.
  const [role, setRole] = useState<Role | null>(null);
  // Every view read since the last refresh, so a tab or a chip gone back to draws at once.
  const [kept] = useState(() => new Map<string, AbilityView>());
  // The view drawn last: kept, faded, while another role of the same tab is read.
  const [shown, setShown] = useState<AbilityView | null>(null);
  // Until the catalog has come, the card waits: without it no game has a role.
  const read = catalog ? readOf(refreshKey, catalog) : null;
  const cached = mode === null || read === null ? undefined : kept.get(keyOf(read, mode, role));
  const request = useAsync(
    () =>
      store.backend
        .call("get_ability", {
          puuid: puuid ?? "",
          mode,
          role,
          ...regionArgs(platformId),
        })
        .then((view) => ({ read, view })),
    [store, puuid, platformId, mode, role, read],
    connected && puuid !== undefined && read !== null && cached === undefined,
  );
  // A late answer for another read, tab or chip than the one now is not this one's: one read
  // before the catalog came again is not kept as one read after.
  const data = request.data;
  const answered =
    data &&
    data.read === read &&
    (mode === null || data.view.mode === mode) &&
    (role === null || data.view.role === role)
      ? data.view
      : undefined;
  const view = cached ?? answered;
  // The tab shown: the one chosen, else the one the core opened the card on.
  const tab = mode ?? view?.mode ?? null;
  useEffect(() => {
    if (!answered || read === null) return;
    for (const key of kept.keys()) if (!key.startsWith(`${read}|`)) kept.delete(key);
    kept.set(keyOf(read, answered.mode, answered.role), answered);
    // What the tab opens on, for the next time it is chosen.
    if (role === null) kept.set(keyOf(read, answered.mode, null), answered);
    if (mode === null) setMode(answered.mode);
  }, [answered, kept, read, mode, role]);
  useEffect(() => {
    if (view) setShown(view);
  }, [view]);
  // The tab's last view: its chips and its count stay while another of its roles is read, or has
  // failed to be.
  const last = view ?? (shown?.mode === tab ? shown : undefined);
  const faded = view === undefined && request.loading ? last : undefined;
  const drawn = view ?? faded;
  const failed = view === undefined && !request.loading && request.error !== undefined;
  // The region has no server to read from: asking again will not help.
  const unsupported = failed && errorCode(request.error) === "unsupported";
  // The chip drawn: the one chosen, else the one the core opened the tab on.
  const chip = role ?? last?.role ?? null;

  const chooseMode = (next: AbilityMode) => {
    if (next === tab) return;
    setMode(next);
    setRole(null);
  };
  const modeName = tab ? t(MODE_NAME[tab]) : null;
  const readout = (chartOnly: boolean) =>
    !connected && !drawn ? (
      <EmptyState compact title={t("ability.offline")}>
        {t("ability.offlineHint")}
      </EmptyState>
    ) : unsupported ? (
      <EmptyState compact title={t("ability.noServer")}>
        {t("ability.noServerHint")}
      </EmptyState>
    ) : failed ? (
      <ErrorNote
        {...historyFailure(request.error, t, t("ability.loadFailed"))}
        retryLabel={t("common.retry")}
        onRetry={request.reload}
      />
    ) : drawn ? (
      <div
        aria-busy={faded ? true : undefined}
        className={cx("transition-opacity duration-150", faded && "opacity-60")}
      >
        {drawn.axes.length > 0 ? (
          <Drawn view={drawn} isMe={isMe} compact={chartOnly} />
        ) : (
          <Undrawn view={drawn} />
        )}
      </div>
    ) : (
      <Loading
        chartOnly={chartOnly}
        label={modeName ? t("ability.loading", { mode: modeName }) : t("common.loading")}
      />
    );
  const title = last
    ? t("ability.scope", { n: last.total, mode: t(MODE_NAME[last.mode]) })
    : undefined;
  const full = (
    <div className="@container flex flex-col gap-3">
      <div className="flex flex-col items-start gap-2">
        <Segmented<AbilityMode>
          size="sm"
          label={t("ability.modes")}
          value={tab}
          onChange={chooseMode}
          options={ABILITY_MODES.map((each) => ({ value: each, label: t(MODE_NAME[each]) }))}
        />
        <RoleChips view={last} role={chip} onRole={setRole} />
      </div>
      {readout(false)}
    </div>
  );
  return (
    <Panel
      eyebrow={t("ability.title")}
      title={compact ? undefined : title}
      className={className}
      data-spot={spot}
      right={
        compact ? (
          <Button
            size="sm"
            variant="link"
            aria-haspopup="dialog"
            aria-label={t("overview.abilityMore")}
            title={t("overview.abilityMore")}
            onClick={() => setDetails(true)}
          >
            <span className="truncate">{title ?? modeName ?? t("overview.abilityMore")}</span>
            <ChevronRight size={14} aria-hidden />
          </Button>
        ) : undefined
      }
    >
      {compact ? (
        <>
          <div className="overview-radar" aria-hidden={details || undefined}>
            {readout(true)}
          </div>
          <Dialog
            open={details}
            onClose={() => setDetails(false)}
            size="lg"
            title={t("ability.title")}
            aside={title}
            closeLabel={t("common.close")}
            dismissOnScrim
          >
            <div className="min-h-0 overflow-y-auto p-5">{full}</div>
          </Dialog>
        </>
      ) : (
        full
      )}
    </Panel>
  );
}
