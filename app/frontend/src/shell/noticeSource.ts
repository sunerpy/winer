// Which setting made winer do what a notice reports (its source), and, for a failure that a
// setting or an action would have prevented, what fixes it. The activity feed, its toasts and the
// search's 刚刚发生 all read this one map, so they go to the same row. A failure that only timing
// explains (too soon, a line still being typed, the game not in front) names its source alone:
// nobody is sent to change a risky switch for it.
import type { CalloutSkip, LoadoutOrigin, NoticeKind, Settings } from "@winer/shared";

import type { MessageKey, Translate } from "../lib/i18n";
import { type SettingId, isSettingId, pageName, pathOf } from "../lib/settingsIndex";
import type { JumpTarget } from "./navigation";

/** How a link to a fix reads: 去打开, 去设置, 去添加, 去查看. */
export type FixVerb = "open" | "set" | "add" | "view";

/** What fixes a failure: a row to go to, or the restart as administrator itself. */
export type NoticeFix =
  | { kind: "setting"; target: JumpTarget; verb: FixVerb }
  | { kind: "relaunch" };

export interface NoticeSource {
  source: JumpTarget | null;
  fix: NoticeFix | null;
}

/** What a failed automation (`failed.action`) is called, and where it is set. */
export const FAILED_ACTIONS: Record<string, { name: MessageKey; source: SettingId }> = {
  accept: { name: "auto.accept", source: "automation.accept" },
  pick: { name: "auto.pick", source: "automation.pick" },
  ban: { name: "auto.ban", source: "automation.ban" },
  swap: { name: "auto.bench", source: "automation.bench" },
  playAgain: { name: "auto.playAgain", source: "automation.playAgain" },
  callout: { name: "auto.section.callout", source: "automation.callout" },
  // The Quick chat page's shortcuts in champ select: a random line, or a quick message.
  comeback: { name: "comeback.lines", source: "comeback.lines" },
  message: { name: "comeback.quick", source: "comeback.messages" },
  rankDisguise: { name: "profile.rank.title", source: "tools.rankDisguise" },
  phrase: { name: "phrase.list", source: "comeback.phraseHotkey" },
  claimRewards: { name: "rewards.auto", source: "tools.rewards.auto" },
  loadout: { name: "loadout.rule", source: "automation.loadout" },
  itemSet: { name: "loadout.itemSets", source: "automation.itemSets" },
};

const relaunch: NoticeFix = { kind: "relaunch" };
const go = (target: JumpTarget, verb: FixVerb): NoticeFix => ({ kind: "setting", target, verb });

/** The callout's shortcut: what fixes a press that typed nothing. Timing and the game's window
 *  are not configuration, so they have no fix. */
function calloutFix(reason: CalloutSkip): NoticeFix | null {
  switch (reason) {
    case "inGameOff":
      return go("automation.callout.inGame", "open");
    case "needsAdmin":
    case "blocked":
      return relaunch;
    default:
      return null;
  }
}

/** The Quick chat page's shortcuts: no lines, typing off, or the rights. */
function comebackFix(reason: CalloutSkip): NoticeFix | null {
  switch (reason) {
    case "noLines":
      return go("comeback.lines", "add");
    case "inGameOff":
      return go("comeback.inGame", "open");
    case "needsAdmin":
    case "blocked":
      return relaunch;
    default:
      return null;
  }
}

/** 赛后喊话's shortcut: no sentence, typing off, or the rights. */
function postGameFix(reason: CalloutSkip): NoticeFix | null {
  switch (reason) {
    case "noLines":
      return go("comeback.postGame.lines", "add");
    case "inGameOff":
      return go("comeback.inGame", "open");
    case "needsAdmin":
    case "blocked":
      return relaunch;
    default:
      return null;
  }
}

const only = (source: JumpTarget): NoticeSource => ({ source, fix: null });

/** The setting behind `kind`, and its fix where it failed for want of one. */
export function noticeSource(kind: NoticeKind, settings: Settings): NoticeSource {
  switch (kind.kind) {
    case "accepted":
      return only("automation.accept");
    case "declared":
      return only("automation.pick.declare");
    case "picked":
      return only("automation.pick");
    case "banned":
      return only("automation.ban");
    case "playedAgain":
      return only("automation.playAgain");
    // Only the wishlist's own swaps say so; a swap the player clicked sends no notice.
    case "swapped":
      return only("automation.bench");
    case "calledOut":
      return only("automation.callout");
    case "typedInGame":
      return only("automation.callout.inGame");
    case "typingStopped":
    case "calloutSkipped":
      return { source: "automation.callout.hotkey", fix: calloutFix(kind.reason) };
    case "comebackSent":
      return only(kind.message === null ? "comeback.lines" : "comeback.messages");
    case "comebackStopped":
    case "comebackSkipped":
      return {
        source: kind.message === null ? "comeback.lines" : "comeback.messages",
        fix: comebackFix(kind.reason),
      };
    case "phraseSent":
    case "phraseSkipped":
      // Every reason a phrase stays unsent says what to do in its own words.
      return only(
        kind.trigger === "asked"
          ? "comeback.trade.onAsk"
          : kind.trigger === "done"
            ? "comeback.trade.onDone"
            : "comeback.phraseHotkey",
      );
    case "postGameSent":
      return only("comeback.postGame.hotkey");
    case "postGameStopped":
    case "postGameSkipped":
      return { source: "comeback.postGame.hotkey", fix: postGameFix(kind.reason) };
    // The client's own pages come only through the recommendation, as winer's numbers do.
    case "loadoutApplied": {
      const recommended = (origin: LoadoutOrigin | null) =>
        origin === "recommended" || origin === "client";
      return only(
        recommended(kind.runes) || recommended(kind.spells)
          ? "automation.loadout.recommended"
          : "automation.loadout",
      );
    }
    case "itemSetWritten":
      return only(kind.origin === "mine" ? "automation.loadout" : "automation.itemSets");
    // The client's list is full: the notice says to delete some in the client.
    case "itemSetsFull":
      return only("automation.itemSets");
    case "rewardsClaimed":
      return only("tools.rewards.auto");
    case "rewardsFailed":
      return { source: "tools.rewards.auto", fix: go("tools.rewards.auto", "view") };
    case "presenceRestored":
      return only("tools.presence.remember");
    case "presenceRefused": {
      const { presence, rankDisguise } = settings.profile;
      const source: JumpTarget =
        presence.remember && !rankDisguise.enabled
          ? "tools.presence.remember"
          : rankDisguise.enabled && !presence.remember
            ? "tools.rankDisguise"
            : "tools";
      return { source, fix: go(source, "view") };
    }
    case "foreignLoader":
      return only("plugin.penguIfeo");
    case "diagnosticsFailed":
      return { source: "action.diagnostics", fix: go("action.diagnostics", "view") };
    // The game's window mode fixes it, which the notice says.
    case "detailsFullScreen":
      return only("general.detailsHotkey");
    case "failed":
      return { source: FAILED_ACTIONS[kind.action]?.source ?? null, fix: null };
    // 玩家标记: the alert's own switch; the toast's 查看 goes to the Live page, which lists them.
    case "markedPlayers":
      return only("marks.alert");
  }
}

/** Where a link goes, in the window's words: page › section › row, or the page alone. */
export function targetPath(target: JumpTarget, t: Translate, row = true): string {
  return isSettingId(target) ? pathOf(target, t, { row }).join(" › ") : pageName(target, t);
}

/** A fix's link, as it reads: 去打开 · 自动化 › 配装推荐. */
export function fixLabel(fix: Extract<NoticeFix, { kind: "setting" }>, t: Translate): string {
  return `${t(`source.fix.${fix.verb}`)} · ${targetPath(fix.target, t)}`;
}
