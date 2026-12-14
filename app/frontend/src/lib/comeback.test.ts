import type { ComebackSettings } from "@winer/shared";
import { describe, expect, it } from "vitest";

import {
  DEFAULT_PHRASES,
  DEFAULT_THANKS,
  fill,
  fillPhrase,
  intervalMs,
  phrasesOf,
  seatLabel,
  secondsText,
  spacingOf,
  thanksOf,
} from "./comeback";

describe("the Phrases page's quick phrases", () => {
  const rule: ComebackSettings = {
    lines: [],
    hotkey: null,
    allHotkey: null,
    inGame: false,
    phrases: [],
    phraseHotkey: null,
    library: { enabled: false, level: "mild" },
    trade: { onAsk: false, onDone: false, thanks: "" },
    messages: [],
    spacing: { on: false, intervalMs: 500 },
    postGame: { lines: [], hotkey: null, intervalMs: 100 },
  };

  it("offers the language's own phrase while the user has none, as the core numbers them", () => {
    expect(phrasesOf(rule, "zh-CN")).toEqual(["{seat}大佬，小弟想玩下{champion}，给您磕一个了"]);
    expect(phrasesOf(rule, "en")).toEqual(DEFAULT_PHRASES.en);
    expect(phrasesOf({ ...rule, phrases: ["换吗", "谢谢"] }, "zh-CN")).toEqual(["换吗", "谢谢"]);
  });

  it("thanks with the language's own line while the user has written none, as the core does", () => {
    expect(thanksOf(rule, "zh-CN")).toBe("谢谢{seat}大佬！");
    expect(thanksOf(rule, "en")).toBe(DEFAULT_THANKS.en);
    const own = { ...rule, trade: { ...rule.trade, thanks: "感谢{seat}的{champion}" } };
    expect(thanksOf(own, "en")).toBe("感谢{seat}的{champion}");
    expect(fillPhrase(thanksOf(own, "zh-CN"), "5L", "龙王", "")).toBe("感谢5L的龙王");
  });

  it("names a seat as the callout does", () => {
    expect(seatLabel(5, "zh-CN")).toBe("5L");
    expect(seatLabel(2, "en")).toBe("P2");
  });

  it("fills a phrase for one teammate, a blank value taking its brackets along", () => {
    const [zh] = DEFAULT_PHRASES["zh-CN"];
    expect(fillPhrase(zh ?? "", "5L", "龙王", "峡谷清道夫")).toBe(
      "5L大佬，小弟想玩下龙王，给您磕一个了",
    );
    expect(fillPhrase("{seat}，换【{champion}】吗？", "2L", "", "")).toBe("2L，换吗？");
    expect(fillPhrase("{seat} [{name}] {champion} please", "P1", "Ahri", "")).toBe(
      "P1 Ahri please",
    );
    expect(fillPhrase("【】{seat}", "P3", "Ahri", "Bo"), "a pair the user wrote empty stays").toBe(
      "【】P3",
    );
    expect(
      fill("{seat} | {name}", [
        ["{seat}", "1L"],
        ["{name}", ""],
      ]),
      "no separator left",
    ).toBe("1L");
    expect(fillPhrase("$& {name}", "P1", "Ahri", "$1"), "values are taken as they are").toBe(
      "$& $1",
    );
  });
});

describe("the custom spacing (自定义发送间隔)", () => {
  const rule: ComebackSettings = {
    lines: [],
    hotkey: null,
    allHotkey: null,
    inGame: false,
    phrases: [],
    phraseHotkey: null,
    library: { enabled: false, level: "mild" },
    trade: { onAsk: false, onDone: false, thanks: "" },
    messages: [],
    spacing: { on: false, intervalMs: 500 },
    postGame: { lines: [], hotkey: null, intervalMs: 100 },
  };

  it("spaces the lines at its interval while on and three seconds otherwise, as the core does", () => {
    expect(spacingOf(rule)).toBe(3000);
    expect(spacingOf({ ...rule, spacing: { on: true, intervalMs: 500 } })).toBe(500);
    expect(spacingOf({ ...rule, spacing: { on: true, intervalMs: 3000 } })).toBe(3000);
  });

  it("reads the interval typed in seconds, to a tenth and within 0.1 to 3 seconds", () => {
    expect(intervalMs("0.5")).toBe(500);
    expect(intervalMs(" 1.24 ")).toBe(1200);
    expect(intervalMs("1.26")).toBe(1300);
    expect(intervalMs("0.05"), "a tenth at least").toBe(100);
    expect(intervalMs("0")).toBe(100);
    expect(intervalMs("-2")).toBe(100);
    expect(intervalMs("9"), "three seconds at most").toBe(3000);
    expect(intervalMs(""), "nothing typed: no interval").toBeNull();
    expect(intervalMs("abc")).toBeNull();
  });

  it("writes an interval in seconds as the window shows it", () => {
    expect(secondsText(500)).toBe("0.5");
    expect(secondsText(100)).toBe("0.1");
    expect(secondsText(3000)).toBe("3");
    expect(secondsText(1250), "a file's own value as it is").toBe("1.25");
  });
});
