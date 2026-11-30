// Small marks the History list, the selected game and the scoreboard share: the award chip, the
// result's dot, the grade hexagon and crest, the feat pips and the two sides' tug bar.
import {
  GRADE_LETTERS,
  tierTone,
  type Award,
  type Feat,
  type MatchSummary,
  type TierTone,
} from "@winer/shared";

import { cx } from "../lib/cx";
import { FEATS, type FeatLook, type FeatTone } from "../lib/feats";
import { type Translate, useLanguage, useT } from "../lib/i18n";
import { TIER_NAMES } from "../lib/tiers";

/** A game's result as the player had it (`pages/history/look.ts` words it). */
export type Outcome = "win" | "loss" | "remake";

/** A game's result as the player had it: an Arena place, the first four counting as a win. */
export function outcome(game: MatchSummary, t: Translate): { tone: Outcome; word: string } {
  const line = game.line;
  if (line.remake) return { tone: "remake", word: t("common.remake") };
  if (line.placement !== null)
    return {
      tone: line.placement <= 4 ? "win" : "loss",
      word: t("history.placement", { n: line.placement }),
    };
  return line.win
    ? { tone: "win", word: t("history.victory") }
    : { tone: "loss", word: t("history.defeat") };
}

/** A score's colour, as the scoreboard's: the MVP's in winer's gold, a high one in `fg`, a low one
 *  faint. */
export function scoreTone(score: number, award: Award | null): string {
  if (award === "mvp") return "text-brand-text";
  if (score >= 7.5) return "text-fg";
  if (score < 4.5) return "text-fg-subtle";
  return "text-fg-muted";
}

/** The single-game grades, S+ to F (`rating::GAME_GRADES` and the F under them). */
export const GRADE_COUNT = 8;

export function gradeTone(grade: number): TierTone {
  return tierTone(grade, GRADE_COUNT);
}

/** A grade's ink by where it sits between best and worst, as the share cards colour it. */
export const TONE_TEXT: Record<TierTone, string> = {
  best: "text-accent-text",
  good: "text-win",
  middle: "text-fg-muted",
  weak: "text-warning",
  worst: "text-loss",
};

/** The hexagon's plate and outline in the same tone. */
const TONE_PLATE: Record<TierTone, string> = {
  best: "fill-accent-soft stroke-accent",
  good: "fill-win-soft stroke-win",
  middle: "fill-inset stroke-border-strong",
  weak: "fill-warning-soft stroke-warning",
  worst: "fill-loss-soft stroke-loss",
};

/** A pointy-top hexagon on a 20 × 22 box, the share cards' crest. */
const HEXAGON = "M10 1.2 L18.4 6.1 L18.4 15.9 L10 20.8 L1.6 15.9 L1.6 6.1 Z";

/** MVP as a solid chip in winer's gold (the mark's, whatever the accent), SVP a neutral one: the
 *  scoreboard's, everywhere. Words at 11px, as every word is. */
export function AwardChip({ award, className }: { award: Award; className?: string }) {
  const t = useT();
  return (
    <span
      title={t(award === "mvp" ? "history.awardMvp" : "history.awardSvp")}
      className={cx(
        "inline-flex h-4 shrink-0 items-center rounded-4 px-1 text-[11px] leading-none font-bold",
        award === "mvp" ? "bg-brand text-brand-fg" : "bg-fg/15 text-fg",
        className,
      )}
    >
      {award === "mvp" ? "MVP" : "SVP"}
    </span>
  );
}

/** The result's one mark beside its word: a dot in its colour, a ring for a remake. */
export function ResultDot({ tone }: { tone: Outcome }) {
  return (
    <span
      aria-hidden
      className={cx(
        "size-1.5 shrink-0 rounded-full",
        tone === "win"
          ? "bg-win"
          : tone === "loss"
            ? "bg-loss"
            : "border-[1.5px] border-fg-subtle bg-transparent",
      )}
    />
  );
}

export function resultText(tone: Outcome): string {
  return tone === "win" ? "text-win" : tone === "loss" ? "text-loss" : "text-fg-muted";
}

/** A grade's letter in a small hexagon of its tone, as the full-game card's rows draw it: the letter
 *  at 11px, as every word is, and the hexagon 20px wide so S+ keeps about 1.7px inside its stroke
 *  (18px left it 0.9px); the grade and its name are the tooltip. */
export function GradeHex({ grade, size = 20 }: { grade: number; size?: number }) {
  const t = useT();
  const language = useLanguage();
  const letter = GRADE_LETTERS[grade] ?? "F";
  const tone = gradeTone(grade);
  const label = t("rating.grade", {
    grade: letter,
    name: TIER_NAMES.grades[language][grade] ?? "",
  });
  return (
    <span
      title={label}
      className={cx("relative inline-grid shrink-0 place-items-center", TONE_TEXT[tone])}
      style={{ width: size, height: Math.round(size * 1.1) }}
    >
      <svg viewBox="0 0 20 22" aria-hidden className="absolute inset-0 size-full overflow-visible">
        <path d={HEXAGON} strokeWidth={1.3} strokeLinejoin="round" className={TONE_PLATE[tone]} />
      </svg>
      <span aria-hidden className="relative text-[11px] leading-none font-bold tracking-tight">
        {letter}
      </span>
      <span className="sr-only">{label}</span>
    </span>
  );
}

/** 本局表现's crest: the grade's letter over the score in a hexagon of the grade's tone, the award
 *  as a tab on its top vertex, as on the personal card. S+ is written as the cards write it, its
 *  `+` smaller and raised. */
export function Crest({
  grade,
  score,
  award,
}: {
  grade: number;
  score: string;
  award: Award | null;
}) {
  const t = useT();
  const language = useLanguage();
  const letter = GRADE_LETTERS[grade] ?? "F";
  const tone = gradeTone(grade);
  const [main, raised] = letter.endsWith("+") ? [letter.slice(0, -1), "+"] : [letter, ""];
  return (
    <span
      role="img"
      aria-label={`${t("rating.grade", { grade: letter, name: TIER_NAMES.grades[language][grade] ?? "" })} · ${t("history.score")} ${score}${award ? ` · ${award.toUpperCase()}` : ""}`}
      className="relative grid h-[70px] w-16 shrink-0 place-items-center"
    >
      <svg viewBox="0 0 20 22" aria-hidden className="absolute inset-0 size-full overflow-visible">
        <path d={HEXAGON} strokeWidth={0.55} strokeLinejoin="round" className={TONE_PLATE[tone]} />
      </svg>
      <span aria-hidden className="relative flex flex-col items-center gap-0.5 pt-0.5">
        <span
          className={cx(
            "flex items-start text-[22px] leading-none font-bold tracking-tight",
            TONE_TEXT[tone],
          )}
        >
          {main}
          {raised && <span className="ml-px text-[12px] leading-none">{raised}</span>}
        </span>
        <span className="mono text-[12px] leading-none font-semibold text-fg">{score}</span>
      </span>
      {award && <AwardChip award={award} className="absolute -top-1.5" />}
    </span>
  );
}

/** Every feat's tint, as Feats.tsx draws them (its TONE, which it does not export). */
const FEAT_TONE: Record<FeatTone, string> = {
  double: "bg-feat-double-soft text-feat-double",
  triple: "bg-feat-triple-soft text-feat-triple",
  quadra: "bg-feat-quadra-soft text-feat-quadra",
  penta:
    "bg-linear-to-r from-feat-penta-strong to-feat-penta-soft text-feat-penta shadow-[inset_0_0_0_1px_var(--feat-penta)]",
  legend:
    "bg-linear-to-r from-feat-legend-strong to-feat-legend-soft text-feat-legend shadow-[inset_0_0_0_1px_var(--feat-legend)]",
  blood: "bg-feat-blood-soft text-feat-blood",
  best: "bg-best-soft text-best",
  away: "bg-danger-soft text-danger",
};

/** The scoreboard's feat marks at 16px (FeatMarks is 18): the first `limit`, then `+N` naming the
 *  rest on hover, digits at 10px. Name and reason are each mark's tooltip and its screen-reader
 *  text. */
export function FeatPips({ feats, limit = 3 }: { feats: readonly Feat[]; limit?: number }) {
  const t = useT();
  if (feats.length === 0) return null;
  const label = (look: FeatLook) => t("feat.label", { name: t(look.name), why: t(look.why) });
  const shown = feats.length > limit ? feats.slice(0, limit - 1) : feats;
  const rest = feats.slice(shown.length);
  return (
    <span aria-label={t("feat.list")} className="flex shrink-0 items-center gap-0.5">
      {shown.map((feat) => {
        const look = FEATS[feat];
        const Icon = typeof look.icon === "number" ? null : look.icon;
        return (
          <span
            key={feat}
            title={label(look)}
            className={cx(
              "relative inline-grid size-4 shrink-0 place-items-center rounded-4",
              FEAT_TONE[look.tone],
            )}
          >
            {Icon ? (
              <Icon size={10} strokeWidth={2.4} aria-hidden />
            ) : (
              <span aria-hidden className="mono text-[10px] leading-none font-bold">
                {look.icon as number}
              </span>
            )}
            <span className="sr-only">{label(look)}</span>
          </span>
        );
      })}
      {rest.length > 0 && (
        <span
          title={rest.map((feat) => t(FEATS[feat].name)).join(" · ")}
          className="mono relative inline-grid h-4 shrink-0 place-items-center rounded-4 bg-fg/8 px-1 text-[10px] leading-none text-fg-muted"
        >
          <span aria-hidden>+{rest.length}</span>
          <span className="sr-only">{rest.map((feat) => label(FEATS[feat])).join("；")}</span>
        </span>
      )}
    </span>
  );
}

/** Both sides' share of one total as a tug of war: the player's side from the left in the accent,
 *  the other from the right in a neutral, the legend's two swatches; a thin tick across the middle
 *  shows which side of half the split falls. */
export function TugBar({ ours, theirs }: { ours: number; theirs: number }) {
  const share = ours + theirs > 0 ? ours / (ours + theirs) : 0.5;
  return (
    <span aria-hidden className="relative flex h-1 w-full gap-[2px]">
      <span className="block h-full rounded-pill bg-accent" style={{ flex: `${share} 1 0%` }} />
      <span
        className="block h-full rounded-pill bg-fg-subtle/35"
        style={{ flex: `${1 - share} 1 0%` }}
      />
      <span className="absolute -inset-y-[3px] left-1/2 w-px -translate-x-1/2 bg-fg/35" />
    </span>
  );
}

/** The legend's swatch of a side, the bar's own colour. */
export function SideSwatch({ ours }: { ours: boolean }) {
  return (
    <span
      aria-hidden
      className={cx("h-1 w-3 shrink-0 rounded-pill", ours ? "bg-accent" : "bg-fg-subtle/35")}
    />
  );
}
