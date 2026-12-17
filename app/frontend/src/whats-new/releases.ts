// What each version brought, bundled with the window (新功能介绍): 3–6 highlights, each a picture,
// a title, one sentence and where it lives, and up to 3 smaller improvements. Nothing here comes
// from the network. A version of fixes alone has no manifest and is never introduced; the core
// decides which versions are due (`crates/core/src/onboarding.rs`), from `MANIFEST_ENTRIES`.
import type { Language, ManifestEntry } from "@winer/shared";
import {
  Bookmark,
  Columns2,
  DatabaseZap,
  type LucideIcon,
  MessagesSquare,
  Radar,
  Search,
  Swords,
  Tags,
  UsersRound,
} from "lucide-react";

import type { MessageKey } from "../lib/i18n";
import type { Route, SettingsSection } from "../shell/navigation";
import details028 from "./images/0.0.28/details.webp";
import details028En from "./images/0.0.28/details.en.webp";
import findability028 from "./images/0.0.28/findability.webp";
import findability028En from "./images/0.0.28/findability.en.webp";
import pills028 from "./images/0.0.28/pills.webp";
import pills028En from "./images/0.0.28/pills.en.webp";
import postGame028 from "./images/0.0.28/post-game.webp";
import postGame028En from "./images/0.0.28/post-game.en.webp";

// Not captured yet (`images/SHOTS.md`): a static import of a missing file stops the dev server and
// every test that loads this module, where `new URL` only leaves the picture blank. Import them
// like the others once the files are in the folder.
const marks028 = new URL("./images/0.0.28/marks.webp", import.meta.url).href;
const marks028En = new URL("./images/0.0.28/marks.en.webp", import.meta.url).href;
const sideBySide028 = new URL("./images/0.0.28/side-by-side.webp", import.meta.url).href;
const sideBySide028En = new URL("./images/0.0.28/side-by-side.en.webp", import.meta.url).href;

/** Where 去看看 goes: a page or a settings section, and the element to light up there
 *  (`data-spot`). `path` names it in the window's own words, joined with ›. */
export type Target =
  | { kind: "page"; route: Route; spot?: string; path: MessageKey[] }
  | { kind: "settings"; section: SettingsSection; spot?: string; path: MessageKey[] };

export interface Highlight {
  id: string;
  icon: LucideIcon;
  /** The rail's short name. */
  rail: MessageKey;
  title: MessageKey;
  line: MessageKey;
  /** Badged 实验 instead of 新功能. */
  experimental?: boolean;
  /** 1104 × 622 WebP; a language without its own shows the Chinese window's. */
  image: { "zh-CN": string } & Partial<Record<Language, string>>;
  target: Target;
}

export interface Improvement {
  id: string;
  icon: LucideIcon;
  title: MessageKey;
  line: MessageKey;
  target?: Target;
}

export interface ReleaseNotes {
  version: string;
  /** `MM-DD`, shown beside an older version in the rail; unknown before the release. */
  date?: string;
  highlights: Highlight[];
  improvements: Improvement[];
}

/** The newest first; the bundle keeps the newest 5. */
export const RELEASES: ReleaseNotes[] = [
  {
    version: "0.0.28",
    highlights: [
      {
        id: "pills",
        icon: Tags,
        rail: "wn.0028.pills.rail",
        title: "wn.0028.pills.title",
        line: "wn.0028.pills.line",
        image: { "zh-CN": pills028, en: pills028En },
        target: {
          kind: "page",
          route: { page: "plugin" },
          spot: "plugin.teamPanel",
          path: ["nav.plugin", "plugin.teamPanel"],
        },
      },
      {
        id: "details",
        icon: UsersRound,
        rail: "wn.0028.details.rail",
        title: "wn.0028.details.title",
        line: "wn.0028.details.line",
        image: { "zh-CN": details028, en: details028En },
        target: {
          kind: "page",
          route: { page: "live" },
          spot: "general.detailsHotkey",
          path: ["nav.live", "details.title", "details.hotkey"],
        },
      },
      {
        id: "marks",
        icon: Bookmark,
        rail: "wn.0028.marks.rail",
        title: "wn.0028.marks.title",
        line: "wn.0028.marks.line",
        image: { "zh-CN": marks028, en: marks028En },
        target: {
          kind: "page",
          route: { page: "marks" },
          spot: "marks.list",
          path: ["nav.marks", "marks.list"],
        },
      },
      {
        id: "sideBySide",
        icon: Columns2,
        rail: "wn.0028.sideBySide.rail",
        title: "wn.0028.sideBySide.title",
        line: "wn.0028.sideBySide.line",
        image: { "zh-CN": sideBySide028, en: sideBySide028En },
        target: {
          kind: "page",
          route: { page: "live" },
          spot: "live.board",
          path: ["nav.live", "live.board"],
        },
      },
      {
        id: "findability",
        icon: Search,
        rail: "wn.0028.findability.rail",
        title: "wn.0028.findability.title",
        line: "wn.0028.findability.line",
        image: { "zh-CN": findability028, en: findability028En },
        target: {
          kind: "page",
          route: { page: "automation" },
          spot: "general.builds",
          path: ["nav.automation", "loadout.builds"],
        },
      },
      {
        id: "postGame",
        icon: MessagesSquare,
        rail: "wn.0028.postGame.rail",
        title: "wn.0028.postGame.title",
        line: "wn.0028.postGame.line",
        image: { "zh-CN": postGame028, en: postGame028En },
        target: {
          kind: "page",
          route: { page: "comeback", tab: "quick" },
          spot: "comeback.postGame",
          path: ["nav.comeback", "postGame.title"],
        },
      },
    ],
    improvements: [
      {
        id: "ability",
        icon: Radar,
        title: "wn.0028.ability.title",
        line: "wn.0028.ability.line",
        target: {
          kind: "page",
          route: { page: "overview" },
          spot: "overview.ability",
          path: ["nav.overview", "ability.title"],
        },
      },
      {
        id: "historyCache",
        icon: DatabaseZap,
        title: "wn.0028.historyCache.title",
        line: "wn.0028.historyCache.line",
        target: {
          kind: "settings",
          section: "about",
          spot: "history.store",
          path: ["settings.title", "settings.about", "storage.title"],
        },
      },
      {
        id: "champSelect",
        icon: Swords,
        title: "wn.0028.champSelect.title",
        line: "wn.0028.champSelect.line",
        target: {
          kind: "page",
          route: { page: "automation" },
          spot: "action.forgetSetups",
          path: ["nav.automation", "loadout.section"],
        },
      },
    ],
  },
];

/** What the core is told the window bundles. */
export const MANIFEST_ENTRIES: ManifestEntry[] = RELEASES.map((release) => ({
  version: release.version,
  highlights: release.highlights.length > 0,
}));

export function releaseOf(version: string): ReleaseNotes | undefined {
  return RELEASES.find((release) => release.version === version);
}

/** One page of the introduction: a highlight, or a version's other improvements. */
export type Entry =
  | { kind: "highlight"; release: ReleaseNotes; highlight: Highlight }
  | { kind: "more"; release: ReleaseNotes };

/** The pages of `releases` in order: each version's highlights, then its other improvements. */
export function entriesOf(releases: ReleaseNotes[]): Entry[] {
  return releases.flatMap((release): Entry[] => [
    ...release.highlights.map((highlight) => ({ kind: "highlight" as const, release, highlight })),
    ...(release.improvements.length > 0 ? [{ kind: "more" as const, release }] : []),
  ]);
}

/** `0.0.28` as numbers, as the core reads it (a leading `v` and anything after `-` or `+` left
 *  out); `null` for anything else. */
export function parseVersion(version: string): [number, number, number] | null {
  const match = /^v?(\d+)\.(\d+)\.(\d+)(?:[-+].*)?$/.exec(version.trim());
  return match ? [Number(match[1]), Number(match[2]), Number(match[3])] : null;
}

/** Negative, zero or positive as `a` is older than, the same as or newer than `b`; an unreadable
 *  version sorts as the oldest. */
export function compareVersions(a: string, b: string): number {
  const [x, y] = [parseVersion(a), parseVersion(b)];
  if (!x || !y) return (x ? 1 : 0) - (y ? 1 : 0);
  return x[0] - y[0] || x[1] - y[1] || x[2] - y[2];
}

/** The picture of `highlight` for `language`. */
export function imageOf(highlight: Highlight, language: Language): string {
  return highlight.image[language] ?? highlight.image["zh-CN"];
}
