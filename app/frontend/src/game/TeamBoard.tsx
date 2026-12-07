// One team, one row per player: who they are and how they have been playing on the left, their
// latest games as tiles on the right, and where the board offers one, an action at the end (champ
// select's quick phrases). A player's name opens their history.
import {
  formatKda,
  kda,
  relativeTime,
  riotId,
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
import { NoteChip } from "./notes";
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

function GameTile({ game, index }: { game: RecentMatch; index: number }) {
  const t = useT();
  const language = useLanguage();
  const catalog = useCatalog();
  const now = useNow(60_000);
  const queue = catalog?.queues.get(game.queueId);
  const mode = queue ? t(MODE_SHORT[modeOf(queue.gameMode, queue.ranked)]) : "";
  const result = game.remake ? "remake" : game.win ? "win" : "loss";
  const line = `${game.kills}/${game.deaths}/${game.assists}`;
  return (
    <li
      title={t("live.tile", {
        mode: queue?.name ?? mode,
        result: t(`live.${result}`),
        kda: `${line} (${formatKda(kda(game.kills, game.deaths, game.assists))})`,
        when: relativeTime(game.startedAt, now, language),
      })}
      className={cx(
        "flex w-16 shrink-0 flex-col items-center gap-0.5 rounded-6 border-b-2 px-1 pt-1.5 pb-1",
        result === "win" && "border-win bg-win-soft",
        result === "loss" && "border-loss bg-loss-soft",
        result === "remake" && "border-border-strong bg-inset",
        TILE_ROOM[index],
      )}
    >
      <ChampionIcon id={game.championId} size={26} />
      <span className="mono text-[10.5px] leading-4 text-fg">{line}</span>
      <span className="max-w-full truncate text-[9.5px] leading-3 text-fg-subtle">{mode}</span>
    </li>
  );
}

/** Who a seat's player is and how they have been playing: name and party, tier and title, rank
 *  and ranked record, recent form, the champion's games and mastery, and the tier's roast. The
 *  对局 page's rows, and `compact` the match details panel's above the game (`MatchDetails`):
 *  wider, they take the tier beside the name, and leave the roast out. */
export function SeatSummary({
  seat,
  summary,
  queueId,
  compact = false,
}: {
  seat: Seat;
  summary: PlayerSummary | null;
  queueId?: number;
  compact?: boolean;
}) {
  const t = useT();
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
      <span className="flex min-w-0 items-center gap-1.5">
        {seat.stats.state === "hidden" ? (
          <span className="inline-flex items-center gap-1.5 text-[13px] text-fg-subtle">
            <EyeOff size={13} strokeWidth={2} aria-hidden />
            {t("common.hidden")}
          </span>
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
        {compact && tier}
      </span>
      {/* The tier and its title get a line of their own in the 对局 page's 340px column: beside
          the name they squeezed it away. */}
      {!compact && tier}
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
      {!compact && rating?.quip && (
        <span title={rating.quip} className="truncate text-[11px] text-fg-subtle">
          {t("live.quip", { quip: rating.quip })}
        </span>
      )}
    </span>
  );
}

/** A row's right half: the latest games as tiles, skeletons while the stats load, and a retry
 *  when they failed. */
export function RecentTiles({ stats, puuid }: { stats: Seat["stats"]; puuid?: string | null }) {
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
  const games = summary?.recent.matches.slice(0, TILE_ROOM.length) ?? [];
  return (
    <div className="@container min-w-0">
      {games.length > 0 ? (
        <ol aria-label={t("live.recentGames")} className="flex gap-1 overflow-hidden">
          {games.map((game, index) => (
            <GameTile key={game.gameId} game={game} index={index} />
          ))}
        </ol>
      ) : stats.state === "loading" ? (
        <span className="flex gap-1">
          {[0, 1, 2, 3, 4, 5].map((key) => (
            <Skeleton key={key} className="h-[58px] w-16" />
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

function PlayerRow({
  seat,
  onPlayer,
  action,
  queueId,
}: {
  seat: Seat;
  onPlayer: (puuid: string) => void;
  queueId?: number;
  /** The row's own action, in a third column; `undefined` where the board offers none. */
  action?: ReactNode;
}) {
  const t = useT();
  const summary = seat.stats.state === "ready" ? seat.stats : null;
  const name = riotId(seat.name ?? summary?.name ?? null);
  const who = (
    <>
      <ChampionIcon id={seat.championId} size={40} intent={seat.intent} />
      <SeatSummary seat={seat} summary={summary} queueId={queueId} />
    </>
  );
  return (
    <li
      data-self={seat.isSelf || undefined}
      className={cx(
        "grid min-w-0 items-center gap-3 rounded-10 bg-surface p-2 hairline",
        action === undefined
          ? "grid-cols-[minmax(0,340px)_minmax(0,1fr)]"
          : "grid-cols-[minmax(0,340px)_minmax(0,1fr)_auto]",
        seat.isSelf && "shadow-[inset_3px_0_0_0_var(--accent)]",
      )}
    >
      {seat.puuid ? (
        <button
          type="button"
          aria-label={t("live.openHistory", { name: name || t("common.hidden") })}
          onClick={() => seat.puuid && onPlayer(seat.puuid)}
          className="group flex min-w-0 items-center gap-3 rounded-6 p-1 text-left hover-wash"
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
        <span className="flex min-w-0 items-center gap-3 p-1">{who}</span>
      )}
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
}: {
  seats: Seat[];
  onPlayer: (puuid: string) => void;
  /** The queue being played, which names a rotating mode's recent form. */
  queueId?: number;
  /** Each row's action at its end, by seat and place in the list; a row it gives none keeps the
   *  column, empty, so the tiles line up. */
  action?: (seat: Seat, index: number) => ReactNode;
}) {
  return (
    <ul className="flex flex-col gap-1.5">
      {seats.map((seat, index) => (
        <PlayerRow
          key={seat.puuid ?? `seat-${index}`}
          seat={seat}
          onPlayer={onPlayer}
          queueId={queueId}
          action={
            action ? (action(seat, index) ?? <span aria-hidden className="w-7" />) : undefined
          }
        />
      ))}
    </ul>
  );
}
