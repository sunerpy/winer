// Small readouts of rank and form, shared by every page that shows a player.
import {
  GRADE_LETTERS,
  TELLING_GAMES,
  TIER_COLORS,
  formatKda,
  kda,
  lpLabel,
  masteryPoints,
  percent,
  playedAgo,
  rankLabel,
  streakLabel,
  tierTone,
  winRate,
  type CareerLookup,
  type ModeFamily,
  type PickStats,
  type PlayerStats,
  type Rank,
  type Ranked,
  type RankedRecord,
  type RecentForm,
  type RecentMatch,
  type SeatRating,
  type TierTone,
} from "@winer/shared";

import { Flame } from "lucide-react";

import { type Translate, useLanguage, useT } from "../lib/i18n";
import { cx } from "../lib/cx";
import { useCatalog } from "../lib/store";
import { useNow } from "../lib/useNow";
import { Badge, type Tone } from "../ui";

/** Tier dot, tier and division, and LP. */
export function RankBadge({
  rank,
  short = false,
  showLp = true,
  className,
}: {
  rank: Rank | null | undefined;
  short?: boolean;
  showLp?: boolean;
  className?: string;
}) {
  const t = useT();
  const language = useLanguage();
  if (!rank)
    return (
      <span className={cx("text-[12px] text-fg-subtle", className)}>{t("common.unranked")}</span>
    );
  return (
    <span
      className={cx(
        "inline-flex min-w-0 items-center gap-1.5 text-[12.5px] whitespace-nowrap",
        className,
      )}
    >
      <span
        aria-hidden
        className="size-2 shrink-0 rotate-45 rounded-[2px]"
        style={{ background: TIER_COLORS[rank.tier] }}
      />
      <span className="truncate font-medium text-fg">{rankLabel(rank, language, short)}</span>
      {showLp && <span className="mono text-[11px] text-fg-subtle">{lpLabel(rank)}</span>}
    </span>
  );
}

/** Solo rank, or flex when there is no solo rank. */
export function bestRank(ranked: Ranked): { rank: Rank | null; queue: "solo" | "flex" } {
  if (ranked.solo) return { rank: ranked.solo, queue: "solo" };
  return { rank: ranked.flex, queue: "flex" };
}

/** A win rate coloured only where it says something: clearly above or below half. */
export function WinRate({
  wins,
  games,
  className,
}: {
  wins: number;
  games: number;
  className?: string;
}) {
  const ratio = winRate(wins, games);
  const tone =
    ratio === null
      ? "text-fg-subtle"
      : ratio >= 0.55
        ? "text-win"
        : ratio <= 0.45
          ? "text-loss"
          : "text-fg";
  return <span className={cx("mono font-medium", tone, className)}>{percent(ratio)}</span>;
}

export function KdaValue({
  kills,
  deaths,
  assists,
  className,
}: {
  kills: number;
  deaths: number;
  assists: number;
  className?: string;
}) {
  const value = kda(kills, deaths, assists);
  const tone = value >= 4 ? "text-accent-text" : value < 2 ? "text-fg-muted" : "text-fg";
  return <span className={cx("mono font-medium", tone, className)}>{formatKda(value)}</span>;
}

/** A roast title (`版本答案`), with what earned it as the tooltip when that is known. */
export function TitleChip({
  name,
  why,
  small = false,
}: {
  name: string;
  why?: string;
  small?: boolean;
}) {
  return (
    // `relative` keeps the hidden reason inside the chip; loose, it would widen the document.
    <span
      title={why}
      className={cx(
        "relative inline-flex shrink-0 items-center gap-0.5 rounded-4 border border-dashed border-border-strong font-medium whitespace-nowrap text-fg-muted",
        small ? "h-4 px-1 text-[10px]" : "h-5 px-1.5 text-[11px]",
      )}
    >
      <Flame size={small ? 10 : 11} strokeWidth={2} aria-hidden className="text-warning" />
      {name}
      {why && <span className="sr-only">{`：${why}`}</span>}
    </span>
  );
}

/** A tier's badge by where it sits between best and worst (DESIGN.md, Tiers). */
const TIER_TONE: Record<TierTone, Tone> = {
  best: "accent",
  good: "win",
  middle: "neutral",
  weak: "warning",
  worst: "loss",
};

/** The tier recent form earns, led by the grade's letter where the scheme grades; the score is the
 *  tooltip. */
export function TierBadge({ rating }: { rating: SeatRating }) {
  const t = useT();
  return (
    <Badge
      tone={TIER_TONE[tierTone(rating.tier, rating.tiers)]}
      title={t("live.score", { score: rating.score.toFixed(1) })}
    >
      {rating.grade !== null && (
        <span className="mono font-semibold">{GRADE_LETTERS[rating.grade]}</span>
      )}
      {rating.label}
    </Badge>
  );
}

export function StreakBadge({ streak }: { streak: number }) {
  const label = streakLabel(streak, useLanguage());
  if (!label) return null;
  return <Badge tone={streak > 0 ? "win" : "loss"}>{label}</Badge>;
}

/** The last games as ticks, newest first: blue a win, red a loss, grey a remake. `dense` packs a
 *  whole fifty-game window into about 300px: 4px ticks, 2px apart. */
export function ResultStrip({
  matches,
  limit = 10,
  dense = false,
  className,
}: {
  matches: RecentMatch[];
  limit?: number;
  dense?: boolean;
  className?: string;
}) {
  const t = useT();
  const catalog = useCatalog();
  const shown = matches.slice(0, limit);
  return (
    <span
      className={cx("inline-flex items-end", dense ? "gap-[2px]" : "gap-[3px]", className)}
      aria-label={shown
        .map((game) =>
          game.remake ? t("common.remake") : game.win ? t("common.win") : t("common.loss"),
        )
        .join(" ")}
    >
      {shown.map((game) => (
        <span
          key={game.gameId}
          title={`${catalog?.champions.get(game.championId)?.name ?? ""} ${game.kills}/${game.deaths}/${game.assists}`}
          className={cx(
            "block h-3.5 rounded-[2px]",
            dense ? "w-1" : "w-1.5",
            game.remake ? "bg-border-strong" : game.win ? "bg-win" : "bg-loss",
          )}
        />
      ))}
    </span>
  );
}

/** `12 胜 8 负 · 60%`. */
export function FormLine({ form }: { form: RecentForm }) {
  const t = useT();
  return (
    <span className="inline-flex items-center gap-1.5 text-[12px] text-fg-muted">
      <span className="mono text-fg">{form.wins}</span>
      {t("common.win")}
      <span className="mono text-fg">{form.games - form.wins}</span>
      {t("common.loss")}
      <span aria-hidden>·</span>
      <WinRate wins={form.wins} games={form.games} />
    </span>
  );
}

/** What a recent form counts, for its tooltip: `近 48 场：只算召唤师峡谷（排位、匹配、快速模式）……`.
 *  A rotating mode is named by `mode`, its queue's name; a form read over every kind of game keeps
 *  the old words. */
export function formRule(form: RecentForm, t: Translate, mode?: string): string {
  const n = form.games;
  switch (form.family) {
    case "rift":
    case "aram":
    case "arena":
      return t(`live.formRule.${form.family}`, { n });
    case "other":
      return mode ? t("live.formRule.other", { n, mode }) : t("live.formRule.thisMode", { n });
    default:
      return t("history.formRuleShort", { n });
  }
}

/** The kind of game the recent forms of `stats` are read within: the first one known, as every
 *  player of a view is read within the same one. */
export function formFamily(stats: readonly PlayerStats[]): ModeFamily | null {
  for (const entry of stats) if (entry.state === "ready") return entry.recent.family;
  return null;
}

/** A board's note on what every recent form on it counts, `近期战绩只算召唤师峡谷：……`; `null` where
 *  the forms read every kind of game. */
export function formScope(family: ModeFamily | null, t: Translate, mode?: string): string | null {
  switch (family) {
    case "rift":
    case "aram":
    case "arena":
      return t(`live.scope.${family}`);
    case "other":
      return mode ? t("live.scope.other", { mode }) : t("live.scope.thisMode");
    case null:
      return null;
  }
}

/** A ranked queue's games and win rate, the tooltip saying where they come from; nothing where the
 *  player has no games in it. */
export function RankedRecordValue({ record }: { record: RankedRecord }) {
  const t = useT();
  if (!record.rank || record.rank.wins + record.rank.losses === 0) return null;
  const { wins, losses } = record.rank;
  const queue = t(record.queue === "solo" ? "common.solo" : "common.flex");
  return (
    <span className="inline-flex items-center gap-1" title={t("history.rankedRecord", { queue })}>
      <span className="mono">{t("live.rankedGames", { n: wins + losses })}</span>
      <WinRate wins={wins} games={wins + losses} />
    </span>
  );
}

/** What WeGame's figures for a seat's champion say on hover: its counts, with the season's where
 *  there are some. */
function careerHint(career: Extract<CareerLookup, { state: "found" }>, t: Translate): string {
  const all = t("live.careerHint", { games: career.total, wins: career.wins });
  if (career.seasonTotal === null) return all;
  const season = t("live.careerSeason", {
    games: career.seasonTotal,
    wins: career.seasonWins ?? 0,
  });
  return `${all} · ${season}`;
}

/** Why a seat has no WeGame figures, on hover. */
function careerReason(career: Exclude<CareerLookup, { state: "found" }>, t: Translate): string {
  return t("live.careerReason", {
    label: t("live.career"),
    reason: t(`live.career.${career.state}`),
  });
}

/** WeGame's record of the champion on a seat (the experimental source, 对局 › WeGame 生涯数据):
 *  `WeGame 生涯 3000 场` with the win rate from five games on, WeGame's own counts on hover; where
 *  there is none, a dash, and why on hover. The 对局 page's rows put it before the champion's
 *  recent games. */
export function CareerItem({ career }: { career: CareerLookup }) {
  const t = useT();
  const label = t("live.career");
  if (career.state !== "found")
    return (
      <span className="mono" title={careerReason(career, t)}>
        {label} —
      </span>
    );
  return (
    <span className="inline-flex items-center gap-1" title={careerHint(career, t)}>
      <span className="mono">
        {label} {t("live.careerGames", { games: career.total })}
      </span>
      {career.total >= TELLING_GAMES && <WinRate wins={career.wins} games={career.total} />}
    </span>
  );
}

/** The same as a column of its own at the end of a match details row: the label over the figures,
 *  or over a dash. */
export function CareerColumn({ career }: { career: CareerLookup }) {
  const t = useT();
  const found = career.state === "found" ? career : null;
  return (
    <span
      className="flex w-[88px] shrink-0 flex-col items-end text-right"
      title={
        found
          ? careerHint(found, t)
          : careerReason(career as Exclude<CareerLookup, { state: "found" }>, t)
      }
    >
      <span className="text-[10.5px] leading-4 text-fg-subtle">{t("live.career")}</span>
      {found ? (
        <span className="mono flex items-center gap-1 text-[12px] leading-4 text-fg">
          {t("live.careerGames", { games: found.total })}
          {found.total >= TELLING_GAMES && <WinRate wins={found.wins} games={found.total} />}
        </span>
      ) : (
        <span className="mono text-[12px] leading-4 text-fg-subtle">—</span>
      )}
    </span>
  );
}

/** The champion on a seat as its player has played it: their games with it within the recent
 *  form's window, with the win rate from five games on, and their mastery of it. Nothing where
 *  neither is known. */
export function PickSummary({ pick }: { pick: PickStats }) {
  const t = useT();
  const language = useLanguage();
  const catalog = useCatalog();
  const now = useNow(60_000);
  const { mastery, window: n, games, wins } = pick;
  if (n === 0 && !mastery) return null;
  const champion = catalog?.champions.get(pick.championId)?.shortName ?? `#${pick.championId}`;
  const when = mastery ? playedAgo(mastery.lastPlayed, now, language) : null;
  return (
    <span className="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-0.5 text-[11.5px] text-fg-subtle">
      {n > 0 &&
        (games > 0 ? (
          <span
            className="inline-flex items-center gap-1"
            title={t("live.pickHint", { n, champion, games, wins, losses: games - wins })}
          >
            <span className="mono">{t("live.pick", { champion, n, games })}</span>
            {/* Under five games the count alone: one game reads 100% or 0%. */}
            {games >= TELLING_GAMES && <WinRate wins={wins} games={games} />}
          </span>
        ) : (
          <span className="mono" title={t("live.pickHintNone", { n, champion })}>
            {t("live.pickNone", { champion, n })}
          </span>
        ))}
      {mastery &&
        (mastery.points > 0 ? (
          <span
            className="mono"
            title={
              when
                ? t("live.masteryHint", {
                    level: mastery.level,
                    points: mastery.points.toLocaleString(language),
                    when,
                  })
                : undefined
            }
          >
            {t("live.mastery", {
              level: mastery.level,
              points: masteryPoints(mastery.points, language),
            })}
          </span>
        ) : (
          <span className="mono" title={t("live.masteryHintNever", { champion })}>
            {t("live.masteryNone")}
          </span>
        ))}
    </span>
  );
}
