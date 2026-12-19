// One game in a history list, from the player's point of view (DESIGN.md › History): the History
// page's one column and the overview's 近期对局 draw it, and the list beside the selected game
// shares its pieces, the champion with its level and the time with its tooltip.
import {
  GRADE_LETTERS,
  type Language,
  type MatchSummary,
  compact,
  gameLength,
  relativeTime,
} from "@winer/shared";

import { cx } from "../lib/cx";
import { useLanguage, useT } from "../lib/i18n";
import { useCatalog } from "../lib/store";
import { TIER_NAMES } from "../lib/tiers";
import { Lamp, Skeleton } from "../ui";
import { FeatChips } from "./Feats";
import { AssetIcon, AugmentIcon, ChampionIcon } from "./icons";
import { AwardChip, ResultDot, outcome, resultText, scoreTone } from "./marks";
import { RoleChip } from "./roles";
import { KdaValue } from "./stats";

const DAY = 86_400_000;

export function queueName(
  queueId: number,
  gameMode: string,
  catalog: ReturnType<typeof useCatalog>,
  fallback: string,
): string {
  return catalog?.queues.get(queueId)?.name || gameMode || fallback;
}

const pad = (value: number) => String(value).padStart(2, "0");

/** `11-28`, or `2025-11-28` in another year than `now`'s. */
function dayOf(at: number, now: number): string {
  const date = new Date(at);
  const day = `${date.getMonth() + 1}-${pad(date.getDate())}`;
  return date.getFullYear() === new Date(now).getFullYear() ? day : `${date.getFullYear()}-${day}`;
}

/** `3 小时前` inside a week, the date after it. */
export function playedAt(startedAt: number, now: number, language: Language): string {
  return now - startedAt < 7 * DAY ? relativeTime(startedAt, now, language) : dayOf(startedAt, now);
}

/** `11-28 23:24 · 16分39秒`: when the game started, to the minute, and how long it ran. */
export function startStamp(game: MatchSummary, now: number, language: Language): string {
  const date = new Date(game.startedAt);
  const time = `${pad(date.getHours())}:${pad(date.getMinutes())}`;
  return `${dayOf(game.startedAt, now)} ${time} · ${gameLength(game.duration, language)}`;
}

/** When and how long: the age and the length, short (`23分`), full (`23分12秒`) or left out; the
 *  start to the minute and the full length are its tooltip. The separator is a narrow dot in the
 *  UI face, not three mono cells. */
export function Played({
  game,
  now,
  length,
  className,
}: {
  game: MatchSummary;
  now: number;
  length: "short" | "full" | null;
  className?: string;
}) {
  const t = useT();
  const language = useLanguage();
  return (
    <span
      title={startStamp(game, now, language)}
      className={cx("mono text-[11px] leading-none whitespace-nowrap text-fg-subtle", className)}
    >
      {playedAt(game.startedAt, now, language)}
      {length !== null && (
        <>
          <span className="px-1 font-ui">·</span>
          {length === "full"
            ? gameLength(game.duration, language)
            : t("history.lengthShort", { m: Math.floor(game.duration / 60) })}
        </>
      )}
    </span>
  );
}

/** The champion with its level inside the picture's corner, on a solid plate: a translucent one on
 *  artwork cannot be read. */
export function Portrait({
  championId,
  level,
  size,
  "aria-hidden": hidden,
}: {
  championId: number;
  level: number;
  size: 36 | 40;
  "aria-hidden"?: boolean;
}) {
  return (
    <span
      aria-hidden={hidden || undefined}
      className={cx("relative grid shrink-0", size === 40 ? "size-10" : "size-9")}
    >
      <ChampionIcon id={championId} size={size} />
      <span
        aria-hidden
        className="mono absolute right-0 bottom-0 rounded-tl-4 rounded-br-6 bg-raised px-[3px] text-[11px] leading-[13px] text-fg-muted"
      >
        {level}
      </span>
    </span>
  );
}

/** `11/2/9` in mono, the deaths in the loss colour; `spaced` puts room around the slashes. */
export function KdaLine({
  line,
  spaced = false,
  className,
}: {
  line: MatchSummary["line"];
  spaced?: boolean;
  className?: string;
}) {
  const slash = <span className="text-fg-subtle">{spaced ? " / " : "/"}</span>;
  return (
    <span className={cx("mono text-[13px] leading-[18px] whitespace-nowrap text-fg", className)}>
      {line.kills}
      {slash}
      <span className="text-loss">{line.deaths}</span>
      {slash}
      {line.assists}
    </span>
  );
}

/** A grade's letter, its name the tooltip. */
export function GradeLetter({ grade, className }: { grade: number; className?: string }) {
  const t = useT();
  const language = useLanguage();
  return (
    <span
      title={t("rating.grade", {
        grade: GRADE_LETTERS[grade] ?? "",
        name: TIER_NAMES.grades[language][grade] ?? "",
      })}
      className={cx("font-semibold", className)}
    >
      {GRADE_LETTERS[grade]}
    </span>
  );
}

/** A row's place while its games are on their way: the picture and two lines. */
export function MatchRowSkeleton() {
  return (
    <div className="flex h-16 items-center gap-4 px-4">
      <Skeleton className="size-10 shrink-0" />
      <span className="flex min-w-0 flex-1 flex-col gap-2">
        <Skeleton className="h-3 w-2/5" />
        <Skeleton className="h-2.5 w-1/4" />
      </span>
    </div>
  );
}

/** One game, 64px tall and edge to edge (the list draws the hairlines between rows): the champion
 *  with its level, the result's dot and word with MVP or SVP after it and the queue, the time with
 *  the feats, K/D/A over the KDA, score and grade, farm and damage where the row is 760px wide,
 *  then spells and runes (or augments) and the items (from 640px). A button: choosing it opens the
 *  game; selected, it is `accent-soft` with the accent's bar inset on its left. */
export function MatchRow({
  game,
  selected = false,
  onSelect,
  dense = false,
  fresh = false,
  now = Date.now(),
}: {
  game: MatchSummary;
  selected?: boolean;
  onSelect?: () => void;
  /** Overview's short list: no spells, runes or items, two feats. */
  dense?: boolean;
  /** Came in since the list was last shown, not looked at yet. */
  fresh?: boolean;
  now?: number;
}) {
  const t = useT();
  const catalog = useCatalog();
  const line = game.line;
  const result = outcome(game, t);
  const minutes = Math.max(1, game.duration / 60);
  return (
    // The row's own container: its columns follow its width, wherever it is put.
    <div className="@container min-w-0">
      <button
        type="button"
        onClick={onSelect}
        aria-pressed={onSelect ? selected : undefined}
        className={cx(
          "relative grid h-16 w-full min-w-0 items-center gap-x-4 px-4 text-left transition-colors duration-150 ease-out focus-visible:-outline-offset-2",
          dense
            ? "grid-cols-[40px_minmax(0,1fr)_auto] @[760px]:grid-cols-[40px_minmax(0,1fr)_auto_auto]"
            : "grid-cols-[40px_minmax(0,1fr)_auto_auto] @[760px]:grid-cols-[40px_minmax(0,1fr)_auto_auto_auto]",
          selected ? "bg-accent-soft" : "hover-wash",
        )}
      >
        {selected && (
          <span
            aria-hidden
            className="absolute top-3.5 bottom-3.5 left-1 w-[3px] rounded-pill bg-accent"
          />
        )}
        <Portrait championId={line.championId} level={line.championLevel} size={40} />
        <span className="flex min-w-0 flex-col gap-1">
          <span className="flex h-[18px] min-w-0 items-center gap-1.5">
            <ResultDot tone={result.tone} />
            <span
              className={cx(
                "shrink-0 text-[13px] leading-none font-semibold",
                resultText(result.tone),
              )}
            >
              {result.word}
            </span>
            {line.award && <AwardChip award={line.award} />}
            <span className="min-w-0 truncate text-[12.5px] text-fg">
              {queueName(game.queueId, game.gameMode, catalog, t("common.unknownQueue"))}
            </span>
          </span>
          <span className="flex h-[18px] min-w-0 items-center gap-2">
            {/* Named, so the row's button says what the dot shows. */}
            {fresh && <Lamp tone="accent" size={6} label={t("history.newGame")} />}
            <Played game={game} now={now} length="full" className="shrink-0" />
            <RoleChip role={line.role} />
            <FeatChips feats={line.feats} limit={dense ? 2 : 3} />
          </span>
        </span>
        <span className="flex flex-col items-end gap-1">
          <KdaLine line={line} spaced />
          <span className="flex items-baseline gap-1 text-[11px] leading-4 whitespace-nowrap text-fg-subtle">
            KDA <KdaValue kills={line.kills} deaths={line.deaths} assists={line.assists} />
            {line.score !== null && (
              <>
                <span className="px-0.5 font-ui">·</span>
                <span className={cx("mono font-medium", scoreTone(line.score, line.award))}>
                  {line.score.toFixed(1)}
                </span>
                {line.grade !== null && <GradeLetter grade={line.grade} />}
              </>
            )}
          </span>
        </span>
        <span className="mono hidden flex-col items-end gap-1 text-[11px] leading-4 whitespace-nowrap text-fg-subtle @[760px]:flex">
          <span>
            {t("history.cs")} <span className="text-fg">{line.cs}</span> ·{" "}
            {(line.cs / minutes).toFixed(1)}
          </span>
          <span>
            {t("history.damage")} <span className="text-fg">{compact(line.damage)}</span>
          </span>
        </span>
        {!dense && (
          <span className="flex items-center gap-2">
            {line.augments.length > 0 ? (
              // Augment modes (Hextech ARAM, Arena) have no runes: their augments take that place.
              <span className="flex items-center gap-1">
                <span className="flex flex-col gap-0.5">
                  <AssetIcon kind="spells" id={line.spells[0]} size={16} />
                  <AssetIcon kind="spells" id={line.spells[1]} size={16} />
                </span>
                <span
                  className={cx(
                    "grid gap-0.5",
                    line.augments.length > 4 ? "grid-cols-3" : "grid-cols-2",
                  )}
                >
                  {line.augments.map((id) => (
                    <AugmentIcon key={id} id={id} size={16} />
                  ))}
                </span>
              </span>
            ) : (
              <span className="grid grid-cols-2 gap-0.5">
                <AssetIcon kind="spells" id={line.spells[0]} size={16} />
                <AssetIcon kind="perks" id={line.keystone} size={16} />
                <AssetIcon kind="spells" id={line.spells[1]} size={16} />
                <AssetIcon kind="perks" id={line.subStyle} size={16} />
              </span>
            )}
            <span className="hidden grid-cols-4 gap-0.5 @[640px]:grid">
              {line.items.map((item, slot) => (
                <AssetIcon key={slot} kind="items" id={item} size={16} />
              ))}
            </span>
          </span>
        )}
      </button>
    </div>
  );
}
