// The illustrated overview uses the same player, form window and games as the original one.
// None of the art conveys a rank, rating or game result.
import {
  averageLine,
  compact,
  lpLabel,
  percent,
  rankLabel,
  riotId,
  winRate,
  type MatchSummary,
  type PlayerStanding,
  type Rank,
  type RecentForm,
} from "@winer/shared";
import { ChevronRight, Crown, Image, MapPin, ShieldMinus } from "lucide-react";

import { StandingRule } from "../game/FormRules";
import { GradeLetter, KdaLine, Played, Portrait, queueName } from "../game/MatchRow";
import { RankEmblem } from "../game/RankEmblem";
import { AssetIcon, ChampionIcon, ProfileIcon } from "../game/icons";
import { AwardChip, FeatPips, outcome, resultText, scoreTone } from "../game/marks";
import { RoleChip } from "../game/roles";
import { KdaValue, ResultStrip, WinRate } from "../game/stats";
import { cx } from "../lib/cx";
import { useLanguage, useT } from "../lib/i18n";
import { useCatalog, useLive } from "../lib/store";
import { useShell } from "../shell/navigation";
import { EmptyState, IconButton, Panel, Skeleton } from "../ui";
import { championOf } from "./history/filters";
import { regionName } from "./history/regions";

function QueueRank({ queue, rank }: { queue: string; rank: Rank | null }) {
  const t = useT();
  const language = useLanguage();
  return (
    <div className="overview-rank">
      <dt>{queue}</dt>
      <dd>
        {rank ? (
          <>
            <span className="overview-emblem">
              <RankEmblem rank={rank} />
            </span>
            <span className="flex min-w-0 items-baseline gap-1.5" title={rankLabel(rank, language)}>
              <strong className="truncate">{rankLabel(rank, language)}</strong>
              <span className="shrink-0">{lpLabel(rank)}</span>
            </span>
            <span className="overview-record" title={t("history.rankedRecord", { queue })}>
              {rank.wins} {t("common.win")} {rank.losses} {t("common.loss")} ·{" "}
              {percent(winRate(rank.wins, rank.wins + rank.losses))}
            </span>
          </>
        ) : (
          <>
            <span className="overview-emblem overview-unranked" aria-hidden>
              <ShieldMinus size={32} strokeWidth={1.45} />
            </span>
            <strong>{t("common.unranked")}</strong>
          </>
        )}
      </dd>
    </div>
  );
}

export function PlayerCard({ standing }: { standing?: PlayerStanding }) {
  const t = useT();
  const { reveal } = useShell();
  const me = useLive((s) => s.me);
  const region = useLive((s) =>
    s.connection.status === "connected" ? s.connection.platformId : "",
  );
  return (
    <section
      className="overview-profile rounded-10 bg-surface hairline"
      aria-label={t("overview.me")}
    >
      <h2 className="sr-only">{t("overview.me")}</h2>
      {me ? (
        <>
          <div className="overview-player">
            <span className="overview-portrait">
              <ProfileIcon id={me.iconId} size={62} />
              <span className="overview-initial" aria-hidden>
                {Array.from(me.name?.gameName ?? "")[0]}
              </span>
              <span className="overview-level" title={t("common.level", { level: me.level })}>
                {me.level}
              </span>
            </span>
            <div className="min-w-0">
              <div className="overview-id" title={riotId(me.name)}>
                <strong className="truncate">{me.name?.gameName || t("common.hidden")}</strong>
                {me.name?.tagLine && <span className="truncate">#{me.name.tagLine}</span>}
              </div>
              <div className="overview-region">
                {region && (
                  <span className="truncate">
                    <MapPin size={13} aria-hidden />
                    {regionName(t, region)}
                  </span>
                )}
                {standing?.rating && (
                  <span className="truncate" title={standing.rating.label}>
                    <Crown size={14} aria-hidden />
                    {standing.rating.label}
                  </span>
                )}
              </div>
            </div>
          </div>
          <dl className="overview-ranks">
            <QueueRank queue={t("common.solo")} rank={me.ranked.solo} />
            <QueueRank queue={t("common.flex")} rank={me.ranked.flex} />
          </dl>
        </>
      ) : (
        <Skeleton className="h-16 w-1/3" />
      )}
      <IconButton
        className="overview-cover"
        label={t("settings.cover")}
        icon={Image}
        onClick={() => reveal("appearance.cover")}
      />
    </section>
  );
}

export function FormReadout({ form, standing }: { form: RecentForm; standing?: PlayerStanding }) {
  const t = useT();
  const rate = winRate(form.wins, form.games);
  return (
    <div className="overview-readout">
      <dl>
        <div className="overview-ratio">
          <dt>{t("common.winRate")}</dt>
          <dd>
            <span className="overview-dial">
              <svg aria-hidden viewBox="0 0 72 72">
                <circle cx="36" cy="36" r="32" className="stroke-border-strong" />
                <circle
                  cx="36"
                  cy="36"
                  r="32"
                  className="stroke-win"
                  pathLength="100"
                  strokeDasharray={`${(rate ?? 0) * 100} 100`}
                  transform="rotate(-90 36 36)"
                />
              </svg>
              {percent(rate)}
            </span>
            <span className="text-win">
              {form.wins} {t("common.win")}
            </span>{" "}
            <span className="text-loss">
              {form.games - form.wins} {t("common.loss")}
            </span>
          </dd>
        </div>
        <div>
          <dt>{t("common.kda")}</dt>
          <dd>
            <KdaValue kills={form.kills} deaths={form.deaths} assists={form.assists} />
            <small>{averageLine(form)}</small>
          </dd>
        </div>
        <div>
          <dt>
            {t("history.standing")}
            {standing && <StandingRule standing={standing} form={form} />}
          </dt>
          <dd className="text-accent-text">{form.score?.toFixed(1) ?? "—"}</dd>
        </div>
      </dl>
      <ResultStrip matches={form.matches} limit={50} dense className="overview-strip" />
    </div>
  );
}

export function MainChampions({ form, loading }: { form?: RecentForm; loading: boolean }) {
  const t = useT();
  const catalog = useCatalog();
  const { navigate } = useShell();
  return (
    <Panel
      role="region"
      aria-label={t("overview.mostPlayed")}
      eyebrow={t("overview.mostPlayed")}
      right={form && form.games > 0 ? t("common.recent", { n: form.games }) : null}
      className="overview-champions"
    >
      {form?.champions.length ? (
        <ul>
          {form.champions.map(({ championId, wins, games }) => {
            const champion = catalog?.champions.get(championId);
            const recent = form.matches.find(
              (game) => !game.remake && championOf(game.championId) === championOf(championId),
            );
            return (
              <li key={championId}>
                <button
                  type="button"
                  className="hover-wash"
                  onClick={() =>
                    navigate({
                      page: "history",
                      championId: championOf(championId),
                      gameId: recent?.gameId,
                    })
                  }
                >
                  <ChampionIcon id={championId} size={26} />
                  <span className="truncate">
                    {champion?.shortName || champion?.name || `#${championId}`}
                  </span>
                  <span className="text-fg-muted">{t("common.games", { n: games })}</span>
                  <span className="overview-track" aria-hidden>
                    <span style={{ width: `${100 * (winRate(wins, games) ?? 0)}%` }} />
                  </span>
                  <WinRate wins={wins} games={games} />
                </button>
              </li>
            );
          })}
        </ul>
      ) : loading ? (
        <Skeleton className="h-14 w-full" />
      ) : (
        <EmptyState compact title={form ? t("overview.formEmpty") : t("common.noData")} />
      )}
    </Panel>
  );
}

/** The same semantics as MatchRow, leaving room for the seven item slots on one line. */
export function RecentGame({ game, now }: { game: MatchSummary; now: number }) {
  const t = useT();
  const { navigate } = useShell();
  const catalog = useCatalog();
  const queue = queueName(game.queueId, game.gameMode, catalog, t("common.unknownQueue"));
  const { line } = game;
  const champion = catalog?.champions.get(championOf(line.championId));
  const name = champion?.shortName || champion?.name;
  const result = outcome(game, t);
  return (
    <button
      type="button"
      className="overview-game"
      data-result={result.tone}
      onClick={() => navigate({ page: "history", gameId: game.gameId })}
      aria-pressed={false}
    >
      <Portrait championId={line.championId} level={line.championLevel} size={40} />
      <span className="overview-result flex min-w-0 flex-col gap-1">
        <span className="flex min-w-0 items-center gap-2">
          <strong className={cx("shrink-0", resultText(result.tone))}>{result.word}</strong>
          {name && (
            <span className="overview-champion truncate" title={name}>
              {name}
            </span>
          )}
          <span className="truncate text-[12px]" title={queue}>
            {queue}
          </span>
        </span>
        <span className="flex items-center gap-1.5">
          <Played game={game} now={now} length="short" className="truncate" />
          <RoleChip role={line.role} className="overview-role" />
          {line.feats.length > 0 && (
            <span className="overview-feats">
              <FeatPips feats={line.feats} limit={2} />
            </span>
          )}
        </span>
      </span>
      <span className="overview-line flex flex-col gap-1">
        <KdaLine line={line} spaced className="overview-kda" />
        <span className="flex items-center gap-1.5 text-[11px] text-fg-muted">
          <KdaValue kills={line.kills} deaths={line.deaths} assists={line.assists} /> KDA
          {line.award && <AwardChip award={line.award} />}
        </span>
      </span>
      <span className="overview-items">
        {line.items.map((id, index) => (
          <AssetIcon key={index} id={id} kind="items" size={22} />
        ))}
      </span>
      <span className="overview-totals text-[11px] text-fg-muted">
        <span>
          {t("history.damage")} <b>{compact(line.damage)}</b>
        </span>
        <span>
          {t("history.cs")} <b>{line.cs}</b>
        </span>
        <span className="overview-participation">
          {t("history.kp")} <b>{percent(line.killParticipation)}</b>
        </span>
      </span>
      {line.score !== null && (
        <span className={cx("overview-score", scoreTone(line.score, line.award))}>
          {line.score.toFixed(1)}
          {line.grade !== null && <GradeLetter grade={line.grade} />}
        </span>
      )}
      <ChevronRight size={14} aria-hidden className="text-fg-subtle" />
    </button>
  );
}
