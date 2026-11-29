// The History page's game column (DESIGN.md › History): a head with the range, or the one notice
// that matters now, export and 分享近期战绩 over one line of sums for what the filters leave; the
// page's 52px rows as a listbox; a compact pager and 每页. In one column the rows are the app's
// MatchRow and the pager its full one, and the page scrolls.
import {
  GRADE_LETTERS,
  type ExportFormat,
  type Feat,
  type Language,
  type MatchSummary,
  gameLength,
  relativeTime,
} from "@winer/shared";
import {
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronsLeft,
  ChevronsRight,
  CircleAlert,
  Download,
  Info,
  ListChecks,
  Share2,
  TriangleAlert,
} from "lucide-react";
import {
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { FeatMarks } from "../../game/Feats";
import { MatchRow, queueName } from "../../game/MatchRow";
import { ChampionIcon } from "../../game/icons";
import { KdaValue, WinRate } from "../../game/stats";
import { cx } from "../../lib/cx";
import { FEATS } from "../../lib/feats";
import { type Translate, useLanguage, useT } from "../../lib/i18n";
import { queueShort } from "../../lib/queues";
import { useCatalog } from "../../lib/store";
import { TIER_NAMES } from "../../lib/tiers";
import {
  Button,
  Card,
  IconButton,
  Input,
  Lamp,
  Pager,
  Popover,
  Segmented,
  Skeleton,
} from "../../ui";
import type { Sums } from "./filters";
import { outcome, scoreTone } from "./look";
import { PAGE_SIZES, type PageSize, fitRows } from "./paging";
import { PICK_LIMIT, canPickPage } from "./picking";

const DAY = 86_400_000;

/** `3 小时前 · 23分`: the age inside a week, the date after it; the full length in the wide
 *  column. */
function when(game: MatchSummary, now: number, language: Language, t: Translate, wide: boolean) {
  let at: string;
  if (now - game.startedAt < 7 * DAY) at = relativeTime(game.startedAt, now, language);
  else {
    const date = new Date(game.startedAt);
    const day = `${date.getMonth() + 1}-${String(date.getDate()).padStart(2, "0")}`;
    at = date.getFullYear() === new Date(now).getFullYear() ? day : `${date.getFullYear()}-${day}`;
  }
  const length = wide
    ? gameLength(game.duration, language)
    : t("history.lengthShort", { m: Math.floor(game.duration / 60) });
  return { at, length };
}

/** The scoreboard's 18px feat marks, two places at most: past that the second is `+N`, the rest
 *  named on hover. */
function Marks({ feats }: { feats: readonly Feat[] }) {
  const t = useT();
  if (feats.length === 0) return null;
  const shown = feats.length > 2 ? feats.slice(0, 1) : feats;
  const rest = feats.slice(shown.length);
  return (
    <span className="flex min-w-0 items-center gap-0.5 overflow-hidden">
      <FeatMarks feats={shown} />
      {rest.length > 0 && (
        <span
          title={rest.map((feat) => t(FEATS[feat].name)).join(" · ")}
          className="mono inline-grid h-[18px] shrink-0 place-items-center rounded-4 bg-inset px-1 text-[10.5px] text-fg-muted hairline"
        >
          +{rest.length}
        </span>
      )}
    </span>
  );
}

/** What a row says, in words: `新对局，胜利，单双排，阿狸，5/2/7，评分 8.1，MVP，三杀，3 小时前`. */
function rowLabel(
  game: MatchSummary,
  fresh: boolean,
  now: number,
  words: { t: Translate; language: Language; catalog: ReturnType<typeof useCatalog> },
): string {
  const { t, language, catalog } = words;
  const line = game.line;
  return [
    fresh ? t("history.newGame") : null,
    outcome(game, t).word,
    queueShort(game, catalog, t),
    catalog?.champions.get(line.championId)?.shortName,
    `${line.kills}/${line.deaths}/${line.assists}`,
    line.score !== null ? t("history.rowScore", { score: line.score.toFixed(1) }) : null,
    line.award?.toUpperCase(),
    ...line.feats.map((feat) => t(FEATS[feat].name)),
    when(game, now, language, t, false).at,
  ]
    .filter(Boolean)
    .join(t("history.rowJoin"));
}

/** A row's place in 多选: picked or not, and the click that changes it. */
interface RowPick {
  picked: boolean;
  onToggle: () => void;
}

/** 多选's checkbox: a real one, named for its game, that a click on it or on its row turns. The
 *  list keeps the focus (Space picks the game in focus there), so the box never takes it. A
 *  remake has nothing to share and cannot be picked. */
function PickBox({ pick, disabled, label }: { pick: RowPick; disabled: boolean; label: string }) {
  const t = useT();
  return (
    <span
      title={disabled ? t("history.shareRemake") : undefined}
      className="relative grid size-4 shrink-0 place-items-center"
    >
      <input
        type="checkbox"
        tabIndex={-1}
        checked={pick.picked}
        disabled={disabled}
        aria-label={label}
        onChange={pick.onToggle}
        // The row's own click would turn it a second time.
        onClick={(event) => event.stopPropagation()}
        onMouseDown={(event) => {
          event.preventDefault();
          event.currentTarget
            .closest<HTMLElement>('[role="listbox"]')
            ?.focus({ preventScroll: true });
        }}
        className="peer size-4 appearance-none rounded-4 bg-inset transition-colors duration-150 hairline checked:border-accent! checked:bg-accent disabled:opacity-40"
      />
      <Check
        aria-hidden
        size={12}
        strokeWidth={3}
        className="pointer-events-none absolute hidden text-accent-fg peer-checked:block"
      />
    </span>
  );
}

/** One game of the column: the result's edge and tint, the champion with its award and level,
 *  result and short queue, age and length with two feat marks, K/D/A and the score; in 多选 a
 *  checkbox after the edge, and a click picks the game rather than only showing it. */
function MatchListItem({
  game,
  id,
  selected,
  fresh,
  wide,
  now,
  pick,
  onPick,
}: {
  game: MatchSummary;
  id: string;
  selected: boolean;
  /** Came in since the list was last shown, not looked at yet. */
  fresh: boolean;
  wide: boolean;
  now: number;
  /** In 多选: whether the game is picked. */
  pick: RowPick | null;
  onPick: () => void;
}) {
  const t = useT();
  const language = useLanguage();
  const catalog = useCatalog();
  const line = game.line;
  const result = outcome(game, t);
  const queue = queueShort(game, catalog, t);
  const time = when(game, now, language, t, wide);
  const said = rowLabel(game, fresh, now, { t, language, catalog });
  const label = pick?.picked ? `${t("history.pick.picked")}${t("history.rowJoin")}${said}` : said;
  return (
    <div
      id={id}
      role="option"
      aria-selected={selected}
      aria-label={label}
      onClick={pick ? pick.onToggle : onPick}
      className={cx(
        "grid h-[52px] w-full min-w-0 shrink-0 items-center gap-x-2 rounded-6 py-2 pr-2.5 pl-0 text-left transition-[border-color,box-shadow] duration-150 ease-out hairline",
        pick
          ? "grid-cols-[4px_16px_36px_minmax(0,1fr)_auto]"
          : "grid-cols-[4px_36px_minmax(0,1fr)_auto]",
        result.tone === "win"
          ? "bg-win-soft"
          : result.tone === "loss"
            ? "bg-loss-soft"
            : "bg-surface",
        selected
          ? "border-accent! shadow-[inset_0_0_0_1px_var(--accent)] group-focus-visible/list:outline-2 group-focus-visible/list:outline-offset-1 group-focus-visible/list:outline-accent-text"
          : "hover:border-border-strong",
      )}
    >
      <span
        aria-hidden
        className={cx(
          "h-[50px] w-1 self-center rounded-r-[3px]",
          result.tone === "win"
            ? "bg-win"
            : result.tone === "loss"
              ? "bg-loss"
              : "bg-border-strong",
        )}
      />
      {pick && (
        <PickBox
          pick={pick}
          disabled={line.remake}
          label={t("history.pick.game", { game: said })}
        />
      )}
      <span className="relative" aria-hidden>
        <ChampionIcon id={line.championId} size={36} />
        {line.award && (
          <span
            title={t(line.award === "mvp" ? "history.awardMvp" : "history.awardSvp")}
            className={cx(
              "absolute -top-1.5 -left-1.5 rounded-4 px-1 text-[9.5px] leading-3.5 font-bold tracking-wide",
              line.award === "mvp" ? "bg-accent text-accent-fg" : "bg-raised text-fg hairline",
            )}
          >
            {line.award === "mvp" ? "MVP" : "SVP"}
          </span>
        )}
        <span className="mono absolute -right-1 -bottom-1 rounded-4 bg-raised px-0.5 text-[10px] leading-3.5 text-fg-muted hairline">
          {line.championLevel}
        </span>
      </span>
      <span className="flex min-w-0 flex-col gap-0.5" aria-hidden>
        <span
          className="flex h-[18px] min-w-0 items-center gap-1.5"
          title={queueName(game.queueId, game.gameMode, catalog, t("common.unknownQueue"))}
        >
          <span
            className={cx(
              "shrink-0 text-[13px] font-semibold",
              result.tone === "win"
                ? "text-win"
                : result.tone === "loss"
                  ? "text-loss"
                  : "text-fg-muted",
            )}
          >
            {result.word}
          </span>
          <span className="truncate text-[12px] text-fg-muted">{queue}</span>
        </span>
        <span className="flex h-4 min-w-0 items-center gap-1.5">
          <span className="mono flex shrink-0 items-center gap-1 text-[11px] text-fg-subtle">
            {fresh && <Lamp tone="accent" size={6} />}
            {time.at} · {time.length}
          </span>
          <Marks feats={line.feats} />
        </span>
      </span>
      <span className="flex flex-col items-end gap-0.5" aria-hidden>
        <span className="mono text-[13px] leading-[18px] text-fg">
          {line.kills}
          <span className="text-fg-subtle">/</span>
          <span className="text-loss">{line.deaths}</span>
          <span className="text-fg-subtle">/</span>
          {line.assists}
        </span>
        {line.score !== null ? (
          <span className="flex h-4 items-baseline gap-1">
            <span className={cx("mono text-[12px] font-medium", scoreTone(line.score, line.award))}>
              {line.score.toFixed(1)}
            </span>
            {line.grade !== null && (
              <span
                title={t("rating.grade", {
                  grade: GRADE_LETTERS[line.grade] ?? "",
                  name: TIER_NAMES.grades[language][line.grade] ?? "",
                })}
                className="text-[11px] font-semibold text-fg-subtle"
              >
                {GRADE_LETTERS[line.grade]}
              </span>
            )}
          </span>
        ) : (
          <span className="h-4 text-[11px] text-fg-subtle">
            KDA <KdaValue kills={line.kills} deaths={line.deaths} assists={line.assists} />
          </span>
        )}
      </span>
    </div>
  );
}

/** `‹‹ ‹ 3 / 16 › ››`: the readout turns into a page field when clicked. */
function CompactPager({
  page,
  pages,
  canNext,
  reading,
  title,
  onTurn,
}: {
  page: number;
  pages: number;
  canNext: boolean;
  /** More games may still come: the last page is not known yet. */
  reading: boolean;
  title: string;
  onTurn: (page: number) => void;
}) {
  const t = useT();
  const [typing, setTyping] = useState(false);
  const [draft, setDraft] = useState("");
  // Enter or Esc in the field gives the focus back to the readout it replaced.
  const readout = useRef<HTMLButtonElement>(null);
  const refocus = useRef(false);
  useLayoutEffect(() => {
    if (typing || !refocus.current) return;
    refocus.current = false;
    readout.current?.focus();
  }, [typing]);
  const jump = () => {
    const wanted = Number.parseInt(draft, 10);
    if (Number.isFinite(wanted)) onTurn(Math.min(pages, Math.max(1, wanted)));
    setTyping(false);
  };
  return (
    <nav aria-label={t("history.pages")} className="flex items-center gap-0.5">
      <IconButton
        icon={ChevronsLeft}
        label={t("history.first")}
        disabled={page <= 1}
        onClick={() => onTurn(1)}
      />
      <IconButton
        icon={ChevronLeft}
        label={t("history.previous")}
        disabled={page <= 1}
        onClick={() => onTurn(page - 1)}
      />
      {typing ? (
        <input
          type="number"
          inputMode="numeric"
          min={1}
          max={pages}
          // The field replaces the readout the user just clicked: the focus goes with it.
          // eslint-disable-next-line jsx-a11y/no-autofocus
          autoFocus
          value={draft}
          aria-label={t("history.jump")}
          onChange={(event) => setDraft(event.target.value)}
          onBlur={() => setTyping(false)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              refocus.current = true;
              jump();
            } else if (event.key === "Escape") {
              event.stopPropagation();
              refocus.current = true;
              setTyping(false);
            }
          }}
          className="mono h-7 w-12 [appearance:textfield] rounded-6 bg-inset px-1.5 text-center text-[12px] text-fg outline-none hairline focus:border-accent [&::-webkit-inner-spin-button]:appearance-none"
        />
      ) : (
        <button
          ref={readout}
          type="button"
          title={title}
          onClick={() => {
            setDraft(String(page));
            setTyping(true);
          }}
          className="mono h-7 min-w-14 rounded-6 px-2 text-[12px] text-fg hover-wash"
        >
          {page} <span className="text-fg-subtle">/</span> {pages}
          {reading && <span className="text-fg-subtle">…</span>}
        </button>
      )}
      <IconButton
        icon={ChevronRight}
        label={t("history.next")}
        disabled={!canNext}
        onClick={() => onTurn(page + 1)}
      />
      <IconButton
        icon={ChevronsRight}
        label={t("history.last")}
        disabled={reading || page >= pages}
        onClick={() => onTurn(pages)}
      />
    </nav>
  );
}

/** The one column's pager: first, the page numbers, last and a page field. */
function HistoryPager({
  page,
  pages,
  more,
  onPage,
}: {
  page: number;
  pages: number;
  more: boolean;
  onPage: (page: number) => void;
}) {
  const t = useT();
  const last = Math.max(1, pages);
  const [draft, setDraft] = useState(String(page));
  useEffect(() => setDraft(String(page)), [page]);
  const jump = () => {
    const wanted = Number.parseInt(draft, 10);
    if (Number.isFinite(wanted)) onPage(Math.min(last, Math.max(1, wanted)));
  };
  return (
    <div
      role="navigation"
      aria-label={t("history.pages")}
      className="flex flex-wrap items-center gap-1.5"
    >
      <Button size="sm" variant="ghost" disabled={page <= 1} onClick={() => onPage(1)}>
        {t("history.first")}
      </Button>
      <Pager
        page={page}
        known={pages}
        more={more}
        onPage={onPage}
        labels={{
          nav: t("history.pageNumbers"),
          previous: t("history.previous"),
          next: t("history.next"),
          page: (n) => t("history.page", { n }),
        }}
      />
      <Button
        size="sm"
        variant="ghost"
        disabled={more || page >= last}
        onClick={() => onPage(last)}
      >
        {t("history.last")}
      </Button>
      <form
        className="ml-1 flex items-center gap-1"
        onSubmit={(event) => {
          event.preventDefault();
          jump();
        }}
      >
        <Input
          type="number"
          inputMode="numeric"
          min={1}
          max={last}
          value={draft}
          disabled={more}
          aria-label={t("history.jump")}
          className="w-16"
          onChange={(event) => setDraft(event.target.value)}
        />
        <Button type="submit" size="sm" disabled={more}>
          {t("history.go")}
        </Button>
      </form>
    </div>
  );
}

/** A small menu under its own button: 每页, 导出. */
function Menu({
  label,
  trigger,
  placement,
  children,
}: {
  label: string;
  trigger: (props: {
    "aria-haspopup": "menu";
    "aria-expanded": boolean;
    onClick: () => void;
  }) => ReactNode;
  placement: "bottom-end" | "top-start";
  children: (close: () => void) => ReactNode;
}) {
  const anchor = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const close = () => setOpen(false);
  return (
    <div ref={anchor} className="flex">
      {trigger({
        "aria-haspopup": "menu",
        "aria-expanded": open,
        onClick: () => setOpen((value) => !value),
      })}
      <Popover
        open={open}
        onClose={close}
        anchor={anchor}
        placement={placement}
        className="w-44"
        label={label}
        focus
      >
        <div role="menu" aria-label={label}>
          {children(close)}
        </div>
      </Popover>
    </div>
  );
}

const MENU_ITEM =
  "flex h-8 w-full items-center justify-between rounded-6 px-2.5 text-left text-[12.5px] text-fg hover-wash";

/** One condition in the column's head: a failed page, a busy server, the cache shown. */
export interface ListNotice {
  tone: "danger" | "warning" | "info";
  text: string;
  /** The whole sentence, for the tooltip. */
  title?: string;
  action?: { label: string; onClick: () => void };
}

function NoticeLine({ notice }: { notice: ListNotice }) {
  const Icon =
    notice.tone === "danger" ? CircleAlert : notice.tone === "warning" ? TriangleAlert : Info;
  return (
    <span
      role="status"
      title={notice.title}
      className="flex min-w-0 items-center gap-1.5 text-[12px] text-fg"
    >
      <Icon
        size={14}
        strokeWidth={2}
        aria-hidden
        className={cx(
          "shrink-0",
          notice.tone === "danger"
            ? "text-danger"
            : notice.tone === "warning"
              ? "text-warning"
              : "text-info",
        )}
      />
      <span className="truncate">{notice.text}</span>
      {notice.action && (
        <>
          <span aria-hidden className="text-fg-subtle">
            ·
          </span>
          <Button size="sm" variant="link" className="h-6 shrink-0" onClick={notice.action.onClick}>
            {notice.action.label}
          </Button>
        </>
      )}
    </span>
  );
}

/** 多选: the list head's switch; while it is on each row has a checkbox, a click or Space picks a
 *  game, Esc leaves, and a bar over the pager holds the count, 本页全选, 清空 and 分享所选. */
export interface Picking {
  on: boolean;
  /** The games picked, on every page. */
  picked: ReadonlySet<number>;
  /** How many of them the filters leave. */
  count: number;
  onMode: (on: boolean) => void;
  onToggle: (gameId: number) => void;
  onPage: () => void;
  onClear: () => void;
  onShare: () => void;
}

function PickBar({
  pick,
  visible,
  bar,
}: {
  pick: Picking;
  visible: readonly MatchSummary[];
  bar: RefObject<HTMLDivElement | null>;
}) {
  const t = useT();
  return (
    <div
      ref={bar}
      role="group"
      aria-label={t("history.pick.actions")}
      className="flex h-10 shrink-0 items-center gap-1 border-t border-border pr-2 pl-3"
    >
      <span
        aria-live="polite"
        title={t("history.pick.full", { n: PICK_LIMIT })}
        className="text-[12px] whitespace-nowrap text-fg"
      >
        {t("history.pick.count", { n: pick.count })}
      </span>
      <span aria-hidden className="text-[12px] text-fg-subtle">
        ·
      </span>
      <Button
        size="sm"
        variant="link"
        className="h-6"
        disabled={!canPickPage(pick.picked, visible)}
        onClick={pick.onPage}
      >
        {t("history.pick.page")}
      </Button>
      <span aria-hidden className="text-[12px] text-fg-subtle">
        ·
      </span>
      <Button
        size="sm"
        variant="link"
        className="h-6"
        disabled={pick.count === 0}
        onClick={pick.onClear}
      >
        {t("history.pick.clear")}
      </Button>
      <Button
        size="sm"
        variant="accent"
        icon={Share2}
        className="ml-auto"
        disabled={pick.count === 0}
        onClick={pick.onShare}
      >
        {t("history.pick.share")}
      </Button>
    </div>
  );
}

function AwardChip({ award }: { award: "mvp" | "svp" }) {
  return (
    <span
      className={cx(
        "rounded-4 px-1 text-[10px] leading-4 font-bold tracking-wide",
        award === "mvp" ? "bg-accent text-accent-fg" : "bg-fg/15 text-fg",
      )}
    >
      {award === "mvp" ? "MVP" : "SVP"}
    </span>
  );
}

/** `23胜14负 · 62% · KDA 3.4 · MVP 6 · SVP 2` for every game the filters leave, not this page's;
 *  its scope in words is the tooltip and what a screen reader hears first. */
function Summary({ totals, awards, scope }: { totals: Sums; awards: boolean; scope: string }) {
  const t = useT();
  return (
    <p
      title={scope}
      className="relative flex h-[18px] min-w-0 items-center gap-1 overflow-hidden text-[12px] whitespace-nowrap text-fg-muted"
    >
      <span className="sr-only">{scope}</span>
      <span>
        <span className="mono text-fg">{totals.wins}</span>
        {t("common.win")}
        <span className="mono text-fg">{totals.games - totals.wins}</span>
        {t("common.loss")}
      </span>
      <span aria-hidden>·</span>
      <WinRate wins={totals.wins} games={totals.games} />
      <span aria-hidden>·</span>
      <span>
        KDA <KdaValue kills={totals.kills} deaths={totals.deaths} assists={totals.assists} />
      </span>
      {awards && (
        <>
          <span aria-hidden>·</span>
          <span className="flex items-center gap-0.5">
            <AwardChip award="mvp" />
            <span className="mono text-fg">{totals.mvp}</span>
          </span>
          <span className="ml-0.5 flex items-center gap-0.5">
            <AwardChip award="svp" />
            <span className="mono text-fg">{totals.svp}</span>
          </span>
        </>
      )}
    </p>
  );
}

export function GameList({
  visible,
  selected,
  fresh,
  page,
  pages,
  perPage,
  canNext,
  more,
  filling,
  waiting,
  range,
  rangeTitle,
  notice,
  totals,
  awards,
  scope,
  empty,
  size,
  fit,
  flow,
  wide,
  listId,
  exportable,
  onPick,
  onStep,
  onTurn,
  onEdge,
  onEnter,
  onSize,
  onFit,
  onExport,
  onShareRecent,
  pick,
}: {
  /** This page's games, of those the filters leave. */
  visible: MatchSummary[];
  selected: number | null;
  /** Games that came in since the list was last shown and are not looked at yet. */
  fresh: ReadonlySet<number>;
  page: number;
  pages: number;
  perPage: number;
  canNext: boolean;
  /** Games remain to be read: the total is not known yet. */
  more: boolean;
  /** A request is under way or due. */
  filling: boolean;
  /** Nothing to show yet, the first games on their way: skeleton rows. */
  waiting: boolean;
  range: string;
  rangeTitle: string;
  notice: ListNotice | null;
  totals: Sums;
  /** Whether the games have awards to count. */
  awards: boolean;
  scope: string;
  /** What the column says while this page has no game. */
  empty: ReactNode;
  size: PageSize;
  fit: number;
  /** One column: the page scrolls, the rows are MatchRow. */
  flow: boolean;
  /** The 320px column, with room for a game's full length. */
  wide: boolean;
  /** The listbox's id, for the focus to come back to it. */
  listId: string;
  /** Why export and 分享近期战绩 wait (games still to read, nothing to export); `null` when
   *  they need not. */
  exportable: string | null;
  onPick: (gameId: number) => void;
  onStep: (delta: number) => void;
  onTurn: (page: number) => void;
  onEdge: (edge: "first" | "last") => void;
  onEnter: () => void;
  onSize: (size: PageSize) => void;
  onFit: (rows: number) => void;
  onExport: (format: ExportFormat) => void;
  onShareRecent: () => void;
  pick: Picking;
}) {
  const t = useT();
  const language = useLanguage();
  const catalog = useCatalog();
  const body = useRef<HTMLDivElement>(null);
  const bar = useRef<HTMLDivElement>(null);
  const now = Date.now();
  const rowId = (gameId: number) => `${listId}-${gameId}`;
  // A page whose games are still to be read has no listbox: the focus it had comes back with it,
  // or the keys would have nothing left to act on. Noted as the listbox goes, before it leaves
  // the page and the focus with it.
  const hadFocus = useRef(false);
  const holdFocus = useCallback((element: HTMLDivElement | null) => {
    if (!element) return undefined;
    const active = document.activeElement;
    if (hadFocus.current && (!active || active === document.body))
      element.focus({ preventScroll: true });
    hadFocus.current = false;
    return () => {
      hadFocus.current = element.contains(document.activeElement);
    };
  }, []);

  // 自动: as many rows as the column's body shows whole, measured before anything is painted and
  // again whenever the window or the 字号 setting changes it.
  useLayoutEffect(() => {
    const element = body.current;
    if (!element || flow) return undefined;
    const measure = () => {
      if (element.clientHeight > 0) onFit(fitRows(element.clientHeight));
    };
    measure();
    if (typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, [flow, onFit]);

  // A new page starts at its top; a game chosen by the keyboard is scrolled to.
  useEffect(() => {
    body.current?.scrollTo?.({ top: 0 });
  }, [page]);
  useEffect(() => {
    if (selected === null || flow) return;
    document.getElementById(rowId(selected))?.scrollIntoView?.({ block: "nearest" });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the id follows `selected`
  }, [selected, flow]);

  const listed = visible.some((game) => game.gameId === selected);
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    // The shell's own shortcuts carry a modifier: those are not the list's.
    if (event.ctrlKey || event.metaKey || event.altKey) return;
    const keys: Record<string, () => void> = {
      ArrowDown: () => onStep(1),
      ArrowUp: () => onStep(-1),
      PageDown: () => canNext && onTurn(page + 1),
      PageUp: () => page > 1 && onTurn(page - 1),
      Home: () => onEdge("first"),
      End: () => onEdge("last"),
      Enter: onEnter,
    };
    // 多选: Space picks the game in focus. A checkbox that has the focus turns on its own.
    if (pick.on && event.target === event.currentTarget)
      keys[" "] = () => listed && selected !== null && pick.onToggle(selected);
    const run = keys[event.key];
    if (!run) return;
    event.preventDefault();
    run();
  };
  // Esc leaves 多选 from anywhere in the column, not from a menu over it (the menus close on
  // their own Esc). The focus goes back to 多选 from the bar, which leaves with the mode.
  const onPickKeys = (event: KeyboardEvent<HTMLDivElement>) => {
    const target = event.target;
    if (event.key !== "Escape" || event.defaultPrevented) return;
    if (!(target instanceof Node) || !event.currentTarget.contains(target)) return;
    event.preventDefault();
    if (bar.current?.contains(target))
      event.currentTarget.querySelector<HTMLElement>("[data-pick-mode]")?.focus();
    pick.onMode(false);
  };

  const exportMenu = (
    <Menu
      label={t("history.exportFiltered")}
      placement="bottom-end"
      trigger={(props) => (
        <IconButton
          icon={Download}
          size={24}
          label={t("history.exportFiltered")}
          title={exportable ?? t("history.exportFiltered")}
          disabled={exportable !== null}
          {...props}
        />
      )}
    >
      {(close) =>
        (["csv", "json"] as const).map((format) => (
          <button
            key={format}
            type="button"
            role="menuitem"
            className={MENU_ITEM}
            onClick={() => {
              close();
              onExport(format);
            }}
          >
            {t(format === "csv" ? "history.exportCsv" : "history.exportJson")}
          </button>
        ))
      }
    </Menu>
  );

  const rowPick = (game: MatchSummary): RowPick | null =>
    pick.on
      ? { picked: pick.picked.has(game.gameId), onToggle: () => pick.onToggle(game.gameId) }
      : null;
  const rows =
    visible.length === 0 ? null : flow ? (
      <ul aria-label={t("history.list")} className="flex flex-col gap-1.5">
        {visible.map((game) => {
          const picked = rowPick(game);
          // In 多选 the row picks the game and says whether it is picked; nothing opens.
          const row = (
            <MatchRow
              game={game}
              now={now}
              selected={picked ? picked.picked : game.gameId === selected}
              onSelect={picked ? picked.onToggle : () => onPick(game.gameId)}
            />
          );
          return (
            <li
              key={game.gameId}
              data-game={game.gameId}
              className={picked ? "flex items-center gap-2" : undefined}
            >
              {picked ? (
                <>
                  <PickBox
                    pick={picked}
                    disabled={game.line.remake}
                    label={t("history.pick.game", {
                      game: rowLabel(game, false, now, { t, language, catalog }),
                    })}
                  />
                  <div className="min-w-0 flex-1">{row}</div>
                </>
              ) : (
                row
              )}
            </li>
          );
        })}
      </ul>
    ) : (
      visible.map((game) => (
        <MatchListItem
          key={game.gameId}
          id={rowId(game.gameId)}
          game={game}
          now={now}
          wide={wide}
          selected={game.gameId === selected}
          fresh={fresh.has(game.gameId)}
          pick={rowPick(game)}
          onPick={() => onPick(game.gameId)}
        />
      ))
    );

  return (
    <Card
      padding="none"
      className={cx("flex flex-col overflow-hidden", !flow && "min-h-0")}
      aria-label={t("history.list")}
      onKeyDown={pick.on ? onPickKeys : undefined}
    >
      <header className="flex h-16 shrink-0 flex-col justify-center gap-1 border-b border-border px-3 py-2">
        <div className="flex h-6 items-center justify-between gap-2">
          {notice ? (
            <NoticeLine notice={notice} />
          ) : (
            <span
              title={rangeTitle}
              className="mono flex min-w-0 items-center gap-1.5 truncate text-[11px] text-fg-subtle"
            >
              {filling && <Lamp tone="accent" size={6} pulse />}
              {range}
            </span>
          )}
          <span className="flex shrink-0 items-center">
            <IconButton
              icon={ListChecks}
              size={24}
              label={t("history.pick.mode")}
              title={pick.on ? t("history.pick.leave") : t("history.pick.mode")}
              aria-pressed={pick.on}
              data-pick-mode
              disabled={!pick.on && totals.rows === 0}
              className={pick.on ? "bg-accent-soft text-accent-text!" : undefined}
              onClick={() => pick.onMode(!pick.on)}
            />
            {exportMenu}
            <IconButton
              icon={Share2}
              size={24}
              label={t("history.shareRecent")}
              title={exportable ?? t("history.shareRecent")}
              disabled={exportable !== null}
              onClick={onShareRecent}
            />
          </span>
        </div>
        <Summary totals={totals} awards={awards} scope={scope} />
      </header>

      {/* One element whatever it holds, so 自动 measures the same box from the first paint. */}
      <div
        ref={body}
        className={cx(
          "p-1",
          !flow && "min-h-0 flex-1 overflow-y-auto overscroll-contain [scrollbar-gutter:stable]",
        )}
      >
        {waiting ? (
          <div aria-busy className="flex flex-col gap-1">
            {Array.from({ length: perPage }, (_, key) => (
              <Skeleton
                key={key}
                className={cx("w-full shrink-0", flow ? "h-14 rounded-10!" : "h-[52px]")}
              />
            ))}
          </div>
        ) : rows === null ? (
          empty
        ) : flow ? (
          rows
        ) : (
          <div
            ref={holdFocus}
            id={listId}
            role="listbox"
            aria-label={t("history.list")}
            aria-activedescendant={listed && selected !== null ? rowId(selected) : undefined}
            tabIndex={0}
            onKeyDown={onKeyDown}
            className="group/list flex flex-col gap-1 outline-none"
          >
            {rows}
          </div>
        )}
      </div>

      {pick.on && <PickBar pick={pick} visible={visible} bar={bar} />}
      {flow ? (
        <footer className="flex flex-wrap items-center justify-between gap-3 border-t border-border px-3 py-2">
          <HistoryPager page={page} pages={pages} more={more} onPage={onTurn} />
          <span className="flex items-center gap-2">
            <span className="text-[11.5px] text-fg-subtle">{t("history.pageSize")}</span>
            <Segmented
              options={PAGE_SIZES.filter((value) => value !== "auto").map((value) => ({
                value,
                label: value,
              }))}
              value={size === "auto" ? "10" : size}
              onChange={onSize}
              label={t("history.pageSize")}
              size="sm"
            />
          </span>
        </footer>
      ) : (
        <footer className="flex h-11 shrink-0 items-center gap-1 border-t border-border px-2">
          <CompactPager
            page={page}
            pages={pages}
            canNext={canNext}
            reading={more}
            title={`${range} · ${t("history.pageJump")}`}
            onTurn={onTurn}
          />
          <span className="ml-auto">
            <Menu
              label={t("history.pageSizeMenu")}
              placement="top-start"
              trigger={(props) => (
                <Button size="sm" variant="ghost" {...props}>
                  {t("history.pageSize")}{" "}
                  <span className="mono">{size === "auto" ? t("history.pageSizeAuto") : size}</span>
                  <ChevronDown size={12} strokeWidth={2} aria-hidden />
                </Button>
              )}
            >
              {(close) =>
                PAGE_SIZES.map((value) => (
                  <button
                    key={value}
                    type="button"
                    role="menuitemradio"
                    aria-checked={value === size}
                    className={MENU_ITEM}
                    onClick={() => {
                      close();
                      onSize(value);
                    }}
                  >
                    {value === "auto"
                      ? t("history.pageSizeAutoFit", { n: fit })
                      : t("common.games", { n: value })}
                    {value === size && (
                      <Check size={14} strokeWidth={2} aria-hidden className="text-accent-text" />
                    )}
                  </button>
                ))
              }
            </Menu>
          </span>
        </footer>
      )}
    </Card>
  );
}
