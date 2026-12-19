// 玩家标记: the user's marks on other players. The chip that marks a player wherever they appear,
// the stripe of a marked row, the editor, and the button that opens it beside a player (the History
// page's strip, a scoreboard's line, a Live board's seat, a lobby member). Marks stay on this PC
// and never go into a chat message, a share card or the statistics.
import { riotId, type NoteTag, type PlayerNote, type RiotId } from "@winer/shared";
import {
  Bookmark,
  BookmarkPlus,
  Crown,
  type LucideIcon,
  MessageCircleWarning,
  StickyNote,
  ThumbsUp,
  Trash2,
  TrendingDown,
  VenetianMask,
} from "lucide-react";
import { useId, useMemo, useRef, useState } from "react";

import { errorMessage } from "../lib/backend";
import { cx } from "../lib/cx";
import { useT } from "../lib/i18n";
import { useMarksChanged, useStore } from "../lib/store";
import { useAsync } from "../lib/useAsync";
import { Button, IconButton, type Placement, Popover, Segmented, Skeleton, toast } from "../ui";

/** Characters in a note at most, as the core counts them (`notes::MAX_TEXT`). */
export const NOTE_LIMIT = 200;

/** The five marks, single choice, in the order the editor and the filters list them. 带不动 keeps
 *  the value 坑 was stored under (`weak`). */
export const NOTE_TAGS: readonly NoteTag[] = ["ace", "reliable", "weak", "toxic", "troll"];

/** Each mark's look (DESIGN.md › Player marks): 大神 filled green, 靠谱 a soft green, 带不动 amber,
 *  喷子 and 演员 red; a note of text alone neutral. Never the brand gold (the MVP's) nor blue (a
 *  side's). */
const LOOK: Record<NoteTag | "plain", string> = {
  ace: "bg-ok font-semibold text-canvas",
  reliable: "bg-ok-soft text-ok-text",
  weak: "bg-warning-soft text-warning",
  toxic: "bg-danger-soft text-danger",
  troll: "bg-danger-soft text-danger",
  plain: "bg-inset text-fg-muted hairline",
};

const ICON: Record<NoteTag | "plain", LucideIcon> = {
  ace: Crown,
  reliable: ThumbsUp,
  weak: TrendingDown,
  toxic: MessageCircleWarning,
  troll: VenetianMask,
  plain: StickyNote,
};

/** The 3px bar a marked player's row has at its start, in the mark's colour. */
const STRIPE: Record<NoteTag, string> = {
  ace: "shadow-[inset_3px_0_0_0_var(--ok)]",
  reliable: "shadow-[inset_3px_0_0_0_var(--ok-text)]",
  weak: "shadow-[inset_3px_0_0_0_var(--warning)]",
  toxic: "shadow-[inset_3px_0_0_0_var(--danger)]",
  troll: "shadow-[inset_3px_0_0_0_var(--danger)]",
};

const DOT: Record<NoteTag, string> = {
  ace: "bg-ok",
  reliable: "bg-ok-text opacity-60",
  weak: "bg-warning",
  toxic: "bg-danger",
  troll: "bg-danger",
};

/** A mark's colour as a 7px square, before its name where a chip would be too much (the filters). */
export function MarkDot({ tag }: { tag: NoteTag }) {
  return <span aria-hidden className={cx("size-[7px] shrink-0 rounded-[2px]", DOT[tag])} />;
}

/** The stripe of a row whose player has `tag`; none for no mark. */
export function markStripe(tag: NoteTag | null | undefined): string | undefined {
  return tag ? STRIPE[tag] : undefined;
}

/** A mark as a chip, its icon before its name, outside a note's own chip (the filters, the
 *  banner). */
export function MarkChip({ tag, title }: { tag: NoteTag | null; title?: string }) {
  const t = useT();
  const look = tag ?? "plain";
  const Icon = ICON[look];
  return (
    <span
      data-mark={look}
      title={title}
      className={cx(
        "inline-flex h-5 shrink-0 items-center gap-[3px] rounded-4 px-1.5 text-[11px] leading-none font-medium whitespace-nowrap",
        LOOK[look],
      )}
    >
      <Icon size={11} strokeWidth={2} aria-hidden />
      {tag ? t(`note.tag.${tag}`) : t("note.chip")}
    </span>
  );
}

/** `♛ 大神`: the mark, or 备注 for a note of text only, with the text on hover. */
export function NoteChip({ note }: { note: PlayerNote }) {
  const t = useT();
  const label = note.tag ? t(`note.tag.${note.tag}`) : t("note.chip");
  return <MarkChip tag={note.tag} title={note.text || label} />;
}

/** The mark on one player: a mark, a line of text, save and delete. `onDone` follows a save or a
 *  delete (a popover closes). */
export function NoteEditor({
  puuid,
  name,
  onDone,
}: {
  puuid: string;
  name: RiotId | null;
  onDone?: () => void;
}) {
  const t = useT();
  const store = useStore();
  const field = useId();
  const saved = useAsync(() => store.backend.call("get_player_note", { puuid }), [puuid]);
  const [tag, setTag] = useState<NoteTag | null>(null);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  // Filled from the saved note in the render it arrives in: through an effect, the form would show
  // one frame with no mark chosen first.
  const [filledFrom, setFilledFrom] = useState(saved.data);
  if (saved.data !== filledFrom) {
    setFilledFrom(saved.data);
    setTag(saved.data?.tag ?? null);
    setText(saved.data?.text ?? "");
  }
  const length = Array.from(text.trim()).length;
  const changed = tag !== (saved.data?.tag ?? null) || text.trim() !== (saved.data?.text ?? "");
  const changedMarks = () => store.marksChanged.update((count) => count + 1);

  const save = async () => {
    setBusy(true);
    try {
      const note = await store.backend.call("set_player_note", { puuid, tag, text, name });
      saved.reload();
      changedMarks();
      toast(note ? t("note.saved") : t("note.removed"), "ok");
      onDone?.();
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      setBusy(false);
    }
  };
  const remove = async () => {
    setBusy(true);
    try {
      await store.backend.call("delete_player_note", { puuid });
      saved.reload();
      changedMarks();
      toast(t("note.removed"), "ok");
      onDone?.();
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      setBusy(false);
    }
  };

  // The form waits for the saved note: one arriving late would overwrite what the user typed.
  if (saved.data === undefined && !saved.error) {
    return (
      <div className="p-2.5">
        <Skeleton className="h-[120px] w-full" />
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-2.5 p-2.5">
      <div className="flex min-w-0 items-center justify-between gap-2">
        <h2 className="eyebrow">{t("note.title")}</h2>
        {name && <span className="truncate text-[11.5px] text-fg-subtle">{riotId(name)}</span>}
      </div>
      <Segmented<NoteTag | "none">
        size="sm"
        label={t("note.tag")}
        value={tag ?? "none"}
        options={[
          { value: "none", label: t("note.tag.none") },
          ...NOTE_TAGS.map((value) => ({ value, label: t(`note.tag.${value}`) })),
        ]}
        onChange={(value) => setTag(value === "none" ? null : value)}
      />
      <label htmlFor={field} className="sr-only">
        {t("note.text")}
      </label>
      <textarea
        id={field}
        value={text}
        rows={2}
        maxLength={NOTE_LIMIT * 2}
        placeholder={t("note.placeholder")}
        aria-invalid={length > NOTE_LIMIT || undefined}
        onChange={(event) => setText(event.target.value)}
        className="w-full resize-y rounded-6 bg-surface px-2.5 py-2 text-[13px] leading-5 text-fg outline-none hairline placeholder:text-fg-subtle hover:border-border-strong focus:border-accent"
      />
      <div className="flex items-center justify-between gap-2">
        <span className="max-w-[180px] text-[11px] leading-[15px] text-fg-subtle">
          {t("note.privacy")}
        </span>
        <span className="flex shrink-0 items-center gap-1.5">
          <span
            className={
              length > NOTE_LIMIT
                ? "mono text-[11px] text-danger"
                : "mono text-[11px] text-fg-subtle"
            }
          >
            {length}/{NOTE_LIMIT}
          </span>
          {saved.data && (
            <Button
              size="sm"
              variant="ghost"
              icon={Trash2}
              disabled={busy}
              onClick={() => void remove()}
            >
              {t("note.delete")}
            </Button>
          )}
          <Button
            size="sm"
            variant="accent"
            loading={busy}
            disabled={!changed || length > NOTE_LIMIT}
            onClick={() => void save()}
          >
            {t("note.save")}
          </Button>
        </span>
      </div>
    </div>
  );
}

/** Every mark, by player, read again as the window changes them: for what shows players without
 *  their marks (a scoreboard). `null` until read. */
export function useMarkMap(): ReadonlyMap<string, PlayerNote> | null {
  const store = useStore();
  const changed = useMarksChanged();
  const list = useAsync(() => store.backend.call("list_player_notes"), [changed]);
  return useMemo(
    () => (list.data ? new Map(list.data.map((entry) => [entry.puuid, entry.note])) : null),
    [list.data],
  );
}

/**
 * The way to a player's mark beside them, the editor in a popover. `chip` (the History page's
 * strip): the mark's chip, or a bookmark while there is none. `inline` (a scoreboard's line,
 * after the name): the same, each named for the player. `icon` (a board's line): a bookmark, lit
 * while the player has a mark. `note` is the mark the view already has; without it (`undefined`)
 * the button reads it, again as marks change.
 */
export function MarkButton({
  puuid,
  name,
  note,
  look = "icon",
  placement = "bottom-end",
  size = 28,
  icon,
  className,
}: {
  puuid: string;
  name: RiotId | null;
  note?: PlayerNote | null;
  look?: "chip" | "inline" | "icon";
  placement?: Placement;
  size?: 24 | 28;
  /** In place of the bookmark, unlit (the 玩家标记 page's pen). */
  icon?: LucideIcon;
  className?: string;
}) {
  const t = useT();
  const store = useStore();
  const anchor = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const changed = useMarksChanged();
  // Read only where the view brings none.
  const read = useAsync<PlayerNote | null>(
    () => store.backend.call("get_player_note", { puuid }),
    [puuid, changed],
    note === undefined,
  );
  const current = note === undefined ? (read.data ?? null) : note;
  const who = riotId(name) || t("note.unknown");
  const label = current ? t("note.editOf", { name: who }) : t("note.markOf", { name: who });
  const toggle = () => setOpen((value) => !value);
  return (
    <div ref={anchor} className={cx("flex", className)}>
      {look !== "icon" && current ? (
        <button
          type="button"
          aria-label={look === "chip" ? t("note.title") : label}
          aria-haspopup="dialog"
          aria-expanded={open}
          title={current.text || undefined}
          onClick={toggle}
          className="flex h-7 items-center rounded-6 px-0.5 hover-wash"
        >
          <NoteChip note={current} />
        </button>
      ) : (
        <IconButton
          icon={icon ?? (current ? Bookmark : BookmarkPlus)}
          label={look === "chip" ? t("note.title") : label}
          size={size}
          aria-haspopup="dialog"
          aria-expanded={open}
          data-marked={current ? "" : undefined}
          onClick={toggle}
          className={cx(
            current && !icon && "bg-accent-soft text-accent-text hover:text-accent-text",
          )}
        />
      )}
      <Popover
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
        placement={placement}
        className="w-[380px]"
        label={t("note.title")}
        focus
      >
        <NoteEditor puuid={puuid} name={name} onDone={() => setOpen(false)} />
      </Popover>
    </div>
  );
}
