// Teammates' form inside the client's champ select: a line of pills under each name in the client's
// own party rows, or, when those rows cannot be found, a compact panel of the same facts; and each
// player's card beside them while the pointer is anywhere on their row (`card.ts`). 玩家标记: a
// teammate the user marked gets a stripe on their row in the mark's colour and the mark as the
// line's first pill; the card says what the user wrote. Only the user's own team is drawn.
import {
  GRADE_LETTERS,
  TELLING_GAMES,
  TIER_COLORS,
  formatKda,
  kda,
  masteryPoints,
  percent,
  playedAgo,
  rankLabel,
  riotId,
  streakLabel,
  tierTone,
  winRate,
  type CareerLookup,
  type ChampSelectView,
  type Language,
  type PickStats,
  type PlayerNote,
  type PlayerSummary,
  type RankedRecord,
  type Seat,
  type SeatRating,
  type Side,
} from "@winer/shared";

import { CARD_ATTRIBUTE, clearCard, setCard } from "./card";
import { championIcon, h, profileIcon } from "./dom";
import { premadeChip } from "./groups";
import { text, textWith } from "./i18n";

/** The client's party rows and the name block inside each. Class names are the client's and change
 *  between patches: a miss degrades to the panel. */
export const ROW_SELECTOR = ".party.visible .summoner-wrapper.visible.left";
export const NAME_SELECTOR = ".player-name-wrapper";
/** The row's column of text beside the champion: the client's status line, the position and the
 *  name, clipped to those three (measured on 16.19); the name's own box is one 16px line. */
export const DETAILS_SELECTOR = ".player-details";
const INLINE_CLASS = "winer-inline";
/** On a line: whose it is, for a click on it (the lobby's cards carry the same). */
const PUUID_ATTRIBUTE = "data-winer-puuid";
/** On a party row: the mark of its player (玩家标记), which draws the row's stripe (`style.css`). */
export const MARK_ATTRIBUTE = "data-winer-mark";
/** On a party row: whose history a click on the row opens (`history.ts`), which shows a pointer
 *  over it (`style.css`). Not the line's attribute: the lobby's cards carry that one, and clearing
 *  the lobby takes it off every element. */
export const HISTORY_ATTRIBUTE = "data-winer-history";
/** What in a party row is the client's own to act on: its buttons, and what it makes one (the trade
 *  and swap icons among them), read by `onRowControl`. Beyond the details column
 *  (docs/platform-notes.md) the row is not measured: these are the forms such a control takes. */
const ROW_CONTROLS = [
  "button",
  "a",
  "input",
  "select",
  "textarea",
  "label",
  "[role='button']",
  "[role='link']",
  "[role='menuitem']",
  "[role='checkbox']",
  "[class*='button']",
  "[class*='trade']",
  "[class*='swap']",
  "[class*='dropdown']",
  "lol-uikit-flat-button",
  "lol-uikit-flat-button-secondary",
  "lol-uikit-close-button",
  "lol-uikit-flat-checkbox",
  "lol-uikit-radio-input",
  "lol-uikit-framed-dropdown",
].join(", ");
/** What in a party row is the player's or winer's, never one of the client's controls: the details
 *  column, the name, winer's line. */
const ROW_CONTENT = `${DETAILS_SELECTOR}, ${NAME_SELECTOR}, .${INLINE_CLASS}`;

/** Whether `part` of the party `row` is on one of the client's own controls in it: the pointer there
 *  shows no card, and a click there, or one whose press started there, is the client's (`card.ts`,
 *  `history.ts`). That is the nearest thing around `part` inside the row that `ROW_CONTROLS` finds,
 *  or whose tag names a button (the client's custom elements, which no selector finds by a part of
 *  their name), unless it holds the details column, the name or winer's line: a container whose
 *  class mentions a trade or a button is the row, not one of its controls. */
export function onRowControl(part: Element, row: Element): boolean {
  for (let node: Element | null = part; node && node !== row; node = node.parentElement) {
    if (node.matches(ROW_CONTENT)) return false;
    if (node.matches(ROW_CONTROLS) || node.localName.includes("button"))
      return node.querySelector(ROW_CONTENT) === null;
  }
  return false;
}

function summaryOf(seat: Seat): PlayerSummary | null {
  return seat.stats.state === "ready" ? seat.stats : null;
}

/** The rank: the one of the queue the game is ranked by where it is (`record`, unranked included,
 *  so that a Flex game never shows the Solo/Duo rank in its place), else Solo/Duo's, else Flex's. */
export function rankChip(
  summary: PlayerSummary,
  language: Language,
  record: RankedRecord | null | undefined = null,
): HTMLElement {
  const rank = shownRank(summary, record);
  if (!rank) return h("span", { class: "winer-muted" }, text(language, "unranked"));
  return h(
    "span",
    { class: "winer-rank" },
    h("span", { class: "winer-tier", style: `background:${TIER_COLORS[rank.tier]}` }),
    rankLabel(rank, language, true),
  );
}

export function rateClass(ratio: number | null): string {
  if (ratio === null) return "winer-muted";
  return ratio >= 0.55 ? "winer-win" : ratio <= 0.45 ? "winer-loss" : "";
}

/** The tier, its grade letter first where the scheme grades; the score and the quip on hover. */
export function standingChip(rating: SeatRating | null): HTMLElement | null {
  if (!rating) return null;
  const grade = rating.grade === null ? undefined : GRADE_LETTERS[rating.grade];
  return h(
    "span",
    {
      class: `winer-standing winer-standing--${tierTone(rating.tier, rating.tiers)}`,
      title: [rating.score.toFixed(1), rating.quip].filter(Boolean).join(" · "),
    },
    grade ? `${grade} ${rating.label}` : rating.label,
  );
}

/** The roast title recent games earned (`版本答案`), while titles are on. */
export function titleChip(rating: SeatRating | null): HTMLElement | null {
  const title = rating?.title;
  return title ? h("span", { class: "winer-title" }, title) : null;
}

/** The local player's side, on a map of two: the client's champ select never says it. */
function sideChip(seat: Seat, side: Side | null, language: Language): HTMLElement | null {
  if (!seat.isSelf || !side) return null;
  return h("span", { class: `winer-side winer-side--${side}` }, text(language, side));
}

/** The rank a line shows ([`rankChip`]). */
function shownRank(summary: PlayerSummary, record: RankedRecord | null | undefined) {
  return record ? record.rank : (summary.ranked.solo ?? summary.ranked.flex);
}

/** A figure of the line as a tinted pill (DESIGN.md, In the client): neutral, a win rate's colour, or
 *  gold for mastery. */
type PillTone = "neutral" | "win" | "loss" | "gold";

function pill(tone: PillTone, ...children: (Node | string)[]): HTMLElement {
  return h("span", { class: `winer-pill winer-pill--${tone}` }, ...children);
}

/** A win rate's pill tone: green and red away from half, as `rateClass`. */
function rateTone(ratio: number | null): PillTone {
  const tone = rateClass(ratio);
  return tone === "winer-win" ? "win" : tone === "winer-loss" ? "loss" : "neutral";
}

/** The tier as a tinted pill in its tone, ringed in it, its grade letter first where the scheme
 *  grades. */
function tierPill(rating: SeatRating | null): HTMLElement | null {
  if (!rating) return null;
  const grade = rating.grade === null ? undefined : GRADE_LETTERS[rating.grade];
  return h(
    "span",
    { class: `winer-pill winer-pill--tier winer-pill--${tierTone(rating.tier, rating.tiers)}` },
    grade ? `${grade} ${rating.label}` : rating.label,
  );
}

/** `本英雄 8场 63%`; under five games the count alone, `本英雄 1场`, as one game reads 100% or 0%;
 *  `本英雄 近48场未用`; nothing where the player has none of the kind of game. */
function pickPill(pick: PickStats, language: Language): HTMLElement | null {
  if (pick.window === 0) return null;
  if (pick.games === 0) return pill("neutral", textWith(language, "pickNone", { n: pick.window }));
  const games = textWith(language, "pickGames", { games: pick.games });
  if (pick.games < TELLING_GAMES) return pill("neutral", games);
  const ratio = winRate(pick.wins, pick.games);
  return pill(rateTone(ratio), `${games} ${percent(ratio)}`);
}

type Career = Extract<CareerLookup, { state: "found" }>;

/** WeGame's record of the seat's champion, where it has one (the experimental source). */
function careerOf(seat: Seat): Career | null {
  return seat.career?.state === "found" ? seat.career : null;
}

/** `WeGame生涯 3000场 45%`, in the pick's place; under five games the count alone. */
function careerPill(career: Career, language: Language): HTMLElement {
  const games = textWith(language, "careerGames", {
    label: text(language, "careerLabel"),
    games: career.total,
  });
  if (career.total < TELLING_GAMES) return pill("neutral", games);
  const ratio = winRate(career.wins, career.total);
  return pill(rateTone(ratio), `${games} ${percent(ratio)}`);
}

/** A tile's sub of whole lines: each part breaks only from the next, never inside, and is cut by
 *  no ellipsis, pinned or not (`style.css`, `.winer-card-sub--wrap`; the owner asked, 2026-12-11). */
function lines(...parts: string[]): HTMLElement {
  const sub = h("span", { class: "winer-card-sub winer-card-sub--wrap" });
  parts.forEach((part, index) => {
    if (index > 0) sub.append(h("wbr"));
    sub.append(h("span", {}, part));
  });
  return sub;
}

/** The card's WeGame tile where there are no figures: a dash, and why (an expired login above all,
 *  which the owner took for the feature missing, 2026-12-11). */
function careerWhyTile(seat: Seat, language: Language): HTMLElement | null {
  const career = seat.career;
  if (!career || career.state === "found") return null;
  const why = text(language, `careerWhy_${career.state}`).split("|");
  return tile(text(language, "careerLabel"), "—", lines(...why));
}

/** The card's WeGame tile: the win rate from five games on, else the count, and where the
 *  figures come from. */
function careerTile(career: Career, language: Language): HTMLElement {
  const counts = {
    games: career.total,
    wins: career.wins,
    losses: career.total - career.wins,
  };
  const label = text(language, "careerLabel");
  const sub = () =>
    lines(
      textWith(language, "cardCareerScope", counts),
      textWith(language, "cardCareerRecord", counts),
    );
  if (career.total < TELLING_GAMES)
    return tile(
      label,
      textWith(language, career.total === 1 ? "cardPickGame" : "cardPickGames", counts),
      sub(),
    );
  const ratio = winRate(career.wins, career.total);
  return tile(label, percent(ratio), sub(), rateClass(ratio));
}

/** `熟练 32级`; `熟练 0` where the player has never earned a point with the champion. */
function masteryPill(pick: PickStats, language: Language): HTMLElement | null {
  const mastery = pick.mastery;
  if (!mastery) return null;
  return mastery.points > 0
    ? pill("gold", textWith(language, "masteryLevel", { level: mastery.level }))
    : pill("neutral", text(language, "masteryZero"));
}

type Family = PlayerSummary["recent"]["family"];

/** The kind of game a recent form is read within, after its count: `近20场大乱斗里`; nothing for a
 *  rotating mode, which the plugin cannot name, nor for a form over every kind. */
function familyWord(family: Family, language: Language): string {
  return family === "rift"
    ? text(language, "familyRift")
    : family === "aram"
      ? text(language, "familyAram")
      : family === "arena"
        ? text(language, "familyArena")
        : "";
}

/** The kind on its own, as the recent tile's sub starts: `大乱斗`, else `本模式` for a rotating
 *  mode and `所有模式` for a form over every kind. */
function familyName(family: Family, language: Language): string {
  if (family === "other") return text(language, "familyOther");
  if (family === null) return text(language, "familyAll");
  return familyWord(family, language).trim();
}

/** One of the card's figures: what it is, the figure, and what it is of. */
function tile(label: string, figure: string, sub: string | HTMLElement, tone = ""): HTMLElement {
  return h(
    "div",
    { class: "winer-card-tile" },
    h("span", { class: "winer-card-label" }, label),
    h("span", { class: tone ? `winer-card-figure ${tone}` : "winer-card-figure" }, figure),
    typeof sub === "string" ? h("span", { class: "winer-card-sub" }, sub) : sub,
  );
}

/** The champion's tile: from five games on the win rate (`63%`, coloured), under five the count
 *  (`1场`), as one game reads 100% or 0%, and `—` for none; under it the window the games were
 *  counted within (`近44场大乱斗里`), then the games (`只玩了1场 · 0胜1负`). Where the two are wider
 *  than the tile, as they are in Chinese with a mode, the games go whole onto a second line
 *  (`style.css`) rather than break inside their figures or lose them to an ellipsis. */
function pickTile(pick: PickStats, family: Family, language: Language): HTMLElement {
  const label = text(language, "cardPick");
  const within = textWith(language, "cardPickWithin", {
    n: pick.window,
    mode: familyWord(family, language),
  });
  const sub = (games: string) =>
    h(
      "span",
      { class: "winer-card-sub winer-card-sub--wrap" },
      within,
      h("wbr"),
      h("span", {}, games),
    );
  const counts = { games: pick.games, wins: pick.wins, losses: pick.games - pick.wins };
  if (pick.games === 0) return tile(label, "—", sub(text(language, "cardPickNone")));
  if (pick.games < TELLING_GAMES)
    return tile(
      label,
      textWith(language, pick.games === 1 ? "cardPickGame" : "cardPickGames", counts),
      sub(textWith(language, "cardPickFew", counts)),
    );
  const ratio = winRate(pick.wins, pick.games);
  const result = tile(
    label,
    percent(ratio),
    sub(textWith(language, "cardPickSome", counts)),
    rateClass(ratio),
  );
  // The themed card's bar has the very same sample threshold and rounding as its label.
  result.classList.add("winer-card-meter");
  result.style.setProperty("--winer-rate", percent(ratio));
  return result;
}

/** The rank line of the card: the record of the queue the game is ranked by where there is one
 *  (`单双排 钻石 II · 19 场，胜率 53%`, `灵活组排 未定级`), else the rank (`段位 钻石 II`). */
function rankPart(
  summary: PlayerSummary,
  record: RankedRecord | null | undefined,
  language: Language,
) {
  const rank = shownRank(summary, record);
  const label = rank ? rankLabel(rank, language, true) : text(language, "unranked");
  const games = rank ? rank.wins + rank.losses : 0;
  if (record && rank && games > 0)
    return textWith(language, "rankedRecord", {
      queue: text(language, record.queue),
      rank: label,
      games,
      rate: percent(winRate(rank.wins, games)),
    });
  if (record)
    return textWith(language, "rankedQueue", { queue: text(language, record.queue), rank: label });
  return textWith(language, "rankLine", { rank: label });
}

/** A player's card beside their line (`card.ts`): who they are, their tier and title, the chips
 *  their line has (note, side, party), the rank and form score; then the figures as tiles, the
 *  win rate over the window (`近44场胜率`, the mode and the streak under it) and KDA, and once they
 *  have a champion their games and mastery with it; the tier's quip, the note's text, and what a
 *  click does. `null` for a seat without stats. */
export function seatCard(
  seat: Seat,
  language: Language,
  side: Side | null = null,
  now = Date.now(),
): HTMLElement | null {
  const summary = summaryOf(seat);
  if (!summary) return null;
  const rating = seat.rating;
  const name = seat.name ?? summary.name;
  const chips = [
    markChip(seat, language),
    tierPill(rating),
    titleChip(rating),
    ...contextChips(seat, language, side),
  ];
  const meta = [
    rankPart(summary, seat.rankedRecord, language),
    rating && textWith(language, "cardScore", { score: rating.score.toFixed(1) }),
  ];
  const form = summary.recent;
  const tiles: HTMLElement[] = [];
  if (form.games > 0) {
    const ratio = winRate(form.wins, form.games);
    tiles.push(
      tile(
        textWith(language, "cardRecent", { n: form.games }),
        percent(ratio),
        [familyName(form.family, language), streakLabel(form.streak, language)]
          .filter(Boolean)
          .join(" · "),
        rateClass(ratio),
      ),
      tile(
        "KDA",
        formatKda(kda(form.kills, form.deaths, form.assists)),
        textWith(language, "cardKdaSub", { n: form.games }),
      ),
    );
    // These are the only two tiles the themed card sets side by side. Every other tile has
    // room for the whole window, career source, mastery or explanation even when this pair is absent.
    for (const stat of tiles) stat.classList.add("winer-card-stat");
  }
  const pick = seat.pick;
  if (pick && pick.window > 0) tiles.push(pickTile(pick, form.family, language));
  const career = careerOf(seat);
  if (career) tiles.push(careerTile(career, language));
  else {
    const why = careerWhyTile(seat, language);
    if (why) tiles.push(why);
  }
  const mastery = pick?.mastery;
  if (mastery) {
    const detail =
      mastery.points > 0
        ? tile(
            text(language, "cardMastery"),
            textWith(language, "cardMasteryLevel", { level: mastery.level }),
            [masteryPoints(mastery.points, language), playedAgo(mastery.lastPlayed, now, language)]
              .filter(Boolean)
              .join(" · "),
          )
        : tile(text(language, "cardMastery"), "0", text(language, "masteryHintNever"));
    detail.classList.add("winer-card-mastery");
    tiles.push(detail);
  }
  return h(
    "div",
    { class: "winer-card-body" },
    h(
      "div",
      { class: "winer-card-head" },
      seat.championId > 0
        ? championIcon(seat.championId, 34)
        : (profileIcon(summary.iconId, 34) ?? championIcon(0, 34)),
      h(
        "div",
        { class: "winer-card-who" },
        h(
          "div",
          { class: "winer-card-name" },
          name ? name.gameName : text(language, "hidden"),
          name?.tagLine ? h("span", { class: "winer-muted" }, `#${name.tagLine}`) : null,
        ),
        chips.some(Boolean) ? h("div", { class: "winer-card-chips" }, ...chips) : null,
        h("div", { class: "winer-card-meta" }, meta.filter(Boolean).join(" · ")),
      ),
    ),
    tiles.length > 0
      ? h("div", { class: "winer-card-tiles" }, ...tiles)
      : h("div", { class: "winer-card-line" }, text(language, "noGames")),
    form.games === 0 && tiles.length > 0
      ? h("div", { class: "winer-card-line" }, text(language, "noGames"))
      : null,
    rating?.quip ? h("div", { class: "winer-card-quip" }, rating.quip) : null,
    noteLine(seat.note, language),
    seat.puuid ? h("div", { class: "winer-card-foot" }, text(language, "cardOpen")) : null,
  );
}

/** What a seat's card shows, so an unchanged card is not drawn again: the line's own key, and who
 *  the player is. */
/** Whose card a seat's is, across its row being drawn again: its cell, else its player. */
function seatId(seat: Seat): string | undefined {
  if (seat.cellId !== null && seat.cellId !== undefined) return `cell:${seat.cellId}`;
  return seat.puuid ? `player:${seat.puuid}` : undefined;
}

function cardKey(seat: Seat, language: Language, side: Side | null): string {
  const summary = summaryOf(seat);
  return [
    lineKey(seat, language, side),
    seat.puuid,
    riotId(seat.name ?? summary?.name ?? null),
  ].join("|");
}

/** Who the player is to the user, on their line and in their card: a note of text alone (备注; a
 *  mark goes first instead, `markChip`), the side on the local player's line, the party where one
 *  is known. */
function contextChips(seat: Seat, language: Language, side: Side | null): (HTMLElement | null)[] {
  return [
    seat.note && !seat.note.tag ? noteChip(seat.note, language) : null,
    sideChip(seat, side, language),
    seat.premade === null ? null : premadeChip(seat.premade, language, seat.premadeInferred),
  ];
}

/** 玩家标记: the mark the user gave the player, first on their line and in their card. */
function markChip(seat: Seat, language: Language): HTMLElement | null {
  return seat.note?.tag ? noteChip(seat.note, language) : null;
}

/** The card's line of what the user wrote: `你标记过：[带不动] 抢龙不看小地图`, or `备注：…` for a
 *  note of text alone. */
function noteLine(note: PlayerNote | null, language: Language): HTMLElement | null {
  if (!note) return null;
  if (!note.tag)
    return note.text
      ? h("div", { class: "winer-card-line" }, textWith(language, "cardNote", { text: note.text }))
      : null;
  return h(
    "div",
    { class: "winer-card-line winer-card-mark" },
    h("span", { class: "winer-muted" }, text(language, "cardMarked")),
    noteChip(note, language),
    note.text ? h("span", {}, note.text) : null,
  );
}

/** `[峡谷公务员] [近48场 60%] [KDA 3.2]` as pills; once the seat has a champion the figures are its:
 *  `[峡谷公务员] [本英雄 8场 63%] [熟练 32级]`, WeGame's record in the pick's place where it has one
 *  (`[WeGame生涯 3000场 45%]`, the pick then in the card). The note's tag, the side and the party go between the
 *  first figure and the second: the row has 220px (`style.css`), so the tier and the first figure
 *  always show, and what does not fit is cut with an ellipsis. All of it is in the player's card
 *  (`seatCard`). */
export function statsLine(seat: Seat, language: Language, side: Side | null = null): HTMLElement {
  const summary = summaryOf(seat);
  const context = contextChips(seat, language, side);
  // 玩家标记: the mark leads, before the tier.
  const mark = markChip(seat, language);
  if (seat.stats.state === "loading")
    return h(
      "span",
      { class: "winer-line" },
      mark,
      ...context,
      h("span", { class: "winer-muted" }, text(language, "loading")),
    );
  if (!summary)
    return h(
      "span",
      { class: "winer-line" },
      mark,
      ...context,
      h(
        "span",
        { class: "winer-muted" },
        seat.stats.state === "hidden" ? text(language, "hidden") : text(language, "failed"),
      ),
    );
  if (seat.pick) {
    const career = careerOf(seat);
    return h(
      "span",
      { class: "winer-line" },
      mark,
      tierPill(seat.rating),
      career ? careerPill(career, language) : pickPill(seat.pick, language),
      ...context,
      masteryPill(seat.pick, language),
    );
  }
  const form = summary.recent;
  const ratio = winRate(form.wins, form.games);
  return h(
    "span",
    { class: "winer-line" },
    mark,
    tierPill(seat.rating),
    form.games > 0
      ? pill(
          rateTone(ratio),
          textWith(language, "recentPill", { n: form.games, rate: percent(ratio) }),
        )
      : pill("neutral", text(language, "noGames")),
    ...context,
    form.games > 0 &&
      pill("neutral", `KDA ${formatKda(kda(form.kills, form.deaths, form.assists))}`),
  );
}

const NOTE_TAG = {
  ace: "noteAce",
  reliable: "noteReliable",
  weak: "noteWeak",
  toxic: "noteToxic",
  troll: "noteTroll",
} as const;

/** The user's note from winer: its mark (or 备注) as a filled pill in the mark's colour; its text is
 *  in the player's card. Never in a chat line. */
export function noteChip(note: PlayerNote, language: Language): HTMLElement {
  const label = text(language, note.tag ? NOTE_TAG[note.tag] : "note");
  return h(
    "span",
    { class: note.tag ? `winer-note winer-note--${note.tag}` : "winer-note" },
    label,
  );
}

function resultTicks(summary: PlayerSummary): HTMLElement {
  return h(
    "span",
    { class: "winer-ticks" },
    ...summary.recent.matches
      .slice(0, 10)
      .map((game) =>
        h("i", { class: game.remake ? "" : game.win ? "winer-tick-win" : "winer-tick-loss" }),
      ),
  );
}

/** What a line shows, so an unchanged line is not rewritten: every write is a DOM mutation, and
 *  the observer that drives rendering would answer it with another render. */
export function lineKey(seat: Seat, language: Language, side: Side | null = null): string {
  const summary = summaryOf(seat);
  const rank = summary ? shownRank(summary, seat.rankedRecord) : null;
  const form = summary?.recent;
  const pick = seat.pick;
  return [
    language,
    seat.championId,
    pick?.games,
    pick?.wins,
    pick?.window,
    pick?.mastery?.level,
    pick?.mastery?.points,
    pick?.mastery?.lastPlayed,
    seat.career?.state,
    careerOf(seat)?.total,
    careerOf(seat)?.wins,
    seat.rankedRecord?.queue,
    rank?.wins,
    rank?.losses,
    seat.isSelf ? side : null,
    seat.premade,
    seat.premadeInferred,
    seat.note?.tag,
    seat.note?.text,
    seat.stats.state,
    seat.rating?.label,
    seat.rating?.grade,
    seat.rating?.score,
    seat.rating?.title,
    seat.rating?.quip,
    rank?.tier,
    rank?.division,
    form?.wins,
    form?.games,
    form?.streak,
    form?.kills,
    form?.deaths,
    form?.assists,
  ].join("|");
}

/** Sets `name` on `element` to `value`, or takes it off for none, only when that changes it:
 *  every write is a DOM mutation. */
function attribute(element: Element, name: string, value: string): void {
  if ((element.getAttribute(name) ?? "") === value) return;
  if (value) element.setAttribute(name, value);
  else element.removeAttribute(name);
}

/** A party row without a seat to show, as when its player left the view: no line, no card, and no
 *  history to open. */
function forgetRow(row: Element): void {
  row.querySelectorAll(`.${INLINE_CLASS}`).forEach((line) => line.remove());
  clearCard(row);
  attribute(row, HISTORY_ATTRIBUTE, "");
}

/** Writes one line under each party row's name. Returns how many rows it found. A line names its
 *  player (`data-winer-puuid`), and so does its row (`data-winer-history`): a click anywhere on the
 *  row but on the client's own controls in it opens their history (`history.ts`), and the pointer
 *  anywhere there shows their card. The line goes at the end of the row's details column, which
 *  the style lets it show below (`style.css`): inside the name's box the client clips it away. A row
 *  without that column takes it after the name. */
export function decorateRows(root: ParentNode, view: ChampSelectView, language: Language): number {
  const rows = [...root.querySelectorAll<HTMLElement>(ROW_SELECTOR)];
  rows.forEach((row, index) => {
    const seat = view.myTeam[index];
    // 玩家标记: the row's stripe, written only when it changed. Attributes are not what the
    // observer that drives rendering watches.
    attribute(row, MARK_ATTRIBUTE, seat?.note?.tag ?? "");
    const details = row.querySelector<HTMLElement>(DETAILS_SELECTOR);
    const anchor = row.querySelector<HTMLElement>(NAME_SELECTOR);
    if (!seat || !(details || anchor)) {
      forgetRow(row);
      return;
    }
    const line =
      row.querySelector<HTMLElement>(`.${INLINE_CLASS}`) ?? h("div", { class: INLINE_CLASS });
    // Moved only when it is not there yet, or the client redrew the column without it.
    if (details) {
      if (line.parentElement !== details) details.append(line);
    } else if (!line.isConnected) anchor?.after(line);
    const key = lineKey(seat, language, view.side);
    if (line.dataset.key !== key) {
      line.dataset.key = key;
      line.replaceChildren(statsLine(seat, language, view.side));
    }
    // The history panel, from the line and from the whole row. Written only when it changed, as
    // the line is.
    const puuid = seat.puuid ?? "";
    attribute(line, PUUID_ATTRIBUTE, puuid);
    attribute(row, HISTORY_ATTRIBUTE, puuid);
    // The card shows at once; a system tooltip, from a line an older plugin drew, would follow it.
    if (line.hasAttribute("title")) line.removeAttribute("title");
    // The card is the whole row's, the line a part of it: one card, wherever on the row the
    // pointer is.
    if (summaryOf(seat))
      setCard(
        row,
        cardKey(seat, language, view.side),
        () => seatCard(seat, language, view.side) ?? h("div"),
        row,
        seatId(seat),
      );
    else clearCard(row);
  });
  return rows.length;
}

/** Takes winer's lines out of the party rows, and with them the rows' stripes, cards and clicks. */
export function clearRows(root: ParentNode): void {
  root.querySelectorAll(`.${INLINE_CLASS}`).forEach((line) => line.remove());
  root
    .querySelectorAll(`[${MARK_ATTRIBUTE}]`)
    .forEach((row) => row.removeAttribute(MARK_ATTRIBUTE));
  root
    .querySelectorAll(`[${HISTORY_ATTRIBUTE}], .summoner-wrapper[${CARD_ATTRIBUTE}]`)
    .forEach(forgetRow);
}

/** The fallback panel's rows: icon, name, rank and form, last ten results. With `open`, a known
 *  player's row is a button that opens their history, as the lobby panel's rows are. */
export function panelRows(
  view: ChampSelectView,
  language: Language,
  open?: (puuid: string, anchor: Element) => void,
): HTMLElement {
  return h(
    "ol",
    { class: "winer-rows" },
    ...view.myTeam.map((seat) => {
      const summary = summaryOf(seat);
      const content = [
        championIcon(seat.championId, 28),
        h(
          "span",
          { class: "winer-who" },
          h(
            "span",
            { class: "winer-name" },
            riotId(seat.name ?? summary?.name ?? null) || text(language, "hidden"),
          ),
          statsLine(seat, language, view.side),
        ),
        summary ? resultTicks(summary) : null,
      ];
      const kind = seat.isSelf
        ? "winer-row winer-row--self"
        : seat.note?.tag
          ? `winer-row winer-row--mark winer-row--mark-${seat.note.tag}`
          : "winer-row";
      const puuid = seat.puuid;
      // Each row shows its player's card, as the client's own rows' lines do.
      const card = (element: HTMLElement) => {
        if (summary)
          setCard(
            element,
            cardKey(seat, language, view.side),
            () => seatCard(seat, language, view.side) ?? h("div"),
            element,
            seatId(seat),
          );
        return element;
      };
      if (!open || !puuid) return card(h("li", { class: kind }, ...content));
      const button = card(
        h("button", { type: "button", class: `${kind} winer-row--button` }, ...content),
      );
      button.addEventListener("click", () => open(puuid, button));
      return h("li", {}, button);
    }),
  );
}
