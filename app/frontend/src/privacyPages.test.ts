// The site's privacy pages (docs/site/privacy.md and en/privacy.md) say what 使用统计 sends and keeps,
// in both languages, as the window's own rows do, and where to ask for a PC's records to be deleted.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { en } from "./lib/i18n/en";
import { zhCN } from "./lib/i18n/zh-CN";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");
/** Where a deletion is asked for: the owner's address (2026-12-15), linked on both pages. */
const CONTACT = "nkuzhangshn@gmail.com";
/** The placeholders the pages carried before the owner gave the address. */
const PLACEHOLDERS = ["〔联系邮箱待定〕", "〔contact e-mail pending〕"];

/** What winer can no longer say since it sends usage statistics. */
const NOTHING_COLLECTED =
  /不收集使用数据|不收集你的数据|collects no usage data|collects none of your data/;
/** The key ships in winer.exe: a signature shows which version's key signed, not who sent it. */
const SIGNATURE_PROVES_WINER = /只证明请求来自|proves (a|the) request came from/;

const PAGES = {
  "zh-CN": {
    file: "docs/site/privacy.md",
    facts: [
      "## 使用统计",
      "telemetry.json",
      "180 天",
      "不保存 IP",
      "server/",
      "不能关闭",
      "设置 › 关于 › 使用统计",
      // What the server keeps for every day a PC sent (server/src/db.rs, device_days and beats).
      "每天的 winer 版本、Windows 版本号和省份",
      "「运行中」的次数",
    ],
  },
  en: {
    file: "docs/site/en/privacy.md",
    facts: [
      "## Usage statistics",
      "telemetry.json",
      "180 days",
      "No IP is",
      "server/",
      "cannot be turned off",
      "Settings › About › Usage statistics",
      "that day's winer version, Windows version number and province",
      'how many "running" reports',
    ],
  },
} as const;

describe("the privacy pages on 使用统计", () => {
  for (const [language, page] of Object.entries(PAGES)) {
    const text = readFileSync(join(ROOT, page.file), "utf8");

    it(`${language}: says what is sent, kept and for how long`, () => {
      for (const fact of page.facts) expect(text, fact).toContain(fact);
      // The first sentence no longer promises that nothing is collected.
      expect(text).not.toMatch(NOTHING_COLLECTED);
      expect(text).not.toMatch(SIGNATURE_PROVES_WINER);
    });

    it(`${language}: names the contact for a deletion, linked, and no placeholder`, () => {
      expect(text).toContain(`[${CONTACT}](mailto:${CONTACT})`);
      for (const placeholder of PLACEHOLDERS) expect(text).not.toContain(placeholder);
    });
  }
});

describe("the privacy pages on 玩家标记", () => {
  const MARKS = {
    "zh-CN": {
      file: "docs/site/privacy.md",
      facts: ["玩家标记和备注", "| 玩家标记（标记和备注）", "只存在本机，从不发送，也不进设置备份"],
      gone: "工具 › 我的备注",
    },
    en: {
      file: "docs/site/en/privacy.md",
      facts: [
        "player\nmarks and notes",
        "| Player marks (marks and notes)",
        "stays on this PC, never sent",
      ],
      gone: "Tools › My notes",
    },
  } as const;
  for (const [language, page] of Object.entries(MARKS)) {
    it(`${language}: says the marks stay on this PC and are never sent, managed on their own page`, () => {
      const text = readFileSync(join(ROOT, page.file), "utf8");
      for (const fact of page.facts) expect(text, fact).toContain(fact);
      expect(text).not.toContain(page.gone);
    });
  }
});

describe("the privacy pages on the WeChat account", () => {
  const WECHAT = {
    "zh-CN": {
      file: "docs/site/privacy.md",
      facts: [
        "**设置 › 关于 › 公众号** 和公众号提示里的二维码是随 winer 安装的图片，显示时不联网",
        "winer 不知道、也不去查你有没有\n关注",
        "公众号提示在哪几个版本、何时出现过（最近 5 次）和是否点过「已关注」",
        "关注与否不影响 winer 的任何\n功能",
      ],
    },
    en: {
      file: "docs/site/en/privacy.md",
      facts: [
        "is a picture that comes with\nwiner: showing it reads nothing from the network",
        "winer does not know or check whether you follow",
        `the WeChat card showed (the last 5) and whether **${en["wechat.followed"]}** was pressed`,
        `**${en["wechat.followed"]}** is only what you tell winer on this PC`,
        "Following or not changes nothing in winer.",
      ],
    },
  } as const;
  for (const [language, page] of Object.entries(WECHAT)) {
    it(`${language}: says the QR code is bundled, nothing is checked, and what the record keeps`, () => {
      const text = readFileSync(join(ROOT, page.file), "utf8");
      for (const fact of page.facts) expect(text, fact).toContain(fact);
    });
  }
});

describe("the window's own text on 使用统计", () => {
  for (const [language, table] of Object.entries({ "zh-CN": zhCN, en })) {
    it(`${language}: no string says nothing is collected, or that a signature proves winer sent it`, () => {
      for (const [key, text] of Object.entries(table)) {
        expect(text, key).not.toMatch(NOTHING_COLLECTED);
        expect(text, key).not.toMatch(SIGNATURE_PROVES_WINER);
      }
    });
  }
});
