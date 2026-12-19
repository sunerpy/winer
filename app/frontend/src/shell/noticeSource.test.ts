// Every notice the core sends names the setting behind it, and a failure a setting or the rights
// explain names what fixes it; one that timing explains names its source alone.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import type { CalloutSkip, NoticeKind, Settings } from "@winer/shared";
import { describe, expect, it } from "vitest";

import { DEFAULT_SETTINGS } from "../lib/demo";
import { translate } from "../lib/i18n";
import { isSettingId } from "../lib/settingsIndex";
import { PAGE_ORDER } from "./navigation";
import { linkTitle, noticeLinks, noticeText } from "./notices";
import { FAILED_ACTIONS, noticeSource } from "./noticeSource";

const zh = (key: Parameters<typeof translate>[1], params?: Record<string, string | number>) =>
  translate("zh-CN", key, params);

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../../..");

/** The Rust files under `dir`. */
function rust(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return rust(path);
    return name.endsWith(".rs") ? [path] : [];
  });
}

/** One action as the Rust code writes it: a string, or an `if` choosing between two. */
const ACTION = /^(?:"(\w+)"|if [^{]*\{\s*"(\w+)"\s*\}\s*else\s*\{\s*"(\w+)"\s*\})\s*\.into\(\)/;

/** Every `failed.action` the core and the shell send: each `Failed { action: …` they build. One
 *  the scan cannot read fails the test rather than going unchecked. */
function sentActions(): Set<string> {
  const actions = new Set<string>();
  const files = [...rust(join(ROOT, "crates/core/src")), ...rust(join(ROOT, "app/src-tauri/src"))];
  for (const file of files) {
    const code = readFileSync(file, "utf8");
    // The enum's own field (`action: String`) is not a value.
    for (const match of code.matchAll(/Failed \{\s*action:(?!\s*String\b)\s*/g)) {
      const value = ACTION.exec(code.slice(match.index + match[0].length));
      expect(value, `${file}: an action the scan cannot read`).not.toBeNull();
      for (const action of value?.slice(1) ?? []) if (action) actions.add(action);
    }
  }
  return actions;
}

/** One notice of every kind: the compiler names a kind left out. */
const SAMPLES: { [K in NoticeKind["kind"]]: Extract<NoticeKind, { kind: K }> } = {
  accepted: { kind: "accepted" },
  declared: { kind: "declared", championId: 103 },
  picked: { kind: "picked", championId: 103, locked: true },
  banned: { kind: "banned", championId: 157 },
  playedAgain: { kind: "playedAgain" },
  swapped: { kind: "swapped", championId: 157 },
  calledOut: { kind: "calledOut", lines: 1 },
  presenceRestored: { kind: "presenceRestored", availability: "away" },
  presenceRefused: { kind: "presenceRefused" },
  foreignLoader: { kind: "foreignLoader", program: "Pengu Loader", yielded: true },
  diagnosticsFailed: { kind: "diagnosticsFailed", version: "16.24", failed: 1 },
  failed: { kind: "failed", action: "swap", message: "the client said no" },
  detailsFullScreen: { kind: "detailsFullScreen" },
  loadoutApplied: {
    kind: "loadoutApplied",
    championId: 157,
    runes: "mine",
    spells: "mine",
    noPage: false,
    kept: [],
  },
  itemSetWritten: { kind: "itemSetWritten", championId: 157, origin: "recommended" },
  itemSetsFull: { kind: "itemSetsFull" },
  rewardsClaimed: { kind: "rewardsClaimed", claimed: 2, left: 0 },
  rewardsFailed: { kind: "rewardsFailed", failed: 1 },
  typedInGame: { kind: "typedInGame", lines: 2 },
  typingStopped: { kind: "typingStopped", lines: 1, reason: "notInFront" },
  calloutSkipped: { kind: "calloutSkipped", reason: "inGameOff" },
  comebackSent: { kind: "comebackSent", place: "team", messages: 1, message: null },
  comebackStopped: {
    kind: "comebackStopped",
    place: "team",
    sent: 0,
    reason: "busy",
    message: null,
  },
  comebackSkipped: {
    kind: "comebackSkipped",
    place: "champSelect",
    reason: "noLines",
    message: null,
    spacingMs: null,
  },
  phraseSent: { kind: "phraseSent", trigger: "shortcut" },
  phraseSkipped: { kind: "phraseSkipped", reason: "tooSoon", trigger: "shortcut", spacingMs: null },
  postGameSent: { kind: "postGameSent", lines: 2 },
  postGameStopped: { kind: "postGameStopped", sent: 1, total: 2, reason: "notInFront" },
  postGameSkipped: { kind: "postGameSkipped", reason: "noLines" },
  markedPlayers: { kind: "markedPlayers", allies: 1, enemies: 1 },
};

const settings: Settings = structuredClone(DEFAULT_SETTINGS);
const pages: readonly string[] = PAGE_ORDER;

describe("notice sources", () => {
  it("maps every kind to a registered row or a page", () => {
    for (const kind of Object.values(SAMPLES)) {
      const { source, fix } = noticeSource(kind, settings);
      expect(source, kind.kind).not.toBeNull();
      expect(isSettingId(source ?? "") || pages.includes(source ?? ""), kind.kind).toBe(true);
      if (fix?.kind === "setting")
        expect(isSettingId(fix.target) || pages.includes(fix.target), kind.kind).toBe(true);
    }
  });

  it("maps every action a failure names, and names the automation in its line", () => {
    for (const [action, { source }] of Object.entries(FAILED_ACTIONS)) {
      expect(noticeSource({ kind: "failed", action, message: "x" }, settings).source, action).toBe(
        source,
      );
    }
    expect(noticeText(SAMPLES.failed, zh, null)).toBe("自动换心愿英雄没有成功：the client said no");
    // An action winer does not know keeps the general line, and has no source to link.
    const unknown: NoticeKind = { kind: "failed", action: "other", message: "x" };
    expect(noticeText(unknown, zh, null)).toBe("自动操作失败：x");
    expect(noticeSource(unknown, settings)).toEqual({ source: null, fix: null });
  });

  it("maps every action the core and the shell send in a failure", () => {
    const sent = sentActions();
    // The scan finds the two-armed ones too: a pick or a ban, a quick message or a random line.
    for (const action of ["accept", "ban", "pick", "comeback", "message"])
      expect(sent.has(action), action).toBe(true);
    for (const action of sent) expect(FAILED_ACTIONS[action], action).toBeDefined();
    const failed = (action: string): NoticeKind => ({ kind: "failed", action, message: "x" });
    expect(noticeSource(failed("comeback"), settings).source).toBe("comeback.lines");
    expect(noticeSource(failed("message"), settings).source).toBe("comeback.messages");
    expect(noticeText(failed("comeback"), zh, null)).toBe("随机语句没有成功：x");
    expect(noticeText(failed("message"), zh, null)).toBe("快捷消息没有成功：x");
  });

  it("sends a failure a setting explains to that setting, and one the rights explain to the restart", () => {
    const callout = (reason: CalloutSkip) =>
      noticeSource({ kind: "calloutSkipped", reason }, settings);
    expect(callout("inGameOff")).toEqual({
      source: "automation.callout.hotkey",
      fix: { kind: "setting", target: "automation.callout.inGame", verb: "open" },
    });
    expect(callout("needsAdmin").fix).toEqual({ kind: "relaunch" });
    expect(callout("blocked").fix).toEqual({ kind: "relaunch" });
    for (const reason of ["notNow", "nothingToSay", "notInFront", "busy", "unsupported"] as const)
      expect(callout(reason).fix, reason).toBeNull();

    const comeback = (reason: CalloutSkip, message: number | null = null) =>
      noticeSource(
        { kind: "comebackSkipped", place: "team", reason, message, spacingMs: null },
        settings,
      );
    expect(comeback("noLines").fix).toEqual({
      kind: "setting",
      target: "comeback.lines",
      verb: "add",
    });
    expect(comeback("inGameOff").fix).toEqual({
      kind: "setting",
      target: "comeback.inGame",
      verb: "open",
    });
    expect(comeback("needsAdmin").fix).toEqual({ kind: "relaunch" });
    // Too soon is timing: only the source, never the risky spacing switch.
    expect(comeback("tooSoon")).toEqual({ source: "comeback.lines", fix: null });
    expect(comeback("busy", 0)).toEqual({ source: "comeback.messages", fix: null });

    expect(noticeSource(SAMPLES.postGameSkipped, settings).fix).toEqual({
      kind: "setting",
      target: "comeback.postGame.lines",
      verb: "add",
    });
    // 赛后喊话 is typed into the game: the Quick chat page's switch, then the rights.
    const postGame = (reason: CalloutSkip) =>
      noticeSource({ kind: "postGameSkipped", reason }, settings);
    expect(postGame("inGameOff")).toEqual({
      source: "comeback.postGame.hotkey",
      fix: { kind: "setting", target: "comeback.inGame", verb: "open" },
    });
    expect(postGame("needsAdmin").fix).toEqual({ kind: "relaunch" });
    for (const reason of ["notNow", "notInFront", "busy", "unsupported"] as const)
      expect(postGame(reason), reason).toEqual({ source: "comeback.postGame.hotkey", fix: null });
    expect(noticeSource(SAMPLES.postGameStopped, settings)).toEqual({
      source: "comeback.postGame.hotkey",
      fix: null,
    });
    expect(noticeSource(SAMPLES.phraseSkipped, settings)).toEqual({
      source: "comeback.phraseHotkey",
      fix: null,
    });
  });

  it("follows the switch that sent a phrase, the half that came from the recommendation", () => {
    expect(noticeSource({ kind: "phraseSent", trigger: "asked" }, settings).source).toBe(
      "comeback.trade.onAsk",
    );
    expect(noticeSource({ kind: "phraseSent", trigger: "done" }, settings).source).toBe(
      "comeback.trade.onDone",
    );
    expect(noticeSource({ ...SAMPLES.loadoutApplied, runes: "recommended" }, settings).source).toBe(
      "automation.loadout.recommended",
    );
    expect(noticeSource(SAMPLES.loadoutApplied, settings).source).toBe("automation.loadout");
    // The client's own recommended pages come only through the recommendation.
    expect(noticeSource({ ...SAMPLES.loadoutApplied, runes: "client" }, settings).source).toBe(
      "automation.loadout.recommended",
    );
    expect(
      noticeSource({ ...SAMPLES.loadoutApplied, runes: null, spells: "client" }, settings).source,
    ).toBe("automation.loadout.recommended");
    expect(
      noticeSource({ kind: "itemSetWritten", championId: 1, origin: "mine" }, settings).source,
    ).toBe("automation.loadout");
    expect(noticeSource(SAMPLES.itemSetWritten, settings).source).toBe("automation.itemSets");
  });

  it("points a refused presence at the one switch that is on, or the Tools page for both", () => {
    const withRules = (remember: boolean, disguise: boolean): Settings => ({
      ...settings,
      profile: {
        presence: { ...settings.profile.presence, remember },
        rankDisguise: { ...settings.profile.rankDisguise, enabled: disguise },
      },
    });
    expect(noticeSource(SAMPLES.presenceRefused, withRules(true, false)).source).toBe(
      "tools.presence.remember",
    );
    expect(noticeSource(SAMPLES.presenceRefused, withRules(false, true)).source).toBe(
      "tools.rankDisguise",
    );
    expect(noticeSource(SAMPLES.presenceRefused, withRules(true, true))).toEqual({
      source: "tools",
      fix: { kind: "setting", target: "tools", verb: "view" },
    });
  });

  it("reads the link as the window names the place", () => {
    expect(noticeLinks(SAMPLES.swapped, settings, zh)).toEqual({
      link: {
        target: "automation.bench",
        label: "自动化 › 备选席 › 自动换心愿英雄",
        tone: "path",
      },
      relaunch: false,
    });
    expect(noticeLinks(SAMPLES.comebackSkipped, settings, zh).link).toEqual({
      target: "comeback.lines",
      label: "去添加 · 快捷喊话 › 随机语句",
      tone: "fix",
    });
    expect(
      noticeLinks({ kind: "calloutSkipped", reason: "needsAdmin" }, settings, zh),
    ).toMatchObject({
      link: { target: "automation.callout.hotkey", tone: "path" },
      relaunch: true,
    });
  });

  it("titles a link with the place alone, and says it leaves the Live page only for another page", () => {
    expect(linkTitle("comeback.lines", "overview", zh)).toBe("前往 快捷喊话 › 随机语句");
    expect(linkTitle("automation.bench", "live", zh)).toBe(
      "前往 自动化 › 备选席 › 自动换心愿英雄，会离开对局页",
    );
    expect(linkTitle("tools", "live", zh)).toBe("前往 工具，会离开对局页");
    // The settings dialog opens over the Live page.
    expect(linkTitle("action.diagnostics", "live", zh)).toBe(
      `前往 设置 › 关于 › ${zh("diag.title")}`,
    );
    // A row of the Live page's own (match details, from its notice in the game) is scrolled to.
    expect(linkTitle("general.detailsHotkey", "live", zh)).toBe(
      "前往 对局 › 对局详情 › 对局详情快捷键",
    );
    expect(linkTitle("live", "live", zh)).toBe("前往 对局");
  });
});
