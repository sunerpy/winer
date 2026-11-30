// The share cards' drawing kit. Colours, glyphs and the logo are read from a hidden probe element
// the dialog renders (the Hextech palette with the user's accent, Lucide's icons, Logo.tsx), so the
// cards follow tokens.css and the app's own SVG instead of copies of their values. Pictures are
// loaded with CORS so the canvas stays exportable. Coordinates are the cards' logical pixels.
import { assetUrl, championIconUrl, profileIconUrl } from "../../../lib/assets";
import type { Picture } from "./model";

/** Logical pixels to the PNG's: a 540 px card is saved 1080 wide. */
export const SCALE = 2;
export const WIDTH = 540;

const SANS = '"Instrument Sans Variable", "Microsoft YaHei UI", "Microsoft YaHei", sans-serif';
const MONO = '"JetBrains Mono Variable", "Microsoft YaHei UI", monospace';

/** A face at a size. CJK falls back to YaHei UI, which has Regular and Bold only: 400 or 700. */
export interface Face {
  mono: boolean;
  weight: 400 | 600 | 700;
  size: number;
}

export const sans = (weight: 400 | 700, size: number): Face => ({ mono: false, weight, size });
export const mono = (weight: 400 | 600 | 700, size: number): Face => ({ mono: true, weight, size });

export function font(face: Face): string {
  return `${face.weight} ${face.size}px ${face.mono ? MONO : SANS}`;
}

/** Waits for every face in `faces`: a canvas draws with whatever is loaded when it is asked. */
export async function loadFaces(faces: readonly Face[]): Promise<void> {
  await Promise.all(faces.map((face) => document.fonts.load(font(face), "Aa0")));
}

export const TOKENS = [
  "canvas",
  "surface",
  "raised",
  "inset",
  "inset2",
  "border",
  "border-strong",
  "fg",
  "fg-muted",
  "fg-subtle",
  "accent",
  "accent-fg",
  "accent-text",
  "brand",
  "brand-fg",
  "brand-text",
  "win",
  "loss",
  "best",
  "warning",
  "danger",
  "side-blue",
  "side-red",
  "glyph-plate",
  "rarity-silver",
  "rarity-gold",
  "rarity-prismatic",
  "feat-double",
  "feat-triple",
  "feat-quadra",
  "feat-penta",
  "feat-legend",
  "feat-blood",
] as const;
export type Token = (typeof TOKENS)[number];

type Rgb = readonly [number, number, number];

export interface Shadow {
  color: string;
  y: number;
  blur: number;
}

/** A path in its own box, and how the SVG it came from paints it. */
export interface LogoPart {
  path: Path2D;
  fill: string | null;
  stroke: string | null;
  strokeWidth: number;
}

export interface Kit {
  /** A token at an alpha, as a canvas colour: every soft fill is a token over a known ground. */
  color: (token: Token, alpha?: number) => string;
  /** `shadow-pop`'s first layer, under the crest. */
  shadow: Shadow;
  /** Lucide glyphs in their 24-unit box, by the probe's `data-glyph`. */
  glyphs: Map<string, Path2D>;
  /** Logo.tsx's small mark in its 512-unit box. */
  logo: LogoPart[];
}

/** `rgb(10, 16, 23)`, `rgba(…)` or `color(srgb …)`, as getComputedStyle serializes a colour. */
function rgbOf(value: string): Rgb {
  const numbers = (value.match(/-?[\d.]+/g) ?? []).map(Number);
  const [r = 0, g = 0, b = 0] = value.startsWith("color(")
    ? numbers.map((channel) => channel * 255)
    : numbers;
  return [Math.round(r), Math.round(g), Math.round(b)];
}

function shadowOf(value: string, fallback: Shadow): Shadow {
  const layer = value.split(/,(?![^(]*\))/)[0]?.trim() ?? "";
  const color = layer.match(/(?:rgba?|color)\([^)]*\)/)?.[0];
  const lengths = (layer.replace(color ?? "", "").match(/-?[\d.]+px/g) ?? []).map(parseFloat);
  const [, y, blur] = lengths;
  return color && y !== undefined && blur !== undefined ? { color, y, blur } : fallback;
}

/** A Lucide element as path data: path, circle, ellipse, line, polyline, polygon or rect. */
function pathData(element: Element): string | null {
  const n = (name: string) => Number(element.getAttribute(name) ?? 0);
  switch (element.tagName.toLowerCase()) {
    case "path":
      return element.getAttribute("d");
    case "circle":
    case "ellipse": {
      const [cx, cy] = [n("cx"), n("cy")];
      const rx = element.hasAttribute("r") ? n("r") : n("rx");
      const ry = element.hasAttribute("r") ? n("r") : n("ry");
      return `M${cx - rx} ${cy}a${rx} ${ry} 0 1 0 ${2 * rx} 0a${rx} ${ry} 0 1 0 ${-2 * rx} 0`;
    }
    case "line":
      return `M${n("x1")} ${n("y1")}L${n("x2")} ${n("y2")}`;
    case "polyline":
    case "polygon": {
      const values = (element.getAttribute("points") ?? "")
        .trim()
        .split(/[\s,]+/)
        .map(Number);
      const pairs: string[] = [];
      for (let index = 0; index + 1 < values.length; index += 2)
        pairs.push(`${values[index]} ${values[index + 1]}`);
      if (pairs.length === 0) return null;
      return `M${pairs.join("L")}${element.tagName.toLowerCase() === "polygon" ? "Z" : ""}`;
    }
    case "rect": {
      const [x, y, w, h] = [n("x"), n("y"), n("width"), n("height")];
      const rx = Math.min(w / 2, element.hasAttribute("rx") ? n("rx") : n("ry"));
      const ry = Math.min(h / 2, element.hasAttribute("ry") ? n("ry") : rx);
      if (rx <= 0) return `M${x} ${y}h${w}v${h}h${-w}Z`;
      const arc = (dx: number, dy: number) => `a${rx} ${ry} 0 0 1 ${dx} ${dy}`;
      return (
        `M${x + rx} ${y}h${w - 2 * rx}${arc(rx, ry)}v${h - 2 * ry}${arc(-rx, ry)}` +
        `h${2 * rx - w}${arc(-rx, -ry)}v${2 * ry - h}${arc(rx, -ry)}Z`
      );
    }
    default:
      return null;
  }
}

function glyphOf(svg: SVGSVGElement): Path2D {
  const path = new Path2D();
  for (const element of svg.querySelectorAll("*")) {
    const data = pathData(element);
    if (data) path.addPath(new Path2D(data));
  }
  return path;
}

/** Reads the palette, the glyphs and the logo from the probe (see ShareDialog's `Probe`). */
export function readKit(probe: HTMLElement): Kit {
  const ink = probe.querySelector<HTMLElement>("[data-ink]");
  if (!ink) throw new Error("the share probe has no ink element");
  const rgb = new Map<Token, Rgb>();
  for (const token of TOKENS) {
    ink.style.color = `var(--${token})`;
    rgb.set(token, rgbOf(getComputedStyle(ink).color));
  }
  ink.style.color = "";
  ink.style.boxShadow = "var(--shadow-pop)";
  const popped = getComputedStyle(ink).boxShadow;
  ink.style.boxShadow = "";
  const color = (token: Token, alpha = 1) => {
    const [r, g, b] = rgb.get(token) ?? [0, 0, 0];
    return `rgb(${r} ${g} ${b} / ${alpha})`;
  };
  const glyphs = new Map<string, Path2D>();
  for (const holder of probe.querySelectorAll<HTMLElement>("[data-glyph]")) {
    const svg = holder.querySelector("svg");
    if (holder.dataset.glyph && svg) glyphs.set(holder.dataset.glyph, glyphOf(svg));
  }
  const logo: LogoPart[] = [...probe.querySelectorAll("[data-logo] path")].map((path) => ({
    path: new Path2D(path.getAttribute("d") ?? ""),
    fill: path.getAttribute("fill"),
    stroke: path.getAttribute("stroke"),
    strokeWidth: Number(path.getAttribute("stroke-width") ?? 0),
  }));
  return {
    color,
    shadow: shadowOf(popped, { color: color("canvas", 0.55), y: 10, blur: 30 }),
    glyphs,
    logo,
  };
}

// ---- Pictures -----------------------------------------------------------------------------------

/** Pictures already decoded this session, the oldest let go first. */
const decoded = new Map<string, HTMLImageElement>();
const DECODED_LIMIT = 300;
/** A picture that has not loaded by then stands in as its letter. */
const PICTURE_TIMEOUT = 8_000;

export function pictureUrl(picture: Picture): string | undefined {
  switch (picture.kind) {
    case "champion":
      return championIconUrl(picture.id);
    case "profile":
      return profileIconUrl(picture.id);
    case "asset":
      return assetUrl(picture.path);
    case "empty":
      return undefined;
  }
}

/** `url` loaded for a canvas that must stay exportable: anonymous CORS, and a query of its own so
 *  that a response the window cached without the CORS header is not reused (the `lcu` protocol
 *  reads the path only). `null` when it cannot load. */
export function loadImage(url: string): Promise<HTMLImageElement | null> {
  const key = `${url}${url.includes("?") ? "&" : "?"}share=1`;
  const kept = decoded.get(key);
  if (kept) return Promise.resolve(kept);
  return new Promise((resolve) => {
    const image = new Image();
    image.crossOrigin = "anonymous";
    image.decoding = "async";
    const timer = setTimeout(() => {
      image.onload = image.onerror = null;
      image.src = "";
      resolve(null);
    }, PICTURE_TIMEOUT);
    image.onload = () => {
      clearTimeout(timer);
      decoded.set(key, image);
      for (const oldest of decoded.keys()) {
        if (decoded.size <= DECODED_LIMIT) break;
        decoded.delete(oldest);
      }
      resolve(image);
    };
    image.onerror = () => {
      clearTimeout(timer);
      resolve(null);
    };
    image.src = key;
  });
}

// ---- Shapes and text ----------------------------------------------------------------------------

/** A pointy-top hexagon: vertices at −90° + 60°·i. */
export function hexPath(ctx: CanvasRenderingContext2D, cx: number, cy: number, r: number): void {
  ctx.beginPath();
  for (let index = 0; index < 6; index += 1) {
    const angle = ((-90 + 60 * index) * Math.PI) / 180;
    const [x, y] = [cx + r * Math.cos(angle), cy + r * Math.sin(angle)];
    if (index === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
  ctx.closePath();
}

export function roundPath(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
): void {
  ctx.beginPath();
  ctx.roundRect(x, y, w, h, Math.min(r, w / 2, h / 2));
}

/** A square of `size` turned 45°, as DESIGN.md's diamonds are. */
export function diamond(
  ctx: CanvasRenderingContext2D,
  cx: number,
  cy: number,
  size: number,
  fill: string,
): void {
  ctx.save();
  ctx.translate(cx, cy);
  ctx.rotate(Math.PI / 4);
  ctx.fillStyle = fill;
  ctx.fillRect(-size / 2, -size / 2, size, size);
  ctx.restore();
}

/** Mixed runs: every figure in mono, the words around it in the sans face. */
export function splitFigures(text: string): { text: string; figure: boolean }[] {
  return text
    .split(/(\d+(?:[.:/–-]\d+)*%?)/u)
    .filter((part) => part !== "")
    .map((part) => ({ text: part, figure: /^\d/u.test(part) }));
}
