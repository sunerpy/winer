import { ChevronRight, CircleAlert, CircleCheck, Info, X } from "lucide-react";
import { type ReactNode, useEffect, useRef } from "react";

import { cx } from "../lib/cx";
import { Observable, useObservable } from "../lib/observable";

export type ToastTone = "ok" | "danger" | "info";

/** A button in a toast; pressing it also dismisses the toast. */
export interface ToastAction {
  label: string;
  onClick: () => void;
  /** `accent` for the one thing to do, `ghost` beside it, `quiet` a subtle word at the far end. */
  variant?: "accent" | "outline" | "ghost" | "quiet";
  icon?: ReactNode;
}

/** A link under a toast's message: where what it reports was set (`path`, quiet), or what fixes it
 *  (`fix`, in the accent). Pressing it also dismisses the toast. */
export interface ToastLink {
  label: string;
  tone: "path" | "fix";
  /** Its tooltip: where it goes, and what it leaves. */
  title?: string;
  onClick: () => void;
}

export interface ToastOptions {
  /** A bold first line over the message. */
  title?: string;
  /** In place of the tone's glyph (the Star invitation's GitHub tile). */
  icon?: ReactNode;
  actions?: ToastAction[];
  link?: ToastLink;
  /** How long it stays, in ms; 4 s (7 s for danger) otherwise. The pointer over it holds it. */
  duration?: number;
  /** 372px instead of 340px, for a title and a row of buttons. */
  wide?: boolean;
  /** Called once it goes, by its ✕, its time or `dismissToast`, but not by an action. */
  onDismiss?: () => void;
}

interface ToastEntry extends ToastOptions {
  id: number;
  message: string;
  tone: ToastTone;
}

const toasts = new Observable<readonly ToastEntry[]>([]);
let nextId = 0;

/** Shows a short message bottom-right; it leaves on its own after a few seconds. Returns its id,
 *  for `dismissToast`. */
export function toast(message: string, tone: ToastTone = "info", options?: ToastOptions): number {
  const entry = { ...options, id: ++nextId, message, tone };
  toasts.update((list) => [...list, entry].slice(-4));
  return entry.id;
}

function remove(id: number): ToastEntry | undefined {
  const entry = toasts.get().find((candidate) => candidate.id === id);
  if (entry) toasts.update((list) => list.filter((candidate) => candidate.id !== id));
  return entry;
}

/** Takes a toast away before its time. */
export function dismissToast(id: number): void {
  remove(id)?.onDismiss?.();
}

/** Takes every toast away at once, without their `onDismiss`: a test's clean slate. */
export function clearToasts(): void {
  toasts.set([]);
}

const ICON = { ok: CircleCheck, danger: CircleAlert, info: Info } as const;
const TONE = { ok: "text-ok", danger: "text-danger", info: "text-accent-text" } as const;
const ACTION = {
  accent: "h-7 bg-accent px-2.5 text-accent-fg hover:brightness-105 active:brightness-95",
  outline: "h-7 bg-surface px-2.5 text-fg hairline hover:border-border-strong hover-wash",
  ghost: "h-7 px-2.5 text-fg hover-wash press-wash",
  quiet: "ml-auto h-7 px-1.5 text-fg-subtle hover:text-fg",
} as const;

function ToastItem({ entry, closeLabel }: { entry: ToastEntry; closeLabel: string }) {
  // The time left, paused while the pointer is over the toast.
  const left = useRef(entry.duration ?? (entry.tone === "danger" ? 7000 : 4000));
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const started = useRef(0);
  const run = () => {
    started.current = Date.now();
    timer.current = setTimeout(() => dismissToast(entry.id), left.current);
  };
  const hold = () => {
    if (timer.current === null) return;
    clearTimeout(timer.current);
    timer.current = null;
    left.current = Math.max(0, left.current - (Date.now() - started.current));
  };
  useEffect(() => {
    run();
    return () => {
      if (timer.current !== null) clearTimeout(timer.current);
      timer.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- one timer a toast; the pointer holds it
  }, [entry.id]);
  const Icon = ICON[entry.tone];
  return (
    <li
      role={entry.tone === "danger" ? "alert" : "status"}
      onPointerEnter={hold}
      onPointerLeave={() => {
        if (timer.current === null) run();
      }}
      className={cx(
        "pointer-events-auto flex items-start gap-2.5 rounded-10 bg-raised pr-1.5 pl-3 shadow-pop hairline",
        entry.wide ? "w-[372px] py-3" : "w-[340px] py-2.5",
      )}
      style={{ animation: "winer-rise 200ms ease-out" }}
    >
      {entry.icon ?? (
        <Icon
          size={16}
          strokeWidth={2}
          className={cx("mt-0.5 shrink-0", TONE[entry.tone])}
          aria-hidden
        />
      )}
      <div className="min-w-0 flex-1 text-[12.5px] leading-5 break-words">
        {entry.title !== undefined && (
          <p className="text-[13px] font-semibold text-fg">{entry.title}</p>
        )}
        <p className={entry.title !== undefined ? "text-fg-muted" : "text-fg"}>{entry.message}</p>
        {entry.link && (
          <button
            type="button"
            title={entry.link.title}
            onClick={() => {
              remove(entry.id);
              entry.link?.onClick();
            }}
            className={cx(
              "mt-0.5 inline-flex max-w-full items-center gap-0.5 text-left text-[11.5px] leading-4 transition-colors duration-150",
              entry.link.tone === "fix"
                ? "font-medium text-accent-text hover:brightness-110"
                : "text-fg-subtle hover:text-accent-text",
            )}
          >
            <span className="min-w-0 truncate">{entry.link.label}</span>
            <ChevronRight size={12} strokeWidth={2} aria-hidden className="shrink-0" />
          </button>
        )}
        {entry.actions && entry.actions.length > 0 && (
          // Wraps where the labels are longer than the column (the Star toast in English): a quiet
          // last button then takes the far end of the next line.
          <div className="mt-2 flex flex-wrap items-center gap-x-1.5 gap-y-1">
            {entry.actions.map((action) => (
              <button
                key={action.label}
                type="button"
                onClick={() => {
                  remove(entry.id);
                  action.onClick();
                }}
                className={cx(
                  "inline-flex shrink-0 items-center gap-1.5 rounded-6 text-[12px] font-medium whitespace-nowrap transition-[background-color,border-color,filter,color] duration-150",
                  ACTION[action.variant ?? "ghost"],
                )}
              >
                {action.icon}
                {action.label}
              </button>
            ))}
          </div>
        )}
      </div>
      <button
        type="button"
        aria-label={closeLabel}
        onClick={() => dismissToast(entry.id)}
        className="grid size-6 shrink-0 place-items-center rounded-6 text-fg-subtle hover:text-fg hover-wash"
      >
        <X size={13} strokeWidth={2} />
      </button>
    </li>
  );
}

export function Toaster({ closeLabel }: { closeLabel: string }) {
  const list = useObservable(toasts);
  return (
    <ol
      aria-live="polite"
      className="pointer-events-none fixed right-5 bottom-10 z-60 flex flex-col items-end gap-2"
    >
      {list.map((entry) => (
        <ToastItem key={entry.id} entry={entry} closeLabel={closeLabel} />
      ))}
    </ol>
  );
}
