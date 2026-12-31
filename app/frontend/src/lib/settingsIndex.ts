// Every setting winer keeps, and the one-shot actions beside them, in one list: where each lives
// (page › section › row), its label in the window's own words, its current value, and the words a
// search also finds it by. Each feature's settings live on its own page; the dialog keeps winer's
// own (外观, 通用, 关于) and 评级, which four places read. The activity feed and its toasts, the
// lines on a row that say what keeps it from working, and the Ctrl K search all point into it, so
// they land on the same row. Every id here marks its row
// with `data-setting="<id>"` on its page, and every such mark is an id here (a test checks both).
import type { BenchTiming, NoteTag, Settings } from "@winer/shared";

import type { ComebackTab, Page, SettingsSection } from "../shell/navigation";
import type { MessageKey, Translate } from "./i18n";
import { APPLICABLE, MODES, MODE_LABEL, type ScopedRule } from "./modes";

/** Where a row is drawn: a page (the Quick chat page on one of its tabs), or a settings section. */
export type SettingPlace =
  | { page: "live" | "automation" | "tools" | "plugin" | "history" | "marks" }
  | { page: "comeback"; tab: ComebackTab }
  | { section: SettingsSection };

/** What a row holds: a saved setting of some kind, or a one-shot action (`操作`), which does not
 *  count as a setting. */
export type SettingKind = "switch" | "choice" | "list" | "text" | "hotkey" | "number" | "action";

/** A setting's current value, as a search result shows it to confirm, never to change it. */
export type SettingValue =
  | { kind: "switch"; on: boolean }
  | { kind: "text"; text: string }
  | { kind: "count"; n: number }
  | { kind: "hotkey"; combo: string | null };

interface Spec {
  label: MessageKey;
  place: SettingPlace;
  /** The panel the row sits in, or the settings section's name. */
  section: MessageKey;
  /** A heading inside the panel or the section (游戏中喊话, 数据源, 分享图). */
  group?: MessageKey;
  help?: MessageKey;
  /** What the one-line help leaves out, behind the row's question mark: searched as the help is. */
  more?: MessageKey;
  /** Other words for it, space-separated, in both languages (`search.syn.*`). */
  synonyms?: MessageKey;
  kind: SettingKind;
  value?: (settings: Settings, t: Translate) => SettingValue;
  /** Where a jump lands while this row is not drawn. */
  parent?: string;
  /** False while the row is not drawn for these settings: a jump lands on `parent`. */
  shown?: (settings: Settings) => boolean;
  /** Why the row may not be drawn, said when a jump lands on `parent` instead. */
  when?: (t: Translate) => string;
  /** Drawn only while the client is connected (the Tools page). */
  needsClient?: boolean;
}

const LIVE = { page: "live" } as const;
const AUTOMATION = { page: "automation" } as const;
const TOOLS = { page: "tools" } as const;
const PLUGIN = { page: "plugin" } as const;
const QUICK = { page: "comeback", tab: "quick" } as const;
const PHRASES = { page: "comeback", tab: "phrases" } as const;
const HISTORY = { page: "history" } as const;
const MARKS = { page: "marks" } as const;
const APPEARANCE = { section: "appearance" } as const;
const GENERAL = { section: "general" } as const;
const RATING = { section: "rating" } as const;
const ABOUT = { section: "about" } as const;

/** The five marks (`game/notes.tsx` NOTE_TAGS), kept here too: the registry draws nothing. */
const MARK_TAGS: readonly NoteTag[] = ["ace", "reliable", "weak", "toxic", "troll"];

const on = (get: (settings: Settings) => boolean) => (settings: Settings) =>
  ({ kind: "switch", on: get(settings) }) as const;
const text =
  (get: (settings: Settings, t: Translate) => string) => (settings: Settings, t: Translate) =>
    ({ kind: "text", text: get(settings, t) }) as const;
const count = (get: (settings: Settings) => number) => (settings: Settings) =>
  ({ kind: "count", n: get(settings) }) as const;
const hotkey = (get: (settings: Settings) => string | null) => (settings: Settings) =>
  ({ kind: "hotkey", combo: get(settings) }) as const;
const seconds = (ms: number, t: Translate) => t("common.seconds", { n: (ms / 1000).toFixed(1) });

/** With no reliable availability signal, waiting is a manual suggestion, never an automatic swap. */
export function benchLabel(timing: BenchTiming) {
  return timing === "whenAvailable" ? "auto.benchManual" : "auto.bench";
}

/** Where a rule acts, in a few words: every mode, the modes picked, or none. */
export function modesText(settings: Settings, rule: ScopedRule, t: Translate): string {
  const picked = settings.automation.scopes[rule];
  if (picked.length === 0) return t("auto.scopeNoneShort");
  if (APPLICABLE[rule].every((mode) => picked.includes(mode))) return t("auto.scopeAll");
  return MODES.filter((mode) => picked.includes(mode))
    .map((mode) => t(MODE_LABEL[mode]))
    .join(" · ");
}

const modes = (rule: ScopedRule, section: MessageKey): Spec => ({
  label: "auto.scope",
  place: AUTOMATION,
  section,
  kind: "choice",
  value: text((settings, t) => modesText(settings, rule, t)),
});

const pool = (get: (settings: Settings) => Settings["automation"]["pick"]["champions"]) =>
  count((settings) => new Set(Object.values(get(settings)).flat()).size);

const whenOn = (parent: MessageKey) => (t: Translate) => t("search.whenOn", { parent: t(parent) });

/** The marks that alert (`marks.alertTags`), as their names: all five, some, or none. */
export function marksText(settings: Settings, t: Translate): string {
  const tags = settings.marks.alertTags;
  const on = MARK_TAGS.filter((tag) => tags[tag]);
  if (on.length === 0) return t("marks.noneChosen");
  if (on.length === MARK_TAGS.length) return t("marks.filter.all");
  return on.map((tag) => t(`note.tag.${tag}`)).join(" · ");
}

/** A cap of the history cache as 设置 › 关于 writes it: `256 MB`, `1 GB`. */
export function capText(capMb: number): string {
  return capMb >= 1024 ? `${capMb / 1024} GB` : `${capMb} MB`;
}
const whenChoice = (parent: MessageKey, choice: MessageKey) => (t: Translate) =>
  t("search.whenChoice", { parent: t(parent), choice: t(choice) });
/** 战绩 › 更多 comes with the toolbar, and the toolbar with a history: with no client and none
 *  kept, the page shows none. */
const whenHistory = (t: Translate) => t("search.whenHistory");

const SPECS = {
  // 对局 › 对局详情 (below the board, outside the connection check)
  "general.detailsHotkey": {
    label: "details.hotkey",
    place: LIVE,
    section: "details.title",
    help: "details.hotkeyHint",
    more: "details.hotkeyMore",
    synonyms: "search.syn.hotkey",
    kind: "hotkey",
    value: hotkey((settings) => settings.general.detailsHotkey),
  },
  "general.detailsMode": {
    label: "details.mode",
    place: LIVE,
    section: "details.title",
    kind: "choice",
    value: text((settings, t) =>
      t(settings.general.detailsMode === "hold" ? "details.modeHold" : "details.modeToggle"),
    ),
    parent: "general.detailsHotkey",
    shown: (settings) => settings.general.detailsHotkey !== null,
    when: (t) => t("search.whenSet", { parent: t("details.hotkey") }),
  },
  // 对局 › 赛后战报 (below 对局详情, outside the connection check)
  "general.postGame": {
    label: "postGameReport.switch",
    place: LIVE,
    section: "postGameReport.title",
    help: "postGameReport.switchHint",
    synonyms: "search.syn.postGameReport",
    kind: "switch",
    value: on((settings) => settings.general.postGame.enabled),
  },
  "general.postGameHide": {
    label: "postGameReport.hide",
    place: LIVE,
    section: "postGameReport.title",
    help: "postGameReport.hideHint",
    kind: "choice",
    value: text((settings, t) => t("common.seconds", { n: settings.general.postGame.hideAfter })),
    parent: "general.postGame",
    shown: (settings) => settings.general.postGame.enabled,
    when: whenOn("postGameReport.switch"),
  },
  // 对局 › WeGame 生涯数据 (experimental)
  "experimental.wegame": {
    label: "wegame.title",
    place: LIVE,
    section: "wegame.title",
    help: "wegame.switchHint",
    kind: "switch",
    value: on((settings) => settings.experimental.wegame),
  },
  // 自动化 › 匹配成功
  "automation.accept": {
    label: "auto.accept",
    place: AUTOMATION,
    section: "auto.section.match",
    help: "auto.acceptHint",
    synonyms: "search.syn.accept",
    kind: "switch",
    value: on((settings) => settings.automation.accept.enabled),
  },
  "automation.accept.modes": modes("accept", "auto.section.match"),
  "automation.accept.delay": {
    label: "auto.acceptDelay",
    place: AUTOMATION,
    section: "auto.section.match",
    kind: "number",
    value: text((settings, t) => seconds(settings.automation.accept.delayMs, t)),
  },
  // 自动化 › 对局结束
  "automation.playAgain": {
    label: "auto.playAgain",
    place: AUTOMATION,
    section: "auto.section.postGame",
    help: "auto.playAgainHint",
    kind: "switch",
    value: on((settings) => settings.automation.playAgain),
  },
  "automation.playAgain.modes": modes("playAgain", "auto.section.postGame"),
  // 自动化 › 英雄选择
  "automation.pick": {
    label: "auto.pick",
    place: AUTOMATION,
    section: "auto.section.pick",
    help: "auto.pickHint",
    synonyms: "search.syn.pick",
    kind: "switch",
    value: on((settings) => settings.automation.pick.enabled),
  },
  "automation.pick.modes": modes("pick", "auto.section.pick"),
  "automation.pick.lockIn": {
    label: "auto.lockIn",
    place: AUTOMATION,
    section: "auto.section.pick",
    kind: "choice",
    value: text((settings, t) =>
      t(settings.automation.pick.lockIn ? "auto.lockInLock" : "auto.lockInHover"),
    ),
  },
  "automation.pick.declare": {
    label: "auto.declare",
    place: AUTOMATION,
    section: "auto.section.pick",
    help: "auto.declareHint",
    kind: "switch",
    value: on((settings) => settings.automation.pick.declareIntent),
  },
  "automation.pick.skipWhenFilled": {
    label: "auto.skipWhenFilled",
    place: AUTOMATION,
    section: "auto.section.pick",
    help: "auto.skipWhenFilledHint",
    kind: "switch",
    value: on((settings) => settings.automation.pick.skipWhenFilled),
  },
  "automation.pick.champions": {
    label: "auto.pool",
    place: AUTOMATION,
    section: "auto.section.pick",
    kind: "list",
    value: pool((settings) => settings.automation.pick.champions),
  },
  // 自动化 › 英雄禁用
  "automation.ban": {
    label: "auto.ban",
    place: AUTOMATION,
    section: "auto.section.ban",
    help: "auto.banHint",
    synonyms: "search.syn.ban",
    kind: "switch",
    value: on((settings) => settings.automation.ban.enabled),
  },
  "automation.ban.modes": modes("ban", "auto.section.ban"),
  "automation.ban.champions": {
    label: "auto.pool",
    place: AUTOMATION,
    section: "auto.section.ban",
    kind: "list",
    value: pool((settings) => settings.automation.ban.champions),
  },
  // 自动化 › 配装推荐: what the Live page shows and where its numbers come from; it acts for no one.
  "general.builds": {
    label: "loadout.builds",
    place: AUTOMATION,
    section: "loadout.builds",
    help: "loadout.buildsHint",
    synonyms: "search.syn.builds",
    kind: "switch",
    value: on((settings) => settings.builds.enabled),
  },
  "general.recommend": {
    label: "loadout.recommend",
    place: AUTOMATION,
    section: "loadout.builds",
    help: "loadout.recommendHint",
    kind: "switch",
    value: on((settings) => settings.builds.recommend),
  },
  // 自动化 › 配装推荐 › 数据源
  "general.riftSource": {
    label: "loadout.riftSource",
    place: AUTOMATION,
    section: "loadout.builds",
    group: "loadout.sources",
    help: "loadout.riftSourceHint",
    synonyms: "search.syn.sources",
    kind: "choice",
    value: text((settings, t) => t(`loadout.source.${settings.builds.riftSource}`)),
  },
  "general.aramSource": {
    label: "loadout.aramSource",
    place: AUTOMATION,
    section: "loadout.builds",
    group: "loadout.sources",
    help: "loadout.opggSourceHint",
    synonyms: "search.syn.sources",
    kind: "choice",
    value: text((settings, t) => t(`loadout.source.${settings.builds.aramSource}`)),
  },
  "general.arenaSource": {
    label: "loadout.arenaSource",
    place: AUTOMATION,
    section: "loadout.builds",
    group: "loadout.sources",
    help: "loadout.opggSourceHint",
    synonyms: "search.syn.sources",
    kind: "choice",
    value: text((settings, t) => t(`loadout.source.${settings.builds.arenaSource}`)),
  },
  "general.hextechFallback": {
    label: "loadout.hextechFallback",
    place: AUTOMATION,
    section: "loadout.builds",
    group: "loadout.sources",
    help: "loadout.hextechFallbackHint",
    synonyms: "search.syn.sources",
    kind: "switch",
    value: on((settings) => settings.builds.hextechFallback),
  },
  "general.augmentDetails": {
    label: "settings.augmentDetails",
    place: AUTOMATION,
    section: "loadout.builds",
    group: "loadout.sources",
    help: "settings.augmentDetailsHint",
    synonyms: "search.syn.sources",
    kind: "switch",
    value: on((settings) => settings.general.augmentDetails),
  },
  // 自动化 › 符文与召唤师技能
  "automation.loadout": {
    label: "loadout.rule",
    place: AUTOMATION,
    section: "loadout.section",
    help: "loadout.ruleHint",
    more: "loadout.ruleMore",
    synonyms: "search.syn.loadout",
    kind: "switch",
    value: on((settings) => settings.automation.loadout.applyMine),
  },
  "automation.loadout.modes": modes("loadout", "loadout.section"),
  "automation.loadout.recommended": {
    label: "loadout.recommended",
    place: AUTOMATION,
    section: "loadout.section",
    help: "loadout.recommendedHint",
    more: "loadout.recommendedMore",
    kind: "switch",
    value: on((settings) => settings.automation.loadout.recommended),
  },
  "action.forgetSetups": {
    label: "loadout.forget",
    place: AUTOMATION,
    section: "loadout.section",
    help: "loadout.presetsHint",
    kind: "action",
  },
  "action.deleteLegacy": {
    label: "loadout.legacy",
    place: AUTOMATION,
    section: "loadout.section",
    kind: "action",
    parent: "automation.loadout",
    when: (t) => t("search.whenLegacy"),
  },
  // 自动化 › 装备方案
  "automation.itemSets": {
    label: "loadout.itemSets",
    place: AUTOMATION,
    section: "loadout.itemSetsSection",
    help: "loadout.itemSetsHint",
    synonyms: "search.syn.itemSets",
    kind: "switch",
    value: on((settings) => settings.automation.itemSets),
  },
  "automation.itemSets.modes": modes("itemSets", "loadout.itemSetsSection"),
  "action.clearItemSets": {
    label: "loadout.clearItemSets",
    place: AUTOMATION,
    section: "loadout.itemSetsSection",
    kind: "action",
  },
  // 自动化 › 战力喊话
  "automation.callout": {
    label: "auto.calloutAuto",
    place: AUTOMATION,
    section: "auto.section.callout",
    help: "auto.calloutAutoHint",
    synonyms: "search.syn.callout",
    kind: "switch",
    value: on((settings) => settings.automation.callout.auto),
  },
  "automation.callout.modes": modes("callout", "auto.section.callout"),
  "automation.callout.delay": {
    label: "auto.calloutDelay",
    place: AUTOMATION,
    section: "auto.section.callout",
    help: "auto.calloutDelayHint",
    kind: "switch",
    value: on((settings) => settings.automation.callout.delay),
  },
  "automation.callout.delayMs": {
    label: "auto.calloutDelayTime",
    place: AUTOMATION,
    section: "auto.section.callout",
    kind: "number",
    value: text((settings, t) => seconds(settings.automation.callout.delayMs, t)),
    parent: "automation.callout.delay",
    shown: (settings) => settings.automation.callout.delay,
    when: whenOn("auto.calloutDelay"),
  },
  "automation.callout.audience": {
    label: "auto.calloutAudience",
    place: AUTOMATION,
    section: "auto.section.callout",
    kind: "choice",
    value: text((settings, t) => t(`auto.audience.${settings.automation.callout.audience}`)),
  },
  "automation.callout.delivery": {
    label: "auto.calloutDelivery",
    place: AUTOMATION,
    section: "auto.section.callout",
    help: "auto.calloutDeliveryHint",
    kind: "choice",
    value: text((settings, t) => t(`auto.delivery.${settings.automation.callout.delivery}`)),
    parent: "automation.callout.audience",
    shown: (settings) => settings.automation.callout.audience === "team",
    when: whenChoice("auto.calloutAudience", "auto.audience.team"),
  },
  "automation.callout.includeSelf": {
    label: "auto.calloutSelf",
    place: AUTOMATION,
    section: "auto.section.callout",
    kind: "switch",
    value: on((settings) => settings.automation.callout.includeSelf),
  },
  "automation.callout.style": {
    label: "auto.calloutStyle",
    place: AUTOMATION,
    section: "auto.section.callout",
    help: "auto.calloutStyleHint",
    kind: "choice",
    value: text((settings, t) => t(`auto.style.${settings.automation.callout.style}`)),
  },
  "automation.callout.hotkey": {
    label: "callout.hotkey",
    place: AUTOMATION,
    section: "auto.section.callout",
    help: "callout.hotkeyHint",
    synonyms: "search.syn.hotkey",
    kind: "hotkey",
    value: hotkey((settings) => settings.automation.callout.hotkey),
  },
  "automation.callout.header": {
    label: "auto.header",
    place: AUTOMATION,
    section: "auto.section.callout",
    help: "auto.headerHint",
    kind: "text",
  },
  "automation.callout.template": {
    label: "auto.template",
    place: AUTOMATION,
    section: "auto.section.callout",
    help: "auto.templateHint",
    more: "auto.templateMore",
    kind: "text",
  },
  "automation.callout.inGame": {
    label: "callout.inGame",
    place: AUTOMATION,
    section: "auto.section.callout",
    group: "callout.gameSection",
    help: "callout.inGameHint",
    more: "callout.inGameMore",
    synonyms: "search.syn.inGame",
    kind: "switch",
    value: on((settings) => settings.automation.callout.inGame),
  },
  "automation.callout.gameTeams": {
    label: "callout.gameTeams",
    place: AUTOMATION,
    section: "auto.section.callout",
    group: "callout.gameSection",
    kind: "choice",
    value: text((settings, t) => t(`callout.gameTeams.${settings.automation.callout.gameTeams}`)),
  },
  "automation.callout.watch": {
    label: "callout.watch",
    help: "callout.linesHint",
    more: "callout.linesMore",
    place: AUTOMATION,
    section: "auto.section.callout",
    group: "callout.gameSection",
    kind: "text",
  },
  "automation.callout.target": {
    label: "callout.target",
    help: "callout.linesHint",
    more: "callout.linesMore",
    place: AUTOMATION,
    section: "auto.section.callout",
    group: "callout.gameSection",
    kind: "text",
  },
  "automation.callout.ally": {
    label: "callout.ally",
    help: "callout.linesHint",
    more: "callout.linesMore",
    place: AUTOMATION,
    section: "auto.section.callout",
    group: "callout.gameSection",
    kind: "text",
  },
  // 自动化 › 备选席
  "automation.bench": {
    label: "auto.bench",
    place: AUTOMATION,
    section: "auto.section.bench",
    help: "auto.benchHint",
    synonyms: "search.syn.bench",
    kind: "switch",
    value: on((settings) => settings.automation.bench.enabled),
  },
  "automation.bench.modes": modes("bench", "auto.section.bench"),
  "automation.bench.timing": {
    label: "auto.benchTiming",
    place: AUTOMATION,
    section: "auto.section.bench",
    help: "auto.benchTimingHint",
    synonyms: "search.syn.benchTiming",
    kind: "choice",
    value: text((settings, t) => t(`auto.benchTiming.${settings.automation.bench.timing}`)),
  },
  "automation.bench.champions": {
    label: "auto.wishlist",
    place: AUTOMATION,
    section: "auto.section.bench",
    help: "auto.wishlistHint",
    synonyms: "search.syn.bench",
    kind: "list",
    value: count((settings) => settings.automation.bench.champions.length),
  },
  // 自动化 › 备选席 › 在客户端里点换
  "plugin.benchNoCooldown": {
    label: "plugin.benchNoCooldown",
    place: AUTOMATION,
    section: "auto.section.bench",
    group: "auto.benchClient",
    help: "plugin.benchNoCooldownHint",
    synonyms: "search.syn.bench",
    kind: "switch",
    value: on((settings) => settings.plugin.benchNoCooldown),
  },

  // 工具 › 社交
  "tools.presence": {
    label: "tools.presence",
    place: TOOLS,
    section: "tools.social",
    help: "tools.presenceHint",
    synonyms: "search.syn.presence",
    kind: "choice",
    needsClient: true,
  },
  "tools.presence.mobileMessage": {
    label: "profile.mobileMessage",
    place: TOOLS,
    section: "tools.social",
    help: "profile.mobileMessageHint",
    kind: "switch",
    value: on((settings) => settings.profile.presence.mobileMessage),
    parent: "tools.presence",
    when: whenChoice("tools.presence", "tools.status.mobile"),
    needsClient: true,
  },
  "tools.message": {
    label: "tools.message",
    place: TOOLS,
    section: "tools.social",
    help: "tools.messageHint",
    kind: "text",
    needsClient: true,
  },
  "tools.presence.remember": {
    label: "profile.remember",
    place: TOOLS,
    section: "tools.social",
    help: "profile.rememberHint",
    kind: "switch",
    value: on((settings) => settings.profile.presence.remember),
    needsClient: true,
  },
  "action.restartUi": {
    label: "tools.restartUi",
    place: TOOLS,
    section: "tools.client",
    help: "tools.restartUiHint",
    synonyms: "search.syn.restartUi",
    kind: "action",
    needsClient: true,
  },
  // 工具 › 奖励领取
  "action.claimRewards": {
    label: "rewards.pending",
    place: TOOLS,
    section: "rewards.title",
    help: "rewards.pendingHint",
    synonyms: "search.syn.rewards",
    kind: "action",
    needsClient: true,
  },
  "tools.rewards.auto": {
    label: "rewards.auto",
    place: TOOLS,
    section: "rewards.title",
    help: "rewards.autoHint",
    synonyms: "search.syn.rewards",
    kind: "switch",
    value: on((settings) => settings.automation.claimRewards),
    needsClient: true,
  },
  // 工具 › 段位伪装
  "tools.rankDisguise": {
    label: "profile.rank.enable",
    place: TOOLS,
    section: "profile.rank.title",
    help: "profile.rank.hint",
    synonyms: "search.syn.rank",
    kind: "switch",
    value: on((settings) => settings.profile.rankDisguise.enabled),
    needsClient: true,
  },
  "tools.rankDisguise.queue": {
    label: "profile.rank.queue",
    place: TOOLS,
    section: "profile.rank.title",
    kind: "choice",
    value: text((settings, t) =>
      t(settings.profile.rankDisguise.queue === "solo" ? "common.solo" : "common.flex"),
    ),
    needsClient: true,
  },
  "tools.rankDisguise.tier": {
    label: "profile.rank.tier",
    place: TOOLS,
    section: "profile.rank.title",
    kind: "choice",
    needsClient: true,
  },
  "tools.rankDisguise.division": {
    label: "profile.rank.division",
    place: TOOLS,
    section: "profile.rank.title",
    kind: "choice",
    value: text((settings) => settings.profile.rankDisguise.division),
    parent: "tools.rankDisguise.tier",
    shown: (settings) =>
      !["MASTER", "GRANDMASTER", "CHALLENGER"].includes(settings.profile.rankDisguise.tier),
    when: (t) => t("search.whenTier"),
    needsClient: true,
  },
  // 工具 › 游戏设置备份
  "action.backup": {
    label: "profile.backup.create",
    place: TOOLS,
    section: "profile.backup.title",
    help: "profile.backup.hint",
    kind: "action",
    needsClient: true,
  },

  // 客户端增强 › 状态
  "plugin.auto": {
    label: "plugin.enable",
    place: PLUGIN,
    section: "plugin.setup",
    help: "plugin.about",
    synonyms: "search.syn.plugin",
    kind: "switch",
    value: on((settings) => settings.plugin.auto),
  },
  // 客户端增强 › 客户端内功能
  "plugin.teamPanel": {
    label: "plugin.teamPanel",
    place: PLUGIN,
    section: "plugin.features",
    help: "plugin.teamPanelHint",
    synonyms: "search.syn.teamPanel",
    kind: "switch",
    value: on((settings) => settings.plugin.teamPanel),
  },
  "plugin.friendStatus": {
    label: "social.pluginFriends",
    place: PLUGIN,
    section: "plugin.features",
    help: "social.pluginFriendsHint",
    kind: "switch",
    value: on((settings) => settings.plugin.friendStatus),
  },
  "plugin.lobbyPanel": {
    label: "social.pluginLobby",
    place: PLUGIN,
    section: "plugin.features",
    help: "social.pluginLobbyHint",
    kind: "switch",
    value: on((settings) => settings.plugin.lobbyPanel),
  },
  "plugin.historyInClient": {
    label: "overlay.historyInClient",
    place: PLUGIN,
    section: "plugin.features",
    help: "overlay.historyInClientHint",
    kind: "switch",
    value: on((settings) => settings.plugin.historyInClient),
  },
  "plugin.loadoutPanel": {
    label: "overlay.loadoutPanel",
    place: PLUGIN,
    section: "plugin.features",
    help: "overlay.loadoutPanelHint",
    synonyms: "search.syn.loadout",
    kind: "switch",
    value: on((settings) => settings.plugin.loadoutPanel),
  },
  "plugin.loadoutPanelOpen": {
    label: "overlay.loadoutPanelOpen",
    place: PLUGIN,
    section: "plugin.features",
    help: "overlay.loadoutPanelOpenHint",
    kind: "switch",
    value: on((settings) => settings.plugin.loadoutPanelOpen),
  },
  "plugin.hidePromotions": {
    label: "plugin.hidePromotions",
    place: PLUGIN,
    section: "plugin.features",
    help: "plugin.hidePromotionsHint",
    synonyms: "search.syn.promotions",
    kind: "switch",
    value: on((settings) => settings.plugin.hidePromotions),
  },
  "plugin.penguIfeo": {
    label: "plugin.penguIfeo",
    place: PLUGIN,
    section: "plugin.features",
    help: "plugin.penguIfeoHint",
    more: "plugin.penguIfeoMore",
    kind: "switch",
    value: on((settings) => settings.plugin.penguIfeo),
  },
  "plugin.loaderDir": {
    label: "plugin.dir",
    place: PLUGIN,
    section: "plugin.features",
    help: "plugin.dirHint",
    kind: "text",
    value: text((settings, t) => settings.plugin.loaderDir ?? t("social.hotkeyOff")),
  },

  // 快捷喊话 › 快捷消息
  "comeback.messages": {
    label: "comeback.quick",
    place: QUICK,
    section: "comeback.quick",
    help: "comeback.quickHint",
    synonyms: "search.syn.quick",
    kind: "list",
    value: count((settings) => settings.comeback.messages.length),
  },
  "comeback.messages.target": {
    label: "search.quickTarget",
    place: QUICK,
    section: "comeback.quick",
    kind: "choice",
    parent: "comeback.messages",
    shown: (settings) => settings.comeback.messages.length > 0,
    when: (t) => t("search.whenMessage"),
  },
  "comeback.messages.hotkey": {
    label: "comeback.quickHotkey",
    place: QUICK,
    section: "comeback.quick",
    help: "comeback.quickHotkeyHint",
    synonyms: "search.syn.hotkey",
    kind: "hotkey",
    parent: "comeback.messages",
    shown: (settings) => settings.comeback.messages.length > 0,
    when: (t) => t("search.whenMessage"),
  },
  // 快捷喊话 › 赛后喊话
  "comeback.postGame.lines": {
    label: "postGame.title",
    place: QUICK,
    section: "postGame.title",
    help: "postGame.hint",
    more: "postGame.more",
    kind: "list",
    value: count((settings) => settings.comeback.postGame.lines.length),
  },
  "comeback.postGame.hotkey": {
    label: "postGame.hotkey",
    place: QUICK,
    section: "postGame.title",
    help: "postGame.hotkeyHint",
    synonyms: "search.syn.hotkey",
    kind: "hotkey",
    value: hotkey((settings) => settings.comeback.postGame.hotkey),
  },
  "comeback.postGame.interval": {
    label: "postGame.interval",
    place: QUICK,
    section: "postGame.title",
    help: "postGame.intervalHint",
    kind: "number",
    value: text((settings, t) => seconds(settings.comeback.postGame.intervalMs, t)),
  },
  // 快捷喊话 › 随机语句 and its shortcuts
  "comeback.lines": {
    label: "comeback.lines",
    place: QUICK,
    section: "comeback.lines",
    help: "comeback.linesHint",
    synonyms: "search.syn.lines",
    kind: "list",
    value: count((settings) => settings.comeback.lines.length),
  },
  "comeback.hotkey": {
    label: "comeback.hotkey",
    place: QUICK,
    section: "comeback.shortcuts",
    help: "comeback.hotkeyHint",
    synonyms: "search.syn.hotkey",
    kind: "hotkey",
    value: hotkey((settings) => settings.comeback.hotkey),
  },
  "comeback.allHotkey": {
    label: "comeback.allHotkey",
    place: QUICK,
    section: "comeback.shortcuts",
    help: "comeback.allHotkeyHint",
    synonyms: "search.syn.hotkey",
    kind: "hotkey",
    value: hotkey((settings) => settings.comeback.allHotkey),
  },
  // 快捷喊话 › 游戏内发送
  "comeback.inGame": {
    label: "comeback.inGame",
    place: QUICK,
    section: "comeback.gameSection",
    help: "comeback.inGameHint",
    more: "comeback.inGameMore",
    synonyms: "search.syn.inGame",
    kind: "switch",
    value: on((settings) => settings.comeback.inGame),
  },
  // 快捷喊话 › 自定义发送间隔
  "comeback.spacing": {
    label: "comeback.customSpacingOn",
    place: QUICK,
    section: "comeback.customSpacing",
    help: "comeback.customSpacingOnHint",
    synonyms: "search.syn.spacing",
    kind: "switch",
    value: on((settings) => settings.comeback.spacing.on),
  },
  "comeback.spacing.interval": {
    label: "comeback.customSpacingInterval",
    place: QUICK,
    section: "comeback.customSpacing",
    help: "comeback.customSpacingIntervalHint",
    kind: "number",
    value: text((settings, t) => seconds(settings.comeback.spacing.intervalMs, t)),
    parent: "comeback.spacing",
    shown: (settings) => settings.comeback.spacing.on,
    when: whenOn("comeback.customSpacingOn"),
  },
  // 快捷喊话 › 在线语录
  "action.libraryDownload": {
    label: "comeback.libraryState",
    place: QUICK,
    section: "comeback.library",
    synonyms: "search.syn.lines",
    kind: "action",
  },
  "comeback.library.use": {
    label: "comeback.libraryUse",
    place: QUICK,
    section: "comeback.library",
    help: "comeback.libraryUseHint",
    synonyms: "search.syn.lines",
    kind: "switch",
    value: on((settings) => settings.comeback.library.enabled),
  },
  "comeback.library.level": {
    label: "comeback.libraryLevel",
    place: QUICK,
    section: "comeback.library",
    kind: "choice",
    value: text((settings, t) => t(`comeback.level.${settings.comeback.library.level}`)),
    parent: "comeback.library.use",
    when: (t) => t("search.whenLibrary"),
  },
  // 快捷喊话 › 选人快捷语
  "comeback.phrases": {
    label: "phrase.list",
    place: PHRASES,
    section: "phrase.list",
    help: "phrase.listHint",
    more: "phrase.listMore",
    kind: "list",
    value: count((settings) => settings.comeback.phrases.length),
  },
  "comeback.phraseHotkey": {
    label: "phrase.hotkey",
    place: PHRASES,
    section: "phrase.trade",
    help: "phrase.hotkeyHint",
    synonyms: "search.syn.hotkey",
    kind: "hotkey",
    value: hotkey((settings) => settings.comeback.phraseHotkey),
  },
  "comeback.trade.onAsk": {
    label: "phrase.tradeAsk",
    place: PHRASES,
    section: "phrase.trade",
    kind: "switch",
    value: on((settings) => settings.comeback.trade.onAsk),
  },
  "comeback.trade.onDone": {
    label: "phrase.tradeDone",
    place: PHRASES,
    section: "phrase.trade",
    help: "phrase.tradeDoneHint",
    kind: "switch",
    value: on((settings) => settings.comeback.trade.onDone),
  },
  "comeback.trade.thanks": {
    label: "phrase.thanks",
    place: PHRASES,
    section: "phrase.trade",
    kind: "text",
  },

  // 战绩 › 更多 › 显示 (a popover: a jump opens it first)
  "history.hideCustom": {
    label: "history.hideCustom",
    place: HISTORY,
    section: "history.filter.more",
    help: "history.filter.displayHint",
    kind: "switch",
    value: on((settings) => settings.history.hideCustomGames),
    when: whenHistory,
  },
  // 战绩 › 更多 › 分享图: where the share dialog starts each time.
  "general.share.ownName": {
    label: "settings.share.ownName",
    place: HISTORY,
    section: "history.filter.more",
    group: "settings.share",
    help: "settings.share.ownNameHint",
    synonyms: "search.syn.share",
    kind: "switch",
    value: on((settings) => settings.history.share.ownName),
    when: whenHistory,
  },
  "general.share.otherNames": {
    label: "settings.share.otherNames",
    place: HISTORY,
    section: "history.filter.more",
    group: "settings.share",
    help: "settings.share.otherNamesHint",
    synonyms: "search.syn.share",
    kind: "switch",
    value: on((settings) => settings.history.share.otherNames),
    when: whenHistory,
  },
  "general.share.card": {
    label: "settings.share.card",
    place: HISTORY,
    section: "history.filter.more",
    group: "settings.share",
    help: "settings.share.cardHint",
    synonyms: "search.syn.share",
    kind: "choice",
    value: text((settings, t) => t(`share.card.${settings.history.share.card}`)),
    when: whenHistory,
  },

  // 玩家标记 › 提醒 (the page's right column, outside the connection check)
  "marks.alert": {
    label: "marks.alert",
    place: MARKS,
    section: "marks.alertSection",
    help: "marks.alertHint",
    synonyms: "search.syn.marks",
    kind: "switch",
    value: on((settings) => settings.marks.alert),
  },
  "marks.alertTags": {
    label: "marks.alertTags",
    place: MARKS,
    section: "marks.alertSection",
    help: "marks.alertTagsHint",
    synonyms: "search.syn.marks",
    kind: "list",
    value: text((settings, t) => marksText(settings, t)),
  },
  "marks.enemies": {
    label: "marks.enemies",
    place: MARKS,
    section: "marks.alertSection",
    help: "marks.enemiesHint",
    synonyms: "search.syn.marks",
    kind: "switch",
    value: on((settings) => settings.marks.enemies),
  },
  "marks.highlight": {
    label: "marks.highlight",
    place: MARKS,
    section: "marks.alertSection",
    help: "marks.highlightHint",
    synonyms: "search.syn.marks",
    kind: "switch",
    value: on((settings) => settings.marks.highlight),
  },
  // 设置 › 外观
  "appearance.theme": {
    label: "settings.theme",
    place: APPEARANCE,
    section: "settings.appearance",
    synonyms: "search.syn.theme",
    kind: "choice",
    value: text((settings, t) => t(`settings.theme.${settings.appearance.theme}`)),
  },
  "appearance.accent": {
    label: "settings.accent",
    place: APPEARANCE,
    section: "settings.appearance",
    synonyms: "search.syn.theme",
    kind: "choice",
    value: text((settings, t) => t(`settings.accent.${settings.appearance.accent}`)),
  },
  "appearance.cover": {
    label: "settings.cover",
    place: APPEARANCE,
    section: "settings.appearance",
    help: "settings.coverHint",
    synonyms: "search.syn.cover",
    kind: "choice",
    value: text((settings, t) => t(`settings.cover.${settings.appearance.cover}`)),
  },
  "appearance.clientTheme": {
    label: "settings.clientTheme",
    place: APPEARANCE,
    section: "settings.appearance",
    help: "settings.clientThemeHint",
    synonyms: "search.syn.theme",
    kind: "choice",
    value: text(({ appearance }, t) =>
      appearance.clientTheme === null
        ? t("settings.clientTheme.follow")
        : t(`settings.theme.${appearance.clientTheme}`),
    ),
  },
  "appearance.density": {
    label: "settings.density",
    place: APPEARANCE,
    section: "settings.appearance",
    kind: "choice",
    value: text((settings, t) => t(`settings.density.${settings.appearance.density}`)),
  },
  "appearance.fontSize": {
    label: "settings.fontSize",
    place: APPEARANCE,
    section: "settings.appearance",
    kind: "choice",
    value: text((settings) => String(settings.appearance.fontSize)),
  },
  "appearance.reduceMotion": {
    label: "settings.reduceMotion",
    place: APPEARANCE,
    section: "settings.appearance",
    help: "settings.reduceMotionHint",
    kind: "switch",
    value: on((settings) => settings.appearance.reduceMotion),
  },
  // 设置 › 通用
  "general.language": {
    label: "settings.language",
    place: GENERAL,
    section: "settings.general",
    synonyms: "search.syn.language",
    kind: "choice",
    value: text((settings) => (settings.general.language === "en" ? "English" : "简体中文")),
  },
  "general.closeToTray": {
    label: "settings.closeToTray",
    place: GENERAL,
    section: "settings.general",
    help: "settings.closeToTrayHint",
    synonyms: "search.syn.tray",
    kind: "switch",
    value: on((settings) => settings.general.closeToTray),
  },
  "general.hotkey": {
    label: "social.hotkey",
    place: GENERAL,
    section: "settings.general",
    help: "social.hotkeyHint",
    synonyms: "search.syn.hotkey",
    kind: "hotkey",
    value: hotkey((settings) => settings.general.hotkey),
  },
  "general.autostart": {
    label: "settings.autostart",
    place: GENERAL,
    section: "settings.general",
    help: "settings.autostartHint",
    synonyms: "search.syn.autostart",
    kind: "switch",
  },
  // 设置 › 评级
  "rating.scheme": {
    label: "rating.scheme",
    place: RATING,
    section: "settings.rating",
    synonyms: "search.syn.rating",
    kind: "choice",
    value: text((settings, t) => t(`rating.scheme.${settings.automation.callout.tiers}`)),
  },
  "rating.customTiers": {
    label: "rating.customTiers",
    place: RATING,
    section: "settings.rating",
    help: "rating.customTiersHint",
    kind: "list",
    value: count((settings) => settings.automation.callout.customTiers.filter(Boolean).length),
    parent: "rating.scheme",
    shown: (settings) => settings.automation.callout.tiers === "custom",
    when: whenChoice("rating.scheme", "rating.scheme.custom"),
  },
  "rating.titles": {
    label: "rating.titles",
    place: RATING,
    section: "settings.rating",
    help: "rating.titlesHint",
    synonyms: "search.syn.titles",
    kind: "switch",
    value: on((settings) => settings.general.titles),
  },
  // 设置 › 关于
  "action.whatsNew": {
    label: "settings.whatsNew",
    place: ABOUT,
    section: "settings.about",
    help: "settings.whatsNewHint",
    kind: "action",
  },
  "action.relaunch": {
    label: "connection.relaunch",
    place: ABOUT,
    section: "settings.about",
    synonyms: "search.syn.relaunch",
    kind: "action",
  },
  "action.openLogs": {
    label: "settings.openLogs",
    place: ABOUT,
    section: "settings.about",
    kind: "action",
  },
  "action.clearCache": {
    label: "storage.clear",
    place: ABOUT,
    section: "settings.about",
    help: "storage.hint",
    synonyms: "search.syn.cache",
    kind: "action",
  },
  // 设置 › 关于 › 存储空间 › 战绩缓存
  "history.store": {
    label: "storage.history.switch",
    place: ABOUT,
    section: "settings.about",
    group: "storage.history.title",
    help: "storage.history.hint",
    synonyms: "search.syn.historyStore",
    kind: "switch",
    value: on((settings) => settings.history.store.enabled),
  },
  "history.storeCap": {
    label: "storage.history.capLabel",
    place: ABOUT,
    section: "settings.about",
    group: "storage.history.title",
    help: "storage.history.rule",
    synonyms: "search.syn.historyStore",
    kind: "choice",
    value: text((settings) => capText(settings.history.store.capMb)),
    parent: "history.store",
    shown: (settings) => settings.history.store.enabled,
    when: whenOn("storage.history.switch"),
  },
  "action.clearHistoryStore": {
    label: "storage.history.clear",
    place: ABOUT,
    section: "settings.about",
    group: "storage.history.title",
    help: "storage.history.confirmClearHint",
    synonyms: "search.syn.historyStore",
    kind: "action",
    parent: "history.store",
    shown: (settings) => settings.history.store.enabled,
    when: whenOn("storage.history.switch"),
  },
  "action.checkUpdate": {
    label: "settings.checkUpdate",
    place: ABOUT,
    section: "settings.about",
    synonyms: "search.syn.update",
    kind: "action",
  },
  "about.autoUpdate": {
    label: "settings.autoUpdate",
    place: ABOUT,
    section: "settings.about",
    help: "settings.autoUpdateHint",
    synonyms: "search.syn.update",
    kind: "switch",
    value: on((settings) => settings.general.autoUpdate),
  },
  "action.community": {
    label: "settings.community",
    place: ABOUT,
    section: "settings.about",
    kind: "action",
  },
  // 设置 › 关于 › 公众号: 显示二维码, never a prompt.
  "action.wechat": {
    label: "settings.wechat",
    place: ABOUT,
    section: "settings.about",
    help: "settings.wechatHint",
    synonyms: "search.syn.wechat",
    kind: "action",
  },
  "action.diagnostics": {
    label: "diag.title",
    place: ABOUT,
    section: "settings.about",
    help: "diag.hint",
    kind: "action",
  },
} satisfies Record<string, Spec>;

export type SettingId = keyof typeof SPECS;

export interface SettingEntry extends Spec {
  id: SettingId;
}

export const SETTINGS: readonly SettingEntry[] = (Object.keys(SPECS) as SettingId[]).map((id) => ({
  id,
  ...(SPECS[id] as Spec),
}));

const BY_ID = new Map<string, SettingEntry>(SETTINGS.map((entry) => [entry.id, entry]));

export function isSettingId(value: string): value is SettingId {
  return BY_ID.has(value);
}

export function settingEntry(id: SettingId): SettingEntry {
  const entry = BY_ID.get(id);
  if (!entry) throw new Error(`no setting ${id}`);
  return entry;
}

/** The page a row is on, or `settings` for the dialog's. */
export function pageOf(entry: SettingEntry): Page | "settings" {
  return "section" in entry.place ? "settings" : entry.place.page;
}

const PAGE_NAME: Record<Exclude<Page, "overview" | "live">, MessageKey> = {
  automation: "nav.automation",
  tools: "nav.tools",
  plugin: "nav.plugin",
  comeback: "nav.comeback",
  history: "nav.history",
  marks: "nav.marks",
};

/** A page's name as the sidebar says it. */
export function pageName(page: Page | "settings", t: Translate): string {
  if (page === "settings") return t("settings.title");
  if (page === "overview") return t("nav.overview");
  if (page === "live") return t("nav.live");
  return t(PAGE_NAME[page]);
}

/** Where a row lives, as the window names it: page › (tab ›) section › (group ›) and, with `row`,
 *  the row's own label. A section named as its row (段位伪装 › 段位伪装) says it once. */
export function pathOf(id: SettingId, t: Translate, { row = true } = {}): string[] {
  const entry = settingEntry(id);
  const parts = [pageName(pageOf(entry), t)];
  if ("tab" in entry.place && entry.place.tab === "phrases") parts.push(t("phrase.title"));
  parts.push(t(entry.section));
  if (entry.group) parts.push(t(entry.group));
  const label = t(entry.label);
  if (row && label !== parts.at(-1)) parts.push(label);
  return parts;
}

/** The row's current value, where it is one the settings hold. */
export function valueOf(id: SettingId, settings: Settings, t: Translate): SettingValue | null {
  return settingEntry(id).value?.(settings, t) ?? null;
}

/** Where a jump lands for these settings: the row itself, or the first row above it that is drawn
 *  (`parent`), each in the order to look for them. */
export function landingOf(id: SettingId, settings: Settings): SettingId[] {
  const chain: SettingId[] = [];
  let next: SettingId | undefined = id;
  while (next) {
    const entry = settingEntry(next);
    if (entry.shown?.(settings) !== false) chain.push(next);
    next = entry.parent as SettingId | undefined;
  }
  return chain;
}

/** Whether a row holds a setting: not an action. */
export function isSetting(entry: SettingEntry): boolean {
  return entry.kind !== "action";
}

/** How many settings (not actions) each page and the dialog hold. */
export function countsByPage(): Map<Page | "settings", number> {
  const counts = new Map<Page | "settings", number>();
  for (const entry of SETTINGS) {
    if (!isSetting(entry)) continue;
    const page = pageOf(entry);
    counts.set(page, (counts.get(page) ?? 0) + 1);
  }
  return counts;
}
