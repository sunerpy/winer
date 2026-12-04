import type { AugmentInfo, AugmentOption, Build, LoadoutDone, NoticeKind } from "@winer/shared";
import { describe, expect, it } from "vitest";

import { demoBuild } from "../../lib/demoLoadout";
import { translate } from "../../lib/i18n";
import { isFailure, noticeText } from "../../shell/notices";
import {
  augmentGroups,
  availableTabs,
  defaultTab,
  hasNumbers,
  listParts,
  mineHints,
  rate,
  rateTone,
  restoredText,
  setupHolds,
  setupItems,
  sourceOff,
  tabsOf,
} from "./builds";

const BUILDS = {
  enabled: true,
  riftSource: "tencent",
  aramSource: "opGg",
  arenaSource: "opGg",
  hextechFallback: true,
  recommend: true,
} as const;

const SETTINGS = { builds: BUILDS } as Parameters<typeof demoBuild>[3];

const augment = (id: number, rarity: AugmentOption["rarity"]): AugmentOption => ({
  id,
  rarity,
  tier: null,
  rates: { pick: 0.1, win: 0.5, games: null, placement: null, first: null },
});

describe("build panel", () => {
  it("offers the sections a mode has and keeps only those its build has numbers for", () => {
    expect(tabsOf("ranked")).toEqual(["items", "runes", "spells", "skills", "matchups"]);
    expect(tabsOf("hextech")).toEqual(["items", "runes", "spells", "skills", "augments"]);
    expect(tabsOf("aram")).not.toContain("matchups");
    expect(hasNumbers("other")).toBe(false);

    // A switched-off source takes only its own mode's numbers away.
    expect(sourceOff("aram", BUILDS)).toBe(false);
    expect(sourceOff("aram", { ...BUILDS, aramSource: "off" })).toBe(true);
    expect(sourceOff("arena", { ...BUILDS, aramSource: "off" })).toBe(false);
    expect(sourceOff("arena", { ...BUILDS, arenaSource: "off" })).toBe(true);
    expect(sourceOff("hextech", { ...BUILDS, aramSource: "off", hextechFallback: false })).toBe(
      false,
    );
    expect(() =>
      demoBuild(103, "aram", null, { builds: { ...BUILDS, aramSource: "off" } } as typeof SETTINGS),
    ).toThrow();

    // Tencent's Hextech numbers have no runes or spells: no empty sections that look like data.
    const hextech = demoBuild(103, "hextech", null, SETTINGS);
    expect(availableTabs(hextech)).toEqual(["items", "skills", "augments"]);
    expect(defaultTab(availableTabs(hextech), "hextech", true)).toBe("augments");
    expect(defaultTab(availableTabs(hextech), "hextech", false)).toBe("items");
    const rift: Build = { ...demoBuild(103, "ranked", "middle", SETTINGS), runes: [] };
    expect(availableTabs(rift)).toEqual(["items", "spells", "skills", "matchups"]);
    expect(defaultTab([], "ranked", false)).toBe("items");
  });

  it("reads rates as percentages with one decimal and colours only the clear ones", () => {
    expect(rate(0.4718)).toBe("47.2%");
    expect(rate(null)).toBe("—");
    expect(rateTone(0.53)).toBe("text-win");
    expect(rateTone(0.5)).toBe("text-fg");
    expect(rateTone(0.47)).toBe("text-loss");
  });

  it("groups augments by the client's rarity, prismatic first, each in the build's order", () => {
    const catalog = new Map<number, AugmentInfo>([
      [1, { id: 1, name: "升级：无尽之刃", icon: "", rarity: "gold" }],
      [2, { id: 2, name: "连拨击锤", icon: "", rarity: "prismatic" }],
      [3, { id: 3, name: "大力", icon: "", rarity: "silver" }],
      [4, { id: 4, name: "易损", icon: "", rarity: "gold" }],
    ]);
    const augments = [augment(1, "gold"), augment(2, "prismatic"), augment(3, "silver")];
    augments.push(augment(4, "gold"));
    const groups = augmentGroups(augments, catalog, "");
    expect(groups.map((group) => group.rarity)).toEqual(["prismatic", "gold", "silver"]);
    expect(groups[1]?.augments.map((option) => option.id)).toEqual([1, 4]);

    expect(augmentGroups(augments, catalog, " 无尽 ").flatMap((group) => group.augments)).toEqual([
      augments[0],
    ]);
    // A description matches too, where ARAM.GG's are on.
    const details = new Map([[3, "获得 10% 攻击力"]]);
    expect(augmentGroups(augments, catalog, "攻击力", details)).toEqual([
      { rarity: "silver", augments: [augments[2]] },
    ]);
    expect(augmentGroups(augments, catalog, "nothing")).toEqual([]);
  });

  it("says in the activity feed what was set up, from where, and why a half was not", () => {
    const zh = (kind: NoticeKind) =>
      noticeText(kind, (key, params) => translate("zh-CN", key, params), null);
    type Origin = "mine" | "recommended" | "client" | null;
    const applied = (
      runes: Origin,
      spells: Origin,
      noPage = false,
      kept: ("runes" | "spells")[] = [],
    ) => zh({ kind: "loadoutApplied", championId: 202, runes, spells, noPage, kept });
    expect(applied("recommended", "recommended")).toBe(
      "已为 #202 应用符文（推荐）和召唤师技能（推荐）",
    );
    expect(applied("recommended", "mine")).toBe(
      "已为 #202 应用符文（推荐）和召唤师技能（我的方案）",
    );
    expect(applied("client", null)).toBe("已为 #202 应用符文（客户端推荐）");
    expect(applied(null, "mine", true)).toBe(
      "已为 #202 应用召唤师技能（我的方案）；符文没有改动：没有空位放 winer 的符文页",
    );
    expect(applied(null, null, true)).toBe("#202 的符文没有改动：没有空位放 winer 的符文页");
    // Changed by the player before the lock as well as after it: said without "just".
    expect(applied("client", null, false, ["spells"])).toBe(
      "已为 #202 应用符文（客户端推荐）；召唤师技能是你自己改的，没有覆盖",
    );
    expect(applied(null, null, false, ["runes", "spells"])).toBe(
      "#202 的符文和召唤师技能是你自己改的，没有覆盖",
    );
    const en = noticeText(
      {
        kind: "loadoutApplied",
        championId: 202,
        runes: "mine",
        spells: "client",
        noPage: false,
        kept: [],
      },
      (key, params) => translate("en", key, params),
      null,
    );
    expect(en).toBe(
      "Set up runes (my setup) and summoner spells (the client's recommendation) for #202",
    );
    expect(zh({ kind: "itemSetWritten", championId: 202, origin: "recommended" })).toBe(
      "已为 #202 写入装备方案",
    );
    expect(zh({ kind: "itemSetWritten", championId: 202, origin: "mine" })).toBe(
      "已为 #202 写入我的方案里的出装",
    );
    expect(zh({ kind: "itemSetsFull" })).toBe(translate("zh-CN", "loadout.itemSetsFull"));
    expect(isFailure({ kind: "itemSetsFull" }), "drawn as a failure").toBe(true);
  });

  it("says plainly when what the player made themselves went back up", () => {
    type Origin = "mine" | "recommended" | "client" | "yours" | null;
    const notice = (runes: Origin, spells: Origin, kept: ("runes" | "spells")[] = []) =>
      ({ kind: "loadoutApplied", championId: 202, runes, spells, noPage: false, kept }) as const;
    const zh = (kind: NoticeKind) =>
      noticeText(kind, (key, params) => translate("zh-CN", key, params), null);
    expect(zh(notice("yours", "yours"))).toBe("已为 #202 换回你自己改的符文和召唤师技能");
    expect(zh(notice("mine", "yours"))).toBe(
      "已为 #202 应用符文（我的方案）；换回了你自己改的召唤师技能",
    );
    expect(zh(notice(null, "yours", ["runes"]))).toBe(
      "已为 #202 换回你自己改的召唤师技能；符文是你自己改的，没有覆盖",
    );
    const en = noticeText(
      notice("mine", "yours"),
      (key, params) => translate("en", key, params),
      null,
    );
    expect(en).toBe(
      "Set up runes (my setup) for #202; put back the summoner spells you changed yourself",
    );
  });

  it("says what back to recommended did with the item sets", () => {
    const zh = (done: Partial<LoadoutDone>) =>
      restoredText(
        {
          runes: "written",
          spells: true,
          itemSet: false,
          itemSetsFull: false,
          itemsLeft: null,
          ...done,
        },
        (key, params) => translate("zh-CN", key, params),
      );
    expect(zh({ itemSet: true })).toBe("已恢复推荐的符文、召唤师技能和出装");
    expect(zh({ itemsLeft: "buildsOff" })).toBe(
      "已恢复推荐的符文和召唤师技能；装备方案没有改动：配装推荐已关闭",
    );
    expect(zh({ itemsLeft: "noItemSets" })).toBe(
      "已恢复推荐的符文和召唤师技能；装备方案没有改动：这个模式不写入装备方案",
    );
    expect(zh({ itemsLeft: "noBuild" })).toBe(
      "已恢复推荐的符文和召唤师技能；装备方案没有改动：没有拿到推荐出装",
    );
    expect(zh({ itemSetsFull: true }), "the full list is said apart").toBe(
      "已恢复推荐的符文和召唤师技能",
    );
    // Only what went up is named: no runes in Hextech ARAM, nothing of an empty recommendation.
    expect(zh({ runes: null, itemSet: true })).toBe("已恢复推荐的召唤师技能和出装");
    expect(zh({ runes: null, itemsLeft: "buildsOff" })).toBe(
      "已恢复推荐的召唤师技能；装备方案没有改动：配装推荐已关闭",
    );
    expect(zh({ runes: null, spells: false, itemSet: true })).toBe("已恢复推荐的出装");
    expect(zh({ runes: null, spells: false, itemsLeft: "buildsOff" })).toBe(
      "已恢复推荐；装备方案没有改动：配装推荐已关闭",
    );
    expect(
      restoredText(
        { runes: null, spells: true, itemSet: true, itemSetsFull: false, itemsLeft: null },
        (key, params) => translate("en", key, params),
      ),
    ).toBe("Back to the recommended summoner spells and items");
  });

  it("names no runes in the setup buttons' hints where the game takes none", () => {
    const zh = (takesRunes: boolean) => {
      const hints = mineHints(takesRunes);
      return [translate("zh-CN", hints.save), translate("zh-CN", hints.restore)];
    };
    expect(zh(true)).toEqual([
      "把客户端里现在的符文页和召唤师技能存成这个英雄在这个模式的方案。出装取自这次选人里 winer 写入的装备方案；没写入过就保留方案里已有的出装，还没有出装的用推荐出装",
      "删掉这里显示的方案，换上推荐的符文和召唤师技能；打开了配装推荐时，同时写入推荐出装",
    ]);
    expect(zh(false), "Hextech ARAM").toEqual([
      "把客户端里现在的召唤师技能存成这个英雄在这个模式的方案。出装取自这次选人里 winer 写入的装备方案；没写入过就保留方案里已有的出装，还没有出装的用推荐出装",
      "删掉这里显示的方案，换上推荐的召唤师技能；打开了配装推荐时，同时写入推荐出装",
    ]);
  });

  it("names what a setup of the player's holds, its items included", () => {
    const zh = (key: Parameters<typeof translate>[1]) => translate("zh-CN", key);
    const en = (key: Parameters<typeof translate>[1]) => translate("en", key);
    const items = {
      blocks: [
        { name: "起始装备", items: [{ id: 1056, count: 1 }] },
        { name: "空", items: [] },
        { name: "核心装备", items: [{ id: 6655, count: 1 }] },
      ],
    };
    const page = { primaryStyle: 8100, subStyle: 8200, perks: [8112] };
    expect(setupItems(items)).toEqual([1056, 6655]);
    expect(setupItems(null)).toEqual([]);
    const all = setupHolds({ runes: page, spells: [4, 14], items, savedAt: 1 });
    expect(all).toEqual(["runes", "spells", "items"]);
    expect(listParts(all, zh)).toBe("符文、召唤师技能和出装");
    expect(listParts(all, en)).toBe("runes, summoner spells and items");
    const spells = setupHolds({ runes: null, spells: [4, 14], items: { blocks: [] }, savedAt: 1 });
    expect(spells, "a set without items holds none").toEqual(["spells"]);
    expect(listParts(spells, zh)).toBe("召唤师技能");
    expect(listParts(["runes", "items"], zh)).toBe("符文和出装");
  });
});
