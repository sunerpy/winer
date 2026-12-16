// One team, one row per player: who they are and how they have been playing on the left, their
// latest games as tiles on the right, and where the board offers one, an action at the end (champ
// select's quick phrases). A player's name opens their history. With both teams side by side, each
// seat is a card instead (`SeatCard`), its latest games a line of chips under the summary.
import {
  formatKda,
  kda,
  positionLabel,
  relativeTime,
  riotId,
  type NoteTag,
  type PlayerSummary,
  type RecentMatch,
  type Seat,
} from "@winer/shared";
import { ChevronRight, EyeOff, RotateCcw, TriangleAlert } from "lucide-react";
import { type ReactNode, useState } from "react";

import { errorMessage } from "../lib/backend";
import { cx } from "../lib/cx";
import { useLanguage, useT } from "../lib/i18n";
import { MODE_SHORT, modeOf } from "../lib/modes";
import { useCatalog, useStore } from "../lib/store";
import { useNow } from "../lib/useNow";
import { Badge, Button, Skeleton, toast } from "../ui";
import { GroupBadge } from "./groups";
import { NoteChip, markStripe } from "./notes";
import { ChampionIcon } from "./icons";
import {
  CareerItem,
  KdaValue,
  PickSummary,
  RankBadge,
  RankedRecordValue,
  StreakBadge,
  TierBadge,
  TitleChip,
  WinRate,
  bestRank,
  formRule,
} from "./stats";

/** Tiles beyond the sixth show only where the row has room for them (container widths). */
const TILE_ROOM = [
  "",
  "",
  "",
  "",
  "",
  "",
  "hidden @[540px]:flex",
  "hidden @[540px]:flex",
  "hidden @[680px]:flex",
  "hidden @[680px]:flex",
  "hidden @[820px]:flex",
  "hidden @[820px]:flex",
];

/** How a recent game reads on a tile or a chip: its result, K/D/A and mode, and the tooltip naming
 *  the queue, the result and when it was played. */
function useGameReading(game: RecentMatch) {
  const t = useT();
  const language = useLanguage();
  const catalog = useCatalog();
  const now = useNow(60_000);
  const queue = catalog?.queues.get(game.queueId);
  const mode = queue ? t(MODE_SHORT[modeOf(queue.gameMode, queue.ranked)]) : "";
  const result: "win" | "loss" | "remake" = game.remake ? "remake" : game.win ? "win" : "loss";
  const line = `${game.kills}/${game.deaths}/${game.assists}`;
  const title = t("live.tile", {
    mode: queue?.name ?? mode,
    result: t(`live.${result}`),
    kda: `${line} (${formatKda(kda(game.kills, game.deaths, game.assists))})`,
    when: relativeTime(game.startedAt, now, language),
  });
  return { result, line, mode, title };
}

const RESULT_TINT = {
  win: "border-win bg-win-soft",
  loss: "border-loss bg-loss-soft",
  remake: "border-border-strong bg-inset",
} as const;

function GameTile({ game, index }: { game: RecentMatch; index: number }) {
  const { result, line, mode, title } = useGameReading(game);
  return (
    <li
      title={title}
      className={cx(
        "flex w-16 shrink-0 flex-col items-center gap-0.5 rounded-6 border-b-2 px-1 pt-1.5 pb-1",
        RESULT_TINT[result],
        TILE_ROOM[index],
      )}
    >
      <ChampionIcon id={game.championId} size={26} />
      <span className="mono text-[10.5px] leading-4 text-fg">{line}</span>
      <span className="max-w-full truncate text-[9.5px] leading-3 text-fg-subtle">{mode}</span>
    </li>
  );
}

/** At most this many chips on a card; those the line has no room for wrap out of sight. */
const CHIP_LIMIT = 8;

/** A recent game on a card, one 22px line: the champion and K/D/A on the result's tint, the mode
 *  in the tooltip with the rest. */
function GameChip({ game }: { game: RecentMatch }) {
  const { result, line, title } = useGameReading(game);
  return (
    <li
      title={title}
      className={cx(
        "flex h-[22px] shrink-0 items-center gap-1 rounded-4 border-b-2 pr-1.5 pl-0.5",
        RESULT_TINT[result],
      )}
    >
      <ChampionIcon id={game.championId} size={18} className="rounded-4" />
      <span className="mono text-[10.5px] leading-none text-fg">{line}</span>
    </li>
  );
}

/** Who a seat's player is and how they have been playing: name and party, tier and title, rank
 *  and ranked record, recent form, the champion's games and mastery, and the tier's roast. The
 *  对局 page's rows, and `compact` the match details panel's above the game (`MatchDetails`):
 *  wider, they take the tier beside the name, and leave the roast out. A hidden player shows the
 *  lane where champ select gives one. A `card` (the two teams side by side) leaves the roast to
 *  its tooltip. */
export function SeatSummary({
  seat,
  summary,
  queueId,
  compact = false,
  card = false,
}: {
  seat: Seat;
  summary: PlayerSummary | null;
  queueId?: number;
  compact?: boolean;
  card?: boolean;
}) {
  const t = useT();
  const language = useLanguage();
  const catalog = useCatalog();
  const form = summary?.recent;
  const rating = seat.rating;
  // A rotating mode's form is named by the queue being played.
  const mode = queueId === undefined ? undefined : catalog?.queues.get(queueId)?.name.trim();
  const tier = rating && (
    <span className="flex min-w-0 items-center gap-1.5">
      <TierBadge rating={rating} />
      {rating.title && <TitleChip name={rating.title} />}
    </span>
  );
  return (
    <span className="flex min-w-0 flex-col gap-1">
      {/* A card's name line wraps: the tier stays beside the name where both fit whole, and
          takes the next line where they do not. */}
      <span className={cx("flex min-w-0 items-center gap-x-1.5", card && "flex-wrap gap-y-1")}>
        {seat.stats.state === "hidden" ? (
          <>
            <span className="inline-flex items-center gap-1.5 text-[13px] text-fg-subtle">
              <EyeOff size={13} strokeWidth={2} aria-hidden />
              {t("common.hidden")}
            </span>
            {!compact && seat.position && <Badge>{positionLabel(seat.position, language)}</Badge>}
          </>
        ) : (
          <span className="truncate text-[13.5px] font-medium text-fg">
            {riotId(seat.name ?? summary?.name ?? null) || t("common.hidden")}
          </span>
        )}
        {seat.premade !== null &&
          (seat.premadeInferred ? (
            <GroupBadge
              group={seat.premade}
              inferred
              label={t("live.premadeInferred", { n: seat.premade })}
              title={t("live.premadeInferredHint")}
            />
          ) : (
            <GroupBadge group={seat.premade} label={t("live.premade", { n: seat.premade })} />
          ))}
        {seat.note && <NoteChip note={seat.note} />}
        {seat.autofilled && (
          <Badge tone="warning" title={t("live.autofilledHint")}>
            {t("live.autofilled")}
          </Badge>
        )}
        {(compact || card) && tier}
      </span>
      {/* The tier and its title get a line of their own in the 对局 page's 340px column: beside
          the name they squeezed it away. */}
      {!compact && !card && tier}
      {summary && form ? (
        <>
          <span className="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-0.5 text-[11.5px] text-fg-subtle">
            {/* The rank of the queue the game is ranked by, unranked included: a Flex game shows
                the Flex rank, never the Solo/Duo one in its place. */}
            <RankBadge
              rank={seat.rankedRecord ? seat.rankedRecord.rank : bestRank(summary.ranked).rank}
              short
              showLp={!seat.rankedRecord}
            />
            {seat.rankedRecord && <RankedRecordValue record={seat.rankedRecord} />}
            {form.games > 0 && (
              <>
                <span className="inline-flex items-center gap-1" title={formRule(form, t, mode)}>
                  <span className="mono">{t("common.recent", { n: form.games })}</span>
                  <WinRate wins={form.wins} games={form.games} />
                </span>
                <span className="inline-flex items-center gap-1">
                  KDA
                  <KdaValue kills={form.kills} deaths={form.deaths} assists={form.assists} />
                </span>
                <StreakBadge streak={form.streak} />
              </>
            )}
          </span>
          {/* WeGame's record of the champion first, on the 对局 page: the panel gives it a column
              of its own (`MatchDetails`). */}
          {seat.career && !compact ? (
            <span className="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-0.5 text-[11.5px] text-fg-subtle">
              <CareerItem career={seat.career} />
              {seat.pick && <PickSummary pick={seat.pick} />}
            </span>
          ) : (
            seat.pick && <PickSummary pick={seat.pick} />
          )}
        </>
      ) : seat.stats.state === "loading" ? (
        <Skeleton className="h-3.5 w-40" />
      ) : seat.stats.state === "failed" ? (
        <span
          className="inline-flex items-center gap-1.5 text-[11.5px] text-fg-subtle"
          title={seat.stats.message}
        >
          <TriangleAlert size={12} strokeWidth={2} aria-hidden />
          {t("live.statsFailed")}
        </span>
      ) : null}
      {!compact && !card && rating?.quip && (
        <span title={rating.quip} className="truncate text-[11px] text-fg-subtle">
          {t("live.quip", { quip: rating.quip })}
        </span>
      )}
    </span>
  );
}

/** A row's right half: the latest games as tiles, skeletons while the stats load, and a retry
 *  when they failed; `dense`, a card's line of chips, as many as it holds. */
export function RecentTiles({
  stats,
  puuid,
  dense = false,
}: {
  stats: Seat["stats"];
  puuid?: string | null;
  dense?: boolean;
}) {
  const t = useT();
  const store = useStore();
  const [retrying, setRetrying] = useState(false);
  const retry = async (puuid: string) => {
    setRetrying(true);
    try {
      await store.backend.call("retry_player", { puuid });
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      setRetrying(false);
    }
  };
  const summary = stats.state === "ready" ? stats : null;
  const games = summary?.recent.matches.slice(0, dense ? CHIP_LIMIT : TILE_ROOM.length) ?? [];
  return (
    <div className={cx("min-w-0", !dense && "@container")}>
      {games.length > 0 ? (
        <ol
          aria-label={t("live.recentGames")}
          className={cx("flex gap-1 overflow-hidden", dense && "h-[22px] flex-wrap")}
        >
          {games.map((game, index) =>
            dense ? (
              <GameChip key={game.gameId} game={game} />
            ) : (
              <GameTile key={game.gameId} game={game} index={index} />
            ),
          )}
        </ol>
      ) : stats.state === "loading" ? (
        <span className={cx("flex gap-1", dense && "h-[22px] flex-wrap overflow-hidden")}>
          {[0, 1, 2, 3, 4, 5].map((key) => (
            <Skeleton key={key} className={dense ? "h-[22px] w-[68px]" : "h-[58px] w-16"} />
          ))}
        </span>
      ) : summary ? (
        <span className="text-[11.5px] text-fg-subtle">{t("live.noGames")}</span>
      ) : stats.state === "failed" && puuid ? (
        <Button size="sm" icon={RotateCcw} loading={retrying} onClick={() => void retry(puuid)}>
          {t("live.retryStats")}
        </Button>
      ) : null}
    </div>
  );
}

/** What a seat shows to open its player's history: a button with the champion and the summary,
 *  or the same, inert, for a hidden player. */
function Who({
  seat,
  onPlayer,
  queueId,
  card = false,
}: {
  seat: Seat;
  onPlayer: (puuid: string) => void;
  queueId?: number;
  card?: boolean;
}) {
  const t = useT();
  const summary = seat.stats.state === "ready" ? seat.stats : null;
  const name = riotId(seat.name ?? summary?.name ?? null);
  // A card's roast: the tooltip, and what the button says after its name.
  const quip = card && seat.rating?.quip ? t("live.quip", { quip: seat.rating.quip }) : undefined;
  const gap = card ? "gap-2" : "gap-3";
  const who = (
    <>
      <ChampionIcon id={seat.championId} size={card ? 36 : 40} intent={seat.intent} />
      <SeatSummary seat={seat} summary={summary} queueId={queueId} card={card} />
    </>
  );
  return seat.puuid ? (
    <button
      type="button"
      aria-label={t("live.openHistory", { name: name || t("common.hidden") })}
      title={quip}
      onClick={() => seat.puuid && onPlayer(seat.puuid)}
      className={cx("group flex min-w-0 items-center rounded-6 p-1 text-left hover-wash", gap)}
    >
      {who}
      <ChevronRight
        size={14}
        strokeWidth={2}
        aria-hidden
        className="ml-auto shrink-0 text-fg-subtle opacity-0 transition-opacity duration-150 group-hover:opacity-100"
      />
    </button>
  ) : (
    <span className={cx("flex min-w-0 items-center p-1", gap)}>{who}</span>
  );
}

/** A seat being moved, by the pointer or the keyboard: raised over the others, ringed. In place of
 *  `bg-surface`, not with it: of two background utilities the stylesheet's later one wins. */
const LIFTED = "relative z-10 bg-raised ring-2 ring-accent-text";

function PlayerRow({
  seat,
  onPlayer,
  action,
  queueId,
  handle,
  lifted = false,
  mark = null,
}: {
  seat: Seat;
  onPlayer: (puuid: string) => void;
  queueId?: number;
  /** The row's own action, in a third column; `undefined` where the board offers none. */
  action?: ReactNode;
  /** What moves the row, in a column of its own before it; `undefined` where it stays put. */
  handle?: ReactNode;
  lifted?: boolean;
  /** 玩家标记: the mark the alert names the player by, which gives the row its stripe. */
  mark?: NoteTag | null;
}) {
  return (
    <li
      data-self={seat.isSelf || undefined}
      data-lifted={lifted || undefined}
      data-marked={mark ?? undefined}
      className={cx(
        "grid min-w-0 items-center gap-3 rounded-10 p-2 hairline",
        handle === undefined
          ? action === undefined
            ? "grid-cols-[minmax(0,340px)_minmax(0,1fr)]"
            : "grid-cols-[minmax(0,340px)_minmax(0,1fr)_auto]"
          : action === undefined
            ? "grid-cols-[auto_minmax(0,340px)_minmax(0,1fr)]"
            : "grid-cols-[auto_minmax(0,340px)_minmax(0,1fr)_auto]",
        seat.isSelf ? "shadow-[inset_3px_0_0_0_var(--accent)]" : markStripe(mark),
        lifted ? LIFTED : "bg-surface",
      )}
    >
      {handle}
      <Who seat={seat} onPlayer={onPlayer} queueId={queueId} />
      <RecentTiles stats={seat.stats} puuid={seat.puuid} />
      {action}
    </li>
  );
}

export function TeamBoard({
  seats,
  onPlayer,
  action,
  queueId,
  keyOf,
  handle,
  lifted,
  markOf,
}: {
  seats: Seat[];
  onPlayer: (puuid: string) => void;
  /** The queue being played, which names a rotating mode's recent form. */
  queueId?: number;
  /** 玩家标记: the mark each seat is named by in the alert, for its stripe. */
  markOf?: (seat: Seat) => NoteTag | null;
  /** Each row's action at its end, by seat and place in the list; a row it gives none keeps the
   *  column, empty, so the tiles line up. */
  action?: (seat: Seat, index: number) => ReactNode;
  /** What each seat is known by, where the rows can move; by default the player, else the place. */
  keyOf?: (seat: Seat, index: number) => string;
  /** Each row's handle at its start, where the rows can move. */
  handle?: (seat: Seat, index: number) => ReactNode;
  /** The key of the row being moved. */
  lifted?: string | null;
}) {
  return (
    <ul className="flex flex-col gap-1.5">
      {seats.map((seat, index) => {
        const key = keyOf ? keyOf(seat, index) : (seat.puuid ?? `seat-${index}`);
        return (
          <PlayerRow
            key={key}
            seat={seat}
            onPlayer={onPlayer}
            queueId={queueId}
            handle={handle?.(seat, index)}
            lifted={lifted === key}
            mark={markOf?.(seat) ?? null}
            action={
              action ? (action(seat, index) ?? <span aria-hidden className="w-7" />) : undefined
            }
          />
        );
      })}
    </ul>
  );
}

/** One seat as a card, for a column of its own when the two teams sit side by side: the summary
 *  over a line of the latest games as chips, the roast in the tooltip; the handle that moves it
 *  at its start, the board's action at its end. */
export function SeatCard({
  seat,
  onPlayer,
  queueId,
  action,
  handle,
  lifted = false,
  mark = null,
}: {
  seat: Seat;
  onPlayer: (puuid: string) => void;
  queueId?: number;
  action?: ReactNode;
  handle?: ReactNode;
  lifted?: boolean;
  /** 玩家标记: the mark the alert names the player by, which gives the card its stripe. */
  mark?: NoteTag | null;
}) {
  return (
    <li
      data-self={seat.isSelf || undefined}
      data-lifted={lifted || undefined}
      data-marked={mark ?? undefined}
      className={cx(
        "grid min-w-0 grid-cols-[auto_minmax(0,1fr)_auto] content-start gap-x-1.5 gap-y-1 rounded-10 p-1.5 hairline",
        seat.isSelf ? "shadow-[inset_3px_0_0_0_var(--accent)]" : markStripe(mark),
        lifted ? LIFTED : "bg-surface",
      )}
    >
      <span className="row-span-2 flex">{handle}</span>
      <Who seat={seat} onPlayer={onPlayer} queueId={queueId} card />
      {/* The actions stacked (a quick phrase over the mark): the card keeps the 28px column its
          width was measured with (`SIDE_BY_SIDE`). */}
      <span className="flex items-start [&>span]:w-auto [&>span]:flex-col">{action}</span>
      {/* Under the summary's text: the button's 4px, the 36px champion and the 8px gap. */}
      {seat.stats.state !== "hidden" && (
        <div className="col-span-2 pb-0.5 pl-12">
          <RecentTiles stats={seat.stats} puuid={seat.puuid} dense />
        </div>
      )}
    </li>
  );
}
