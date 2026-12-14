// The site's privacy pages (docs/site/privacy.md and en/privacy.md) say what 使用统计 sends and keeps,
// in both languages, as the window's own rows do. The contact e-mail for a deletion is not decided
// yet: the pages carry the placeholder listed here, which scripts/evidence.sh warns about while it
// is in them, so a release cannot carry it unnoticed.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { en } from "./lib/i18n/en";
import { zhCN } from "./lib/i18n/zh-CN";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");
/** The placeholders the contact e-mail replaces once the owner has one (evidence.sh greps for them). */
const PENDING_CONTACT = { "zh-CN": "〔联系邮箱待定〕", en: "〔contact e-mail pending〕" };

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

    it(`${language}: names the contact for a deletion, or still its listed placeholder`, () => {
      const placeholder = PENDING_CONTACT[language as keyof typeof PENDING_CONTACT];
      const email = /[\w.+-]+@[\w-]+(\.[\w-]+)+/.test(text);
      expect(text.includes(placeholder) || email).toBe(true);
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
