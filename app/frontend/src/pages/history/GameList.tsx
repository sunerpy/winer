// The History page's game column (DESIGN.md › History): a head with the range, or the one notice
// that matters now, export and 分享近期战绩 over one line of sums for what the filters leave; the
// page's 56px rows as a listbox, edge to edge with a hairline between them; a compact pager and
// 每页. In one column the rows are the app's MatchRow and the pager its full one, and the page
// scrolls.
import { type ExportFormat, type Language, type MatchSummary } from "@winer/shared";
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
  HardDrive,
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

import {
  GradeLetter,
  KdaLine,
  MatchRow,
  MatchRowSkeleton,
  Played,
  Portrait,
  playedAt,
  queueName,
} from "../../game/MatchRow";
import { AwardChip, FeatPips, ResultDot, resultText } from "../../game/marks";
import { RoleChip } from "../../game/roles";
import { ROLE_NAME } from "../../lib/ability";
import { KdaValue, WinRate } from "../../game/stats";
import { cx } from "../../lib/cx";
import { FEATS } from "../../lib/feats";
import { type Translate, useLanguage, useT } from "../../lib/i18n";
import { queueShort } from "../../lib/queues";
import { useCatalog } from "../../lib/store";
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

/** What a row says, in words: `新对局，胜利，单双排，阿狸，法师，5/2/7，评分 8.1，MVP，三杀，3 小时前`. */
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
    line.role ? t(ROLE_NAME[line.role]) : null,
    `${line.kills}/${line.deaths}/${line.assists}`,
    line.score !== null ? t("history.rowScore", { score: line.score.toFixed(1) }) : null,
    line.award?.toUpperCase(),
    ...line.feats.map((feat) => t(FEATS[feat].name)),
    playedAt(game.startedAt, now, language),
  ]
    .filter(Boolean)
    .join(t("history.rowJoin"));
}

/** A row's place in 多选: picked or not, and the click that changes it. */
interface RowPick {
  picked: boolean;
  onToggle: () => void;
}

/** 多选's box before a row. It is drawn only: an option may hold no control of its own, and the
 *  row says whether it is picked (`aria-checked` on an option, `aria-pressed` on a one-column
 *  row's button). A click on it picks as a click on its row does, and the focus stays with the
 *  list (Space picks the game in focus there). A remake has nothing to share and cannot be
 *  picked. */
function PickBox({ pick, disabled }: { pick: RowPick; disabled: boolean }) {
  const t = useT();
  return (
    <span
      aria-hidden
      data-pick-box
      title={disabled ? t("history.shareRemake") : undefined}
      // The row's own click would pick it a second time.
      onClick={(event) => {
        event.stopPropagation();
        pick.onToggle();
      }}
      onMouseDown={(event) => {
        event.preventDefault();
        event.currentTarget
          .closest<HTMLElement>('[role="listbox"]')
          ?.focus({ preventScroll: true });
      }}
      className={cx(
        "grid size-4 shrink-0 place-items-center rounded-4 transition-colors duration-150 hairline",
        pick.picked ? "border-accent! bg-accent" : "bg-inset",
        disabled && "opacity-40",
      )}
    >
      {pick.picked && <Check size={12} strokeWidth={3} className="text-accent-fg" />}
    </span>
  );
}

/** One game of the column, 56px with the hairline under it: the champion with its level inside the
 *  picture; the result's dot and word, MVP or SVP right after it, the short queue (cut first, and
 *  kept 8px clear of the K/D/A) and K/D/A; the time with two feat marks, the score and its grade's
 *  letter. Selected, it is `accent-soft` with the accent's bar inset on its left. In 多选 a box
 *  before the champion, the award moves down before the score, the time leaves the length to its
 *  tooltip, and a click picks the game rather than only showing it. */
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
  const said = rowLabel(game, fresh, now, { t, language, catalog });
  const award = line.award && <AwardChip award={line.award} />;
  return (
    <div
      id={id}
      role="option"
      data-outcome={result.tone}
      aria-selected={selected}
      // In 多选 whether it is picked, apart from the game in focus; a remake cannot be.
      aria-checked={pick && !line.remake ? pick.picked : undefined}
      aria-label={said}
      onClick={pick ? pick.onToggle : onPick}
      className={cx(
        // 56px a row, its hairline included: `fitRows` counts the same pitch.
        "relative grid h-14 w-full min-w-0 shrink-0 items-center gap-x-2.5 border-b border-border pr-3 pl-3.5 text-left transition-colors duration-150 ease-out last:border-b-0",
        pick ? "grid-cols-[16px_36px_minmax(0,1fr)]" : "grid-cols-[36px_minmax(0,1fr)]",
        selected
          ? "bg-accent-soft group-focus-visible/list:outline-2 group-focus-visible/list:-outline-offset-2 group-focus-visible/list:outline-accent-text"
          : "hover-wash",
      )}
    >
      {/* The selection: the accent's soft fill and its bar inset on the left, no outline. */}
      {selected && (
        <span
          aria-hidden
          className="absolute top-3 bottom-3 left-1 w-[3px] rounded-pill bg-accent"
        />
      )}
      {pick && <PickBox pick={pick} disabled={line.remake} />}
      <Portrait championId={line.championId} level={line.championLevel} size={36} aria-hidden />
      <span className="flex min-w-0 flex-col gap-1" aria-hidden>
        <span className="flex h-[18px] min-w-0 items-center gap-2">
          <span className="flex min-w-0 flex-1 items-center gap-1.5">
            <ResultDot tone={result.tone} />
            <span
              className={cx(
                "shrink-0 text-[13px] leading-none font-semibold",
                resultText(result.tone),
              )}
            >
              {result.word}
            </span>
            {!pick && award}
            <span
              title={queueName(game.queueId, game.gameMode, catalog, t("common.unknownQueue"))}
              className="min-w-0 truncate text-[12px] text-fg-muted"
            >
              {queueShort(game, catalog, t)}
            </span>
          </span>
          <KdaLine line={line} className="shrink-0" />
        </span>
        <span className="flex h-4 min-w-0 items-center gap-1">
          {fresh && <Lamp tone="accent" size={6} />}
          <Played
            game={game}
            now={now}
            length={pick ? null : wide ? "full" : "short"}
            className="min-w-0 truncate"
          />
          <RoleChip role={line.role} />
          <FeatPips feats={line.feats} limit={2} />
          <span className="ml-auto flex shrink-0 items-baseline gap-1">
            {pick && award}
            {line.score !== null ? (
              <>
                <span
                  className={cx(
                    "mono text-[12px] leading-none font-medium",
                    scoreTone(line.score, line.award),
                  )}
                >
                  {line.score.toFixed(1)}
                </span>
                {line.grade !== null && (
                  <GradeLetter
                    grade={line.grade}
                    className="w-[15px] text-[11px] leading-none text-fg-subtle"
                  />
                )}
              </>
            ) : (
              <span className="text-[11px] leading-none text-fg-subtle">
                KDA <KdaValue kills={line.kills} deaths={line.deaths} assists={line.assists} />
              </span>
            )}
          </span>
        </span>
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

/** One of the summary's readouts: it never shrinks or breaks, so it shows whole or not at all. */
const READOUT = "flex shrink-0 items-baseline whitespace-nowrap";

/** `23胜 14负  62%  KDA 3.4  MVP 6  SVP 2` for every game the filters leave, not this page's: the
 *  readouts spaced apart rather than chained with dots, on one 18px line that wraps out of sight,
 *  so a readout the column has no room for drops out whole, the last first (SVP, then MVP), and no
 *  number is ever cut. Its scope in words is the tooltip and what a screen reader hears first. */
function Summary({ totals, awards, scope }: { totals: Sums; awards: boolean; scope: string }) {
  const t = useT();
  return (
    <p
      title={scope}
      className="relative flex h-[18px] min-w-0 flex-wrap items-center gap-x-2 overflow-hidden text-[11.5px] text-fg-subtle"
    >
      <span className="sr-only">{scope}</span>
      <span className={cx(READOUT, "gap-px")}>
        <span className="mono text-[12px] text-fg">{totals.wins}</span>
        {t("common.win")}
        <span className="mono ml-1 text-[12px] text-fg">{totals.games - totals.wins}</span>
        {t("common.loss")}
      </span>
      <WinRate
        wins={totals.wins}
        games={totals.games}
        className="shrink-0 text-[12px] whitespace-nowrap"
      />
      <span className={cx(READOUT, "gap-1")}>
        KDA
        <KdaValue
          kills={totals.kills}
          deaths={totals.deaths}
          assists={totals.assists}
          className="text-[12px]"
        />
      </span>
      {awards && (
        <>
          <span className={cx(READOUT, "gap-1")} title={t("history.awardMvp")}>
            <span className="text-[11px] font-bold text-brand-text">MVP</span>
            <span className="mono text-[12px] text-fg">{totals.mvp}</span>
          </span>
          <span className={cx(READOUT, "gap-1")} title={t("history.awardSvp")}>
            <span className="text-[11px] font-bold text-fg-muted">SVP</span>
            <span className="mono text-[12px] text-fg">{totals.svp}</span>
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
  local = null,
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
  /** The games shown came from the history cache and are being confirmed with the server: the
   *  本机 mark's tooltip, how many and how fast; `null` otherwise. */
  local?: string | null;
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
      <ul aria-label={t("history.list")} className="flex flex-col">
        {visible.map((game) => {
          const picked = rowPick(game);
          // In 多选 the row picks the game and says whether it is picked; nothing opens.
          const row = (
            <MatchRow
              game={game}
              now={now}
              fresh={fresh.has(game.gameId)}
              selected={picked ? picked.picked : game.gameId === selected}
              onSelect={picked ? picked.onToggle : () => onPick(game.gameId)}
            />
          );
          // One shape in and out of 多选, so the row's button, which may have the focus, stays.
          return (
            <li
              key={game.gameId}
              data-game={game.gameId}
              className="flex items-center border-b border-border last:border-b-0"
            >
              {picked && (
                <span className="pl-4">
                  <PickBox pick={picked} disabled={game.line.remake} />
                </span>
              )}
              <div className="min-w-0 flex-1">{row}</div>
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
      <header className="flex h-16 shrink-0 flex-col justify-center gap-1 border-b border-border py-2 pr-2.5 pl-3.5">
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
              {local && (
                <span
                  title={local}
                  aria-label={t("history.local")}
                  role="img"
                  className="inline-flex h-[18px] shrink-0 items-center rounded-4 bg-fg/8 px-1 text-fg-subtle"
                >
                  <HardDrive size={11} strokeWidth={2} aria-hidden />
                </span>
              )}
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

      {/* One element whatever it holds, so 自动 measures the same box from the first paint. The
          rows run edge to edge, a hairline between them. */}
      <div ref={body} className={cx(!flow && "min-h-0 flex-1 overflow-y-auto overscroll-contain")}>
        {waiting ? (
          <div aria-busy className="flex flex-col">
            {Array.from({ length: perPage }, (_, key) =>
              flow ? (
                <div key={key} className="border-b border-border last:border-b-0">
                  <MatchRowSkeleton />
                </div>
              ) : (
                <div
                  key={key}
                  className="flex h-14 shrink-0 items-center gap-2.5 border-b border-border pr-3 pl-3.5 last:border-b-0"
                >
                  <Skeleton className="size-9 shrink-0" />
                  <span className="flex min-w-0 flex-1 flex-col gap-2">
                    <Skeleton className="h-3 w-3/5" />
                    <Skeleton className="h-2.5 w-2/5" />
                  </span>
                </div>
              ),
            )}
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
            className="group/list flex flex-col outline-none"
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
