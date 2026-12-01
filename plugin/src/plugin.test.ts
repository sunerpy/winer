import type { ChampSelectView, PlayerSummary, Seat, Settings, Snapshot } from "@winer/shared";
import { describe, expect, it } from "vitest";

import { benchChampion, hijackBenchItems, interceptBenchClicks, liftBenchCooldown } from "./bench";
import { backoff, parseBootstrap } from "./bridge";
import { Controller } from "./index";
import { hidePenguToasts, quietPengu } from "./pengu";
import { PluginState } from "./state";
import { ROW_SELECTOR, clearRows, decorateRows, lineKey, panelRows, seatDetails } from "./team";

function summary(wins: number, games: number, streak: number): PlayerSummary {
  return {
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
  };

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

describe("team", () => {
  it("writes one line under each party row and leaves an unchanged one alone", () => {
    document.body.replaceChildren(partyRows(2));
    const team = view([
      seat({ state: "ready", ...summary(12, 20, 3) }),
      seat({ state: "loading" }),
    ]);
    expect(decorateRows(document, team, "zh-CN")).toBe(2);
    const lines = [...document.querySelectorAll<HTMLElement>(".winer-inline")];
    expect(lines.map((line) => line.textContent)).toEqual([
      "钻石 II60%KDA 6.03 连胜",
      "正在读取战绩",
    ]);

    const first = lines[0]?.firstChild;
    decorateRows(document, team, "zh-CN");
    expect(document.querySelector(".winer-inline")?.firstChild).toBe(first);

    clearRows(document);
    expect(document.querySelectorAll(".winer-inline")).toHaveLength(0);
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
    const chip = document.querySelector(".winer-standing--best");
    expect(chip?.textContent).toBe("上等马");
    expect(chip?.getAttribute("title")).toBe("7.4");
    expect(document.querySelector(".winer-title")).toBeNull();
    expect(lineKey(rated, "zh-CN")).not.toBe(lineKey({ ...rated, rating: null }, "zh-CN"));
  });

  it("puts a grade's letter before its name and the roast title after it", () => {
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
    const chip = document.querySelector(".winer-standing--best");
    expect(chip?.textContent).toBe("S+ 峡谷通天代");
    expect(chip?.getAttribute("title")).toBe("7.8 · 对面五个人举报代练的水平");
    expect(chip?.nextElementSibling?.textContent).toBe("版本答案");
    expect(lineKey(graded, "zh-CN"), "a new title rewrites the line").not.toBe(
      lineKey({ ...graded, rating: { ...rating, title: null } }, "zh-CN"),
    );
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

  it("keys a line by what it shows", () => {
    const ready = seat({ state: "ready", ...summary(1, 2, 0) });
    expect(lineKey(ready, "zh-CN")).toBe(
      lineKey(seat({ state: "ready", ...summary(1, 2, 0) }), "zh-CN"),
    );
    expect(lineKey(ready, "zh-CN")).not.toBe(lineKey(ready, "en"));
    expect(lineKey(ready, "zh-CN")).not.toBe(lineKey(seat({ state: "loading" }), "zh-CN"));
  });

  it("gives the line to the champion once a seat has one, the rest to its tooltip", () => {
    document.body.replaceChildren(partyRows(2));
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
        mastery: { level: 24, points: 412_345, lastPlayed: Date.now() - 3 * 86_400_000 },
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
      "人形防御塔本英雄 8场 63%熟练度 41.2万钻石 II",
      "本英雄 近20场未用熟练度 0钻石 II",
    ]);
    expect(lines[0]?.title).toBe(
      [
        "称号：版本答案",
        "近 20 场 胜率 60% · KDA 6.0 · 3 连胜",
        "近 20 场里用这个英雄打了 8 场：5 胜 3 负",
        "熟练度 24 级，412,345 点，3 天前用过",
        "单双排 钻石 II · 19 场，胜率 53%",
        "查看战绩",
      ].join("\n"),
    );
    expect(lines[1]?.title).toBe(
      [
        "近 20 场 胜率 60% · KDA 6.0",
        "近 20 场里没用过这个英雄",
        "这个号还没用这个英雄得过熟练度",
        "段位 钻石 II",
        "查看战绩",
      ].join("\n"),
    );
    const aram = picked.stats.state === "ready" ? picked.stats : null;
    const inAram: Seat = {
      ...picked,
      stats: aram ? { ...aram, recent: { ...aram.recent, family: "aram" } } : picked.stats,
    };
    expect(seatDetails(inAram, "zh-CN").split("\n")[1]).toBe(
      "近 20 场大乱斗 胜率 60% · KDA 6.0 · 3 连胜",
    );
    expect(seatDetails(inAram, "en").split("\n")[1]).toBe(
      "Last 20 ARAM: 60% won · KDA 6.0 · 3W streak",
    );
    expect(lines[0]?.querySelector(".winer-win")?.textContent, "eight games: coloured").toBe("63%");
    const once: Seat = { ...picked, pick: { ...picked.pick!, games: 1, wins: 1 } };
    decorateRows(document, view([once]), "zh-CN");
    const rate = [...document.querySelectorAll(".winer-inline span")].find(
      (span) => span.textContent === "100%",
    );
    expect(rate?.className, "one game won: shown, not coloured").toBe("");
    // A Flex game shows the Flex rank, unranked included, with a champion or without one.
    const flex: Seat = { ...picked, rankedRecord: { queue: "flex", rank: null } };
    const waiting: Seat = { ...flex, pick: undefined };
    document.body.replaceChildren(partyRows(2));
    decorateRows(document, view([flex, waiting]), "zh-CN");
    const flexLines = [...document.querySelectorAll<HTMLElement>(".winer-inline")];
    expect(flexLines.map((line) => line.textContent)).toEqual([
      "人形防御塔本英雄 8场 63%熟练度 41.2万未定级",
      "人形防御塔版本答案未定级60%KDA 6.03 连胜",
    ]);
    expect(flexLines[0]?.title.split("\n")).toContain("灵活组排 未定级");
    const panel = panelRows(view([picked]), "en", () => {});
    expect(panel.textContent).toContain("This champ 8 63%Mastery 412kDiamond II");
    expect(panel.querySelector("button")?.title).toContain("Mastery level 24, 412,345 points");
    expect(lineKey(picked, "zh-CN"), "another champion rewrites the line").not.toBe(
      lineKey({ ...picked, championId: 64, pick: { ...picked.pick!, championId: 64 } }, "zh-CN"),
    );
    expect(lineKey(picked, "zh-CN"), "mastery read later rewrites it").not.toBe(
      lineKey({ ...picked, pick: { ...picked.pick!, mastery: null } }, "zh-CN"),
    );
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
