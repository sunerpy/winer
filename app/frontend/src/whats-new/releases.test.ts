// What every release's manifest must hold before it ships: the version it belongs to, both
// languages, a real target for every 去看看, and pictures within their budget.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import { en } from "../lib/i18n/en";
import { type MessageKey, translate } from "../lib/i18n";
import { zhCN } from "../lib/i18n/zh-CN";
import {
  MANIFEST_ENTRIES,
  RELEASES,
  type Target,
  compareVersions,
  entriesOf,
  imageOf,
  parseVersion,
  releaseOf,
} from "./releases";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "..");
const ROOT = join(SRC, "../../..");
const MAX_IMAGE = 60 * 1024;
const MAX_VERSION = 300 * 1024;

/** The size a WebP file says it is (lossy, lossless or extended). */
function webpSize(file: string): [number, number] {
  const bytes = readFileSync(file);
  expect(bytes.toString("ascii", 0, 4), file).toBe("RIFF");
  expect(bytes.toString("ascii", 8, 12), file).toBe("WEBP");
  const chunk = bytes.toString("ascii", 12, 16);
  if (chunk === "VP8 ") return [bytes.readUInt16LE(26) & 0x3fff, bytes.readUInt16LE(28) & 0x3fff];
  if (chunk === "VP8L") {
    const bits = bytes.readUInt32LE(21);
    return [(bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1];
  }
  if (chunk === "VP8X") return [bytes.readUIntLE(24, 3) + 1, bytes.readUIntLE(27, 3) + 1];
  throw new Error(`${file}: an unknown WebP chunk ${chunk}`);
}

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return sources(path);
    return /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name) ? [path] : [];
  });
}

const targets = (): Target[] =>
  RELEASES.flatMap((release) => [
    ...release.highlights.map((highlight) => highlight.target),
    ...release.improvements.flatMap((improvement) => improvement.target ?? []),
  ]);

describe("the bundled release notes", () => {
  it("are for this version or the next one, newest first, five at most", () => {
    const version = (
      JSON.parse(readFileSync(join(ROOT, "package.json"), "utf8")) as {
        version: string;
      }
    ).version;
    const [major, minor, patch] = parseVersion(version) ?? [0, 0, 0];
    // release-please bumps the patch: a manifest written in a feature PR names the next version.
    const next = `${major}.${minor}.${patch + 1}`;
    expect(RELEASES.length).toBeGreaterThan(0);
    expect(RELEASES.length).toBeLessThanOrEqual(5);
    const newest = RELEASES[0]?.version ?? "";
    expect(compareVersions(newest, next), `${newest} is past ${next}`).toBeLessThanOrEqual(0);
    for (let index = 1; index < RELEASES.length; index++) {
      const [newer, older] = [RELEASES[index - 1], RELEASES[index]];
      expect(compareVersions(newer?.version ?? "", older?.version ?? "")).toBeGreaterThan(0);
    }
    expect(MANIFEST_ENTRIES.map((entry) => entry.version)).toEqual(
      RELEASES.map((release) => release.version),
    );
  });

  it("introduce 0.0.28's features as 0.0.29's, 0.0.28 being withdrawn", () => {
    // 0.0.28 was released and withdrawn on 2026-12-19, its tag never to be used again: 0.0.29
    // carries everything it had, so a 0.0.27 user who updates is shown winer 0.0.29 新功能 with
    // these pages (the core's side: `an_update_from_0027_to_0029_introduces_0029_alone`).
    expect(MANIFEST_ENTRIES.map((entry) => entry.version)).not.toContain("0.0.28");
    expect(MANIFEST_ENTRIES).toContainEqual({ version: "0.0.29", highlights: true });
    const release = releaseOf("0.0.29");
    expect(release?.highlights.map((highlight) => highlight.id)).toEqual([
      "pills",
      "details",
      "marks",
      "sideBySide",
      "findability",
      "postGame",
    ]);
    expect(release?.improvements.map((improvement) => improvement.id)).toEqual([
      "ability",
      "historyCache",
      "champSelect",
    ]);
    expect(translate("zh-CN", "whatsNew.title", { version: "0.0.29" })).toBe("winer 0.0.29 新功能");
  });

  it("introduces the four illustrated 0.0.30 features in both languages and retains 0.0.29", () => {
    const release = releaseOf("0.0.30");
    expect(release).toBeDefined();
    expect(MANIFEST_ENTRIES.slice(0, 2)).toEqual([
      { version: "0.0.30", highlights: true },
      { version: "0.0.29", highlights: true },
    ]);
    expect(release?.highlights.map((h) => h.id)).toEqual(["themes", "overview", "client", "live"]);
    for (const h of release!.highlights) {
      expect(imageOf(h, "en")).not.toBe(imageOf(h, "zh-CN"));
    }
    expect(release?.improvements.map((row) => row.id)).toEqual(["cover", "liveSettings", "search"]);
  });

  it("hold 3 to 6 highlights and at most 3 other improvements a version", () => {
    for (const release of RELEASES) {
      expect(release.highlights.length, release.version).toBeGreaterThanOrEqual(3);
      expect(release.highlights.length, release.version).toBeLessThanOrEqual(6);
      expect(release.improvements.length, release.version).toBeLessThanOrEqual(3);
      expect(entriesOf([release]).length).toBe(
        release.highlights.length + (release.improvements.length > 0 ? 1 : 0),
      );
    }
  });

  it("say everything in Chinese and in English", () => {
    const cjk = /[\u3400-\u9fff\uff00-\uffef]/;
    const keys: MessageKey[] = RELEASES.flatMap((release) => [
      ...release.highlights.flatMap((highlight) => [
        highlight.rail,
        highlight.title,
        highlight.line,
      ]),
      ...release.improvements.flatMap((improvement) => [improvement.title, improvement.line]),
      ...targets().flatMap((target) => target.path),
    ]);
    for (const key of keys) {
      expect(zhCN[key].trim(), key).not.toBe("");
      expect(en[key].trim(), key).not.toBe("");
      expect(cjk.test(en[key]), `${key} has Chinese in English`).toBe(false);
    }
  });

  it("send every 去看看 to an element that is there", () => {
    const code = sources(SRC)
      .map((file) => readFileSync(file, "utf8"))
      .join("\n");
    for (const target of targets()) {
      if (!target.spot) continue;
      // The light finds `data-spot` or a setting's row, `data-setting` (shell/spotlight.ts).
      expect(
        code.includes(`spot="${target.spot}"`) ||
          code.includes(`data-spot="${target.spot}"`) ||
          code.includes(`data-setting="${target.spot}"`),
        `nothing is marked ${target.spot}`,
      ).toBe(true);
    }
  });

  it("keep every picture at 1104 × 622, 60 KB at most, 300 KB a version", () => {
    for (const release of RELEASES) {
      const folder = join(HERE, "images", release.version);
      const files = readdirSync(folder).filter((name) => name.endsWith(".webp"));
      let total = 0;
      for (const name of files) {
        const file = join(folder, name);
        const size = statSync(file).size;
        total += size;
        expect(size, `${name} is ${size} bytes`).toBeLessThanOrEqual(MAX_IMAGE);
        expect(webpSize(file), name).toEqual([1104, 622]);
      }
      expect(total, `${release.version} is ${total} bytes`).toBeLessThanOrEqual(MAX_VERSION);
      for (const highlight of release.highlights) {
        for (const language of ["zh-CN", "en"] as const) {
          const image = imageOf(highlight, language);
          const name = image.split("/").pop() ?? "";
          expect(image, highlight.id).toContain(`images/${release.version}/`);
          expect(files, `${highlight.id} (${language})`).toContain(name);
        }
      }
    }
  });

  it("compare versions as the core does", () => {
    expect(parseVersion("v0.0.28-qa.1")).toEqual([0, 0, 28]);
    expect(parseVersion("0.0")).toBeNull();
    expect(compareVersions("0.0.10", "0.0.9")).toBeGreaterThan(0);
    expect(compareVersions("0.1.0", "0.0.99")).toBeGreaterThan(0);
    expect(compareVersions("0.0.28", "0.0.28")).toBe(0);
    expect(compareVersions("dev", "0.0.1")).toBeLessThan(0);
  });
});
