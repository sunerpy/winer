// The scoreboard of one game: the teams, the player's first, every player's line with winer's
// score, grade, MVP and SVP, damage share, healing (with what went to teammates under it) and kill
// participation, the game's best values picked out and, while titles are on, the roast title each
// line earned. On a map of two sides a bar compares both sides' totals and each team's head names
// its side; Arena's squads keep heads of their own, with their totals.
import {
  GRADE_LETTERS,
  compact,
  percent,
  riotId,
  type Award,
  type MatchDetail,
  type PlayerLine,
  type TeamDetail,
} from "@winer/shared";
import { HandHeart } from "lucide-react";
import type { ReactNode } from "react";

import { cx } from "../lib/cx";
import { useLanguage, useT } from "../lib/i18n";
import { GAME_TITLE, type GameTitle, TIER_NAMES, gameTitle } from "../lib/tiers";
import { FeatMarks } from "./Feats";
import { AssetIcon, AugmentIcon, ChampionIcon } from "./icons";
import { KdaValue, TitleChip } from "./stats";

// Player · KDA · score · damage · taken · healing · KP · gold · CS · items. Taken, healing and gold
// give way first when the scoreboard is narrow; where they show, the other columns keep their
// narrow widths: 654px of fixed columns, gaps and padding, which leaves the player's column 136px at
// 790px of scoreboard (the History page's detail pane at 1440×900 has 832).
const COLUMNS =
  "grid-cols-[minmax(0,1fr)_76px_44px_108px_40px_36px_140px] @[790px]:grid-cols-[minmax(0,1fr)_76px_44px_108px_48px_48px_40px_48px_36px_140px]";
const WIDE_ONLY = "hidden @[790px]:block";

function AwardBadge({ award }: { award: Award }) {
  return (
    <span
      className={cx(
        "shrink-0 rounded-4 px-1 text-[10px] leading-4 font-bold tracking-wide",
        award === "mvp" ? "bg-accent text-accent-fg" : "bg-fg/15 text-fg",
      )}
    >
      {award === "mvp" ? "MVP" : "SVP"}
    </span>
  );
}

/** The game's best value of each stat the scoreboard picks out, where one stands out. */
export interface Standouts {
  damage?: number;
  taken?: number;
  /** Healing done, as the client counts it. */
  healing?: number;
  gold?: number;
  /** The fewest. */
  deaths?: number;
  score?: number;
}

/** Each stat's best value across the whole game. A stat everyone ties on, a best of nothing (no
 *  damage, no gold) and a remake pick out nobody, and one player alone has nobody to beat. */
export function standouts(detail: MatchDetail): Standouts {
  const lines = detail.teams.flatMap((team) => team.players);
  if (lines.length < 2 || lines.some((line) => line.remake)) return {};
  const best = (values: number[], fewest = false) => {
    const value = fewest ? Math.min(...values) : Math.max(...values);
    const tied = values.every((other) => other === value);
    return tied || (!fewest && value <= 0) ? undefined : value;
  };
  const scores = lines.flatMap((line) => (line.score === null ? [] : [line.score]));
  return {
    damage: best(lines.map((line) => line.damage)),
    taken: best(lines.map((line) => line.damageTaken)),
    healing: best(lines.map((line) => line.healing)),
    gold: best(lines.map((line) => line.gold)),
    deaths: best(
      lines.map((line) => line.deaths),
      true,
    ),
    score: scores.length > 1 ? best(scores) : undefined,
  };
}

/** A value that is the game's best: an amber pill, and what it is best at for the tooltip and for
 *  screen readers. */
function Best({ label, children }: { label: string; children: ReactNode }) {
  return (
    // `relative` keeps the hidden label inside the pill; loose, it would widen the document.
    <span title={label} className="relative rounded-4 bg-best-soft px-1 font-semibold text-best">
      {children}
      <span className="sr-only">{label}</span>
    </span>
  );
}

/** The line's grade on the single-game bands, under its score. */
function Grade({ grade }: { grade: number }) {
  const t = useT();
  const language = useLanguage();
  const letter = GRADE_LETTERS[grade] ?? "F";
  const label = t("rating.grade", {
    grade: letter,
    name: TIER_NAMES.grades[language][grade] ?? "",
  });
  return (
    <span title={label} className="relative block text-[10.5px] font-semibold text-fg-subtle">
      <span aria-hidden>{letter}</span>
      <span className="sr-only">{label}</span>
    </span>
  );
}

/** What a line healed and shielded on teammates, under its healing: the part the score's healing
 *  bonus reads. */
function TeammatesHealed({ value }: { value: number }) {
  const t = useT();
  const language = useLanguage();
  const label = t("history.healingOnTeammates", { value: value.toLocaleString(language) });
  return (
    // Inline, the hidden label first: it then sits inside the cell, where a flex row's end would
    // push it a pixel past it.
    <span title={label} className="relative block text-[10.5px] text-fg-subtle">
      <span className="sr-only">{label}</span>
      <HandHeart size={10} strokeWidth={2} aria-hidden className="mr-0.5 inline-block" />
      <span aria-hidden>{compact(value)}</span>
    </span>
  );
}

function Score({ line, best }: { line: PlayerLine; best: boolean }) {
  const t = useT();
  if (line.score === null) return <span className="text-fg-subtle">—</span>;
  const tone =
    line.award === "mvp"
      ? "text-accent-text"
      : line.score >= 7.5
        ? "text-fg"
        : line.score < 4.5
          ? "text-fg-subtle"
          : "text-fg-muted";
  return (
    <>
      {best ? (
        <span className="mono text-[13px]">
          <Best label={t("history.best.score")}>{line.score.toFixed(1)}</Best>
        </span>
      ) : (
        <span className={cx("mono text-[13px] font-semibold", tone)}>{line.score.toFixed(1)}</span>
      )}
      {line.grade !== null && <Grade grade={line.grade} />}
    </>
  );
}

function HeaderRow() {
  const t = useT();
  const cell = "text-[10.5px] text-fg-subtle";
  return (
    <div className={cx("grid items-center gap-x-1.5 px-1.5 pb-1", COLUMNS)} aria-hidden>
      <span className={cell}>{t("history.player")}</span>
      <span className={cx(cell, "text-right")}>KDA</span>
      <span className={cx(cell, "text-right")} title={t("history.scoreHint")}>
        {t("history.score")}
      </span>
      <span className={cx(cell, "pl-3")}>{t("history.damage")}</span>
      <span className={cx(cell, WIDE_ONLY, "text-right")}>{t("history.taken")}</span>
      <span className={cx(cell, WIDE_ONLY, "text-right")} title={t("history.healingHint")}>
        {t("history.healing")}
      </span>
      <span className={cx(cell, "text-right")}>{t("history.kp")}</span>
      <span className={cx(cell, WIDE_ONLY, "text-right")}>{t("history.gold")}</span>
      <span className={cx(cell, "text-right")}>{t("history.cs")}</span>
      <span className={cx(cell, "pr-1 text-right")}>{t("history.items")}</span>
    </div>
  );
}

function PlayerRow({
  player,
  maxDamage,
  bests,
  highlight,
  title,
  onPlayer,
}: {
  player: PlayerLine;
  maxDamage: number;
  bests: Standouts;
  highlight: boolean;
  title: GameTitle | null;
  onPlayer?: (puuid: string) => void;
}) {
  const t = useT();
  const name = riotId(player.name) || t("common.hidden");
  /** `value`, picked out when it is the game's best `stat`. */
  const stat = (key: keyof Standouts, value: number, shown: ReactNode = compact(value)) =>
    bests[key] === value ? <Best label={t(`history.best.${key}`)}>{shown}</Best> : shown;
  return (
    <li
      className={cx(
        "grid items-center gap-x-1.5 rounded-6 px-1.5 py-1 text-[12px]",
        COLUMNS,
        highlight ? "bg-accent-soft" : "bg-inset/60",
      )}
    >
      <span className="flex min-w-0 items-center gap-2">
        <ChampionIcon id={player.championId} size={26} />
        <span className="flex shrink-0 flex-col gap-px">
          <AssetIcon kind="spells" id={player.spells[0]} size={12} />
          <AssetIcon kind="spells" id={player.spells[1]} size={12} />
        </span>
        <span className="flex min-w-0 flex-col gap-0.5">
          <span className="flex min-w-0 items-center gap-2">
            {player.puuid && onPlayer ? (
              <button
                type="button"
                onClick={() => onPlayer(player.puuid)}
                className="min-w-0 truncate text-left text-fg hover:text-accent-text hover:underline"
              >
                {name}
              </button>
            ) : (
              <span className="min-w-0 truncate text-fg">{name}</span>
            )}
            {player.award && <AwardBadge award={player.award} />}
          </span>
          {(player.augments.length > 0 || player.feats.length > 0 || title) && (
            <span className="flex min-w-0 flex-wrap items-center gap-1">
              {player.augments.length > 0 && (
                <span className="flex shrink-0 gap-0.5">
                  {player.augments.map((id) => (
                    <AugmentIcon key={id} id={id} size={15} />
                  ))}
                </span>
              )}
              <FeatMarks feats={player.feats} />
              {title && (
                <TitleChip small name={t(GAME_TITLE[title].name)} why={t(GAME_TITLE[title].why)} />
              )}
            </span>
          )}
        </span>
      </span>
      <span className="mono text-right">
        {player.kills}/
        {bests.deaths === player.deaths ? (
          stat("deaths", player.deaths, player.deaths)
        ) : (
          <span className="text-loss">{player.deaths}</span>
        )}
        /{player.assists}
        <span className="block text-[10.5px] text-fg-subtle">
          <KdaValue kills={player.kills} deaths={player.deaths} assists={player.assists} />
        </span>
      </span>
      <span className="text-right">
        <Score line={player} best={bests.score !== undefined && bests.score === player.score} />
      </span>
      <span className="pl-3">
        <span className="mono flex items-baseline justify-between gap-1 text-[11px]">
          <span className="text-fg">{stat("damage", player.damage)}</span>
          {player.damageShare !== null && (
            <span className="text-fg-subtle">{percent(player.damageShare)}</span>
          )}
        </span>
        <span className="mt-0.5 block h-1 rounded-pill bg-inset2">
          <span
            className="block h-full rounded-pill bg-accent"
            style={{ width: `${maxDamage > 0 ? (player.damage / maxDamage) * 100 : 0}%` }}
          />
        </span>
      </span>
      <span className={cx("mono text-right text-fg-muted", WIDE_ONLY)}>
        {stat("taken", player.damageTaken)}
      </span>
      <span className={cx("mono text-right text-fg-muted", WIDE_ONLY)}>
        {stat("healing", player.healing)}
        {!!player.healingOnTeammates && <TeammatesHealed value={player.healingOnTeammates} />}
      </span>
      <span className="mono text-right text-fg-muted">{percent(player.killParticipation)}</span>
      <span className={cx("mono text-right text-fg-muted", WIDE_ONLY)}>
        {stat("gold", player.gold)}
      </span>
      <span className="mono text-right text-fg-muted">{player.cs}</span>
      <span className="flex justify-end gap-0.5 pr-0.5">
        {player.items.map((item, slot) => (
          <AssetIcon key={slot} kind="items" id={item} size={18} />
        ))}
      </span>
    </li>
  );
}

/** A map of two sides: exactly two teams, blue and red. Arena's squads are not sides, even two. */
function twoSides(detail: MatchDetail): boolean {
  if (detail.gameMode.toUpperCase() === "CHERRY" || detail.teams.length !== 2) return false;
  const ids = detail.teams.map((team) => team.teamId).sort((a, b) => a - b);
  return ids[0] === 100 && ids[1] === 200;
}

function SideDot({ teamId }: { teamId: number }) {
  return (
    <span
      aria-hidden
      className={cx(
        "size-2 shrink-0 rounded-full",
        teamId === 100 ? "bg-side-blue" : "bg-side-red",
      )}
    />
  );
}

/** Both sides at a glance: each total as `ours : theirs`, the bigger one in `fg`, over a track the
 *  player's side fills in the accent (results keep the win and loss colours, sides only a dot). */
function Sides({ mine, theirs }: { mine: TeamDetail; theirs: TeamDetail }) {
  const t = useT();
  // Dragons and barons are Summoner's Rift's: where neither side took one, as on every ARAM map,
  // a pair of zeros would only be noise.
  const objectives = [mine, theirs].some((team) => team.dragons > 0 || team.barons > 0);
  const metrics: [string, number, number, (value: number) => string][] = [
    [t("history.kills"), mine.kills, theirs.kills, String],
    [t("history.economy"), mine.gold, theirs.gold, compact],
    [t("history.towers"), mine.towers, theirs.towers, String],
    ...(objectives
      ? ([
          [t("history.dragons"), mine.dragons, theirs.dragons, String],
          [t("history.barons"), mine.barons, theirs.barons, String],
        ] as [string, number, number, (value: number) => string][])
      : []),
  ];
  return (
    <section
      aria-label={t("history.sides")}
      className="grid min-h-11 shrink-0 grid-cols-[88px_minmax(0,1fr)] items-center px-1"
    >
      <span className="flex flex-col gap-1 text-[11px] text-fg-subtle">
        <span className="flex items-center gap-1.5">
          <SideDot teamId={mine.teamId} />
          {t("history.us")}
        </span>
        <span className="flex items-center gap-1.5">
          <SideDot teamId={theirs.teamId} />
          {t("history.them")}
        </span>
      </span>
      <span className="grid grid-cols-[repeat(auto-fit,minmax(88px,1fr))] gap-3">
        {metrics.map(([label, ours, others, format]) => (
          <span key={label} className="flex min-w-0 flex-col gap-0.5">
            <span className="text-[11px] leading-3 text-fg-subtle">{label}</span>
            <span className="mono text-[12px] leading-4">
              <span className={ours > others ? "font-semibold text-fg" : "text-fg-muted"}>
                {format(ours)}
              </span>
              <span className="text-fg-subtle"> : </span>
              <span className={others > ours ? "font-semibold text-fg" : "text-fg-muted"}>
                {format(others)}
              </span>
            </span>
            <span aria-hidden className="block h-[3px] overflow-hidden rounded-pill bg-inset2">
              <span
                className="block h-full rounded-pill bg-accent"
                style={{
                  width: `${ours + others > 0 ? (ours / (ours + others)) * 100 : 50}%`,
                }}
              />
            </span>
          </span>
        ))}
      </span>
    </section>
  );
}

function TeamTable({
  team,
  mode,
  maxDamage,
  bests,
  objectives,
  sided,
  titles,
  highlight,
  onPlayer,
}: {
  team: TeamDetail;
  /** The game's mode, which a title's counts are read against (`gameTitle`). */
  mode: string;
  maxDamage: number;
  bests: Standouts;
  /** Whether to count dragons and barons. */
  objectives: boolean;
  /** A map of two sides: the head names the side, and the totals are in the bar above. */
  sided: boolean;
  /** Whether to name the title each line earned. */
  titles: boolean;
  highlight?: string;
  onPlayer?: (puuid: string) => void;
}) {
  const t = useT();
  const result = (
    <span className={cx("font-semibold", team.win ? "text-win" : "text-loss")}>
      {team.win ? t("history.victory") : t("history.defeat")}
    </span>
  );
  return (
    <section className="min-w-0">
      <header
        className={cx("mb-1.5 flex items-center px-1 text-[12px]", sided ? "gap-2" : "gap-3")}
      >
        {sided ? (
          <>
            <SideDot teamId={team.teamId} />
            <span className="text-fg-muted">
              {team.teamId === 100 ? t("live.blue") : t("live.red")}
            </span>
            {result}
          </>
        ) : (
          <>
            {result}
            <span className="mono text-fg-subtle">
              {t("history.kills")} <span className="text-fg">{team.kills}</span> ·{" "}
              {t("history.gold")} <span className="text-fg">{compact(team.gold)}</span> ·{" "}
              {t("history.towers")} <span className="text-fg">{team.towers}</span>
              {objectives && (
                <>
                  {" "}
                  · {t("history.dragons")} <span className="text-fg">{team.dragons}</span> ·{" "}
                  {t("history.barons")} <span className="text-fg">{team.barons}</span>
                </>
              )}
            </span>
          </>
        )}
        {team.bans.length > 0 && (
          <span className="ml-auto flex items-center gap-1" title={t("live.bans")}>
            {team.bans.map((id) => (
              <ChampionIcon key={id} id={id} size={18} className="grayscale" />
            ))}
          </span>
        )}
      </header>
      <HeaderRow />
      <ol className="flex flex-col gap-0.5">
        {team.players.map((player) => (
          <PlayerRow
            key={player.puuid || player.championId}
            player={player}
            maxDamage={maxDamage}
            bests={bests}
            highlight={player.puuid === highlight}
            title={titles ? gameTitle(player, team.players, mode) : null}
            onPlayer={onPlayer}
          />
        ))}
      </ol>
    </section>
  );
}

export function MatchDetailView({
  detail,
  highlight,
  titles = false,
  onPlayer,
}: {
  detail: MatchDetail;
  highlight?: string;
  /** Name each line's roast title (`general.titles`). */
  titles?: boolean;
  onPlayer?: (puuid: string) => void;
}) {
  const maxDamage = Math.max(
    0,
    ...detail.teams.flatMap((team) => team.players.map((player) => player.damage)),
  );
  // Dragons and barons are Summoner's Rift's: where neither side took one, as on every ARAM map,
  // a pair of zeros would only be noise.
  const objectives = detail.teams.some((team) => team.dragons > 0 || team.barons > 0);
  const bests = standouts(detail);
  // The team of the player whose history this is comes first; the rest keep their order.
  const mine = (team: TeamDetail) => team.players.some((player) => player.puuid === highlight);
  const teams = [...detail.teams].sort((a, b) => Number(mine(b)) - Number(mine(a)));
  const sided = twoSides(detail);
  return (
    <div className="@container flex flex-col gap-4">
      {sided && teams[0] && teams[1] && <Sides mine={teams[0]} theirs={teams[1]} />}
      {teams.map((team) => (
        <TeamTable
          key={team.teamId}
          team={team}
          mode={detail.gameMode}
          maxDamage={maxDamage}
          bests={bests}
          objectives={objectives}
          sided={sided}
          titles={titles}
          highlight={highlight}
          onPlayer={onPlayer}
        />
      ))}
    </div>
  );
}
