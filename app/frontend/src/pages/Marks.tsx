// 玩家标记: every player the user marked, on a page of its own (the sidebar's last, Ctrl 8), with
// or without a client: the notes are a file on this PC. On the left the list, searched by name or
// note, filtered by mark with the counts, sorted, 50 a page, each player edited or deleted in place
// (a delete can be undone); a player added by Riot ID; every mark exported, imported or cleared.
// On the right the feature's settings, which live here alone (0.0.28's rule): the alert, the marks
// it covers, the enemies, and the marks in the client.
import {
  riotId,
  type NoteEntry,
  type NoteTag,
  type PlayerNote,
  type RiotId,
  type Settings,
} from "@winer/shared";
import {
  ArrowUpDown,
  Download,
  Ellipsis,
  Pen,
  Plus,
  Search,
  Trash2,
  TriangleAlert,
  Upload,
} from "lucide-react";
import { type ChangeEvent, type ReactNode, useMemo, useRef, useState } from "react";

import { MarkButton, MarkChip, MarkDot, NOTE_TAGS, NoteChip, NoteEditor } from "../game/notes";
import { ProfileIcon } from "../game/icons";
import { errorCode, errorMessage } from "../lib/backend";
import { cx } from "../lib/cx";
import { type Translate, useLanguage, useT } from "../lib/i18n";
import { useLive, useMarksChanged, useSettings, useStore } from "../lib/store";
import { useAsync } from "../lib/useAsync";
import { useShell } from "../shell/navigation";
import { fixLabel } from "../shell/noticeSource";
import {
  Button,
  Dialog,
  EmptyState,
  IconButton,
  Input,
  Pager,
  Panel,
  Popover,
  Row,
  Segmented,
  Skeleton,
  Toggle,
  toast,
} from "../ui";
import { PageBody } from "./common";
import { AttentionLine, PlaceLink, RelatedLine } from "./related";

/** Players on one page of the list. */
export const MARKS_PAGE = 50;

/** What the list shows: every mark, one of the five, or the notes of text alone. */
type Filter = "all" | NoteTag | "text";
type Sort = "recent" | "name";

function matches(entry: NoteEntry, filter: Filter): boolean {
  if (filter === "all") return true;
  if (filter === "text") return entry.note.tag === null;
  return entry.note.tag === filter;
}

/** The counts each filter shows, of the players the search leaves. */
function countsOf(entries: readonly NoteEntry[]): Record<Filter, number> {
  const counts: Record<Filter, number> = {
    all: entries.length,
    ace: 0,
    reliable: 0,
    weak: 0,
    toxic: 0,
    troll: 0,
    text: 0,
  };
  for (const { note } of entries) counts[note.tag ?? "text"] += 1;
  return counts;
}

/** `大神 12 · 靠谱 31 · … · 只有备注 11`, the kinds with none left out. */
function countsLine(counts: Record<Filter, number>, t: Translate): string {
  return [...NOTE_TAGS, "text" as const]
    .filter((kind) => counts[kind] > 0)
    .map(
      (kind) => `${t(kind === "text" ? "marks.filter.text" : `note.tag.${kind}`)} ${counts[kind]}`,
    )
    .join(" · ");
}

/** An export's file name: the day it was made. */
function exportStem(now = new Date()): string {
  const day = [now.getFullYear(), now.getMonth() + 1, now.getDate()]
    .map((part) => String(part).padStart(2, "0"))
    .join("-");
  return `winer-player-marks-${day}`;
}

/** A warning line in the list's head: a full store, a file set aside or one that cannot be read. */
function Warning({ children }: { children: ReactNode }) {
  return (
    <p
      role="status"
      className="mb-2 flex items-start gap-1.5 rounded-6 bg-warning-soft px-2.5 py-2 text-[12px] leading-[17px] text-warning"
    >
      <TriangleAlert size={13} strokeWidth={2} aria-hidden className="mt-0.5 shrink-0" />
      <span>{children}</span>
    </p>
  );
}

/** The marks' export, from the 更多 menu and from the clear dialog's 先导出. */
function useExport() {
  const t = useT();
  const store = useStore();
  const [busy, setBusy] = useState(false);
  const run = async (): Promise<boolean> => {
    setBusy(true);
    try {
      const done = await store.backend.call("export_player_notes", { stem: exportStem() });
      toast(t("marks.exportHint"), "ok", {
        title: t("marks.exported", { n: done.count, file: done.file }),
        wide: true,
      });
      return true;
    } catch (error) {
      toast(errorMessage(error), "danger");
      return false;
    } finally {
      setBusy(false);
    }
  };
  return { run, busy };
}

/** 清空全部: the counts, that it cannot be undone, and an export first. */
function ClearDialog({
  open,
  counts,
  onClose,
}: {
  open: boolean;
  counts: Record<Filter, number>;
  onClose: () => void;
}) {
  const t = useT();
  const store = useStore();
  const exporting = useExport();
  const [busy, setBusy] = useState(false);
  const clear = async () => {
    setBusy(true);
    try {
      const cleared = await store.backend.call("clear_player_notes");
      store.marksChanged.update((count) => count + 1);
      toast(t("marks.cleared", { n: cleared }), "ok");
      onClose();
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={t("marks.clearTitle", { n: counts.all })}
      closeLabel={t("common.close")}
      footer={
        <>
          <Button size="sm" variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
          <Button
            size="sm"
            icon={Download}
            loading={exporting.busy}
            disabled={busy}
            onClick={() => void exporting.run()}
          >
            {t("marks.clearExport")}
          </Button>
          <Button
            size="sm"
            variant="danger"
            icon={Trash2}
            loading={busy}
            disabled={exporting.busy}
            onClick={() => void clear()}
          >
            {t("marks.clearConfirm")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-1.5 px-5 py-4 text-[13px] leading-[21px] text-fg-muted">
        <p>{countsLine(counts, t)}</p>
        <p>{t("marks.clearBody")}</p>
      </div>
    </Dialog>
  );
}

/** A player found to add: who, and the mark they have now (`null` for none). */
interface Candidate {
  puuid: string;
  name: RiotId | null;
  iconId: number;
  detail: string;
  note: PlayerNote | null;
}

/** 添加: a player by Riot ID, as the History page finds them (the connected client, every region
 *  holding the account), or with no client among the players this PC kept; then the editor, the
 *  player's own mark in it when they have one (one record a player, never two). */
function AddDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const t = useT();
  const store = useStore();
  const connected = useLive((snapshot) => snapshot.connection.status === "connected");
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [found, setFound] = useState<Candidate | null>(null);
  const close = () => {
    setQuery("");
    setProblem(null);
    setFound(null);
    onClose();
  };
  const find = async () => {
    const wanted = query.trim();
    const at = wanted.lastIndexOf("#");
    if (at <= 0 || at === wanted.length - 1) {
      setProblem(t("marks.needTag"));
      return;
    }
    setBusy(true);
    setProblem(null);
    setFound(null);
    try {
      const player = connected
        ? await store.backend.call("find_player", { riotId: wanted })
        : await store.backend.call("find_stored_player", { riotId: wanted });
      const note = await store.backend.call("get_player_note", { puuid: player.puuid });
      const detail =
        "level" in player
          ? player.region
            ? t("marks.foundElsewhere", { level: player.level, region: player.region })
            : t("marks.found", { level: player.level })
          : t("history.storedPlayers");
      setFound({ puuid: player.puuid, name: player.name, iconId: player.iconId, detail, note });
    } catch (error) {
      setProblem(
        errorCode(error) === "notFound" || !connected ? t("marks.notFound") : errorMessage(error),
      );
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog open={open} onClose={close} title={t("marks.addTitle")} closeLabel={t("common.close")}>
      <div className="flex flex-col gap-2.5 px-5 py-4">
        <form
          role="search"
          className="flex items-center gap-1.5"
          onSubmit={(event) => {
            event.preventDefault();
            void find();
          }}
        >
          <Input
            icon={Search}
            data-autofocus
            value={query}
            invalid={problem !== null}
            onChange={(event) => {
              setQuery(event.target.value);
              setProblem(null);
            }}
            placeholder={t("marks.addInput")}
            aria-label={t("marks.addInput")}
            className="flex-1"
          />
          <Button size="sm" type="submit" loading={busy}>
            {t("marks.find")}
          </Button>
        </form>
        {problem && <p className="text-[12px] text-danger">{problem}</p>}
        {!connected && (
          <p className="flex items-start gap-1.5 rounded-6 bg-warning-soft px-2.5 py-2 text-[12px] leading-[17px] text-warning">
            <TriangleAlert size={13} strokeWidth={2} aria-hidden className="mt-0.5 shrink-0" />
            <span>{t("marks.offline")}</span>
          </p>
        )}
        {found && (
          <>
            <div className="flex items-center gap-2.5 rounded-6 bg-inset p-2.5 hairline">
              <ProfileIcon id={found.iconId} size={36} />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="truncate text-[13px] font-medium text-fg">
                  {riotId(found.name) || t("note.unknown")}
                </span>
                <span className="text-[11.5px] text-fg-subtle">
                  {found.note ? t("marks.already") : found.detail}
                </span>
              </span>
              {found.note && <NoteChip note={found.note} />}
            </div>
            {found.note && <p className="text-[11.5px] text-fg-subtle">{t("marks.alreadyHint")}</p>}
            <div className="-mx-2.5">
              <NoteEditor key={found.puuid} puuid={found.puuid} name={found.name} onDone={close} />
            </div>
          </>
        )}
      </div>
    </Dialog>
  );
}

/** 更多: export, import, clear. */
function MoreMenu({
  empty,
  onImport,
  onClear,
}: {
  empty: boolean;
  onImport: () => void;
  onClear: () => void;
}) {
  const t = useT();
  const exporting = useExport();
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  const item =
    "flex h-8 w-full items-center gap-2 rounded-6 px-2 text-left text-[12.5px] text-fg hover-wash disabled:opacity-50";
  return (
    <div ref={anchor}>
      <IconButton
        icon={Ellipsis}
        label={t("marks.more")}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((value) => !value)}
      />
      <Popover
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
        placement="bottom-end"
        className="w-[200px] p-1.5"
        label={t("marks.more")}
      >
        <div role="menu" aria-label={t("marks.more")} className="flex flex-col">
          <button
            type="button"
            role="menuitem"
            disabled={empty || exporting.busy}
            onClick={() => {
              setOpen(false);
              void exporting.run();
            }}
            className={item}
          >
            <Download size={14} strokeWidth={2} aria-hidden />
            {t("marks.export")}
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setOpen(false);
              onImport();
            }}
            className={item}
          >
            <Upload size={14} strokeWidth={2} aria-hidden />
            {t("marks.import")}
          </button>
          <hr className="my-1 border-0 border-t border-border" />
          <button
            type="button"
            role="menuitem"
            disabled={empty}
            onClick={() => {
              setOpen(false);
              onClear();
            }}
            className={cx(item, "text-danger")}
          >
            <Trash2 size={14} strokeWidth={2} aria-hidden />
            {t("marks.clear")}
          </button>
        </div>
      </Popover>
    </div>
  );
}

/** One marked player: the name (their history), the mark, the note, the day, edit and delete. */
function MarkRow({ entry, onDelete }: { entry: NoteEntry; onDelete: (entry: NoteEntry) => void }) {
  const t = useT();
  const language = useLanguage();
  const { navigate } = useShell();
  const { puuid, note } = entry;
  const name = riotId(note.name);
  const day = new Intl.DateTimeFormat(language, { month: "2-digit", day: "2-digit" });
  const full = new Intl.DateTimeFormat(language, { dateStyle: "medium", timeStyle: "short" });
  // A time no date can show (a file edited by hand) leaves a dash rather than the page crashed.
  const updated = new Date(note.updatedAt);
  const dated = !Number.isNaN(updated.getTime());
  return (
    <li className="group grid h-[42px] min-w-0 grid-cols-[minmax(0,190px)_92px_minmax(0,1fr)_44px_56px] items-center gap-2.5 border-b border-border text-[12.5px] last:border-b-0">
      <button
        type="button"
        onClick={() => navigate({ page: "history", puuid })}
        aria-label={t("live.openHistory", { name: name || t("note.unknown") })}
        className={cx(
          "min-w-0 truncate rounded-4 text-left hover:underline",
          name ? "font-medium text-fg" : "text-fg-muted",
        )}
      >
        {note.name ? (
          <>
            {note.name.gameName}
            <span className="mono text-[11px] font-normal text-fg-subtle">
              #{note.name.tagLine}
            </span>
          </>
        ) : (
          t("note.unknown")
        )}
      </button>
      {/* A grid cell of its own, so the chip keeps its width. */}
      <span className="flex min-w-0">
        <MarkChip tag={note.tag} />
      </span>
      <span
        title={note.text || undefined}
        className={cx("min-w-0 truncate", note.text ? "text-fg-muted" : "text-fg-subtle")}
      >
        {note.text || "—"}
      </span>
      <span
        className="mono text-right text-[11px] text-fg-subtle"
        title={dated ? t("marks.updated", { date: full.format(updated) }) : undefined}
      >
        {dated ? day.format(updated) : "—"}
      </span>
      {/* Drawn always, shown while the pointer or the focus is on the row. */}
      <span className="flex justify-end opacity-0 transition-opacity duration-150 group-focus-within:opacity-100 group-hover:opacity-100">
        <MarkButton puuid={puuid} name={note.name} note={note} icon={Pen} placement="bottom-end" />
        <IconButton
          icon={Trash2}
          tone="danger"
          label={t("note.deleteOf", { name: name || t("note.unknown") })}
          onClick={() => onDelete(entry)}
        />
      </span>
    </li>
  );
}

function MarksList() {
  const t = useT();
  const store = useStore();
  const changed = useMarksChanged();
  const list = useAsync(() => store.backend.call("list_player_notes"), [changed]);
  const status = useAsync(() => store.backend.call("get_player_notes_status"), [changed]);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [sort, setSort] = useState<Sort>("recent");
  const [page, setPage] = useState(1);
  const [adding, setAdding] = useState(false);
  const [clearing, setClearing] = useState(false);
  const file = useRef<HTMLInputElement>(null);
  const all = useMemo(() => list.data ?? [], [list.data]);
  const needle = query.trim().toLowerCase();
  const searched = useMemo(
    () =>
      needle
        ? all.filter(
            ({ note }) =>
              riotId(note.name).toLowerCase().includes(needle) ||
              note.text.toLowerCase().includes(needle),
          )
        : all,
    [all, needle],
  );
  const counts = countsOf(searched);
  const shown = useMemo(() => {
    const kept = searched.filter((entry) => matches(entry, filter));
    if (sort === "recent") return kept;
    // Names first, by name; the unknown ones after, newest first as they came.
    return [...kept].sort((a, b) => {
      const [one, other] = [riotId(a.note.name), riotId(b.note.name)];
      if (!one || !other) return Number(!one) - Number(!other);
      return one.localeCompare(other);
    });
  }, [searched, filter, sort]);
  const pages = Math.max(1, Math.ceil(shown.length / MARKS_PAGE));
  const current = Math.min(page, pages);
  const rows = shown.slice((current - 1) * MARKS_PAGE, current * MARKS_PAGE);
  const limit = status.data?.limit ?? 5000;
  const full = all.length >= limit;
  const changedMarks = () => store.marksChanged.update((count) => count + 1);

  const remove = async (entry: NoteEntry) => {
    const name = riotId(entry.note.name) || t("note.unknown");
    try {
      await store.backend.call("delete_player_note", { puuid: entry.puuid });
      changedMarks();
      toast(t("note.deletedOf", { name }), "ok", {
        actions: [
          {
            label: t("note.undo"),
            variant: "ghost",
            onClick: () =>
              void store.backend
                .call("set_player_note", {
                  puuid: entry.puuid,
                  tag: entry.note.tag,
                  text: entry.note.text,
                  name: entry.note.name,
                })
                .then(() => {
                  changedMarks();
                  toast(t("note.restored", { name }), "ok");
                })
                .catch((error: unknown) => toast(errorMessage(error), "danger")),
          },
        ],
      });
    } catch (error) {
      toast(errorMessage(error), "danger");
    }
  };

  const pick = async (event: ChangeEvent<HTMLInputElement>) => {
    const chosen = event.target.files?.[0];
    // The same file picked again is a new pick.
    event.target.value = "";
    if (!chosen) return;
    try {
      const text = await chosen.text();
      const done = await store.backend.call("import_player_notes", { text });
      changedMarks();
      const n = done.added + done.updated + done.skipped;
      const extra = [
        done.invalid > 0 && t("marks.importedInvalid", { n: done.invalid }),
        done.full > 0 && t("marks.importedFull", { n: done.full, limit }),
      ].filter(Boolean);
      toast([t("marks.imported", { n, ...done }), ...extra].join(t("active.listSep")), "ok");
    } catch (error) {
      toast(errorCode(error) === "invalid" ? t("marks.notMarks") : errorMessage(error), "danger");
    }
  };

  const filters: { value: Filter; label: ReactNode }[] = [
    { value: "all", label: t("marks.filter.all") },
    ...NOTE_TAGS.map((tag) => ({
      value: tag,
      label: (
        <>
          <MarkDot tag={tag} />
          {t(`note.tag.${tag}`)}
        </>
      ),
    })),
    { value: "text", label: t("marks.filter.text") },
  ];

  return (
    <Panel
      eyebrow={t("marks.list")}
      title={list.data ? t("marks.count", { n: all.length }) : undefined}
      className="col-span-12 @[880px]:col-span-8"
      data-spot="marks.list"
      right={
        <>
          <span className="flex items-center gap-1 text-fg-subtle">
            <ArrowUpDown size={13} strokeWidth={2} aria-hidden />
            <Segmented<Sort>
              size="sm"
              label={t("marks.sort")}
              value={sort}
              options={[
                { value: "recent", label: t("marks.sort.recent") },
                { value: "name", label: t("marks.sort.name") },
              ]}
              onChange={setSort}
            />
          </span>
          <Input
            icon={Search}
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setPage(1);
            }}
            placeholder={t("marks.search")}
            aria-label={t("marks.search")}
            className="w-[190px]"
          />
          <Button
            size="sm"
            variant="accent"
            icon={Plus}
            disabled={full || status.data?.unreadable}
            title={full ? t("marks.full", { n: limit }) : undefined}
            onClick={() => setAdding(true)}
          >
            {t("marks.add")}
          </Button>
          <MoreMenu
            empty={all.length === 0}
            onImport={() => file.current?.click()}
            onClear={() => setClearing(true)}
          />
          <input
            ref={file}
            type="file"
            accept=".json,application/json"
            className="hidden"
            aria-label={t("marks.import")}
            onChange={(event) => void pick(event)}
          />
        </>
      }
    >
      {status.data?.unreadable && <Warning>{t("marks.unreadable")}</Warning>}
      {status.data?.movedAside && <Warning>{t("marks.movedAside")}</Warning>}
      {full && <Warning>{t("marks.full", { n: limit })}</Warning>}
      <div
        role="group"
        aria-label={t("marks.filter")}
        className="mb-2 flex flex-wrap items-center gap-1.5"
      >
        {filters.map(({ value, label }) => (
          <button
            key={value}
            type="button"
            aria-pressed={filter === value}
            onClick={() => {
              setFilter(value);
              setPage(1);
            }}
            className={cx(
              "inline-flex h-[26px] items-center gap-1.5 rounded-pill px-2.5 text-[12px] whitespace-nowrap transition-colors duration-150",
              filter === value
                ? "bg-accent-soft font-medium text-accent-text"
                : "text-fg-muted hairline hover:text-fg hover-wash",
            )}
          >
            {label}
            <span className="mono text-[11px] opacity-75">{counts[value]}</span>
          </button>
        ))}
      </div>
      {list.data === undefined ? (
        <div className="flex flex-col gap-2 py-1">
          {[0, 1, 2, 3].map((key) => (
            <Skeleton key={key} className="h-8 w-full" />
          ))}
        </div>
      ) : all.length === 0 ? (
        <EmptyState compact title={t("marks.empty")} />
      ) : rows.length === 0 ? (
        <EmptyState compact title={t("marks.noMatch")} />
      ) : (
        <ul aria-label={t("marks.list")} className="flex flex-col">
          {rows.map((entry) => (
            <MarkRow key={entry.puuid} entry={entry} onDelete={(it) => void remove(it)} />
          ))}
        </ul>
      )}
      <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
        <span className="text-[11.5px] text-fg-subtle">
          {t("marks.footer", { limit, text: status.data?.textLimit ?? 200 })}
        </span>
        {pages > 1 && (
          <Pager
            page={current}
            known={pages}
            more={false}
            onPage={setPage}
            labels={{
              nav: t("marks.pages"),
              previous: t("history.previous"),
              next: t("history.next"),
              page: (n) => t("history.page", { n }),
            }}
          />
        )}
      </div>
      <AddDialog open={adding} onClose={() => setAdding(false)} />
      <ClearDialog open={clearing} counts={countsOf(all)} onClose={() => setClearing(false)} />
    </Panel>
  );
}

/** Where the marks in the client go missing: 客户端增强 off, or both of the panels they show in. */
function ClientMissing({ settings }: { settings: Settings }) {
  const t = useT();
  const plugin = settings.plugin;
  if (!settings.marks.highlight) return null;
  const [text, target] = !plugin.auto
    ? (["marks.highlightOff", "plugin.auto"] as const)
    : !plugin.teamPanel && !plugin.lobbyPanel
      ? (["marks.highlightPanels", "plugin.teamPanel"] as const)
      : [null, null];
  if (!text) return null;
  return (
    <span
      data-attention="marks.highlight"
      className="mt-1 flex flex-wrap items-start gap-x-1.5 gap-y-1 text-[12px] leading-4 text-warning"
    >
      <TriangleAlert size={12} strokeWidth={2} aria-hidden className="mt-0.5 shrink-0" />
      <span>{t(text)}</span>
      <PlaceLink target={target} label={fixLabel({ kind: "setting", target, verb: "open" }, t)} />
    </span>
  );
}

/** The feature's settings, all of them: they live here alone. */
function AlertPanel() {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const marks = settings.marks;
  const save = (change: (marks: Settings["marks"]) => Settings["marks"]) =>
    void store
      .updateSettings((value) => ({ ...value, marks: change(value.marks) }))
      .catch((error: unknown) => toast(errorMessage(error), "danger"));
  // With the alert off its options wait, dimmed, and keep their place.
  const waiting = !marks.alert && "opacity-50";
  return (
    <Panel eyebrow={t("marks.alertSection")} className="col-span-12 @[880px]:col-span-4">
      <Row
        setting="marks.alert"
        label={t("marks.alert")}
        help={
          <>
            {t("marks.alertHint")}
            <AttentionLine id="marks.alert" />
          </>
        }
      >
        <Toggle
          checked={marks.alert}
          onChange={(alert) => save((value) => ({ ...value, alert }))}
          label={t("marks.alert")}
        />
      </Row>
      <div
        data-setting="marks.alertTags"
        data-spot-row=""
        role="group"
        aria-label={t("marks.alertTags")}
        className={cx("border-b border-border py-3", waiting)}
      >
        <span className="block text-[14px] font-medium text-fg">{t("marks.alertTags")}</span>
        <span className="mt-2 flex flex-wrap gap-1.5">
          {NOTE_TAGS.map((tag) => {
            const on = marks.alertTags[tag];
            return (
              <button
                key={tag}
                type="button"
                aria-pressed={on}
                onClick={() =>
                  save((value) => ({
                    ...value,
                    alertTags: { ...value.alertTags, [tag]: !on },
                  }))
                }
                className={cx(
                  "inline-flex h-[26px] items-center rounded-pill px-2.5 text-[12px] whitespace-nowrap transition-colors duration-150",
                  on
                    ? "bg-accent-soft font-medium text-accent-text"
                    : "text-fg-muted hairline hover:text-fg hover-wash",
                )}
              >
                {t(`note.tag.${tag}`)}
              </button>
            );
          })}
        </span>
        <p className="mt-1.5 text-[12px] leading-4 text-fg-muted">{t("marks.alertTagsHint")}</p>
        <AttentionLine id="marks.alertTags" />
      </div>
      <Row
        setting="marks.enemies"
        label={t("marks.enemies")}
        help={t("marks.enemiesHint")}
        className={waiting || undefined}
      >
        <Toggle
          checked={marks.enemies}
          onChange={(enemies) => save((value) => ({ ...value, enemies }))}
          label={t("marks.enemies")}
        />
      </Row>
      <Row
        setting="marks.highlight"
        label={t("marks.highlight")}
        help={
          <>
            {t("marks.highlightHint")}
            <ClientMissing settings={settings} />
          </>
        }
      >
        <Toggle
          checked={marks.highlight}
          onChange={(highlight) => save((value) => ({ ...value, highlight }))}
          label={t("marks.highlight")}
        />
      </Row>
      <RelatedLine lead="marks.related" target="plugin.teamPanel" className="mt-3" />
    </Panel>
  );
}

/** 玩家标记: outside the connection check, as the notes are this PC's. */
export function MarksPage() {
  return (
    <PageBody className="grid grid-cols-12 items-start gap-3">
      <MarksList />
      <AlertPanel />
    </PageBody>
  );
}
