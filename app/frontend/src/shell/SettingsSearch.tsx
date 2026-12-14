// Ctrl K: one search over every setting and one-shot action on the pages and in the settings
// dialog (`lib/settingsIndex.ts`). Results are read-only: a label, where it lives and its current
// value; Enter or a click goes there and lights the row up, so the switch is always changed in its
// own row, beside its risk line. Empty, it lists what just happened (the last three notices, each
// to its fix or its source) and what needs attention (`lib/activeFeatures.ts`). It sits over the
// settings dialog when that is open; the shell closes the dialog for a result on a page.
import type { Settings } from "@winer/shared";
import {
  CornerDownLeft,
  History as HistoryIcon,
  type LucideIcon,
  Search,
  Settings as SettingsIcon,
  TriangleAlert,
} from "lucide-react";
import {
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";

import { needingAttention, useActiveFeatures } from "../lib/activeFeatures";
import { cx } from "../lib/cx";
import { type Translate, useLanguage, useT } from "../lib/i18n";
import {
  SETTINGS,
  type SettingId,
  isSettingId,
  pageName,
  settingEntry,
  valueOf,
} from "../lib/settingsIndex";
import { type Range, type SettingMatch, byPage, searchSettings } from "../lib/settingsSearch";
import { useCatalog, useNotices, useSettings } from "../lib/store";
import { Badge, Kbd } from "../ui";
import { type JumpTarget, NAV_GROUPS, type Page } from "./navigation";
import { noticeLinks, isFailure, noticeText } from "./notices";
import { targetPath } from "./noticeSource";
import { ValueReadout } from "./ValueReadout";

const PAGE_ICON = new Map<Page | "settings", LucideIcon>([
  ...NAV_GROUPS.flatMap((group) => group.items.map((item) => [item.page, item.icon] as const)),
  ["settings", SettingsIcon],
]);

/** `text` with its matched runs in the accent. */
function Marked({ text, ranges }: { text: string; ranges: readonly Range[] }) {
  if (ranges.length === 0) return <>{text}</>;
  const parts: ReactNode[] = [];
  let at = 0;
  ranges.forEach((range, index) => {
    if (range.start > at) parts.push(text.slice(at, range.start));
    parts.push(
      <mark key={index} className="bg-transparent font-semibold text-accent-text">
        {text.slice(range.start, range.end)}
      </mark>,
    );
    at = range.end;
  });
  if (at < text.length) parts.push(text.slice(at));
  return <>{parts}</>;
}

/** One result. A screen reader reads its whole content as its name: the label, where it lives
 *  and its value, so two of one label (每条规则的 适用模式) read apart. */
interface Option {
  key: string;
  target: JumpTarget;
  label: ReactNode;
  sub: ReactNode;
  value: ReactNode;
}

interface Group {
  key: string;
  title: string;
  icon?: LucideIcon;
  options: Option[];
}

function Tag({ children }: { children: ReactNode }) {
  return (
    <Badge className="h-[18px]" tone="neutral">
      {children}
    </Badge>
  );
}

/** A setting's label line: its name, and 操作 or 快捷键 where it is one. */
function labelOf(id: SettingId, t: Translate, label: ReactNode): ReactNode {
  const kind = settingEntry(id).kind;
  return (
    <>
      <span className="truncate">{label}</span>
      {kind === "action" && <Tag>{t("search.action")}</Tag>}
      {kind === "hotkey" && <Tag>{t("search.hotkeyTag")}</Tag>}
    </>
  );
}

function resultOption(hit: SettingMatch, settings: Settings, t: Translate): Option {
  const help = hit.entry.help ? t(hit.entry.help) : null;
  return {
    key: hit.entry.id,
    target: hit.entry.id,
    label: labelOf(hit.entry.id, t, <Marked text={hit.label} ranges={hit.labelRanges} />),
    sub: (
      <>
        <Marked text={hit.path} ranges={hit.pathRanges} />
        {help && ` · ${help}`}
      </>
    ),
    value: <ValueReadout value={valueOf(hit.entry.id, settings, t)} />,
  };
}

function SearchPanel({
  onClose,
  onPick,
}: {
  onClose: () => void;
  onPick: (target: JumpTarget) => void;
}) {
  const t = useT();
  const language = useLanguage();
  const settings = useSettings();
  const catalog = useCatalog();
  const notices = useNotices();
  const features = useActiveFeatures();
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const listId = useId();
  const optionId = (index: number) => `${listId}-${index}`;

  // The focus comes in on open and goes back where it was on close; a result's jump then takes it
  // to the row it lights up.
  useEffect(() => {
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    input.current?.focus();
    return () => {
      if (opener?.isConnected) opener.focus();
    };
  }, []);

  const matches = useMemo(() => searchSettings(query, t), [query, t]);
  const groups: Group[] = useMemo(() => {
    if (query.trim()) {
      return byPage(matches).map(({ page, matches: hits }) => ({
        key: page,
        title: pageName(page as Page | "settings", t),
        icon: PAGE_ICON.get(page as Page | "settings"),
        options: hits.map((hit) => resultOption(hit, settings, t)),
      }));
    }
    const time = (at: number) => new Date(at).toLocaleTimeString(language, { hour12: false });
    const recent: Option[] = notices.slice(0, 3).flatMap((notice): Option[] => {
      const links = noticeLinks(notice.kind, settings, t);
      if (!links.link) return [];
      const target = links.link.target;
      const failure = isFailure(notice.kind);
      const label = isSettingId(target) ? t(settingEntry(target).label) : pageName(target, t);
      return [
        {
          key: `notice-${notice.id}`,
          target,
          label: isSettingId(target) ? labelOf(target, t, label) : label,
          sub: (
            <>
              <span className="mono mr-1.5 text-[11px]">{time(notice.at)}</span>
              <span className={failure ? "text-danger" : undefined}>
                {noticeText(notice.kind, t, catalog)}
              </span>
              {` · ${targetPath(target, t, false)}`}
            </>
          ),
          value: isSettingId(target) ? <ValueReadout value={valueOf(target, settings, t)} /> : null,
        },
      ];
    });
    const attention: Option[] = needingAttention(features).flatMap((feature): Option[] => {
      const blocked = feature.block;
      if (!blocked) return [];
      const why = t("search.attentionLine", {
        feature: feature.label,
        reason: t(blocked.reason.key, blocked.reason.params),
      });
      if (blocked.fix.kind === "relaunch") {
        return [
          {
            key: `attention-${feature.key}`,
            target: feature.id,
            label: (
              <>
                <span className="truncate">{t("connection.relaunch")}</span>
                <Tag>{t("search.action")}</Tag>
              </>
            ),
            sub: `${why} · ${targetPath(feature.id, t, false)}`,
            value: null,
          },
        ];
      }
      const target = blocked.fix.target;
      const label = isSettingId(target) ? t(settingEntry(target).label) : pageName(target, t);
      return [
        {
          key: `attention-${feature.key}`,
          target,
          label: isSettingId(target) ? labelOf(target, t, label) : label,
          sub: `${why} · ${targetPath(target, t, false)}`,
          value: isSettingId(target) ? <ValueReadout value={valueOf(target, settings, t)} /> : null,
        },
      ];
    });
    return [
      ...(recent.length > 0
        ? [{ key: "recent", title: t("search.recent"), icon: HistoryIcon, options: recent }]
        : []),
      ...(attention.length > 0
        ? [
            {
              key: "attention",
              title: t("search.attention"),
              icon: TriangleAlert,
              options: attention,
            },
          ]
        : []),
    ];
  }, [query, matches, settings, t, notices, features, catalog, language]);

  const options = groups.flatMap((group) => group.options);
  const current = Math.min(selected, Math.max(0, options.length - 1));
  useEffect(() => setSelected(0), [query]);
  useEffect(() => {
    list.current
      ?.querySelector<HTMLElement>(`[id="${optionId(current)}"]`)
      ?.scrollIntoView?.({ block: "nearest" });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the id follows the index
  }, [current]);

  const pick = (option: Option | undefined) => {
    if (option) onPick(option.target);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      onClose();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (options.length === 0) return;
      const step = event.key === "ArrowDown" ? 1 : -1;
      setSelected((current + step + options.length) % options.length);
    } else if (event.key === "Enter") {
      event.preventDefault();
      pick(options[current]);
    } else if (event.key === "Tab") {
      // One field and a list driven from it: the focus stays in the field.
      event.preventDefault();
    } else if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
      // They move in the field: a dialog under the search (新功能介绍) hears none of them.
      event.stopPropagation();
    }
  };

  const tries = t("search.tries").split(" ");
  const pages = new Set(matches.map(pageKey)).size;
  let index = -1;
  return createPortal(
    <div className="fixed inset-0 z-[55]" onKeyDown={onKeyDown}>
      <div
        aria-hidden
        data-testid="search-scrim"
        className="absolute inset-0 bg-scrim"
        style={{ animation: "winer-fade 150ms ease-out" }}
        onClick={onClose}
      />
      <div
        role="dialog"
        aria-modal="true"
        aria-label={t("search.open")}
        className="absolute top-16 left-1/2 flex w-[min(640px,calc(100vw-64px))] -translate-x-1/2 flex-col overflow-hidden rounded-14 bg-raised shadow-win hairline"
        style={{ animation: "winer-rise 200ms ease-out" }}
      >
        <div className="flex h-[52px] shrink-0 items-center gap-2.5 border-b border-border pr-3.5 pl-4 text-fg-subtle">
          <Search size={16} strokeWidth={2} aria-hidden />
          <input
            ref={input}
            type="text"
            role="combobox"
            aria-expanded={options.length > 0}
            aria-controls={listId}
            aria-autocomplete="list"
            aria-activedescendant={options.length > 0 ? optionId(current) : undefined}
            aria-label={t("search.open")}
            value={query}
            placeholder={t("search.placeholder")}
            onChange={(event) => setQuery(event.target.value)}
            className="h-full min-w-0 flex-1 bg-transparent text-[15px] text-fg outline-none placeholder:text-[14px] placeholder:text-fg-subtle"
          />
          <Kbd>Esc</Kbd>
        </div>
        <div
          ref={list}
          id={listId}
          role="listbox"
          aria-label={t("search.results")}
          className="max-h-[min(440px,calc(100vh-220px))] overflow-y-auto px-2 pt-1.5 pb-2"
        >
          {groups.map((group) => (
            <div key={group.key} role="group" aria-label={group.title}>
              <div className="flex items-center gap-1.5 px-2 pt-2 pb-1 text-[11px] text-fg-subtle">
                {group.icon && <group.icon size={12} strokeWidth={2} aria-hidden />}
                {group.title}
              </div>
              {group.options.map((option) => {
                index += 1;
                const at = index;
                const chosen = at === current;
                return (
                  <div
                    key={option.key}
                    id={optionId(at)}
                    role="option"
                    aria-selected={chosen}
                    onPointerMove={() => {
                      if (!chosen) setSelected(at);
                    }}
                    onClick={() => pick(option)}
                    className={cx(
                      "flex cursor-pointer items-center gap-3 rounded-6 px-2.5 py-[7px]",
                      chosen && "bg-accent-soft shadow-[inset_3px_0_0_var(--accent)]",
                    )}
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex min-w-0 items-center gap-2 text-[14px] whitespace-nowrap text-fg">
                        {option.label}
                      </div>
                      <div className="mt-px truncate text-[11.5px] text-fg-subtle">
                        {option.sub}
                      </div>
                    </div>
                    <div className="flex shrink-0 items-center gap-2 text-[12px] text-fg-muted">
                      {option.value}
                      {chosen && (
                        <CornerDownLeft
                          size={14}
                          strokeWidth={2}
                          aria-hidden
                          className="text-fg-subtle"
                        />
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          ))}
          {query.trim() !== "" && options.length === 0 && (
            <p
              role="status"
              className="px-3 py-6 text-center text-[12.5px] leading-5 text-fg-muted"
            >
              {t("search.none")}
            </p>
          )}
          {query.trim() === "" && (
            <div>
              <div className="px-2 pt-2 pb-1 text-[11px] text-fg-subtle">{t("search.try")}</div>
              <div className="flex flex-wrap gap-1.5 px-2 pb-1.5">
                {tries.map((word) => (
                  <button
                    key={word}
                    type="button"
                    tabIndex={-1}
                    onClick={() => {
                      setQuery(word);
                      input.current?.focus();
                    }}
                    className="inline-flex h-6 items-center rounded-pill px-2.5 text-[12px] text-fg-muted hairline hover:text-fg hover-wash"
                  >
                    {word}
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
        <div className="flex h-9 shrink-0 items-center gap-3.5 border-t border-border bg-inset px-4 text-[11.5px] text-fg-subtle">
          <span className="inline-flex items-center gap-1.5">
            <Kbd>↑</Kbd>
            <Kbd>↓</Kbd>
            {t("search.select")}
          </span>
          <span className="inline-flex items-center gap-1.5">
            <Kbd>Enter</Kbd>
            {t("search.go")}
          </span>
          <span className="inline-flex items-center gap-1.5">
            <Kbd>Esc</Kbd>
            {t("common.close")}
          </span>
          <span className="ml-auto">
            {query.trim()
              ? t("search.count", { n: matches.length, pages })
              : t("search.total", {
                  n: SETTINGS.filter((entry) => entry.kind !== "action").length,
                })}
          </span>
        </div>
      </div>
    </div>,
    document.body,
  );
}

function pageKey(hit: SettingMatch): string {
  const place = hit.entry.place;
  return "section" in place ? "settings" : place.page;
}

/** The search while open; nothing is read while it is closed. */
export function SettingsSearch({
  open,
  onClose,
  onPick,
}: {
  open: boolean;
  onClose: () => void;
  onPick: (target: JumpTarget) => void;
}) {
  return open ? <SearchPanel onClose={onClose} onPick={onPick} /> : null;
}
