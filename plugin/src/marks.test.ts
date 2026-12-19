// 玩家标记 in the client: the marked teammate's row, the mark first on its line, the panel of the
// marked teammates at the top right, the lobby's members; never anything of the other team, and
// nothing at all with 在客户端里高亮和提醒 off.
import type {
  ChampSelectView,
  GameView,
  LobbyMember,
  LobbyView,
  MarkedPlayer,
  PlayerNote,
  PlayerSummary,
  Seat,
  Settings,
  Snapshot,
} from "@winer/shared";
import { afterEach, describe, expect, it } from "vitest";

import { Controller } from "./index";
import { decorateLobby, lobbyRows } from "./lobby";
import { champSelectShown, lobbyShown, markedRows, markedTeammates } from "./marks";
import { MARK_ATTRIBUTE, clearRows, decorateRows, panelRows, seatCard } from "./team";

afterEach(() => {
  document.body.replaceChildren();
  const root = document.documentElement;
  for (const name of ["data-winer-owner", "data-winer-beat", "data-winer-connected"])
    root.removeAttribute(name);
  delete root.dataset.winerTeamPanel;
});

function summary(puuid: string, name: string): PlayerSummary {
  return {
    asOf: null,
    puuid,
    name: { gameName: name, tagLine: "1" },
    level: 30,
    iconId: 1,
    private: false,
    ranked: { solo: null, flex: null },
    recent: {
      games: 10,
      wins: 5,
      kills: 5,
      deaths: 5,
      assists: 5,
      streak: 0,
      matches: [],
      champions: [],
      score: null,
      source: null,
      family: null,
      away: 0,
    },
  };
}

const note = (tag: PlayerNote["tag"], text = ""): PlayerNote => ({
  tag,
  text,
  name: null,
  updatedAt: 1,
});

function seat(puuid: string, name: string | null, extra: Partial<Seat> = {}): Seat {
  return {
    puuid,
    name: name ? { gameName: name, tagLine: "1" } : null,
    championId: 103,
    intent: false,
    position: null,
    spells: [4, 14],
    isSelf: false,
    premade: null,
    premadeInferred: false,
    note: null,
    autofilled: false,
    stats: { state: "ready", ...summary(puuid, name ?? "Hidden") },
    rating: null,
    ...extra,
  };
}

function marked(puuid: string, tag: MarkedPlayer["tag"], place: number, ally = true): MarkedPlayer {
  return {
    puuid,
    name: { gameName: puuid, tagLine: "1" },
    tag,
    text: `${puuid} note`,
    ally,
    place,
    championId: 103,
  };
}

/** Five teammates: the user, an ace, a teammate whose identity the client hides (no name of their
 *  own, the record's name, the puuid winer recovered) marked weak, one with a note of text alone,
 *  one unmarked. The other team has a marked player too, and the view names them, as a view must
 *  never: the plugin leaves them out regardless. */
function view(): ChampSelectView {
  return {
    gameId: 7,
    queueId: 420,
    timer: { phase: "BAN_PICK", endsAt: 0, totalMs: 0 },
    myTeam: [
      seat("me", "Me", { isSelf: true }),
      seat("ace", "Ace", { note: note("ace", "中路很稳") }),
      seat("hidden", null, { note: note("weak", "不看小地图") }),
      seat("text", "Text", { note: note(null, "只写了字") }),
      seat("plain", "Plain"),
    ],
    theirTeam: [seat("enemy", "Enemy", { note: note("toxic", "对面的人") })],
    myBans: [],
    theirBans: [],
    benchEnabled: false,
    bench: [],
    rerollsRemaining: 0,
    callout: [],
    side: "blue",
    recommendations: [],
    marked: [
      marked("ace", "ace", 2),
      { ...marked("hidden", "weak", 3), name: { gameName: "Hidden", tagLine: "1" } },
      marked("enemy", "toxic", 1, false),
    ],
  };
}

function partyRows(count: number): HTMLElement {
  const party = document.createElement("div");
  party.className = "party visible";
  for (let index = 0; index < count; index += 1) {
    const row = document.createElement("div");
    row.className = "summoner-wrapper visible left";
    row.insertAdjacentHTML("beforeend", '<div class="player-name-wrapper"></div>');
    party.append(row);
  }
  return party;
}

const SETTINGS = {
  general: { language: "zh-CN" },
  plugin: { teamPanel: true, lobbyPanel: true },
  marks: { alert: true, enemies: false, highlight: true, alertTags: {} },
} as unknown as Settings;

const off = { ...SETTINGS, marks: { ...SETTINGS.marks, highlight: false } } as Settings;

function snapshot(extra: Partial<Snapshot>): Snapshot {
  return {
    rev: 1,
    connection: { status: "connected", port: 1, platformId: "HN1" },
    me: null,
    phase: "ChampSelect",
    champSelect: null,
    game: null,
    friends: null,
    lobby: null,
    wegame: null,
    ...extra,
  };
}

const rowsOf = () => [...document.querySelectorAll<HTMLElement>(".summoner-wrapper")];
const lineOf = (row: HTMLElement | undefined) =>
  [...(row?.querySelectorAll(".winer-inline > .winer-line > *") ?? [])].map(
    (part) => part.textContent,
  );

describe("the marks in champ select", () => {
  it("stripes a marked teammate's row in the mark's colour and puts the mark first, the hidden one's too", () => {
    document.body.replaceChildren(partyRows(5));
    const shown = champSelectShown(view(), SETTINGS);
    expect(decorateRows(document, shown, "zh-CN")).toBe(5);
    const rows = rowsOf();
    expect(rows.map((row) => row.getAttribute(MARK_ATTRIBUTE))).toEqual([
      null,
      "ace",
      "weak",
      null,
      null,
    ]);
    expect(lineOf(rows[1])[0], "the mark leads the line").toBe("大神");
    // The seat whose identity the client hides is marked like anyone else (the owner's choice).
    expect(lineOf(rows[2])[0]).toBe("带不动");
    // A note of text alone keeps its place after the first figure, with no stripe.
    expect(lineOf(rows[3]).indexOf("备注")).toBeGreaterThan(0);

    // A mark taken off takes its stripe with it; clearing takes every stripe.
    const changed = {
      ...shown,
      myTeam: shown.myTeam.map((one) => (one.puuid === "ace" ? { ...one, note: null } : one)),
    };
    decorateRows(document, changed, "zh-CN");
    expect(rowsOf()[1]?.hasAttribute(MARK_ATTRIBUTE)).toBe(false);
    clearRows(document);
    expect(document.querySelectorAll(`[${MARK_ATTRIBUTE}]`)).toHaveLength(0);
  });

  it("says in the card what the user wrote, after the mark", () => {
    const ace = view().myTeam[1] as Seat;
    const line = seatCard(ace, "zh-CN")?.querySelector(".winer-card-mark");
    expect(line?.textContent).toBe("你标记过：大神中路很稳");
    expect(line?.querySelector(".winer-note--ace")).not.toBeNull();
  });

  it("names only the user's own team, however the view reads", () => {
    const players = markedTeammates(view());
    expect(players.map((player) => player.puuid)).toEqual(["ace", "hidden"]);
    // The other team keeps no note in what the client draws, the marks on or off.
    expect(champSelectShown(view(), SETTINGS).theirTeam.map((one) => one.note)).toEqual([null]);
    // A view naming a player of the other team as an ally still leaves them out.
    const forged = { ...view(), marked: [marked("enemy", "toxic", 1, true)] };
    expect(markedTeammates(forged)).toEqual([]);
    const rows = markedRows(players, "zh-CN");
    expect(rows.textContent).toBe("2楼ace大神ace note3楼Hidden带不动hidden note");
    expect(rows.querySelector(".winer-row--mark-weak")).not.toBeNull();
  });

  it("shows no mark and no note at all with the client's marks switched off", () => {
    const shown = champSelectShown(view(), off);
    expect(shown.marked).toEqual([]);
    expect([...shown.myTeam, ...shown.theirTeam].every((one) => one.note === null)).toBe(true);
    document.body.replaceChildren(partyRows(5));
    decorateRows(document, shown, "zh-CN");
    expect(document.querySelectorAll(`[${MARK_ATTRIBUTE}]`)).toHaveLength(0);
    expect(document.querySelectorAll(".winer-note")).toHaveLength(0);
    expect(panelRows(shown, "zh-CN").querySelector(".winer-note")).toBeNull();
  });
});

describe("the marked teammates' panel", () => {
  it("lists the marked teammates at the top right beside the party rows, folds, and closes for this champ select", () => {
    document.body.append(partyRows(5));
    const controller = new Controller(document);
    controller.state.hello(snapshot({ champSelect: view() }), SETTINGS);
    controller.render();
    const panel = document.querySelector<HTMLElement>("[data-winer-panel='marks']");
    expect(panel?.textContent).toContain("本局有你标记过的队友");
    expect(panel?.querySelectorAll(".winer-row")).toHaveLength(2);
    expect(panel?.textContent, "never an enemy").not.toContain("Enemy");
    expect(panel?.textContent).not.toContain("对面的人");
    expect(document.querySelector("[data-winer-panel='team']")).toBeNull();
    // The runes panel makes room for it.
    expect(document.documentElement.dataset.winerTeamPanel).toBe("true");

    panel?.querySelector<HTMLElement>(".winer-head")?.click();
    expect(panel?.dataset.collapsed).toBe("true");
    panel?.querySelector<HTMLElement>(".winer-head-close")?.click();
    expect(document.querySelector("[data-winer-panel='marks']")).toBeNull();
    controller.render();
    expect(document.querySelector("[data-winer-panel='marks']"), "closed for this one").toBeNull();
    // The next champ select shows it again.
    controller.state.event({
      type: "update",
      data: { rev: 2, patch: { key: "champSelect", value: { ...view(), gameId: 8 } } },
    });
    controller.render();
    expect(document.querySelector("[data-winer-panel='marks']")).not.toBeNull();
  });

  it("keeps the runes panel clear of it render after render", () => {
    document.body.append(partyRows(5));
    const controller = new Controller(document);
    controller.state.hello(snapshot({ champSelect: view() }), SETTINGS);
    const room = () => [
      document.documentElement.dataset.winerTeamPanel,
      document.documentElement.style.getPropertyValue("--winer-team-bottom"),
    ];
    controller.render();
    expect(room()).toEqual(["true", "0px"]);
    controller.render();
    expect(room(), "the panel still shown").toEqual(["true", "0px"]);
    document.querySelector<HTMLElement>("[data-winer-panel='marks'] .winer-head-close")?.click();
    controller.render();
    expect(room(), "closed: the room goes with it").toEqual([undefined, ""]);
  });

  it("takes the marked teammates into the team panel where the party rows are missing", () => {
    const controller = new Controller(document);
    controller.state.hello(snapshot({ champSelect: view() }), SETTINGS);
    controller.render();
    expect(document.querySelector("[data-winer-panel='marks']"), "one panel, not two").toBeNull();
    const team = document.querySelector<HTMLElement>("[data-winer-panel='team']");
    expect(team?.querySelector(".winer-subhead")?.textContent).toBe("本局有你标记过的队友");
    expect(team?.querySelectorAll(".winer-marked .winer-row")).toHaveLength(2);
    expect(team?.querySelector(".winer-row--mark-ace")).not.toBeNull();
    expect(team?.textContent).not.toContain("Enemy");
  });

  it("draws nothing of the marks with the switch off, and nothing of the game's", () => {
    document.body.append(partyRows(5));
    const controller = new Controller(document);
    controller.state.hello(snapshot({ champSelect: view() }), off);
    controller.render();
    expect(document.querySelector("[data-winer-panel='marks']")).toBeNull();
    expect(document.querySelectorAll(`[${MARK_ATTRIBUTE}], .winer-note`)).toHaveLength(0);

    // In the game the client page draws no player at all: the enemies the window names stay there.
    const game: GameView = {
      gameId: 7,
      queueId: 420,
      teams: [[seat("me", "Me", { isSelf: true })], [seat("enemy", "Enemy")]],
      sides: true,
      callout: [],
      allyCallout: [],
      marked: [marked("enemy", "toxic", 1, false)],
    };
    controller.state.hello(snapshot({ phase: "InProgress", game }), SETTINGS);
    controller.render();
    expect(document.body.textContent).not.toContain("enemy");
    expect(document.querySelectorAll(".winer-panel, .winer-note")).toHaveLength(0);
  });
});

describe("the marks in the lobby", () => {
  function member(puuid: string, tag: PlayerNote["tag"] | undefined): LobbyMember {
    return {
      puuid,
      name: { gameName: puuid, tagLine: "7" },
      iconId: 1,
      isSelf: puuid === "me",
      leader: false,
      positions: [],
      stats: { state: "loading" },
      score: null,
      note: tag === undefined ? null : note(tag, "写的字"),
    };
  }
  const lobby: LobbyView = {
    queueId: 420,
    custom: false,
    members: [member("me", undefined), member("ace", "ace"), member("text", null)],
  };

  it("puts the mark before a member's line and in the panel, and none with the switch off", () => {
    document.body.insertAdjacentHTML(
      "beforeend",
      ["me", "ace", "text"]
        .map(
          (name) =>
            `<div class="lobby-party-member"><div class="lobby-banner"></div><div class="player-name">${name}</div></div>`,
        )
        .join(""),
    );
    decorateLobby(document, lobby, "zh-CN", () => undefined);
    const lines = [...document.querySelectorAll<HTMLElement>(".winer-lobby")];
    expect(lines.map((line) => line.querySelector(".winer-note")?.textContent ?? null)).toEqual([
      null,
      "大神",
      null,
    ]);
    expect(lines[1]?.textContent).toBe("大神正在读取战绩");
    const rows = lobbyRows(lobby, "zh-CN", () => undefined);
    expect(rows.querySelector(".winer-row--mark-ace")?.textContent).toContain("大神");

    decorateLobby(document, lobbyShown(lobby, off), "zh-CN", () => undefined);
    expect(document.querySelectorAll(".winer-lobby .winer-note")).toHaveLength(0);
    expect(lobbyRows(lobbyShown(lobby, off), "zh-CN", () => undefined).textContent).not.toContain(
      "大神",
    );
  });
});
