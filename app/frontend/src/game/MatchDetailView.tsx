// The scoreboard of one game (DESIGN.md › Scoreboard): on a map of two sides both sides' totals as
// tug bars, then one hairline table a team, the player's first, under a head that names the side,
// 我方, the result and the team's kills and gold (Arena's squads keep heads of their own, with their
// totals). Every line: champion and spells; the name, its tag after it where the line has room;
// MVP or SVP, the feats, the augments and, while titles are on, the roast title it earned; K/D/A
// and KDA; the grade's hexagon beside the score; damage with its team share and a bar; taken,
// healing (with what went to teammates under it), KP, gold, CS and the seven items in one row. The
// game's best values sit in amber pills. 玩家标记: another player's mark after their name, a marked
// line's stripe in the mark's colour, and the bookmark that marks them on hover.
import {
  compact,
  percent,
  riotId,
  type MatchDetail,
  type PlayerLine,
  type PlayerNote,
  type TeamDetail,
} from "@winer/shared";
import { Flame, ShieldPlus } from "lucide-react";
import type { ReactNode } from "react";

import { cx } from "../lib/cx";
import { useLanguage, useT } from "../lib/i18n";
import { useLive, useStore } from "../lib/store";
import { GAME_TITLE, type GameTitle, gameTitle } from "../lib/tiers";
import { AssetIcon, AugmentIcon, ChampionIcon } from "./icons";
import { AwardChip, FeatPips, GradeHex, SideSwatch, TugBar } from "./marks";
import { MarkButton, markStripe, useMarkMap } from "./notes";
import { RoleChip } from "./roles";
import { KdaValue } from "./stats";

// Player · KDA · score · damage · taken · healing · KP · gold · CS · items. Taken, healing and gold
// give way first when the scoreboard is narrow; the items stay one row of seven at every width.
// 408px of fixed columns and gaps narrow (the player's column keeps 196px, 145px of it for the
// name, at 624px of scoreboard: the History pane at 1240 × 800), 582px wide, from 780px (the pane
// at 1440 × 900 has 824). The score's 60px hold the grade's 20px hexagon beside any score, 10.0 in
// its best pill included.
const COLUMNS =
  "grid-cols-[minmax(0,1fr)_58px_60px_72px_32px_30px_120px] @[780px]:grid-cols-[minmax(0,1fr)_58px_60px_92px_44px_48px_32px_44px_30px_120px]";
const WIDE_ONLY = "hidden @[780px]:block";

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
function Best({
  label,
  tight = false,
  children,
}: {
  label: string;
  /** 2px a side rather than 4: the score's pill, beside its hexagon in 60px. */
  tight?: boolean;
  children: ReactNode;
}) {
  return (
    // `relative` keeps the hidden label inside the pill; loose, it would widen the document.
    <span
      title={label}
      className={cx(
        "relative rounded-4 bg-best-soft font-semibold whitespace-nowrap text-best",
        tight ? "px-0.5" : "px-1",
      )}
    >
      {children}
      <span className="sr-only">{label}</span>
    </span>
  );
}

/** What a line healed and shielded on teammates, under its healing: the part the score's healing
 *  bonus reads. With the shields it can pass the healing above it, which counts none, so the
 *  tooltip names both parts and the glyph is a shield. */
function TeammatesHealed({
  value,
  heals,
  shields,
}: {
  value: number;
  heals: number | null;
  shields: number | null;
}) {
  const t = useT();
  const language = useLanguage();
  const n = (figure: number) => figure.toLocaleString(language);
  const label =
    heals === null && shields === null
      ? t("history.healingOnTeammates", { value: n(value) })
      : t("history.healingOnTeammatesParts", {
          heals: n(heals ?? 0),
          shields: n(shields ?? 0),
          value: n(value),
        });
  return (
    // Inline, the hidden label first: it then sits inside the cell, where a flex row's end would
    // push it a pixel past it.
    <span title={label} className="relative block text-[11px] leading-3.5 text-fg-subtle">
      <span className="sr-only">{label}</span>
      <ShieldPlus size={10} strokeWidth={2} aria-hidden className="mr-0.5 inline-block" />
      <span aria-hidden>{compact(value)}</span>
    </span>
  );
}

/** The score beside its grade's hexagon, as on the full-game card: the MVP's in winer's gold, the
 *  game's best in its amber pill, a score under 4.5 faint. */
function Score({ line, best }: { line: PlayerLine; best: boolean }) {
  const t = useT();
  if (line.score === null) return <span className="text-fg-subtle">—</span>;
  const tone =
    line.award === "mvp"
      ? "text-brand-text"
      : line.score >= 7.5
        ? "text-fg"
        : line.score < 4.5
          ? "text-fg-subtle"
          : "text-fg-muted";
  return (
    <span className="flex items-center justify-end gap-1">
      {line.grade !== null && <GradeHex grade={line.grade} />}
      {best ? (
        <span className="mono text-[13px]">
          <Best label={t("history.best.score")} tight>
            {line.score.toFixed(1)}
          </Best>
        </span>
      ) : (
        <span className={cx("mono text-[13px] font-semibold", tone)}>{line.score.toFixed(1)}</span>
      )}
    </span>
  );
}

function HeaderRow() {
  const t = useT();
  const cell = "text-[11px] leading-none text-fg-subtle";
  return (
    <div
      className={cx(
        "grid h-6 items-center gap-x-1.5 border-b border-border bg-inset pr-2 pl-2.5",
        COLUMNS,
      )}
      aria-hidden
    >
      <span className={cell}>{t("history.player")}</span>
      <span className={cx(cell, "text-right")}>KDA</span>
      <span className={cx(cell, "text-right")} title={t("history.scoreHint")}>
        {t("history.score")}
      </span>
      <span className={cx(cell, "pl-2")}>{t("history.damage")}</span>
      <span className={cx(cell, WIDE_ONLY, "text-right")}>{t("history.taken")}</span>
      <span className={cx(cell, WIDE_ONLY, "text-right")} title={t("history.healingHint")}>
        {t("history.healing")}
      </span>
      <span className={cx(cell, "text-right")}>{t("history.kp")}</span>
      <span className={cx(cell, WIDE_ONLY, "text-right")}>{t("history.gold")}</span>
      <span className={cx(cell, "text-right")}>{t("history.cs")}</span>
      <span className={cell}>{t("history.items")}</span>
    </div>
  );
}

/** The widest one character is drawn at `size` px, as Chrome on Windows draws the app's faces. In
 *  ASCII the tag's mono face is 0.6 of an em exactly, and the name's UI face (Instrument Sans) at
 *  most 1.09 for W, 0.92 for the other capitals, m, w, #, @, % and &, 0.68 for a digit (zeros in
 *  a run) and 0.61 for the rest. Anything else comes from a fallback, Microsoft YaHei for the CJK,
 *  kana, Bopomofo and the `︶`, `☆`, `※` and box drawing of a Chinese gamer name, at an em, an
 *  emoji at 1.37 (Segoe UI Emoji). A few rarer ones draw wider still (`꧁`, `Ǆ`, `Ŵ`). */
function glyphWidth(char: string, size: number, face: "ui" | "mono"): number {
  if ((char.codePointAt(0) ?? 0) > 0x7e)
    return size * (/\p{Emoji_Presentation}/u.test(char) ? 1.4 : 1);
  if (face === "mono") return size * 0.6;
  if (char === "W") return size * 1.1;
  if (/[A-Zmw#@%&]/.test(char)) return size * 0.95;
  if (/[0-9]/.test(char)) return size * 0.69;
  return size * 0.61;
}

/** The most `text` can take at `size` px in `face`: an upper bound, only ever compared with the
 *  room a line has, so a tag it lets in fits whole. */
function drawnWidth(text: string, size: number, face: "ui" | "mono"): number {
  let width = 0;
  for (const char of text) width += glyphWidth(char, size, face);
  return width;
}

/** The name in `fg`, then the tag in the faint mono where the line has room for all of it, the
 *  award and the feat pips after it: the tag gives way first and whole (never `名字#…`), the name
 *  is cut only when it alone has no room. A character drawn wider still than `glyphWidth` allows
 *  cuts the tag to `#55…`, never to a shorter tag that reads as whole. Another player's name opens
 *  their history; the Riot ID is the tooltip, and what a screen reader hears, either way. */
function Name({
  player,
  pips,
  trailing = 0,
  onPlayer,
}: {
  player: PlayerLine;
  /** The feat pips that follow the name on its row. */
  pips: number;
  /** Pixels more that follow it on the row (the mark, its gap included). */
  trailing?: number;
  onPlayer?: (puuid: string) => void;
}) {
  const t = useT();
  const full = riotId(player.name) || t("common.hidden");
  const gameName = player.name?.gameName || t("common.hidden");
  const tag = player.name?.tagLine ? `#${player.name.tagLine}` : "";
  // The row's container is the name's column (`@container/name`): `100cqw` is its width. Under
  // the room the row needs, the tag's width is pushed below zero and clamped there.
  const room =
    drawnWidth(gameName, 13, "ui") +
    drawnWidth(tag, 11, "mono") +
    (player.award ? 6 + 34 : 0) +
    (pips > 0 ? 6 + pips * 18 : 0) +
    trailing +
    4;
  const words = (
    <>
      <span className="min-w-0 truncate text-fg">{gameName}</span>
      {tag && (
        <span
          className="mono shrink-[1000] truncate text-[11px] text-fg-subtle"
          style={{ maxWidth: `max(0px, calc((100cqw - ${Math.ceil(room)}px) * 1000))` }}
        >
          {tag}
        </span>
      )}
    </>
  );
  const face = "flex min-w-0 items-baseline text-left text-[13px] leading-4";
  return player.puuid && onPlayer ? (
    <button
      type="button"
      title={full}
      onClick={() => onPlayer(player.puuid)}
      className={cx(face, "hover:underline [&:hover>span:first-child]:text-accent-text")}
    >
      {words}
    </button>
  ) : (
    <span title={full} className={face}>
      {words}
    </span>
  );
}

/** A roast title as quiet text with its flame, what earned it as the tooltip. */
function TitleMark({ title }: { title: GameTitle }) {
  const t = useT();
  const why = t(GAME_TITLE[title].why);
  return (
    <span
      title={why}
      className="relative flex min-w-0 items-center gap-0.5 text-[11px] leading-none text-fg-muted"
    >
      <Flame size={10} strokeWidth={2.2} aria-hidden className="shrink-0 text-warning" />
      <span className="truncate">{t(GAME_TITLE[title].name)}</span>
      <span className="sr-only">{`：${why}`}</span>
    </span>
  );
}

/** An item at 16px; an empty slot a faint outline, never a block that reads as a missing picture. */
function ItemSlot({ id, className }: { id: number; className?: string }) {
  return id > 0 ? (
    <AssetIcon kind="items" id={id} size={16} className={className} />
  ) : (
    <span aria-hidden className={cx("size-4 shrink-0 rounded-4 hairline", className)} />
  );
}

function PlayerRow({
  player,
  maxDamage,
  bests,
  highlight,
  title,
  onPlayer,
  note,
  markable,
}: {
  player: PlayerLine;
  maxDamage: number;
  bests: Standouts;
  highlight: boolean;
  title: GameTitle | null;
  onPlayer?: (puuid: string) => void;
  /** 玩家标记: the user's mark on the player; `undefined` while the marks are being read. */
  note?: PlayerNote | null;
  /** Another player, whom the user can mark. */
  markable: boolean;
}) {
  const t = useT();
  /** `value`, picked out when it is the game's best `stat`. */
  const stat = (key: keyof Standouts, value: number, shown: ReactNode = compact(value)) =>
    bests[key] === value ? <Best label={t(`history.best.${key}`)}>{shown}</Best> : shown;
  // The second row leads with the line's role in the game. Where the mode has augments they fill
  // the rest of it with the title, and the feats move up beside the name; elsewhere the title and
  // the feats share it.
  const augmented = player.augments.length > 0;
  const second = player.role !== null || augmented || title !== null || player.feats.length > 0;
  // The mark's chip is about 56px with its gap, the bare bookmark 30px.
  const trailing = markable ? (note ? 56 : 30) : 0;
  return (
    <li
      data-marked={note?.tag ?? undefined}
      className={cx(
        "group relative grid h-11 items-center gap-x-1.5 border-b border-border pr-2 pl-2.5 text-[12px] last:border-b-0",
        COLUMNS,
        highlight ? "bg-accent-soft" : markStripe(note?.tag),
      )}
    >
      {highlight && (
        <span
          aria-hidden
          className="absolute top-2.5 bottom-2.5 left-0.5 w-[3px] rounded-pill bg-accent"
        />
      )}
      <span className="flex min-w-0 items-center gap-1.5">
        <span className="flex shrink-0 items-center gap-1">
          <ChampionIcon id={player.championId} size={28} />
          <span className="flex flex-col gap-0.5">
            <AssetIcon kind="spells" id={player.spells[0]} size={13} />
            <AssetIcon kind="spells" id={player.spells[1]} size={13} />
          </span>
        </span>
        <span className="@container/name flex min-w-0 flex-1 flex-col gap-1">
          <span className="flex min-w-0 items-center gap-1.5">
            <Name
              player={player}
              pips={augmented ? Math.min(player.feats.length, 3) : 0}
              trailing={trailing}
              onPlayer={onPlayer}
            />
            {player.award && <AwardChip award={player.award} />}
            {augmented && <FeatPips feats={player.feats} limit={3} />}
            {markable && note !== undefined && (
              <MarkButton
                puuid={player.puuid}
                name={player.name}
                note={note}
                look="inline"
                size={24}
                placement="bottom-start"
                // An unmarked line's bookmark shows while the pointer or the focus is on it.
                className={
                  note
                    ? undefined
                    : "opacity-0 transition-opacity duration-150 group-hover:opacity-100 focus-within:opacity-100"
                }
              />
            )}
          </span>
          {second && (
            <span className="flex h-4 min-w-0 items-center gap-1.5">
              <RoleChip role={player.role} />
              {augmented && (
                <span className="flex shrink-0 gap-0.5">
                  {player.augments.map((id) => (
                    <AugmentIcon key={id} id={id} size={14} />
                  ))}
                </span>
              )}
              {title && <TitleMark title={title} />}
              {!augmented && <FeatPips feats={player.feats} limit={3} />}
            </span>
          )}
        </span>
      </span>
      <span className="mono text-right leading-4">
        {player.kills}
        <span className="text-fg-subtle">/</span>
        {bests.deaths === player.deaths ? (
          stat("deaths", player.deaths, player.deaths)
        ) : (
          <span className="text-loss">{player.deaths}</span>
        )}
        <span className="text-fg-subtle">/</span>
        {player.assists}
        <span className="block text-[11px] leading-3.5 text-fg-subtle">
          <KdaValue kills={player.kills} deaths={player.deaths} assists={player.assists} />
        </span>
      </span>
      <span className="text-right">
        <Score line={player} best={bests.score !== undefined && bests.score === player.score} />
      </span>
      <span className="pl-2">
        <span className="mono flex items-baseline justify-between gap-1 leading-4">
          <span className="text-fg">{stat("damage", player.damage)}</span>
          {player.damageShare !== null && (
            <span className="text-[11px] text-fg-subtle">{percent(player.damageShare)}</span>
          )}
        </span>
        <span aria-hidden className="score-damage mt-1 block h-1 rounded-pill bg-inset2">
          <span
            className={cx("block h-full rounded-pill", highlight ? "bg-accent" : "bg-fg-subtle/45")}
            style={{ width: `${maxDamage > 0 ? (player.damage / maxDamage) * 100 : 0}%` }}
          />
        </span>
      </span>
      <span className={cx("mono text-right text-fg-muted", WIDE_ONLY)}>
        {stat("taken", player.damageTaken)}
      </span>
      <span className={cx("mono text-right text-fg-muted", WIDE_ONLY)}>
        {stat("healing", player.healing)}
        {!!player.healingOnTeammates && (
          <TeammatesHealed
            value={player.healingOnTeammates}
            heals={player.healsOnTeammates}
            shields={player.shieldsOnTeammates}
          />
        )}
      </span>
      <span className="mono text-right text-fg-muted">{percent(player.killParticipation)}</span>
      <span className={cx("mono text-right text-fg-muted", WIDE_ONLY)}>
        {stat("gold", player.gold)}
      </span>
      <span className="mono text-right text-fg-muted">{player.cs}</span>
      {/* Six items a pixel apart, the trinket after a wider gap. */}
      <span className="flex items-center gap-px">
        {player.items.slice(0, 6).map((item, slot) => (
          <ItemSlot key={slot} id={item} />
        ))}
        <ItemSlot id={player.items[6] ?? 0} className="ml-0.5" />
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

/** Both sides at a glance: each total as a tug of war, the player's side from the left in the
 *  accent and the other from the right in a neutral, the legend showing the same two swatches.
 *  Sides keep their colours for the team heads' dots; a result keeps green and red. */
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
    <section aria-label={t("history.sides")} className="flex shrink-0 flex-col gap-2">
      <div className="flex items-center gap-4">
        <h3 className="eyebrow">{t("history.sides")}</h3>
        <span className="ml-auto flex items-center gap-3 text-[11px] text-fg-muted">
          <span className="flex items-center gap-1.5">
            <SideSwatch ours />
            {t("history.us")}
          </span>
          <span className="flex items-center gap-1.5">
            <SideSwatch ours={false} />
            {t("history.them")}
          </span>
        </span>
      </div>
      <ul className="grid grid-cols-[repeat(auto-fit,minmax(96px,1fr))] gap-x-6 gap-y-3">
        {metrics.map(([label, ours, others, format]) => (
          <li key={label} className="flex min-w-0 flex-col gap-1.5">
            <span className="sr-only">
              {t("history.sideMetric", { label, ours: format(ours), theirs: format(others) })}
            </span>
            <span aria-hidden className="flex items-baseline justify-between gap-2 leading-4">
              <span
                className={cx(
                  "mono text-[13px]",
                  ours > others ? "font-semibold text-fg" : "text-fg-muted",
                )}
              >
                {format(ours)}
              </span>
              <span className="truncate text-[11px] text-fg-subtle">{label}</span>
              <span
                className={cx(
                  "mono text-[13px]",
                  others > ours ? "font-semibold text-fg" : "text-fg-muted",
                )}
              >
                {format(others)}
              </span>
            </span>
            <TugBar ours={ours} theirs={others} />
          </li>
        ))}
      </ul>
    </section>
  );
}

function TeamTable({
  team,
  own,
  mode,
  maxDamage,
  bests,
  objectives,
  sided,
  titles,
  highlight,
  onPlayer,
  marks,
  me,
}: {
  team: TeamDetail;
  /** The team of the player whose history is open. */
  own: boolean;
  /** The game's mode, which a title's counts are read against (`gameTitle`). */
  mode: string;
  maxDamage: number;
  bests: Standouts;
  /** Whether to count dragons and barons. */
  objectives: boolean;
  /** A map of two sides: the head names the side, and the bars above compare the rest. */
  sided: boolean;
  /** Whether to name the title each line earned. */
  titles: boolean;
  highlight?: string;
  onPlayer?: (puuid: string) => void;
  /** 玩家标记: every mark by player; `null` while being read. */
  marks: ReadonlyMap<string, PlayerNote> | null;
  /** The signed-in player, whom no one marks. */
  me: string | null;
}) {
  const t = useT();
  return (
    <section
      className="score-team flex min-w-0 flex-col gap-1.5"
      data-side={sided ? team.teamId : undefined}
    >
      <header className="flex h-5 items-center gap-2 text-[13px] leading-none">
        {sided && (
          <>
            <SideDot teamId={team.teamId} />
            <span className="font-medium text-fg">
              {team.teamId === 100 ? t("live.blue") : t("live.red")}
            </span>
            {own && <span className="text-[11px] text-fg-subtle">{t("history.us")}</span>}
          </>
        )}
        <span className={cx("font-semibold", team.win ? "text-win" : "text-loss")}>
          {team.win ? t("history.victory") : t("history.defeat")}
        </span>
        <span aria-hidden className="h-3 w-px shrink-0 bg-border-strong" />
        <span className="mono truncate text-[12px] text-fg-subtle">
          {t("history.kills")} <span className="text-fg">{team.kills}</span> · {t("history.gold")}{" "}
          <span className="text-fg">{compact(team.gold)}</span>
          {!sided && (
            <>
              {" "}
              · {t("history.towers")} <span className="text-fg">{team.towers}</span>
              {objectives && (
                <>
                  {" "}
                  · {t("history.dragons")} <span className="text-fg">{team.dragons}</span> ·{" "}
                  {t("history.barons")} <span className="text-fg">{team.barons}</span>
                </>
              )}
            </>
          )}
        </span>
        {team.bans.length > 0 && (
          <span className="ml-auto flex shrink-0 items-center gap-1.5">
            <span className="text-[11px] text-fg-subtle">{t("live.bans")}</span>
            <span className="flex items-center gap-1">
              {team.bans.map((id) => (
                <ChampionIcon key={id} id={id} size={16} className="opacity-70 grayscale" />
              ))}
            </span>
          </span>
        )}
      </header>
      <div className="overflow-hidden rounded-10 hairline">
        <HeaderRow />
        <ol className="flex flex-col">
          {team.players.map((player) => (
            <PlayerRow
              key={player.puuid || player.championId}
              player={player}
              maxDamage={maxDamage}
              bests={bests}
              highlight={player.puuid === highlight}
              title={titles ? gameTitle(player, team.players, mode) : null}
              onPlayer={onPlayer}
              note={marks ? (marks.get(player.puuid) ?? null) : undefined}
              markable={Boolean(player.puuid) && player.puuid !== me}
            />
          ))}
        </ol>
      </div>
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
  const marks = useMarkMap();
  // The user, never markable: with no client, the account the history shows (as History does).
  const store = useStore();
  const me = useLive((snapshot) => snapshot.me?.puuid ?? null) ?? store.history.viewer;
  return (
    <div className="@container flex flex-col gap-4">
      {sided && teams[0] && teams[1] && <Sides mine={teams[0]} theirs={teams[1]} />}
      {teams.map((team) => (
        <TeamTable
          key={team.teamId}
          team={team}
          own={mine(team)}
          mode={detail.gameMode}
          maxDamage={maxDamage}
          bests={bests}
          objectives={objectives}
          sided={sided}
          titles={titles}
          highlight={highlight}
          onPlayer={onPlayer}
          marks={marks}
          me={me}
        />
      ))}
    </div>
  );
}
