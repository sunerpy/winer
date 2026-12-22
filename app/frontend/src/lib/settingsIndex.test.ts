// The settings registry and its search: every entry well formed, where a jump lands when its row
// is not drawn, and what a query finds in which order.
import type { Settings } from "@winer/shared";
import { describe, expect, it } from "vitest";

import { DEFAULT_SETTINGS } from "./demo";
import { translate } from "./i18n";
import { en } from "./i18n/en";
import { zhCN } from "./i18n/zh-CN";
import {
  SETTINGS,
  type SettingId,
  countsByPage,
  isSettingId,
  landingOf,
  pathOf,
  settingEntry,
  valueOf,
} from "./settingsIndex";
import { RANK, byPage, searchSettings } from "./settingsSearch";

const zh = (key: Parameters<typeof translate>[1], params?: Record<string, string | number>) =>
  translate("zh-CN", key, params);
const english = (key: Parameters<typeof translate>[1], params?: Record<string, string | number>) =>
  translate("en", key, params);

function settingsWith(change: (settings: Settings) => Settings): Settings {
  return change(structuredClone(DEFAULT_SETTINGS));
}

describe("settings registry", () => {
  it("names every row once, each parent another row, and every page's count", () => {
    const ids = SETTINGS.map((entry) => entry.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const entry of SETTINGS) {
      if (entry.parent !== undefined) {
        expect(isSettingId(entry.parent), `${entry.id}'s parent`).toBe(true);
        expect(entry.parent).not.toBe(entry.id);
      }
      // A row that may be missing says why a jump landed above it.
      if (entry.shown || entry.parent) expect(entry.when, entry.id).toBeDefined();
    }
    // Each feature's settings on its page: 5 on 对局, 4 on 战绩, 46 on 自动化, 9 on 工具, 10 on
    // 客户端增强, 19 on 快捷喊话, 4 on 玩家标记; 18 in the dialog (外观 7, 通用 4, 评级 3, 关于 4).
    expect(Object.fromEntries(countsByPage())).toEqual({
      live: 5,
      history: 4,
      automation: 46,
      tools: 9,
      plugin: 10,
      comeback: 19,
      marks: 4,
      settings: 18,
    });
  });

  it("finds the download source in About and shows the selected source", () => {
    for (const query of ["下载源", "Cloudflare", "GitHub"]) {
      expect(searchSettings(query, zh).map((hit) => hit.entry.id)).toContain("about.updateSource");
    }
    expect(pathOf("about.updateSource", zh)).toEqual(["设置", "关于", "下载源"]);
    expect(valueOf("about.updateSource", DEFAULT_SETTINGS, zh)).toEqual({
      kind: "text",
      text: "自动（Cloudflare 优先）",
    });
    const manual = settingsWith((value) => ({
      ...value,
      general: { ...value.general, updateSource: "github" },
    }));
    expect(valueOf("about.updateSource", manual, english)).toEqual({
      kind: "text",
      text: "GitHub",
    });
  });

  it("finds the cover and client theme and describes their respective stored choices", () => {
    const settings = settingsWith((value) => ({
      ...value,
      appearance: { ...value.appearance, theme: "mist", clientTheme: "arcade", cover: "classic" },
    }));
    expect(searchSettings("封面", zh).map((hit) => hit.entry.id)).toContain("appearance.cover");
    expect(searchSettings("Client theme", english).map((hit) => hit.entry.id)).toContain(
      "appearance.clientTheme",
    );
    expect(valueOf("appearance.cover", settings, zh)).toEqual({ kind: "text", text: "经典阿狸" });
    expect(valueOf("appearance.clientTheme", settings, zh)).toEqual({ kind: "text", text: "街机" });
    expect(valueOf("appearance.clientTheme", DEFAULT_SETTINGS, zh)).toEqual({
      kind: "text",
      text: "跟随桌面",
    });
  });

  it("says of 战绩 › 更多's four rows that they show with a history to see", () => {
    for (const id of [
      "history.hideCustom",
      "general.share.ownName",
      "general.share.otherNames",
      "general.share.card",
    ] as const) {
      expect(settingEntry(id).place, id).toEqual({ page: "history" });
      expect(settingEntry(id).when?.(zh), id).toBe(zhCN["search.whenHistory"]);
    }
  });

  it("puts 赛后战报 on 对局, under 对局详情, its time drawn while its switch is on", () => {
    expect(pathOf("general.postGame", zh)).toEqual(["对局", "赛后战报", "每局结束后弹出赛后战报"]);
    expect(pathOf("general.postGameHide", zh)).toEqual(["对局", "赛后战报", "自动收起"]);
    expect(settingEntry("general.postGame").synonyms).toBe("search.syn.postGameReport");
    const off = settingsWith((value) => ({
      ...value,
      general: { ...value.general, postGame: { ...value.general.postGame, enabled: false } },
    }));
    expect(landingOf("general.postGameHide", off)).toEqual(["general.postGame"]);
    expect(landingOf("general.postGameHide", DEFAULT_SETTINGS)[0]).toBe("general.postGameHide");
    expect(settingEntry("general.postGameHide").when?.(zh)).toBe(
      "打开「每局结束后弹出赛后战报」后才显示",
    );
    expect(valueOf("general.postGame", DEFAULT_SETTINGS, zh)).toEqual({ kind: "switch", on: true });
    expect(valueOf("general.postGameHide", DEFAULT_SETTINGS, zh)).toEqual({
      kind: "text",
      text: "15 秒",
    });
    // Found by the words people use for it.
    expect(searchSettings("右下角", zh).map((hit) => hit.entry.id)).toContain("general.postGame");
    expect(searchSettings("popup", english).map((hit) => hit.entry.id)).toContain(
      "general.postGame",
    );
  });

  it("gives every synonym list in both languages, never empty", () => {
    for (const entry of SETTINGS) {
      if (!entry.synonyms) continue;
      expect(zhCN[entry.synonyms].trim(), entry.id).not.toBe("");
      expect(en[entry.synonyms].trim(), entry.id).not.toBe("");
    }
  });

  it("says where a row lives in the window's own words", () => {
    expect(pathOf("automation.bench", zh)).toEqual(["自动化", "备选席", "自动换心愿英雄"]);
    expect(pathOf("comeback.trade.onAsk", zh)).toEqual([
      "快捷喊话",
      "选人快捷语",
      "交换英雄",
      "发起交换时自动发送",
    ]);
    expect(pathOf("general.riftSource", zh, { row: false })).toEqual([
      "自动化",
      "配装推荐",
      "数据源",
    ]);
    // A section named as its row says it once: 配装推荐's switch, WeGame's.
    expect(pathOf("general.builds", zh)).toEqual(["自动化", "配装推荐"]);
    expect(pathOf("experimental.wegame", zh)).toEqual(["对局", "WeGame 生涯数据"]);
    expect(pathOf("general.detailsHotkey", zh)).toEqual(["对局", "对局详情", "对局详情快捷键"]);
    expect(pathOf("general.share.card", zh)).toEqual([
      "战绩",
      "更多",
      "分享图",
      "分享这一局默认卡片",
    ]);
    expect(pathOf("plugin.benchNoCooldown", zh)).toEqual([
      "自动化",
      "备选席",
      "在客户端里点换",
      "在客户端里随时点换备选席英雄",
    ]);
    // A section named as its row says it once.
    expect(pathOf("tools.rankDisguise", zh)).toEqual(["工具", "段位伪装"]);
    expect(pathOf("automation.bench", english)).toEqual([
      "Automation",
      en["auto.section.bench"],
      en["auto.bench"],
    ]);
  });

  it("reads each row's current value from the settings", () => {
    const settings = settingsWith((value) => ({
      ...value,
      automation: { ...value.automation, bench: { enabled: true, champions: [1, 2, 3] } },
      comeback: { ...value.comeback, hotkey: "Ctrl+Shift+Digit1" },
    }));
    expect(valueOf("automation.bench", settings, zh)).toEqual({ kind: "switch", on: true });
    expect(valueOf("automation.bench.champions", settings, zh)).toEqual({ kind: "count", n: 3 });
    expect(valueOf("comeback.hotkey", settings, zh)).toEqual({
      kind: "hotkey",
      combo: "Ctrl+Shift+Digit1",
    });
    expect(valueOf("comeback.allHotkey", settings, zh)).toEqual({ kind: "hotkey", combo: null });
    expect(valueOf("automation.accept.delay", settings, zh)).toEqual({
      kind: "text",
      text: "1.5 秒",
    });
    expect(valueOf("automation.accept.modes", settings, zh)).toEqual({
      kind: "text",
      text: "全部模式",
    });
    expect(valueOf("action.clearCache", settings, zh)).toBeNull();
  });

  it("lands on the parent row while the row itself is not drawn", () => {
    const off = settingsWith((value) => ({
      ...value,
      automation: { ...value.automation, callout: { ...value.automation.callout, delay: false } },
    }));
    const on = settingsWith((value) => ({
      ...value,
      automation: { ...value.automation, callout: { ...value.automation.callout, delay: true } },
    }));
    expect(landingOf("automation.callout.delayMs", off)).toEqual(["automation.callout.delay"]);
    expect(landingOf("automation.callout.delayMs", on)).toEqual([
      "automation.callout.delayMs",
      "automation.callout.delay",
    ]);
    // A row the client's answer decides is looked for first, its parent kept as the fallback.
    expect(landingOf("tools.presence.mobileMessage", on)).toEqual([
      "tools.presence.mobileMessage",
      "tools.presence",
    ]);
    const custom = settingsWith((value) => ({
      ...value,
      automation: {
        ...value.automation,
        callout: { ...value.automation.callout, tiers: "custom" },
      },
    }));
    expect(landingOf("rating.customTiers", custom)[0]).toBe("rating.customTiers");
    expect(landingOf("rating.customTiers", on)).toEqual(["rating.scheme"]);
    expect(settingEntry("rating.customTiers").when?.(zh)).toBe(
      "「评级方案」选了「自定义」时才显示",
    );
    expect(landingOf("general.builds", on)).toEqual(["general.builds"]);
  });
});

describe("settings search", () => {
  const ids = (query: string, t = zh) => searchSettings(query, t).map((hit) => hit.entry.id);

  it("finds the three in-game callout templates by their shared hint and expanded help", () => {
    const rows = [
      "automation.callout.watch",
      "automation.callout.target",
      "automation.callout.ally",
    ];
    for (const [t, hint, details] of [
      [zh, "游戏里按英雄称呼每个人", "读不到英雄时改用名称"],
      [english, "two enemies at most", "Where the champion is not known"],
    ] as const) {
      for (const query of [hint, details]) {
        expect(ids(query, t), query).toEqual(expect.arrayContaining(rows));
      }
    }
  });

  it("ranks the label's start, then the label, its words, a synonym, the section, the help", () => {
    const hits = searchSettings("换英雄", zh);
    const rank = (id: SettingId) => hits.find((hit) => hit.entry.id === id)?.rank;
    expect(rank("automation.bench")).toBe(RANK.labelWords);
    expect(rank("plugin.benchNoCooldown")).toBe(RANK.labelWords);
    expect(rank("automation.bench.champions")).toBe(RANK.synonym);
    expect(rank("comeback.trade.onAsk")).toBe(RANK.section);
    expect(rank("comeback.phraseHotkey")).toBe(RANK.section);
    expect(hits.map((hit) => hit.rank)).toEqual(hits.map((hit) => hit.rank).sort((a, b) => b - a));
    // The characters it matched, for the accent.
    const bench = hits.find((hit) => hit.entry.id === "automation.bench");
    expect(bench?.labelRanges).toEqual([
      { start: 2, end: 3 },
      { start: 5, end: 7 },
    ]);
    const trade = hits.find((hit) => hit.entry.id === "comeback.trade.onAsk");
    expect(trade?.path.slice(trade.pathRanges[0]?.start, trade.pathRanges[0]?.end)).toBe("换英雄");

    expect(searchSettings("自动接受", zh)[0]).toMatchObject({
      rank: RANK.labelStart,
      label: "自动接受对局",
    });
    expect(searchSettings("接受对局", zh)[0]?.rank).toBe(RANK.label);
    // Help text comes last.
    expect(searchSettings("登录状态和正在进行", zh).map((hit) => [hit.entry.id, hit.rank])).toEqual(
      [["action.restartUi", RANK.help]],
    );
  });

  it("finds a setting by the words people use for it", () => {
    expect(ids("秒接")).toContain("automation.accept");
    expect(ids("托盘")).toContain("general.closeToTray");
    expect(ids("隐身")).toContain("tools.presence");
    expect(ids("骂人")).toEqual(expect.arrayContaining(["comeback.lines", "comeback.library.use"]));
    expect(ids("刷屏")).toContain("comeback.spacing");
    expect(ids("天赋")).toContain("automation.loadout");
    expect(ids("tray", english)).toContain("general.closeToTray");
    expect(ids("invisible", english)).toContain("tools.presence");
    // Actions too, tagged as such by their kind.
    expect(ids("清理缓存")[0]).toBe("action.clearCache");
    expect(settingEntry("action.clearCache").kind).toBe("action");
  });

  it("finds 设置 › 关于 › 公众号 by the words people use, an action and not a setting", () => {
    for (const query of ["公众号", "微信", "关注", "二维码", "FirLab"])
      expect(ids(query), query).toContain("action.wechat");
    for (const query of ["wechat", "official account", "qr", "firlab"])
      expect(ids(query, english), query).toContain("action.wechat");
    expect(settingEntry("action.wechat").kind).toBe("action");
    expect(pathOf("action.wechat", zh)).toEqual(["设置", "关于", "公众号"]);
    expect(valueOf("action.wechat", DEFAULT_SETTINGS, zh), "nothing to set").toBeNull();
  });

  it("finds nothing for an empty query, a page's own name alone, or a word it does not hold", () => {
    expect(searchSettings("   ", zh)).toEqual([]);
    expect(ids("不存在的设置")).toEqual([]);
    // 自动化 is the page of 46 rows: its name alone finds none of them by their section.
    expect(searchSettings("自动化", zh).filter((hit) => hit.rank === RANK.section)).toEqual([]);
  });

  it("groups the results by page, the page of the best result first", () => {
    const groups = byPage(searchSettings("换英雄", zh));
    // Both of the bench's switches on 自动化 › 备选席, the wishlist's first.
    expect(groups.map((group) => group.page)).toEqual(["automation", "comeback"]);
    expect(groups[0]?.matches.slice(0, 2).map((hit) => hit.entry.id)).toEqual([
      "automation.bench",
      "plugin.benchNoCooldown",
    ]);
    expect(groups[0]?.matches[0]?.entry.id).toBe("automation.bench");
  });
});
