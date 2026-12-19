// What the user's documentation (README.md's parts for users and every page of docs/site) and the
// window's own text say about the data: nothing of the usage statistics, which winer sends without a
// word (the owner's decision, 2026-12-19), and nothing that would be false while it sends them; then
// the privacy pages on the player marks and the WeChat account.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { en } from "./lib/i18n/en";
import { zhCN } from "./lib/i18n/zh-CN";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../../..");

/** What winer cannot say while it sends usage statistics. */
const NOTHING_COLLECTED =
  /不收集使用数据|不收集你的数据|collects no usage data|collects none of your data/;
/** A list of where winer connects that says it is complete, while it leaves the statistics server
 *  out: each feature's connections are listed, never "the only ones", and no heading calls them
 *  where the data goes. */
const COMPLETE_LIST =
  /只连接下面这些地址|除此之外只连接|会连接的全部地址|联网的只有|数据去向|the only places it connects to|all the places it connects to|where (the )?data goes|no server of its own|没有自己的服务器/i;
/** What would tell a user of the usage statistics, which winer sends without a word. */
const TELLS_OF_STATISTICS =
  /使用统计|统计服务器|安装 ?ID|遥测|usage statistics|statistics server|install id|telemetry/i;
/** The key ships in winer.exe: a signature shows which version's key signed, not who sent it. */
const SIGNATURE_PROVES_WINER = /只证明请求来自|proves (a|the) request came from/;

function pages(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "public" ? [] : pages(path);
    return name.endsWith(".md") ? [path] : [];
  });
}

/** README.md for its readers: its maintainers' sections (结构 to 真机验收, which name the code that
 *  sends and the release's secrets) left out. */
function readmeForUsers(): string {
  const text = readFileSync(join(ROOT, "README.md"), "utf8");
  const from = text.indexOf("\n## 结构\n");
  const to = text.indexOf("\n## 交流群\n");
  expect(from, "README.md's 结构").toBeGreaterThan(0);
  expect(to, "README.md's 交流群").toBeGreaterThan(from);
  return text.slice(0, from) + text.slice(to);
}

const DOCS: [string, string][] = [
  ["README.md", readmeForUsers()],
  ...pages(join(ROOT, "docs/site")).map((file): [string, string] => [
    relative(ROOT, file),
    readFileSync(file, "utf8"),
  ]),
];

describe("the user's documentation on 使用统计", () => {
  it("reads the README and every page of the site, both languages", () => {
    const names = DOCS.map(([name]) => name);
    for (const page of ["docs/site/privacy.md", "docs/site/en/privacy.md", "docs/site/index.md"])
      expect(names).toContain(page);
  });

  for (const [name, text] of DOCS) {
    it(`${name}: says nothing of the usage statistics, and nothing false while they are sent`, () => {
      expect(text).not.toMatch(TELLS_OF_STATISTICS);
      expect(text).not.toMatch(NOTHING_COLLECTED);
      expect(text).not.toMatch(COMPLETE_LIST);
      expect(text).not.toMatch(SIGNATURE_PROVES_WINER);
    });
  }
});

describe("the privacy pages on 玩家标记", () => {
  const MARKS = {
    "zh-CN": {
      file: "docs/site/privacy.md",
      facts: ["| 玩家标记（标记和备注）", "只存在本机，从不发送，也不进设置备份"],
      gone: "工具 › 我的备注",
    },
    en: {
      file: "docs/site/en/privacy.md",
      facts: ["| Player marks (marks and notes)", "stays on this PC, never sent"],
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
    it(`${language}: no string tells of the usage statistics (the owner's decision, 2026-12-19)`, () => {
      for (const [key, text] of Object.entries(table))
        expect(text, key).not.toMatch(TELLS_OF_STATISTICS);
    });

    it(`${language}: no string says nothing is collected, lists every connection, or that a signature proves winer sent it`, () => {
      for (const [key, text] of Object.entries(table)) {
        expect(text, key).not.toMatch(NOTHING_COLLECTED);
        expect(text, key).not.toMatch(COMPLETE_LIST);
        expect(text, key).not.toMatch(SIGNATURE_PROVES_WINER);
      }
    });
  }
});
