// Everything a share card prints, worked out before anything is drawn: the personal card and the
// full-game card from the game's scoreboard (never the history list's row, which lacks a client
// copy's score and award), the recent card from the games the filters leave and the player's
// standing, the picked card from the games picked in the list (their rows, as the list has them).
// The user's choices about names are applied here, so the renderer and the text only lay the
// result out. Nothing here carries a #tag, a game id, a puuid or a note.
import {
  GRADE_LETTERS,
  compact,
  formatKda,
  gameLength,
  kda,
  percent,
  rankLabel,
  streakLabel,
  tierTone,
  type Award,
  type Feat,
  type Language,
  type MatchDetail,
  type MatchSummary,
  type PlayerLine,
  type PlayerStanding,
  type PlayerSummary,
  type Rank,
  type Rarity,
  type TeamDetail,
  type Tier,
  type TierTone,
} from "@winer/shared";

import { FEATS, type FeatTone } from "../../../lib/feats";
import type { MessageKey, Translate } from "../../../lib/i18n";
import { queueShort } from "../../../lib/queues";
import type { Catalog } from "../../../lib/store";
import { GAME_TITLE, TIER_NAMES, gameTitle } from "../../../lib/tiers";

/** A colour by the token that names it; the renderer reads the tokens from the card's palette. */
export type Ink =
  | "fg"
  | "fg-muted"
  | "accent-text"
  | "brand-text"
  | "win"
  | "loss"
  | "best"
  | "warning";

/** A picture and the letter that stands in for it when it does not load. */
export type Picture =
  | { kind: "champion"; id: number; initial: string }
  | { kind: "profile"; id: number; initial: string }
  /** An LCU asset path from the catalog: an item, a spell, a rune or an augment. */
  | { kind: "asset"; path: string; initial: string }
  /** An empty slot, or one the catalog cannot name. */
  | { kind: "empty" };

export interface Grade {
  letter: string;
  tone: TierTone;
}

export interface Medal {
  /** Its look comes from `FEATS`: the tone and, but for a multikill, a glyph. */
  feat: Feat;
  tone: FeatTone;
  text: string;
}

/** One of the six figures of the personal card, with the line's place in the game. */
export interface StatCell {
  label: string;
  value: string;
  /** `第1`, ties sharing the better place; `null` where the stat picks nobody out. */
  place: string | null;
  rank: number | null;
  /** The game's highest, held alone: drawn in `best`. */
  best: boolean;
  /** Against the game's highest, for the bar; `null` draws the track alone. */
  ratio: number | null;
}

export interface Build {
  spells: Picture[];
  /** The keystone and the secondary style; `null` where augments take their place. */
  runes: { keystone: Picture; style: Picture } | null;
  augments: { picture: Picture; rarity: Rarity | null }[];
  /** Six items and the trinket. */
  items: Picture[];
}

export interface MatchCard {
  kind: "match";
  /** The champion whose base splash heads the card. */
  art: number;
  queue: string;
  /** `2026-11-29 21:23`: a date, never `3 小时前`. */
  time: string;
  patch: string;
  champion: Picture;
  championName: string;
  /** `胜利`, `失败`, or Arena's `第 3 名`. */
  result: { text: string; ink: "win" | "loss" };
  level: string;
  length: string;
  /** `击杀 36:16`, on a map of two sides only. */
  kills: string | null;
  /** The grade and the score; `null` for a line without a score, which shows the champion. */
  crest: { grade: Grade; score: string } | null;
  award: Award | null;
  /** The feats the grid does not already say, at most two. */
  medals: Medal[];
  /** The 称号: a roast title, or the grade's name. */
  ribbon: { text: string; roast: boolean } | null;
  /** Under the ribbon: the title's reason, the places the line took (`facts`), or its band. */
  why: { text: string; facts: boolean } | null;
  /** The grade's quip, led by the grade's name under a title; `quoted` as the card prints it. */
  evaluation: { grade: { text: string; ink: Ink } | null; quip: string; quoted: string } | null;
  gradeName: string | null;
  title: { name: string; why: string } | null;
  kda: { kills: number; deaths: number; assists: number; value: string; ink: Ink };
  damage: string;
  damageShare: string | null;
  killParticipation: string | null;
  grid: StatCell[];
  build: Build;
  /** The player's own name, while 显示我的名字 is on. */
  name: string | null;
  region: string;
  words: { patch: string; kda: string; damageShare: string; brand: string };
}

export interface BoardRow {
  own: boolean;
  champion: Picture;
  championName: string;
  /** What the row prints: a player's name where the switches allow it, else the champion. */
  name: string;
  /** `name` is the player's, not the champion's. */
  named: boolean;
  award: Award | null;
  /** The roast title read against the row's own team, or the grade's name. */
  second: { text: string; roast: boolean } | null;
  kills: number;
  deaths: number;
  assists: number;
  kda: { value: string; ink: Ink };
  grade: Grade | null;
  score: { text: string; ink: Ink; best: boolean } | null;
  damage: { text: string; ratio: number; best: boolean };
  gold: { text: string; best: boolean };
}

export interface BoardSide {
  own: boolean;
  /** `我方 · 蓝色方`. */
  label: string;
  side: "blue" | "red" | null;
  result: { text: string; ink: "win" | "loss" };
  kills: number;
  bans: Picture[];
  rows: BoardRow[];
}

export interface Comparison {
  label: string;
  own: string;
  enemy: string;
  /** The side with more; `null` on a tie. */
  lead: "own" | "enemy" | null;
  /** The player's side's part of both, for the tug bar; half where both are 0. */
  share: number;
}

/** One of the personal card's six figures on the full-game card, with what follows its value. */
export interface BoardFigure extends StatCell {
  /** Smaller, after the value: the damage's share of the team's (the personal card's 伤害占比).
   *  Not `note`, which the cards keep for the user's note on a player and never print. */
  aside: string | null;
}

/** The sharing player's own block on the full-game card: the personal card's reading of the same
 *  line, taken from `matchCard` itself, so both cards say the same things for the same game. */
export interface BoardPlayer {
  champion: Picture;
  championName: string;
  /** `18 级`. */
  level: string;
  /** The player's own name, while 显示我的名字 is on. */
  name: string | null;
  kda: MatchCard["kda"];
  /** `null` for a line without a score: the crest shows the champion, and no ribbon, reason or
   *  quip is printed. */
  crest: MatchCard["crest"];
  award: Award | null;
  medals: Medal[];
  ribbon: MatchCard["ribbon"];
  why: MatchCard["why"];
  evaluation: MatchCard["evaluation"];
  /** The personal card's six figures, each with the line's place in the game. */
  grid: BoardFigure[];
}

export interface BoardCard {
  kind: "board";
  art: number;
  queue: string;
  time: string;
  patch: string;
  length: string;
  result: { text: string; ink: "win" | "loss" };
  /** The player's side first. */
  sides: [BoardSide, BoardSide];
  /** The teams' kills as the first of the band's columns; `comparison` holds the rest. */
  kills: Comparison;
  comparison: Comparison[];
  /** `null` only where the player is not on the scoreboard. */
  player: BoardPlayer | null;
  name: string | null;
  region: string;
  words: {
    /** The eyebrows over the player's six figures and over the teams' band. */
    figures: string;
    sides: string;
    patch: string;
    duration: string;
    player: string;
    kdaColumn: string;
    score: string;
    damage: string;
    gold: string;
    bans: string;
    kda: string;
    kills: string;
    brand: string;
  };
}

export interface RankCell {
  label: string;
  rank: { tier: Tier; text: string; lp: string; record: string; rate: string; ink: Ink } | null;
  unranked: string;
}

export interface ChampionTile {
  champion: Picture;
  name: string;
  games: string;
  rate: string;
  rateInk: Ink;
  kda: string;
  kdaInk: Ink;
}

/** `brand` is winer's gold, the MVP's whatever the accent. */
export type CountTone = "brand" | "neutral" | "penta" | "quadra" | "legend";

/** A record's headline over its games: the win rate, the wins and losses, KDA, the average. */
export interface Figures {
  rate: string;
  rateInk: Ink;
  wins: number;
  losses: number;
  record: string;
  games: string;
  kda: string;
  kdaInk: Ink;
  average: string;
  grade: Grade | null;
}

export interface RecordCard {
  kind: "record";
  /** The champion whose splash heads the card: the filters' one, else the most played. */
  art: number | null;
  /** That champion's icon, where the splash does not load. */
  artIcon: Picture | null;
  profile: Picture;
  level: string;
  name: string | null;
  region: string;
  /** The recent strength's band and score under their own scope, or this card's average. */
  crest: { grade: Grade | null; score: string; chip: string; scope: string };
  ranks: RankCell[] | null;
  /** What the ranks' place says across regions, where there are none. */
  crossRegion: string | null;
  ribbon: { text: string; roast: boolean } | null;
  evaluation: {
    label: { text: string; ink: Ink } | null;
    quip: string | null;
    quoted: string | null;
  } | null;
  /** The standing in words for the text: `近期战力 S 8.9 …`. */
  standing: {
    letter: string;
    score: string;
    label: string;
    scope: string;
    title: string | null;
    quip: string | null;
  } | null;
  scope: string;
  figures: Figures;
  /** The scope's newest games, at most 50, and where the best game sits among them. */
  strip: { results: ("win" | "loss" | "remake")[]; best: number | null };
  streak: { text: string; ink: "win" | "loss" } | null;
  counts: { label: string; tone: CountTone; n: number }[];
  champions: ChampionTile[];
  best: {
    champion: Picture;
    name: string;
    line: string;
    score: string;
    grade: Grade | null;
    award: Award | null;
    date: string;
  } | null;
  asOf: string;
  words: {
    plate: string;
    rate: string;
    kda: string;
    average: string;
    latest: string;
    best: string;
    score: string;
    brand: string;
  };
}

/** One picked game: what the list's row knows of it. */
export interface PickedRow {
  champion: Picture;
  /** For the text: the card shows the champion's icon alone. */
  championName: string;
  /** `胜`, `负`, or Arena's `第 3 名`. */
  result: { text: string; ink: "win" | "loss" };
  queue: string;
  kills: number;
  deaths: number;
  assists: number;
  kda: { value: string; ink: Ink };
  grade: Grade | null;
  /** `null` for a game without a score: the card prints —. `best` marks the best of several. */
  score: { text: string; ink: Ink; best: boolean } | null;
  /** `null` where the game has none, or where it is not known (`PickedContext.awardsKnown`). */
  award: Award | null;
  /** The game's feats, most telling first: two at most. */
  medals: Medal[];
  /** `11-29`. */
  date: string;
}

export interface PickedCard {
  kind: "picked";
  /** The champion whose splash heads the card: the most played of the games. */
  art: number | null;
  /** That champion's icon, where the splash does not load. */
  artIcon: Picture | null;
  profile: Picture;
  level: string;
  name: string | null;
  region: string;
  figures: Figures;
  /** How many MVPs and SVPs, none included; `null` where the games cannot say. */
  awards: { mvp: number; svp: number } | null;
  /** Newest first, ten at most. */
  rows: PickedRow[];
  asOf: string;
  words: {
    plate: string;
    rate: string;
    kda: string;
    average: string;
    score: string;
    brand: string;
  };
}

export type ShareCard = MatchCard | BoardCard | RecordCard | PickedCard;

export interface GameContext {
  game: MatchSummary;
  detail: MatchDetail;
  /** Whose card: the player whose history is open. */
  puuid: string;
  catalog: Catalog | null;
  /** 设置 › 评级 › 毒舌称号. */
  titles: boolean;
  showMine: boolean;
  showOthers: boolean;
  /** The history's region in words, for the footer. */
  region: string;
  t: Translate;
  language: Language;
}

export interface RecordContext {
  /** The games the filters leave, newest first. */
  games: readonly MatchSummary[];
  /** The scope in the page's words: `排位 · 近 7 天 · 27 场（不含重开）`. */
  scope: string;
  /** The champion the filters pick. */
  champion: number | null;
  summary: PlayerSummary;
  standing: PlayerStanding | null;
  crossRegion: boolean;
  region: string;
  showMine: boolean;
  /** Whether a game without an award is known to have none (ShareDialogProps.awardsKnown): when
   *  not, the card counts no MVP or SVP and names no award. */
  awardsKnown: boolean;
  now: number;
  catalog: Catalog | null;
  t: Translate;
  language: Language;
}

export interface PickedContext {
  /** The games picked in the list, newest first. */
  games: readonly MatchSummary[];
  summary: PlayerSummary;
  region: string;
  showMine: boolean;
  /** As on the recent card: when not known, no MVP or SVP is counted or drawn. */
  awardsKnown: boolean;
  now: number;
  catalog: Catalog | null;
  t: Translate;
  language: Language;
}

/** At most this many games on the picked card: ten rows keep it within the board card's 960. */
export const PICKED_LIMIT = 10;

/** A game's grade floors, S+ to E, as the core sets them (`rating::GAME_GRADES`); under them F. */
const GAME_GRADES = [9, 8, 7, 6, 5, 4, 3] as const;
const GRADES = GAME_GRADES.length + 1;

/** The 峡谷八档 quip of each grade, S+ first (the core's `quips(TierSet::Grades, …)`). */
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

/** The regions the app names, by platform id (`history.region.*`). */
/** A game's grade by its score on the core's floors. */
export function gradeOf(score: number): number {
  const found = GAME_GRADES.findIndex((floor) => score >= floor);
  return found === -1 ? GAME_GRADES.length : found;
}

/** Only the board's two sides have a card for the whole game; Arena's squads wait for theirs. */
export function boardAvailable(detail: MatchDetail): boolean {
  return detail.gameMode.toUpperCase() !== "CHERRY" && detail.teams.length === 2;
}

const pad = (value: number) => String(value).padStart(2, "0");

function day(at: number): string {
  const date = new Date(at);
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

function stamp(at: number): string {
  const date = new Date(at);
  return `${day(at)} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function monthDay(at: number): string {
  const date = new Date(at);
  return `${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** The first character as a reader sees it, for a picture that did not load. */
function initial(name: string): string {
  const [first] = new Intl.Segmenter(undefined, { granularity: "grapheme" }).segment(name.trim());
  return (first?.segment ?? "").toUpperCase();
}

/** A ratio for a bar: four places are finer than a device pixel at 1080 wide. */
const round = (value: number) => Math.round(value * 10_000) / 10_000;

/** A mode's copy of a champion (`Jade_Annie`, 60001) has the champion's own skins. */
const COPIES = 60_000;
const folded = (championId: number) => (championId > COPIES ? championId - COPIES : championId);

const isRift = (mode: string) => ["CLASSIC", "SWIFTPLAY"].includes(mode.toUpperCase());

function kdaInk(value: number): Ink {
  return value >= 4 ? "accent-text" : value < 2 ? "fg-muted" : "fg";
}

function rateInk(ratio: number | null): Ink {
  if (ratio === null) return "fg-muted";
  return ratio >= 0.55 ? "win" : ratio <= 0.45 ? "loss" : "fg";
}

const TONE_INK: Record<TierTone, Ink> = {
  best: "accent-text",
  good: "win",
  middle: "fg-muted",
  weak: "warning",
  worst: "loss",
};

function gradeAt(grade: number): Grade {
  return { letter: GRADE_LETTERS[grade] ?? "", tone: tierTone(grade, GRADES) };
}

function gradeName(grade: number, language: Language): string {
  return TIER_NAMES.grades[language][grade] ?? "";
}

function championPicture(catalog: Catalog | null, id: number): Picture {
  const champion = catalog?.champions.get(id);
  return { kind: "champion", id, initial: initial(champion?.shortName || champion?.name || "") };
}

function asset(catalog: Catalog | null, kind: "items" | "spells" | "perks", id: number): Picture {
  const info = id > 0 ? catalog?.[kind].get(id) : undefined;
  return info?.icon
    ? { kind: "asset", path: info.icon, initial: initial(info.name) }
    : { kind: "empty" };
}

function championName(catalog: Catalog | null, id: number): string {
  const champion = catalog?.champions.get(id);
  return champion?.shortName || champion?.name || "";
}

// ---- Where a line stands in its game ------------------------------------------------------------

type Read = (line: PlayerLine) => number | null;

interface Place {
  /** 1 for the most, ties sharing the better place; `null` where the stat picks nobody out. */
  rank: number | null;
  /** Nobody else has the same value. */
  alone: boolean;
  ratio: number | null;
}

/** Where `line` stands on `read` among `lines` (its own included). A stat nobody has, or one
 *  everyone ties on, picks nobody out (DESIGN.md). */
function placeOf(lines: readonly PlayerLine[], line: PlayerLine, read: Read): Place {
  const own = read(line);
  const values = lines.map(read).filter((value): value is number => value !== null);
  const top = Math.max(0, ...values);
  if (own === null || values.length < 2 || top <= 0 || values.every((value) => value === top))
    return { rank: null, alone: false, ratio: null };
  return {
    rank: 1 + values.filter((value) => value > own).length,
    alone: values.filter((value) => value === own).length === 1,
    ratio: round(own / top),
  };
}

/** The fewest deaths of the game, alone. */
function fewestDeaths(lines: readonly PlayerLine[], line: PlayerLine): boolean {
  const least = Math.min(...lines.map((entry) => entry.deaths));
  return line.deaths === least && lines.filter((entry) => entry.deaths === least).length === 1;
}

/** The highest value of the game when one line alone has it. */
function soleTop(lines: readonly PlayerLine[], read: Read): number | null {
  const values = lines.map(read).filter((value): value is number => value !== null);
  const top = Math.max(...values);
  return values.length > 1 && top > 0 && values.filter((value) => value === top).length === 1
    ? top
    : null;
}

interface Cell {
  label: MessageKey;
  read: Read;
  format: (value: number) => string;
}

const RIFT_CELLS: readonly Cell[] = [
  { label: "share.stat.damage", read: (line) => line.damage, format: compact },
  { label: "share.stat.taken", read: (line) => line.damageTaken, format: compact },
  { label: "share.stat.gold", read: (line) => line.gold, format: compact },
  { label: "share.stat.kp", read: (line) => line.killParticipation, format: (v) => percent(v) },
  { label: "share.stat.cs", read: (line) => line.cs, format: String },
  { label: "share.stat.vision", read: (line) => line.vision, format: String },
];

/** ARAM, Hextech ARAM, Arena and the rest: no lanes to farm, no wards that tell anything. */
const OTHER_CELLS: readonly Cell[] = [
  ...RIFT_CELLS.slice(0, 4),
  { label: "share.stat.healing", read: (line) => line.healing, format: compact },
  { label: "share.stat.assists", read: (line) => line.assists, format: String },
];

/** The leads the core names that a grid cell already tags, by the cell. */
const RIFT_LEADS: Partial<Record<Feat, number>> = {
  mostDamage: 0,
  mostTaken: 1,
  mostGold: 2,
  mostCs: 4,
};
const OTHER_LEADS: Partial<Record<Feat, number>> = {
  mostDamage: 0,
  mostTaken: 1,
  mostGold: 2,
  mostHealing: 4,
  mostAssists: 5,
};

/** What a verdict may name, in the order it names them. */
const FACTS: readonly { label: MessageKey; read: Read; rift?: true }[] = [
  { label: "share.fact.damage", read: (line) => line.damage },
  { label: "share.fact.kills", read: (line) => line.kills },
  { label: "share.fact.gold", read: (line) => line.gold },
  { label: "share.fact.taken", read: (line) => line.damageTaken },
  { label: "share.fact.assists", read: (line) => line.assists },
  { label: "share.fact.healing", read: (line) => line.healing },
  { label: "share.fact.cs", read: (line) => line.cs, rift: true },
  { label: "share.fact.vision", read: (line) => line.vision, rift: true },
];
const PLACES: readonly MessageKey[] = [
  "share.verdict.first",
  "share.verdict.second",
  "share.verdict.third",
];

/** `全场输出、击杀、经济第一`: at most three places in the top three that the line holds alone, the
 *  best first, then `死亡最少` while there is room; `null` where it holds none. */
function verdict(
  line: PlayerLine,
  lines: readonly PlayerLine[],
  mode: string,
  t: Translate,
): string | null {
  const facts = FACTS.filter((fact) => !fact.rift || isRift(mode))
    .map((fact, order) => ({ label: fact.label, order, ...placeOf(lines, line, fact.read) }))
    .flatMap((fact) =>
      fact.rank !== null && fact.rank <= 3 && fact.alone ? [{ ...fact, rank: fact.rank }] : [],
    )
    .sort((a, b) => a.rank - b.rank || a.order - b.order)
    .slice(0, 3);
  if (facts.length === 0) return null;
  const groups = PLACES.flatMap((place, index) => {
    const labels = facts.filter((fact) => fact.rank === index + 1).map((fact) => t(fact.label));
    return labels.length > 0 ? [t(place, { stats: labels.join(t("share.join")) })] : [];
  });
  if (facts.length < 3 && fewestDeaths(lines, line)) groups.push(t("share.verdict.fewestDeaths"));
  return t("share.verdict", { facts: groups.join(" · ") });
}

/** `单局评级 B：评分 6.0–6.9`: what a grade means, where the line's places say nothing. */
function bandLine(grade: number, t: Translate): string {
  const letter = GRADE_LETTERS[grade] ?? "";
  const floor = (index: number) => (GAME_GRADES[index] ?? 0).toFixed(1);
  if (grade <= 0) return t("share.band.top", { letter, floor: floor(0) });
  if (grade >= GAME_GRADES.length)
    return t("share.band.bottom", { letter, floor: floor(GAME_GRADES.length - 1) });
  const above = GAME_GRADES[grade - 1] ?? 0;
  return t("share.band.range", { letter, from: floor(grade), to: (above - 0.1).toFixed(1) });
}

/** Lines that are a title's reason end on a full stop; under a ribbon they do not. */
const unstopped = (text: string) => text.replace(/[。.]$/u, "");

// ---- The personal card --------------------------------------------------------------------------

function sides(detail: MatchDetail, puuid: string) {
  const mine = detail.teams.find((team) => team.players.some((line) => line.puuid === puuid));
  // Two sides only: Arena's squads and a map of one have no "the other team".
  const theirs = detail.teams.length === 2 ? detail.teams.find((team) => team !== mine) : undefined;
  return { mine, theirs };
}

function resultOf(line: PlayerLine, t: Translate): { text: string; ink: "win" | "loss" } {
  const text =
    line.placement !== null
      ? t("history.placement", { n: line.placement })
      : t(line.win ? "history.victory" : "history.defeat");
  return { text, ink: line.win ? "win" : "loss" };
}

/** The personal card; `null` when the player is not on the scoreboard. */
export function matchCard(context: GameContext): MatchCard | null {
  const { game, detail, puuid, catalog, t, language } = context;
  const lines = detail.teams.flatMap((team) => team.players);
  const line = lines.find((entry) => entry.puuid === puuid);
  if (!line) return null;
  const { mine, theirs } = sides(detail, puuid);
  const mode = detail.gameMode;
  const cells = isRift(mode) ? RIFT_CELLS : OTHER_CELLS;
  const grid: StatCell[] = cells.map((cell) => {
    const value = cell.read(line);
    const place = placeOf(lines, line, cell.read);
    return {
      label: t(cell.label),
      value: value === null ? "—" : cell.format(value),
      place: place.rank === null ? null : t("share.place", { n: place.rank }),
      rank: place.rank,
      best: place.rank === 1 && place.alone,
      ratio: place.ratio,
    };
  });
  const leads = isRift(mode) ? RIFT_LEADS : OTHER_LEADS;
  const medals = line.feats
    .filter((feat) => {
      const cell = leads[feat];
      return cell === undefined || grid[cell]?.rank !== 1;
    })
    .slice(0, 2)
    .map((feat) => ({ feat, tone: FEATS[feat].tone, text: t(FEATS[feat].name) }));
  const scored = line.score !== null && line.grade !== null ? line.grade : null;
  const titled = context.titles && mine ? gameTitle(line, mine.players, mode) : null;
  const title =
    scored !== null && titled
      ? { name: t(GAME_TITLE[titled].name), why: unstopped(t(GAME_TITLE[titled].why)) }
      : null;
  const named = scored !== null ? gradeName(scored, language) : null;
  const facts = scored !== null && !title ? verdict(line, lines, mode, t) : null;
  const value = kda(line.kills, line.deaths, line.assists);
  const champion = championName(catalog, line.championId);
  return {
    kind: "match",
    art: folded(line.championId),
    queue: queueShort(game, catalog, t),
    time: stamp(detail.startedAt),
    patch: detail.gameVersion.split(".").slice(0, 2).join("."),
    champion: championPicture(catalog, line.championId),
    championName: champion,
    result: resultOf(line, t),
    level: t("common.level", { level: line.championLevel }),
    length: gameLength(detail.duration, language),
    kills: mine && theirs ? `${t("share.kills")} ${mine.kills}:${theirs.kills}` : null,
    crest:
      scored !== null && line.score !== null
        ? { grade: gradeAt(scored), score: line.score.toFixed(1) }
        : null,
    award: line.award,
    medals,
    ribbon:
      scored !== null
        ? title
          ? { text: title.name, roast: true }
          : { text: named ?? "", roast: false }
        : null,
    why:
      scored === null
        ? null
        : title
          ? { text: title.why, facts: false }
          : facts
            ? { text: facts, facts: true }
            : { text: bandLine(scored, t), facts: false },
    evaluation:
      scored !== null
        ? {
            grade: title ? { text: named ?? "", ink: TONE_INK[tierTone(scored, GRADES)] } : null,
            quip: t(QUIPS[scored] ?? "grade.quip.0"),
            quoted: t("share.quote", { text: t(QUIPS[scored] ?? "grade.quip.0") }),
          }
        : null,
    gradeName: named,
    title,
    kda: {
      kills: line.kills,
      deaths: line.deaths,
      assists: line.assists,
      value: formatKda(value),
      ink: kdaInk(value),
    },
    damage: compact(line.damage),
    damageShare: line.damageShare === null ? null : percent(line.damageShare),
    killParticipation: line.killParticipation === null ? null : percent(line.killParticipation),
    grid,
    build: {
      spells: line.spells.map((id) => asset(catalog, "spells", id)),
      runes:
        line.augments.length > 0
          ? null
          : {
              keystone: asset(catalog, "perks", line.keystone),
              style: asset(catalog, "perks", line.subStyle),
            },
      augments: line.augments.slice(0, 4).map((id) => {
        const info = catalog?.augments.get(id);
        return {
          picture: info?.icon
            ? { kind: "asset", path: info.icon, initial: initial(info.name) }
            : { kind: "empty" },
          rarity: info?.rarity ?? null,
        };
      }),
      items: line.items.map((id) => asset(catalog, "items", id)),
    },
    name: context.showMine ? (line.name?.gameName ?? null) : null,
    region: context.region,
    words: {
      patch: t("share.patch"),
      kda: t("common.kda"),
      damageShare: t("share.damageShare"),
      brand: t("share.brand"),
    },
  };
}

// ---- The full-game card -------------------------------------------------------------------------

/** The full-game card; `null` where the game has no two sides (`boardAvailable`). */
export function boardCard(context: GameContext): BoardCard | null {
  const { game, detail, puuid, catalog, t, language } = context;
  if (!boardAvailable(detail)) return null;
  const { mine, theirs } = sides(detail, puuid);
  if (!mine || !theirs) return null;
  const lines = detail.teams.flatMap((team) => team.players);
  const best = {
    score: soleTop(lines, (line) => line.score),
    damage: soleTop(lines, (line) => line.damage),
    gold: soleTop(lines, (line) => line.gold),
  };
  const mostDamage = Math.max(1, ...lines.map((line) => line.damage));
  const row = (line: PlayerLine, team: TeamDetail): BoardRow => {
    const own = line.puuid === puuid;
    const champion = championName(catalog, line.championId);
    const gameName = line.name?.gameName || null;
    const shown = (own ? context.showMine : context.showOthers) ? gameName : null;
    const titled =
      context.titles && line.score !== null ? gameTitle(line, team.players, detail.gameMode) : null;
    const value = kda(line.kills, line.deaths, line.assists);
    const topScore = line.score !== null && line.score === best.score;
    return {
      own,
      champion: championPicture(catalog, line.championId),
      championName: champion,
      name: shown ?? champion,
      named: shown !== null,
      award: line.award,
      second: titled
        ? { text: t(GAME_TITLE[titled].name), roast: true }
        : line.grade !== null
          ? { text: gradeName(line.grade, language), roast: false }
          : null,
      kills: line.kills,
      deaths: line.deaths,
      assists: line.assists,
      kda: { value: formatKda(value), ink: kdaInk(value) },
      grade: line.grade !== null ? gradeAt(line.grade) : null,
      score:
        line.score === null
          ? null
          : {
              text: line.score.toFixed(1),
              ink: topScore
                ? "best"
                : line.award === "mvp"
                  ? "brand-text"
                  : line.score >= 7.5
                    ? "fg"
                    : "fg-muted",
              best: topScore,
            },
      damage: {
        text: compact(line.damage),
        ratio: round(line.damage / mostDamage),
        best: line.damage === best.damage,
      },
      gold: { text: compact(line.gold), best: line.gold === best.gold },
    };
  };
  const side = (team: TeamDetail, own: boolean): BoardSide => {
    const colour = team.teamId === 100 ? "blue" : team.teamId === 200 ? "red" : null;
    const who = t(own ? "share.own" : "share.enemy");
    return {
      own,
      label: colour ? `${who} · ${t(colour === "blue" ? "share.blue" : "share.red")}` : who,
      side: colour,
      result: {
        text: t(team.win ? "history.victory" : "history.defeat"),
        ink: team.win ? "win" : "loss",
      },
      kills: team.kills,
      bans: team.bans.filter((id) => id > 0).map((id) => championPicture(catalog, id)),
      rows: team.players.map((line) => row(line, team)),
    };
  };
  const compare = (label: MessageKey, a: number, b: number, format: (value: number) => string) => ({
    label: t(label),
    own: format(a),
    enemy: format(b),
    lead: a > b ? ("own" as const) : b > a ? ("enemy" as const) : null,
    share: a + b > 0 ? round(a / (a + b)) : 0.5,
  });
  const comparison: Comparison[] = [
    compare("share.stat.gold", mine.gold, theirs.gold, compact),
    compare("share.stat.towers", mine.towers, theirs.towers, String),
    // Dragons and barons only where someone took one: ARAM's maps have neither.
    ...(mine.dragons + theirs.dragons > 0
      ? [compare("share.stat.dragons", mine.dragons, theirs.dragons, String)]
      : []),
    ...(mine.barons + theirs.barons > 0
      ? [compare("share.stat.barons", mine.barons, theirs.barons, String)]
      : []),
  ];
  const line = mine.players.find((entry) => entry.puuid === puuid);
  // The personal card of the same line: its crest, 称号, reason, quip and places, word for word.
  const personal = matchCard(context);
  return {
    kind: "board",
    art: folded(line?.championId ?? 0),
    queue: queueShort(game, catalog, t),
    time: stamp(detail.startedAt),
    patch: detail.gameVersion.split(".").slice(0, 2).join("."),
    length: gameLength(detail.duration, language),
    result: {
      text: t(mine.win ? "history.victory" : "history.defeat"),
      ink: mine.win ? "win" : "loss",
    },
    sides: [side(mine, true), side(theirs, false)],
    kills: compare("share.kills", mine.kills, theirs.kills, String),
    comparison,
    player: personal
      ? {
          champion: personal.champion,
          championName: personal.championName,
          level: personal.level,
          name: personal.name,
          kda: personal.kda,
          crest: personal.crest,
          award: personal.award,
          medals: personal.medals,
          ribbon: personal.ribbon,
          why: personal.why,
          evaluation: personal.evaluation,
          grid: personal.grid.map((cell) => ({
            ...cell,
            aside: cell.label === t("share.stat.damage") ? personal.damageShare : null,
          })),
        }
      : null,
    name: context.showMine ? (line?.name?.gameName ?? null) : null,
    region: context.region,
    words: {
      figures: t("share.figures"),
      sides: t("share.sides"),
      patch: t("share.patch"),
      duration: t("share.duration"),
      player: t("share.player"),
      kdaColumn: t("share.kdaColumn"),
      score: t("share.score"),
      damage: t("share.stat.damage"),
      gold: t("share.stat.gold"),
      bans: t("share.bans"),
      kda: t("common.kda"),
      kills: t("share.kills"),
      brand: t("share.brand"),
    },
  };
}

// ---- The record over many games ------------------------------------------------------------------

/** The headline over `played` (no remake among them), and its average as the card rounds it. */
function figuresOf(
  played: readonly MatchSummary[],
  t: Translate,
): { figures: Figures; average: number | null } {
  const wins = played.filter((game) => game.line.win).length;
  const ratio = played.length > 0 ? wins / played.length : null;
  const sum = (read: (line: PlayerLine) => number) =>
    played.reduce((total, game) => total + read(game.line), 0);
  const value = kda(
    sum((line) => line.kills),
    sum((line) => line.deaths),
    sum((line) => line.assists),
  );
  const scores = played.flatMap((game) => (game.line.score === null ? [] : [game.line.score]));
  // To one place before it is graded, as the card prints it and as the core rounds a game's score
  // (`rating::round1`): 6.96 is 7.0, an A.
  const average =
    scores.length > 0
      ? Math.round((scores.reduce((a, b) => a + b, 0) / scores.length) * 10) / 10
      : null;
  return {
    average,
    figures: {
      rate: percent(ratio),
      rateInk: rateInk(ratio),
      wins,
      losses: played.length - wins,
      record: t("share.record", { wins, losses: played.length - wins }),
      games: t("share.gamesTotal", { n: played.length }),
      kda: formatKda(value),
      kdaInk: kdaInk(value),
      average: average !== null ? average.toFixed(1) : "—",
      grade: average !== null ? gradeAt(gradeOf(average)) : null,
    },
  };
}

/** The highest-scored of `played`, which come newest first: on a tie the newer game. */
function bestOf(played: readonly MatchSummary[]): MatchSummary | null {
  let best: MatchSummary | null = null;
  for (const game of played)
    if (game.line.score !== null && (best === null || game.line.score > (best.line.score ?? 0)))
      best = game;
  return best;
}

interface Played {
  games: number;
  wins: number;
  k: number;
  d: number;
  a: number;
}

/** The champions of `played`, the most played first, then the most won, then the newest. */
function favourites(played: readonly MatchSummary[]): [number, Played][] {
  const pool = new Map<number, Played>();
  for (const game of played) {
    // A mode's copy counts as its champion, as the page's champion filter counts it.
    const id = folded(game.line.championId);
    const entry = pool.get(id) ?? { games: 0, wins: 0, k: 0, d: 0, a: 0 };
    entry.games += 1;
    entry.wins += game.line.win ? 1 : 0;
    entry.k += game.line.kills;
    entry.d += game.line.deaths;
    entry.a += game.line.assists;
    pool.set(id, entry);
  }
  return [...pool.entries()].sort(([, a], [, b]) => b.games - a.games || b.wins - a.wins);
}

// ---- The recent card ----------------------------------------------------------------------------

function rankCell(label: string, rank: Rank | null, context: RecordContext): RankCell {
  const { t, language } = context;
  const games = rank ? rank.wins + rank.losses : 0;
  const ratio = rank && games > 0 ? rank.wins / games : null;
  return {
    label,
    rank: rank
      ? {
          tier: rank.tier,
          text: rankLabel(rank, language, true),
          lp: `${rank.lp} LP`,
          record: t("share.wl", { wins: rank.wins, losses: rank.losses }),
          rate: percent(ratio),
          ink: rateInk(ratio),
        }
      : null,
    unranked: t("common.unranked"),
  };
}

/** The recent card: the scope's own numbers, under the standing the core rates on its own scope. */
export function recordCard(context: RecordContext): RecordCard {
  const { games, catalog, summary, t, language, awardsKnown } = context;
  const played = games.filter((game) => !game.line.remake);
  const { figures, average } = figuresOf(played, t);
  const best = bestOf(played);
  const strip = games.slice(0, 50);
  const marker = best ? strip.indexOf(best) : -1;

  const first = played[0];
  let run = 0;
  for (const game of played) {
    if (game.line.win !== first?.line.win) break;
    run += 1;
  }
  const streak = streakLabel(first?.line.win ? run : -run, language);

  const count = (test: (line: PlayerLine) => boolean) =>
    played.filter((game) => test(game.line)).length;
  // The client's own copy of the games carries no award: none is counted where none can be known.
  const awards: [string, CountTone, number][] = awardsKnown
    ? [
        ["MVP", "brand", count((line) => line.award === "mvp")],
        ["SVP", "neutral", count((line) => line.award === "svp")],
      ]
    : [];
  const tallies: [string, CountTone, number][] = [
    ...awards,
    [t("feat.penta"), "penta", count((line) => line.feats.includes("penta"))],
    [t("feat.quadra"), "quadra", count((line) => line.feats.includes("quadra"))],
    [t("feat.legendary"), "legend", count((line) => line.feats.includes("legendary"))],
  ];
  const counts = tallies.filter(([, , n]) => n > 0).map(([label, tone, n]) => ({ label, tone, n }));

  const pool = favourites(played);
  const champions = pool.slice(0, 3).map(([id, entry]): ChampionTile => {
    const rate = entry.wins / entry.games;
    const tileKda = kda(entry.k, entry.d, entry.a);
    return {
      champion: championPicture(catalog, id),
      name: championName(catalog, id),
      games: t("share.games", { n: entry.games }),
      rate: percent(rate),
      rateInk: rateInk(rate),
      kda: formatKda(tileKda),
      kdaInk: kdaInk(tileKda),
    };
  });
  const art = context.champion ?? pool[0]?.[0] ?? null;

  const rating = context.standing?.rating ?? null;
  const band = context.standing?.band ?? null;
  const formScope = t("history.formLabel", { n: summary.recent.games });
  const crest =
    rating && band !== null
      ? {
          grade: gradeAt(band),
          score: rating.score.toFixed(1),
          chip: t("share.strength"),
          scope: formScope,
        }
      : {
          grade: average !== null ? gradeAt(gradeOf(average)) : null,
          score: average !== null ? average.toFixed(1) : "—",
          chip: t("share.average"),
          scope: t("share.cardScope", { n: played.length }),
        };
  const labelInk = rating ? TONE_INK[tierTone(rating.tier, rating.tiers)] : "fg-muted";

  return {
    kind: "record",
    art: art === null ? null : folded(art),
    artIcon: art === null ? null : championPicture(catalog, art),
    profile: { kind: "profile", id: summary.iconId, initial: "" },
    level: String(summary.level),
    name: context.showMine ? (summary.name?.gameName ?? null) : null,
    region: context.region,
    crest,
    ranks: context.crossRegion
      ? null
      : [
          rankCell(t("common.solo"), summary.ranked.solo, context),
          rankCell(t("common.flex"), summary.ranked.flex, context),
        ],
    crossRegion: context.crossRegion ? t("history.crossRegionRanks") : null,
    ribbon: rating ? { text: rating.title ?? rating.label, roast: rating.title !== null } : null,
    evaluation: rating
      ? {
          // Under the label itself the quip stands alone; custom tiers have none.
          label:
            rating.title !== null || rating.quip === null
              ? { text: rating.label, ink: labelInk }
              : null,
          quip: rating.quip,
          quoted: rating.quip === null ? null : t("share.quote", { text: rating.quip }),
        }
      : null,
    standing:
      rating && band !== null
        ? {
            letter: GRADE_LETTERS[band] ?? "",
            score: rating.score.toFixed(1),
            label: rating.label,
            scope: formScope,
            title: rating.title,
            quip: rating.quip,
          }
        : null,
    scope: context.scope,
    figures,
    strip: {
      results: strip.map((game) => (game.line.remake ? "remake" : game.line.win ? "win" : "loss")),
      best: marker >= 0 ? marker : null,
    },
    streak: streak && first ? { text: streak, ink: first.line.win ? "win" : "loss" } : null,
    counts,
    champions,
    best:
      best && best.line.score !== null
        ? {
            champion: championPicture(catalog, best.line.championId),
            name: championName(catalog, best.line.championId),
            line: `${best.line.kills}/${best.line.deaths}/${best.line.assists}`,
            score: best.line.score.toFixed(1),
            grade: best.line.grade !== null ? gradeAt(best.line.grade) : null,
            award: awardsKnown ? best.line.award : null,
            date: monthDay(best.startedAt),
          }
        : null,
    asOf: t("share.asOf", { date: day(context.now) }),
    words: {
      plate: t("share.recent"),
      rate: t("common.winRate"),
      kda: t("common.kda"),
      average: t("share.average"),
      latest: t("share.latest"),
      best: t("share.best"),
      score: t("share.score"),
      brand: t("share.brand"),
    },
  };
}

// ---- The picked card ----------------------------------------------------------------------------

/** The games a picked card shows: newest first, ten at most, and no remake (one cannot be picked,
 *  and counts toward nothing). */
export function pickedGames(games: readonly MatchSummary[]): MatchSummary[] {
  return games
    .filter((game) => !game.line.remake)
    .sort((a, b) => b.startedAt - a.startedAt)
    .slice(0, PICKED_LIMIT);
}

function pickedRow(game: MatchSummary, best: boolean, context: PickedContext): PickedRow {
  const { catalog, t } = context;
  const { line } = game;
  const value = kda(line.kills, line.deaths, line.assists);
  const award = context.awardsKnown ? line.award : null;
  return {
    champion: championPicture(catalog, line.championId),
    championName: championName(catalog, line.championId),
    result: {
      text:
        line.placement !== null
          ? t("history.placement", { n: line.placement })
          : t(line.win ? "common.win" : "common.loss"),
      ink: line.win ? "win" : "loss",
    },
    queue: queueShort(game, catalog, t),
    kills: line.kills,
    deaths: line.deaths,
    assists: line.assists,
    kda: { value: formatKda(value), ink: kdaInk(value) },
    grade: line.score !== null && line.grade !== null ? gradeAt(line.grade) : null,
    // As the full-game card's scores: the best in `best`, an MVP's in winer's gold, a high one in fg.
    score:
      line.score === null
        ? null
        : {
            text: line.score.toFixed(1),
            ink: best
              ? "best"
              : award === "mvp"
                ? "brand-text"
                : line.score >= 7.5
                  ? "fg"
                  : "fg-muted",
            best,
          },
    award,
    medals: line.feats
      .slice(0, 2)
      .map((feat) => ({ feat, tone: FEATS[feat].tone, text: t(FEATS[feat].name) })),
    date: monthDay(game.startedAt),
  };
}

/** The picked card: the games picked in the list, each its row, under their record. Each game is
 *  what the list's row knows: a client's own copy has no score, and its awards may not be known. */
export function pickedCard(context: PickedContext): PickedCard {
  const { catalog, summary, t } = context;
  const games = pickedGames(context.games);
  const { figures } = figuresOf(games, t);
  // The best game is worth marking among several scored ones only.
  const scored = games.filter((game) => game.line.score !== null).length;
  const best = scored > 1 ? bestOf(games) : null;
  const art = favourites(games)[0]?.[0] ?? null;
  const count = (award: Award) => games.filter((game) => game.line.award === award).length;
  return {
    kind: "picked",
    art,
    artIcon: art === null ? null : championPicture(catalog, art),
    profile: { kind: "profile", id: summary.iconId, initial: "" },
    level: String(summary.level),
    name: context.showMine ? (summary.name?.gameName ?? null) : null,
    region: context.region,
    figures,
    awards: context.awardsKnown ? { mvp: count("mvp"), svp: count("svp") } : null,
    rows: games.map((game) => pickedRow(game, game === best, context)),
    asOf: t("share.asOf", { date: day(context.now) }),
    words: {
      plate: t("share.picked"),
      rate: t("common.winRate"),
      kda: t("common.kda"),
      average: t("share.average"),
      score: t("share.score"),
      brand: t("share.brand"),
    },
  };
}
