// What each version brought, bundled with the window (新功能介绍): 3–6 highlights, each a picture,
// a title, one sentence and where it lives, and up to 3 smaller improvements. Nothing here comes
// from the network. A version of fixes alone has no manifest and is never introduced; the core
// decides which versions are due (`crates/core/src/onboarding.rs`), from `MANIFEST_ENTRIES`.
import type { Language, ManifestEntry } from "@winer/shared";
import {
  Bookmark,
  Columns2,
  DatabaseZap,
  Image,
  LayoutDashboard,
  type LucideIcon,
  MessagesSquare,
  Palette,
  Radar,
  Search,
  Settings2,
  Swords,
  Tags,
  UsersRound,
} from "lucide-react";

import type { MessageKey } from "../lib/i18n";
import type { Route, SettingsSection } from "../shell/navigation";
import details029 from "./images/0.0.29/details.webp";
import details029En from "./images/0.0.29/details.en.webp";
import findability029 from "./images/0.0.29/findability.webp";
import findability029En from "./images/0.0.29/findability.en.webp";
import marks029 from "./images/0.0.29/marks.webp";
import marks029En from "./images/0.0.29/marks.en.webp";
import pills029 from "./images/0.0.29/pills.webp";
import postGame029 from "./images/0.0.29/post-game.webp";
import postGame029En from "./images/0.0.29/post-game.en.webp";
import sideBySide029 from "./images/0.0.29/side-by-side.webp";
import sideBySide029En from "./images/0.0.29/side-by-side.en.webp";
import client030 from "./images/0.0.30/client.webp";
import client030En from "./images/0.0.30/client.en.webp";
import live030 from "./images/0.0.30/live.webp";
import live030En from "./images/0.0.30/live.en.webp";
import overview030 from "./images/0.0.30/overview.webp";
import overview030En from "./images/0.0.30/overview.en.webp";
import themes030 from "./images/0.0.30/themes.webp";
import themes030En from "./images/0.0.30/themes.en.webp";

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
    version: "0.0.30",
    highlights: [
      {
        id: "themes",
        icon: Palette,
        rail: "wn.0030.themes.rail",
        title: "wn.0030.themes.title",
        line: "wn.0030.themes.line",
        image: { "zh-CN": themes030, en: themes030En },
        target: {
          kind: "settings",
          section: "appearance",
          spot: "appearance.theme",
          path: ["settings.title", "settings.appearance", "settings.theme"],
        },
      },
      {
        id: "overview",
        icon: LayoutDashboard,
        rail: "wn.0030.overview.rail",
        title: "wn.0030.overview.title",
        line: "wn.0030.overview.line",
        image: { "zh-CN": overview030, en: overview030En },
        target: { kind: "page", route: { page: "overview" }, path: ["nav.overview"] },
      },
      {
        id: "client",
        icon: UsersRound,
        rail: "wn.0030.client.rail",
        title: "wn.0030.client.title",
        line: "wn.0030.client.line",
        image: { "zh-CN": client030, en: client030En },
        target: {
          kind: "page",
          route: { page: "plugin" },
          spot: "plugin.teamPanel",
          path: ["nav.plugin", "plugin.teamPanel"],
        },
      },
      {
        id: "live",
        icon: Columns2,
        rail: "wn.0030.live.rail",
        title: "wn.0030.live.title",
        line: "wn.0030.live.line",
        image: { "zh-CN": live030, en: live030En },
        target: { kind: "page", route: { page: "live" }, path: ["nav.live"] },
      },
    ],
    improvements: [
      {
        id: "cover",
        icon: Image,
        title: "wn.0030.cover.title",
        line: "wn.0030.cover.line",
        target: {
          kind: "settings",
          section: "appearance",
          spot: "appearance.cover",
          path: ["settings.title", "settings.appearance", "settings.cover"],
        },
      },
      {
        id: "liveSettings",
        icon: Settings2,
        title: "wn.0030.liveSettings.title",
        line: "wn.0030.liveSettings.line",
        target: {
          kind: "page",
          route: { page: "live" },
          spot: "general.postGame",
          path: ["nav.live", "live.settings", "postGameReport.title"],
        },
      },
      {
        id: "search",
        icon: Search,
        title: "wn.0030.search.title",
        line: "wn.0030.search.line",
      },
    ],
  },
  {
    version: "0.0.29",
    date: "12-19",
    highlights: [
      {
        id: "pills",
        icon: Tags,
        rail: "wn.0029.pills.rail",
        title: "wn.0029.pills.title",
        line: "wn.0029.pills.line",
        image: { "zh-CN": pills029 },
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
        rail: "wn.0029.details.rail",
        title: "wn.0029.details.title",
        line: "wn.0029.details.line",
        image: { "zh-CN": details029, en: details029En },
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
        rail: "wn.0029.marks.rail",
        title: "wn.0029.marks.title",
        line: "wn.0029.marks.line",
        image: { "zh-CN": marks029, en: marks029En },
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
        rail: "wn.0029.sideBySide.rail",
        title: "wn.0029.sideBySide.title",
        line: "wn.0029.sideBySide.line",
        image: { "zh-CN": sideBySide029, en: sideBySide029En },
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
        rail: "wn.0029.findability.rail",
        title: "wn.0029.findability.title",
        line: "wn.0029.findability.line",
        image: { "zh-CN": findability029, en: findability029En },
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
        rail: "wn.0029.postGame.rail",
        title: "wn.0029.postGame.title",
        line: "wn.0029.postGame.line",
        image: { "zh-CN": postGame029, en: postGame029En },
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
        title: "wn.0029.ability.title",
        line: "wn.0029.ability.line",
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
        title: "wn.0029.historyCache.title",
        line: "wn.0029.historyCache.line",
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
        title: "wn.0029.champSelect.title",
        line: "wn.0029.champSelect.line",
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
