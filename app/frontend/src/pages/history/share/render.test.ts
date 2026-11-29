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
  en,
  listed,
  sampleDetail,
  summaryOf,
  zh,
} from "./fixtures";
import {
  type GameContext,
  type RecordContext,
  type ShareCard,
  boardCard,
  matchCard,
  recordCard,
} from "./model";
import { renderCard } from "./render";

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
  /** Every rounded box, filled or stroked. */
  boxes: { x: number; y: number; w: number; h: number }[];
  /** Every translation: a diamond's centre among them. */
  moves: { x: number; y: number }[];
}

/** A 2D context that keeps the texts, boxes and translations it is given. */
function recorder(): { ctx: CanvasRenderingContext2D; drawn: Drawn } {
  const drawn: Drawn = { texts: [], boxes: [], moves: [] };
  const state: Record<PropertyKey, unknown> = { font: "400 10px sans-serif", textAlign: "start" };
  const gradient = { addColorStop: () => undefined };
  const calls: Record<PropertyKey, unknown> = {
    measureText: (text: string) => ({ width: measure(text, String(state.font)) }),
    fillText: (text: string, x: number, y: number) => {
      drawn.texts.push({ text, x, y, align: String(state.textAlign) });
    },
    roundRect: (x: number, y: number, w: number, h: number) => {
      drawn.boxes.push({ x, y, w, h });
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

async function draw(card: ShareCard | null): Promise<Drawn> {
  if (!card) throw new Error("no card");
  const { ctx, drawn } = recorder();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(ctx as never);
  vi.spyOn(HTMLCanvasElement.prototype, "toBlob").mockImplementation((done) => done(new Blob()));
  await renderCard(card, KIT, null);
  return drawn;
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
