import type { LoadoutDone, LoadoutView, Settings, Snapshot } from "@winer/shared";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { LoadoutResult } from "./bridge";
import { interceptPlayerClicks } from "./history";
import { Controller } from "./index";
import {
  COLLAPSED_KEY,
  augmentCard,
  LOADOUT_PANEL,
  LOADOUT_TIMEOUT_MS,
  LoadoutPanel,
  type Store,
  answerText,
  currentIs,
  loadoutBody,
  ratesLine,
  sameSpells,
  samePage,
  sourceLine,
} from "./loadout";

const NO_RATES = { pick: null, win: null, games: null, placement: null, first: null };
const ELECTROCUTE = {
  primaryStyle: 8100,
  subStyle: 8000,
  perks: [8112, 8139, 8138, 8135, 8009, 9103, 5008, 5008, 5001],
};
const COMET = {
  primaryStyle: 8200,
  subStyle: 8100,
  perks: [8229, 8226, 8210, 8237, 8139, 8135, 5008, 5008, 5001],
};

/** An ARAM view: the client's recommended pages, Flash and Snowball put up by winer. */
function loadout(change: Partial<LoadoutView> = {}): LoadoutView {
  return {
    gameId: 9,
    championId: 103,
    mode: "aram",
    lane: null,
    held: true,
    revision: 4,
    auto: "mineOrRecommended",
    takesRunes: true,
    current: { runes: ELECTROCUTE, page: "winer · 阿狸", spells: [4, 32] },
    mine: null,
    mineLane: null,
    recommendation: {
      state: "ready",
      recommendation: {
        runes: [
          { page: ELECTROCUTE, rates: NO_RATES },
          { page: COMET, rates: NO_RATES },
        ],
        spells: [
          { spells: [4, 32], rates: NO_RATES },
          { spells: [4, 6], rates: NO_RATES },
        ],
        runesFrom: "client",
        spellsFrom: "client",
        patch: "",
        augments: [],
        core: [],
        boots: [],
        buildFrom: null,
      },
    },
    applied: { runes: "client", spells: "client", noPage: false },
    assets: [
      { id: 8112, name: "电刑", icon: "/lol-game-data/assets/v1/perk-images/electrocute.png" },
      { id: 4, name: "闪现", icon: "/lol-game-data/assets/DATA/Spells/Icons2D/flash.png" },
    ],
    ...change,
  };
}

function memoryStore(): Store & { values: Map<string, unknown> } {
  const values = new Map<string, unknown>();
  return {
    values,
    get: (key, fallback) => (values.has(key) ? values.get(key) : fallback),
    set: (key, value) => {
      values.set(key, value);
      return true;
    },
  };
}

function clickAction(host: Element | null, action: "saveMine" | "applyRunes") {
  const button = host?.querySelector<HTMLButtonElement>(`[data-action="${action}"]`);
  if (!button) throw new Error(`Missing loadout action: ${action}`);
  button.click();
}

afterEach(() => {
  document.body.innerHTML = "";
  delete document.documentElement.dataset.winerOwner;
  delete document.documentElement.dataset.winerBeat;
  delete document.documentElement.dataset.winerConnected;
  delete document.documentElement.dataset.winerTheme;
  delete document.documentElement.dataset.winerAccent;
  delete document.documentElement.dataset.winerTeamPanel;
  document.documentElement.style.removeProperty("--winer-team-bottom");
  vi.useRealTimers();
});

describe("what the runes panel shows", () => {
  it("tells the player's own setup and the recommendation from a change of theirs", () => {
    expect(samePage(ELECTROCUTE, { ...ELECTROCUTE })).toBe(true);
    expect(samePage(ELECTROCUTE, COMET)).toBe(false);
    expect(samePage(null, ELECTROCUTE)).toBe(false);
    expect(sameSpells([4, 32], [32, 4])).toBe(true);
    expect(sameSpells([4, 32], [4, 6])).toBe(false);

    expect(currentIs(loadout())).toBe("recommended");
    // Snowball swapped for Ghost and kept as their own: theirs.
    const ghost = { runes: null, spells: [4, 6] as [number, number], items: null, savedAt: 1 };
    const mine = loadout({
      mine: ghost,
      current: { runes: ELECTROCUTE, page: "winer · 阿狸", spells: [6, 4] },
    });
    expect(currentIs(mine), "the runes from the recommendation, the spells their own").toBe("mine");
    expect(currentIs(loadout({ current: { runes: COMET, page: "我的", spells: [4, 32] } }))).toBe(
      "changed",
    );
    const other = loadoutBody(
      loadout({ current: { runes: COMET, page: "我的", spells: [4, 32] } }),
      "zh-CN",
      null,
      () => undefined,
    );
    expect(
      other.querySelector(".winer-loadout-tag")?.textContent,
      "neither theirs nor the recommendation, which may be the page they always had",
    ).toBe("其他");
    expect(currentIs(loadout({ current: { runes: null, page: "", spells: [4, 32] } }))).toBeNull();
    // A setup with items only has no say in the runes and spells: those are the recommendation's.
    const items = { blocks: [{ name: "核心装备", items: [{ id: 3031, count: 1 }] }] };
    expect(
      currentIs(loadout({ mine: { runes: null, spells: null, items, savedAt: 1 } })),
      "the recommendation's, not the setup's",
    ).toBe("recommended");
  });

  it("names where the numbers come from and says the rates the source gives", () => {
    expect(sourceLine("tencent", "16.19", "zh-CN")).toBe("腾讯 101 16.19");
    expect(sourceLine("opGg", "16.19", "en")).toBe("OP.GG 16.19");
    expect(sourceLine("client", "", "zh-CN")).toBe("客户端推荐");
    expect(sourceLine(null, "", "zh-CN")).toBe("");
    expect(ratesLine({ ...NO_RATES, pick: 0.4718, win: 0.51 }, "zh-CN")).toBe(
      "选用 47.2% · 胜率 51%",
    );
    expect(ratesLine(NO_RATES, "zh-CN"), "the client's pages have none").toBe("");
  });

  it("draws now, the recommendation and the player's setup, every button off while one is under way", () => {
    const acted: string[] = [];
    const body = loadoutBody(loadout(), "zh-CN", null, (action) => acted.push(action.kind));
    expect(body.querySelector(".winer-loadout-now")?.textContent).toContain("= 推荐");
    const icon = body.querySelector<HTMLImageElement>("img.winer-loadout-icon");
    expect(icon?.getAttribute("src")).toBe("/lol-game-data/assets/v1/perk-images/electrocute.png");
    expect(body.querySelector(".winer-loadout-glyph"), "an id without an icon").not.toBeNull();
    expect(body.textContent).toContain("推荐 · 客户端推荐");
    const apply = [...body.querySelectorAll<HTMLButtonElement>('[data-action="applyRunes"]')];
    expect(apply).toHaveLength(2);
    expect(body.querySelectorAll('[data-action="applySpells"]')).toHaveLength(2);
    expect(body.textContent).toContain("未保存，锁定后用推荐");
    expect(body.querySelector('[data-action="applyMine"]'), "nothing of theirs yet").toBeNull();
    apply[1]?.click();
    (body.querySelector('[data-action="saveMine"]') as HTMLButtonElement).click();
    expect(acted).toEqual(["applyRunes", "saveMine"]);
    // It promises only what the rule does.
    const off = loadoutBody(loadout({ auto: "off" }), "zh-CN", null, () => undefined);
    expect(off.textContent).toContain("我的方案 · 未保存");
    expect(off.textContent, "the rule is off").not.toContain("锁定后");
    const keep = loadoutBody(loadout({ auto: "mine" }), "zh-CN", null, () => undefined);
    expect(keep.textContent).toContain("未保存，锁定后不自动更换");

    const busy = loadoutBody(
      loadout({ mine: { runes: COMET, spells: [4, 6], items: null, savedAt: 1 } }),
      "zh-CN",
      { state: "busy", action: { kind: "saveMine" } },
      () => acted.push("never"),
    );
    const buttons = [...busy.querySelectorAll<HTMLButtonElement>("button")];
    expect(buttons.every((button) => button.disabled)).toBe(true);
    expect(busy.querySelector('[data-action="saveMine"]')?.textContent).toBe("正在设置…");
    // Of several options, only the one asked for says so.
    const second = loadoutBody(
      loadout(),
      "zh-CN",
      { state: "busy", action: { kind: "applyRunes", index: 1 } },
      () => undefined,
    );
    expect(
      [...second.querySelectorAll('[data-action="applyRunes"]')].map(
        (button) => button.textContent,
      ),
    ).toEqual(["应用", "正在设置…"]);
    expect(busy.querySelector('[data-action="restoreRecommended"]')).not.toBeNull();
    expect(busy.querySelector('[data-action="applyMine"]')?.hasAttribute("disabled")).toBe(true);

    const loading = loadoutBody(
      loadout({ recommendation: { state: "loading" } }),
      "zh-CN",
      { state: "done", text: "选人已经变化，请再点一次", ok: false },
      () => undefined,
    );
    expect(loading.textContent).toContain("正在读取推荐");
    expect(loading.querySelector(".winer-loadout-said--bad")?.textContent).toBe(
      "选人已经变化，请再点一次",
    );
  });

  it("shows what the player's setup holds in one row, under the mode and lane it is for", () => {
    const items = {
      blocks: [
        { name: "核心装备", items: [{ id: 6655, count: 1 }] },
        { name: "鞋子", items: [{ id: 3020, count: 1 }] },
      ],
    };
    /** The setup's section: its title, and its row's icons and words. */
    const own = (change: Partial<LoadoutView>) => {
      const section = loadoutBody(loadout(change), "zh-CN", null, () => undefined).children[1];
      const row = section?.querySelector(".winer-loadout-option");
      return {
        title: section?.querySelector(".winer-loadout-title")?.textContent,
        page: row?.querySelector(".winer-loadout-page") !== null,
        spells: row?.querySelector(".winer-loadout-spells")?.children.length ?? 0,
        words: row?.querySelector(".winer-loadout-rates")?.textContent ?? "",
        apply: row?.querySelector('[data-action="applyMine"]')?.textContent,
      };
    };
    const lane = own({
      mode: "ranked",
      lane: "jungle",
      mine: { runes: COMET, spells: [4, 11], items, savedAt: 1 },
      mineLane: "jungle",
    });
    expect(lane).toEqual({
      title: "我的方案 · 排位 · 打野",
      page: true,
      spells: 2,
      words: "出装 2 件",
      apply: "应用",
    });
    expect(
      own({
        mode: "ranked",
        lane: "jungle",
        mine: { runes: COMET, spells: null, items: null, savedAt: 1 },
      }),
      "the one every lane falls back to: the mode alone",
    ).toEqual({ title: "我的方案 · 排位", page: true, spells: 0, words: "", apply: "应用" });
    expect(own({ mine: { runes: null, spells: [4, 6], items, savedAt: 1 } })).toEqual({
      title: "我的方案 · 极地大乱斗",
      page: false,
      spells: 2,
      words: "出装 2 件",
      apply: "应用",
    });
    // Hextech ARAM has no rune page: its spells and items only.
    expect(
      own({
        mode: "hextech",
        takesRunes: false,
        mine: { runes: COMET, spells: [4, 6], items, savedAt: 1 },
      }),
    ).toEqual({
      title: "我的方案 · 海克斯大乱斗",
      page: false,
      spells: 2,
      words: "出装 2 件",
      apply: "应用",
    });
    // Without one, the line says what lock-in does.
    expect(own({}).title).toBe("我的方案 · 未保存，锁定后用推荐");
    expect(own({}).apply).toBeUndefined();
  });

  it("puts the player's setup above the recommendation, and the setup's requests under both", () => {
    const acted: string[] = [];
    const mine = { runes: COMET, spells: [4, 6] as [number, number], items: null, savedAt: 1 };
    const body = loadoutBody(loadout({ mine }), "zh-CN", null, (action) => acted.push(action.kind));
    const parts = [...body.children].map(
      (part) =>
        `${part.className.split(" ")[0]}:${part.querySelector(".winer-loadout-title")?.textContent ?? ""}`,
    );
    expect(parts).toEqual([
      "winer-loadout-now:",
      "winer-loadout-section:我的方案 · 极地大乱斗",
      "winer-loadout-section:推荐 · 客户端推荐",
      "winer-loadout-actions:",
      "winer-loadout-said:",
    ]);
    const actions = body.children[3] as HTMLElement;
    expect([...actions.querySelectorAll("button")].map((button) => button.textContent)).toEqual([
      "更新我的方案",
      "恢复推荐",
    ]);
    expect(
      body.querySelectorAll('[data-action="applyMine"]'),
      "the setup's row applies it: no button of its own below",
    ).toHaveLength(1);
    (body.querySelector('[data-action="applyMine"]') as HTMLButtonElement).click();
    (actions.querySelector('[data-action="saveMine"]') as HTMLButtonElement).click();
    expect(acted).toEqual(["applyMine", "saveMine"]);

    // Without a setup: saved, not updated, and nothing to go back from.
    const none = loadoutBody(loadout(), "zh-CN", null, () => undefined).children[3] as HTMLElement;
    expect([...none.querySelectorAll("button")].map((button) => button.textContent)).toEqual([
      "保存为我的方案",
    ]);
  });

  it("lights the update while the client holds something else than the player's setup", () => {
    const mine = { runes: COMET, spells: [4, 6] as [number, number], items: null, savedAt: 1 };
    const hot = (change: Partial<LoadoutView>) =>
      loadoutBody(loadout(change), "zh-CN", null, () => undefined)
        .querySelector('[data-action="saveMine"]')
        ?.classList.contains("winer-loadout-button--hot");
    expect(hot({ mine }), "the recommendation's page on").toBe(true);
    expect(hot({ mine, current: { runes: COMET, page: "winer · 阿狸", spells: [6, 4] } })).toBe(
      false,
    );
    expect(
      hot({ mine, current: { runes: COMET, page: "winer · 阿狸", spells: [4, 32] } }),
      "other spells",
    ).toBe(true);
    expect(hot({}), "no setup to update").toBe(false);
    expect(
      hot({ mine: { runes: null, spells: null, items: { blocks: [] }, savedAt: 1 } }),
      "nothing of the runes or spells to differ from",
    ).toBe(false);
    expect(
      hot({ mine, current: { runes: null, page: "", spells: [4, 6] } }),
      "the page not read yet",
    ).toBe(false);
    // Hovered, not locked in: the setup goes up once the champion is the player's, so the last
    // champion's page still on is no reason to update it, unless nothing puts the setup up.
    expect(hot({ mine, held: false }), "its turn not come yet").toBe(false);
    expect(hot({ mine, held: false, auto: "mine" })).toBe(false);
    expect(hot({ mine, held: false, auto: "off" }), "nothing puts it up by itself").toBe(true);
    // Hextech ARAM: the spells alone.
    expect(
      hot({
        mode: "hextech",
        takesRunes: false,
        mine: { runes: null, spells: [4, 6], items: null, savedAt: 1 },
        current: { runes: null, page: "", spells: [4, 32] },
      }),
    ).toBe(true);
  });

  it("asks whether to keep a recommended page or spells just put up", () => {
    const applied = (action: "applyRunes" | "applySpells", mine: boolean, language = "zh-CN") =>
      answerText(
        {
          type: "loadoutResult",
          requestId: 1,
          done: {
            runes: action === "applyRunes" ? "written" : null,
            spells: action === "applySpells",
            itemSet: false,
            itemSetsFull: false,
            itemsLeft: null,
          },
          error: null,
        },
        action,
        language as "zh-CN" | "en",
        mine,
      );
    expect(applied("applyRunes", true)).toEqual({
      text: "已换上推荐的这页符文。以后都用它？点「更新我的方案」。",
      ok: true,
    });
    expect(applied("applySpells", true).text).toBe(
      "已换上推荐的这两个召唤师技能。以后都用它？点「更新我的方案」。",
    );
    expect(applied("applyRunes", false).text).toBe(
      "已换上推荐的这页符文。以后都用它？点「保存为我的方案」。",
    );
    expect(applied("applySpells", false).text).toBe(
      "已换上推荐的这两个召唤师技能。以后都用它？点「保存为我的方案」。",
    );
    expect(applied("applyRunes", true, "en").text).toBe(
      "The recommended rune page is on. Use it from now on? Press Update my setup.",
    );

    // In the panel, the line under the buttons says it once winer answers.
    let asked = 0;
    const panel = new LoadoutPanel(
      document,
      "c-1",
      () => ++asked,
      () => undefined,
      memoryStore(),
    );
    const mine = { runes: COMET, spells: [4, 6] as [number, number], items: null, savedAt: 1 };
    panel.show(loadout({ mine }), "zh-CN");
    (document.querySelector('[data-action="applyRunes"]') as HTMLButtonElement).click();
    panel.answer({
      type: "loadoutResult",
      requestId: asked,
      done: {
        runes: "written",
        spells: false,
        itemSet: false,
        itemSetsFull: false,
        itemsLeft: null,
      },
      error: null,
    });
    panel.show(loadout({ mine, revision: 5 }), "zh-CN");
    expect(document.querySelector(".winer-loadout-said")?.textContent).toBe(
      "已换上推荐的这页符文。以后都用它？点「更新我的方案」。",
    );
    panel.hide();
  });

  it("shows Hextech ARAM's spells, augment tiers and items, and no runes", () => {
    const rates = (pick: number, win: number) => ({ ...NO_RATES, pick, win });
    const view = loadout({
      mode: "hextech",
      takesRunes: false,
      current: { runes: null, page: "", spells: [4, 32] },
      recommendation: {
        state: "ready",
        recommendation: {
          runes: [],
          spells: [{ spells: [4, 32], rates: NO_RATES }],
          runesFrom: null,
          spellsFrom: "client",
          patch: "16.23",
          augments: [
            {
              id: 1201,
              rarity: "prismatic",
              tier: "S",
              pick: 0.124,
              description: "技能造成额外伤害",
            },
            { id: 1202, rarity: "gold", tier: "A", pick: 0.08, description: null },
          ],
          core: [{ items: [6655, 3157, 4645], rates: rates(0.21, 0.53) }],
          boots: [{ items: [3020], rates: rates(0.6, 0.51) }],
          buildFrom: "tencent",
        },
      },
      assets: [{ id: 1201, name: "法术巨像", icon: "/augment.png" }],
    });
    const acted: string[] = [];
    const body = loadoutBody(view, "zh-CN", null, (action) => acted.push(action.kind));
    expect(currentIs(view), "the spells alone tell").toBe("recommended");
    expect(body.querySelector(".winer-loadout-now")?.textContent).not.toContain("符文页");
    expect(body.querySelectorAll('[data-action="applyRunes"]')).toHaveLength(0);
    expect(body.textContent).toContain("召唤师技能 · 客户端推荐");
    expect(body.textContent).toContain("强化符文评级 · 腾讯 101 16.23");
    const augments = [...body.querySelectorAll<HTMLElement>(".winer-loadout-augment")];
    expect(
      augments.map((augment) => augment.className.split(" ")[1]),
      "each in a ring of its rarity, as the History page draws them",
    ).toEqual(["winer-loadout-augment--prismatic", "winer-loadout-augment--gold"]);
    expect(
      augments.map((augment) => augment.querySelector(".winer-loadout-tier")?.textContent),
    ).toEqual(["S", "A"]);
    expect(
      augments.map((augment) => augment.querySelector(".winer-loadout-augment-name")?.textContent),
      "the name under each icon",
    ).toEqual(["法术巨像", "#1202"]);
    const recommended =
      view.recommendation.state === "ready" ? view.recommendation.recommendation : null;
    const first = recommended?.augments[0];
    expect(first && augmentCard(first, "法术巨像", "zh-CN")).toEqual({
      name: "法术巨像",
      facts: "棱彩 · S 级 · 选取 12.4%",
      description: "技能造成额外伤害",
    });
    expect(
      JSON.stringify(first && augmentCard(first, "法术巨像", "zh-CN")),
      "no augment win rate, as Riot's policy says",
    ).not.toContain("胜率");

    // The hover card, beside the panel, from the pointer's place.
    const panel = new LoadoutPanel(
      document,
      "c-1",
      () => null,
      () => undefined,
      memoryStore(),
    );
    panel.show(view, "zh-CN");
    const cell = document.querySelector<HTMLElement>('[data-winer-augment="1201"]');
    panel.showTip(cell);
    const tip = document.querySelector<HTMLElement>(".winer-tip");
    expect(tip?.textContent).toBe("法术巨像棱彩 · S 级 · 选取 12.4%技能造成额外伤害");
    expect(tip?.className).toContain("winer-tip--prismatic");
    panel.showTip(null);
    expect(document.querySelector(".winer-tip")).toBeNull();
    panel.hide();
    expect(body.textContent).toContain("推荐出装");
    expect(body.textContent).toContain("选用 21% · 胜率 53%");
    (body.querySelector('[data-action="writeItemSet"]') as HTMLButtonElement).click();
    expect(acted).toEqual(["writeItemSet"]);
    expect(
      answerText(
        {
          type: "loadoutResult",
          requestId: 1,
          done: { runes: null, spells: false, itemSet: true, itemSetsFull: false, itemsLeft: null },
          error: null,
        },
        "writeItemSet",
        "zh-CN",
      ).text,
    ).toBe("已写入装备方案，游戏内商店里能找到");
    expect(
      answerText(
        {
          type: "loadoutResult",
          requestId: 1,
          done: null,
          error: { code: "full", message: "full" },
        },
        "writeItemSet",
        "zh-CN",
      ).text,
    ).toBe("装备方案放满了：在客户端里删掉一些后再试");
  });

  it("says what came of a request, and that one made on an older view did nothing", () => {
    const result = (change: Partial<LoadoutResult>): LoadoutResult => ({
      type: "loadoutResult",
      requestId: 1,
      done: null,
      error: null,
      ...change,
    });
    expect(
      answerText(
        result({
          done: {
            runes: null,
            spells: false,
            itemSet: false,
            itemSetsFull: false,
            itemsLeft: null,
          },
        }),
        "saveMine",
        "zh-CN",
      ),
    ).toEqual({
      text: "已保存为我的方案",
      ok: true,
    });
    expect(
      answerText(
        result({
          done: {
            runes: "noPage",
            spells: true,
            itemSet: false,
            itemSetsFull: false,
            itemsLeft: null,
          },
        }),
        "applyMine",
        "zh-CN",
      ).ok,
    ).toBe(false);
    // A full list of item sets keeps back only the setup's items: the rest went up.
    expect(
      answerText(
        result({
          done: {
            runes: "written",
            spells: true,
            itemSet: false,
            itemSetsFull: true,
            itemsLeft: null,
          },
        }),
        "applyMine",
        "zh-CN",
      ),
    ).toEqual({
      text: "已应用，但出装没有写入：装备方案放满了，在客户端里删掉一些后再试",
      ok: false,
    });
    expect(
      answerText(
        result({
          done: { runes: null, spells: false, itemSet: false, itemSetsFull: true, itemsLeft: null },
        }),
        "applyMine",
        "en",
      ),
    ).toEqual({
      text: "The item sets are full: delete some in the client and try again",
      ok: false,
    });
    // Back to recommended: winer's recommended item set went up with it, or why the item sets
    // stayed as they were.
    const restored = (change: Partial<LoadoutDone>) =>
      answerText(
        result({
          done: {
            runes: "written",
            spells: true,
            itemSet: false,
            itemSetsFull: false,
            itemsLeft: null,
            ...change,
          },
        }),
        "restoreRecommended",
        "zh-CN",
      );
    expect(restored({ itemSet: true })).toEqual({
      text: "已恢复推荐的符文、召唤师技能和出装",
      ok: true,
    });
    expect(restored({ itemsLeft: "buildsOff" })).toEqual({
      text: "已恢复推荐的符文和召唤师技能；装备方案没有改动：配装推荐已关闭",
      ok: true,
    });
    expect(restored({ itemsLeft: "noItemSets" }).text).toBe(
      "已恢复推荐的符文和召唤师技能；装备方案没有改动：这个模式不写入装备方案",
    );
    expect(restored({ itemsLeft: "noBuild" }).text).toBe(
      "已恢复推荐的符文和召唤师技能；装备方案没有改动：没有拿到推荐出装",
    );
    expect(
      answerText(
        result({
          done: {
            runes: "written",
            spells: true,
            itemSet: false,
            itemSetsFull: false,
            itemsLeft: "buildsOff",
          },
        }),
        "restoreRecommended",
        "en",
      ).text,
    ).toBe(
      "Back to the recommended runes and spells; the item sets are as they were: the build panel is off",
    );
    // Only what went up is named: no runes in Hextech ARAM, nothing of an empty recommendation.
    expect(restored({ runes: null, itemSet: true }).text).toBe("已恢复推荐的召唤师技能和出装");
    expect(restored({ runes: null, itemsLeft: "buildsOff" }).text).toBe(
      "已恢复推荐的召唤师技能；装备方案没有改动：配装推荐已关闭",
    );
    expect(restored({ runes: null, spells: false, itemSet: true }).text).toBe("已恢复推荐的出装");
    expect(restored({ runes: null, spells: false, itemsLeft: "noBuild" }).text).toBe(
      "已恢复推荐；装备方案没有改动：没有拿到推荐出装",
    );
    expect(
      answerText(
        result({
          done: { runes: null, spells: true, itemSet: true, itemSetsFull: false, itemsLeft: null },
        }),
        "restoreRecommended",
        "en",
      ).text,
    ).toBe("Back to the recommended spells and items");
    // No room for the rune page, and the list of item sets full too: both, in one line.
    expect(
      answerText(
        result({
          done: {
            runes: "noPage",
            spells: true,
            itemSet: false,
            itemSetsFull: true,
            itemsLeft: null,
          },
        }),
        "applyMine",
        "zh-CN",
      ),
    ).toEqual({
      text: "没有空位放 winer 的符文页，出装也没有写入：装备方案放满了，在客户端里删掉一些后再试",
      ok: false,
    });
    expect(
      answerText(result({ error: { code: "stale", message: "old" } }), "applyRunes", "zh-CN"),
    ).toEqual({ text: "选人已经变化，请再点一次", ok: false, stale: true });
    expect(
      answerText(result({ error: { code: "invalid", message: "no page" } }), "saveMine", "en").text,
    ).toBe("It did not work：no page");
  });
});

describe("the runes panel on the page", () => {
  it("asks for what a button says on the view it drew, and says what came of it", () => {
    const store = memoryStore();
    const requests: unknown[] = [];
    let redraws = 0;
    const panel = new LoadoutPanel(
      document,
      "c-1",
      (target, action) => requests.push([target, action]),
      () => (redraws += 1),
      store,
    );
    panel.show(loadout(), "zh-CN");
    const host = document.querySelector<HTMLElement>(
      `.winer-panel[data-winer-panel="${LOADOUT_PANEL}"]`,
    );
    expect(host?.dataset.winerContext).toBe("c-1");
    clickAction(host, "saveMine");
    expect(requests).toEqual([[{ gameId: 9, championId: 103, revision: 4 }, { kind: "saveMine" }]]);
    expect(redraws).toBe(1);
    // One at a time: a second click while the first is under way asks nothing.
    panel.show(loadout(), "zh-CN");
    clickAction(host, "applyRunes");
    expect(requests).toHaveLength(1);

    expect(
      panel.answer({ type: "loadoutResult", requestId: 9, done: null, error: null }),
      "not ours",
    ).toBe(false);
    expect(
      panel.answer({
        type: "loadoutResult",
        requestId: 1,
        done: { runes: null, spells: false, itemSet: false, itemSetsFull: false, itemsLeft: null },
        error: null,
      }),
    ).toBe(true);
    panel.show(loadout({ revision: 5 }), "zh-CN");
    expect(host?.querySelector(".winer-loadout-said")?.textContent).toBe("已保存为我的方案");
    panel.hide();
    expect(document.querySelector(".winer-panel")).toBeNull();
  });

  it("gives up on an answer that never comes, and on a request of another champion's", () => {
    vi.useFakeTimers();
    const panel = new LoadoutPanel(
      document,
      "c-1",
      () => 7,
      () => undefined,
      memoryStore(),
    );
    panel.show(loadout(), "en");
    (document.querySelector('[data-action="saveMine"]') as HTMLButtonElement).click();
    vi.advanceTimersByTime(LOADOUT_TIMEOUT_MS);
    panel.show(loadout(), "en");
    expect(document.querySelector(".winer-loadout-said")?.textContent).toBe(
      "winer did not answer in time",
    );
    (
      document.querySelector(
        '[data-action="applyMine"], [data-action="saveMine"]',
      ) as HTMLButtonElement
    ).click();
    // The champion changed before the answer: what it did for the other one is not reported.
    panel.show(loadout({ championId: 22 }), "en");
    expect(panel.answer({ type: "loadoutResult", requestId: 7, done: null, error: null })).toBe(
      true,
    );
    panel.show(loadout({ championId: 22 }), "en");
    expect(document.querySelector(".winer-loadout-said")?.textContent).toBe("");
  });

  it("asks to click again when a request made on the champion before did nothing", () => {
    const panel = new LoadoutPanel(
      document,
      "c-1",
      () => 3,
      () => undefined,
      memoryStore(),
    );
    const stale = { type: "loadoutResult", requestId: 3, done: null } as const;
    const said = () => document.querySelector(".winer-loadout-said")?.textContent;
    // The new view first, then the answer.
    panel.show(loadout(), "zh-CN");
    (document.querySelector('[data-action="saveMine"]') as HTMLButtonElement).click();
    panel.show(loadout({ championId: 22, revision: 5 }), "zh-CN");
    expect(
      document.querySelector<HTMLButtonElement>('[data-action="saveMine"]')?.disabled,
      "the new champion's buttons are free",
    ).toBe(false);
    panel.answer({ ...stale, error: { code: "stale", message: "old" } });
    panel.show(loadout({ championId: 22, revision: 5 }), "zh-CN");
    expect(said()).toBe("选人已经变化，请再点一次");
    // One more change, nothing pressed: it goes.
    panel.show(loadout({ championId: 103, revision: 6 }), "zh-CN");
    expect(said()).toBe("");
    // The answer first, then the new view: the prompt stays for that view only.
    (document.querySelector('[data-action="saveMine"]') as HTMLButtonElement).click();
    panel.answer({ ...stale, error: { code: "stale", message: "old" } });
    panel.show(loadout({ championId: 22, revision: 7 }), "zh-CN");
    expect(said()).toBe("选人已经变化，请再点一次");
    panel.show(loadout({ championId: 103, revision: 8 }), "zh-CN");
    expect(said()).toBe("");
  });

  it("stays folded as the user left it, across a reload of the page", () => {
    const store = memoryStore();
    const panel = new LoadoutPanel(
      document,
      "c-1",
      () => null,
      () => undefined,
      store,
    );
    panel.show(loadout(), "zh-CN");
    const head = document.querySelector<HTMLButtonElement>(".winer-head");
    head?.click();
    expect(store.values.get(COLLAPSED_KEY), "kept for this champ select, game 9").toBe(9);
    expect(document.querySelector<HTMLElement>(".winer-panel")?.dataset.collapsed).toBe("true");
    panel.hide();
    const again = new LoadoutPanel(
      document,
      "c-2",
      () => null,
      () => undefined,
      store,
    );
    again.show(loadout(), "zh-CN");
    expect(document.querySelector<HTMLElement>(".winer-panel")?.dataset.collapsed).toBe("true");
    expect(head?.isConnected).toBe(false);
    // Unfolded by that one while this one's panel was gone: drawn again, it reads the store anew.
    store.values.set(COLLAPSED_KEY, false);
    again.hide();
    panel.show(loadout(), "zh-CN");
    expect(document.querySelector<HTMLElement>(".winer-panel")?.dataset.collapsed).toBe("false");
  });

  it("starts unfolded in every champ select, and a fold lasts its own champ select only", () => {
    const store = memoryStore();
    const folded = () => document.querySelector<HTMLElement>(".winer-panel")?.dataset.collapsed;
    const panel = new LoadoutPanel(
      document,
      "c-1",
      () => null,
      () => undefined,
      store,
    );
    panel.show(loadout(), "zh-CN");
    expect(folded()).toBe("false");
    document.querySelector<HTMLButtonElement>(".winer-head")?.click();
    // Another champion in the same champ select, and the panel drawn again: still folded.
    panel.show(loadout({ championId: 22, revision: 5 }), "zh-CN");
    expect(folded()).toBe("true");
    panel.hide();
    panel.show(loadout({ championId: 22, revision: 6 }), "zh-CN");
    expect(folded()).toBe("true");
    // The next champ select: unfolded, whether the panel was taken away in between or not.
    panel.show(loadout({ gameId: 10, revision: 7 }), "zh-CN");
    expect(folded()).toBe("false");
    expect(
      document.querySelector(".winer-head")?.getAttribute("aria-expanded"),
      "said to a screen reader too",
    ).toBe("true");
    panel.hide();
    panel.show(loadout({ gameId: 11 }), "zh-CN");
    expect(folded()).toBe("false");
    // Folded, then unfolded: nothing is kept.
    document.querySelector<HTMLButtonElement>(".winer-head")?.click();
    expect(store.values.get(COLLAPSED_KEY)).toBe(11);
    document.querySelector<HTMLButtonElement>(".winer-head")?.click();
    expect(store.values.get(COLLAPSED_KEY)).toBe(false);
    panel.hide();

    // What an older version kept folds nothing.
    store.values.set(COLLAPSED_KEY, true);
    panel.show(loadout(), "zh-CN");
    expect(folded()).toBe("false");
    // Champ select over: the fold kept for it goes, written once.
    document.querySelector<HTMLButtonElement>(".winer-head")?.click();
    panel.hide();
    const set = vi.spyOn(store, "set");
    panel.endFold();
    panel.endFold();
    expect(set).toHaveBeenCalledTimes(1);
    expect(store.values.get(COLLAPSED_KEY)).toBe(false);
    panel.show(loadout(), "zh-CN");
    expect(folded(), "the same game id again, after champ select ended").toBe("false");
  });

  it("starts folded in every champ select while 每次选人自动展开 is off, an unfold lasting its own", () => {
    const store = memoryStore();
    const folded = () => document.querySelector<HTMLElement>(".winer-panel")?.dataset.collapsed;
    const head = () => document.querySelector<HTMLButtonElement>(".winer-head");
    const panel = new LoadoutPanel(
      document,
      "c-1",
      () => null,
      () => undefined,
      store,
    );
    panel.show(loadout(), "zh-CN", false);
    expect(folded()).toBe("true");
    expect(head()?.getAttribute("aria-expanded"), "said to a screen reader too").toBe("false");
    head()?.click();
    expect(folded()).toBe("false");
    // Unfolded in game 9: so it stays across a reload of the page, and in the other context.
    panel.hide();
    const again = new LoadoutPanel(
      document,
      "c-2",
      () => null,
      () => undefined,
      store,
    );
    again.show(loadout({ revision: 5 }), "zh-CN", false);
    expect(folded()).toBe("false");
    // The next champ select starts folded again.
    again.show(loadout({ gameId: 10, revision: 6 }), "zh-CN", false);
    expect(folded()).toBe("true");
    // Unfolded, then folded: it reads as the start does.
    head()?.click();
    head()?.click();
    again.hide();
    panel.show(loadout({ gameId: 10, revision: 7 }), "zh-CN", false);
    expect(folded()).toBe("true");
    // Champ select over: what was kept for it goes, and the same game id starts folded.
    head()?.click();
    panel.hide();
    panel.endFold();
    panel.show(loadout({ gameId: 10, revision: 8 }), "zh-CN", false);
    expect(folded()).toBe("true");
    panel.hide();

    // A fold or an unfold lasts its champ select whichever the switch says when the page reloads.
    const both = memoryStore();
    const first = new LoadoutPanel(
      document,
      "c-1",
      () => null,
      () => undefined,
      both,
    );
    first.show(loadout(), "zh-CN", true);
    head()?.click();
    first.hide();
    first.show(loadout(), "zh-CN", false);
    expect(folded(), "folded with the switch on, then switched off").toBe("true");
    head()?.click();
    first.hide();
    first.show(loadout(), "zh-CN", true);
    expect(folded(), "unfolded since").toBe("false");
    first.hide();

    // Switched while the panel shows: it follows, unless the player folded or unfolded it here.
    const third = new LoadoutPanel(
      document,
      "c-1",
      () => null,
      () => undefined,
      memoryStore(),
    );
    third.show(loadout(), "zh-CN", true);
    third.show(loadout({ revision: 5 }), "zh-CN", false);
    expect(folded(), "switched off in winer's window").toBe("true");
    expect(head()?.getAttribute("aria-expanded")).toBe("false");
    head()?.click();
    third.show(loadout({ revision: 6 }), "zh-CN", true);
    third.show(loadout({ revision: 7 }), "zh-CN", false);
    expect(folded(), "unfolded by the player: so it stays").toBe("false");
  });

  it("hands a click Pengu's root took over one of its buttons to that button", () => {
    const requests: unknown[] = [];
    const panel = new LoadoutPanel(
      document,
      "c-1",
      (_target, action) => requests.push(action),
      () => undefined,
      memoryStore(),
    );
    panel.show(loadout(), "zh-CN");
    const overlay = document.createElement("div");
    overlay.id = "pengu-root";
    document.body.append(overlay);
    const save = document.querySelector('[data-action="saveMine"]') as Element;
    Object.defineProperty(document, "elementsFromPoint", {
      configurable: true,
      value: () => [overlay, save, document.body],
    });
    const stop = interceptPlayerClicks(document, () => false);
    overlay.dispatchEvent(new MouseEvent("click", { bubbles: true, clientX: 10, clientY: 10 }));
    stop();
    Reflect.deleteProperty(document, "elementsFromPoint");
    expect(requests).toEqual([{ kind: "saveMine" }]);
  });
});

describe("the runes panel in the controller", () => {
  const settings = (loadoutPanel: boolean) =>
    ({
      general: { language: "zh-CN" },
      plugin: {
        teamPanel: false,
        benchNoCooldown: false,
        hidePromotions: false,
        friendStatus: false,
        lobbyPanel: false,
        historyInClient: false,
        loadoutPanel,
      },
    }) as unknown as Settings;
  const snapshot = (phase: Snapshot["phase"], view: LoadoutView | undefined): Snapshot => ({
    rev: 1,
    connection: { status: "connected", port: 1, platformId: "HN1" },
    me: null,
    phase,
    champSelect: {
      gameId: 9,
      queueId: 2400,
      timer: { phase: "BAN_PICK", endsAt: 0, totalMs: 0 },
      myTeam: [],
      theirTeam: [],
      myBans: [],
      theirBans: [],
      benchEnabled: true,
      bench: [],
      rerollsRemaining: 0,
      callout: [],
      side: null,
      recommendations: [],
      loadout: view,
      marked: [],
    },
    game: null,
    friends: null,
    lobby: null,
    wegame: null,
  });
  const panel = () => document.querySelector(`.winer-panel[data-winer-panel="${LOADOUT_PANEL}"]`);

  it("applies the new look without replacing a folded panel or losing its focus", () => {
    const controller = new Controller(document);
    const previous = settings(true);
    controller.state.hello(snapshot("ChampSelect", loadout()), previous);
    controller.render();
    const head = panel()?.querySelector<HTMLButtonElement>(".winer-head");
    head?.click();
    head?.focus();
    const appearance: Settings["appearance"] = {
      theme: "moon",
      clientTheme: "neon",
      cover: "auto",
      accent: "teal",
      fontSize: 13,
      density: "comfortable",
      reduceMotion: false,
    };
    controller.state.event({ type: "settings", data: { ...previous, appearance } });
    controller.render();
    expect(document.documentElement.dataset.winerTheme).toBe("neon");
    expect(document.activeElement).toBe(head);
    expect(head?.getAttribute("aria-expanded")).toBe("false");
    expect(panel()?.getAttribute("data-collapsed")).toBe("true");
    controller.state.event({
      type: "settings",
      data: { ...previous, appearance, general: { ...previous.general, language: "en" } },
    });
    controller.render();
    expect(head?.textContent).toContain("Runes and spells");
    expect(document.activeElement).toBe(head);
    expect(head?.getAttribute("aria-expanded")).toBe("false");
    controller.loadout.hide();
  });

  it("draws it in champ select while its option is on and the view has runes, and only then", () => {
    const controller = new Controller(document);
    controller.state.hello(snapshot("ChampSelect", loadout()), settings(true));
    controller.render();
    expect(panel()).not.toBeNull();
    controller.state.hello(snapshot("ChampSelect", loadout()), settings(false));
    controller.render();
    expect(panel(), "switched off").toBeNull();
    controller.state.hello(snapshot("ChampSelect", undefined), settings(true));
    controller.render();
    expect(panel(), "Arena, or no champion yet").toBeNull();
    controller.state.hello(snapshot("InProgress", loadout()), settings(true));
    controller.render();
    expect(panel(), "the game started").toBeNull();
  });

  it("takes away a runes panel the page's other context left once there is nothing to show", () => {
    const controller = new Controller(document);
    const left = document.createElement("section");
    left.className = "winer-panel";
    left.dataset.winerPanel = LOADOUT_PANEL;
    left.dataset.winerContext = "the-other-context";
    document.body.append(left);
    controller.state.hello(snapshot("Lobby", undefined), settings(true));
    controller.render();
    expect(panel()).toBeNull();
  });

  it("keeps the runes panel clear of the team panel on the same edge", () => {
    const controller = new Controller(document);
    const both = settings(true);
    both.plugin.teamPanel = true;
    // No party rows on this page: the team panel shows at the top right.
    controller.state.hello(snapshot("ChampSelect", loadout()), both);
    controller.render();
    const root = document.documentElement;
    expect(root.dataset.winerTeamPanel).toBe("true");
    expect(root.style.getPropertyValue("--winer-team-bottom")).toBe("0px");
    controller.state.hello(snapshot("Lobby", undefined), both);
    controller.render();
    expect(root.dataset.winerTeamPanel).toBeUndefined();
    expect(root.style.getPropertyValue("--winer-team-bottom")).toBe("");
  });

  it("starts the panel folded while 每次选人自动展开 is off, unfolded while it is on", () => {
    const controller = new Controller(document);
    const closed = settings(true);
    closed.plugin.loadoutPanelOpen = false;
    controller.state.hello(snapshot("ChampSelect", loadout()), closed);
    controller.render();
    expect(panel()?.getAttribute("data-collapsed")).toBe("true");
    controller.loadout.hide();
    controller.state.hello(snapshot("ChampSelect", loadout()), settings(true));
    controller.render();
    expect(panel()?.getAttribute("data-collapsed"), "a file from before the switch").toBe("false");
  });

  it("ends the panel's fold once champ select is over, and not before", () => {
    const controller = new Controller(document);
    const ended = vi.spyOn(controller.loadout, "endFold");
    controller.state.hello(snapshot("ChampSelect", loadout()), settings(true));
    controller.render();
    controller.state.hello(snapshot("ChampSelect", undefined), settings(true));
    controller.render();
    expect(ended, "in champ select with no champion in hand yet").not.toHaveBeenCalled();
    controller.state.hello(snapshot("InProgress", loadout()), settings(true));
    controller.render();
    expect(ended).toHaveBeenCalled();
  });

  it("asks winer only from the context that draws", () => {
    const controller = new Controller(document);
    const sent = vi.spyOn(controller.bridge, "loadout").mockReturnValue(1);
    controller.state.hello(snapshot("ChampSelect", loadout()), settings(true));
    controller.render();
    clickAction(panel(), "saveMine");
    expect(sent).toHaveBeenCalledWith(
      { gameId: 9, championId: 103, revision: 4 },
      { kind: "saveMine" },
    );
    // Another context took the drawing role meanwhile: this one asks nothing.
    document.documentElement.dataset.winerOwner = "someone-else";
    controller.loadout.answer({ type: "loadoutResult", requestId: 1, done: null, error: null });
    controller.loadout.show(loadout({ revision: 5 }), "zh-CN");
    clickAction(panel(), "saveMine");
    expect(sent).toHaveBeenCalledTimes(1);
  });
});
