// The selected game beside the History page's list (DESIGN.md › History): a 48px head (result,
// queue, when, how long and the patch, the game id to copy, newer / older, 分享), 本局表现, then the
// scoreboard with both sides at a glance. The head and 本局表现 are drawn from the list's summary at
// once; the scoreboard follows, the last one held faded for a moment so a quick step through the
// list does not flash skeletons.
import {
  GRADE_LETTERS,
  type MatchDetail,
  type MatchSummary,
  type PlayerLine,
  compact,
  gameLength,
  percent,
  relativeTime,
} from "@winer/shared";
import { Check, ChevronDown, ChevronUp, Info, ListFilter, PlugZap, Share2 } from "lucide-react";
import { type ReactNode, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { FeatChips } from "../../game/Feats";
import { MatchDetailView } from "../../game/MatchDetailView";
import { queueName } from "../../game/MatchRow";
import { AugmentIcon, ChampionIcon } from "../../game/icons";
import { KdaValue } from "../../game/stats";
import { cx } from "../../lib/cx";
import { useCached } from "../../lib/historyCache";
import { useLanguage, useT } from "../../lib/i18n";
import { queueShort } from "../../lib/queues";
import { useCatalog, useSettings, useStore } from "../../lib/store";
import { TIER_NAMES } from "../../lib/tiers";
import { Badge, Button, Card, EmptyState, ErrorNote, IconButton, Skeleton, toast } from "../../ui";
import { historyFailure } from "./failure";
import { outcome, scoreTone } from "./look";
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

function AwardBadge({ award }: { award: "mvp" | "svp" }) {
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
  return (
    <header className="flex h-12 shrink-0 items-center gap-2 border-b border-border px-4">
      <Badge tone={result.tone === "remake" ? "neutral" : result.tone}>{result.word}</Badge>
      <h2 className="min-w-0 shrink-0 truncate text-[14px] font-semibold text-fg">
        {queueName(game.queueId, game.gameMode, catalog, t("common.unknownQueue"))}
      </h2>
      <span
        title={relativeTime(game.startedAt, now, language)}
        className="mono ml-1 min-w-0 truncate text-[11px] text-fg-subtle"
      >
        {meta.join(" · ")}
      </span>
      <button
        type="button"
        title={t("history.copyGameId")}
        onClick={() => void copy()}
        className="mono inline-flex shrink-0 items-center gap-1 text-[11px] text-fg-subtle hover:text-fg hover:underline"
      >
        #{game.gameId}
        {copied && <Check size={12} strokeWidth={2.25} aria-hidden className="text-ok" />}
      </button>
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

function Readout({ label, children }: { label: string; children: ReactNode }) {
  return (
    <span className="flex min-w-0 items-baseline gap-1.5">
      <span className="text-[11px] text-fg-subtle">{label}</span>
      <span className="mono truncate text-[12px] text-fg">{children}</span>
    </span>
  );
}

/** 本局表现: the player's own line, from the list's summary first and the scoreboard's once it is
 *  in (a client's copy of the list has no score until then). */
function Performance({ game, line }: { game: MatchSummary; line: PlayerLine }) {
  const t = useT();
  const language = useLanguage();
  const minutes = Math.max(1, game.duration / 60);
  return (
    <section
      aria-label={t("history.hero")}
      className="@container shrink-0 rounded-6 bg-inset px-3 py-2 hairline"
    >
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2 @[700px]:flex-nowrap">
        <span className="relative shrink-0">
          <ChampionIcon id={line.championId} size={48} />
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
          <span className="mono absolute -right-1.5 -bottom-1 rounded-4 bg-raised px-1 text-[10px] leading-3.5 text-fg-muted hairline">
            {line.championLevel}
          </span>
        </span>
        <span className="flex shrink-0 flex-col">
          <span className="mono text-[20px] leading-6 font-semibold text-fg">
            {line.kills}
            <span className="px-0.5 text-fg-subtle">/</span>
            <span className="text-loss">{line.deaths}</span>
            <span className="px-0.5 text-fg-subtle">/</span>
            {line.assists}
          </span>
          <span className="text-[11px] text-fg-subtle">
            KDA <KdaValue kills={line.kills} deaths={line.deaths} assists={line.assists} />
          </span>
        </span>
        {line.remake ? (
          <p className="flex min-w-0 items-center gap-1.5 text-[12px] text-fg-muted">
            <Info size={14} strokeWidth={2} aria-hidden className="shrink-0 text-info" />
            {t("history.remakeNoScore")}
          </p>
        ) : (
          <>
            {line.score !== null && (
              <span className="flex shrink-0 flex-col">
                <span className="flex items-center gap-1.5">
                  <span
                    className={cx(
                      "mono text-[20px] leading-6 font-semibold",
                      scoreTone(line.score, line.award),
                    )}
                  >
                    {line.score.toFixed(1)}
                  </span>
                  {line.award && <AwardBadge award={line.award} />}
                </span>
                {line.grade !== null && (
                  <span className="text-[11px] text-fg-subtle">
                    <span className="mono font-semibold">{GRADE_LETTERS[line.grade]}</span> ·{" "}
                    {TIER_NAMES.grades[language][line.grade]}
                  </span>
                )}
              </span>
            )}
            <span className="min-w-0 shrink">
              <FeatChips feats={line.feats} limit={3} />
            </span>
          </>
        )}
        <span className="ml-auto grid shrink-0 grid-cols-2 gap-x-5 gap-y-1">
          <Readout label={t("history.damage")}>
            {compact(line.damage)}
            {line.damageShare !== null && (
              <span className="text-fg-subtle"> · {percent(line.damageShare)}</span>
            )}
          </Readout>
          <Readout label={t("history.kp")}>
            {line.killParticipation !== null ? percent(line.killParticipation) : "—"}
          </Readout>
          <Readout label={t("history.cs")}>
            {line.cs}
            <span className="text-fg-subtle">
              {" "}
              · {t("history.csPerMinute", { n: (line.cs / minutes).toFixed(1) })}
            </span>
          </Readout>
          <Readout label={t("history.vision")}>{line.vision}</Readout>
        </span>
      </div>
      {line.augments.length > 0 && (
        <div className="mt-2 flex items-center gap-1.5 text-[11px] text-fg-subtle">
          {t("history.augments")}
          {line.augments.map((id) => (
            <AugmentIcon key={id} id={id} size={20} />
          ))}
        </div>
      )}
    </section>
  );
}

function ScoreboardSkeleton() {
  return (
    <div aria-busy className="flex flex-col gap-2">
      <Skeleton className="h-11 w-full" />
      {Array.from({ length: 10 }, (_, key) => (
        <Skeleton key={key} className="h-8 w-full" />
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
          "flex flex-col gap-3 px-3 pt-3 pb-4",
          !flow && "min-h-0 flex-1 overflow-y-auto overscroll-contain [scrollbar-gutter:stable]",
        )}
      >
        <Performance game={game} line={line} />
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
