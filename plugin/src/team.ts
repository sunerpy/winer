// Teammates' form inside the client's champ select: a line under each name in the client's own
// party rows, or, when those rows cannot be found, a compact panel of the same facts.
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

import { championIcon, h } from "./dom";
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

/** `本英雄 8场 63%`, or `本英雄 近48场未用`; nothing where the player has none of the kind of game. */
function pickChip(pick: PickStats, language: Language): HTMLElement | null {
  if (pick.window === 0) return null;
  if (pick.games === 0)
    return h("span", { class: "winer-muted" }, textWith(language, "pickNone", { n: pick.window }));
  const ratio = winRate(pick.wins, pick.games);
  // A rate over a game or two is shown, not coloured.
  const tone = pick.games < TELLING_GAMES ? "" : rateClass(ratio);
  return h(
    "span",
    {},
    textWith(language, "pickGames", { games: pick.games }),
    " ",
    h("span", { class: tone }, percent(ratio)),
  );
}

/** `熟练度 41.2万`; `熟练度 0` where the player has never earned a point with the champion. */
function masteryChip(pick: PickStats, language: Language): HTMLElement | null {
  const mastery = pick.mastery;
  if (!mastery) return null;
  return h(
    "span",
    {},
    mastery.points > 0
      ? textWith(language, "mastery", { points: masteryPoints(mastery.points, language) })
      : text(language, "masteryNone"),
  );
}

/** What a seat's line leaves out once it shows the champion (`statsLine`), one fact a line for the
 *  tooltip: the roast title, the recent form, the champion's games and mastery, the ranked record.
 *  Empty for a seat without a champion, whose line shows its form itself. */
export function seatDetails(seat: Seat, language: Language, now = Date.now()): string {
  const summary = summaryOf(seat);
  const pick = seat.pick;
  if (!summary || !pick) return "";
  const lines: string[] = [];
  if (seat.rating?.title) lines.push(textWith(language, "titleLine", { title: seat.rating.title }));
  const form = summary.recent;
  if (form.games > 0) {
    const family =
      form.family === "rift"
        ? text(language, "familyRift")
        : form.family === "aram"
          ? text(language, "familyAram")
          : form.family === "arena"
            ? text(language, "familyArena")
            : "";
    const recent = textWith(language, "recentLine", {
      n: form.games,
      mode: family,
      rate: percent(winRate(form.wins, form.games)),
      kda: formatKda(kda(form.kills, form.deaths, form.assists)),
    });
    lines.push([recent, streakLabel(form.streak, language)].filter(Boolean).join(" · "));
  }
  if (pick.window > 0)
    lines.push(
      pick.games > 0
        ? textWith(language, "pickHint", {
            n: pick.window,
            games: pick.games,
            wins: pick.wins,
            losses: pick.games - pick.wins,
          })
        : textWith(language, "pickHintNone", { n: pick.window }),
    );
  const mastery = pick.mastery;
  if (mastery) {
    const when = playedAgo(mastery.lastPlayed, now, language);
    const figures = { level: mastery.level, points: mastery.points.toLocaleString(language) };
    lines.push(
      mastery.points === 0
        ? text(language, "masteryHintNever")
        : when
          ? textWith(language, "masteryHint", { ...figures, when })
          : textWith(language, "masteryHintShort", figures),
    );
  }
  // The rank is the line's last part, the first the ellipsis takes.
  const record = seat.rankedRecord;
  const rank = shownRank(summary, record);
  const label = rank ? rankLabel(rank, language, true) : text(language, "unranked");
  const games = rank ? rank.wins + rank.losses : 0;
  if (record && rank && games > 0)
    lines.push(
      textWith(language, "rankedRecord", {
        queue: text(language, record.queue),
        rank: label,
        games,
        rate: percent(winRate(rank.wins, games)),
      }),
    );
  else if (record)
    lines.push(
      textWith(language, "rankedQueue", { queue: text(language, record.queue), rank: label }),
    );
  else lines.push(textWith(language, "rankLine", { rank: label }));
  return lines.join("\n");
}

/** `蓝色方 · 开黑 1 · 峡谷公务员 · 版本答案 · 钻石 II · 60% · KDA 3.2 · 3 连胜`, the side on the
 *  local player's line only, the party where one is known. Once the seat has a champion the row's
 *  220px go to it instead: `峡谷公务员 · 本英雄 8场 63% · 熟练度 41.2万 · 钻石 II`, the title, the form,
 *  the KDA and the streak in the tooltip (`seatDetails`). */
export function statsLine(seat: Seat, language: Language, side: Side | null = null): HTMLElement {
  const summary = summaryOf(seat);
  const chip = sideChip(seat, side, language);
  const party =
    seat.premade === null ? null : premadeChip(seat.premade, language, seat.premadeInferred);
  const note = seat.note && noteChip(seat.note, language);
  if (seat.stats.state === "loading")
    return h(
      "span",
      { class: "winer-line" },
      chip,
      party,
      note,
      h("span", { class: "winer-muted" }, text(language, "loading")),
    );
  if (!summary)
    return h(
      "span",
      { class: "winer-line" },
      chip,
      party,
      note,
      h(
        "span",
        { class: "winer-muted" },
        seat.stats.state === "hidden" ? text(language, "hidden") : text(language, "failed"),
      ),
    );
  if (seat.pick)
    return h(
      "span",
      { class: "winer-line" },
      chip,
      party,
      note,
      standingChip(seat.rating),
      pickChip(seat.pick, language),
      masteryChip(seat.pick, language),
      rankChip(summary, language, seat.rankedRecord),
    );
  const form = summary.recent;
  const ratio = winRate(form.wins, form.games);
  const streak = streakLabel(form.streak, language);
  return h(
    "span",
    { class: "winer-line" },
    chip,
    party,
    note,
    standingChip(seat.rating),
    titleChip(seat.rating),
    rankChip(summary, language, seat.rankedRecord),
    form.games > 0 && h("span", { class: rateClass(ratio) }, percent(ratio)),
    form.games > 0 && h("span", {}, `KDA ${formatKda(kda(form.kills, form.deaths, form.assists))}`),
    streak && h("span", { class: form.streak > 0 ? "winer-win" : "winer-loss" }, streak),
  );
}

const NOTE_TAG = {
  reliable: "noteReliable",
  weak: "noteWeak",
  toxic: "noteToxic",
  troll: "noteTroll",
} as const;

/** The user's note from winer: its tag (or 备注), with the text on hover. Never in a chat line. */
function noteChip(note: PlayerNote, language: Language): HTMLElement {
  const label = text(language, note.tag ? NOTE_TAG[note.tag] : "note");
  return h(
    "span",
    {
      class: note.tag ? `winer-note winer-note--${note.tag}` : "winer-note",
      title: note.text || label,
    },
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

/** Writes one line under each party row's name. Returns how many rows it found. A line names its
 *  player (`data-winer-puuid`), so a click on it opens their history (`history.ts`). It goes at the
 *  end of the row's details column, which the style lets it show below (`style.css`): inside the
 *  name's box the client clips it away. A row without that column takes it after the name. */
export function decorateRows(root: ParentNode, view: ChampSelectView, language: Language): number {
  const rows = [...root.querySelectorAll<HTMLElement>(ROW_SELECTOR)];
  rows.forEach((row, index) => {
    const seat = view.myTeam[index];
    const details = row.querySelector<HTMLElement>(DETAILS_SELECTOR);
    const anchor = row.querySelector<HTMLElement>(NAME_SELECTOR);
    if (!seat || !(details || anchor)) return;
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
    // The history panel. Written only when it changed, as the line is.
    const puuid = seat.puuid ?? "";
    if ((line.getAttribute(PUUID_ATTRIBUTE) ?? "") !== puuid) {
      if (puuid) line.setAttribute(PUUID_ATTRIBUTE, puuid);
      else line.removeAttribute(PUUID_ATTRIBUTE);
    }
    const title = [seatDetails(seat, language), puuid ? text(language, "open") : ""]
      .filter(Boolean)
      .join("\n");
    if ((line.getAttribute("title") ?? "") !== title) {
      if (title) line.setAttribute("title", title);
      else line.removeAttribute("title");
    }
  });
  return rows.length;
}

export function clearRows(root: ParentNode): void {
  root.querySelectorAll(`.${INLINE_CLASS}`).forEach((line) => line.remove());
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
      const kind = seat.isSelf ? "winer-row winer-row--self" : "winer-row";
      const puuid = seat.puuid;
      if (!open || !puuid) return h("li", { class: kind }, ...content);
      const title = [seatDetails(seat, language), text(language, "open")]
        .filter(Boolean)
        .join("\n");
      const button = h(
        "button",
        { type: "button", class: `${kind} winer-row--button`, title },
        ...content,
      );
      button.addEventListener("click", () => open(puuid, button));
      return h("li", {}, button);
    }),
  );
}
