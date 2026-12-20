import {
  Bookmark,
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
import type { SettingId } from "../lib/settingsIndex";

export type Page =
  | "overview"
  | "live"
  | "history"
  | "automation"
  | "tools"
  | "plugin"
  | "comeback"
  | "marks";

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
 *  one of its tabs. `jump` counts the jumps to a setting (`ShellApi.reveal`): a page already open
 *  puts back what hides its rows (自动化's 按模式查看, the Quick chat page's tab, the History
 *  page's view and its 更多 popover) when it changes. */
export type Route = (
  | { page: Exclude<Page, "history" | "comeback"> }
  | { page: "comeback"; tab?: ComebackTab }
  | {
      page: "history";
      puuid?: string;
      /** Another region the player is shown from; none for the connected one. */
      platformId?: string;
      /** The regions holding the account, the one first found first: from a search alone. */
      regions?: string[];
      /** The full Riot ID searched for: from a search alone (kept by a jump to 更多's rows, which
       *  stays on the player shown), cleared by every other way there. */
      riotId?: string;
      /** A game to select on arrival, its page turned to (the overview's recent games, the way
       *  back from a teammate). Not read for when it is not among the games read. */
      gameId?: number;
      /** Overview's most-played champion: keep the list narrowed even before its game arrives. */
      championId?: number;
      /** Opened from a scoreboard: the history to go back to. Only that way in sets it. */
      from?: HistoryOrigin;
      /** A jump to one of 更多's rows (`ShellApi.reveal`): the list shown again and the popover
       *  opened, so the row is drawn. A jump to the page alone never sets it. */
      open?: "more";
      /** 赛后战报's 更多, counted: each one selects `gameId` and opens 分享这一局 on it, the
       *  report's own line standing in while the list does not hold the game. */
      share?: number;
    }
) & { jump?: number };

/** Where a link to a setting goes: its row (`lib/settingsIndex.ts`), or a whole page when no one
 *  row is the answer. */
export type JumpTarget = SettingId | Page;

/** The settings dialog's sections: winer's own settings, and 评级, which the Live page, the
 *  client's team panel, the callout and the history all read. */
export type SettingsSection = "appearance" | "general" | "rating" | "about";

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
      // 玩家标记: last again, so Ctrl 1–7 keep their pages. Local notes on other players: drawn
      // with or without a client.
      { page: "marks", label: "nav.marks", icon: Bookmark },
    ],
  },
];

/** Ctrl+1 … Ctrl+8 follow this order. */
export const PAGE_ORDER: Page[] = NAV_GROUPS.flatMap((group) =>
  group.items.map((item) => item.page),
);

/** Which of the search's opening groups a summary opens it on. */
export type SearchFocus = "attention" | "active";

export interface ShellApi {
  route: Route;
  /** Goes to `route`; with `spot`, lights up the element marked `data-spot="<spot>"` there
   *  (`spotlight.ts`). */
  navigate: (route: Route, spot?: string) => void;
  openSettings: (section?: SettingsSection, spot?: string) => void;
  /** Goes to a setting's row and lights it up, the focus on its control (never changing it): the
   *  page or the settings section first, what hides the row put back, a parent row where the row
   *  itself is not drawn, and the page alone (with a word why) where the client must be connected.
   *  A whole page just opens. */
  reveal: (target: JumpTarget) => void;
  /** Opens the settings search (Ctrl K); with `focus`, its first result of 需要处理 or of 正在生效
   *  selected (the overview's summary and the status bar's readout). */
  openSearch: (focus?: SearchFocus) => void;
}

export const ShellContext = createContext<ShellApi | null>(null);

export function useShell(): ShellApi {
  const shell = useContext(ShellContext);
  if (!shell) throw new Error("useShell outside the shell");
  return shell;
}
