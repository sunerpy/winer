// 本局表现 (DESIGN.md › History): the selected game's own line as the personal share card reads it
// (`matchCard`). The champion, its name and level and the K/D/A as the hero figure; the crest (the
// grade's letter over the score, MVP or SVP on its top vertex), the 称号 as a ribbon, what earned it
// and the grade's quip; the feats; the card's six figures, each with the line's place in the game
// and a bar against the game's highest; the augments by name where the mode has them. The list's
// summary draws it at once and the scoreboard completes it: the places, the reason and a roast
// title need the whole game.
import {
  type MatchDetail,
  type MatchSummary,
  type PlayerLine,
  type TierTone,
  compact,
  percent,
} from "@winer/shared";
import { Diamond, Flame, Info } from "lucide-react";
import { useId, useMemo } from "react";

import { FeatChips } from "../../game/Feats";
import { AugmentIcon, ChampionIcon } from "../../game/icons";
import { Crest, TONE_TEXT, gradeTone } from "../../game/marks";
import { KdaValue } from "../../game/stats";
import { cx } from "../../lib/cx";
import { type MessageKey, type Translate, useLanguage, useT } from "../../lib/i18n";
import { resolveCover } from "../../lib/appearance";
import { assetUrl } from "../../lib/assets";
import { baseSplashes } from "../../lib/splashes";
import { useCatalog, useLive, useSettings, useStore } from "../../lib/store";
import { useAsync } from "../../lib/useAsync";
import { TIER_NAMES } from "../../lib/tiers";
import { Skeleton } from "../../ui";
import { type MatchCard, type StatCell, matchCard } from "./share/model";

/** Each grade's quip, S+ first, as the personal card prints it (`share/model.ts`). */
const QUIPS: readonly MessageKey[] = [
  "grade.quip.0",
  "grade.quip.1",
  "grade.quip.2",
  "grade.quip.3",
  "grade.quip.4",
  "grade.quip.5",
  "grade.quip.6",
  "grade.quip.7",
];

/** The Rift's modes, whose six figures end on CS and vision (the card's own rule). */
const isRift = (mode: string) => ["CLASSIC", "SWIFTPLAY"].includes(mode.toUpperCase());

/** The card's six figures from the list's summary alone, without places or bars until the
 *  scoreboard comes: on the Rift 伤害 承伤 经济 参团 补刀 视野; elsewhere 治疗 and 助攻 for the last
 *  two, the CS left to the scoreboard. */
function summaryCells(line: PlayerLine, mode: string, t: Translate): StatCell[] {
  const values: [MessageKey, string][] = [
    ["share.stat.damage", compact(line.damage)],
    ["share.stat.taken", compact(line.damageTaken)],
    ["share.stat.gold", compact(line.gold)],
    ["share.stat.kp", percent(line.killParticipation)],
    ...(isRift(mode)
      ? ([
          ["share.stat.cs", String(line.cs)],
          ["share.stat.vision", String(line.vision)],
        ] as [MessageKey, string][])
      : ([
          ["share.stat.healing", compact(line.healing)],
          ["share.stat.assists", String(line.assists)],
        ] as [MessageKey, string][])),
  ];
  return values.map(([label, value]) => ({
    label: t(label),
    value,
    place: null,
    rank: null,
    best: false,
    ratio: null,
  }));
}

/** One of the six: its label and the line's place (`第1` in amber when the line holds it alone),
 *  the value with what qualifies it, and a bar against the game's highest, the lighter accent
 *  unless it is the game's highest. */
function Figure({ cell, sub }: { cell: StatCell; sub: string | null }) {
  const id = useId();
  return (
    <div
      role="group"
      aria-labelledby={id}
      className="flex min-w-0 flex-col justify-center gap-1 bg-inset px-2.5 py-2"
    >
      <span className="flex items-baseline justify-between gap-2 text-[11px] leading-4">
        <span id={id} className="truncate text-fg-subtle">
          {cell.label}
        </span>
        {cell.place && (
          <span
            className={cx(
              "mono shrink-0",
              cell.best ? "font-semibold text-best" : "text-fg-subtle",
            )}
          >
            {cell.place}
          </span>
        )}
      </span>
      <span className="flex min-w-0 items-baseline gap-1.5">
        <span className="mono text-[16px] leading-5 font-semibold text-fg">{cell.value}</span>
        {sub && <span className="mono truncate text-[11px] text-fg-subtle">{sub}</span>}
      </span>
      <span aria-hidden className="block h-[3px] overflow-hidden rounded-pill bg-inset2">
        {cell.ratio !== null && (
          <span
            className={cx("block h-full rounded-pill", cell.best ? "bg-best" : "bg-accent/55")}
            style={{ width: `${Math.max(4, cell.ratio * 100)}%` }}
          />
        )}
      </span>
    </div>
  );
}

/** The 称号 as the cards' ribbon: flat `accent-soft` with the accent's 3px edge on the left and a
 *  notch on the right; a flame for a roast title, a diamond in the grade's tone for its name. */
function Ribbon({ text, roast, tone }: { text: string; roast: boolean; tone: TierTone }) {
  return (
    <span className="relative inline-flex h-6 max-w-full min-w-0 items-center gap-1.5 bg-accent-soft pr-5 pl-2.5 [clip-path:polygon(0_0,100%_0,calc(100%_-_8px)_50%,100%_100%,0_100%)]">
      <span aria-hidden className="absolute inset-y-0 left-0 w-[3px] bg-accent" />
      {roast ? (
        <Flame size={14} strokeWidth={2.2} aria-hidden className="shrink-0 text-warning" />
      ) : (
        <Diamond
          size={11}
          strokeWidth={2.4}
          aria-hidden
          className={cx("shrink-0", TONE_TEXT[tone])}
        />
      )}
      <span className="truncate text-[14px] leading-5 font-bold text-fg">{text}</span>
    </span>
  );
}

/** The 称号 and its reason while the scoreboard that words them is on its way. */
function RibbonSkeleton() {
  return (
    <span aria-hidden className="flex flex-col gap-2">
      <Skeleton className="h-6 w-28" />
      <Skeleton className="h-3 w-44" />
    </span>
  );
}

/** The evaluation, in the personal card's words: the crest (grade, score, award), the 称号 with
 *  what earned it, the quip (led by the grade's own name under a roast title), then the feats. */
function Verdict({
  line,
  card,
  waiting,
}: {
  line: PlayerLine;
  card: MatchCard | null;
  /** The scoreboard is on its way: what only it can say waits for it. */
  waiting: boolean;
}) {
  const t = useT();
  const language = useLanguage();
  if (line.remake)
    return (
      <p className="flex min-w-0 items-center gap-1.5 text-[12px] text-fg-muted">
        <Info size={14} strokeWidth={2} aria-hidden className="shrink-0 text-info" />
        {t("history.remakeNoScore")}
      </p>
    );
  const feats = line.feats.length > 0 && (
    <span className="mt-0.5 flex min-w-0">
      <FeatChips feats={line.feats} limit={3} />
    </span>
  );
  // A client's copy of the list has no score: the scoreboard brings it, or nothing does.
  if (line.score === null || line.grade === null)
    return waiting ? (
      <div aria-busy className="flex min-w-0 items-center gap-4">
        <Skeleton className="h-[70px] w-16 shrink-0" />
        <RibbonSkeleton />
      </div>
    ) : (
      feats || null
    );
  const grade = line.grade;
  const tone = gradeTone(grade);
  // The scoreboard's words once it is in. Until it comes the reason, and a roast title in the
  // name's place, wait for it; if it cannot come, the score alone gives the grade's name and quip.
  const pending = !card && waiting;
  const ribbon = card
    ? card.ribbon
    : pending
      ? null
      : { text: TIER_NAMES.grades[language][grade] ?? "", roast: false };
  const why = card?.why?.text ?? null;
  const quoted = card
    ? (card.evaluation?.quoted ?? null)
    : pending
      ? null
      : t("share.quote", { text: t(QUIPS[grade] ?? "grade.quip.0") });
  const lead = card?.evaluation?.grade?.text ?? null;
  return (
    <div className="flex min-w-0 items-center gap-4">
      <Crest grade={grade} score={line.score.toFixed(1)} award={line.award} />
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        {pending ? (
          <RibbonSkeleton />
        ) : (
          ribbon && (
            <div className="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-1">
              <Ribbon text={ribbon.text} roast={ribbon.roast} tone={tone} />
              {why && <span className="min-w-0 text-[12px] leading-4 text-fg-muted">{why}</span>}
            </div>
          )
        )}
        {quoted && (
          <p className="text-[12px] leading-4 text-fg-subtle">
            {lead && <span className={cx("mr-1.5 font-medium", TONE_TEXT[tone])}>{lead}</span>}
            {quoted}
          </p>
        )}
        {feats}
      </div>
    </div>
  );
}

/** The champion, its name and level, and the K/D/A as the hero figure. */
function Numbers({ line }: { line: PlayerLine }) {
  const t = useT();
  const catalog = useCatalog();
  const champion = catalog?.champions.get(line.championId);
  const name = champion?.shortName || champion?.name;
  const slash = <span className="px-1 text-[20px] font-normal text-fg-subtle">/</span>;
  return (
    <div className="flex min-w-0 items-center gap-4">
      {/* As wide as the crest, so the two blocks' words line up when they stack. */}
      <span className="grid w-16 shrink-0 place-items-center">
        <ChampionIcon id={line.championId} size={56} />
      </span>
      <div className="flex min-w-0 flex-col gap-1">
        <span className="truncate text-[12px] leading-4 text-fg-muted">
          {name}
          {name && <span className="px-1.5 text-fg-subtle">·</span>}
          {t("common.level", { level: line.championLevel })}
        </span>
        <span className="match-kda mono text-[28px] leading-8 font-semibold tracking-tight whitespace-nowrap text-fg">
          {line.kills}
          {slash}
          <span className="text-loss">{line.deaths}</span>
          {slash}
          {line.assists}
        </span>
        <span className="flex items-baseline gap-1.5 text-[12px] leading-4 text-fg-subtle">
          {t("common.kda")}
          <KdaValue kills={line.kills} deaths={line.deaths} assists={line.assists} />
        </span>
      </div>
    </div>
  );
}

/** Keep a pinned cover and the landscape themes. For automatic champion art the
 *  game's own splash replaces the bundled cover once it is available. */
function MatchSplash({ championId }: { championId: number }) {
  const { theme, cover } = useSettings().appearance;
  const store = useStore();
  const connected = useLive((snapshot) => snapshot.connection.status === "connected");
  const art = resolveCover(theme, cover);
  const automatic =
    connected &&
    cover === "auto" &&
    championId > 0 &&
    art !== "none" &&
    art !== "aurora" &&
    art !== "mist" &&
    art !== "arcade";
  const skins = useAsync(() => baseSplashes(store), [store], automatic);
  if (art === "none") return null;
  const url = automatic ? assetUrl(skins.data?.get(championId)) : undefined;
  return (
    <div aria-hidden className="match-splash">
      {url && (
        <img
          key={url}
          alt=""
          draggable={false}
          src={url}
          onError={(event) => {
            event.currentTarget.hidden = true;
          }}
        />
      )}
    </div>
  );
}

/** 本局表现. Narrow, the hero figure and the verdict sit side by side over a row of the six
 *  figures; from 680px of section (a pane of about 720px) the two stack and the figures take the
 *  right as a 3 × 2 grid, so the top keeps no empty corner. */
export function Performance({
  game,
  line,
  detail,
  waiting,
  puuid,
  titles,
}: {
  game: MatchSummary;
  /** The player's own line: the scoreboard's once it is in, the list's before. */
  line: PlayerLine;
  detail: MatchDetail | undefined;
  waiting: boolean;
  puuid: string;
  titles: boolean;
}) {
  const t = useT();
  const language = useLanguage();
  const catalog = useCatalog();
  const card = useMemo(
    () =>
      detail
        ? matchCard({
            game,
            detail,
            puuid,
            catalog,
            titles,
            showMine: false,
            showOthers: false,
            region: "",
            t,
            language,
          })
        : null,
    [game, detail, puuid, catalog, titles, t, language],
  );
  const mode = detail?.gameMode ?? game.gameMode;
  const minutes = Math.max(1, (detail?.duration ?? game.duration) / 60);
  const cells = card?.grid ?? summaryCells(line, mode, t);
  // What qualifies a figure: the damage's share of the team's, the CS a minute.
  const sub = (cell: StatCell) =>
    cell.label === t("share.stat.damage") && line.damageShare !== null
      ? percent(line.damageShare)
      : cell.label === t("share.stat.cs")
        ? t("history.csPerMinute", { n: (line.cs / minutes).toFixed(1) })
        : null;
  const figures = !line.remake;
  return (
    <section
      aria-label={t("history.hero")}
      className="match-performance @container flex shrink-0 flex-col gap-1.5"
    >
      <h3 className="eyebrow">{t("history.hero")}</h3>
      <div className="overflow-hidden rounded-10 bg-inset hairline">
        <div
          className={cx(
            "grid",
            figures && "@[680px]:grid-cols-[minmax(0,3fr)_minmax(16.5rem,2fr)]",
          )}
        >
          <div
            className={cx(
              "match-highlights grid content-center gap-x-6 gap-y-3 p-3 @[600px]:grid-cols-[auto_minmax(0,1fr)] @[600px]:items-center",
              figures && "@[680px]:grid-cols-1",
            )}
          >
            <MatchSplash championId={line.championId} />
            <Numbers line={line} />
            <div
              className={cx(
                "min-w-0 @[600px]:border-l @[600px]:border-border @[600px]:pl-6",
                figures && "@[680px]:border-l-0 @[680px]:pl-0",
              )}
            >
              <Verdict line={line} card={card} waiting={waiting} />
            </div>
          </div>
          {figures && (
            // Hairlines between the cells in any arrangement: the grid's gaps over a border ground.
            <div className="match-figures grid grid-cols-3 gap-px border-t border-border bg-border @[560px]:grid-cols-6 @[680px]:grid-cols-3 @[680px]:border-t-0 @[680px]:border-l">
              {cells.map((cell) => (
                <Figure key={cell.label} cell={cell} sub={sub(cell)} />
              ))}
            </div>
          )}
        </div>
        {line.augments.length > 0 && (
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5 border-t border-border px-3 py-2">
            <span className="text-[11px] text-fg-subtle">{t("history.augments")}</span>
            {line.augments.map((id) => (
              <span key={id} className="flex min-w-0 items-center gap-1.5">
                <AugmentIcon id={id} size={20} />
                {/* The icon already names it to a screen reader. */}
                <span aria-hidden className="truncate text-[12px] text-fg-muted">
                  {catalog?.augments.get(id)?.name ?? `#${id}`}
                </span>
              </span>
            ))}
          </div>
        )}
      </div>
    </section>
  );
}
