// The selected game beside the History page's list (DESIGN.md › History): a 64px head on two lines
// (the result and the queue; when, how long, the patch and the game id to copy; newer / older and
// 分享 at the right), 本局表现 (Performance.tsx), then the scoreboard with both sides at a glance.
// The head and 本局表现 are drawn from the list's summary at once; the scoreboard follows, the last
// one held faded for a moment so a quick step through the list does not flash skeletons.
import { type MatchDetail, type MatchSummary, gameLength, relativeTime } from "@winer/shared";
import { Check, ChevronDown, ChevronUp, ListFilter, PlugZap, Share2 } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { MatchDetailView } from "../../game/MatchDetailView";
import { queueName } from "../../game/MatchRow";
import { cx } from "../../lib/cx";
import { useCached } from "../../lib/historyCache";
import { useLanguage, useT } from "../../lib/i18n";
import { queueShort } from "../../lib/queues";
import { useCatalog, useSettings, useStore } from "../../lib/store";
import { Badge, Button, Card, EmptyState, ErrorNote, IconButton, Skeleton, toast } from "../../ui";
import { historyFailure } from "./failure";
import { outcome } from "./look";
import { Performance } from "./Performance";
import { regionArgs } from "./regions";

/** How long a newly selected game waits before its scoreboard is asked for, so a key held down
 *  over the list asks for the game it stops on only. */
const SETTLE_MS = 120;
/** How long the last scoreboard stands in, faded, before skeletons take its place. */
const HOLD_MS = 200;

/** `value`, once it has stopped changing for `ms`; the first one at once. */
function useSettled<T>(value: T, ms: number): T {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    if (Object.is(settled, value)) return undefined;
    const timer = window.setTimeout(() => setSettled(value), ms);
    return () => window.clearTimeout(timer);
  }, [value, ms, settled]);
  return settled;
}

/** `11-28 21:43`, the year in front for another year's game. */
function clock(at: number, now: number): string {
  const date = new Date(at);
  const pad = (value: number) => String(value).padStart(2, "0");
  const year = date.getFullYear() === new Date(now).getFullYear() ? "" : `${date.getFullYear()}-`;
  return `${year}${date.getMonth() + 1}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

/** The meta line's separator: a narrow dot in the UI face. */
function Dot() {
  return (
    <span aria-hidden className="px-1.5 font-ui text-fg-subtle">
      ·
    </span>
  );
}

function Head({
  game,
  detail,
  shareId,
  shareState,
  onShare,
  onNewer,
  onOlder,
}: {
  game: MatchSummary;
  detail: MatchDetail | undefined;
  shareId: string;
  /** Why 分享 waits, if it does: a remake, the scoreboard not in yet. */
  shareState: "ready" | "remake" | "waiting" | "unavailable";
  onShare: () => void;
  onNewer?: () => void;
  onOlder?: () => void;
}) {
  const t = useT();
  const language = useLanguage();
  const catalog = useCatalog();
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return undefined;
    const timer = window.setTimeout(() => setCopied(false), 1500);
    return () => window.clearTimeout(timer);
  }, [copied]);
  const now = Date.now();
  const result = outcome(game, t);
  // Worked out for the game alone: the page is drawn again every minute, and words changed with
  // it (`6 分钟前`) would be said again each time.
  const said = useMemo(
    () =>
      [
        outcome(game, t).word,
        queueShort(game, catalog, t),
        relativeTime(game.startedAt, Date.now(), language),
      ].join(" · "),
    [game, catalog, t, language],
  );
  const meta = [
    clock(game.startedAt, now),
    gameLength(game.duration, language),
    detail && `${t("history.version")} ${detail.gameVersion.split(".").slice(0, 2).join(".")}`,
  ].filter(Boolean);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(String(game.gameId));
      setCopied(true);
      toast(t("history.gameIdCopied"), "ok");
    } catch {
      toast(t("history.gameIdRefused", { id: game.gameId }), "danger");
    }
  };
  // 64px, the list's head height, so the two panes' hairlines meet: the result and the queue as
  // the title, when, how long, the patch and the id under it.
  return (
    <header className="flex h-16 shrink-0 items-center gap-3 border-b border-border pr-3 pl-4">
      <div className="flex min-w-0 flex-col gap-1">
        <div className="flex min-w-0 items-center gap-2">
          <Badge tone={result.tone === "remake" ? "neutral" : result.tone}>{result.word}</Badge>
          <h2 className="min-w-0 truncate text-[16px] leading-5 font-semibold text-fg">
            {queueName(game.queueId, game.gameMode, catalog, t("common.unknownQueue"))}
          </h2>
        </div>
        <div className="mono flex min-w-0 items-center text-[11px] leading-4 text-fg-subtle">
          <span title={relativeTime(game.startedAt, now, language)} className="min-w-0 truncate">
            {meta.map((part, index) => (
              <span key={index}>
                {index > 0 && <Dot />}
                {part}
              </span>
            ))}
          </span>
          <Dot />
          <button
            type="button"
            title={t("history.copyGameId")}
            onClick={() => void copy()}
            className="inline-flex shrink-0 items-center gap-1 hover:text-fg hover:underline"
          >
            #{game.gameId}
            {copied && <Check size={12} strokeWidth={2.25} aria-hidden className="text-ok" />}
          </button>
        </div>
      </div>
      {/* What changed, said once: the scoreboard below is not read out with it. */}
      <p className="sr-only" aria-live="polite">
        {said}
      </p>
      <span className="ml-auto flex shrink-0 items-center gap-2">
        <span className="flex">
          <IconButton
            icon={ChevronUp}
            label={t("history.newer")}
            disabled={!onNewer}
            onClick={onNewer}
          />
          <IconButton
            icon={ChevronDown}
            label={t("history.older")}
            disabled={!onOlder}
            onClick={onOlder}
          />
        </span>
        <Button
          id={shareId}
          size="sm"
          variant="outline"
          icon={Share2}
          disabled={shareState === "remake" || shareState === "unavailable"}
          loading={shareState === "waiting"}
          title={shareState === "remake" ? t("history.shareRemake") : undefined}
          onClick={onShare}
        >
          {t("history.shareGame")}
        </Button>
      </span>
    </header>
  );
}

function ScoreboardSkeleton() {
  return (
    <div aria-busy className="flex flex-col gap-3">
      <Skeleton className="h-3 w-20" />
      <Skeleton className="h-10 w-full" />
      <Skeleton className="h-3 w-24" />
      {Array.from({ length: 10 }, (_, key) => (
        <Skeleton key={key} className="h-9 w-full" />
      ))}
    </div>
  );
}

export function GameDetail({
  game,
  filteredOut,
  viewer,
  puuid,
  connected,
  platformId,
  flow,
  shareId,
  onShare,
  onPlayer,
  onNewer,
  onOlder,
  onEscape,
}: {
  /** `null` while the list has nothing to select. */
  game: MatchSummary | null;
  /** The filters leave nothing, which is why nothing is selected. */
  filteredOut: boolean;
  viewer: string;
  /** Whose history: the line picked out and 本局表现's. */
  puuid: string;
  connected: boolean;
  platformId?: string;
  /** One column: the card grows with its content and the page scrolls. */
  flow: boolean;
  shareId: string;
  onShare: () => void;
  onPlayer: (puuid: string) => void;
  onNewer?: () => void;
  onOlder?: () => void;
  /** Esc inside the card: back to the list. */
  onEscape: () => void;
}) {
  const t = useT();
  const store = useStore();
  const titles = useSettings().general.titles;
  const body = useRef<HTMLDivElement>(null);
  const selected = game?.gameId ?? null;
  // A finished game never changes: once read, it opens from the cache, at once.
  const settled = useSettled(selected, SETTLE_MS);
  const asked = settled ?? 0;
  const detail = useCached(
    settled !== null ? store.history.detail(viewer, settled, platformId) : undefined,
    () => store.backend.call("get_match_detail", { gameId: asked, ...regionArgs(platformId) }),
    (value) => store.history.putDetail(viewer, value, platformId),
    { refresh: false, deps: [settled, platformId], enabled: connected && settled !== null },
  );
  const current =
    selected === null
      ? undefined
      : detail.data?.gameId === selected
        ? detail.data
        : store.history.detail(viewer, selected, platformId);
  const [hold, setHold] = useState(true);
  useEffect(() => {
    setHold(true);
    const timer = window.setTimeout(() => setHold(false), HOLD_MS);
    return () => window.clearTimeout(timer);
  }, [selected]);
  // Each game opens at its top.
  useLayoutEffect(() => {
    if (body.current) body.current.scrollTop = 0;
  }, [selected]);

  if (!game) {
    return (
      <Card className="grid min-h-0 place-items-center" aria-label={t("history.detail")}>
        {filteredOut ? (
          <EmptyState compact icon={ListFilter} title={t("history.noGame")}>
            {t("history.noGameHint")}
          </EmptyState>
        ) : (
          <p className="text-[13px] text-fg-muted">{t("history.selectGame")}</p>
        )}
      </Card>
    );
  }

  const line =
    current?.teams.flatMap((team) => team.players).find((player) => player.puuid === puuid) ??
    game.line;
  // The last game's scoreboard, while this one's is on its way.
  const previous = !current && hold ? detail.data : undefined;
  const failed = !current && !detail.loading && settled === selected && detail.error !== undefined;
  const shareState = game.line.remake
    ? "remake"
    : current
      ? "ready"
      : failed || !connected
        ? "unavailable"
        : "waiting";
  const board = (view: MatchDetail) => (
    <MatchDetailView
      detail={view}
      highlight={puuid}
      titles={titles}
      onPlayer={(other) => other !== puuid && onPlayer(other)}
    />
  );

  return (
    <Card
      padding="none"
      aria-label={t("history.detail")}
      className={cx("flex flex-col overflow-hidden", !flow && "min-h-0")}
      onKeyDown={(event) => {
        if (event.key === "Escape" && !event.defaultPrevented) onEscape();
      }}
    >
      <Head
        game={game}
        detail={current}
        shareId={shareId}
        shareState={shareState}
        onShare={onShare}
        onNewer={onNewer}
        onOlder={onOlder}
      />
      <div
        ref={body}
        className={cx(
          "flex flex-col gap-4 px-4 pt-3 pb-5",
          !flow && "min-h-0 flex-1 overflow-y-auto overscroll-contain [scrollbar-gutter:stable]",
        )}
      >
        <Performance
          game={game}
          line={line}
          detail={current}
          waiting={shareState === "waiting"}
          puuid={puuid}
          titles={titles}
        />
        {current ? (
          board(current)
        ) : previous ? (
          // Another game's: shown faded while this one's is on its way, never clicked or read out.
          <div aria-hidden inert className="pointer-events-none opacity-60">
            {board(previous)}
          </div>
        ) : !connected ? (
          <EmptyState compact icon={PlugZap} title={t("history.detailUncached")} />
        ) : failed ? (
          <ErrorNote
            {...historyFailure(detail.error, t)}
            retryLabel={t("common.retry")}
            onRetry={detail.reload}
          />
        ) : (
          <ScoreboardSkeleton />
        )}
      </div>
    </Card>
  );
}
