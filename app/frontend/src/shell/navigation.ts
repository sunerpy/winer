import {
  Bot,
  History,
  LayoutDashboard,
  type LucideIcon,
  MessageSquareQuote,
  Puzzle,
  Swords,
  Wrench,
} from "lucide-react";
import { createContext, useContext } from "react";

import type { MessageKey } from "../lib/i18n";

export type Page = "overview" | "live" | "history" | "automation" | "tools" | "plugin" | "comeback";

/** The Quick chat page's two tabs: its own shortcuts and lines, and champ select's phrases. */
export type ComebackTab = "quick" | "phrases";

/** A history as the route showed it, before going into a teammate's from its scoreboard: what
 *  the way back restores. */
export interface HistoryOrigin {
  puuid?: string;
  platformId?: string;
  regions?: string[];
  riotId?: string;
  /** The game whose scoreboard the teammate was opened from, selected again on the way back. */
  gameId: number;
  /** Whose history it was, as the way back names it. */
  name: string;
}

/** Where the window is. History can be opened on someone else's games; the Quick chat page on
 *  one of its tabs. */
export type Route =
  | { page: Exclude<Page, "history" | "comeback"> }
  | { page: "comeback"; tab?: ComebackTab }
  | {
      page: "history";
      puuid?: string;
      /** Another region the player is shown from; none for the connected one. */
      platformId?: string;
      /** The regions holding the account, the one first found first: from a search alone. */
      regions?: string[];
      /** The full Riot ID searched for: from a search alone, cleared by every other way there. */
      riotId?: string;
      /** A game to select on arrival, its page turned to (the overview's recent games, the way
       *  back from a teammate). Not read for when it is not among the games read. */
      gameId?: number;
      /** Opened from a scoreboard: the history to go back to. Only that way in sets it. */
      from?: HistoryOrigin;
    };

export type SettingsSection =
  | "appearance"
  | "general"
  | "setups"
  | "rating"
  | "experimental"
  | "about";

export interface NavItem {
  page: Page;
  label: MessageKey;
  icon: LucideIcon;
}

export const NAV_GROUPS: { title: MessageKey; items: NavItem[] }[] = [
  {
    title: "nav.workbench",
    items: [
      { page: "overview", label: "nav.overview", icon: LayoutDashboard },
      { page: "live", label: "nav.live", icon: Swords },
      { page: "history", label: "nav.history", icon: History },
    ],
  },
  {
    title: "nav.assistant",
    items: [
      { page: "automation", label: "nav.automation", icon: Bot },
      { page: "tools", label: "nav.tools", icon: Wrench },
      { page: "plugin", label: "nav.plugin", icon: Puzzle },
      // Added last, so the pages before it keep their Ctrl numbers. Champ select's phrases are
      // its second tab.
      { page: "comeback", label: "nav.comeback", icon: MessageSquareQuote },
    ],
  },
];

/** Ctrl+1 … Ctrl+7 follow this order. */
export const PAGE_ORDER: Page[] = NAV_GROUPS.flatMap((group) =>
  group.items.map((item) => item.page),
);

export interface ShellApi {
  route: Route;
  /** Goes to `route`; with `spot`, lights up the element marked `data-spot="<spot>"` there
   *  (`spotlight.ts`). */
  navigate: (route: Route, spot?: string) => void;
  openSettings: (section?: SettingsSection, spot?: string) => void;
}

export const ShellContext = createContext<ShellApi | null>(null);

export function useShell(): ShellApi {
  const shell = useContext(ShellContext);
  if (!shell) throw new Error("useShell outside the shell");
  return shell;
}
