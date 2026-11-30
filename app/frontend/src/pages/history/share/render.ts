// Draws a share card's model with Canvas 2D at the coordinates of share-spec.json's craft section,
// in logical pixels 540 wide, and returns the PNG at twice that. The order is the spec's: ground,
// art and its scrim, glows, plates and panels, text and pictures, the crest, the ribbon, the
// footer, and the frame last. The picked card, which the spec does not draw, is made of the same
// parts: the recent card's art, plate and identity, the board card's rows, the shared footer.
import { TIER_COLORS, type TierTone } from "@winer/shared";

import { assetUrl } from "../../../lib/assets";
import { FEATS, type FeatTone } from "../../../lib/feats";
import {
  type Face,
  type Kit,
  SCALE,
  type Token,
  WIDTH,
  diamond,
  font,
  hexPath,
  loadFaces,
  loadImage,
  mono,
  pictureUrl,
  roundPath,
  sans,
  splitFigures,
} from "./canvas";
import {
  type BoardCard,
  type BoardFigure,
  type BoardPlayer,
  type BoardRow,
  type BoardSide,
  type Comparison,
  type CountTone,
  type Figures,
  type Grade,
  type Ink,
  type MatchCard,
  type Medal,
  PICKED_LIMIT,
  type PickedCard,
  type PickedRow,
  type Picture,
  type RankCell,
  type RecordCard,
  type ShareCard,
} from "./model";

export const HEIGHT = { match: 720, board: 960, record: 720 } as const;

/** The picked card's rows, one card of 44px rows from y 320 as the full-game card's teams are, and
 *  the 64 under the last for the gap and the footer: ten rows make it 824, within the board's 960. */
const PICKED_TOP = 320;
const PICKED_ROW = 44;
const PICKED_FOOT = 64;

/** The picked card's height for `games` rows. */
export function pickedHeight(games: number): number {
  return PICKED_TOP + PICKED_ROW * Math.min(games, PICKED_LIMIT) + PICKED_FOOT;
}

/** A card's height in logical pixels: fixed, but for the picked card's, which follows its rows. */
export function heightOf(card: ShareCard): number {
  return card.kind === "picked" ? pickedHeight(card.rows.length) : HEIGHT[card.kind];
}

export interface Rendered {
  blob: Blob;
  /** Pictures that did not load, drawn as their first letter. */
  missing: number;
  /** The splash did not load: the champion's icon stands in for it. */
  splashMissing: boolean;
}

/** Every face the cards draw with, loaded before the first stroke. */
const FACES: readonly Face[] = [
  ...[12, 13, 14, 15, 16].map((size) => sans(400, size)),
  ...[12, 13, 14, 20, 24, 28, 32, 40, 52, 60].map((size) => sans(700, size)),
  ...[12, 13, 14].map((size) => mono(400, size)),
  ...[12, 13, 14, 15, 16, 18, 20, 22, 28, 36].map((size) => mono(600, size)),
  mono(700, 40),
];

const TONE_TOKEN: Record<TierTone, Token> = {
  best: "accent-text",
  good: "win",
  middle: "fg-muted",
  weak: "warning",
  worst: "loss",
};

/** How a chip is filled: solid, neutral, or a tone at 16% over its ground (DESIGN.md, Feats). */
type ChipLook = FeatTone | CountTone | "win" | "loss" | "soft";

const CHIP_TOKEN: Partial<Record<ChipLook, Token>> = {
  double: "feat-double",
  triple: "feat-triple",
  quadra: "feat-quadra",
  penta: "feat-penta",
  legend: "feat-legend",
  blood: "feat-blood",
  best: "best",
  away: "danger",
  win: "win",
  loss: "loss",
};

type Align = "left" | "right" | "center";

interface Segment {
  text: string;
  face: Face;
  ink: Token;
  /** Room on each side, in px. */
  pad?: number;
}

/** The canvas, the kit and the pictures that loaded, with the drawing every card shares. */
class Painter {
  constructor(
    readonly ctx: CanvasRenderingContext2D,
    readonly kit: Kit,
    readonly images: ReadonlyMap<string, HTMLImageElement | null>,
  ) {}

  color(token: Token, alpha = 1): string {
    return this.kit.color(token, alpha);
  }

  width(text: string, face: Face): number {
    this.ctx.font = font(face);
    return this.ctx.measureText(text).width;
  }

  /** `face` at the largest size from its own down to `min`, in half pixels, at which `text` fits
   *  `max`; `null` when it is too wide even at `min`. */
  shrunk(text: string, face: Face, max: number, min: number): Face | null {
    for (let size = face.size; size >= min; size -= 0.5) {
      const tried = { ...face, size };
      if (this.width(text, tried) <= max) return tried;
    }
    return null;
  }

  /** `text`, cut with … until it fits `max`. */
  fit(text: string, face: Face, max: number): string {
    if (this.width(text, face) <= max) return text;
    const characters = Array.from(text);
    while (characters.length > 0 && this.width(`${characters.join("")}…`, face) > max)
      characters.pop();
    return `${characters.join("").trimEnd()}…`;
  }

  /** One run of text whose middle (or, with `alphabetic`, baseline) sits at `y`. */
  text(
    text: string,
    x: number,
    y: number,
    face: Face,
    ink: Token,
    {
      align = "left",
      max,
      shrink,
      baseline = "middle",
      alpha = 1,
    }: {
      align?: Align;
      max?: number;
      /** The smallest size `text` may take to fit `max` whole before it is cut: a player's name,
       *  which the game keeps to 16 characters (a Chinese one counting two), is drawn whole. */
      shrink?: number;
      baseline?: CanvasTextBaseline;
      alpha?: number;
    } = {},
  ): number {
    let shown = text;
    let drawn = face;
    if (max !== undefined && this.width(text, face) > max) {
      const smaller = shrink === undefined ? null : this.shrunk(text, face, max, shrink);
      if (smaller) drawn = smaller;
      else {
        if (shrink !== undefined) drawn = { ...face, size: Math.min(face.size, shrink) };
        shown = this.fit(text, drawn, max);
      }
    }
    const { ctx } = this;
    ctx.font = font(drawn);
    ctx.fillStyle = this.color(ink, alpha);
    ctx.textAlign = align;
    ctx.textBaseline = baseline;
    ctx.fillText(shown, x, y);
    return ctx.measureText(shown).width;
  }

  segmentsWidth(segments: readonly Segment[]): number {
    return segments.reduce(
      (sum, segment) => sum + this.width(segment.text, segment.face) + 2 * (segment.pad ?? 0),
      0,
    );
  }

  /** Runs side by side, each in its own face and ink. */
  segments(
    segments: readonly Segment[],
    x: number,
    y: number,
    align: Align = "left",
    baseline: CanvasTextBaseline = "middle",
  ): number {
    const total = this.segmentsWidth(segments);
    let at = align === "left" ? x : align === "right" ? x - total : x - total / 2;
    for (const segment of segments) {
      const pad = segment.pad ?? 0;
      at +=
        pad + this.text(segment.text, at + pad, y, segment.face, segment.ink, { baseline }) + pad;
    }
    return total;
  }

  /** Words in `words`, every figure in `figures`, cut from the end to fit `max`. */
  figures(
    text: string,
    x: number,
    y: number,
    words: Face,
    figures: Face,
    ink: Token,
    {
      align = "left",
      max,
      figureInk = ink,
      baseline = "middle",
    }: {
      align?: Align;
      max?: number;
      figureInk?: Token;
      baseline?: CanvasTextBaseline;
    } = {},
  ): number {
    const build = (value: string): Segment[] =>
      splitFigures(value).map((part) => ({
        text: part.text,
        face: part.figure ? figures : words,
        ink: part.figure ? figureInk : ink,
      }));
    let segments = build(text);
    if (max !== undefined && this.segmentsWidth(segments) > max) {
      const characters = Array.from(text);
      while (characters.length > 0) {
        characters.pop();
        segments = build(`${characters.join("").trimEnd()}…`);
        if (this.segmentsWidth(segments) <= max) break;
      }
    }
    return this.segments(segments, x, y, align, baseline);
  }

  /** A 1px line just inside a box, as the app's `hairline` draws it. */
  hairline(x: number, y: number, w: number, h: number, r: number, token: Token, alpha = 1) {
    const { ctx } = this;
    roundPath(ctx, x + 0.5, y + 0.5, w - 1, h - 1, Math.max(0, r - 0.5));
    ctx.lineWidth = 1;
    ctx.strokeStyle = this.color(token, alpha);
    ctx.stroke();
  }

  fillRound(x: number, y: number, w: number, h: number, r: number, fill: string | CanvasGradient) {
    roundPath(this.ctx, x, y, w, h, r);
    this.ctx.fillStyle = fill;
    this.ctx.fill();
  }

  /** A picture in a rounded square (or a circle), its letter on `inset2` where it did not load. */
  picture(
    picture: Picture,
    x: number,
    y: number,
    size: number,
    radius: number,
    { circle = false, hairline = true, gray = false, ground = "inset2" as Token } = {},
  ): void {
    const { ctx } = this;
    const url = pictureUrl(picture);
    const image = url ? (this.images.get(url) ?? null) : null;
    ctx.save();
    if (circle) {
      ctx.beginPath();
      ctx.arc(x + size / 2, y + size / 2, size / 2, 0, Math.PI * 2);
    } else roundPath(ctx, x, y, size, size, radius);
    ctx.clip();
    if (image) {
      if (gray) ctx.filter = "grayscale(1)";
      ctx.drawImage(image, x, y, size, size);
      ctx.filter = "none";
    } else {
      ctx.fillStyle = this.color(ground);
      ctx.fillRect(x, y, size, size);
      if (picture.kind !== "empty" && picture.initial) {
        const letter = size >= 44 ? sans(700, Math.round(size * 0.38)) : sans(400, 12);
        this.text(picture.initial, x + size / 2, y + size / 2, letter, "fg-muted", {
          align: "center",
        });
      }
    }
    ctx.restore();
    if (hairline) {
      if (circle) {
        ctx.beginPath();
        ctx.arc(x + size / 2, y + size / 2, size / 2 - 0.5, 0, Math.PI * 2);
        ctx.lineWidth = 1;
        ctx.strokeStyle = this.color("border");
        ctx.stroke();
      } else this.hairline(x, y, size, size, radius, "border");
    }
  }

  /** A Lucide glyph from the probe, `size` px square from (x, y). */
  glyph(name: string, x: number, y: number, size: number, ink: Token): void {
    const path = this.kit.glyphs.get(name);
    if (!path) return;
    const { ctx } = this;
    ctx.save();
    ctx.translate(x, y);
    ctx.scale(size / 24, size / 24);
    ctx.lineWidth = 2;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.strokeStyle = this.color(ink);
    ctx.stroke(path);
    ctx.restore();
  }

  /** A chip, 6px of padding a side, 12px bold; returns its width. */
  chip(
    text: string,
    look: ChipLook,
    x: number,
    y: number,
    {
      height = 20,
      glyph,
      measure = false,
    }: { height?: number; glyph?: string; measure?: boolean } = {},
  ): number {
    const face = sans(700, 12);
    const w = 12 + (glyph ? 16 : 0) + this.width(text, face);
    if (measure) return w;
    const { ctx } = this;
    const token = CHIP_TOKEN[look];
    let ink: Token = "fg";
    if (look === "brand") {
      this.fillRound(x, y, w, height, 4, this.color("brand"));
      ink = "brand-fg";
    } else if (look === "neutral") {
      this.fillRound(x, y, w, height, 4, this.color("raised"));
      this.hairline(x, y, w, height, 4, "border-strong");
    } else if (look === "soft") {
      this.fillRound(x, y, w, height, 4, this.color("fg", 0.15));
    } else if (token && (look === "penta" || look === "legend")) {
      // The two rarest feats carry a sheen and a ring of their own colour.
      const sheen = ctx.createLinearGradient(x, 0, x + w, 0);
      sheen.addColorStop(0, this.color(token, 0.26));
      sheen.addColorStop(1, this.color(token, 0.1));
      this.fillRound(x, y, w, height, 4, sheen);
      this.hairline(x, y, w, height, 4, token, 0.26);
      ink = token;
    } else if (token) {
      this.fillRound(x, y, w, height, 4, this.color(token, 0.16));
      ink = token;
    }
    if (glyph) this.glyph(glyph, x + 6, y + (height - 12) / 2, 12, ink);
    this.text(text, x + 6 + (glyph ? 16 : 0), y + height / 2, face, ink);
    return w;
  }

  /** The splash across the top and the scrim that fades it into the card (ART_STACK); where it
   *  did not load, the champion's icon in `box` (96px from (222, 72) unless a card says). */
  art(
    image: HTMLImageElement | null,
    height: number,
    vignette: [cx: number, cy: number, inner: number, outer: number],
    fade: number,
    fallback: Picture | null,
    box: { x: number; y: number; size: number } = { x: 222, y: 72, size: 96 },
  ): void {
    const { ctx } = this;
    if (image) {
      // Cover, focused a little above the middle where the faces are; 1280×720 never upscales.
      const scale = Math.max(WIDTH / image.naturalWidth, height / image.naturalHeight);
      const [sw, sh] = [WIDTH / scale, height / scale];
      ctx.drawImage(
        image,
        (image.naturalWidth - sw) * 0.5,
        (image.naturalHeight - sh) * 0.3,
        sw,
        sh,
        0,
        0,
        WIDTH,
        height,
      );
    } else {
      ctx.fillStyle = this.color("inset2");
      ctx.fillRect(0, 0, WIDTH, height);
      if (fallback) {
        const { x, y, size } = box;
        const radius = Math.round(size / 9.6);
        this.picture(fallback, x, y, size, radius, { hairline: false });
        roundPath(ctx, x - 1, y - 1, size + 2, size + 2, radius + 1);
        ctx.lineWidth = 2;
        ctx.strokeStyle = this.color("accent", 0.5);
        ctx.stroke();
      }
    }
    ctx.fillStyle = this.color("canvas", 0.12);
    ctx.fillRect(0, 0, WIDTH, height);
    const [cx, cy, inner, outer] = vignette;
    const round = ctx.createRadialGradient(cx, cy, inner, cx, cy, outer);
    round.addColorStop(0, this.color("canvas", 0));
    round.addColorStop(1, this.color("canvas", 0.6));
    ctx.fillStyle = round;
    ctx.fillRect(0, 0, WIDTH, height);
    const top = ctx.createLinearGradient(0, 0, 0, 96);
    top.addColorStop(0, this.color("canvas", 0.72));
    top.addColorStop(1, this.color("canvas", 0));
    ctx.fillStyle = top;
    ctx.fillRect(0, 0, WIDTH, 96);
    const bottom = ctx.createLinearGradient(0, fade, 0, height);
    for (const [stop, alpha] of [
      [0, 0],
      [0.45, 0.62],
      [0.72, 0.92],
      [1, 1],
    ] as const)
      bottom.addColorStop(stop, this.color("canvas", alpha));
    ctx.fillStyle = bottom;
    ctx.fillRect(0, fade, WIDTH, height - fade);
  }

  /** A small dark plate over the art, 24px high from y 20, its texts 8px apart. */
  plate(edge: number, align: "left" | "right", parts: readonly { text: string; face: Face }[]) {
    const widths = parts.map((part) => this.width(part.text, part.face));
    const w = widths.reduce((sum, width) => sum + width, 0) + 8 * (parts.length - 1) + 16;
    const x = align === "left" ? edge : edge - w;
    this.fillRound(x, 20, w, 24, 4, this.color("canvas", 0.8));
    this.hairline(x, 20, w, 24, 4, "accent", 0.5);
    let at = x + 8;
    parts.forEach((part, index) => {
      this.text(part.text, at, 32, part.face, "fg");
      at += (widths[index] ?? 0) + 8;
    });
  }

  glow(cx: number, cy: number, r: number, alpha: number): void {
    const { ctx } = this;
    const glow = ctx.createRadialGradient(cx, cy, 0, cx, cy, r * 2.4);
    glow.addColorStop(0, this.color("accent", alpha));
    glow.addColorStop(1, this.color("accent", 0));
    ctx.fillStyle = glow;
    ctx.beginPath();
    ctx.arc(cx, cy, r * 2.4, 0, Math.PI * 2);
    ctx.fill();
  }

  /** The hexagon seal: an MVP's outer ring in winer's gold, the raised body under a drop shadow,
   *  an engraved lattice, a 2px rim and an inner rim. */
  seal(cx: number, cy: number, r: number, inner: number, ring: boolean): void {
    const { ctx } = this;
    if (ring) {
      hexPath(ctx, cx, cy, r + 6);
      ctx.lineWidth = 1;
      ctx.strokeStyle = this.color("brand", 0.6);
      ctx.stroke();
    }
    ctx.save();
    // A canvas shadow ignores the transform, so it is given in the PNG's pixels.
    ctx.shadowColor = this.kit.shadow.color;
    ctx.shadowBlur = this.kit.shadow.blur * SCALE;
    ctx.shadowOffsetY = this.kit.shadow.y * SCALE;
    const body = ctx.createRadialGradient(cx, cy - r * 0.4, 0, cx, cy - r * 0.4, r * 1.3);
    body.addColorStop(0, this.color("raised"));
    body.addColorStop(1, this.color("canvas"));
    hexPath(ctx, cx, cy, r);
    ctx.fillStyle = body;
    ctx.fill();
    ctx.restore();
    ctx.save();
    hexPath(ctx, cx, cy, inner);
    ctx.clip();
    this.lattice(cx, cy, r);
    ctx.restore();
    hexPath(ctx, cx, cy, r);
    ctx.lineWidth = 2;
    ctx.strokeStyle = this.color("accent");
    ctx.stroke();
    hexPath(ctx, cx, cy, inner);
    ctx.lineWidth = 1;
    ctx.strokeStyle = this.color("accent", 0.35);
    ctx.stroke();
  }

  /** Pointy-top hexagons of radius 8, √3·8 apart in a row, rows 12 apart, odd rows offset. */
  lattice(cx: number, cy: number, extent: number): void {
    const { ctx } = this;
    const r = 8;
    const step = Math.sqrt(3) * r;
    const rows = Math.ceil(extent / (1.5 * r)) + 1;
    const columns = Math.ceil(extent / step) + 1;
    ctx.beginPath();
    for (let row = -rows; row <= rows; row += 1) {
      const y = cy + row * 1.5 * r;
      const offset = row % 2 === 0 ? 0 : step / 2;
      for (let column = -columns; column <= columns; column += 1) {
        const x = cx + column * step + offset;
        for (let index = 0; index < 6; index += 1) {
          const angle = ((-90 + 60 * index) * Math.PI) / 180;
          const [px, py] = [x + r * Math.cos(angle), y + r * Math.sin(angle)];
          if (index === 0) ctx.moveTo(px, py);
          else ctx.lineTo(px, py);
        }
        ctx.closePath();
      }
    }
    ctx.lineWidth = 1;
    ctx.strokeStyle = this.color("accent", 0.1);
    ctx.stroke();
  }

  /** A grade's letter on a crest, its `+` smaller and raised; S+ in the accent's gradient. */
  crestLetter(
    grade: Grade,
    cx: number,
    baseline: number,
    size: number,
    plus: { size: number; baseline: number },
  ): void {
    const { ctx } = this;
    const [main, raised] = grade.letter.endsWith("+")
      ? [grade.letter.slice(0, -1), "+"]
      : [grade.letter, ""];
    const mainFace = sans(700, size);
    const plusFace = sans(700, plus.size);
    const mainWidth = this.width(main, mainFace);
    const total = mainWidth + (raised ? 1 + this.width(raised, plusFace) : 0);
    const x = cx - total / 2;
    let fill: string | CanvasGradient = this.color(TONE_TOKEN[grade.tone]);
    if (grade.tone === "best") {
      const gold = ctx.createLinearGradient(0, baseline - size * 0.733, 0, baseline);
      gold.addColorStop(0, this.color("accent-text"));
      gold.addColorStop(1, this.color("accent"));
      fill = gold;
    }
    ctx.save();
    ctx.shadowColor = this.color("canvas", 0.8);
    ctx.shadowBlur = 6 * SCALE;
    ctx.shadowOffsetY = 2 * SCALE;
    ctx.fillStyle = fill;
    ctx.textAlign = "left";
    ctx.textBaseline = "alphabetic";
    ctx.font = font(mainFace);
    ctx.fillText(main, x, baseline);
    if (raised) {
      ctx.font = font(plusFace);
      ctx.fillText(raised, x + mainWidth + 1, plus.baseline);
    }
    ctx.restore();
  }

  /** The award on the crest's top vertex: a solid tab in winer's gold for MVP, a neutral one for
   *  SVP, an accent diamond for none. */
  awardTab(cx: number, cy: number, award: "mvp" | "svp" | null): void {
    if (!award) {
      diamond(this.ctx, cx, cy, 8, this.color("accent"));
      return;
    }
    const [x, y] = [cx - 28, cy - 12];
    if (award === "mvp") this.fillRound(x, y, 56, 24, 4, this.color("brand"));
    else {
      this.fillRound(x, y, 56, 24, 4, this.color("raised"));
      this.hairline(x, y, 56, 24, 4, "border-strong");
    }
    this.ctx.letterSpacing = "0.06em";
    this.text(
      award === "mvp" ? "MVP" : "SVP",
      cx,
      cy,
      sans(700, 13),
      award === "mvp" ? "brand-fg" : "fg",
      {
        align: "center",
      },
    );
    this.ctx.letterSpacing = "0px";
  }

  /** The 称号 band: a notched ribbon with an accent cap, a flame for a roast title, a diamond for a
   *  grade's or tier's name. Its width follows the text, between 160 and `max`. */
  ribbon(x: number, y: number, ribbon: { text: string; roast: boolean }, max: number): void {
    const { ctx } = this;
    const face = sans(700, 20);
    const w = Math.min(
      max,
      Math.max(160, this.width(ribbon.text, face) + (ribbon.roast ? 16 : 8) + 52),
    );
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.lineTo(x + w, y);
    ctx.lineTo(x + w - 10, y + 18);
    ctx.lineTo(x + w, y + 36);
    ctx.lineTo(x, y + 36);
    ctx.closePath();
    const band = ctx.createLinearGradient(x, 0, x + w, 0);
    band.addColorStop(0, this.color("accent", 0.24));
    band.addColorStop(1, this.color("accent", 0.06));
    ctx.fillStyle = band;
    ctx.fill();
    ctx.beginPath();
    ctx.moveTo(x, y + 0.5);
    ctx.lineTo(x + w, y + 0.5);
    ctx.moveTo(x, y + 35.5);
    ctx.lineTo(x + w, y + 35.5);
    ctx.lineWidth = 1;
    ctx.strokeStyle = this.color("accent", 0.55);
    ctx.stroke();
    ctx.fillStyle = this.color("accent");
    ctx.fillRect(x, y, 3, 36);
    if (ribbon.roast) this.glyph("flame", x + 12, y + 10, 16, "warning");
    else diamond(ctx, x + 16, y + 18, 8, this.color("accent"));
    const textX = x + (ribbon.roast ? 36 : 30);
    this.text(ribbon.text, textX, y + 18, face, "fg", { max: x + w - 22 - textX });
  }

  logo(x: number, y: number, size: number): void {
    const { ctx } = this;
    ctx.save();
    ctx.translate(x, y);
    ctx.scale(size / 512, size / 512);
    for (const part of this.kit.logo) {
      if (part.fill && part.fill !== "none") {
        ctx.fillStyle = part.fill;
        ctx.fill(part.path);
      }
      if (part.stroke && part.stroke !== "none" && part.strokeWidth > 0) {
        ctx.strokeStyle = part.stroke;
        ctx.lineWidth = part.strokeWidth;
        ctx.lineJoin = "round";
        ctx.stroke(part.path);
      }
    }
    ctx.restore();
  }

  /** A divider with a diamond in its middle, the logo and the brand, and a text on the right. */
  footer(y: number, brand: string, right: string): void {
    const { ctx } = this;
    ctx.fillStyle = this.color("accent", 0.3);
    ctx.fillRect(24, y - 0.5, 238, 1);
    ctx.fillRect(278, y - 0.5, 238, 1);
    diamond(ctx, 270, y, 8, this.color("accent", 0.9));
    this.logo(24, y + 14, 20);
    const brandWidth = this.text(brand, 50, y + 24, sans(700, 12), "fg-muted");
    this.figures(right, 516, y + 24, sans(400, 12), mono(400, 12), "fg-muted", {
      align: "right",
      max: 516 - (50 + brandWidth + 24),
    });
  }

  /** The 1px accent line 8px inside the card and a 2px bracket at each corner: drawn last. */
  frame(height: number): void {
    const { ctx } = this;
    ctx.lineWidth = 1;
    ctx.strokeStyle = this.color("accent", 0.35);
    ctx.strokeRect(8, 8, WIDTH - 16, height - 16);
    ctx.lineWidth = 2;
    ctx.lineCap = "square";
    ctx.strokeStyle = this.color("accent");
    const [x0, y0, x1, y1] = [8, 8, WIDTH - 8, height - 8];
    for (const [x, y, dx, dy] of [
      [x0, y0, 1, 1],
      [x1, y0, -1, 1],
      [x0, y1, 1, -1],
      [x1, y1, -1, -1],
    ] as const) {
      ctx.beginPath();
      ctx.moveTo(x, y + dy * 20);
      ctx.lineTo(x, y);
      ctx.lineTo(x + dx * 20, y);
      ctx.stroke();
    }
    ctx.lineCap = "butt";
  }

  /** `11 / 2 / 9` and the like: kills and assists in `fg`, deaths in `loss`. */
  kda(
    kills: number,
    deaths: number,
    assists: number,
    x: number,
    y: number,
    face: Face,
    { pad, slash, align }: { pad: number; slash: Token; align: Align },
  ): void {
    this.segments(
      [
        { text: String(kills), face, ink: "fg" },
        { text: "/", face, ink: slash, pad },
        { text: String(deaths), face, ink: "loss" },
        { text: "/", face, ink: slash, pad },
        { text: String(assists), face, ink: "fg" },
      ],
      x,
      y,
      align,
    );
  }
}

/** Every picture a card holds, to load before drawing. */
function picturesOf(card: ShareCard): Picture[] {
  switch (card.kind) {
    case "match":
      return [
        card.champion,
        ...card.build.spells,
        ...(card.build.runes ? [card.build.runes.keystone, card.build.runes.style] : []),
        ...card.build.augments.map((augment) => augment.picture),
        ...card.build.items,
      ];
    case "board":
      return [
        ...(card.player ? [card.player.champion] : []),
        ...card.sides.flatMap((side) => [...side.bans, ...side.rows.map((row) => row.champion)]),
      ];
    case "record":
      return [
        card.profile,
        ...(card.artIcon ? [card.artIcon] : []),
        ...card.champions.map((tile) => tile.champion),
        ...(card.best ? [card.best.champion] : []),
      ];
    case "picked":
      return [
        card.profile,
        ...(card.artIcon ? [card.artIcon] : []),
        ...card.rows.map((row) => row.champion),
      ];
  }
}

/** Draws `card` with `kit`, its splash read from `splash` (an LCU path), and returns the PNG. */
export async function renderCard(
  card: ShareCard,
  kit: Kit,
  splash: string | null,
): Promise<Rendered> {
  await loadFaces(FACES);
  const urls = [
    ...new Set(
      picturesOf(card)
        .map(pictureUrl)
        .filter((url): url is string => url !== undefined),
    ),
  ];
  const splashUrl = splash ? assetUrl(splash) : undefined;
  const [loaded, art] = await Promise.all([
    Promise.all(urls.map(async (url) => [url, await loadImage(url)] as const)),
    splashUrl ? loadImage(splashUrl) : Promise.resolve(null),
  ]);
  const images = new Map(loaded);
  const height = heightOf(card);
  const canvas = document.createElement("canvas");
  canvas.width = WIDTH * SCALE;
  canvas.height = height * SCALE;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("this window cannot draw on a canvas");
  ctx.scale(SCALE, SCALE);
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = "high";
  const painter = new Painter(ctx, kit, images);
  // An opaque card with square corners: chat apps round them, and the clipboard drops alpha.
  ctx.fillStyle = painter.color("canvas");
  ctx.fillRect(0, 0, WIDTH, height);
  if (card.kind === "match") drawMatch(painter, card, art);
  else if (card.kind === "board") drawBoard(painter, card, art);
  else if (card.kind === "record") drawRecord(painter, card, art);
  else drawPicked(painter, card, art);
  painter.frame(height);
  const blob = await new Promise<Blob>((resolve, reject) =>
    canvas.toBlob(
      (made) => (made ? resolve(made) : reject(new Error("the card could not be encoded"))),
      "image/png",
    ),
  );
  return {
    blob,
    missing: urls.filter((url) => images.get(url) === null).length,
    splashMissing: card.art !== null && art === null,
  };
}

// ---- 个人卡 -------------------------------------------------------------------------------------

function drawMatch(p: Painter, card: MatchCard, art: HTMLImageElement | null): void {
  const { ctx } = p;
  p.art(art, 304, [270, 128, 160, 420], 168, card.champion);
  p.glow(444, 296, 64, card.award === "mvp" ? 0.3 : 0.22);
  p.plate(24, "left", [
    { text: card.queue, face: sans(700, 12) },
    { text: card.time, face: mono(400, 12) },
  ]);
  p.plate(516, "right", [
    { text: card.words.patch, face: sans(400, 12) },
    { text: card.patch, face: mono(400, 12) },
  ]);

  p.text(card.result.text, 24, 272, sans(700, 40), card.result.ink, { max: 348 });
  meta(p, [card.championName, card.level, card.length, card.kills], 24, 310, 348);

  // Without a score the ribbon, its reason and the quip go, and what follows moves up.
  const shift = card.ribbon ? 0 : 92;
  if (card.why) p.text(card.why.text, 24, 382, sans(400, 13), "fg-muted", { max: 348 });
  if (card.evaluation) {
    const segments: { text: string; face: Face; ink: Token }[] = [];
    if (card.evaluation.grade) {
      segments.push(
        { text: card.evaluation.grade.text, face: sans(700, 14), ink: card.evaluation.grade.ink },
        { text: " · ", face: sans(400, 14), ink: "fg-muted" },
      );
    }
    segments.push({ text: card.evaluation.quoted, face: sans(400, 16), ink: "fg" });
    fitLast(p, segments, 348);
    p.segments(segments, 24, 408);
  }

  const { kills, deaths, assists } = card.kda;
  p.kda(kills, deaths, assists, 24, 458 - shift, mono(600, 36), {
    pad: 8,
    slash: "fg-subtle",
    align: "left",
  });
  readout(
    p,
    card.words.kda,
    card.kda.value,
    mono(600, 20),
    card.kda.ink,
    card.damageShare ? 448 - shift : 458 - shift,
  );
  if (card.damageShare)
    readout(p, card.words.damageShare, card.damageShare, mono(600, 14), "fg", 472 - shift);

  card.grid.forEach((cell, index) => {
    const x = index % 2 === 0 ? 24 : 280;
    const y = 496 + Math.floor(index / 2) * 36 - shift;
    p.text(cell.label, x, y + 9, sans(400, 12), "fg-muted");
    p.text(cell.value, x + 190, y + 9, mono(600, 14), cell.best ? "best" : "fg", {
      align: "right",
    });
    if (cell.place) {
      const face = mono(600, 12);
      if (cell.best) {
        const w = p.width(cell.place, face) + 10;
        p.fillRound(x + 236 - w, y, w, 18, 4, p.color("best", 0.16));
        p.text(cell.place, x + 231, y + 9, face, "best", { align: "right" });
      } else
        p.text(cell.place, x + 236, y + 9, face, (cell.rank ?? 99) <= 3 ? "fg" : "fg-muted", {
          align: "right",
        });
    }
    p.fillRound(x, y + 22, 236, 4, 2, p.color("inset2"));
    if (cell.ratio !== null && cell.ratio > 0)
      p.fillRound(
        x,
        y + 22,
        Math.max(4, 236 * cell.ratio),
        4,
        2,
        cell.best ? p.color("best") : p.color("accent", 0.45),
      );
  });

  build(p, card, 612 - shift);

  // The crest: the grade's letter over the score, or the champion where there is no score.
  p.seal(444, 296, 64, 58, card.award === "mvp");
  if (card.crest) {
    p.crestLetter(card.crest.grade, 444, 312, 60, { size: 32, baseline: 290 });
    p.text(card.crest.score, 444, 336, mono(600, 20), "fg", { align: "center" });
  } else {
    ctx.save();
    hexPath(ctx, 444, 296, 58);
    ctx.clip();
    p.picture(card.champion, 444 - 58, 296 - 58, 116, 0, { hairline: false });
    ctx.restore();
  }
  p.awardTab(444, 232, card.award);
  medals(p, card.medals, 444, 368, 128);

  if (card.ribbon) p.ribbon(24, 332, card.ribbon, 348);
  p.footer(672, card.words.brand, signature(card));
}

/** The footer's right side on a game's cards: the name while it is shown, and the region, each
 *  only when there is one (no region is known while no client is connected). */
function signature(card: { name: string | null; region: string }): string {
  return [card.name, card.region].filter(Boolean).join(" · ");
}

/** `阿狸 · 18 级 · 31分42秒 · 击杀 36:16`: figures in mono, the champion's name shortened before any
 *  number is cut. */
function meta(p: Painter, pieces: readonly (string | null)[], x: number, y: number, max: number) {
  const words = sans(400, 14);
  const figures = mono(400, 13);
  const shown = pieces.filter((piece): piece is string => Boolean(piece));
  const segmentsOf = (text: string): Segment[] =>
    splitFigures(text).map((part) => ({
      text: part.text,
      face: part.figure ? figures : words,
      ink: "fg-muted",
    }));
  // A separator with room on both sides: YaHei's spaces are narrow.
  const dot = { text: "·", face: words, ink: "fg-subtle" as Token };
  const gaps = (shown.length - 1) * (12 + p.width("·", words));
  const restWidth = shown
    .slice(1)
    .reduce((sum, piece) => sum + p.segmentsWidth(segmentsOf(piece)), 0);
  const first = shown[0] ? p.fit(shown[0], words, Math.max(24, max - gaps - restWidth)) : "";
  let at = x;
  [first, ...shown.slice(1)].forEach((piece, index) => {
    if (index > 0) {
      at += 6;
      at += p.segments([dot], at, y);
      at += 6;
    }
    at += p.segments(segmentsOf(piece), at, y);
  });
}

/** Shortens the last segment until the line fits `max`. */
function fitLast(p: Painter, segments: Segment[], max: number): void {
  const last = segments.at(-1);
  if (!last) return;
  const before = p.segmentsWidth(segments.slice(0, -1));
  last.text = p.fit(last.text, last.face, Math.max(24, max - before));
}

/** A label and its value, right-aligned at 516: `KDA 10`, `伤害占比 37%`. */
function readout(p: Painter, label: string, value: string, face: Face, ink: Ink, y: number) {
  const valueWidth = p.text(value, 516, y, face, ink, { align: "right" });
  p.text(label, 516 - valueWidth - 6, y, sans(400, 12), "fg-muted", { align: "right" });
}

/** The spells, the runes or the augments, the items and the trinket, 32px from `top`. */
function build(p: Painter, card: MatchCard, top: number): void {
  const { ctx } = p;
  const mid = top + 16;
  const { spells, runes, augments, items } = card.build;
  spells.forEach((spell, index) => p.picture(spell, 24 + index * 36, top, 32, 4));
  if (augments.length > 0) {
    augments.forEach((augment, index) => {
      const x = 104 + index * 36;
      p.fillRound(x, top, 32, 32, 4, p.color("glyph-plate"));
      p.picture(augment.picture, x, top, 32, 4, { hairline: false, ground: "glyph-plate" });
      if (augment.rarity) {
        roundPath(ctx, x - 0.75, top - 0.75, 33.5, 33.5, 4.75);
        ctx.lineWidth = 1.5;
        ctx.strokeStyle = p.color(`rarity-${augment.rarity}`);
        ctx.stroke();
      }
    });
  } else if (runes) {
    for (const [picture, cx, r, size] of [
      [runes.keystone, 120, 16, 28],
      [runes.style, 152, 10, 20],
    ] as const) {
      ctx.beginPath();
      ctx.arc(cx, mid, r, 0, Math.PI * 2);
      ctx.fillStyle = p.color("glyph-plate");
      ctx.fill();
      if (picture.kind !== "empty")
        p.picture(picture, cx - size / 2, mid - size / 2, size, size / 2, {
          circle: true,
          hairline: false,
          ground: "glyph-plate",
        });
    }
  }
  items.forEach((item, index) => {
    const x = index < 6 ? 264 + index * 36 : 484;
    p.picture(item, x, top, 32, 4);
  });
}

/** Up to two feat chips centred under the crest, one when two do not fit `room`. */
function medals(p: Painter, list: readonly Medal[], cx: number, top: number, room: number): void {
  const glyphOf = (medal: Medal) =>
    typeof FEATS[medal.feat].icon === "number" ? undefined : medal.feat;
  const widths = list.map((medal) =>
    p.chip(medal.text, medal.tone, 0, 0, { glyph: glyphOf(medal), measure: true }),
  );
  const count =
    widths.length >= 2 && (widths[0] ?? 0) + 6 + (widths[1] ?? 0) <= room
      ? 2
      : Math.min(1, widths.length);
  const shown = list.slice(0, count);
  const total =
    widths.slice(0, count).reduce((sum, width) => sum + width, 0) + 6 * Math.max(0, count - 1);
  let x = cx - total / 2;
  shown.forEach((medal, index) => {
    p.chip(medal.text, medal.tone, x, top, { glyph: glyphOf(medal) });
    x += (widths[index] ?? 0) + 6;
  });
}

// ---- 全场卡 -------------------------------------------------------------------------------------

/** The full-game card, top to bottom (540 × 960): the splash with the sharing player's block over
 *  its fade (the personal card's crest, result, 称号, reason and quip), their six figures under the
 *  本局表现 eyebrow, the teams' band under 双方对比, then each team as one card of five 38px rows. */
const BOARD = {
  art: 220,
  /** Where the splash starts fading: the scrim is about 0.7 at the top of the result's word, 0.8
   *  at its middle and 0.9 at its baseline, and 0.96 from the meta line down. */
  fade: 60,
  /** Where the champion's icon stands in for a splash that did not load: above the result. */
  fallback: { x: 234, y: 48, size: 72 },
  crest: { cx: 444, cy: 200, r: 54, inner: 48 },
  /** The left column, 348 wide: the result's baseline, then the lines' middles. */
  left: { result: 172, meta: 198, ribbon: 214, why: 266, quip: 290, max: 348 },
  /** Without a score there is no ribbon, reason or quip: the result and the meta stand on the
   *  quip's two lines, and the crest (and its feats) ends here, beside them. */
  crestFoot: 302,
  figuresHead: 316,
  figures: 328,
  sidesHead: 390,
  band: 410,
  header: 444,
  teams: [454, 680],
  footer: 912,
} as const;
const TEAM_HEAD = 26;
const TEAM_ROW = 38;

function drawBoard(p: Painter, card: BoardCard, art: HTMLImageElement | null): void {
  const [mine, theirs] = card.sides;
  const { player } = card;
  const own = mine.rows.find((row) => row.own);
  p.art(art, BOARD.art, [270, 76, 140, 400], BOARD.fade, own?.champion ?? null, BOARD.fallback);
  const crestY = player ? crestCentre(player) : BOARD.crest.cy;
  if (player) p.glow(BOARD.crest.cx, crestY, BOARD.crest.r, player.award === "mvp" ? 0.3 : 0.22);
  p.plate(24, "left", [
    { text: card.queue, face: sans(700, 12) },
    { text: card.time, face: mono(400, 12) },
  ]);
  p.plate(516, "right", [
    { text: card.words.patch, face: sans(400, 12) },
    { text: card.patch, face: mono(400, 12) },
  ]);

  if (player) {
    boardHero(p, card, player, crestY);
    if (player.grid.length > 0) {
      sectionHead(p, card.words.figures, BOARD.figuresHead);
      figureStrip(p, player.grid, BOARD.figures);
    }
  }
  sectionHead(p, card.words.sides, BOARD.sidesHead);
  band(p, [card.kills, ...card.comparison], BOARD.band);

  const header = sans(400, 12);
  const y = BOARD.header;
  p.text(card.words.player, 72, y, header, "fg-muted");
  p.text(card.words.kdaColumn, 300, y, header, "fg-muted", { align: "right" });
  p.text(card.words.score, 312, y, header, "fg-muted");
  p.text(card.words.damage, 386, y, header, "fg-muted");
  p.text(card.words.gold, 506, y, header, "fg-muted", { align: "right" });

  teamCard(p, card, mine, BOARD.teams[0]);
  teamCard(p, card, theirs, BOARD.teams[1]);
  p.footer(BOARD.footer, card.words.brand, signature(card));
}

/** The crest's centre: the personal card's place with a score; without one it comes down beside
 *  the result and the meta, its feats (when it has any) still above the first eyebrow. */
function crestCentre(player: BoardPlayer): number {
  if (player.ribbon) return BOARD.crest.cy;
  return BOARD.crestFoot - BOARD.crest.r - (player.medals.length > 0 ? 28 : 0);
}

/** The sharing player over the splash's fade, as the personal card says it: the result with the
 *  line's K/D/A and KDA, who (the name while it is shown) and on what, the 称号 ribbon, its reason,
 *  the quip, and on the right the crest with the award on its top vertex and the feats under it.
 *  A line without a score has no ribbon, reason or quip: its two lines stand where the quip's
 *  would, over the first eyebrow, so no band is left empty above the figures. */
function boardHero(p: Painter, card: BoardCard, player: BoardPlayer, crestY: number): void {
  const { ctx } = p;
  const { left } = BOARD;
  const lift = player.ribbon ? 0 : left.quip - left.meta;

  const baseline = left.result + lift;
  const resultWidth = p.text(card.result.text, 24, baseline, sans(700, 40), card.result.ink, {
    baseline: "alphabetic",
    max: 160,
  });
  const face = mono(600, 28);
  const slash = { face, ink: "fg-muted" as Token, pad: 6 };
  const line: Segment[] = [
    { text: String(player.kda.kills), face, ink: "fg" },
    { text: "/", ...slash },
    { text: String(player.kda.deaths), face, ink: "loss" },
    { text: "/", ...slash },
    { text: String(player.kda.assists), face, ink: "fg" },
  ];
  let x = 24 + resultWidth + 16;
  x += p.segments(line, x, baseline, "left", "alphabetic") + 14;
  const ratio: Segment[] = [
    { text: `${card.words.kda} `, face: sans(400, 12), ink: "fg-muted" },
    { text: player.kda.value, face: mono(600, 16), ink: player.kda.ink },
  ];
  // KDA only where it fits beside them (a long result word in English).
  if (x + p.segmentsWidth(ratio) <= 24 + left.max)
    p.segments(ratio, x, baseline, "left", "alphabetic");

  // Who: the name while it is shown, else the champion, in fg; then the rest of the line.
  metaLine(
    p,
    player.name ?? player.championName,
    [player.name ? player.championName : null, player.level, card.length],
    24,
    left.meta + lift,
    left.max,
  );

  if (player.ribbon) p.ribbon(24, left.ribbon, player.ribbon, left.max);
  if (player.why)
    p.text(player.why.text, 24, left.why, sans(400, 13), "fg-muted", { max: left.max });
  if (player.evaluation) {
    const segments: Segment[] = [];
    if (player.evaluation.grade)
      segments.push(
        {
          text: player.evaluation.grade.text,
          face: sans(700, 14),
          ink: player.evaluation.grade.ink,
        },
        { text: " · ", face: sans(400, 14), ink: "fg-muted" },
      );
    segments.push({ text: player.evaluation.quoted, face: sans(400, 16), ink: "fg" });
    fitLast(p, segments, left.max);
    p.segments(segments, 24, left.quip);
  }

  // The crest: the grade's letter over the score, or the champion where there is no score.
  const { cx, r, inner } = BOARD.crest;
  const cy = crestY;
  p.seal(cx, cy, r, inner, player.award === "mvp");
  if (player.crest) {
    p.crestLetter(player.crest.grade, cx, cy + 16, 52, { size: 28, baseline: cy - 3 });
    p.text(player.crest.score, cx, cy + 36, mono(600, 18), "fg", { align: "center" });
  } else {
    ctx.save();
    hexPath(ctx, cx, cy, inner);
    ctx.clip();
    p.picture(player.champion, cx - inner, cy - inner, inner * 2, 0, { hairline: false });
    ctx.restore();
  }
  p.awardTab(cx, cy - r, player.award);
  medals(p, player.medals, cx, cy + r + 8, 128);
}

/** `暗夜里的光 · 阿狸 · 18 级 · 31分42秒`: the lead in fg, cut first, then the rest as `meta` has them. */
function metaLine(
  p: Painter,
  lead: string,
  rest: readonly (string | null)[],
  x: number,
  y: number,
  max: number,
): void {
  const words = sans(400, 14);
  const figures = mono(400, 13);
  const shown = rest.filter((piece): piece is string => Boolean(piece));
  const segmentsOf = (text: string): Segment[] =>
    splitFigures(text).map((part) => ({
      text: part.text,
      face: part.figure ? figures : words,
      ink: "fg-muted",
    }));
  const dot = { text: "·", face: words, ink: "fg-subtle" as Token };
  const restWidth = shown.reduce(
    (sum, piece) => sum + 12 + p.width("·", words) + p.segmentsWidth(segmentsOf(piece)),
    0,
  );
  let at =
    x + p.text(lead, x, y, sans(700, 14), "fg", { max: Math.max(48, max - restWidth), shrink: 12 });
  for (const piece of shown) {
    at += 6;
    at += p.segments([dot], at, y);
    at += 6;
    at += p.segments(segmentsOf(piece), at, y);
  }
}

/** A part of the full-game card under its name: an accent diamond, the words in 12px bold with a
 *  little tracking (as the recent card's scope), and a hairline on to the margin. The player's
 *  figures and the teams' band are told apart by these as much as by their form. */
function sectionHead(p: Painter, text: string, y: number): void {
  const { ctx } = p;
  diamond(ctx, 27, y, 6, p.color("accent"));
  ctx.letterSpacing = "0.04em";
  const width = p.text(text, 36, y, sans(700, 12), "fg-muted", { max: 240 });
  ctx.letterSpacing = "0px";
  const start = Math.ceil(36 + width + 10);
  ctx.fillStyle = p.color("border");
  ctx.fillRect(start, y - 0.5, 516 - start, 1);
}

/** The personal card's six figures in one row of tiles: the label and the place (第1 on a `best`
 *  pill), the value with its aside where it fits (the damage's share), and a bar against the
 *  game's highest. Tiles 8 apart and the pill's 4px a side leave a label 48.9px beside #1, where
 *  English's widest, Damage, needs 46.8. */
function figureStrip(p: Painter, grid: readonly BoardFigure[], top: number): void {
  const gap = 8;
  const w = (492 - gap * (grid.length - 1)) / grid.length;
  grid.forEach((cell, index) => {
    const x = 24 + index * (w + gap);
    const placeFace = mono(600, 12);
    let placeWidth = 0;
    if (cell.place) {
      if (cell.best) {
        placeWidth = p.width(cell.place, placeFace) + 8;
        p.fillRound(x + w - placeWidth, top - 1, placeWidth, 18, 4, p.color("best", 0.16));
        p.text(cell.place, x + w - 4, top + 8, placeFace, "best", { align: "right" });
      } else
        placeWidth = p.text(
          cell.place,
          x + w,
          top + 8,
          placeFace,
          (cell.rank ?? 99) <= 3 ? "fg" : "fg-muted",
          { align: "right" },
        );
    }
    p.text(cell.label, x, top + 8, sans(400, 12), "fg-muted", {
      max: Math.max(24, w - placeWidth - 4),
    });
    const valueWidth = p.text(cell.value, x, top + 29, mono(600, 18), cell.best ? "best" : "fg", {
      max: w,
    });
    const asideFace = mono(400, 12);
    if (cell.aside && valueWidth + 4 + p.width(cell.aside, asideFace) <= w)
      p.text(cell.aside, x + valueWidth + 4, top + 30, asideFace, "fg-muted");
    p.fillRound(x, top + 42, w, 3, 1.5, p.color("inset2"));
    if (cell.ratio !== null && cell.ratio > 0)
      p.fillRound(
        x,
        top + 42,
        Math.max(3, w * cell.ratio),
        3,
        1.5,
        cell.best ? p.color("best") : p.color("accent", 0.45),
      );
  });
}

/** The teams side by side, a column each: the player's side's value on the left, the label, the
 *  other's on the right, the larger in fg; under them the tug bar, the player's part in accent. */
function band(p: Painter, columns: readonly Comparison[], y: number): void {
  const gap = 12;
  const width = (492 - gap * (columns.length - 1)) / columns.length;
  // Five columns (the Rift with a dragon and a baron) are 88 wide: their figures a size smaller.
  const size = width < 100 ? 13 : 14;
  columns.forEach((column, index) => {
    const x = 24 + index * (width + gap);
    const strong = (lead: boolean) => (lead ? mono(600, size) : mono(400, size));
    p.text(
      column.own,
      x,
      y,
      strong(column.lead === "own"),
      column.lead === "own" ? "fg" : "fg-muted",
    );
    p.text(column.label, x + width / 2, y, sans(400, 12), "fg-muted", { align: "center" });
    p.text(
      column.enemy,
      x + width,
      y,
      strong(column.lead === "enemy"),
      column.lead === "enemy" ? "fg" : "fg-muted",
      { align: "right" },
    );
    const part = Math.round((width - 2) * column.share);
    if (part > 0) p.fillRound(x, y + 12, part, 4, 2, p.color("accent"));
    if (part < width - 2)
      p.fillRound(
        x + part + (part > 0 ? 2 : 0),
        y + 12,
        width - part - (part > 0 ? 2 : 0),
        4,
        2,
        p.color("border-strong"),
      );
  });
}

function dot(p: Painter, cx: number, cy: number, token: Token): void {
  p.ctx.beginPath();
  p.ctx.arc(cx, cy, 4, 0, Math.PI * 2);
  p.ctx.fillStyle = p.color(token);
  p.ctx.fill();
}

/** One team as a card: its head (the side's dot and name, the result, the bans greyed on the
 *  right) over five rows split by hairlines; the player's row tinted, with an accent mark. */
function teamCard(p: Painter, card: BoardCard, side: BoardSide, top: number): void {
  const { ctx } = p;
  const rows = side.rows.slice(0, 5);
  const height = TEAM_HEAD + TEAM_ROW * rows.length;
  p.fillRound(24, top, 492, height, 10, p.color("surface"));
  ctx.save();
  roundPath(ctx, 24, top, 492, height, 10);
  ctx.clip();
  rows.forEach((row, index) => {
    if (!row.own) return;
    ctx.fillStyle = p.color("accent", 0.12);
    ctx.fillRect(24, top + TEAM_HEAD + index * TEAM_ROW, 492, TEAM_ROW);
  });
  ctx.fillStyle = p.color("border");
  for (let index = 0; index < rows.length; index += 1)
    ctx.fillRect(24, top + TEAM_HEAD + index * TEAM_ROW, 492, 1);
  ctx.restore();

  const mid = top + TEAM_HEAD / 2;
  const token: Token | null =
    side.side === "blue" ? "side-blue" : side.side === "red" ? "side-red" : null;
  if (token) dot(p, 40, mid, token);
  const labelX = token ? 50 : 36;
  const labelWidth = p.text(side.label, labelX, mid, sans(700, 13), "fg");
  p.text(side.result.text, labelX + labelWidth + 8, mid, sans(700, 13), side.result.ink);
  const bans = side.bans.slice(0, 5);
  if (bans.length > 0) {
    const start = 506 - (bans.length * 18 + (bans.length - 1) * 4);
    bans.forEach((ban, index) =>
      p.picture(ban, start + index * 22, mid - 9, 18, 4, { gray: true }),
    );
    p.text(card.words.bans, start - 8, mid, sans(400, 12), "fg-muted", { align: "right" });
  }
  rows.forEach((row, index) => boardRow(p, card, row, top + TEAM_HEAD + index * TEAM_ROW));
  p.hairline(24, top, 492, height, 10, "border");
}

/** One player, 38 tall from `y`: the champion, the name (the award after it) over the title or
 *  the grade's name; K/D/A over KDA, ending at 300; the grade and the score, or — without one;
 *  the damage with its bar, the gold. A name too wide for the award's side even at 12px (a
 *  16-character Latin one) has its line to itself, and the award leads the second line. */
function boardRow(p: Painter, card: BoardCard, row: BoardRow, y: number): void {
  const { ctx } = p;
  // The player's row: an accent mark inside the card's edge, clear of its corners.
  if (row.own) p.fillRound(28, y + 8, 3, TEAM_ROW - 16, 1.5, p.color("accent"));
  p.picture(row.champion, 36, y + 5, 28, 6);

  // The name, then the award; on the rows only fg and fg-muted read well enough.
  const nameFace = row.own ? sans(700, 14) : sans(400, 14);
  const kdaFace = mono(400, 14);
  const kdaWidth = p.width(`${row.kills}/${row.deaths}/${row.assists}`, kdaFace);
  const room = 300 - kdaWidth - 10 - 72;
  const award = row.award?.toUpperCase();
  const chipWidth = award ? p.chip(award, "brand", 0, 0, { height: 16, measure: true }) + 6 : 0;
  const under =
    award !== undefined && p.width(row.name, { ...nameFace, size: 12 }) > room - chipWidth;
  const nameWidth = p.text(
    row.name,
    72,
    y + 13,
    nameFace,
    row.own || row.named ? "fg" : "fg-muted",
    {
      max: under ? room : room - chipWidth,
      shrink: 12,
    },
  );
  if (award) {
    const look = row.award === "mvp" ? "brand" : "soft";
    // On the second line it is centred on that line's middle, as the title is.
    if (under) p.chip(award, look, 72, y + 20, { height: 16 });
    else p.chip(award, look, 72 + nameWidth + 6, y + 5, { height: 16 });
  }
  if (row.second) {
    const x = under ? 72 + chipWidth : 72;
    const max = room - (x - 72);
    if (row.second.roast) {
      p.glyph("flame", x, y + 22, 12, "warning");
      p.text(row.second.text, x + 16, y + 28, sans(400, 12), "fg-muted", { max: max - 16 });
    } else p.text(row.second.text, x, y + 28, sans(400, 12), "fg-muted", { max });
  }

  p.kda(row.kills, row.deaths, row.assists, 300, y + 13, kdaFace, {
    pad: 0,
    slash: "fg-muted",
    align: "right",
  });
  p.segments(
    [
      { text: `${card.words.kda} `, face: sans(400, 12), ink: "fg-muted" },
      { text: row.kda.value, face: mono(400, 12), ink: row.kda.ink },
    ],
    300,
    y + 28,
    "right",
  );

  const mid = y + TEAM_ROW / 2;
  if (row.grade) {
    hexPath(ctx, 323, mid, 11);
    ctx.fillStyle = p.color("raised");
    ctx.fill();
    ctx.lineWidth = 1;
    ctx.strokeStyle = p.color(row.grade.tone === "best" ? "accent" : "border-strong");
    ctx.stroke();
    p.text(row.grade.letter, 323, mid, sans(700, 12), TONE_TOKEN[row.grade.tone], {
      align: "center",
    });
  }
  const face = mono(600, 15);
  if (row.score) {
    if (row.score.best)
      p.fillRound(336, mid - 11, p.width(row.score.text, face) + 8, 22, 4, p.color("best", 0.16));
    p.text(row.score.text, 340, mid, face, row.score.ink);
  } else p.text("—", 340, mid, face, "fg-muted");

  p.text(
    row.damage.text,
    386,
    y + 14,
    row.damage.best ? mono(600, 13) : mono(400, 13),
    row.damage.best ? "best" : "fg",
  );
  p.fillRound(386, y + 25, 64, 4, 2, p.color("inset2"));
  if (row.damage.ratio > 0)
    p.fillRound(
      386,
      y + 25,
      Math.max(4, 64 * row.damage.ratio),
      4,
      2,
      row.damage.best ? p.color("best") : p.color("accent", 0.45),
    );
  p.text(
    row.gold.text,
    506,
    mid,
    row.gold.best ? mono(600, 13) : mono(400, 13),
    row.gold.best ? "best" : "fg-muted",
    { align: "right" },
  );
}

// ---- 近期战绩卡 ---------------------------------------------------------------------------------

function drawRecord(p: Painter, card: RecordCard, art: HTMLImageElement | null): void {
  const { ctx } = p;
  p.art(art, 228, [270, 96, 150, 400], 96, card.artIcon);
  p.glow(444, 184, 56, 0.22);
  p.plate(24, "left", [{ text: card.words.plate, face: sans(700, 12) }]);

  identity(p, card);

  // The ranks, or what a cross-region record says instead.
  if (card.ranks) card.ranks.forEach((cell, index) => rankCell(p, cell, 24 + index * 176));
  else if (card.crossRegion) {
    p.fillRound(24, 236, 344, 56, 6, p.color("inset"));
    p.text(card.crossRegion, 36, 264, sans(400, 13), "fg-muted", { max: 320 });
  }

  if (card.evaluation) {
    const segments: Segment[] = [];
    if (card.evaluation.label) {
      segments.push({
        text: card.evaluation.label.text,
        face: sans(700, 14),
        ink: card.evaluation.label.ink,
      });
      if (card.evaluation.quoted)
        segments.push({ text: " · ", face: sans(400, 14), ink: "fg-muted" });
    }
    if (card.evaluation.quoted)
      segments.push({ text: card.evaluation.quoted, face: sans(400, 15), ink: "fg" });
    fitLast(p, segments, 492);
    p.segments(segments, 24, 356);
  }

  // The filtered scope and its own numbers.
  diamond(ctx, 27, 392, 6, p.color("accent"));
  ctx.letterSpacing = "0.04em";
  p.text(card.scope, 36, 392, sans(700, 12), "fg-muted", { max: 480 });
  ctx.letterSpacing = "0px";
  headline(p, card.figures, card.words, 440);

  // The newest games as ticks, the best one marked under its own. They start at least 8px after
  // the label as measured, on a whole pixel, and at 56 where it is no wider than 最新.
  const latest = p.text(card.words.latest, 24, 486, sans(400, 12), "fg-muted");
  const strip = Math.max(56, Math.ceil(24 + latest + 8));
  card.strip.results.forEach((result, index) => {
    const token: Token = result === "win" ? "win" : result === "loss" ? "loss" : "border-strong";
    p.fillRound(strip + index * 9, 476, 6, 20, 1.5, p.color(token));
  });
  if (card.strip.best !== null)
    diamond(ctx, strip + 3 + card.strip.best * 9, 504, 8, p.color("accent"));

  let x = 24;
  if (card.streak) x += p.chip(card.streak.text, card.streak.ink, x, 512) + 12;
  for (const count of card.counts) {
    x += p.chip(count.label, count.tone, x, 512) + 6;
    x += p.text(String(count.n), x, 522, mono(600, 14), "fg") + 12;
  }

  card.champions.forEach((tile, index) => {
    const left = 24 + index * 168;
    p.fillRound(left, 548, 156, 60, 6, p.color("inset"));
    p.picture(tile.champion, left + 8, 556, 44, 6);
    p.text(tile.name, left + 60, 564, sans(700, 14), "fg", { max: 88 });
    const games = p.figures(
      `${tile.games} · `,
      left + 60,
      580,
      sans(400, 12),
      mono(400, 12),
      "fg-muted",
    );
    p.text(tile.rate, left + 60 + games, 580, mono(400, 12), tile.rateInk);
    const label = p.text(`${card.words.kda} `, left + 60, 596, sans(400, 12), "fg-muted");
    p.text(tile.kda, left + 60 + label, 596, mono(400, 12), tile.kdaInk);
  });

  if (card.best) {
    const best = card.best;
    p.fillRound(24, 620, 492, 32, 6, p.color("accent", 0.08));
    p.hairline(24, 620, 492, 32, 6, "accent", 0.35);
    p.text(card.words.best, 36, 636, sans(700, 12), "accent-text");
    p.picture(best.champion, 100, 624, 24, 4);
    const dateWidth = p.text(best.date, 504, 636, mono(400, 12), "fg-muted", { align: "right" });
    let right = 504 - dateWidth;
    if (best.award) {
      const look = best.award === "mvp" ? "brand" : "neutral";
      const w = p.chip(best.award.toUpperCase(), look, 0, 0, { height: 18, measure: true });
      right -= 8 + w;
      p.chip(best.award.toUpperCase(), look, right, 627, { height: 18 });
    }
    const gradeWidth = best.grade ? p.width(best.grade.letter, sans(700, 13)) + 4 : 0;
    const lineWidth = p.figures(
      `${best.name} ${best.line} · ${card.words.score} ${best.score}`,
      132,
      636,
      sans(400, 13),
      mono(400, 13),
      "fg",
      { max: right - 12 - 132 - gradeWidth },
    );
    if (best.grade)
      p.text(
        best.grade.letter,
        132 + lineWidth + 4,
        636,
        sans(700, 13),
        TONE_TOKEN[best.grade.tone],
      );
  }

  // The crest last but the ribbon: the band letter and score of the recent strength, its scope.
  p.seal(444, 184, 56, 50, false);
  if (card.crest.grade) p.crestLetter(card.crest.grade, 444, 200, 52, { size: 28, baseline: 181 });
  p.text(card.crest.score, 444, 220, mono(600, 18), "fg", { align: "center" });
  // The chip holds its whole word with 12px a side, as 近期战力 has in the 72 it never goes under.
  const chipFace = sans(700, 12);
  const chip = Math.max(72, Math.ceil(p.width(card.crest.chip, chipFace)) + 24);
  p.fillRound(444 - chip / 2, 116, chip, 24, 4, p.color("raised"));
  p.hairline(444 - chip / 2, 116, chip, 24, 4, "accent", 0.6);
  p.text(card.crest.chip, 444, 128, chipFace, "fg", { align: "center" });
  p.figures(card.crest.scope, 444, 252, sans(400, 12), mono(400, 12), "fg-muted", {
    align: "center",
    max: 150,
  });

  if (card.ribbon) p.ribbon(24, 304, card.ribbon, 492);
  p.footer(672, card.words.brand, card.asOf);
}

/** Who, on the recent and the picked cards: the profile icon in a ring with its level; the name, or
 *  the region with the name off, on the 24px line; the region under a name. A region not known (no
 *  client connected) leaves its line out. */
function identity(
  p: Painter,
  card: { profile: Picture; level: string; name: string | null; region: string },
): void {
  const { ctx } = p;
  ctx.beginPath();
  ctx.arc(60, 184, 40, 0, Math.PI * 2);
  ctx.fillStyle = p.color("canvas");
  ctx.fill();
  p.picture(card.profile, 24, 148, 72, 36, { circle: true, hairline: false });
  ctx.beginPath();
  ctx.arc(60, 184, 38, 0, Math.PI * 2);
  ctx.lineWidth = 2;
  ctx.strokeStyle = p.color("accent");
  ctx.stroke();
  const levelFace = mono(600, 12);
  const levelWidth = p.width(card.level, levelFace) + 12;
  p.fillRound(60 - levelWidth / 2, 212, levelWidth, 20, 4, p.color("raised"));
  p.hairline(60 - levelWidth / 2, 212, levelWidth, 20, 4, "accent", 0.6);
  p.text(card.level, 60, 222, levelFace, "fg", { align: "center" });
  const [first, second] = [card.name, card.region].filter(Boolean);
  if (first) p.text(first, 112, 170, sans(700, 24), "fg", { max: 268, shrink: 16 });
  if (second) p.text(second, 112, 198, sans(400, 13), "fg-muted", { max: 268 });
}

/** The record's big figures on one alphabetic baseline, their labels 16 under it: the win rate,
 *  the wins and losses, KDA, and the average with its grade. */
function headline(
  p: Painter,
  figures: Figures,
  words: { rate: string; kda: string; average: string },
  baseline: number,
): void {
  p.text(figures.rate, 24, baseline, mono(700, 40), figures.rateInk, { baseline: "alphabetic" });
  p.figures(figures.record, 148, baseline, sans(400, 14), mono(600, 22), "fg-muted", {
    figureInk: "fg",
    baseline: "alphabetic",
  });
  p.text(figures.kda, 288, baseline, mono(600, 22), figures.kdaInk, { baseline: "alphabetic" });
  const averageWidth = p.text(figures.average, 392, baseline, mono(600, 22), "fg", {
    baseline: "alphabetic",
  });
  if (figures.grade)
    p.text(
      figures.grade.letter,
      392 + averageWidth + 4,
      baseline,
      sans(700, 14),
      TONE_TOKEN[figures.grade.tone],
      { baseline: "alphabetic" },
    );
  for (const [x, label] of [
    [24, words.rate],
    [148, figures.games],
    [288, words.kda],
    [392, words.average],
  ] as const)
    p.figures(label, x, baseline + 16, sans(400, 12), mono(400, 12), "fg-muted");
}

/** One rank's cell: the queue, the tier's emblem (a stroke, never text), the rank, LP, and the
 *  queue's own record. */
function rankCell(p: Painter, cell: RankCell, x: number): void {
  const { ctx } = p;
  const y = 236;
  p.fillRound(x, y, 168, 56, 6, p.color("inset"));
  p.text(cell.label, x + 12, y + 13, sans(400, 12), "fg-muted");
  if (!cell.rank) {
    p.text(cell.unranked, x + 12, y + 34, sans(400, 14), "fg-muted");
    return;
  }
  hexPath(ctx, x + 19, y + 29, 7);
  ctx.lineWidth = 1.5;
  ctx.strokeStyle = TIER_COLORS[cell.rank.tier];
  ctx.stroke();
  const rankWidth = p.text(cell.rank.text, x + 32, y + 29, sans(700, 14), "fg", { max: 90 });
  p.text(cell.rank.lp, x + 32 + rankWidth + 6, y + 29, mono(400, 12), "fg-muted");
  const record = p.figures(
    `${cell.rank.record} · `,
    x + 12,
    y + 45,
    sans(400, 12),
    mono(400, 12),
    "fg-muted",
  );
  p.text(cell.rank.rate, x + 12 + record, y + 45, mono(400, 12), cell.rank.ink);
}

// ---- 精选战绩卡 ---------------------------------------------------------------------------------

function drawPicked(p: Painter, card: PickedCard, art: HTMLImageElement | null): void {
  // The recent card's top: the splash and its fade, the plate, the identity.
  p.art(art, 228, [270, 96, 150, 400], 96, card.artIcon);
  p.plate(24, "left", [{ text: card.words.plate, face: sans(700, 12) }]);
  identity(p, card);
  if (card.awards) awardCounts(p, card.awards);
  headline(p, card.figures, card.words, 280);
  pickedRows(p, card.rows.slice(0, PICKED_LIMIT), card.words.kda);
  p.footer(heightOf(card) - 48, card.words.brand, card.asOf);
}

/** The MVPs and the SVPs, a chip and its count each, at the right of the name's and the region's
 *  lines; a count of none in fg-muted. */
function awardCounts(p: Painter, awards: { mvp: number; svp: number }): void {
  const face = mono(600, 14);
  const room = Math.max(p.width(String(awards.mvp), face), p.width(String(awards.svp), face));
  const right = 516 - room - 6;
  for (const [label, look, n, mid] of [
    ["MVP", "brand", awards.mvp, 170],
    ["SVP", "neutral", awards.svp, 198],
  ] as const) {
    const w = p.chip(label, look, 0, 0, { measure: true });
    p.chip(label, look, right - w, mid - 10);
    p.text(String(n), 516, mid, face, n > 0 ? "fg" : "fg-muted", { align: "right" });
  }
}

/** The picked games as one card of rows split by hairlines, as the full-game card's teams are. */
function pickedRows(p: Painter, rows: readonly PickedRow[], kdaWord: string): void {
  if (rows.length === 0) return;
  const { ctx } = p;
  const height = PICKED_ROW * rows.length;
  p.fillRound(24, PICKED_TOP, 492, height, 10, p.color("surface"));
  ctx.save();
  roundPath(ctx, 24, PICKED_TOP, 492, height, 10);
  ctx.clip();
  ctx.fillStyle = p.color("border");
  for (let index = 1; index < rows.length; index += 1)
    ctx.fillRect(24, PICKED_TOP + index * PICKED_ROW, 492, 1);
  ctx.restore();
  rows.forEach((row, index) => pickedRow(p, row, PICKED_TOP + index * PICKED_ROW, kdaWord));
  p.hairline(24, PICKED_TOP, 492, height, 10, "border");
}

/** One picked game, 44 tall from `y`, in the full-game card's row style: a mark in its result's
 *  colour inside the card's edge and the 28px champion; the result and the queue over the date
 *  and the chips; K/D/A over KDA, ending at 412; the grade and the score, or — without one. */
function pickedRow(p: Painter, row: PickedRow, y: number, kdaWord: string): void {
  const { ctx } = p;
  const mid = y + PICKED_ROW / 2;
  const [top, bottom] = [y + 15, y + 31];
  p.fillRound(28, mid - 12, 3, 24, 1.5, p.color(row.result.ink));
  p.picture(row.champion, 36, mid - 14, 28, 6);

  const kdaFace = mono(400, 14);
  p.kda(row.kills, row.deaths, row.assists, 412, top, kdaFace, {
    pad: 0,
    slash: "fg-muted",
    align: "right",
  });
  const ratioWidth = p.segments(
    [
      { text: `${kdaWord} `, face: sans(400, 12), ink: "fg-muted" },
      { text: row.kda.value, face: mono(400, 12), ink: row.kda.ink },
    ],
    412,
    bottom,
    "right",
  );

  const resultWidth = p.text(row.result.text, 72, top, sans(700, 14), row.result.ink);
  const queueX = 72 + resultWidth + 8;
  const lineWidth = p.width(`${row.kills}/${row.deaths}/${row.assists}`, kdaFace);
  p.text(row.queue, queueX, top, sans(400, 12), "fg-muted", {
    max: Math.max(24, 412 - lineWidth - 12 - queueX),
  });
  const dateWidth = p.text(row.date, 72, bottom, mono(400, 12), "fg-muted");
  rowChips(p, row, 72 + dateWidth + 8, bottom - 8, 412 - ratioWidth - 12);

  // The grade's hexagon and the score, as on the full-game card's rows.
  if (row.grade) {
    hexPath(ctx, 436, mid, 11);
    ctx.fillStyle = p.color("raised");
    ctx.fill();
    ctx.lineWidth = 1;
    ctx.strokeStyle = p.color(row.grade.tone === "best" ? "accent" : "border-strong");
    ctx.stroke();
    p.text(row.grade.letter, 436, mid, sans(700, 12), TONE_TOKEN[row.grade.tone], {
      align: "center",
    });
  }
  const face = mono(600, 15);
  if (row.score) {
    if (row.score.best)
      p.fillRound(449, mid - 11, p.width(row.score.text, face) + 8, 22, 4, p.color("best", 0.16));
    p.text(row.score.text, 453, mid, face, row.score.ink);
  } else p.text("—", 453, mid, face, "fg-muted");
}

/** The award, then the feats, 16 tall from `top` as the full-game card's award chip, while they
 *  fit before `right`: the first that does not, and any after it, are left out. */
function rowChips(p: Painter, row: PickedRow, x: number, top: number, right: number): void {
  const chips: { text: string; look: ChipLook; glyph?: string }[] = [
    ...(row.award
      ? [{ text: row.award.toUpperCase(), look: row.award === "mvp" ? "brand" : "soft" } as const]
      : []),
    ...row.medals.map((medal) => ({
      text: medal.text,
      look: medal.tone,
      glyph: typeof FEATS[medal.feat].icon === "number" ? undefined : medal.feat,
    })),
  ];
  let at = x;
  for (const chip of chips) {
    const w = p.chip(chip.text, chip.look, 0, 0, { height: 16, glyph: chip.glyph, measure: true });
    if (at + w > right) break;
    p.chip(chip.text, chip.look, at, top, { height: 16, glyph: chip.glyph });
    at += w + 6;
  }
}
