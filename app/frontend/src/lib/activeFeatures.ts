// What winer does on its own right now: every automation and in-client feature switched on, every
// shortcut set and everything that reaches the network, each with where it is set, this run's last
// result, and, where another setting keeps it from working, why and what fixes it. The overview's
// summary, the search's 需要处理 and 正在生效, and the lines on the rows
// themselves that say what keeps them from working all read this one judgement (the shell holds
// it for all of them, `ActiveFeaturesProvider`). Results come from the notices kept in memory (the
// last 30 of this run): nothing is written down.
import type { HotkeyStatus, PluginStatus, Settings, WegameStatus } from "@winer/shared";
import { tierLabel } from "@winer/shared";
import { type ReactNode, createContext, createElement, useContext, useMemo } from "react";

import { noticeSource, type NoticeFix } from "../shell/noticeSource";
import { type MessageKey, type Translate, useT } from "./i18n";
import { marksText, modesText, type SettingId } from "./settingsIndex";
import type { ScopedRule } from "./modes";
import { namedStatus } from "./presence";
import {
  type NoticeEntry,
  useHotkeyStatus,
  useLive,
  useMarksChanged,
  useNotices,
  usePluginStatus,
  useSettings,
  useStore,
} from "./store";
import { useAsync } from "./useAsync";

export type FeatureGroup = "match" | "game" | "client" | "hotkeys" | "network";

/** Why a feature that is on does nothing, in the window's words. */
export interface Reason {
  key: MessageKey;
  params?: Record<string, string | number>;
}

export interface FeatureBlock {
  reason: Reason;
  fix: NoticeFix;
  /** The feature's own setup is not finished (an empty list, no mode, no line, no shortcut): it
   *  does nothing and keeps nothing else from working. Its row says so quietly, and it is counted
   *  neither in effect nor among those needing attention: an ARAM player with 自动选择英雄 on and
   *  no champions listed has nothing to fix. */
  setup: boolean;
}

export interface Feature {
  /** Tells features apart (a quick message's shortcut is one each). */
  key: string;
  /** Where it is set: its switch's row. */
  id: SettingId;
  group: FeatureGroup;
  /** Its name, as its row says it. */
  label: string;
  on: boolean;
  /** Its parameters in a few words: modes, the wait, whom it sends to. */
  meta: string;
  /** Turns it on or off by its one switch; absent where that takes more than one. */
  toggle?: (settings: Settings, on: boolean) => Settings;
  /** Another setting keeps it from working. */
  block: FeatureBlock | null;
  /** The newest notice it made this run. */
  last: NoticeEntry | null;
  /** On, with nothing to act on until the client is connected. */
  waiting: boolean;
  /** A shortcut's combination. */
  combo?: string;
  /** A shortcut the system took (true), refused (with a block) or has said nothing about yet. */
  active?: boolean;
  /** Whom a network feature asks. */
  host?: string;
  /** A one-off line instead of the last result (the in-client pages connected). */
  status?: string;
}

/** What the judgement reads. `elevated` and `plugin` are `null` until known. */
export interface Facts {
  settings: Settings;
  notices: readonly NoticeEntry[];
  elevated: boolean | null;
  hotkeys: HotkeyStatus | null;
  plugin: PluginStatus | null;
  connected: boolean;
  wegame: WegameStatus | null;
  /** 玩家标记: how many players the user marked; unknown (and none) until read. */
  marks?: number | null;
}

const go = (target: SettingId, verb: "open" | "set" | "add" | "view"): NoticeFix => ({
  kind: "setting",
  target,
  verb,
});
const block = (key: MessageKey, fix: NoticeFix, params?: Reason["params"]): FeatureBlock => ({
  reason: { key, params },
  fix,
  setup: false,
});
/** A `block` of the feature's own unfinished setup (`FeatureBlock.setup`). */
const unset = (key: MessageKey, fix: NoticeFix, params?: Reason["params"]): FeatureBlock => ({
  ...block(key, fix, params),
  setup: true,
});

/** The newest notice whose source is one of `ids`. */
function lastOf(facts: Facts, ids: readonly string[]): NoticeEntry | null {
  return (
    facts.notices.find((notice) => {
      const source = noticeSource(notice.kind, facts.settings).source;
      return source !== null && ids.includes(source);
    }) ?? null
  );
}

/** The newest notice of the presence: winer putting it back, or the client refusing it. */
function presenceRefused(facts: Facts): boolean {
  const last = facts.notices.find(
    (notice) => notice.kind.kind === "presenceRestored" || notice.kind.kind === "presenceRefused",
  );
  return last?.kind.kind === "presenceRefused";
}

/** A switch the client's own pages read (`plugin.<key>`): nothing it does shows while the loader is
 *  off. */
export type PluginFeature =
  | "teamPanel"
  | "benchNoCooldown"
  | "friendStatus"
  | "lobbyPanel"
  | "historyInClient"
  | "loadoutPanel"
  | "hidePromotions";

const PLUGIN_FEATURES: readonly {
  key: PluginFeature;
  label: MessageKey;
  short: MessageKey;
}[] = [
  { key: "teamPanel", label: "plugin.teamPanel", short: "active.plugin.teamPanel" },
  { key: "benchNoCooldown", label: "plugin.benchNoCooldown", short: "active.plugin.bench" },
  { key: "friendStatus", label: "social.pluginFriends", short: "active.plugin.friends" },
  { key: "lobbyPanel", label: "social.pluginLobby", short: "active.plugin.lobby" },
  { key: "historyInClient", label: "overlay.historyInClient", short: "active.plugin.history" },
  { key: "loadoutPanel", label: "overlay.loadoutPanel", short: "active.plugin.loadout" },
  { key: "hidePromotions", label: "plugin.hidePromotions", short: "active.plugin.promotions" },
];

/** The in-client features switched on, but those in `except`: 客户端增强's own panel counts its
 *  rows, the bench's click lives on 自动化 › 备选席. */
export function pluginFeaturesOn(
  plugin: Settings["plugin"],
  { except = [] }: { except?: readonly PluginFeature[] } = {},
): (typeof PLUGIN_FEATURES)[number][] {
  return PLUGIN_FEATURES.filter(({ key }) => plugin[key] === true && !except.includes(key));
}

/** Whether `id` is the row of an in-client feature, which the loader's state keeps from working
 *  as it keeps the others (`plugin.features`). */
export function isPluginFeature(id: string): id is `plugin.${PluginFeature}` {
  return PLUGIN_FEATURES.some(({ key }) => id === `plugin.${key}`);
}

/** Every candidate, on or off, in the order 正在生效 lists them. */
export function activeFeatures(facts: Facts, t: Translate): Feature[] {
  const { settings, hotkeys } = facts;
  const automation = settings.automation;
  const notElevated = facts.elevated === false;
  const waiting = !facts.connected;
  const noModes = (rule: ScopedRule, id: SettingId) =>
    automation.scopes[rule].length === 0 ? unset("active.block.noModes", go(id, "set")) : null;
  const join = (...parts: (string | false | null | undefined)[]) =>
    parts.filter((part): part is string => Boolean(part)).join(" · ");
  const feature = (
    spec: Omit<Feature, "key" | "label" | "last" | "waiting" | "block" | "meta"> & {
      key?: string;
      label: MessageKey;
      meta?: string;
      block?: FeatureBlock | null;
      lastFrom?: readonly string[];
      waits?: boolean;
    },
  ): Feature => {
    const { lastFrom, waits = true, key, label, ...rest } = spec;
    return {
      ...rest,
      key: key ?? spec.id,
      label: t(label),
      meta: spec.meta ?? "",
      block: spec.block ?? null,
      last: lastOf(facts, lastFrom ?? [spec.id]),
      waiting: waits && waiting,
    };
  };
  const pool = (champions: Settings["automation"]["pick"]["champions"]) =>
    Object.values(champions).flat().length;

  const features: Feature[] = [];

  // 选人与对局
  features.push(
    feature({
      id: "automation.accept",
      group: "match",
      label: "auto.accept",
      on: automation.accept.enabled,
      meta: join(
        t("active.wait", { s: (automation.accept.delayMs / 1000).toFixed(1) }),
        modesText(settings, "accept", t),
      ),
      toggle: (value, enabled) => ({
        ...value,
        automation: { ...value.automation, accept: { ...value.automation.accept, enabled } },
      }),
      block: noModes("accept", "automation.accept.modes"),
    }),
    feature({
      id: "automation.pick",
      group: "match",
      label: "auto.pick",
      on: automation.pick.enabled,
      meta: join(
        t(automation.pick.lockIn ? "auto.lockInLock" : "auto.lockInHover"),
        modesText(settings, "pick", t),
      ),
      toggle: (value, enabled) => ({
        ...value,
        automation: { ...value.automation, pick: { ...value.automation.pick, enabled } },
      }),
      block:
        noModes("pick", "automation.pick.modes") ??
        (pool(automation.pick.champions) === 0
          ? unset("active.block.noChampions", go("automation.pick.champions", "add"))
          : null),
      lastFrom: ["automation.pick", "automation.pick.declare"],
    }),
    feature({
      id: "automation.ban",
      group: "match",
      label: "auto.ban",
      on: automation.ban.enabled,
      meta: modesText(settings, "ban", t),
      toggle: (value, enabled) => ({
        ...value,
        automation: { ...value.automation, ban: { ...value.automation.ban, enabled } },
      }),
      block:
        noModes("ban", "automation.ban.modes") ??
        (pool(automation.ban.champions) === 0
          ? unset("active.block.noChampions", go("automation.ban.champions", "add"))
          : null),
    }),
    feature({
      id: "automation.loadout",
      group: "match",
      label: "loadout.rule",
      on: automation.loadout.applyMine,
      meta: join(
        modesText(settings, "loadout", t),
        automation.loadout.recommended && t("loadout.recommended"),
      ),
      toggle: (value, applyMine) => ({
        ...value,
        automation: {
          ...value.automation,
          loadout: { ...value.automation.loadout, applyMine },
        },
      }),
      // ARAM's source switched off still recommends: the client's own pages stand in.
      block: noModes("loadout", "automation.loadout.modes"),
      lastFrom: ["automation.loadout", "automation.loadout.recommended"],
    }),
    // On without the rule it falls back from: it does nothing. Read from two switches, so no
    // switch of its own here.
    feature({
      id: "automation.loadout.recommended",
      group: "match",
      label: "loadout.recommended",
      on: automation.loadout.recommended && !automation.loadout.applyMine,
      block: block("active.block.applyMineOff", go("automation.loadout", "open")),
    }),
    feature({
      id: "automation.itemSets",
      group: "match",
      label: "loadout.itemSets",
      on: automation.itemSets,
      meta: modesText(settings, "itemSets", t),
      toggle: (value, itemSets) => ({ ...value, automation: { ...value.automation, itemSets } }),
      block: !settings.builds.enabled
        ? block("active.block.buildsOff", go("general.builds", "open"))
        : noModes("itemSets", "automation.itemSets.modes"),
    }),
    feature({
      id: "automation.callout",
      group: "match",
      label: "auto.calloutAuto",
      on: automation.callout.auto,
      meta: join(
        t(`auto.audience.${automation.callout.audience}`),
        automation.callout.audience === "team" && t(`auto.delivery.${automation.callout.delivery}`),
        modesText(settings, "callout", t),
      ),
      toggle: (value, auto) => ({
        ...value,
        automation: { ...value.automation, callout: { ...value.automation.callout, auto } },
      }),
      block: noModes("callout", "automation.callout.modes"),
    }),
    feature({
      id: "automation.bench",
      group: "match",
      label: "auto.bench",
      on: automation.bench.enabled,
      meta: join(
        t("active.wishlist", { n: automation.bench.champions.length }),
        modesText(settings, "bench", t),
      ),
      toggle: (value, enabled) => ({
        ...value,
        automation: { ...value.automation, bench: { ...value.automation.bench, enabled } },
      }),
      block:
        automation.bench.champions.length === 0
          ? unset("active.block.noWishlist", go("automation.bench.champions", "add"))
          : noModes("bench", "automation.bench.modes"),
    }),
    feature({
      id: "automation.playAgain",
      group: "match",
      label: "auto.playAgain",
      on: automation.playAgain,
      meta: modesText(settings, "playAgain", t),
      toggle: (value, playAgain) => ({ ...value, automation: { ...value.automation, playAgain } }),
      block: noModes("playAgain", "automation.playAgain.modes"),
    }),
    // 赛后战报 acts as a game ends, as 自动再来一局 does: its window comes by itself.
    feature({
      id: "general.postGame",
      group: "match",
      label: "postGameReport.switch",
      on: settings.general.postGame.enabled,
      meta: t("postGameReport.hideMeta", { n: settings.general.postGame.hideAfter }),
      toggle: (value, enabled) => ({
        ...value,
        general: { ...value.general, postGame: { ...value.general.postGame, enabled } },
      }),
    }),
    feature({
      id: "comeback.trade.onAsk",
      group: "match",
      label: "phrase.tradeAsk",
      on: settings.comeback.trade.onAsk,
      meta: t("phrase.trade"),
      toggle: (value, onAsk) => ({
        ...value,
        comeback: { ...value.comeback, trade: { ...value.comeback.trade, onAsk } },
      }),
    }),
    feature({
      id: "comeback.trade.onDone",
      group: "match",
      label: "phrase.tradeDone",
      on: settings.comeback.trade.onDone,
      meta: t("phrase.trade"),
      toggle: (value, onDone) => ({
        ...value,
        comeback: { ...value.comeback, trade: { ...value.comeback.trade, onDone } },
      }),
    }),
  );

  // 玩家标记: the alert acts only once someone is marked, and only for the marks chosen. No mark
  // chosen is its own unfinished setup (`FeatureBlock.setup`): quiet, counted in neither.
  const marks = settings.marks;
  const marked = facts.marks ?? 0;
  features.push(
    feature({
      id: "marks.alert",
      group: "match",
      label: "marks.alert",
      on: marks.alert && marked > 0,
      meta: join(t("marks.count", { n: marked }), marksText(settings, t)),
      toggle: (value, alert) => ({ ...value, marks: { ...value.marks, alert } }),
      block: Object.values(marks.alertTags).some(Boolean)
        ? null
        : unset("marks.block.noTags", go("marks.alertTags", "set")),
    }),
  );

  // 游戏中: typing into a game started from WeGame needs winer elevated as well.
  const relaunch: NoticeFix = { kind: "relaunch" };
  features.push(
    feature({
      id: "automation.callout.inGame",
      group: "game",
      label: "callout.inGame",
      on: automation.callout.inGame,
      meta: join(t("auto.section.callout"), t(`callout.gameTeams.${automation.callout.gameTeams}`)),
      combo: automation.callout.hotkey ?? undefined,
      toggle: (value, inGame) => ({
        ...value,
        automation: { ...value.automation, callout: { ...value.automation.callout, inGame } },
      }),
      block:
        automation.callout.hotkey === null
          ? unset("active.block.noCalloutHotkey", go("automation.callout.hotkey", "set"))
          : notElevated
            ? block("active.block.notElevated", relaunch)
            : null,
      lastFrom: ["automation.callout.inGame", "automation.callout.hotkey"],
    }),
    feature({
      id: "comeback.inGame",
      group: "game",
      label: "comeback.inGame",
      on: settings.comeback.inGame,
      meta: t("nav.comeback"),
      toggle: (value, inGame) => ({ ...value, comeback: { ...value.comeback, inGame } }),
      block: notElevated ? block("active.block.notElevated", relaunch) : null,
      lastFrom: ["comeback.inGame", "comeback.lines", "comeback.messages"],
    }),
  );

  // 客户端与资料
  const plugin = settings.plugin;
  const features_on = pluginFeaturesOn(plugin);
  const status = facts.plugin;
  const loader: FeatureBlock | null = !status
    ? null
    : status.foreignActivation
      ? block("plugin.loaderForeign", go("plugin.auto", "view"), {
          program: status.foreignActivation,
        })
      : status.active
        ? null
        : status.occupied
          ? block("plugin.loaderOccupied", go("plugin.auto", "view"))
          : status.needsElevation
            ? block("plugin.loaderNeedsAdmin", go("plugin.auto", "view"))
            : status.setupError
              ? block("plugin.loaderFailed", go("plugin.auto", "view"), {
                  error: status.setupError,
                })
              : null;
  features.push(
    feature({
      id: "plugin.auto",
      group: "client",
      label: "plugin.title",
      on: plugin.auto,
      meta: t("active.pluginFeatures", {
        n: features_on.length,
        names: features_on.map(({ short }) => t(short)).join(t("active.listSep")),
      }),
      block: loader,
      status:
        status && status.connected > 0 ? t("plugin.connected", { n: status.connected }) : undefined,
      lastFrom: ["plugin.auto", "plugin.penguIfeo"],
    }),
    // The in-client features switched on while the loader is off: none of them shows.
    feature({
      key: "plugin.features",
      id: "plugin.auto",
      group: "client",
      label: "plugin.features",
      on: !plugin.auto && features_on.length > 0,
      meta: features_on.map(({ short }) => t(short)).join(t("active.listSep")),
      block: block("active.block.pluginOff", go("plugin.auto", "open"), {
        n: features_on.length,
      }),
      waits: false,
    }),
  );
  const presence = settings.profile.presence;
  const refused = presenceRefused(facts);
  const named = namedStatus(presence.availability);
  features.push(
    feature({
      id: "tools.presence.remember",
      group: "client",
      label: "profile.remember",
      on: presence.remember,
      meta: named ? t(`tools.status.${named}`) : presence.availability,
      // Switched on, the Tools page keeps the status shown there as well: no switch here.
      block: refused ? block("active.block.refused", go("tools.presence.remember", "view")) : null,
      lastFrom: ["tools.presence.remember", "tools"],
    }),
    feature({
      id: "tools.rankDisguise",
      group: "client",
      label: "profile.rank.enable",
      on: settings.profile.rankDisguise.enabled,
      meta: join(
        t(settings.profile.rankDisguise.queue === "solo" ? "common.solo" : "common.flex"),
        ["MASTER", "GRANDMASTER", "CHALLENGER"].includes(settings.profile.rankDisguise.tier)
          ? tierLabel(settings.profile.rankDisguise.tier, settings.general.language)
          : `${tierLabel(settings.profile.rankDisguise.tier, settings.general.language)} ${settings.profile.rankDisguise.division}`,
      ),
      toggle: (value, enabled) => ({
        ...value,
        profile: {
          ...value.profile,
          rankDisguise: { ...value.profile.rankDisguise, enabled },
        },
      }),
      block: refused ? block("active.block.refused", go("tools.rankDisguise", "view")) : null,
      lastFrom: ["tools.rankDisguise", "tools"],
    }),
    feature({
      id: "tools.rewards.auto",
      group: "client",
      label: "rewards.auto",
      on: automation.claimRewards,
      meta: t("rewards.title"),
      toggle: (value, claimRewards) => ({
        ...value,
        automation: { ...value.automation, claimRewards },
      }),
    }),
  );
  const wegame = facts.wegame;
  features.push(
    feature({
      id: "experimental.wegame",
      group: "client",
      label: "wegame.title",
      on: settings.experimental.wegame,
      block:
        wegame && wegame.state !== "loggedIn"
          ? block(`wegame.status.${wegame.state}`, go("experimental.wegame", "view"), {
              time:
                wegame.state === "paused"
                  ? new Date(wegame.until).toLocaleTimeString(settings.general.language, {
                      hour: "2-digit",
                      minute: "2-digit",
                    })
                  : "",
            })
          : null,
      waits: false,
    }),
  );

  // 快捷键: each one set, with what the system made of it.
  const shortcut = (spec: {
    id: SettingId;
    key?: string;
    label: MessageKey;
    params?: Record<string, number>;
    combo: string | null;
    held: { active: boolean; error: string | null } | null | undefined;
    block?: FeatureBlock | null;
    lastFrom?: readonly string[];
  }): Feature => ({
    ...feature({
      id: spec.id,
      key: spec.key,
      group: "hotkeys",
      label: spec.label,
      on: spec.combo !== null,
      combo: spec.combo ?? undefined,
      active: spec.held?.active ?? false,
      block: spec.held?.error
        ? block("active.block.hotkeyRefused", go(spec.id, "set"))
        : (spec.block ?? null),
      lastFrom: spec.lastFrom,
      waits: false,
    }),
    label: t(spec.label, spec.params),
  });
  const held = (
    slot: { shortcut: string | null; active: boolean; error: string | null } | undefined,
    combo: string | null,
  ) => (hotkeys && !hotkeys.suspended && slot && slot.shortcut === combo ? slot : null);
  const comeback = settings.comeback;
  const noLines =
    comeback.lines.length === 0 && !comeback.library.enabled
      ? unset("active.block.noLines", go("comeback.lines", "add"))
      : null;
  features.push(
    shortcut({
      id: "general.hotkey",
      label: "social.hotkey",
      combo: settings.general.hotkey,
      held:
        hotkeys && !hotkeys.suspended && hotkeys.shortcut === settings.general.hotkey
          ? hotkeys
          : null,
    }),
    shortcut({
      id: "general.detailsHotkey",
      label: "details.hotkey",
      combo: settings.general.detailsHotkey,
      // The game's keyboard hook hears it: the system has nothing to say about it.
      held: { active: !notElevated, error: null },
      block: notElevated ? block("active.block.detailsNotElevated", relaunch) : null,
    }),
    shortcut({
      id: "automation.callout.hotkey",
      label: "callout.hotkey",
      combo: automation.callout.hotkey,
      held: held(hotkeys?.callout, automation.callout.hotkey),
    }),
    shortcut({
      id: "comeback.hotkey",
      label: "comeback.hotkey",
      combo: comeback.hotkey,
      held: held(hotkeys?.comeback, comeback.hotkey),
      block: noLines,
      lastFrom: ["comeback.lines"],
    }),
    shortcut({
      id: "comeback.allHotkey",
      label: "comeback.allHotkey",
      combo: comeback.allHotkey,
      held: held(hotkeys?.comebackAll, comeback.allHotkey),
      block: noLines,
      lastFrom: ["comeback.lines"],
    }),
    ...comeback.messages.map((message, index) =>
      shortcut({
        id: "comeback.messages.hotkey",
        key: `comeback.messages.hotkey.${index}`,
        label: "comeback.quickText",
        params: { n: index + 1 },
        combo: message.hotkey,
        held: held(hotkeys?.messages[index], message.hotkey),
        lastFrom: ["comeback.messages"],
      }),
    ),
    // 赛后喊话 is typed into the game alone: with the Quick chat page's typing off it sends
    // nothing anywhere. The rights a game started from WeGame needs are said once, by that
    // switch's row, as for the other shortcuts that type. Its sentences not written yet is its own
    // setup.
    shortcut({
      id: "comeback.postGame.hotkey",
      label: "postGame.hotkey",
      combo: comeback.postGame.hotkey,
      held: held(hotkeys?.postGame, comeback.postGame.hotkey),
      block:
        comeback.postGame.lines.length === 0
          ? unset("active.block.noPostGameLines", go("comeback.postGame.lines", "add"))
          : !comeback.inGame
            ? block("active.block.postGameInGameOff", go("comeback.inGame", "open"))
            : null,
    }),
    shortcut({
      id: "comeback.phraseHotkey",
      label: "phrase.hotkey",
      combo: comeback.phraseHotkey,
      held: held(hotkeys?.phrase, comeback.phraseHotkey),
    }),
  );

  // 联网: who each one asks.
  const builds = settings.builds;
  const sources = new Set<string>([t(`loadout.source.${builds.riftSource}`)]);
  if (builds.aramSource !== "off" || builds.arenaSource !== "off")
    sources.add(t("loadout.source.opGg"));
  sources.add(t("loadout.source.tencentHextech"));
  if (builds.hextechFallback) sources.add(t("loadout.source.aramGg"));
  const network = (id: SettingId, label: MessageKey, on: boolean, host: string): Feature =>
    feature({ id, group: "network", label, on, host, waits: false });
  features.push(
    network("general.builds", "loadout.builds", builds.enabled, [...sources].join(" · ")),
    network(
      "general.augmentDetails",
      "settings.augmentDetails",
      settings.general.augmentDetails,
      t("loadout.source.aramGg"),
    ),
    network(
      "about.autoUpdate",
      "settings.autoUpdate",
      settings.general.autoUpdate,
      settings.general.updateSource === "github" ? "GitHub" : "download.firlab.app · GitHub",
    ),
  );
  return features;
}

/** Those switched on, set or reaching the network. */
export function inEffect(features: readonly Feature[]): Feature[] {
  return features.filter((feature) => feature.on);
}

/** What the readouts count: the rows in effect, the features that act for the player. The
 *  shortcuts and the online features beside them are chips, not counted. */
export function inEffectRows(features: readonly Feature[]): Feature[] {
  return inEffect(features).filter(
    (feature) => feature.group !== "hotkeys" && feature.group !== "network",
  );
}

/** Those switched on that something else keeps from working: another setting, the rights, the
 *  system, the client. A feature's own unfinished setup is not among them (`FeatureBlock.setup`). */
export function needingAttention(features: readonly Feature[]): Feature[] {
  return features.filter((feature) => feature.on && feature.block !== null && !feature.block.setup);
}

/** What the summary and the search's 正在生效 count as in effect: the rows on that
 *  nothing keeps from working. A blocked one is counted among those needing attention instead (a
 *  shortcut only once the system refuses it); one whose own setup is unfinished in neither. */
export function working(features: readonly Feature[]): Feature[] {
  return inEffectRows(features).filter((feature) => feature.block === null);
}

/** The judgement as it is now, read again as the settings, the notices, the shortcuts and the
 *  client change; nothing is read while `enabled` is false. */
function useJudgement(enabled: boolean): Feature[] | null {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const notices = useNotices();
  const hotkeys = useHotkeyStatus();
  const connected = useLive((snapshot) => snapshot.connection.status === "connected");
  const wegame = useLive((snapshot) => snapshot.wegame);
  const info = useAsync(() => store.backend.call("get_app_info"), [], enabled);
  // 玩家标记: how many are marked, read again as the window changes them.
  const marksChanged = useMarksChanged();
  const notes = useAsync(
    () => store.backend.call("get_player_notes_status"),
    [marksChanged],
    enabled,
  );
  const marks = notes.data?.count ?? null;
  // One read for every reader, followed as the shell sets the loader up (`AppStore.loadPlugin`).
  const pluginStatus = usePluginStatus();
  const elevated = info.data?.elevated ?? null;
  return useMemo(
    () =>
      enabled
        ? activeFeatures(
            {
              settings,
              notices,
              elevated,
              hotkeys,
              plugin: pluginStatus,
              connected,
              wegame,
              marks,
            },
            t,
          )
        : null,
    [enabled, settings, notices, elevated, hotkeys, pluginStatus, connected, wegame, marks, t],
  );
}

const Shared = createContext<Feature[] | null>(null);

/** Holds the one judgement for everything under it: the shell's pages and the search. */
export function ActiveFeaturesProvider({ children }: { children: ReactNode }) {
  const features = useJudgement(true);
  return createElement(Shared, { value: features }, children);
}

/** The judgement for the window as it is now: the shell's, or outside it (a page drawn alone) one
 *  of its own. */
export function useActiveFeatures(): Feature[] {
  const shared = useContext(Shared);
  const own = useJudgement(shared === null);
  return shared ?? own ?? [];
}
