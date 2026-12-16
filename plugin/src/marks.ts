// 玩家标记 in the client: which marks the plugin may draw, and the panel of the teammates the user
// marked that the alert names in champ select, at the page's top right (the same place as the team
// panel, which takes these rows in when the party rows cannot be found). The Tencent plugin rules
// keep the other team out of the client page: only the user's own team is ever drawn, and with
// 在客户端里高亮和提醒 off no mark and no note at all.
import {
  type ChampSelectView,
  type Language,
  type LobbyView,
  type MarkedPlayer,
  type Settings,
} from "@winer/shared";

import { h } from "./dom";
import { text, textWith } from "./i18n";
import { noteChip } from "./team";

/** Whether the client may show the user's marks (`settings.marks.highlight`); on where the settings
 *  came from a winer before the switch. */
export function marksShown(settings: Settings): boolean {
  const marks = settings.marks as Settings["marks"] | undefined;
  return marks?.highlight !== false;
}

/** Champ select as the client may show it: never a note of the other team's, nor one of them
 *  named; with the marks off, no seat keeps its note and no one is named. */
export function champSelectShown(view: ChampSelectView, settings: Settings): ChampSelectView {
  const bare = <T extends { note: unknown }>(seat: T): T => ({ ...seat, note: null });
  const theirTeam = view.theirTeam.map(bare);
  if (marksShown(settings)) return { ...view, theirTeam, marked: markedTeammates(view) };
  return { ...view, myTeam: view.myTeam.map(bare), theirTeam, marked: [] };
}

/** The lobby as the client may show it: with the marks off, no member keeps their note. */
export function lobbyShown(view: LobbyView, settings: Settings): LobbyView {
  if (marksShown(settings)) return view;
  return { ...view, members: view.members.map((member) => ({ ...member, note: null })) };
}

/** The marked players the alert names who sit on the user's own team, as the team is listed: an
 *  enemy is never among them, whatever the view says. */
export function markedTeammates(view: ChampSelectView): MarkedPlayer[] {
  const mine = new Set(view.myTeam.flatMap((seat) => (seat.puuid ? [seat.puuid] : [])));
  const marked = view.marked as MarkedPlayer[] | undefined;
  return (marked ?? []).filter((player) => player.ally && mine.has(player.puuid));
}

/** The panel's rows: `2楼 · 夜行的风 [大神] 中路很稳，能带`, the row's stripe in the mark's colour. */
export function markedRows(players: readonly MarkedPlayer[], language: Language): HTMLElement {
  return h(
    "ol",
    { class: "winer-rows winer-marked" },
    ...players.map((player) =>
      h(
        "li",
        { class: `winer-row winer-row--mark winer-row--mark-${player.tag}` },
        h("span", { class: "winer-floor" }, textWith(language, "marksFloor", { n: player.place })),
        h(
          "span",
          { class: "winer-name winer-marked-name" },
          player.name?.gameName || text(language, "hidden"),
        ),
        noteChip({ tag: player.tag, text: player.text, name: player.name, updatedAt: 0 }, language),
        player.text
          ? h("span", { class: "winer-marked-text", title: player.text }, player.text)
          : null,
      ),
    ),
  );
}

/** The panel's own key: redrawn only when what it shows changed. */
export function markedKey(players: readonly MarkedPlayer[], language: Language): string {
  return JSON.stringify([language, players]);
}
