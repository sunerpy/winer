// The judgement of what winer does on its own: which features are on, which need attention and
// why, what fixes them, and what the summary and the status bar count.
import type { HotkeyStatus, PluginStatus, Settings } from "@winer/shared";
import { describe, expect, it } from "vitest";

import {
  type Facts,
  activeFeatures,
  inEffect,
  inEffectRows,
  needingAttention,
  pluginFeaturesOn,
  working,
} from "./activeFeatures";
import { DEFAULT_SETTINGS } from "./demo";
import { translate } from "./i18n";
import type { NoticeEntry } from "./store";

const zh = (key: Parameters<typeof translate>[1], params?: Record<string, string | number>) =>
  translate("zh-CN", key, params);

/** Everything off and empty: the start every case switches on from. */
function quiet(): Settings {
  const settings = structuredClone(DEFAULT_SETTINGS);
  settings.automation.accept.enabled = false;
  settings.automation.pick.enabled = false;
  settings.automation.ban.enabled = false;
  settings.automation.bench.enabled = false;
  settings.automation.loadout = { applyMine: false, recommended: false };
  settings.automation.itemSets = false;
  settings.plugin.auto = false;
  settings.plugin.teamPanel = false;
  settings.plugin.benchNoCooldown = false;
  settings.plugin.friendStatus = false;
  settings.plugin.lobbyPanel = false;
  settings.plugin.historyInClient = false;
  settings.plugin.loadoutPanel = false;
  settings.general.hotkey = null;
  settings.general.augmentDetails = false;
  settings.general.autoUpdate = false;
  settings.general.postGame.enabled = false;
  settings.builds.enabled = false;
  return settings;
}

function facts(settings: Settings, more: Partial<Facts> = {}): Facts {
  return {
    settings,
    notices: [],
    elevated: true,
    hotkeys: null,
    plugin: null,
    connected: true,
    wegame: null,
    ...more,
  };
}

const judge = (input: Facts) => activeFeatures(input, zh);
const byKey = (input: Facts, key: string) => judge(input).find((feature) => feature.key === key);

describe("what winer does on its own", () => {
  it("lists nothing while nothing is on", () => {
    expect(inEffect(judge(facts(quiet())))).toEqual([]);
  });

  it("lists what is on, with its parameters, where it is set and its group", () => {
    const settings = quiet();
    settings.automation.accept.enabled = true;
    settings.automation.bench.enabled = true;
    settings.general.autoUpdate = true;
    const on = inEffect(judge(facts(settings)));
    expect(on.map((feature) => [feature.id, feature.group])).toEqual([
      ["automation.accept", "match"],
      ["automation.bench", "match"],
      ["about.autoUpdate", "network"],
    ]);
    expect(on[0]?.meta).toBe("等 1.5 秒 · 全部模式");
    expect(on[1]?.meta).toBe("心愿 3 个 · 全部模式");
    expect(on[2]?.host).toBe("download.firlab.app · GitHub");
    expect(needingAttention(on)).toEqual([]);
  });

  it("lists waiting for a wishlist champion as a manual suggestion", () => {
    const settings = quiet();
    settings.automation.bench = {
      ...settings.automation.bench,
      enabled: true,
      timing: "whenAvailable",
    };
    expect(byKey(facts(settings), "automation.bench")?.label).toBe("提示手动换心愿英雄");
  });

  it("says why an automation does nothing and where to fix it", () => {
    const settings = quiet();
    settings.automation.itemSets = true;
    settings.automation.bench = { ...settings.automation.bench, enabled: true, champions: [] };
    settings.automation.accept.enabled = true;
    settings.automation.scopes.accept = [];
    settings.automation.loadout = { applyMine: false, recommended: true };
    const features = judge(facts(settings));
    const blocked = features.filter((feature) => feature.on && feature.block);
    expect(
      blocked.map((feature) => [
        feature.id,
        feature.block?.reason.key,
        feature.block?.fix,
        feature.block?.setup,
      ]),
    ).toEqual([
      [
        "automation.accept",
        "active.block.noModes",
        { kind: "setting", target: "automation.accept.modes", verb: "set" },
        true,
      ],
      [
        "automation.loadout.recommended",
        "active.block.applyMineOff",
        { kind: "setting", target: "automation.loadout", verb: "open" },
        false,
      ],
      [
        "automation.itemSets",
        "active.block.buildsOff",
        { kind: "setting", target: "general.builds", verb: "open" },
        false,
      ],
      [
        "automation.bench",
        "active.block.noWishlist",
        { kind: "setting", target: "automation.bench.champions", verb: "add" },
        true,
      ],
    ]);
    // Only what another setting keeps from working needs attention; a rule's own empty list or
    // modes is said on its row alone.
    expect(needingAttention(features).map((feature) => feature.id)).toEqual([
      "automation.loadout.recommended",
      "automation.itemSets",
    ]);
  });

  it("needs nothing done for rules left unset, as an ARAM player leaves the pick and the ban", () => {
    const settings = quiet();
    const empty = { any: [], top: [], jungle: [], middle: [], bottom: [], utility: [] };
    settings.automation.pick = { ...settings.automation.pick, enabled: true, champions: empty };
    settings.automation.ban = { ...settings.automation.ban, enabled: true, champions: empty };
    const features = judge(facts(settings));
    expect(
      features
        .filter((feature) => feature.on)
        .map((feature) => [feature.id, feature.block?.reason.key, feature.block?.setup]),
    ).toEqual([
      ["automation.pick", "active.block.noChampions", true],
      ["automation.ban", "active.block.noChampions", true],
    ]);
    expect(needingAttention(features)).toEqual([]);
    expect(working(features)).toEqual([]);
  });

  it("asks for the restart where typing into a game needs the rights, and for the shortcut first", () => {
    const settings = quiet();
    settings.automation.callout.inGame = true;
    settings.comeback.inGame = true;
    settings.general.detailsHotkey = "Control+Backquote";
    const elevated = judge(facts(settings, { elevated: true }));
    const unsetHotkey = elevated.find((feature) => feature.id === "automation.callout.inGame");
    expect([unsetHotkey?.block?.reason.key, unsetHotkey?.block?.setup]).toEqual([
      "active.block.noCalloutHotkey",
      true,
    ]);
    // Its own shortcut not set yet: nothing else to fix.
    expect(needingAttention(elevated)).toEqual([]);
    settings.automation.callout.hotkey = "Control+Shift+KeyQ";
    const not = needingAttention(judge(facts(settings, { elevated: false })));
    expect(
      not.map((feature) => [feature.id, feature.block?.reason.key, feature.block?.fix]),
    ).toEqual([
      ["automation.callout.inGame", "active.block.notElevated", { kind: "relaunch" }],
      ["comeback.inGame", "active.block.notElevated", { kind: "relaunch" }],
      ["general.detailsHotkey", "active.block.detailsNotElevated", { kind: "relaunch" }],
    ]);
    // Not known yet: nothing is said.
    expect(needingAttention(judge(facts(settings, { elevated: null })))).toEqual([]);
  });

  it("holds the post-game shortcut against typing into the game off, leaves the rights to that switch; its sentences are its own setup", () => {
    const settings = quiet();
    settings.comeback.postGame.hotkey = "Control+Alt+KeyG";
    const postGame = (more: Partial<Facts> = {}) =>
      byKey(facts(settings, more), "comeback.postGame.hotkey");
    // No sentence yet: its own setup, said quietly, whatever else.
    expect(postGame()?.block).toEqual({
      reason: { key: "active.block.noPostGameLines" },
      fix: { kind: "setting", target: "comeback.postGame.lines", verb: "add" },
      setup: true,
    });
    expect(needingAttention(judge(facts(settings)))).toEqual([]);
    // Typed into the game alone: 在游戏里输入 off keeps it from sending anything.
    settings.comeback.postGame.lines = ["gg"];
    expect(postGame()?.block).toEqual({
      reason: { key: "active.block.postGameInGameOff" },
      fix: { kind: "setting", target: "comeback.inGame", verb: "open" },
      setup: false,
    });
    expect(needingAttention(judge(facts(settings))).map((feature) => feature.key)).toEqual([
      "comeback.postGame.hotkey",
    ]);
    // On, it needs the rights a game started from WeGame has, as the other typing does: said once,
    // by 在游戏里输入's own row, as for the random lines and the quick messages, not again by the
    // shortcut (one restart, one thing to fix).
    settings.comeback.inGame = true;
    expect(postGame({ elevated: false })?.block).toBeNull();
    expect(
      needingAttention(judge(facts(settings, { elevated: false }))).map((feature) => [
        feature.key,
        feature.block?.reason.key,
      ]),
    ).toEqual([["comeback.inGame", "active.block.notElevated"]]);
    expect(postGame({ elevated: true })?.block).toBeNull();
    expect(postGame({ elevated: null })?.block, "not known yet").toBeNull();
  });

  it("says a shortcut the system refused, and random lines with nothing to send", () => {
    const settings = quiet();
    settings.comeback.hotkey = "Control+Shift+Digit1";
    settings.general.hotkey = "Alt+Backquote";
    const slot = { shortcut: null, active: false, error: null };
    const hotkeys: HotkeyStatus = {
      shortcut: "Alt+Backquote",
      active: false,
      suspended: false,
      error: "taken",
      callout: slot,
      comeback: { shortcut: "Control+Shift+Digit1", active: true, error: null },
      comebackAll: slot,
      phrase: slot,
      messages: [],
      postGame: slot,
    };
    const features = judge(facts(settings, { hotkeys }));
    expect(byKey(facts(settings, { hotkeys }), "general.hotkey")?.block?.reason.key).toBe(
      "active.block.hotkeyRefused",
    );
    const random = features.find((feature) => feature.id === "comeback.hotkey");
    expect(random?.active).toBe(true);
    expect(random?.block).toEqual({
      reason: { key: "active.block.noLines" },
      fix: { kind: "setting", target: "comeback.lines", verb: "add" },
      setup: true,
    });
    expect(needingAttention(features).map((feature) => feature.id)).toEqual(["general.hotkey"]);
    settings.comeback.lines = ["gg"];
    expect(byKey(facts(settings, { hotkeys }), "comeback.hotkey")?.block).toBeNull();
  });

  it("says the in-client features do nothing while the loader is off or waits for the rights", () => {
    const settings = quiet();
    settings.plugin.teamPanel = true;
    settings.plugin.benchNoCooldown = true;
    const off = byKey(facts(settings), "plugin.features");
    expect(off?.on).toBe(true);
    expect(off?.block?.reason).toEqual({ key: "active.block.pluginOff", params: { n: 2 } });
    expect(off?.meta).toBe("队友面板，随时换备选席");

    settings.plugin.auto = true;
    expect(byKey(facts(settings), "plugin.features")?.on).toBe(false);
    const status = { active: false, needsElevation: true, connected: 0 } as PluginStatus;
    const waiting = byKey(facts(settings, { plugin: status }), "plugin.auto");
    expect(waiting?.block?.reason.key).toBe("plugin.loaderNeedsAdmin");
    expect(waiting?.block?.fix).toEqual({ kind: "setting", target: "plugin.auto", verb: "view" });
    const running = byKey(
      facts(settings, { plugin: { ...status, active: true, connected: 2 } as PluginStatus }),
      "plugin.auto",
    );
    expect(running?.block).toBeNull();
    expect(running?.status).toBe("已连接 2 个客户端页面");
  });

  it("reads the last result from this run's notices, and says when the client keeps refusing", () => {
    const settings = quiet();
    settings.automation.bench.enabled = true;
    settings.profile.presence.remember = true;
    const notice = (id: number, kind: NoticeEntry["kind"]): NoticeEntry => ({ id, at: id, kind });
    const notices = [
      notice(4, { kind: "presenceRefused" }),
      notice(3, { kind: "swapped", championId: 157 }),
      notice(2, { kind: "presenceRestored", availability: "away" }),
      notice(1, { kind: "swapped", championId: 99 }),
    ];
    const features = judge(facts(settings, { notices }));
    const bench = features.find((feature) => feature.id === "automation.bench");
    expect(bench?.last?.id).toBe(3);
    const presence = features.find((feature) => feature.id === "tools.presence.remember");
    expect(presence?.last?.id).toBe(4);
    expect(presence?.block?.reason.key).toBe("active.block.refused");
    // Put back since: fine again.
    const restored = [notice(5, { kind: "presenceRestored", availability: "away" }), ...notices];
    expect(
      byKey(facts(settings, { notices: restored }), "tools.presence.remember")?.block,
    ).toBeNull();
  });

  it("waits for the client while it is not connected, and says a WeGame login that lapsed", () => {
    const settings = quiet();
    settings.automation.accept.enabled = true;
    settings.experimental.wegame = true;
    const offline = judge(facts(settings, { connected: false, wegame: { state: "expired" } }));
    expect(offline.find((feature) => feature.id === "automation.accept")?.waiting).toBe(true);
    expect(offline.find((feature) => feature.id === "experimental.wegame")?.block?.reason.key).toBe(
      "wegame.status.expired",
    );
    expect(
      byKey(facts(settings, { wegame: { state: "loggedIn" } }), "experimental.wegame")?.block,
    ).toBeNull();
  });

  it("counts the marks' alert once someone is marked, and says quietly when no mark alerts", () => {
    const settings = quiet();
    // On by default, with no one marked (or the count not read yet) it does nothing to count.
    expect(byKey(facts(settings), "marks.alert")?.on).toBe(false);
    expect(byKey(facts(settings, { marks: 0 }), "marks.alert")?.on).toBe(false);
    const alert = byKey(facts(settings, { marks: 3 }), "marks.alert");
    expect(alert).toMatchObject({ on: true, group: "match", block: null });
    expect(alert?.meta).toBe("共 3 人 · 全部");
    expect(working(judge(facts(settings, { marks: 3 }))).map((feature) => feature.key)).toContain(
      "marks.alert",
    );
    const none = structuredClone(settings);
    none.marks.alertTags = { ace: false, reliable: false, weak: false, toxic: false, troll: false };
    const blocked = byKey(facts(none, { marks: 3 }), "marks.alert");
    expect(blocked?.block).toEqual({
      reason: { key: "marks.block.noTags", params: undefined },
      fix: { kind: "setting", target: "marks.alertTags", verb: "set" },
      setup: true,
    });
    // No mark chosen is the rule's own unfinished setup: neither in effect nor needing attention.
    const judged = judge(facts(none, { marks: 3 }));
    expect(needingAttention(judged).map((f) => f.key)).not.toContain("marks.alert");
    expect(working(judged).map((f) => f.key)).not.toContain("marks.alert");
    // Its row's switch turns it off.
    const toggled = alert?.toggle?.(settings, false);
    expect(toggled?.marks.alert).toBe(false);
  });

  it("lists 赛后战报 among what acts as a game ends, with the time it stays, switched from its row", () => {
    const settings = quiet();
    settings.general.postGame = { enabled: true, hideAfter: 30 };
    const report = byKey(facts(settings), "general.postGame");
    expect(report).toMatchObject({ id: "general.postGame", group: "match", on: true, block: null });
    expect(report?.label).toBe("每局结束后弹出赛后战报");
    expect(report?.meta).toBe("自动收起 30 秒");
    expect(working(judge(facts(settings))).map((feature) => feature.key)).toEqual([
      "general.postGame",
    ]);
    const off = report?.toggle?.(settings, false);
    expect(off?.general.postGame).toEqual({ enabled: false, hideAfter: 30 });
    expect(off?.general.detailsHotkey).toBe(settings.general.detailsHotkey);
    // Off, it is not in effect.
    expect(byKey(facts(quiet()), "general.postGame")?.on).toBe(false);
  });

  it("switches a feature off and back on from its row, leaving the rest", () => {
    const settings = quiet();
    settings.automation.accept.enabled = true;
    const accept = byKey(facts(settings), "automation.accept");
    const off = accept?.toggle?.(settings, false);
    expect(off?.automation.accept).toEqual({ ...settings.automation.accept, enabled: false });
    expect(off?.automation.pick).toEqual(settings.automation.pick);
    expect(byKey(facts(settings), "experimental.wegame")?.toggle).toBeUndefined();
  });

  it("offers no switch where its row's state is not one switch's", () => {
    const settings = quiet();
    // The recommendation without 我的方案: on is read from two switches.
    settings.automation.loadout = { applyMine: false, recommended: true };
    // Switched back on, the Tools page also keeps the status shown there.
    settings.profile.presence.remember = true;
    expect(byKey(facts(settings), "automation.loadout.recommended")?.toggle).toBeUndefined();
    expect(byKey(facts(settings), "tools.presence.remember")?.toggle).toBeUndefined();
  });

  it("does not hold ARAM's source switched off against the recommendation: the client's pages stand in", () => {
    const settings = quiet();
    settings.automation.loadout = { applyMine: true, recommended: true };
    settings.builds.aramSource = "off";
    expect(settings.automation.scopes.loadout).toContain("aram");
    expect(byKey(facts(settings), "automation.loadout")?.block).toBeNull();
  });

  it("counts the rows, not the shortcuts and online features beside them", () => {
    const settings = quiet();
    settings.automation.accept.enabled = true;
    settings.general.hotkey = "Alt+Backquote";
    settings.general.autoUpdate = true;
    settings.builds.enabled = true;
    const features = judge(facts(settings));
    expect(inEffectRows(features).map((feature) => feature.id)).toEqual(["automation.accept"]);
    // A fresh install's shortcut and online features alone count none.
    settings.automation.accept.enabled = false;
    expect(inEffectRows(judge(facts(settings)))).toEqual([]);
  });

  it("counts as in effect only what nothing keeps from working: a blocked one needs attention instead", () => {
    const settings = quiet();
    settings.automation.accept.enabled = true;
    settings.automation.pick.enabled = true;
    settings.automation.pick.champions = {
      any: [],
      top: [],
      jungle: [],
      middle: [],
      bottom: [],
      utility: [],
    };
    settings.automation.loadout = { applyMine: false, recommended: true };
    settings.plugin.teamPanel = true;
    const features = judge(facts(settings));
    expect(working(features).map((feature) => feature.key)).toEqual(["automation.accept"]);
    expect(needingAttention(features).map((feature) => feature.key)).toEqual([
      "automation.loadout.recommended",
      "plugin.features",
    ]);
    // Together with the rules whose own setup is unfinished (the empty pick list): everything
    // on, each once.
    const unset = inEffectRows(features).filter((feature) => feature.block?.setup);
    expect(unset.map((feature) => feature.key)).toEqual(["automation.pick"]);
    expect(working(features).length + needingAttention(features).length + unset.length).toBe(
      inEffectRows(features).length,
    );
    // A refused shortcut needs attention without being a row in effect.
    settings.general.hotkey = "Alt+Backquote";
    const slot = { shortcut: null, active: false, error: null };
    const refused = judge(
      facts(settings, {
        hotkeys: {
          shortcut: "Alt+Backquote",
          active: false,
          suspended: false,
          error: "taken",
          callout: slot,
          comeback: slot,
          comebackAll: slot,
          phrase: slot,
          messages: [],
          postGame: slot,
        },
      }),
    );
    expect(working(refused)).toHaveLength(1);
    expect(needingAttention(refused).map((feature) => feature.key)).toContain("general.hotkey");
  });

  it("counts the in-client features switched on, leaving out those another page holds", () => {
    const settings = quiet();
    settings.plugin.teamPanel = true;
    settings.plugin.benchNoCooldown = true;
    settings.plugin.lobbyPanel = true;
    expect(pluginFeaturesOn(settings.plugin).map(({ key }) => key)).toEqual([
      "teamPanel",
      "benchNoCooldown",
      "lobbyPanel",
    ]);
    // 客户端增强's own panel: the bench's click is set on 自动化 › 备选席.
    expect(
      pluginFeaturesOn(settings.plugin, { except: ["benchNoCooldown"] }).map(({ key }) => key),
    ).toEqual(["teamPanel", "lobbyPanel"]);
    // The judgement itself still counts every one of them.
    expect(byKey(facts(settings), "plugin.features")?.block?.reason.params).toEqual({ n: 3 });
    settings.plugin.teamPanel = false;
    settings.plugin.lobbyPanel = false;
    expect(pluginFeaturesOn(settings.plugin, { except: ["benchNoCooldown"] })).toEqual([]);
  });
});
