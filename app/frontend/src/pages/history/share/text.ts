// 复制文字: what a card says, as lines to paste into a chat (the formats of share-spec.json; the
// picked card's is its own: the record, then a line a game). Built from the card's model, so the
// names the switches left off the card stay out of the text too.
import type { Translate } from "../../../lib/i18n";
import type { BoardCard, BoardRow, MatchCard, PickedCard, RecordCard, ShareCard } from "./model";

/** ` · ` between facts, without the space a full-width bracket already leaves: `（37%）· 参团`. */
function facts(parts: readonly (string | null)[]): string {
  return parts
    .filter((part): part is string => Boolean(part))
    .join(" · ")
    .replaceAll("） ·", "）·");
}

function sign(name: string | null, brand: string, t: Translate): string {
  return t("share.sign", { text: name ? `${name} · ${brand}` : brand });
}

function matchText(card: MatchCard, t: Translate): string {
  const scored = card.crest
    ? `${t("share.score")} ${card.crest.score}${t("share.paren", {
        text: `${card.crest.grade.letter} ${card.gradeName ?? ""}`.trim(),
      })}`
    : null;
  const { kills, deaths, assists, value } = card.kda;
  return [
    t("share.bracket", { text: card.result.text }) +
      facts([
        card.queue,
        `${card.championName} ${kills}/${deaths}/${assists}`,
        `${card.words.kda} ${value}`,
        scored,
        card.award?.toUpperCase() ?? null,
      ]),
    card.title
      ? t("share.colon", {
          label: t("share.titleLabel"),
          text: `${card.title.name}${t("share.dash")}${card.title.why}`,
        })
      : null,
    card.evaluation
      ? t("share.colon", { label: t("share.quipLabel"), text: card.evaluation.quip })
      : null,
    facts([
      card.why?.facts ? card.why.text : null,
      ...card.medals.map((medal) => medal.text),
      `${t("share.stat.damage")} ${card.damage}${
        card.damageShare ? t("share.paren", { text: card.damageShare }) : ""
      }`,
      card.killParticipation ? `${t("share.stat.kp")} ${card.killParticipation}` : null,
      card.length,
      card.time,
    ]),
    sign(card.name, card.words.brand, t),
  ]
    .filter((line): line is string => line !== null)
    .join("\n");
}

function player(row: BoardRow, t: Translate): string {
  const who = row.named ? `${row.name}${t("share.paren", { text: row.championName })}` : row.name;
  return [
    who,
    `${row.kills}/${row.deaths}/${row.assists}`,
    row.score?.text ?? null,
    row.award?.toUpperCase() ?? null,
  ]
    .filter((part): part is string => part !== null)
    .join(" ");
}

function boardText(card: BoardCard, t: Translate): string {
  const [mine, theirs] = card.sides;
  const versus = card.comparison.slice(0, 2).map((row) => `${row.label} ${row.own}:${row.enemy}`);
  return [
    t("share.bracket", { text: card.result.text }) +
      facts([
        card.queue,
        `${card.words.kills} ${mine.kills}:${theirs.kills}`,
        ...versus,
        card.length,
        card.time,
      ]),
    ...card.sides.map((side) =>
      t("share.colon", {
        label: t(side.own ? "share.own" : "share.enemy"),
        text: side.rows.map((row) => player(row, t)).join(t("share.join")),
      }),
    ),
    sign(card.name, card.words.brand, t),
  ].join("\n");
}

function recordText(card: RecordCard, t: Translate): string {
  const { figures, standing, best } = card;
  return [
    t("share.bracket", { text: card.words.brand }) + card.scope,
    facts([
      t("share.wl", { wins: figures.wins, losses: figures.losses }),
      `${card.words.rate} ${figures.rate}`,
      `${card.words.kda} ${figures.kda}`,
      `${card.words.average} ${figures.average}`,
      card.streak?.text ?? null,
      ...card.counts.map((count) => `${count.label} ${count.n}`),
    ]),
    standing
      ? facts([
          `${t("share.strength")} ${standing.letter} ${standing.score} ${standing.label}${t(
            "share.paren",
            { text: standing.scope },
          )}`,
          standing.title
            ? t("share.colon", { label: t("share.titleLabel"), text: standing.title })
            : null,
          standing.quip
            ? t("share.colon", { label: t("share.quipLabel"), text: standing.quip })
            : null,
        ])
      : null,
    best
      ? t("share.colon", {
          label: card.words.best,
          text: facts([
            `${best.name} ${best.line}`,
            `${card.words.score} ${best.score}${
              best.grade ? t("share.paren", { text: best.grade.letter }) : ""
            }`,
            best.award?.toUpperCase() ?? null,
            best.date,
          ]),
        })
      : null,
    card.champions.length > 0
      ? t("share.colon", {
          label: t("share.mostPlayed"),
          text: card.champions
            .map((tile) => `${tile.name} ${tile.games} ${tile.rate}`)
            .join(t("share.join")),
        })
      : null,
    sign(card.name, card.words.brand, t),
  ]
    .filter((line): line is string => line !== null)
    .join("\n");
}

/** The picked games' record on one line, then a line a game, newest first. */
function pickedText(card: PickedCard, t: Translate): string {
  const { figures, awards } = card;
  return [
    t("share.bracket", { text: card.words.plate }) +
      facts([
        t("share.games", { n: card.rows.length }),
        t("share.wl", { wins: figures.wins, losses: figures.losses }),
        `${card.words.rate} ${figures.rate}`,
        `${card.words.kda} ${figures.kda}`,
        `${card.words.average} ${figures.average}`,
        // Not where the games cannot say: a client's own copy carries no award.
        ...(awards ? [`MVP ${awards.mvp}`, `SVP ${awards.svp}`] : []),
      ]),
    ...card.rows.map((row) =>
      facts([
        `${row.date} ${row.result.text} ${row.queue}`,
        [row.championName, `${row.kills}/${row.deaths}/${row.assists}`].filter(Boolean).join(" "),
        row.score
          ? `${card.words.score} ${row.score.text}${
              row.grade ? t("share.paren", { text: row.grade.letter }) : ""
            }`
          : null,
        row.award?.toUpperCase() ?? null,
        ...row.medals.map((medal) => medal.text),
      ]),
    ),
    sign(card.name, card.words.brand, t),
  ].join("\n");
}

/** The text 复制文字 copies for `card`. */
export function shareText(card: ShareCard, t: Translate): string {
  switch (card.kind) {
    case "match":
      return matchText(card, t);
    case "board":
      return boardText(card, t);
    case "record":
      return recordText(card, t);
    case "picked":
      return pickedText(card, t);
  }
}
