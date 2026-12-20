// Sidebar 224 + title bar 40 + content + status bar 28, plus the settings dialog, the update dialog,
// the settings search (Ctrl K), the new-features introduction, the Star invitation and the toasts.
// Only <main> scrolls.
import { riotId } from "@winer/shared";
import { ArrowUpCircle, Search } from "lucide-react";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { ActiveFeaturesProvider } from "../lib/activeFeatures";
import { errorMessage } from "../lib/backend";
import { useT } from "../lib/i18n";
import { useObservable } from "../lib/observable";
import { useLive, useStore, useUpdateStatus } from "../lib/store";
import { isSettingId, landingOf, settingEntry } from "../lib/settingsIndex";
import { useWindowChrome } from "../lib/window";
import { AutomationPage } from "../pages/Automation";
import { ComebackPage } from "../pages/Comeback";
import { HistoryPage } from "../pages/History";
import { LivePage } from "../pages/Live";
import { MarksPage } from "../pages/Marks";
import { OverviewPage } from "../pages/Overview";
import { PluginPage } from "../pages/Plugin";
import { ToolsPage } from "../pages/Tools";
import { useRelaunch } from "../pages/common";
import { SettingsDialog } from "../pages/settings/SettingsDialog";
import { UpdateDialog } from "../pages/settings/UpdateDialog";
import { Kbd, Lamp, Toaster, toast } from "../ui";
import type { Target } from "../whats-new/releases";
import { ErrorBoundary } from "./ErrorBoundary";
import {
  type JumpTarget,
  PAGE_ORDER,
  type Page,
  type Route,
  type SearchFocus,
  type SettingsSection,
  ShellContext,
} from "./navigation";
import { useNoticeToasts } from "./notices";
import { useOnboardingPrompts } from "./Onboarding";
import { noteShared } from "./prompts";
import { SettingsSearch } from "./SettingsSearch";
import { SETTING_SPOT_MS, type SpotlightOptions, spotlight } from "./spotlight";
import { Sidebar } from "./Sidebar";
import { StatusBar } from "./StatusBar";
import { TitleBar } from "./TitleBar";

const COLLAPSED_KEY = "winer.sidebar.collapsed";

function readCollapsed(): boolean {
  try {
    return localStorage.getItem(COLLAPSED_KEY) === "true";
  } catch {
    return false;
  }
}

function Readout() {
  const t = useT();
  const me = useLive((snapshot) => snapshot.me);
  const phase = useLive((snapshot) => snapshot.phase);
  const connected = useLive((snapshot) => snapshot.connection.status === "connected");
  if (!connected || !me) return null;
  return (
    <>
      <span className="truncate">{riotId(me.name)}</span>
      <span aria-hidden>·</span>
      <Lamp
        tone={phase === "None" || phase === "Lobby" ? "idle" : "accent"}
        size={6}
        pulse={phase === "Matchmaking" || phase === "ReadyCheck"}
      />
      <span>{t(`phase.${phase}`)}</span>
    </>
  );
}

/** The title bar's note that an update is waiting. A found or downloading one opens the dialog; a
 *  downloaded one installs with this one click, the dialog opening to show the restart. */
function UpdateBadge({ onOpen }: { onOpen: () => void }) {
  const t = useT();
  const store = useStore();
  const status = useUpdateStatus();
  if (status.state !== "available" && status.state !== "downloading" && status.state !== "ready")
    return null;
  const restart = () => {
    onOpen();
    void store.backend
      .call("install_update")
      .catch((error: unknown) => toast(errorMessage(error), "danger"));
  };
  return (
    <button
      type="button"
      onClick={status.state === "ready" ? restart : onOpen}
      title={
        status.state === "ready"
          ? t("update.restartBadgeTitle", { version: status.version })
          : undefined
      }
      className="inline-flex h-7 items-center gap-1.5 rounded-6 bg-accent-soft px-2 text-[12px] font-medium text-accent-text hover:brightness-110"
    >
      <ArrowUpCircle size={14} strokeWidth={2} aria-hidden />
      {status.state === "available"
        ? t("update.available", { version: status.version })
        : status.state === "downloading"
          ? t("update.downloading", { version: status.version })
          : t("update.restartBadge", { version: status.version })}
    </button>
  );
}

/** The title bar's way into the settings search, beside the window controls. */
function SearchButton({ onOpen }: { onOpen: () => void }) {
  const t = useT();
  return (
    <button
      type="button"
      onClick={onOpen}
      aria-label={t("search.open")}
      aria-keyshortcuts="Control+K"
      className="inline-flex h-7 items-center gap-1.5 rounded-6 bg-inset pr-1.5 pl-2 text-[12px] text-fg-muted transition-colors duration-150 hairline hover:border-border-strong hover:text-fg"
    >
      <Search size={14} strokeWidth={2} aria-hidden />
      <span className="hidden lg:inline" aria-hidden>
        {t("search.open")}
      </span>
      <span className="ml-1 inline-flex items-center gap-1" aria-hidden>
        <Kbd>Ctrl</Kbd>
        <Kbd>K</Kbd>
      </span>
    </button>
  );
}

/** A page as a route, counted as the `jump`-th jump. */
function routeTo(page: Page, jump: number): Route {
  return { page, jump } as Route;
}

const TITLES: Record<Page, Parameters<ReturnType<typeof useT>>[0]> = {
  overview: "overview.title",
  live: "live.title",
  history: "history.title",
  automation: "nav.automation",
  tools: "tools.title",
  plugin: "plugin.title",
  comeback: "comeback.title",
  marks: "marks.title",
};

function PageView({ route }: { route: Route }): ReactNode {
  switch (route.page) {
    case "overview":
      return <OverviewPage />;
    case "live":
      return <LivePage />;
    case "history":
      return (
        <HistoryPage
          puuid={route.puuid}
          platformId={route.platformId}
          regions={route.regions}
          riotId={route.riotId}
          openMore={route.open === "more" ? (route.jump ?? 0) : undefined}
          openShare={route.share}
        />
      );
    case "automation":
      return <AutomationPage />;
    case "tools":
      return <ToolsPage />;
    case "plugin":
      return <PluginPage />;
    case "comeback":
      return <ComebackPage tab={route.tab} jump={route.jump} />;
    case "marks":
      return <MarksPage />;
  }
}

export function Shell() {
  const t = useT();
  const store = useStore();
  const chrome = useWindowChrome();
  const [route, setRoute] = useState<Route>({ page: "overview" });
  const [settings, setSettings] = useState<SettingsSection | null>(null);
  const [updateOpen, setUpdateOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  // The group the search opens on: the overview's summary's and the status bar's.
  const [searchFocus, setSearchFocus] = useState<SearchFocus | undefined>();
  const [collapsed, setCollapsed] = useState(readCollapsed);
  const main = useRef<HTMLElement>(null);
  const relaunch = useRelaunch();

  // A lobby member clicked in the client: the shell has raised the window, the history opens.
  const historyRequest = useObservable(store.historyRequest);
  useEffect(() => {
    if (!historyRequest) return;
    setSettings(null);
    setRoute({ page: "history", puuid: historyRequest.puuid });
  }, [historyRequest]);

  // 赛后战报, its own window: a card it sent out counts here, where the Star invitation is decided;
  // its 更多 opens 分享这一局 on its game (the shell has raised this window). Each such ask is
  // counted, so a history already open opens the dialog again.
  const shareAsks = useRef(0);
  useEffect(() => store.backend.onShared(() => noteShared()), [store]);
  useEffect(
    () =>
      store.backend.onOpenShare(({ gameId }) => {
        setSettings(null);
        setRoute({ page: "history", gameId, share: ++shareAsks.current });
      }),
    [store],
  );

  // Every page scrolls in the one <main>: each opens at its top, not where the last was left.
  useLayoutEffect(() => {
    if (main.current) main.current.scrollTop = 0;
  }, [route]);

  const toggleCollapsed = useCallback(() => {
    setCollapsed((value) => {
      try {
        localStorage.setItem(COLLAPSED_KEY, String(!value));
      } catch {
        // Layout state only; losing it costs one click.
      }
      return !value;
    });
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
      const index = Number(event.key) - 1;
      const page = PAGE_ORDER[index];
      if (page) {
        event.preventDefault();
        setRoute({ page });
      } else if (event.key === ",") {
        event.preventDefault();
        setSettings("appearance");
      } else if (event.key.toLowerCase() === "b") {
        event.preventDefault();
        toggleCollapsed();
      } else if (event.key.toLowerCase() === "k") {
        // A shortcut being recorded takes the keys before this listener hears them.
        event.preventDefault();
        setSearchFocus(undefined);
        setSearchOpen((open) => !open);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [toggleCollapsed]);

  // A jump lights its target up once the page or the section is drawn; a second jump cancels the
  // first one's light.
  const unlight = useRef<(() => void) | null>(null);
  const light = useCallback((spot?: string | readonly string[], options?: SpotlightOptions) => {
    unlight.current?.();
    unlight.current = spot && spot.length > 0 ? spotlight(spot, options) : null;
  }, []);

  // Every jump counts: a page already open puts back what hides its rows when the count moves.
  const jumps = useRef(0);

  // 新功能介绍's 去看看: the page or the settings section, its target lit up (counted as a jump, so
  // 自动化's 按模式查看 and the Quick chat page's tab do not hide it).
  const go = useCallback(
    (target: Target) => {
      if (target.kind === "page") {
        setSettings(null);
        setRoute({ ...target.route, jump: ++jumps.current });
      } else {
        setSettings(target.section);
      }
      light(target.spot);
    },
    [light],
  );
  const onboarding = useOnboardingPrompts({ go });
  const closeOnboarding = onboarding.close;

  // A jump to a setting: from the activity feed, a toast, the search, or a row's own link (相关,
  // what keeps a feature from working).
  // It closes what would hide the landing: the search, the update dialog, 新功能介绍 and the Star
  // dialog (the settings dialog too, for a place on a page).
  const reveal = useCallback(
    (target: JumpTarget) => {
      setSearchOpen(false);
      setUpdateOpen(false);
      closeOnboarding();
      if (!isSettingId(target)) {
        setSettings(null);
        setRoute(routeTo(target, ++jumps.current));
        light();
        return;
      }
      const entry = settingEntry(target);
      const place = entry.place;
      if ("section" in place) {
        setSettings(place.section);
      } else {
        setSettings(null);
        const jump = ++jumps.current;
        if (place.page === "comeback") setRoute({ page: "comeback", tab: place.tab, jump });
        else if (place.page === "history")
          // 更多's rows: the popover opens for them. These settings are the same whoever's history
          // is shown, so the player shown stays; the game to arrive on and the way back go.
          setRoute((current) => ({
            page: "history",
            ...(current.page === "history"
              ? {
                  puuid: current.puuid,
                  platformId: current.platformId,
                  regions: current.regions,
                  riotId: current.riotId,
                }
              : {}),
            open: "more",
            jump,
          }));
        else setRoute(routeTo(place.page, jump));
        // The Tools page draws its rows once the client is connected: the page opens, and says so.
        if (entry.needsClient && store.live.get().connection.status !== "connected") {
          light();
          toast(t("search.needsClient"), "info");
          return;
        }
      }
      const settingsNow = store.settings.get();
      const chain = settingsNow ? landingOf(target, settingsNow) : [target];
      // The row is not drawn: its parent is lit instead, and why is said. With nothing to land on
      // the page stays as it opened, and says so too.
      let said = false;
      const say = () => {
        const when = entry.when?.(t);
        if (!when || said) return;
        said = true;
        toast(t("search.notShown", { label: t(entry.label), when }), "info");
      };
      const missing = () => {
        if (said) return;
        said = true;
        const when = entry.when?.(t) ?? t("search.whenNotDrawn");
        toast(t("search.notShown", { label: t(entry.label), when }), "info");
      };
      if (chain.length === 0) {
        light();
        missing();
        return;
      }
      if (chain[0] !== target) say();
      light(chain, {
        focus: true,
        duration: SETTING_SPOT_MS,
        onFallback: say,
        onMissing: missing,
      });
    },
    [light, store, t, closeOnboarding],
  );
  const routeNow = useRef(route);
  useEffect(() => {
    routeNow.current = route;
  }, [route]);
  useNoticeToasts({ reveal, relaunch, page: () => routeNow.current.page });

  const openSearch = useCallback((focus?: SearchFocus) => {
    setSearchFocus(focus);
    setSearchOpen(true);
  }, []);
  const shell = useMemo(
    () => ({
      route,
      navigate: (next: Route, spot?: string) => {
        setRoute(next);
        light(spot);
      },
      openSettings: (section?: SettingsSection, spot?: string) => {
        setSettings(section ?? "appearance");
        light(spot);
      },
      reveal,
      openSearch,
    }),
    [route, light, reveal, openSearch],
  );

  return (
    <ShellContext value={shell}>
      <ActiveFeaturesProvider>
        <div className="app-shell flex h-full min-h-0 bg-canvas text-fg">
          <Sidebar
            page={route.page}
            onNavigate={(page) => setRoute({ page })}
            onSettings={() => setSettings("appearance")}
            collapsed={collapsed}
            onToggleCollapsed={toggleCollapsed}
            trafficLights={chrome.platform === "macos"}
          />
          <div className="app-workspace flex min-w-0 flex-1 flex-col">
            <TitleBar
              title={t(TITLES[route.page])}
              readout={<Readout />}
              right={
                <>
                  {onboarding.pill}
                  <UpdateBadge onOpen={() => setUpdateOpen(true)} />
                  <SearchButton onOpen={() => openSearch()} />
                </>
              }
              chrome={chrome}
            />
            <main ref={main} className="min-h-0 flex-1 overflow-y-auto">
              <ErrorBoundary
                key={route.page}
                title={t("error.title")}
                hint={t("error.hint")}
                retryLabel={t("common.retry")}
                logsLabel={t("settings.openLogs")}
                onOpenLogs={() => void store.backend.call("reveal_logs").catch(() => undefined)}
              >
                <PageView route={route} />
              </ErrorBoundary>
            </main>
            <StatusBar />
          </div>
        </div>
        <SettingsDialog
          section={settings}
          onSection={setSettings}
          onClose={() => setSettings(null)}
          onOpenUpdate={() => setUpdateOpen(true)}
          onOpenWhatsNew={() => {
            setSettings(null);
            onboarding.openAll();
          }}
          onSearch={() => openSearch()}
          onPage={(page) => {
            setSettings(null);
            setRoute({ page });
          }}
        />
        <UpdateDialog open={updateOpen} onClose={() => setUpdateOpen(false)} />
        {onboarding.layers}
        <SettingsSearch
          open={searchOpen}
          focus={searchFocus}
          onClose={() => setSearchOpen(false)}
          onPick={reveal}
        />
        <Toaster closeLabel={t("common.close")} />
      </ActiveFeaturesProvider>
    </ShellContext>
  );
}
