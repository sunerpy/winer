// Where the renderer puts things, read off a 2D context that records what it is asked to draw:
// jsdom has no Canvas and measures no text. The context measures with the widths the card's faces
// give, so the tests check the positions the renderer works out from a measured width.
import { describe, expect, it, vi } from "vitest";

import type { Kit } from "./canvas";
import {
  ME,
  STANDING,
  STARTED,
  SUMMARY,
  catalog,
  clientPicks,
  en,
  listed,
  mine,
  picks,
  sampleDetail,
  summaryOf,
  zh,
} from "./fixtures";
import {
  type GameContext,
  type PickedContext,
  type RecordContext,
  type ShareCard,
  boardCard,
  matchCard,
  pickedCard,
  recordCard,
} from "./model";
import { pickedHeight, renderCard } from "./render";

vi.mock("./canvas", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./canvas")>()),
  // No faces to wait for and no pictures to load: every picture draws as its letter.
  loadFaces: async () => undefined,
  loadImage: async () => null,
}));

function context(overrides: Partial<GameContext> = {}): GameContext {
  const detail = overrides.detail ?? sampleDetail();
  return {
    game: summaryOf(detail),
    detail,
    puuid: ME,
    catalog,
    titles: true,
    showMine: true,
    showOthers: false,
    region: "黑色玫瑰",
    t: zh,
    language: "zh-CN",
    ...overrides,
  };
}

function recent(overrides: Partial<RecordContext> = {}): RecordContext {
  return {
    games: [
      listed(6, 103, { win: true, score: 7.5, grade: 2, award: "mvp", feats: ["penta"] }, 0),
      listed(5, 103, { win: true, score: 9.2, grade: 0, award: "mvp" }, 1),
      listed(4, 777, { win: true, score: 9.2, grade: 0, award: "svp", kills: 19 }, 2),
      listed(3, 103, { remake: true, win: false, score: null, grade: null, award: null }, 2),
      listed(2, 114, { win: false, score: 5.0, grade: 4, award: null, feats: [] }, 3),
      listed(1, 103, { win: false, score: 6.0, grade: 3, award: null, feats: ["quadra"] }, 4),
    ],
    scope: "排位 · 近 7 天 · 5 场（不含重开）",
    champion: null,
    summary: SUMMARY,
    standing: STANDING,
    crossRegion: false,
    region: "黑色玫瑰",
    showMine: true,
    awardsKnown: true,
    now: STARTED,
    catalog,
    t: zh,
    language: "zh-CN",
    ...overrides,
  };
}

function chosen(overrides: Partial<PickedContext> = {}): PickedContext {
  return {
    games: picks(),
    summary: SUMMARY,
    region: "黑色玫瑰",
    showMine: true,
    awardsKnown: true,
    now: STARTED,
    catalog,
    t: zh,
    language: "zh-CN",
    ...overrides,
  };
}

/** The words the tests place, at 12px by weight: Instrument Sans Variable as the app bundles it
 *  (its advance widths, read with fontTools). */
const MEASURED: Record<string, number> = {
  "400 Latest": 34.94,
  "700 Recent form": 71.26,
  "700 Avg score": 56.87,
  // These with the font's kerning, as a canvas draws them.
  "700 MVP": 27.62,
  "700 SVP": 24.35,
  "700 XIAOMINGTONGXUE1": 123.84,
  "400 XIAOMINGTONGXUE1": 122.77,
  "400 Damage": 46.84,
};

/** `text`'s width in `font` (`700 12px "Instrument Sans Variable", …`): the words above as
 *  measured, ideographs 1em as YaHei UI draws them, other characters 0.6em in mono, 0.55em else. */
function measure(text: string, font: string): number {
  const [, weight = "400", size = "12", family = ""] = /^(\d+) ([\d.]+)px (.*)$/u.exec(font) ?? [];
  const px = Number(size);
  const known = MEASURED[`${weight} ${text}`];
  if (known !== undefined) return (known * px) / 12;
  const mono = family.startsWith('"JetBrains');
  return Array.from(text).reduce(
    (sum, character) =>
      sum + (/[\u2e80-\u9fff\uff00-\uffef]/u.test(character) ? px : px * (mono ? 0.6 : 0.55)),
    0,
  );
}

interface Drawn {
  texts: { text: string; x: number; y: number; align: string }[];
  /** The font each of `texts` was drawn in, at the same index. */
  fonts: string[];
  /** The fill each of `texts` was drawn in, at the same index. */
  inks: string[];
  /** Every rounded box, filled or stroked. */
  boxes: { x: number; y: number; w: number; h: number }[];
  /** Every rounded box that was filled, with its fill. */
  fills: { x: number; y: number; w: number; h: number; style: string }[];
  /** The stroke of every path stroked, in order. */
  strokes: string[];
  /** Every translation: a diamond's centre among them. */
  moves: { x: number; y: number }[];
  /** The canvas's own size: the PNG's, in its pixels. */
  canvas: { width: number; height: number };
}

/** A 2D context that keeps the texts (and their fonts and fills), boxes and translations it is
 *  given. */
function recorder(): { ctx: CanvasRenderingContext2D; drawn: Drawn } {
  const drawn: Drawn = {
    texts: [],
    fonts: [],
    inks: [],
    boxes: [],
    fills: [],
    strokes: [],
    moves: [],
    canvas: { width: 0, height: 0 },
  };
  const state: Record<PropertyKey, unknown> = { font: "400 10px sans-serif", textAlign: "start" };
  const gradient = { addColorStop: () => undefined };
  // The rounded box the current path is, if it is one: a fill after it fills that box.
  let path: { x: number; y: number; w: number; h: number } | null = null;
  const calls: Record<PropertyKey, unknown> = {
    measureText: (text: string) => ({ width: measure(text, String(state.font)) }),
    fillText: (text: string, x: number, y: number) => {
      drawn.texts.push({ text, x, y, align: String(state.textAlign) });
      drawn.fonts.push(String(state.font));
      drawn.inks.push(String(state.fillStyle));
    },
    beginPath: () => {
      path = null;
    },
    roundRect: (x: number, y: number, w: number, h: number) => {
      drawn.boxes.push({ x, y, w, h });
      path = { x, y, w, h };
    },
    fill: () => {
      if (path) drawn.fills.push({ ...path, style: String(state.fillStyle) });
    },
    stroke: () => {
      drawn.strokes.push(String(state.strokeStyle));
    },
    translate: (x: number, y: number) => {
      drawn.moves.push({ x, y });
    },
    createLinearGradient: () => gradient,
    createRadialGradient: () => gradient,
  };
  const ctx = new Proxy(
    {},
    {
      get: (_, key) => calls[key] ?? state[key] ?? (() => undefined),
      set: (_, key, value) => {
        state[key] = value;
        return true;
      },
    },
  );
  return { ctx: ctx as CanvasRenderingContext2D, drawn };
}

const KIT: Kit = {
  color: (token, alpha = 1) => `${token}/${alpha}`,
  shadow: { color: "black", y: 10, blur: 30 },
  glyphs: new Map(),
  logo: [],
};

/** `KIT` with the flame a roast title follows, so its translation shows where it is drawn. */
const FLAME_KIT: Kit = { ...KIT, glyphs: new Map([["flame", {} as Path2D]]) };

async function draw(card: ShareCard | null, kit: Kit = KIT): Promise<Drawn> {
  if (!card) throw new Error("no card");
  const { ctx, drawn } = recorder();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(function (
    this: HTMLCanvasElement,
  ) {
    drawn.canvas = { width: this.width, height: this.height };
    return ctx as never;
  });
  vi.spyOn(HTMLCanvasElement.prototype, "toBlob").mockImplementation((done) => done(new Blob()));
  await renderCard(card, kit, null);
  return drawn;
}

/** The run drawn from `x` (give or take a rounding) on the line at `y`, and its size in px. */
function runAt(drawn: Drawn, x: number, y: number): { text: string; size: number } | undefined {
  const index = drawn.texts.findIndex((text) => text.y === y && Math.abs(text.x - x) < 1e-6);
  const run = drawn.texts[index];
  if (!run) return undefined;
  return { text: run.text, size: Number(/ ([\d.]+)px /u.exec(drawn.fonts[index] ?? "")?.[1]) };
}

/** The result strip's ticks, oldest last. */
const ticks = (drawn: Drawn) =>
  drawn.boxes.filter((box) => box.y === 476 && box.w === 6 && box.h === 20).map((box) => box.x);

describe("share cards: the recent card's strip and crest chip", () => {
  it("draws them where share-spec.json puts them in Chinese, its words narrower than the room", async () => {
    const drawn = await draw(recordCard(recent()));
    expect(drawn.texts).toContainEqual({ text: "最新", x: 24, y: 486, align: "left" });
    expect(ticks(drawn)).toEqual([56, 65, 74, 83, 92, 101]);
    // The best game is the second newest: the diamond under its tick.
    expect(drawn.moves).toContainEqual({ x: 68, y: 504 });
    expect(drawn.boxes).toContainEqual({ x: 408, y: 116, w: 72, h: 24 });
    expect(drawn.texts).toContainEqual({ text: "近期战力", x: 444, y: 128, align: "center" });
  });

  it("starts the strip 8px after a longer word and widens the chip to its whole word", async () => {
    const games = Array.from({ length: 50 }, (_, index) =>
      listed(index + 1, 103, { win: index % 3 > 0, score: 9 - (index % 5), grade: 0 }, index),
    );
    const card = recordCard(recent({ games, t: en, language: "en" }));
    const drawn = await draw(card);
    const label = drawn.texts.find((text) => text.text === card.words.latest && text.y === 486);
    expect(label).toMatchObject({ x: 24, align: "left" });
    const width = measure(card.words.latest, '400 12px "Instrument Sans Variable"');
    const strip = ticks(drawn);
    expect(strip).toHaveLength(50);
    expect(strip[0]).toBe(Math.ceil(24 + width + 8));
    // Fifty ticks still end inside the card's 24px margin.
    expect((strip.at(-1) ?? 0) + 6).toBeLessThanOrEqual(516);
    expect(drawn.moves).toContainEqual({ x: (strip[0] ?? 0) + 3, y: 504 });
    // At least 12px each side of the word, as 近期战力 has in its 72.
    expect(drawn.texts).toContainEqual({ text: "Recent form", x: 444, y: 128, align: "center" });
    expect(drawn.boxes).toContainEqual({ x: 396, y: 116, w: 96, h: 24 });
    const average = await draw(recordCard(recent({ standing: null, t: en, language: "en" })));
    expect(average.texts).toContainEqual({ text: "Avg score", x: 444, y: 128, align: "center" });
    expect(average.boxes).toContainEqual({ x: 403.5, y: 116, w: 81, h: 24 });
  });
});

describe("share cards: a region winer does not know", () => {
  /** The footer's texts left to right, at its 'middle' line. */
  const footer = (drawn: Drawn, y: number) =>
    drawn.texts.filter((text) => text.y === y + 24).map((text) => text.text);

  it("leaves no separator hanging in the footers", async () => {
    expect(footer(await draw(matchCard(context({ region: "" }))), 672)).toEqual([
      "winer 战绩",
      "暗夜里的光",
    ]);
    expect(footer(await draw(boardCard(context({ region: "" }))), 912)).toEqual([
      "winer 战绩",
      "暗夜里的光",
    ]);
    expect(footer(await draw(matchCard(context())), 672)).toEqual([
      "winer 战绩",
      "暗夜里的光 · 黑色玫瑰",
    ]);
    expect(footer(await draw(boardCard(context({ showMine: false }))), 912)).toEqual([
      "winer 战绩",
      "黑色玫瑰",
    ]);
  });

  it("gives the recent card's identity only the lines it has", async () => {
    // The block beside the profile icon, y 148–232.
    const identity = (drawn: Drawn) =>
      drawn.texts
        .filter((text) => text.x === 112 && text.y < 232)
        .map(({ text, y }) => ({ text, y }));
    expect(identity(await draw(recordCard(recent())))).toEqual([
      { text: "暗夜里的光", y: 170 },
      { text: "黑色玫瑰", y: 198 },
    ]);
    expect(identity(await draw(recordCard(recent({ showMine: false }))))).toEqual([
      { text: "黑色玫瑰", y: 170 },
    ]);
    expect(identity(await draw(recordCard(recent({ region: "" }))))).toEqual([
      { text: "暗夜里的光", y: 170 },
    ]);
    expect(identity(await draw(recordCard(recent({ region: "", showMine: false }))))).toEqual([]);
  });
});

describe("share cards: the full-game card", () => {
  const at = (drawn: Drawn, text: string) => drawn.texts.filter((entry) => entry.text === text);

  it("heads it with the player's block, then the figures and the band under their own eyebrows", async () => {
    const drawn = await draw(boardCard(context()));
    // The result on its baseline, the name leading the meta line, the ribbon, reason and quip.
    expect(at(drawn, "胜利")[0]).toMatchObject({ x: 24, y: 172 });
    expect(at(drawn, "暗夜里的光")[0]).toMatchObject({ x: 24, y: 198 });
    // The ribbon's word on its middle (the own row names the grade too).
    expect(at(drawn, "峡谷通天代")[0]).toMatchObject({ y: 232 });
    expect(at(drawn, "全场输出、击杀、经济第一")[0]).toMatchObject({ x: 24, y: 266 });
    expect(at(drawn, "「对面五个人举报代练的水平」")[0]).toMatchObject({ x: 24, y: 290 });
    // Two eyebrows, a diamond before each: 本局表现 over the six figures, 双方对比 over the band.
    expect(at(drawn, "本局表现")).toEqual([{ text: "本局表现", x: 36, y: 316, align: "left" }]);
    expect(at(drawn, "双方对比")).toEqual([{ text: "双方对比", x: 36, y: 390, align: "left" }]);
    expect(drawn.moves).toContainEqual({ x: 27, y: 316 });
    expect(drawn.moves).toContainEqual({ x: 27, y: 390 });
    expect(at(drawn, "伤害").map((text) => text.y)).toContain(336);
    expect(at(drawn, "37%")[0]).toMatchObject({ y: 358 });
    // The band's first column is the kills, 36 to 16; the column headings follow it.
    expect(at(drawn, "击杀")[0]).toMatchObject({ y: 410, align: "center" });
    expect(at(drawn, "36")[0]).toMatchObject({ x: 24, y: 410 });
    expect(at(drawn, "玩家")[0]).toMatchObject({ x: 72, y: 444 });
    // The crest where the personal card has it: S+ over 9.2, the feats under it.
    expect(at(drawn, "9.2")).toContainEqual({ text: "9.2", x: 444, y: 236, align: "center" });
    expect(at(drawn, "三杀")[0]?.y).toBe(272);
  });

  /** The figures' labels, left to right, on their line 8 under the strip's top. */
  const labels = (drawn: Drawn) =>
    drawn.texts.filter((text) => text.y === 336 && text.align === "left").map((text) => text.text);

  it("prints every figure's label whole, in Chinese and in English beside the #1 pill", async () => {
    expect(labels(await draw(boardCard(context())))).toEqual([
      "伤害",
      "承伤",
      "经济",
      "参团",
      "补刀",
      "视野",
    ]);
    // The player alone did the most damage: #1 on its pill, Damage (46.84px) 4 or more before it.
    const drawn = await draw(boardCard(context({ t: en, language: "en" })));
    expect(labels(drawn)).toEqual(["Damage", "Taken", "Gold", "KP", "CS", "Vision"]);
    const pill = drawn.boxes.find((box) => box.y === 327 && box.h === 18);
    if (!pill) throw new Error("no pill");
    expect(24 + 46.84 + 4).toBeLessThanOrEqual(pill.x);
    // #1 (14.4px) in the pill's middle.
    const place = at(drawn, "#1")[0];
    expect(place).toMatchObject({ y: 336, align: "right" });
    expect(place?.x).toBeCloseTo(pill.x + pill.w - (pill.w - 14.4) / 2);
  });

  it("lays a line without a score out without the ribbon, the reason and the quip", async () => {
    const detail = sampleDetail(mine({ score: null, grade: null }));
    const drawn = await draw(boardCard(context({ detail, game: summaryOf(detail) })));
    // The result and the meta stand on the quip's two lines, right over the first eyebrow.
    expect(at(drawn, "胜利")[0]).toMatchObject({ x: 24, y: 264 });
    expect(at(drawn, "暗夜里的光")[0]).toMatchObject({ x: 24, y: 290 });
    expect(at(drawn, "本局表现")[0]).toMatchObject({ y: 316 });
    for (const word of ["峡谷通天代", "全场输出、击杀、经济第一", "「对面五个人举报代练的水平」"])
      expect(at(drawn, word)).toEqual([]);
    // On the left of the crest, from where the ribbon would start to 本局表现, those two lines only.
    const left = drawn.texts.filter((text) => text.x < 372 && text.y > 200 && text.y < 316);
    expect(left.map((text) => text.y).every((y) => y === 264 || y === 290)).toBe(true);
    // The crest beside them: the champion (its letter, as no picture loads) over the two feats,
    // which end 14 over the eyebrow.
    expect(at(drawn, "阿")).toContainEqual({ text: "阿", x: 444, y: 220, align: "center" });
    expect(at(drawn, "三杀")[0]?.y).toBe(292);
  });

  it("brings the crest without feats down level with the result and the meta", async () => {
    const detail = sampleDetail(mine({ score: null, grade: null, feats: [] }));
    const drawn = await draw(boardCard(context({ detail, game: summaryOf(detail) })));
    expect(at(drawn, "阿")).toContainEqual({ text: "阿", x: 444, y: 248, align: "center" });
  });

  it("prints — for the player's own score where the line has none", async () => {
    const detail = sampleDetail(mine({ score: null, grade: null }));
    const drawn = await draw(boardCard(context({ detail, game: summaryOf(detail) })));
    // The own row is the third of the first team: 454, its 26px head, two 38px rows before it.
    const mid = 454 + 26 + 2 * 38 + 19;
    expect(drawn.texts).toContainEqual({ text: "—", x: 340, y: mid, align: "left" });
    expect(at(drawn, "—")).toHaveLength(1);
  });
});

describe("share cards: names within the game's limit", () => {
  // 16 characters, a Chinese one counting two: eight Chinese characters at most.
  const longest = "会跑路的防御塔台";
  const beyond = "会跑路的防御塔台会跑路的防御塔台";
  /** `detail` with these names in place of the fixture's. */
  const renamed = (names: Record<string, string>) => {
    const detail = sampleDetail({
      ...mine({ kills: 12, deaths: 14, assists: 38 }),
      name: { gameName: names[ME] ?? "暗夜里的光", tagLine: "65707" },
    });
    const walk = (value: unknown): void => {
      if (Array.isArray(value)) value.forEach(walk);
      else if (value && typeof value === "object") {
        const line = value as { puuid?: string; name?: { gameName: string; tagLine: string } };
        if (line.puuid && line.puuid !== ME && names[line.puuid] && line.name)
          line.name = { ...line.name, gameName: names[line.puuid]! };
        Object.values(value).forEach(walk);
      }
    };
    walk(detail);
    return detail;
  };
  const texts = (drawn: Drawn) => drawn.texts.map((text) => text.text);
  /** The own row's top: the third of the first team, under its 26px head and two 38px rows. Its
   *  name's middle is 13 under it, the second line's 28. */
  const OWN_ROW = 454 + 26 + 2 * 38;

  it("draws the own and the other players' names whole on the full-game card", async () => {
    // 12/14/38 leaves the own row 300 − 67.2 − 10 − 72 = 150.8px, 105.18 of it beside the MVP chip
    // (27.62 + 12, then 6): seven Chinese characters fit at 14px, eight at 13, the chip after them.
    for (const [name, size] of [
      ["会跑路的防御塔", 14],
      [longest, 13],
    ] as const) {
      const detail = renamed({ [ME]: name, "puuid-a2": longest });
      const drawn = await draw(
        boardCard(context({ detail, game: summaryOf(detail), showOthers: true })),
      );
      expect(texts(drawn).filter((text) => text === name).length, name).toBeGreaterThanOrEqual(2);
      expect(texts(drawn)).toContain(longest);
      expect(texts(drawn).some((text) => text.endsWith("…") && text.startsWith("会跑路"))).toBe(
        false,
      );
      expect(runAt(drawn, 72, OWN_ROW + 13)).toEqual({ text: name, size });
      expect(runAt(drawn, 72 + Array.from(name).length * size + 12, OWN_ROW + 13)).toEqual({
        text: "MVP",
        size: 12,
      });
      // The teammate's row, the first of the team, in the regular weight: 176px, all of it.
      expect(runAt(drawn, 72, 454 + 26 + 13)).toEqual({ text: longest, size: 14 });
    }
  });

  it("draws them whole on the personal and the recent cards", async () => {
    const detail = renamed({ [ME]: longest });
    expect(texts(await draw(matchCard(context({ detail, game: summaryOf(detail) }))))).toContain(
      `${longest} · 黑色玫瑰`,
    );
    const summary = { ...SUMMARY, name: { gameName: longest, tagLine: "65707" } };
    expect(texts(await draw(recordCard(recent({ summary }))))).toContain(longest);
  });

  it("draws a name a little too wide for its room smaller rather than cut", async () => {
    // At 14px the row has 300 − 42 (2/4/5) − 10 − 72 = 176px for the name: thirteen Chinese
    // characters need 182 there and fit at 13.5px.
    const wide = "会跑路的防御塔会跑路的防御塔".slice(0, 13);
    const detail = sampleDetail({
      ...mine({ kills: 2, deaths: 4, assists: 5, award: null }),
      name: { gameName: wide, tagLine: "65707" },
    });
    const drawn = await draw(boardCard(context({ detail, game: summaryOf(detail) })));
    expect(texts(drawn)).toContain(wide);
    // On the row itself, not only on the meta line over the splash, which draws it too.
    expect(drawn.texts).toContainEqual({ text: wide, x: 72, y: OWN_ROW + 13, align: "left" });
    expect(runAt(drawn, 72, OWN_ROW + 13)).toEqual({ text: wide, size: 13.5 });
  });

  it("still cuts a name longer than the game allows, at 12px", async () => {
    const detail = renamed({ [ME]: beyond });
    const drawn = await draw(boardCard(context({ detail, game: summaryOf(detail) })));
    expect(texts(drawn).some((text) => text.startsWith("会跑路") && text.endsWith("…"))).toBe(true);
    const row = runAt(drawn, 72, OWN_ROW + 13);
    expect(row?.text.startsWith("会跑路") && row.text.endsWith("…")).toBe(true);
    expect(row?.size).toBe(12);
  });

  /** XIAOMINGTONGXUE1: sixteen Latin characters, within the game's limit, 123.84px at 12px in bold
   *  and 122.77 in the regular weight. */
  const latin = "XIAOMINGTONGXUE1";

  it("moves the award under a Latin name that does not fit beside it at 12px, before the title", async () => {
    // Beside the MVP chip (27.62 + 12, then 6) a row of 10/3/12 leaves the name 300 − 58.8 − 10 −
    // 72 − 45.62 = 113.58px, one of 12/14/38 104.18. With the chip on the second line the name has
    // 159.2 or 150.8, and fits at 14px.
    const chip = 12 + 27.62;
    const after = 72 + chip + 6;
    for (const [kills, deaths, assists] of [
      [10, 3, 12],
      [12, 14, 38],
    ] as const) {
      const detail = sampleDetail({
        ...mine({ kills, deaths, assists }),
        name: { gameName: latin, tagLine: "65707" },
      });
      const drawn = await draw(boardCard(context({ detail, game: summaryOf(detail) })), FLAME_KIT);
      const line = `${kills}/${deaths}/${assists}`;
      expect(runAt(drawn, 72, OWN_ROW + 13), line).toEqual({ text: latin, size: 14 });
      expect(drawn.texts.filter((text) => text.text === "MVP" && text.y === OWN_ROW + 13)).toEqual(
        [],
      );
      // The chip, 16 tall on the second line's middle, starts where the name does; its word 6 in.
      const box = drawn.boxes.find((entry) => entry.x === 72 && entry.y === OWN_ROW + 20);
      expect(box?.h).toBe(16);
      expect(box?.w).toBeCloseTo(chip);
      expect(runAt(drawn, 78, OWN_ROW + 28), line).toEqual({ text: "MVP", size: 12 });
      if (deaths < 10) {
        // The grade's name 6 after the chip.
        expect(runAt(drawn, after, OWN_ROW + 28), line).toEqual({ text: "峡谷通天代", size: 12 });
      } else {
        // A roast title's flame 6 after the chip, the title 16 after the flame.
        expect(drawn.moves.find((move) => move.y === OWN_ROW + 22)?.x).toBeCloseTo(after);
        expect(runAt(drawn, after + 16, OWN_ROW + 28), line).toEqual({
          text: zh("title.trader"),
          size: 12,
        });
      }
    }
  });

  it("moves another player's SVP under their name the same way, in the regular weight", async () => {
    // 对面上单, the game's SVP, at 12/14/38: 150.8px, 108.45 beside the chip (24.35 + 12, then 6).
    const detail = sampleDetail();
    const svp = detail.teams[1]?.players[0];
    if (!svp) throw new Error("no line");
    Object.assign(svp, {
      kills: 12,
      deaths: 14,
      assists: 38,
      name: { gameName: latin, tagLine: "1" },
    });
    const drawn = await draw(
      boardCard(context({ detail, game: summaryOf(detail), showOthers: true })),
      FLAME_KIT,
    );
    const row = 680 + 26;
    expect(runAt(drawn, 72, row + 13)).toEqual({ text: latin, size: 14 });
    expect(runAt(drawn, 78, row + 28)).toEqual({ text: "SVP", size: 12 });
    const after = 72 + 12 + 24.35 + 6;
    expect(drawn.moves.find((move) => move.y === row + 22)?.x).toBeCloseTo(after);
    expect(runAt(drawn, after + 16, row + 28)).toEqual({ text: zh("title.trader"), size: 12 });
  });
});

describe("share cards: the picked card", () => {
  /** The rows' result marks, 3 × 24 inside the card's edge: their tops. */
  const marks = (drawn: Drawn) =>
    drawn.boxes.filter((box) => box.x === 28 && box.w === 3 && box.h === 24).map((box) => box.y);

  it("puts the games in one card of 44px rows from y 320, and grows 44 a game to 824 for ten", async () => {
    const games = Array.from({ length: 10 }, (_, index) =>
      listed(index + 1, 103, { win: index % 2 === 0, score: 7, grade: 2 }, index),
    );
    const drawn = await draw(pickedCard(chosen({ games })));
    // One card for the rows, as the full-game card's teams: filled, clipped, then its hairline.
    expect(drawn.boxes.filter((box) => box.h >= 439)).toEqual([
      { x: 24, y: 320, w: 492, h: 440 },
      { x: 24, y: 320, w: 492, h: 440 },
      { x: 24.5, y: 320.5, w: 491, h: 439 },
    ]);
    expect(marks(drawn)).toEqual([330, 374, 418, 462, 506, 550, 594, 638, 682, 726]);
    expect(drawn.canvas).toEqual({ width: 1080, height: 1648 });
    // The footer's line 48 above the bottom, 16 under the card.
    expect(drawn.texts.filter((text) => text.y === 800).map((text) => text.text)).toEqual([
      "winer 战绩",
      "截至 ",
      "2026-11-29",
    ]);
    expect([1, 3, 10].map(pickedHeight)).toEqual([428, 516, 824]);
    expect(pickedHeight(12)).toBe(824);

    const three = await draw(pickedCard(chosen()));
    expect(marks(three)).toEqual([330, 374, 418]);
    expect(three.canvas).toEqual({ width: 1080, height: 1032 });
  });

  it("lays a row out: result and queue over the date and chips, K/D/A to 412, the score", async () => {
    const drawn = await draw(pickedCard(chosen()));
    const at = (text: string, y: number) =>
      drawn.texts.find((entry) => entry.text === text && entry.y === y);
    expect(at("胜", 335)).toMatchObject({ x: 72, align: "left" });
    // 14px of 胜 and 8 apart.
    expect(at("单双排", 335)).toMatchObject({ x: 94 });
    expect(at("11-29", 351)).toMatchObject({ x: 72 });
    // 11/2/9 in 14px mono, ending at 412; KDA 10 under it.
    expect(at("11", 335)?.x).toBeCloseTo(412 - 6 * 8.4);
    expect(at("10", 351)?.x).toBeCloseTo(412 - 2 * 7.2);
    // The grade and the score on the row's middle, as on the full-game card's rows.
    expect(at("S+", 342)).toMatchObject({ x: 436, align: "center" });
    expect(at("9.2", 342)).toMatchObject({ x: 453 });
    // The 16px chips 8 after the date (36 wide), 6 apart: MVP (27.62 and 6 a side), 三杀, then
    // 杀人最多 with its glyph.
    expect(at("MVP", 351)).toMatchObject({ x: 122 });
    expect(at("三杀", 351)?.x).toBeCloseTo(116 + 39.62 + 6 + 6);
    expect(at("杀人最多", 351)?.x).toBeCloseTo(116 + 39.62 + 6 + 36 + 6 + 6 + 16);
    // The second row's score, and the award counts beside the name and the region.
    expect(at("4.6", 386)).toMatchObject({ x: 453 });
    expect(drawn.texts).toContainEqual({ text: "1", x: 516, y: 170, align: "right" });
    expect(drawn.texts).toContainEqual({ text: "1", x: 516, y: 198, align: "right" });
    expect(drawn.texts).toContainEqual({ text: "暗夜里的光", x: 112, y: 170, align: "left" });
    expect(drawn.texts).toContainEqual({ text: "黑色玫瑰", x: 112, y: 198, align: "left" });
  });

  it("draws — for a score it does not have, and no award where none is known", async () => {
    const drawn = await draw(pickedCard(chosen({ games: clientPicks(), awardsKnown: false })));
    for (const y of [342, 386, 430])
      expect(drawn.texts).toContainEqual({ text: "—", x: 453, y, align: "left" });
    expect(drawn.texts.filter((text) => ["MVP", "SVP"].includes(text.text))).toEqual([]);
  });
});

describe("share cards: the MVP in winer's gold", () => {
  /** Each MVP word drawn, with its fill and the fill of the smallest filled box around it. */
  function mvpMarks(drawn: Drawn): { ground: string | undefined; ink: string | undefined }[] {
    return drawn.texts.flatMap((text, index) => {
      if (text.text !== "MVP") return [];
      const around = drawn.fills
        .filter(
          (box) =>
            text.x >= box.x &&
            text.x <= box.x + box.w &&
            text.y >= box.y &&
            text.y <= box.y + box.h,
        )
        .sort((a, b) => a.w * a.h - b.w * b.h)[0];
      return [{ ground: around?.style, ink: drawn.inks[index] }];
    });
  }

  it("fills every MVP tab and chip with the mark's gold and writes its word in the mark's navy", async () => {
    const cards: [string, ShareCard | null][] = [
      ["personal", matchCard(context())],
      ["full game", boardCard(context())],
      ["recent", recordCard(recent())],
      ["picked", pickedCard(chosen())],
    ];
    for (const [name, card] of cards) {
      const marks = mvpMarks(await draw(card));
      expect(marks.length, name).toBeGreaterThan(0);
      for (const mark of marks)
        expect(mark, name).toEqual({ ground: "brand/1", ink: "brand-fg/1" });
    }
  });

  it("rings an MVP's crest in the mark's gold, and no one else's", async () => {
    for (const card of [matchCard(context()), boardCard(context())]) {
      const strokes = (await draw(card)).strokes;
      expect(strokes, card?.kind).toContain("brand/0.6");
      expect(strokes, card?.kind).not.toContain("accent/0.6");
    }
    const none = await draw(matchCard(context({ detail: sampleDetail(mine({ award: null })) })));
    expect(none.strokes.filter((stroke) => stroke.startsWith("brand/"))).toEqual([]);
  });
});
