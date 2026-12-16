import type { CalloutSkip, NoticeKind } from "@winer/shared";
import { describe, expect, it } from "vitest";

import { translate } from "../lib/i18n";
import { zhCN } from "../lib/i18n/zh-CN";
import { isFailure, noticeText } from "./notices";

describe("notices", () => {
  const zh = (kind: NoticeKind) =>
    noticeText(kind, (key, params) => translate("zh-CN", key, params), null);
  const en = (kind: NoticeKind) =>
    noticeText(kind, (key, params) => translate("en", key, params), null);

  it("says why match details did not show over a game in full screen, as a failure", () => {
    const kind: NoticeKind = { kind: "detailsFullScreen" };
    expect(zh(kind)).toBe(
      "对局详情不再在全屏游戏上弹出：弹出时游戏退出了全屏或最小化。把游戏的窗口模式改成「无边框」后就能用，重启 winer 后会再试一次全屏。",
    );
    expect(en(kind)).toContain("borderless");
    expect(isFailure(kind)).toBe(true);
  });

  it("says what the callout's shortcut did, and why it sent nothing", () => {
    expect(zh({ kind: "typedInGame", lines: 3 })).toBe("已在游戏聊天输入 3 条喊话");
    expect(zh({ kind: "calledOut", lines: 6 })).toBe("已发送 6 条战力喊话");
    expect(zh({ kind: "typingStopped", lines: 1, reason: "notInFront" })).toBe(
      "喊话输入到一半停下了：游戏窗口不在前台（已发送 1 条）",
    );
    expect(zh({ kind: "calloutSkipped", reason: "inGameOff" })).toBe(
      "喊话没有发送：游戏内发送未开启",
    );
    expect(en({ kind: "calloutSkipped", reason: "notInFront" })).toBe(
      "Callout not sent: the game's window is not in front",
    );
    const reasons: CalloutSkip[] = [
      "notNow",
      "nothingToSay",
      "inGameOff",
      "notInFront",
      "blocked",
      "unsupported",
      "needsAdmin",
      "noLines",
      "tooSoon",
      "busy",
    ];
    for (const reason of reasons) {
      const text = zh({ kind: "calloutSkipped", reason });
      expect(text, reason).not.toContain("callout.skip");
      expect(en({ kind: "calloutSkipped", reason }), reason).not.toContain("callout.skip");
      expect(isFailure({ kind: "calloutSkipped", reason }), "drawn as a failure").toBe(true);
    }
    expect(isFailure({ kind: "typedInGame", lines: 2 })).toBe(false);
    expect(zh({ kind: "calloutSkipped", reason: "needsAdmin" })).toBe(
      "喊话没有发送：游戏以管理员身份运行而 winer 不是，模拟的按键会被系统丢弃；以管理员身份重启 winer 后再试",
    );
    expect(zh({ kind: "calloutSkipped", reason: "busy" })).toBe("喊话没有发送：上一句还没发完");
  });

  it("says which line went where, where it stopped with how much was sent, and why not", () => {
    // A random line (message: null).
    expect(zh({ kind: "comebackSent", place: "champSelect", messages: 1, message: null })).toBe(
      "已把随机语句发到选人聊天",
    );
    expect(zh({ kind: "comebackSent", place: "team", messages: 1, message: null })).toBe(
      "已把随机语句发到队伍",
    );
    expect(zh({ kind: "comebackSent", place: "all", messages: 2, message: null })).toBe(
      "已把随机语句发到全体，分成 2 条消息",
    );
    expect(en({ kind: "comebackSent", place: "all", messages: 1, message: null })).toBe(
      "Sent a random line to everyone",
    );
    expect(
      zh({ kind: "comebackStopped", place: "team", sent: 1, reason: "notInFront", message: null }),
    ).toBe("随机语句输入到一半停下了：游戏窗口不在前台（已发到队伍 1 条）");
    expect(
      en({ kind: "comebackStopped", place: "all", sent: 2, reason: "notInFront", message: null }),
    ).toBe(
      "The random line stopped part of the way: the game's window is not in front (2 sent to everyone)",
    );
    expect(
      zh({
        kind: "comebackSkipped",
        place: "all",
        reason: "tooSoon",
        message: null,
        spacingMs: 3000,
      }),
    ).toBe("随机语句没有发到全体：离上一句还不到 3 秒");
    expect(
      zh({
        kind: "comebackSkipped",
        place: "champSelect",
        reason: "noLines",
        message: null,
        spacingMs: null,
      }),
    ).toBe(
      "随机语句没有发到选人聊天：没有可以发的语句：在「快捷喊话」页添加，或下载并打开在线语录",
    );
    expect(
      en({
        kind: "comebackSkipped",
        place: "team",
        reason: "needsAdmin",
        message: null,
        spacingMs: null,
      }),
    ).toBe(
      "Random line not sent to the team: the game runs as administrator and winer does not, so the system would drop its keys; restart winer as administrator and try again",
    );
    // 赛后喊话: typed into the game's chat for everyone, and nowhere else.
    expect(zh({ kind: "postGameSent", lines: 3 })).toBe("已在游戏里把 3 句赛后喊话发给所有人");
    expect(en({ kind: "postGameSent", lines: 3 })).toBe(
      "Typed 3 after-game sentences to everyone in the game",
    );
    expect(zh({ kind: "postGameStopped", sent: 1, total: 3, reason: "notInFront" })).toBe(
      "赛后喊话在游戏里输入到一半停下了：游戏窗口不在前台（已发给所有人 1/3 句）",
    );
    expect(zh({ kind: "postGameSkipped", reason: "notNow" })).toBe(
      "赛后喊话没有在游戏里发给所有人：只在游戏进行中可用，大厅、英雄选择和结算页里不发",
    );
    expect(en({ kind: "postGameSkipped", reason: "notNow" })).toBe(
      "The after-game sentences were not typed to everyone in the game: only while a game runs, not in the lobby, champ select or on the end-of-game screen",
    );
    expect(zh({ kind: "postGameSkipped", reason: "inGameOff" })).toBe(
      "赛后喊话没有在游戏里发给所有人：快捷喊话 › 游戏内发送 里的「在游戏里输入」没有打开",
    );
    expect(zh({ kind: "postGameSkipped", reason: "noLines" })).toBe(
      "赛后喊话没有在游戏里发给所有人：还没有写句子（快捷喊话 › 赛后喊话）",
    );
    // The typing's own reasons, in its words: the rights, the game's window, a press still out.
    expect(zh({ kind: "postGameSkipped", reason: "needsAdmin" })).toBe(
      `赛后喊话没有在游戏里发给所有人：${zhCN["callout.skip.needsAdmin"]}`,
    );
    expect(zh({ kind: "postGameSkipped", reason: "busy" })).toBe(
      "赛后喊话没有在游戏里发给所有人：上一句还没发完",
    );
    expect(isFailure({ kind: "postGameSkipped", reason: "busy" })).toBe(true);
    expect(isFailure({ kind: "postGameStopped", sent: 1, total: 3, reason: "blocked" })).toBe(true);
    expect(isFailure({ kind: "postGameSent", lines: 1 })).toBe(false);
    // A quick message names its number.
    expect(zh({ kind: "comebackSent", place: "champSelect", messages: 1, message: 3 })).toBe(
      "已把第 3 条快捷消息发到选人聊天",
    );
    expect(zh({ kind: "comebackSent", place: "all", messages: 2, message: 1 })).toBe(
      "已把第 1 条快捷消息发到全体，分成 2 条消息",
    );
    expect(en({ kind: "comebackSent", place: "team", messages: 1, message: 10 })).toBe(
      "Sent quick message 10 to the team",
    );
    expect(
      zh({ kind: "comebackStopped", place: "all", sent: 1, reason: "blocked", message: 2 }),
    ).toBe(
      "第 2 条快捷消息输入到一半停下了：系统拒绝了模拟按键，winer 的运行权限可能低于游戏（已发到全体 1 条）",
    );
    expect(
      zh({
        kind: "comebackSkipped",
        place: "team",
        reason: "inGameOff",
        message: 4,
        spacingMs: null,
      }),
    ).toBe("第 4 条快捷消息没有发到队伍：游戏内发送未开启");
    expect(
      en({
        kind: "comebackSkipped",
        place: "champSelect",
        reason: "tooSoon",
        message: 4,
        spacingMs: 3000,
      }),
    ).toBe("Quick message 4 not sent to the champ-select chat: less than 3 s since the last line");
    expect(isFailure({ kind: "comebackSent", place: "team", messages: 1, message: null })).toBe(
      false,
    );
    expect(
      isFailure({ kind: "comebackStopped", place: "team", sent: 1, reason: "blocked", message: 1 }),
    ).toBe(true);
    expect(
      isFailure({
        kind: "comebackSkipped",
        place: "all",
        reason: "inGameOff",
        message: null,
        spacingMs: null,
      }),
    ).toBe(true);
  });

  it("names the custom spacing's interval when a line came too soon", () => {
    expect(
      zh({
        kind: "comebackSkipped",
        place: "team",
        reason: "tooSoon",
        message: null,
        spacingMs: 500,
      }),
    ).toBe("随机语句没有发到队伍：离上一句还不到 0.5 秒");
    expect(
      en({ kind: "comebackSkipped", place: "all", reason: "tooSoon", message: 2, spacingMs: 100 }),
    ).toBe("Quick message 2 not sent to everyone: less than 0.1 s since the last line");
    expect(
      zh({ kind: "phraseSkipped", reason: "tooSoon", trigger: "shortcut", spacingMs: 1500 }),
    ).toBe("快捷语没有发送：离上一句还不到 1.5 秒");
    expect(
      zh({
        kind: "comebackSkipped",
        place: "all",
        reason: "tooSoon",
        message: null,
        spacingMs: null,
      }),
      "a notice without it: the three seconds",
    ).toBe("随机语句没有发到全体：离上一句还不到 3 秒");
  });

  it("says a press came while the last line was still going out", () => {
    expect(
      zh({ kind: "comebackSkipped", place: "all", reason: "busy", message: 1, spacingMs: null }),
    ).toBe("第 1 条快捷消息没有发到全体：上一句还没发完");
    expect(
      en({
        kind: "comebackSkipped",
        place: "team",
        reason: "busy",
        message: null,
        spacingMs: null,
      }),
    ).toBe("Random line not sent to the team: the last line is still going out");
    expect(
      zh({ kind: "phraseSkipped", reason: "busy", trigger: "shortcut", spacingMs: null }),
    ).toBe("快捷语没有发送：上一句还没发完");
    expect(
      en({ kind: "phraseSkipped", reason: "busy", trigger: "shortcut", spacingMs: null }),
    ).toBe("Phrase not sent: the last line is still going out");
    expect(
      isFailure({
        kind: "comebackSkipped",
        place: "all",
        reason: "busy",
        message: 1,
        spacingMs: null,
      }),
    ).toBe(true);
  });

  it("says when the quick phrase went to the teammate asked to trade, and why not", () => {
    expect(zh({ kind: "phraseSent", trigger: "shortcut" })).toBe("已把快捷语发到选人聊天");
    expect(en({ kind: "phraseSent", trigger: "shortcut" })).toBe(
      "Sent the phrase to the champ-select chat",
    );
    expect(
      zh({ kind: "phraseSkipped", reason: "noTrade", trigger: "shortcut", spacingMs: null }),
    ).toBe("快捷语没有发送：还没有向队友发起交换，先在客户端里对那位队友点「交换」");
    for (const reason of ["notChampSelect", "noTrade", "tooSoon", "busy"] as const) {
      expect(
        en({ kind: "phraseSkipped", reason, trigger: "shortcut", spacingMs: null }),
        reason,
      ).not.toContain("phrase.skip");
    }
    expect(isFailure({ kind: "phraseSent", trigger: "shortcut" })).toBe(false);
    expect(
      isFailure({ kind: "phraseSkipped", reason: "tooSoon", trigger: "shortcut", spacingMs: 3000 }),
    ).toBe(true);
  });

  it("says what a trade's switches sent: the phrase on asking, the thank-you once swapped", () => {
    expect(zh({ kind: "phraseSent", trigger: "asked" })).toBe("已把快捷语发给交换的队友");
    expect(zh({ kind: "phraseSent", trigger: "done" })).toBe("已向交换的队友道谢");
    expect(en({ kind: "phraseSent", trigger: "asked" })).toBe(
      "Sent the phrase to the teammate you asked to trade",
    );
    expect(en({ kind: "phraseSent", trigger: "done" })).toBe(
      "Thanked the teammate you traded with",
    );
    expect(zh({ kind: "phraseSkipped", reason: "tooSoon", trigger: "done", spacingMs: 3000 })).toBe(
      "感谢没有发送：离上一句还不到 3 秒",
    );
    expect(
      en({ kind: "phraseSkipped", reason: "tooSoon", trigger: "asked", spacingMs: 3000 }),
    ).toBe("Phrase not sent: less than 3 s since the last line");
    expect(isFailure({ kind: "phraseSent", trigger: "done" })).toBe(false);
    expect(
      isFailure({ kind: "phraseSkipped", reason: "tooSoon", trigger: "done", spacingMs: 3000 }),
    ).toBe(true);
  });

  it("says what the automatic claim did", () => {
    expect(zh({ kind: "rewardsClaimed", claimed: 4, left: 0 })).toBe("自动领取了 4 个奖励");
    expect(zh({ kind: "rewardsClaimed", claimed: 3, left: 1 })).toBe(
      "自动领取了 3 个奖励，还有 1 个待领取",
    );
    expect(en({ kind: "rewardsClaimed", claimed: 3, left: 1 })).toBe(
      "Claimed rewards automatically: 3; 1 still waiting",
    );
    expect(zh({ kind: "rewardsFailed", failed: 2 })).toBe("有 2 个奖励没能自动领取，到工具页看看");
    expect(isFailure({ kind: "rewardsFailed", failed: 2 })).toBe(true);
    expect(isFailure({ kind: "rewardsClaimed", claimed: 1, left: 0 })).toBe(false);
  });
});
