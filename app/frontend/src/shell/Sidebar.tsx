// The full-height nav: a brand row that is part of the window's drag strip, grouped views, and
// footer entries that open things rather than navigate.
import type { Theme } from "@winer/shared";
import {
  Check,
  Crown,
  Flame,
  Gamepad2,
  Hexagon,
  Layers,
  type LucideIcon,
  Moon,
  MoonStar,
  Mountain,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  Sun,
  SunMoon,
  Waves,
  Zap,
} from "lucide-react";
import { useRef, useState } from "react";

import { THEMES, isShowcaseTheme, modeOf, resolveTheme, useSystemDark } from "../lib/appearance";
import { useT } from "../lib/i18n";
import { cx } from "../lib/cx";
import { useLive, useSettings, useStore } from "../lib/store";
import { Lamp, Popover } from "../ui";
import { Logo } from "./Logo";
import { NAV_GROUPS, type Page } from "./navigation";

export const SIDEBAR_WIDTH = 224;
export const RAIL_WIDTH = 56;
/** macOS keeps its traffic lights over the top-left corner (`trafficLightPosition` x 14). */
const TRAFFIC_LIGHTS_INSET = 80;

const ROW =
  "nav-entry flex h-9 w-full items-center rounded-6 text-[13px] transition-colors duration-150";

function Entry({
  icon: Icon,
  label,
  collapsed,
  current = false,
  onClick,
  popup,
  expanded,
}: {
  icon: LucideIcon;
  label: string;
  collapsed: boolean;
  current?: boolean;
  onClick: () => void;
  /** Opens a dialog or a menu instead of navigating. */
  popup?: "dialog" | "menu";
  expanded?: boolean;
}) {
  return (
    <button
      type="button"
      aria-current={current ? "page" : undefined}
      aria-haspopup={popup}
      aria-expanded={popup === "menu" ? expanded : undefined}
      aria-label={label}
      title={label}
      onClick={onClick}
      className={cx(
        ROW,
        collapsed ? "justify-center px-0" : "gap-2.5 px-2.5",
        current ? "bg-nav-active font-medium text-fg" : "text-fg-muted hover:text-fg hover-wash",
      )}
    >
      <Icon
        size={16}
        strokeWidth={2}
        aria-hidden
        className={current ? "text-accent-text" : "text-fg-subtle"}
      />
      {!collapsed && <span className="min-w-0 flex-1 truncate text-left">{label}</span>}
    </button>
  );
}

const THEME_ICONS: Record<Theme, LucideIcon> = {
  system: SunMoon,
  light: Sun,
  dark: Moon,
  graphite: Layers,
  hextech: Hexagon,
  moon: MoonStar,
  gold: Crown,
  neon: Zap,
  sakura: Sun,
  ink: Layers,
  aurora: Waves,
  mist: Mountain,
  ember: Flame,
  arcade: Gamepad2,
};

function ThemeEntry({ collapsed }: { collapsed: boolean }) {
  const t = useT();
  const store = useStore();
  const current = useSettings().appearance.theme;
  const systemDark = useSystemDark();
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  const pick = (theme: Theme) => {
    setOpen(false);
    void store
      .updateSettings((settings) => ({
        ...settings,
        appearance: { ...settings.appearance, theme },
      }))
      .catch(() => undefined);
  };
  return (
    <div ref={anchor} className="relative">
      <Entry
        icon={THEME_ICONS[current] ?? SunMoon}
        label={`${t("nav.theme")} · ${t(`settings.theme.${current}`)}`}
        collapsed={collapsed}
        popup="menu"
        expanded={open}
        onClick={() => setOpen((value) => !value)}
      />
      <Popover
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
        placement={collapsed ? "right-end" : "top-start"}
        className="w-[316px]"
        label={t("nav.theme")}
        focus
      >
        <div
          role="menu"
          aria-label={t("nav.theme")}
          className="grid grid-cols-2 gap-1 p-1"
          onKeyDown={(event) => {
            const buttons = [...event.currentTarget.querySelectorAll("button")];
            const i = buttons.indexOf(event.target as HTMLButtonElement);
            const next = {
              ArrowDown: i + 2,
              ArrowUp: i - 2,
              ArrowRight: i + 1,
              ArrowLeft: i - 1,
              Home: 0,
              End: buttons.length - 1,
            };
            if (!Object.hasOwn(next, event.key)) return;
            event.preventDefault();
            const index = next[event.key as keyof typeof next];
            buttons[(index + buttons.length) % buttons.length]?.focus();
          }}
        >
          {THEMES.map((value) => {
            const Icon = THEME_ICONS[value];
            const resolved = resolveTheme(value, systemDark);
            return (
              <button
                key={value}
                type="button"
                role="menuitemradio"
                aria-checked={value === current}
                onClick={() => pick(value)}
                className="flex h-9 min-w-0 items-center gap-2 rounded-6 px-2.5 text-[13px] text-fg aria-checked:bg-accent-soft hover-wash"
              >
                <span
                  aria-hidden
                  data-theme={resolved}
                  data-mode={modeOf(resolved)}
                  data-accent="default"
                  className="grid size-6 shrink-0 place-items-center rounded-6 bg-surface text-accent-text hairline"
                >
                  <Icon size={15} strokeWidth={2} />
                </span>
                <span className="flex-1 truncate text-left">{t(`settings.theme.${value}`)}</span>
                {value === current && (
                  <Check
                    size={14}
                    strokeWidth={2.25}
                    aria-hidden
                    className="shrink-0 text-accent-text"
                  />
                )}
              </button>
            );
          })}
        </div>
      </Popover>
    </div>
  );
}

export function Sidebar({
  page,
  onNavigate,
  onSettings,
  collapsed,
  onToggleCollapsed,
  trafficLights,
}: {
  page: Page;
  onNavigate: (page: Page) => void;
  onSettings: () => void;
  collapsed: boolean;
  onToggleCollapsed: () => void;
  trafficLights: boolean;
}) {
  const t = useT();
  const connected = useLive((snapshot) => snapshot.connection.status === "connected");
  const theme = useSettings().appearance.theme;
  const width = collapsed
    ? trafficLights
      ? 76
      : RAIL_WIDTH
    : theme === "aurora"
      ? 88
      : isShowcaseTheme(theme)
        ? 184
        : SIDEBAR_WIDTH;
  const CollapseIcon = collapsed ? PanelLeftOpen : PanelLeftClose;

  return (
    <nav
      aria-label={t("nav.label")}
      data-collapsed={collapsed}
      data-mac={trafficLights}
      // A flex item's minimum is its content: all three are pinned so a label cannot widen the rail.
      style={{ width, minWidth: width, maxWidth: width }}
      className={cx(
        "app-nav flex h-full shrink-0 flex-col border-r border-border bg-nav pb-3",
        collapsed ? "px-2" : "px-3",
      )}
    >
      <div
        data-tauri-drag-region="deep"
        className={cx(
          "nav-brand flex h-10 shrink-0 items-center gap-2",
          collapsed ? "justify-center" : "px-1.5",
        )}
        style={trafficLights && !collapsed ? { paddingLeft: TRAFFIC_LIGHTS_INSET - 12 } : undefined}
      >
        {!(trafficLights && collapsed) && <Logo size={20} className="shrink-0" />}
        {!collapsed && (
          <>
            <span className="nav-wordmark text-[15px] font-semibold tracking-tight text-fg">
              winer
            </span>
            <Lamp
              tone={connected ? "ok" : "idle"}
              size={6}
              label={t(connected ? "connection.connected" : "connection.offline")}
            />
            <button
              type="button"
              aria-label={t("nav.collapse")}
              title={t("nav.collapse")}
              onClick={onToggleCollapsed}
              className="ml-auto grid size-7 place-items-center rounded-6 text-fg-subtle hover:text-fg hover-wash"
            >
              <CollapseIcon size={15} strokeWidth={2} />
            </button>
          </>
        )}
      </div>
      {collapsed && (
        <button
          type="button"
          aria-label={t("nav.expand")}
          title={t("nav.expand")}
          onClick={onToggleCollapsed}
          className="mx-auto mt-1 grid size-8 place-items-center rounded-6 text-fg-subtle hover:text-fg hover-wash"
        >
          <CollapseIcon size={15} strokeWidth={2} />
        </button>
      )}

      <div
        className={cx(
          "nav-pages flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto",
          collapsed ? "mt-3" : "mt-5",
        )}
      >
        {NAV_GROUPS.map((group) => (
          <div key={group.title} role="group" aria-label={t(group.title)}>
            {collapsed ? (
              <div aria-hidden className="mx-2 mb-2 h-px bg-border" />
            ) : (
              <div className="mb-1 px-2.5 text-[11px] text-fg-subtle">{t(group.title)}</div>
            )}
            <ul className="flex flex-col gap-0.5">
              {group.items.map((item) => (
                <li key={item.page}>
                  <Entry
                    icon={item.icon}
                    label={t(item.label)}
                    collapsed={collapsed}
                    current={item.page === page}
                    onClick={() => onNavigate(item.page)}
                  />
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>

      <div className="nav-tools mt-3 flex flex-col gap-0.5">
        <ThemeEntry collapsed={collapsed} />
        <Entry
          icon={Settings}
          label={t("nav.settings")}
          collapsed={collapsed}
          popup="dialog"
          onClick={onSettings}
        />
      </div>
    </nav>
  );
}
