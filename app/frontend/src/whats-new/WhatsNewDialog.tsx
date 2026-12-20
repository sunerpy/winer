// 新功能介绍: a large Dialog with the versions' pages in a 220px rail on the left (grouped by version,
// newest first) and the page on the right: a highlight's picture, title, sentence and 去看看, or a
// version's other improvements. ← and → turn the pages; the first focus is 下一个.
import { ArrowRight, Check, ChevronLeft, ChevronRight, ExternalLink, Sparkles } from "lucide-react";
import { Fragment, useEffect, useRef, useState } from "react";

import { cx } from "../lib/cx";
import { useLanguage, useT } from "../lib/i18n";
import type { Leave } from "../shell/prompts";
import { Badge, Button, Dialog } from "../ui";
import { type Entry, type ReleaseNotes, type Target, entriesOf, imageOf } from "./releases";

export interface WhatsNewDialogProps {
  /** The versions shown, newest first. */
  releases: ReleaseNotes[];
  title: string;
  /** Versions older than those listed may have features: the rail sends the user to the release
   *  page for them. */
  earlier: boolean;
  /** The running version, whose group says 本次更新. */
  current: string | null;
  /** The page it opens on. */
  start: number;
  /** Says where to open it again; off when it was opened from there. */
  againHint: boolean;
  /** Every page turned to, so the shell knows where champ select cut it short. */
  onPage?: (at: number) => void;
  /** Left by 完成 (`done`) or by ✕, Esc or the scrim (`close`) on page `at` of `total`. */
  onLeave: (at: number, total: number, leave: Leave) => void;
  /** 去看看 on page `at` of `total`. */
  onGo: (target: Target, at: number, total: number) => void;
  /** 完整更新说明. */
  onReleases: () => void;
}

function TargetPath({ target }: { target: Target }) {
  const t = useT();
  return (
    <span className="text-[12px] text-fg-subtle">
      {target.path.map((key) => t(key)).join(" › ")}
    </span>
  );
}

export function WhatsNewDialog({
  releases,
  title,
  earlier,
  current,
  start,
  againHint,
  onPage,
  onLeave,
  onGo,
  onReleases,
}: WhatsNewDialogProps) {
  const t = useT();
  const language = useLanguage();
  const entries = entriesOf(releases);
  const total = entries.length;
  const [at, setAt] = useState(() => Math.min(Math.max(start, 0), Math.max(total - 1, 0)));
  // Pages turned away from in this opening: the rail ticks them. Never written anywhere.
  const [seen, setSeen] = useState<ReadonlySet<number>>(() => new Set());
  const pane = useRef<HTMLElement>(null);
  const entry: Entry | undefined = entries[at];
  const last = at >= total - 1;
  const dense = releases.length > 1;

  const turn = (next: number) => {
    if (next < 0 || next >= total || next === at) return;
    setSeen((before) => new Set(before).add(at));
    setAt(next);
  };
  // ← and → anywhere in the dialog, the footer's buttons included; the newest of these is read.
  const latest = useRef({ at, turn, onPage });
  latest.current = { at, turn, onPage };
  useEffect(() => {
    latest.current.onPage?.(at);
    if (pane.current) pane.current.scrollTop = 0;
  }, [at]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
      event.preventDefault();
      const { at: now, turn: go } = latest.current;
      go(now + (event.key === "ArrowRight" ? 1 : -1));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  let index = 0;
  return (
    <Dialog
      open
      size="lg"
      title={title}
      aside={total > 0 ? `${at + 1} / ${total}` : undefined}
      closeLabel={t("common.close")}
      onClose={() => onLeave(at, total, "close")}
      dismissOnScrim
      footer={
        <>
          <div className="mr-auto flex min-w-0 items-center gap-3">
            <Button size="sm" variant="ghost" icon={ExternalLink} onClick={onReleases}>
              {t("whatsNew.releases")}
            </Button>
            {againHint && (
              <span className="truncate text-[11.5px] text-fg-subtle">{t("whatsNew.again")}</span>
            )}
          </div>
          <Button icon={ChevronLeft} disabled={at === 0} onClick={() => turn(at - 1)}>
            {t("whatsNew.previous")}
          </Button>
          <Button
            variant="primary"
            data-autofocus
            onClick={() => (last ? onLeave(at, total, "done") : turn(at + 1))}
          >
            {last ? t("whatsNew.done") : t("whatsNew.next")}
            {!last && <ChevronRight size={14} strokeWidth={2} aria-hidden />}
          </Button>
        </>
      }
    >
      <div className="grid min-h-0 flex-1 grid-cols-[220px_minmax(0,1fr)]">
        <nav
          aria-label={t("whatsNew.list")}
          className="flex min-h-0 flex-col gap-0.5 overflow-y-auto border-r border-border p-3"
        >
          {releases.map((release, group) => {
            const own = entries.filter((candidate) => candidate.release === release);
            return (
              <Fragment key={release.version}>
                {group > 0 && <div aria-hidden className={dense ? "h-1.5 shrink-0" : "h-2.5"} />}
                <p
                  className={cx(
                    "eyebrow flex shrink-0 justify-between px-2.5",
                    dense ? "pt-1 pb-0.5" : "pt-1.5 pb-1",
                  )}
                >
                  <span>{release.version}</span>
                  <span>
                    {release.version === current ? t("whatsNew.thisUpdate") : (release.date ?? "")}
                  </span>
                </p>
                {own.map((item) => {
                  const position = index++;
                  const on = position === at;
                  const Icon = item.kind === "highlight" ? item.highlight.icon : Sparkles;
                  // A page turned away from wears its ✓ in place of the 实验 Badge: the rail has no
                  // room for both beside a label.
                  const ticked = seen.has(position) && !on;
                  return (
                    <button
                      key={item.kind === "highlight" ? item.highlight.id : "more"}
                      type="button"
                      aria-current={on ? "step" : undefined}
                      onClick={() => turn(position)}
                      className={cx(
                        "flex shrink-0 items-center gap-2.5 rounded-6 px-2.5 text-left text-[13px] transition-colors duration-150",
                        dense ? "h-[30px]" : "h-9",
                        on
                          ? "bg-nav-active font-medium text-fg"
                          : "text-fg-muted hover:text-fg hover-wash",
                      )}
                    >
                      <Icon
                        size={15}
                        strokeWidth={2}
                        aria-hidden
                        className={cx("shrink-0", on ? "text-accent-text" : "text-fg-subtle")}
                      />
                      <span className="min-w-0 flex-1 truncate">
                        {item.kind === "highlight" ? t(item.highlight.rail) : t("whatsNew.more")}
                      </span>
                      {item.kind === "highlight" && item.highlight.experimental && !ticked && (
                        <Badge tone="warning" className="h-[18px]!">
                          {t("whatsNew.experimental")}
                        </Badge>
                      )}
                      {item.kind === "more" && !seen.has(position) && !on && (
                        <span className="mono text-[11px] text-fg-subtle">
                          {item.release.improvements.length}
                        </span>
                      )}
                      {ticked && (
                        <Check
                          size={14}
                          strokeWidth={2}
                          role="img"
                          aria-label={t("whatsNew.seen")}
                          className="shrink-0 text-fg-subtle"
                        />
                      )}
                    </button>
                  );
                })}
              </Fragment>
            );
          })}
          {earlier && (
            <p className="mt-auto shrink-0 px-2.5 pt-2 text-[11.5px] leading-4 text-fg-subtle">
              {t("whatsNew.earlier")}
            </p>
          )}
        </nav>
        <section
          ref={pane}
          aria-live="polite"
          className="flex min-h-0 min-w-0 flex-col overflow-y-auto px-6 py-5"
        >
          {entry?.kind === "highlight" && (
            <>
              <div className="aspect-[552/311] h-[311px] min-h-[180px] max-w-full self-center overflow-hidden rounded-10 bg-inset hairline">
                <img
                  src={imageOf(entry.highlight, language)}
                  alt={t(entry.highlight.title)}
                  width={552}
                  height={311}
                  className="block size-full object-contain"
                />
              </div>
              <div className="mt-4 flex flex-wrap items-center gap-2">
                <h3 className="text-[16px] font-semibold text-fg">{t(entry.highlight.title)}</h3>
                {entry.release.version !== releases[0]?.version ? (
                  <Badge>{entry.release.version}</Badge>
                ) : entry.highlight.experimental ? (
                  <Badge tone="warning">{t("whatsNew.experimental")}</Badge>
                ) : (
                  <Badge tone="accent">{t("whatsNew.new")}</Badge>
                )}
              </div>
              <p className="mt-1 text-[13px] leading-5 text-fg-muted">{t(entry.highlight.line)}</p>
              <div className="mt-3 flex flex-wrap items-center gap-2.5">
                <Button
                  size="sm"
                  variant="accent"
                  onClick={() => onGo(entry.highlight.target, at, total)}
                >
                  {t("whatsNew.go")}
                  <ArrowRight size={13} strokeWidth={2} aria-hidden />
                </Button>
                <TargetPath target={entry.highlight.target} />
              </div>
            </>
          )}
          {entry?.kind === "more" && (
            <>
              <h3 className="eyebrow mb-1">
                {t("whatsNew.moreOf", { version: entry.release.version })}
              </h3>
              <ul className="divide-y divide-border">
                {entry.release.improvements.map((improvement) => {
                  const Icon = improvement.icon;
                  return (
                    <li key={improvement.id} className="flex gap-3 py-3.5">
                      <Icon
                        size={16}
                        strokeWidth={2}
                        aria-hidden
                        className="mt-0.5 shrink-0 text-fg-subtle"
                      />
                      <div className="min-w-0">
                        <p className="text-[14px] font-medium text-fg">{t(improvement.title)}</p>
                        <p className="mt-0.5 text-[12.5px] leading-5 text-fg-muted">
                          {t(improvement.line)}
                        </p>
                        {improvement.target && (
                          <p className="mt-2 flex flex-wrap items-center gap-2.5">
                            <Button
                              size="sm"
                              onClick={() =>
                                improvement.target && onGo(improvement.target, at, total)
                              }
                            >
                              {t("whatsNew.go")}
                              <ArrowRight size={13} strokeWidth={2} aria-hidden />
                            </Button>
                            <TargetPath target={improvement.target} />
                          </p>
                        )}
                      </div>
                    </li>
                  );
                })}
              </ul>
              <p className="mt-auto pt-3 text-[12px] text-fg-subtle">{t("whatsNew.moreFoot")}</p>
            </>
          )}
        </section>
      </div>
    </Dialog>
  );
}
