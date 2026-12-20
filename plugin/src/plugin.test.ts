import { readFileSync } from "node:fs";
import { join } from "node:path";

import type {
  Accent,
  ChampSelectView,
  PlayerSummary,
  Seat,
  Settings,
  Snapshot,
  Theme,
} from "@winer/shared";
import { afterEach, describe, expect, it } from "vitest";

import { benchChampion, hijackBenchItems, interceptBenchClicks, liftBenchCooldown } from "./bench";
import { backoff, parseBootstrap } from "./bridge";
import { HoverCard } from "./card";
import { Controller } from "./index";
import { hidePenguToasts, quietPengu } from "./pengu";
import { PluginState } from "./state";
import {
  ROW_SELECTOR,
  clearRows,
  decorateRows,
  lineKey,
  onRowControl,
  panelRows,
  seatCard,
} from "./team";

function summary(wins: number, games: number, streak: number): PlayerSummary {
  return {
    asOf: null,
    puuid: "p",
    name: { gameName: "Ann", tagLine: "1" },
    level: 30,
    iconId: 1,
    private: false,
    ranked: { solo: { tier: "DIAMOND", division: "II", lp: 50, wins: 10, losses: 9 }, flex: null },
    recent: {
      games,
      wins,
      kills: 5,
      deaths: 2,
      assists: 7,
      streak,
      matches: [],
      champions: [],
      score: null,
      source: null,
      family: null,
      away: 0,
    },
  };
}

function seat(stats: Seat["stats"], championId = 103, rating: Seat["rating"] = null): Seat {
  return {
    puuid: "p",
    name: { gameName: "Ann", tagLine: "1" },
    championId,
    intent: false,
    position: "middle",
    spells: [4, 14],
    isSelf: false,
    premade: null,
    premadeInferred: false,
    note: null,
    autofilled: false,
    stats,
    rating,
  };
}

function view(seats: Seat[]): ChampSelectView {
  return {
    gameId: 1,
    queueId: 420,
    timer: { phase: "BAN_PICK", endsAt: 0, totalMs: 0 },
    myTeam: seats,
    theirTeam: [],
    myBans: [],
    theirBans: [],
    benchEnabled: false,
    bench: [],
    rerollsRemaining: 0,
    callout: [],
    side: null,
    recommendations: [],
    marked: [],
  };
}

function partyRows(count: number): HTMLElement {
  const party = document.createElement("div");
  party.className = "party visible";
  for (let index = 0; index < count; index += 1) {
    const row = document.createElement("div");
    row.className = "summoner-wrapper visible left";
    const name = document.createElement("div");
    name.className = "player-name-wrapper";
    row.append(name);
    party.append(row);
  }
  return party;
}

describe("bootstrap", () => {
  it("accepts only a port and a token", () => {
    expect(parseBootstrap({ port: 4242, token: "t" })).toEqual({ port: 4242, token: "t" });
    expect(parseBootstrap({ port: 0, token: "t" })).toBeNull();
    expect(parseBootstrap({ port: 4242, token: "" })).toBeNull();
    expect(parseBootstrap("4242")).toBeNull();
  });

  it("backs off to ten seconds", () => {
    expect([0, 1, 2, 3, 4, 9].map(backoff)).toEqual([1000, 2000, 4000, 8000, 10_000, 10_000]);
  });
});

describe("state", () => {
  const snapshot: Snapshot = {
    rev: 2,
    connection: { status: "searching" },
    me: null,
    phase: "None",
    champSelect: null,
    game: null,
    friends: null,
    lobby: null,
    wegame: null,
  };

  it("keeps the WeGame source's status in the snapshot, though it shows none of it", () => {
    const state = new PluginState();
    state.hello(snapshot, {} as Settings);
    state.event({
      type: "update",
      data: { rev: 3, patch: { key: "wegame", value: { state: "expired" } } },
    });
    expect(state.snapshot?.wegame).toEqual({ state: "expired" });
    expect(state.snapshot?.rev).toBe(3);
  });

  it("applies newer patches only", () => {
    const state = new PluginState();
    state.hello(snapshot, {} as Settings);
    state.event({ type: "update", data: { rev: 2, patch: { key: "phase", value: "Lobby" } } });
    expect(state.snapshot?.phase).toBe("None");
    state.event({
      type: "update",
      data: { rev: 3, patch: { key: "phase", value: "ChampSelect" } },
    });
    expect(state.snapshot).toMatchObject({ rev: 3, phase: "ChampSelect" });
  });

  it("forgets the snapshot when the bridge drops", () => {
    const state = new PluginState();
    state.hello(snapshot, {} as Settings);
    state.connection(false);
    expect(state.snapshot).toBeNull();
  });
});

/** A card's four figures: each tile's label, big figure and line under it. */
/** The lines of the tile `index`'s sub, where it is one of whole parts (`winer-card-sub--wrap`):
 *  each part shows whole, pinned or not. */
function subLines(card: HTMLElement | null, index: number): string[] | null {
  const sub = card?.querySelectorAll(".winer-card-tile")[index]?.querySelector(".winer-card-sub");
  if (!sub?.classList.contains("winer-card-sub--wrap")) return null;
  return [...sub.querySelectorAll(":scope > span")].map((part) => part.textContent ?? "");
}

/** The stylesheet the client gets (index.ts inlines it), read as rules: selector → declarations
 *  (vitest hands CSS imports over empty, so the file itself is read). `declared` gives what each
 *  rule naming `selector` on its own sets `property` to. */
function stylesheet() {
  const css = readFileSync(join(import.meta.dirname, "style.css"), "utf8").replace(
    /\/\*[\s\S]*?\*\//g,
    "",
  );
  const rules = [...css.matchAll(/([^{}]+)\{([^}]*)\}/g)].map(([, selector, body]) => ({
    selector: (selector ?? "").replace(/\s+/g, " ").trim(),
    body: body ?? "",
  }));
  const declared = (selector: string, property: string) =>
    rules
      .filter((rule) => rule.selector.split(",").some((one) => one.trim() === selector))
      .map((rule) => new RegExp(`(?:^|;)\\s*${property}:\\s*([^;]+)`).exec(rule.body)?.[1]?.trim())
      .filter(Boolean);
  return { rules, declared };
}

function tiles(card: HTMLElement | null): string[][] {
  return [...(card?.querySelectorAll(".winer-card-tile") ?? [])].map((tile) =>
    [...tile.children].map((part) => part.textContent ?? ""),
  );
}

describe("team", () => {
  it("writes one line under each party row and leaves an unchanged one alone", () => {
    document.body.replaceChildren(partyRows(2));
    const team = view([
      seat({ state: "ready", ...summary(12, 20, 3) }),
      seat({ state: "loading" }),
    ]);
    expect(decorateRows(document, team, "zh-CN")).toBe(2);
    const lines = [...document.querySelectorAll<HTMLElement>(".winer-inline")];
    expect(lines.map((line) => line.textContent)).toEqual(["近20场 60%KDA 6.0", "正在读取战绩"]);
    expect(lines[0]?.querySelectorAll(".winer-pill"), "each figure a pill of its own").toHaveLength(
      2,
    );

    const first = lines[0]?.firstChild;
    decorateRows(document, team, "zh-CN");
    expect(document.querySelector(".winer-inline")?.firstChild).toBe(first);

    clearRows(document);
    expect(document.querySelectorAll(".winer-inline")).toHaveLength(0);
  });

  it("gives each teammate's whole row their card and click, and takes them away with the line", () => {
    document.body.replaceChildren(partyRows(3));
    const ready = seat({ state: "ready", ...summary(12, 20, 3) });
    const hidden: Seat = { ...ready, puuid: null, cellId: 4 };
    decorateRows(document, view([{ ...ready, cellId: 3 }, hidden]), "zh-CN");
    const rows = () => [...document.querySelectorAll<HTMLElement>(".summoner-wrapper")];
    const marks = () =>
      rows().map((row) => [
        row.hasAttribute("data-winer-card"),
        row.getAttribute("data-winer-history"),
      ]);
    expect(
      marks(),
      "a hidden player's row has the card, not the click; a row with no seat, neither",
    ).toEqual([
      [true, "p"],
      [true, null],
      [false, null],
    ]);
    const card = new HoverCard(document, () => true, { onControl: onRowControl });
    const shown = () =>
      [...document.querySelectorAll<HTMLElement>(".winer-card")].filter((one) => !one.hidden)
        .length;
    card.check(rows()[0]?.querySelector(".player-name-wrapper") ?? null, 10, 10);
    expect(shown()).toBe(1);

    // The client draws the first row again: the card goes with the old one, the new one has it.
    const old = rows()[0];
    const again = document.createElement("div");
    again.className = "summoner-wrapper visible left";
    again.innerHTML = '<div class="player-name-wrapper"></div>';
    old?.replaceWith(again);
    decorateRows(document, view([{ ...ready, cellId: 3 }, hidden]), "zh-CN");
    card.sync();
    expect(shown(), "the row it was beside is gone").toBe(0);
    expect(marks()[0]).toEqual([true, "p"]);
    card.check(again, 10, 10);
    expect(shown()).toBe(1);

    // A seat that leaves the view takes its row's line, card and click with it.
    decorateRows(document, view([{ ...ready, cellId: 3 }]), "zh-CN");
    expect(marks()[1]).toEqual([false, null]);
    expect(rows()[1]?.querySelector(".winer-inline"), "no line of a player who left").toBeNull();

    clearRows(document);
    card.sync();
    expect(document.querySelectorAll("[data-winer-card], [data-winer-history]")).toHaveLength(0);
    expect(shown(), "cleared with the lines").toBe(0);
    card.check(again, 10, 10);
    expect(shown()).toBe(0);
  });

  it("shows a pointer over a row only where a click on it opens the history", () => {
    const { rules, declared } = stylesheet();
    expect(declared(".summoner-wrapper[data-winer-history]", "cursor")).toEqual(["pointer"]);
    const elsewhere = rules.filter(
      (rule) =>
        /\.summoner-wrapper(?!\[data-winer-history\])/.test(rule.selector) &&
        /(?:^|;)\s*cursor:/.test(rule.body),
    );
    expect(elsewhere, "nor on a row a hidden player's card is on").toEqual([]);
    // The line keeps the pointer over its text in a row with a card, a hidden player's too, whose
    // line names nobody.
    expect(
      declared(":where(.summoner-wrapper[data-winer-card]) .winer-inline", "pointer-events"),
    ).toEqual(["auto"]);
  });

  it("leads a rated line with the tier's own name", () => {
    document.body.replaceChildren(partyRows(1));
    const rated = seat({ state: "ready", ...summary(12, 20, 0) }, 103, {
      score: 7.4,
      tier: 0,
      tiers: 5,
      label: "上等马",
      grade: null,
      title: null,
      quip: null,
    });
    decorateRows(document, view([rated]), "zh-CN");
    const chip = document.querySelector(".winer-pill--tier.winer-pill--best");
    expect(chip?.textContent).toBe("上等马");
    expect(
      chip?.getAttribute("title"),
      "the score is in the card, not a system tooltip",
    ).toBeNull();
    expect(seatCard(rated, "zh-CN")?.querySelector(".winer-card-meta")?.textContent).toBe(
      "段位 钻石 II · 战力 7.4",
    );
    expect(document.querySelector(".winer-title")).toBeNull();
    expect(lineKey(rated, "zh-CN")).not.toBe(lineKey({ ...rated, rating: null }, "zh-CN"));
  });

  it("puts a grade's letter before its name, and the roast title and quip in the card", () => {
    document.body.replaceChildren(partyRows(1));
    const rating = {
      score: 7.8,
      tier: 0,
      tiers: 8,
      label: "峡谷通天代",
      grade: 0,
      title: "版本答案",
      quip: "对面五个人举报代练的水平",
    };
    const graded = seat({ state: "ready", ...summary(12, 20, 0) }, 103, rating);
    decorateRows(document, view([graded]), "zh-CN");
    const chip = document.querySelector(".winer-pill--tier.winer-pill--best");
    expect(chip?.textContent).toBe("S+ 峡谷通天代");
    expect(document.querySelector(".winer-inline .winer-title"), "the line has no room").toBeNull();
    const card = seatCard(graded, "zh-CN");
    expect(card?.querySelector(".winer-card-chips")?.textContent).toBe("S+ 峡谷通天代版本答案");
    expect(card?.querySelector(".winer-card-quip")?.textContent).toBe("对面五个人举报代练的水平");
    expect(card?.querySelector(".winer-card-meta")?.textContent).toBe("段位 钻石 II · 战力 7.8");
    expect(lineKey(graded, "zh-CN"), "a new title rewrites the line").not.toBe(
      lineKey({ ...graded, rating: { ...rating, title: null } }, "zh-CN"),
    );
  });

  it("draws every chip of the line alike: a 14px pill, a tint and its colour on the text, 4px apart", () => {
    const { rules, declared } = stylesheet();
    const tint = /^rgba\(\d+, \d+, \d+, 0?\.\d+\)$/;
    // The tier in each tone: a tint like the figures', the tone in its text, never a solid fill.
    for (const tone of [
      "",
      ".winer-pill--best",
      ".winer-pill--good",
      ".winer-pill--weak",
      ".winer-pill--worst",
    ]) {
      const selector = `.winer-pill--tier${tone}`;
      const [background] = declared(selector, "background");
      expect(background, selector).toMatch(tint);
      expect(declared(selector, "color"), selector).toHaveLength(1);
    }
    // The side and the party in the same shape as the figures, the side in the map's colours.
    for (const chip of [".winer-side", ".winer-group"]) {
      expect(declared(chip, "height"), chip).toEqual(["14px"]);
      expect(declared(chip, "border-radius"), chip).toEqual(["7px"]);
      expect(declared(chip, "font-size"), chip).toEqual(["10.5px"]);
    }
    expect(declared(".winer-side--blue", "background")[0]).toMatch(tint);
    expect(declared(".winer-side--red", "background")[0]).toMatch(tint);
    expect(declared(".winer-group", "background")[0]).toMatch(tint);
    // One rhythm between every chip of the champ-select line.
    const gap = rules.find((rule) =>
      rule.selector.includes(".player-details > .winer-inline > .winer-line > :is("),
    );
    expect(gap?.body).toMatch(/margin-left:\s*4px/);
  });

  it("names the side on the local player's line only, loading or not", () => {
    document.body.replaceChildren(partyRows(2));
    const me = { ...seat({ state: "loading" }), isSelf: true };
    const mate = seat({ state: "ready", ...summary(12, 20, 0) });
    decorateRows(document, { ...view([me, mate]), side: "red" }, "zh-CN");
    const lines = [...document.querySelectorAll<HTMLElement>(".winer-inline")];
    expect(lines[0]?.querySelector(".winer-side--red")?.textContent).toBe("红色方");
    expect(lines[1]?.querySelector(".winer-side")).toBeNull();

    decorateRows(document, { ...view([me, mate]), side: "blue" }, "en");
    expect(document.querySelector(".winer-side--blue")?.textContent).toBe("Blue side");
    decorateRows(document, view([me, mate]), "en");
    expect(document.querySelector(".winer-side"), "a mode without sides shows none").toBeNull();
  });

  it("leads with the mark, keeps the tier and the first figure ahead of the side and party, all in the card", () => {
    document.body.replaceChildren(partyRows(2));
    const rating = {
      score: 6.8,
      tier: 1,
      tiers: 5,
      label: "人形防御塔",
      grade: null,
      title: null,
      quip: null,
    };
    const me: Seat = {
      ...seat({ state: "ready", ...summary(12, 20, 0) }, 103, rating),
      isSelf: true,
      premade: 1,
      pick: {
        championId: 103,
        games: 21,
        wins: 15,
        window: 40,
        mastery: { level: 47, points: 689_000, lastPlayed: 0 },
      },
    };
    const mate: Seat = {
      ...seat({ state: "ready", ...summary(12, 20, 0) }, 64, rating),
      premade: 1,
      note: { tag: "reliable", text: "", name: null, updatedAt: 1 },
    };
    decorateRows(document, { ...view([me, mate]), side: "blue" }, "zh-CN");
    const parts = [...document.querySelectorAll<HTMLElement>(".winer-inline")].map((line) =>
      [...line.querySelectorAll(":scope > .winer-line > *")].map((part) => part.textContent),
    );
    // 玩家标记: the mark first; what the 220px cut first still goes last.
    expect(parts, "what the 220px cut first goes last").toEqual([
      ["人形防御塔", "本英雄 21场 71%", "蓝色方", "开黑 1", "熟练 47级"],
      ["靠谱", "人形防御塔", "近20场 60%", "开黑 1", "KDA 6.0"],
    ]);
    const chips = (card: HTMLElement | null) =>
      [...(card?.querySelector(".winer-card-chips")?.children ?? [])].map(
        (chip) => chip.textContent,
      );
    expect(chips(seatCard(me, "zh-CN", "blue"))).toEqual(["人形防御塔", "蓝色方", "开黑 1"]);
    expect(chips(seatCard(mate, "zh-CN", "blue"))).toEqual(["靠谱", "人形防御塔", "开黑 1"]);
  });

  it("keys a line by what it shows", () => {
    const ready = seat({ state: "ready", ...summary(1, 2, 0) });
    expect(lineKey(ready, "zh-CN")).toBe(
      lineKey(seat({ state: "ready", ...summary(1, 2, 0) }), "zh-CN"),
    );
    expect(lineKey(ready, "zh-CN")).not.toBe(lineKey(ready, "en"));
    expect(lineKey(ready, "zh-CN")).not.toBe(lineKey(seat({ state: "loading" }), "zh-CN"));
  });

  it("gives the line to the champion once a seat has one, as pills, and the rest to its card", () => {
    document.body.replaceChildren(partyRows(2));
    const now = Date.now();
    const rated = seat({ state: "ready", ...summary(12, 20, 3) }, 103, {
      score: 6.8,
      tier: 1,
      tiers: 5,
      label: "人形防御塔",
      grade: null,
      title: "版本答案",
      quip: null,
    });
    const picked: Seat = {
      ...rated,
      pick: {
        championId: 103,
        games: 8,
        wins: 5,
        window: 20,
        mastery: { level: 24, points: 412_345, lastPlayed: now - 3 * 86_400_000 },
      },
      rankedRecord: {
        queue: "solo",
        rank: { tier: "DIAMOND", division: "II", lp: 50, wins: 10, losses: 9 },
      },
    };
    const unplayed: Seat = {
      ...seat({ state: "ready", ...summary(12, 20, 0) }),
      pick: {
        championId: 64,
        games: 0,
        wins: 0,
        window: 20,
        mastery: { level: 0, points: 0, lastPlayed: 0 },
      },
    };
    decorateRows(document, view([picked, unplayed]), "zh-CN");
    const lines = [...document.querySelectorAll<HTMLElement>(".winer-inline")];
    expect(lines.map((line) => line.textContent)).toEqual([
      "人形防御塔本英雄 8场 63%熟练 24级",
      "本英雄 近20场未用熟练 0",
    ]);
    for (const line of lines) {
      expect(line.getAttribute("title"), "no system tooltip: the card shows at once").toBeNull();
      expect(
        line.closest(".summoner-wrapper")?.hasAttribute("data-winer-card"),
        "the card is the whole row's",
      ).toBe(true);
    }
    const card = seatCard(picked, "zh-CN", null, now);
    expect(card?.querySelector(".winer-card-name")?.textContent).toBe("Ann#1");
    expect(card?.querySelector(".winer-card-chips")?.textContent).toBe("人形防御塔版本答案");
    expect(card?.querySelector(".winer-card-meta")?.textContent).toBe(
      "单双排 钻石 II · 19 场，胜率 53% · 战力 6.8",
    );
    // A form over every kind of game says so where a mode would go.
    expect(tiles(card)).toEqual([
      ["近20场胜率", "60%", "所有模式 · 3 连胜"],
      ["KDA", "6.0", "近 20 场平均"],
      ["本英雄", "63%", "近20场里 8 场 · 5胜3负"],
      ["熟练度", "24级", "41.2万 · 3 天前"],
    ]);
    expect(card?.querySelector(".winer-card-foot")?.textContent).toBe("点击查看完整战绩");
    expect(tiles(seatCard(unplayed, "zh-CN", null, now)).slice(2)).toEqual([
      ["本英雄", "—", "近20场里没玩过"],
      ["熟练度", "0", "这个号还没用这个英雄得过熟练度"],
    ]);
    expect(
      seatCard(unplayed, "zh-CN", null, now)?.querySelector(".winer-card-meta")?.textContent,
    ).toBe("段位 钻石 II");
    const aram = picked.stats.state === "ready" ? picked.stats : null;
    const inAram: Seat = {
      ...picked,
      stats: aram ? { ...aram, recent: { ...aram.recent, family: "aram" } } : picked.stats,
    };
    expect(tiles(seatCard(inAram, "zh-CN", null, now))[0]?.[2]).toBe("大乱斗 · 3 连胜");
    expect(tiles(seatCard(inAram, "en", null, now))[0]).toEqual([
      "Last 20 win rate",
      "60%",
      "ARAM · 3W streak",
    ]);
    expect(lines[0]?.querySelector(".winer-pill--win")?.textContent, "eight games: coloured").toBe(
      "本英雄 8场 63%",
    );
    expect(lines[0]?.querySelector(".winer-pill--gold")?.textContent).toBe("熟练 24级");
    const once: Seat = { ...picked, pick: { ...picked.pick!, games: 1, wins: 1 } };
    decorateRows(document, view([once]), "zh-CN");
    const pill = [...document.querySelectorAll(".winer-inline .winer-pill")].find((span) =>
      span.textContent?.startsWith("本英雄"),
    );
    expect(pill?.textContent, "one game won: its count, not 100%").toBe("本英雄 1场");
    expect(pill?.classList.contains("winer-pill--neutral")).toBe(true);
    expect(tiles(seatCard(once, "zh-CN", null, now))[2]).toEqual([
      "本英雄",
      "1场",
      "近20场里只玩了1场 · 1胜0负",
    ]);
    expect(
      seatCard(once, "zh-CN", null, now)
        ?.querySelectorAll(".winer-card-tile")[2]
        ?.querySelector(".winer-win"),
      "nor a rate in the card",
    ).toBeNull();
    // A Flex game shows the Flex rank, unranked included, with a champion or without one: in the
    // card, the line has no room for it.
    const flex: Seat = { ...picked, rankedRecord: { queue: "flex", rank: null } };
    const waiting: Seat = { ...flex, pick: undefined };
    document.body.replaceChildren(partyRows(2));
    decorateRows(document, view([flex, waiting]), "zh-CN");
    const flexLines = [...document.querySelectorAll<HTMLElement>(".winer-inline")];
    expect(flexLines.map((line) => line.textContent)).toEqual([
      "人形防御塔本英雄 8场 63%熟练 24级",
      "人形防御塔近20场 60%KDA 6.0",
    ]);
    expect(seatCard(flex, "zh-CN", null, now)?.querySelector(".winer-card-meta")?.textContent).toBe(
      "灵活组排 未定级 · 战力 6.8",
    );
    expect(
      tiles(seatCard(waiting, "zh-CN", null, now)),
      "no champion yet: the form alone",
    ).toHaveLength(2);
    const panel = panelRows(view([picked]), "en", () => {});
    expect(panel.textContent).toContain("This champ 8 63%Mastery 24");
    const button = panel.querySelector("button");
    expect(button?.getAttribute("title"), "the panel's rows show the card too").toBeNull();
    expect(button?.hasAttribute("data-winer-card")).toBe(true);
    expect(lineKey(picked, "zh-CN"), "another champion rewrites the line").not.toBe(
      lineKey({ ...picked, championId: 64, pick: { ...picked.pick!, championId: 64 } }, "zh-CN"),
    );
    expect(lineKey(picked, "zh-CN"), "mastery read later rewrites it").not.toBe(
      lineKey({ ...picked, pick: { ...picked.pick!, mastery: null } }, "zh-CN"),
    );
  });

  it("gives the line's champion figure to WeGame's record where there is one", () => {
    document.body.replaceChildren(partyRows(4));
    const now = Date.now();
    const picked: Seat = {
      ...seat({ state: "ready", ...summary(12, 20, 3) }, 103, {
        score: 6.8,
        tier: 1,
        tiers: 5,
        label: "人形防御塔",
        grade: null,
        title: null,
        quip: null,
      }),
      pick: {
        championId: 103,
        games: 8,
        wins: 5,
        window: 20,
        mastery: { level: 24, points: 412_345, lastPlayed: now - 3 * 86_400_000 },
      },
    };
    const found: Seat = {
      ...picked,
      career: { state: "found", total: 3000, wins: 1350, seasonTotal: null, seasonWins: null },
    };
    const few: Seat = {
      ...picked,
      career: { state: "found", total: 3, wins: 3, seasonTotal: null, seasonWins: null },
    };
    const hidden: Seat = { ...picked, career: { state: "hidden" } };
    const expired: Seat = { ...picked, career: { state: "expired" } };
    decorateRows(document, view([found, few, hidden, expired]), "zh-CN");
    const lines = [...document.querySelectorAll<HTMLElement>(".winer-inline")];
    expect(lines.map((line) => line.textContent)).toEqual([
      "人形防御塔WeGame生涯 3000场 45%熟练 24级",
      "人形防御塔WeGame生涯 3场熟练 24级",
      "人形防御塔本英雄 8场 63%熟练 24级",
      "人形防御塔本英雄 8场 63%熟练 24级",
    ]);
    // The recent games with the champion go to the card, after which WeGame's record.
    expect(tiles(seatCard(found, "zh-CN", null, now)).slice(2)).toEqual([
      ["本英雄", "63%", "近20场里 8 场 · 5胜3负"],
      ["WeGame生涯", "45%", "不含大乱斗 3000场1350胜1650负"],
      ["熟练度", "24级", "41.2万 · 3 天前"],
    ]);
    expect(tiles(seatCard(few, "en", null, now))[3]).toEqual([
      "WeGame career",
      "3 games",
      "No ARAM: 33W 0L",
    ]);
    // Two whole lines, the same pinned or not: never cut with an ellipsis.
    expect(subLines(seatCard(found, "zh-CN", null, now), 3)).toEqual([
      "不含大乱斗 3000场",
      "1350胜1650负",
    ]);
    expect(subLines(seatCard(few, "en", null, now), 3)).toEqual(["No ARAM: 3", "3W 0L"]);
    // No figures: the card says why, a login to make again first of all.
    expect(tiles(seatCard(hidden, "zh-CN", null, now))[3]).toEqual([
      "WeGame生涯",
      "—",
      "对方隐藏了战绩",
    ]);
    expect(subLines(seatCard(hidden, "zh-CN", null, now), 3)).toEqual(["对方隐藏了战绩"]);
    expect(subLines(seatCard(expired, "zh-CN", null, now), 3)).toEqual([
      "登录已失效",
      "去 winer 的对局页重新登录",
    ]);
    expect(subLines(seatCard(expired, "en", null, now), 3)).toEqual([
      "Login expired",
      "see winer's Live page",
    ]);
    expect(
      tiles(seatCard(picked, "zh-CN", null, now)).map((tile) => tile[0]),
      "the source off",
    ).not.toContain("WeGame生涯");
    expect(lineKey(found, "zh-CN"), "WeGame's answer rewrites the line").not.toBe(
      lineKey(picked, "zh-CN"),
    );
    expect(lineKey(found, "zh-CN")).not.toBe(lineKey(few, "zh-CN"));
    expect(lineKey(hidden, "zh-CN")).not.toBe(lineKey(picked, "zh-CN"));
  });

  it("says what the champion's games were counted within, and counts them under five", () => {
    // The owner's card in an ARAM champ select (2026-12-05): one Ezreal game among the 44 counted,
    // lost, read 本英雄 0%, while their Ezreal record over every game is 16 wins and 12 losses.
    document.body.replaceChildren(partyRows(1));
    const now = Date.now();
    const form = summary(23, 44, 2);
    const me: Seat = {
      ...seat({ state: "ready", ...form, recent: { ...form.recent, family: "aram" } }, 81),
      isSelf: true,
      pick: {
        championId: 81,
        games: 1,
        wins: 0,
        window: 44,
        mastery: { level: 9, points: 61_300, lastPlayed: 0 },
      },
    };
    decorateRows(document, view([me]), "zh-CN");
    const pills = [...document.querySelectorAll(".winer-inline .winer-pill")];
    expect(pills.map((pill) => pill.textContent)).toEqual(["本英雄 1场", "熟练 9级"]);
    expect(pills[0]?.classList.contains("winer-pill--neutral"), "a count has no tone").toBe(true);
    const card = seatCard(me, "zh-CN", null, now);
    expect(tiles(card)).toEqual([
      ["近44场胜率", "52%", "大乱斗 · 2 连胜"],
      ["KDA", "6.0", "近 44 场平均"],
      ["本英雄", "1场", "近44场大乱斗里只玩了1场 · 0胜1负"],
      ["熟练度", "9级", "6.1万"],
    ]);
    const pickTile = card?.querySelectorAll(".winer-card-tile")[2];
    expect(
      card?.querySelector(".winer-card-meter"),
      "one game never draws a win-rate bar",
    ).toBeNull();
    expect(pickTile?.querySelector(".winer-card-figure")?.className, "a count: no tone").toBe(
      "winer-card-figure",
    );
    // Longer than a tile: the scope keeps the first line, and the games go whole onto the next.
    const sub = pickTile?.querySelector(".winer-card-sub");
    expect(sub?.classList.contains("winer-card-sub--wrap")).toBe(true);
    expect(sub?.querySelector("wbr")).not.toBeNull();
    expect(sub?.querySelector("span")?.textContent).toBe("只玩了1场 · 0胜1负");
    expect(tiles(seatCard(me, "en", null, now))).toEqual([
      ["Last 44 win rate", "52%", "ARAM · 2W streak"],
      ["KDA", "6.0", "Over the last 44"],
      ["This champion", "1 game", "Last 44 ARAM: only 1 · 0W 1L"],
      ["Mastery", "Level 9", "61.3k"],
    ]);

    // From five games on, the rate, coloured as before; with none, the same scope.
    const often: Seat = { ...me, pick: { ...me.pick!, games: 8, wins: 5 } };
    expect(
      seatCard(often, "zh-CN", null, now)
        ?.querySelector<HTMLElement>(".winer-card-meter")
        ?.style.getPropertyValue("--winer-rate"),
    ).toBe("63%");
    expect(tiles(seatCard(often, "zh-CN", null, now))[2]).toEqual([
      "本英雄",
      "63%",
      "近44场大乱斗里 8 场 · 5胜3负",
    ]);
    expect(
      seatCard(often, "zh-CN", null, now)
        ?.querySelectorAll(".winer-card-tile")[2]
        ?.querySelector(".winer-card-figure.winer-win"),
    ).not.toBeNull();
    expect(tiles(seatCard(often, "en", null, now))[2]).toEqual([
      "This champion",
      "63%",
      "Last 44 ARAM: 8 games · 5W 3L",
    ]);
    const twice: Seat = { ...me, pick: { ...me.pick!, games: 2, wins: 1 } };
    expect(tiles(seatCard(twice, "en", null, now))[2]?.[1]).toBe("2 games");
    const never: Seat = { ...me, pick: { ...me.pick!, games: 0, wins: 0 } };
    expect(tiles(seatCard(never, "zh-CN", null, now))[2]).toEqual([
      "本英雄",
      "—",
      "近44场大乱斗里没玩过",
    ]);
    expect(tiles(seatCard(never, "en", null, now))[2]?.[2]).toBe("Last 44 ARAM: none");

    // A rotating mode, which the plugin cannot name.
    const urf: Seat = {
      ...me,
      stats: { state: "ready", ...form, recent: { ...form.recent, family: "other" } },
    };
    expect(tiles(seatCard(urf, "zh-CN", null, now)).map((tile) => tile[2])).toEqual([
      "本模式 · 2 连胜",
      "近 44 场平均",
      "近44场里只玩了1场 · 0胜1负",
      "6.1万",
    ]);
    expect(tiles(seatCard(urf, "en", null, now))[0]?.[2]).toBe("This mode · 2W streak");

    // No games of the kind: no figures of them, and the card says so, as before.
    const none = summary(0, 0, 0);
    const fresh: Seat = {
      ...me,
      stats: { state: "ready", ...none, recent: { ...none.recent, family: "aram" } },
      pick: { ...me.pick!, games: 0, wins: 0, window: 0 },
    };
    const freshCard = seatCard(fresh, "zh-CN", null, now);
    expect(tiles(freshCard)).toEqual([["熟练度", "9级", "6.1万"]]);
    expect(freshCard?.querySelector(".winer-card-line")?.textContent).toBe("近期没有对局");
  });

  it("names hidden players in the panel", () => {
    const rows = panelRows(view([{ ...seat({ state: "hidden" }), name: null, puuid: null }]), "en");
    expect(rows.textContent).toContain("Hidden player");
  });

  it("finds the party rows by the client's own classes", () => {
    expect(ROW_SELECTOR).toBe(".party.visible .summoner-wrapper.visible.left");
  });

  it("puts the line in the row's details column, outside the name's one-line box", () => {
    // The row as the 16.19 client draws it: the details column holds three clipped lines, the
    // name's box only one, 16px high.
    document.body.innerHTML = `
      <div class="party visible"><div class="summoner-wrapper visible left">
        <div class="summoner-object left is-self"><div class="summoner-container-wrapper">
          <div class="summoner-container expanded"><div class="player-details">
            <div class="summoner-secondary-text"><div class="summoner-secondary-text-inner">正在选用……</div></div>
            <div class="summoner-primary-text"><div class="summoner-primary-text-glow">上路</div></div>
            <div class="summoner-name"><span class="name-text"><div class="player-name-wrapper">P0</div></span></div>
          </div></div>
        </div></div>
      </div></div>`;
    const team = view([seat({ state: "ready", ...summary(12, 20, 3) })]);
    expect(decorateRows(document, team, "zh-CN")).toBe(1);
    const details = document.querySelector(".player-details");
    const line = document.querySelector(".winer-inline");
    expect(line?.parentElement).toBe(details);
    expect(document.querySelector(".summoner-name .winer-inline")).toBeNull();

    decorateRows(document, team, "zh-CN");
    expect(document.querySelectorAll(".winer-inline")).toHaveLength(1);
    expect(document.querySelector(".winer-inline")).toBe(line);

    // The client redrew the column without it: it is put back.
    line?.remove();
    decorateRows(document, team, "zh-CN");
    expect(document.querySelector(".winer-inline")?.parentElement).toBe(details);
  });
});

describe("bench", () => {
  it("takes the cooldown classes off bench champions and nothing else", () => {
    document.body.innerHTML = `
      <div class="bench-container">
        <div class="champion-bench-item on-cooldown"><div class="cooldown-mask"></div></div>
        <div class="champion-bench-item bench-item-on-cooldown-state"></div>
        <div class="champion-bench-item"></div>
      </div>
      <div class="elsewhere on-cooldown"></div>`;
    expect(liftBenchCooldown(document)).toBe(2);
    expect(document.querySelectorAll('.bench-container [class*="on-cooldown"]')).toHaveLength(0);
    expect(document.querySelector(".elsewhere")?.classList.contains("on-cooldown")).toBe(true);
    expect(document.querySelectorAll(".champion-bench-item")).toHaveLength(3);
    expect(liftBenchCooldown(document)).toBe(0);
  });

  it("reads the champion from the bench item's icon, image or background", () => {
    document.body.innerHTML = `
      <div class="bench-container">
        <div class="champion-bench-item" id="a"><img src="/lol-game-data/assets/v1/champion-icons/22.png"></div>
        <div class="champion-bench-item" id="b"><div style="background-image: url(/lol-game-data/assets/v1/champion-icons/157.png)"></div></div>
        <div class="champion-bench-item" id="c"></div>
      </div>`;
    const id = (name: string) => benchChampion(document.getElementById(name) as Element);
    expect([id("a"), id("b"), id("c")]).toEqual([22, 157, null]);
  });

  it("hijacks each new usable bench item and leaves locked items to the client", () => {
    document.body.innerHTML = `<div class="bench-container">
      <div class="champion-bench-item" id="usable"><img src="/x/champion-icons/22.png"></div>
      <div class="champion-bench-item locked-out" id="locked"><img src="/x/champion-icons/33.png"></div>
    </div>`;
    const swapped: number[] = [];
    let client = 0;
    document.getElementById("usable")?.addEventListener("click", () => (client += 1));
    document.getElementById("locked")?.addEventListener("click", () => (client += 1));

    expect(hijackBenchItems(document, (champion) => swapped.push(champion) > 0)).toBe(1);
    (document.querySelector("#usable img") as HTMLElement).click();
    (document.querySelector("#locked img") as HTMLElement).click();
    expect([swapped, client]).toEqual([[22], 1]);
    expect(hijackBenchItems(document, () => true)).toBe(0);

    document
      .querySelector(".bench-container")
      ?.insertAdjacentHTML(
        "beforeend",
        `<div class="champion-bench-item" id="new"><img src="/x/champion-icons/44.png"></div>`,
      );
    expect(hijackBenchItems(document, (champion) => swapped.push(champion) > 0)).toBe(1);
    (document.querySelector("#new img") as HTMLElement).click();
    expect(swapped).toEqual([22, 44]);
  });

  it("takes a bench click away from the client only when winer carries it out", () => {
    document.body.innerHTML = `<div class="bench-container"><div class="champion-bench-item"><img src="/x/champion-icons/22.png"></div></div>`;
    const icon = document.querySelector("img") as HTMLElement;
    let client = 0;
    icon.addEventListener("click", () => (client += 1));
    let accept = true;
    const swapped: number[] = [];
    const stop = interceptBenchClicks(document, (champion) => {
      swapped.push(champion);
      return accept;
    });
    icon.click();
    expect([swapped, client]).toEqual([[22], 0]);
    accept = false;
    icon.click();
    expect([swapped, client]).toEqual([[22, 22], 1]);
    stop();
    icon.click();
    expect([swapped.length, client]).toEqual([2, 2]);
  });

  it("finds the bench champion under an overlay that took the click", () => {
    document.body.innerHTML = `<div class="bench-container"><div class="champion-bench-item"><img src="/x/champion-icons/36.png"></div></div><div id="pengu-root"></div>`;
    const overlay = document.getElementById("pengu-root") as HTMLElement;
    const item = document.querySelector(".champion-bench-item") as Element;
    // jsdom has no layout: say what a hit test at the click's point would find.
    Object.defineProperty(document, "elementsFromPoint", {
      configurable: true,
      value: () => [overlay, item, document.body],
    });
    const swapped: number[] = [];
    const stop = interceptBenchClicks(document, (champion) => swapped.push(champion) > 0);
    overlay.dispatchEvent(new MouseEvent("click", { bubbles: true, clientX: 10, clientY: 10 }));
    stop();
    Reflect.deleteProperty(document, "elementsFromPoint");
    expect(swapped).toEqual([36]);
  });

  it("is a no-op without a bench", () => {
    document.body.innerHTML = "<main></main>";
    expect(liftBenchCooldown(document)).toBe(0);
  });
});

describe("client appearance", () => {
  const root = document.documentElement;
  const settings = (theme: Theme, clientTheme: Theme | null = null, accent: Accent = "default") =>
    ({
      appearance: { theme, clientTheme, accent },
      plugin: { teamPanel: true, historyInClient: true },
      general: { language: "zh-CN" },
    }) as Settings;

  function controller(options: Settings): Controller {
    const player = seat({ state: "ready", ...summary(12, 20, 3) });
    const ctrl = new Controller(document);
    ctrl.state.connection(true);
    ctrl.state.hello(
      {
        rev: 1,
        phase: "ChampSelect",
        connection: { status: "searching" },
        me: null,
        game: null,
        champSelect: view([player]),
        friends: null,
        lobby: null,
        wegame: null,
      },
      options,
    );
    ctrl.render();
    return ctrl;
  }

  afterEach(() => {
    document.body.replaceChildren();
    for (const key of [
      "winerOwner",
      "winerBeat",
      "winerConnected",
      "winerTheme",
      "winerAccent",
      "winerTeamPanel",
      "theme",
    ])
      delete root.dataset[key];
    root.style.removeProperty("--winer-team-bottom");
  });

  it("follows desktop changes in place, with a separate client choice and a return to Hextech", () => {
    root.dataset.theme = "host";
    document.body.replaceChildren(partyRows(1));
    const ctrl = controller(settings("moon"));
    expect(root.dataset.winerTheme).toBe("moon");
    expect(root.dataset.winerAccent).toBe("default");
    const line = document.querySelector(".winer-inline");
    ctrl.card.check(line, 0, 0);
    const card = document.querySelector(".winer-card-body");
    expect(card).not.toBeNull();
    const apply = (data: Settings) => {
      ctrl.state.event({ type: "settings", data });
      ctrl.render();
    };
    apply(settings("sakura", null, "pink"));
    expect(root.dataset.winerTheme).toBe("sakura");
    expect(root.dataset.winerAccent).toBe("pink");
    apply(settings("moon", "aurora", "green"));
    expect(root.dataset.winerTheme).toBe("aurora");
    apply(settings("light", "aurora", "blue"));
    expect(root.dataset.winerTheme).toBe("aurora");
    expect(root.dataset.winerAccent).toBe("blue");
    expect(document.querySelector(".winer-inline")).toBe(line);
    expect(document.querySelector(".winer-card-body")).toBe(card);
    apply(settings("neon", "hextech", "pink"));
    expect(root.dataset.winerTheme).toBeUndefined();
    expect(root.dataset.winerAccent).toBeUndefined();
    expect(root.dataset.theme).toBe("host");
    expect(line?.textContent).toBe("近20场 60%KDA 6.0");
  });

  it("only lets the drawing context change the theme and clears it on disconnection", () => {
    const live = controller(settings("mist"));
    const other = controller(settings("arcade"));
    expect(root.dataset.winerTheme).toBe("mist");
    live.state.connection(false);
    live.render();
    expect(root.dataset.winerTheme).toBeUndefined();
    expect(root.dataset.winerAccent).toBeUndefined();
    other.render();
    live.render();
    expect(root.dataset.winerTheme).toBe("arcade");
    expect(document.querySelector('[data-winer-panel="team"]')).not.toBeNull();
  });

  it("repositions a card after its theme changes its height without closing or replacing it", () => {
    document.body.replaceChildren(partyRows(1));
    const ctrl = controller(settings("hextech"));
    const line = document.querySelector(".winer-inline");
    const row = document.querySelector(".summoner-wrapper")!;
    row.getBoundingClientRect = () => new DOMRect(0, window.innerHeight - 300, 300, 78);
    ctrl.card.check(line, 0, 0);
    const card = document.querySelector<HTMLElement>(".winer-card")!;
    expect(card.style.top).toBe(`${window.innerHeight - 300}px`);
    Object.defineProperty(card, "offsetHeight", { value: 260 });
    ctrl.state.event({ type: "settings", data: settings("mist") });
    ctrl.render();
    expect(card.hidden).toBe(false);
    expect(card.style.top, "the themed card leaves the skin picker clear").toBe(
      `${window.innerHeight - 260 - 188}px`,
    );
  });

  it("keeps the original palette for earlier settings and the original desktop choices", () => {
    const ctrl = controller(settings("ember"));
    expect(root.dataset.winerTheme).toBe("ember");
    const { appearance: _, ...old } = settings("light");
    const legacy: Theme[] = ["system", "light", "dark", "graphite", "hextech"];
    for (const data of [old as Settings, ...legacy.map((theme) => settings(theme))]) {
      ctrl.state.event({ type: "settings", data });
      ctrl.render();
      expect(root.dataset.winerTheme).toBeUndefined();
      expect(root.dataset.winerAccent).toBeUndefined();
    }
  });

  it("keeps the tinted row pills and readable side, group and tier chips across theme changes", () => {
    const sheet = document.createElement("style");
    sheet.textContent = ["style.css", "appearance.css"]
      .map((name) => readFileSync(join(import.meta.dirname, name), "utf8"))
      .join("\n");
    document.head.append(sheet);
    try {
      const party = partyRows(1);
      party.querySelector(".player-name-wrapper")?.classList.add("player-details");
      document.body.replaceChildren(party);
      const ctrl = controller(settings("moon"));
      const me = {
        ...seat({ state: "ready", ...summary(16, 20, 0) }, 103, {
          score: 7,
          tier: 0,
          tiers: 5,
          label: "峡谷通天代",
          grade: null,
          title: null,
          quip: null,
        }),
        isSelf: true,
        premade: 1,
      };
      const row = party.querySelector(".summoner-wrapper")!;
      ctrl.state.hello(
        { ...ctrl.state.snapshot!, champSelect: { ...view([me]), side: "blue" } },
        settings("moon"),
      );
      ctrl.render();
      ctrl.card.check(row, 20, 10);
      const chips = [...row.querySelectorAll(".winer-line > *")];
      expect(chips).toHaveLength(5);
      const card = document.querySelector(".winer-card-chips")!;
      const color = (selector: string) => getComputedStyle(card.querySelector(selector)!).color;
      const darkColors = [".winer-pill--tier", ".winer-side--blue", ".winer-group"].map(color);
      for (const theme of ["moon", "mist", "sakura"] as const) {
        ctrl.state.event({ type: "settings", data: settings(theme) });
        ctrl.render();
        expect(card.isConnected).toBe(true);
        for (const [i, chip] of chips.entries()) {
          const css = getComputedStyle(chip);
          expect(css.borderRadius).toBe("7px");
          expect(css.height).toBe("14px");
          expect(css.backgroundColor).not.toBe("rgba(0, 0, 0, 0)");
          if (i > 0) expect(css.marginLeft).toBe("4px");
        }
        if (theme !== "moon") {
          [".winer-pill--tier", ".winer-side--blue", ".winer-group"].forEach((selector, index) => {
            expect(color(selector), selector).not.toBe(darkColors[index]);
          });
        }
      }
    } finally {
      sheet.remove();
    }
  });
});

describe("controller", () => {
  it("lets one live context draw and hands over when it goes quiet", () => {
    const first = new Controller(document);
    const second = new Controller(document);
    expect(first.owns(1000)).toBe(true);
    expect(second.owns(2000)).toBe(false);
    expect(first.owns(3000)).toBe(true);
    expect(second.owns(9000)).toBe(true);
    expect(first.owns(9500)).toBe(false);
  });

  it("never lets a context winer is not connected to keep the role from one it is", () => {
    delete document.documentElement.dataset.winerOwner;
    const stray = new Controller(document);
    const live = new Controller(document);
    expect(stray.owns(1000)).toBe(true);
    live.state.connection(true);
    expect(live.owns(2000), "the connected context takes over at once").toBe(true);
    expect(stray.owns(3000)).toBe(false);
    // The connected one drops: the stray still does not take a role it was not handed, but the
    // first context to be connected again does.
    live.state.connection(false);
    expect(live.owns(3500)).toBe(true);
    expect(stray.owns(4000)).toBe(false);
    stray.state.connection(true);
    expect(stray.owns(4500)).toBe(true);
    expect(live.owns(5000)).toBe(false);
  });
});

describe("pengu", () => {
  /** Pengu v1.1's own interface: a host with an open shadow root, its toaster inside. */
  function penguRoot(...toasts: string[]): { host: HTMLElement; container: HTMLElement } {
    const host = document.createElement("div");
    host.id = "pengu-root";
    const shadow = host.attachShadow({ mode: "open" });
    const container = document.createElement("div");
    const style = document.createElement("style");
    style.textContent = ".sldt-active{z-index:9999;}.sldt-active>*{pointer-events:auto;}";
    container.append(style);
    for (const message of toasts) {
      const toast = document.createElement("div");
      toast.innerHTML = `<div><div role="status">${message}</div></div>`;
      container.append(toast);
    }
    shadow.append(container);
    return { host, container };
  }

  it("marks the welcome dialog as seen", () => {
    const values = new Map<string, unknown>();
    const store = {
      get: (key: string, fallback?: unknown) => (values.has(key) ? values.get(key) : fallback),
      set: (key: string, value: unknown) => (values.set(key, value), true),
    };
    quietPengu(document, store);
    expect(values.get("pengu-welcome")).toBe(false);
  });

  it("hides the toasts that name Pengu and keeps every other plugin's", () => {
    const { container } = penguRoot("Pengu Loader is active!", "Saved your rune page");
    const [, active, other] = [...container.children] as HTMLElement[];
    expect(hidePenguToasts(container.parentNode as ParentNode)).toBe(1);
    expect(active?.style.display).toBe("none");
    expect(other?.style.display).toBe("");
    expect(hidePenguToasts(container.parentNode as ParentNode), "hidden once").toBe(0);
  });

  it("finds Pengu's interface when it is mounted after the plugin and hides what it shows", async () => {
    quietPengu(document, undefined);
    const { host, container } = penguRoot();
    document.body.append(host);
    await new Promise((resolve) => setTimeout(resolve, 0));
    const toast = document.createElement("div");
    toast.textContent = "New update available - 1.2.0 · open Pengu Loader to get it";
    container.append(toast);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(toast.style.display).toBe("none");
    host.remove();
  });
});
