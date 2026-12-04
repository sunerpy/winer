// 设置 › 我的方案: every setup of the user's own (loadout-presets.json), by champion, mode and lane,
// with its runes, summoner spells, items and when it was saved. Each one can be deleted, copied to
// another mode or lane, given two other summoner spells, or taken from the client again while
// champ select has its champion in hand in a game of its mode. The runes themselves are edited in
// the client: winer has no rune editor.
import type { Mode, Position, PresetKey, SavedSetup, Setup, SetupUpdate } from "@winer/shared";
import { positionLabel, relativeTime } from "@winer/shared";
import { Bookmark, Copy, Pencil, RefreshCw, Trash2 } from "lucide-react";
import { type ReactNode, useEffect, useId, useMemo, useRef, useState } from "react";

import { AssetIcon, ChampionIcon } from "../../game/icons";
import { errorCode, errorMessage } from "../../lib/backend";
import { type Translate, useLanguage, useT } from "../../lib/i18n";
import { APPLICABLE, MODE_LABEL, MODES } from "../../lib/modes";
import { useCatalog, useLive, useSettings, useStore } from "../../lib/store";
import { useAsync } from "../../lib/useAsync";
import { Button, EmptyState, ErrorNote, Row, Segmented, Skeleton, Toggle, toast } from "../../ui";
import { LANES, isRift, listParts, setupItems } from "../live/builds";
import { backupTime } from "../tools/profile";

/** Where a setup lives, as the core keys it (`loadout::preset_key`). */
function keyOf({ championId, mode, lane }: PresetKey): string {
  return isRift(mode) && lane ? `${championId}:${mode}:${lane}` : `${championId}:${mode}`;
}

/** The kinds of game a setup can be kept for: the rule's (no Arena). */
const SETUP_MODES: readonly Mode[] = APPLICABLE.loadout;

/** This section's tab in the settings dialog (`SettingsDialog`'s `settings-tab-{id}`). */
const SECTION_TAB = "settings-tab-setups";

/** Whether a setup's items go up in a game of `mode`: where its shop has a map for an item set, as
 *  the core's `loadout::has_item_sets` (the item-set rule's modes; not the other modes). */
function takesItems(mode: Mode): boolean {
  return APPLICABLE.itemSets.includes(mode);
}

/** What 从当前更新 takes in a game of `mode`: no runes in Hextech ARAM, which has no rune page, and
 *  items only where an item set is written. */
function updateHint(mode: Mode, t: Translate): string {
  const what = listParts(mode === "hextech" ? ["spells"] : ["runes", "spells"], t);
  return t("setups.updateHint", { what }) + (takesItems(mode) ? t("setups.updateHintItems") : "");
}

/** What 从当前更新 says it did: what went in from the client, the saved runes kept where no full
 *  page was read, and where the items come from in a mode that keeps them. */
function updatedText(update: SetupUpdate, mode: Mode, t: Translate): string {
  const parts: ("runes" | "spells")[] = [];
  if (update.runes) parts.push("runes");
  if (update.spells) parts.push("spells");
  let text =
    parts.length > 0
      ? t("setups.updated", { what: listParts(parts, t) })
      : t("setups.updatedNothing");
  if (!update.runes && mode !== "hextech") text += t("setups.updatedRunesKept");
  if (takesItems(mode)) text += t("setups.updatedItems");
  return text;
}

/** Where a copy goes first: the other Rift queue, the other ARAM, else ranked. */
function copyTarget(key: PresetKey): PresetKey {
  const mode: Mode =
    key.mode === "ranked"
      ? "normal"
      : key.mode === "normal"
        ? "ranked"
        : key.mode === "aram"
          ? "hextech"
          : key.mode === "hextech"
            ? "aram"
            : "ranked";
  return { championId: key.championId, mode, lane: isRift(mode) ? key.lane : null };
}

/** A rune, spell or item named for the eye and the screen reader, with or without its icon. */
function Asset({
  kind,
  id,
  size,
}: {
  kind: "items" | "spells" | "perks";
  id: number;
  size: number;
}) {
  const name = useCatalog()?.[kind].get(id)?.name || `#${id}`;
  return (
    <span role="img" aria-label={name} title={name} className="inline-flex shrink-0">
      <AssetIcon kind={kind} id={id} size={size} />
    </span>
  );
}

function Missing({ children }: { children: ReactNode }) {
  return <span className="text-[11.5px] text-fg-subtle">{children}</span>;
}

/** The setup's runes, spells and items in a row of small icons. */
function SetupLine({ setup, t }: { setup: Setup; t: Translate }) {
  const runes = setup.runes;
  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5">
      <span className="flex items-center gap-1" aria-label={t("loadout.what.runes")} role="group">
        {runes ? (
          <>
            <Asset kind="perks" id={runes.perks[0] ?? 0} size={22} />
            <Asset kind="perks" id={runes.primaryStyle} size={14} />
            <Asset kind="perks" id={runes.subStyle} size={14} />
          </>
        ) : (
          <Missing>{t("setups.noRunes")}</Missing>
        )}
      </span>
      <span className="flex items-center gap-1" aria-label={t("loadout.what.spells")} role="group">
        {setup.spells ? (
          setup.spells.map((id, slot) => <Asset key={slot} kind="spells" id={id} size={20} />)
        ) : (
          <Missing>{t("setups.noSpells")}</Missing>
        )}
      </span>
      <span
        className="flex flex-wrap items-center gap-2"
        aria-label={t("loadout.what.items")}
        role="group"
      >
        {setupItems(setup.items).length > 0 ? (
          (setup.items?.blocks ?? [])
            .filter((block) => block.items.length > 0)
            .map((block, index) => (
              <span key={index} title={block.name} className="flex items-center gap-0.5">
                {block.items.map((item, at) => (
                  <Asset key={at} kind="items" id={item.id} size={20} />
                ))}
              </span>
            ))
        ) : (
          <Missing>{t("setups.noItems")}</Missing>
        )}
      </span>
    </div>
  );
}

/** Two other summoner spells, from those the setup's mode offers: by a catalog a client gave in
 *  this run, which the core also goes by once the client has gone. Without one, none. */
function SpellsEditor({
  saved,
  busy,
  blocked,
  onSave,
  onCancel,
}: {
  saved: SavedSetup;
  /** This save is under way. */
  busy: boolean;
  /** Another request is under way. */
  blocked: boolean;
  onSave: (spells: [number, number]) => void;
  onCancel: () => void;
}) {
  const t = useT();
  const catalog = useCatalog();
  const offered = catalog?.modeSpells.get(saved.key.mode) ?? [];
  const [picked, setPicked] = useState<number[]>(() =>
    (saved.setup.spells ?? []).filter((id) => offered.includes(id)),
  );
  const toggle = (id: number) =>
    setPicked((current) =>
      current.includes(id)
        ? current.filter((other) => other !== id)
        : current.length < 2
          ? [...current, id]
          : current,
    );
  const [first, second] = picked;
  return (
    <div className="flex flex-col gap-2 rounded-8 bg-inset px-3 py-2.5 hairline">
      {offered.length === 0 ? (
        <p className="text-[12px] text-fg-muted">{t("setups.spellsNone")}</p>
      ) : (
        <div
          role="group"
          aria-label={t("setups.spellsPick")}
          className="flex flex-wrap items-center gap-1.5"
        >
          {offered.map((id) => {
            const on = picked.includes(id);
            const name = catalog?.spells.get(id)?.name || `#${id}`;
            return (
              <button
                key={id}
                type="button"
                aria-pressed={on}
                aria-label={name}
                title={name}
                disabled={!on && picked.length >= 2}
                onClick={() => toggle(id)}
                className={
                  on
                    ? "rounded-6 p-0.5 shadow-[0_0_0_2px_var(--accent-text)]"
                    : "rounded-6 p-0.5 opacity-80 hover-wash hover:opacity-100 disabled:opacity-30"
                }
              >
                <AssetIcon kind="spells" id={id} size={26} />
              </button>
            );
          })}
        </div>
      )}
      <div className="flex items-center justify-end gap-2">
        <Button size="sm" variant="ghost" onClick={onCancel}>
          {t("common.cancel")}
        </Button>
        <Button
          size="sm"
          variant="accent"
          data-action="save"
          loading={busy}
          disabled={blocked || first === undefined || second === undefined}
          onClick={() => {
            if (first !== undefined && second !== undefined) onSave([first, second]);
          }}
        >
          {t("common.save")}
        </Button>
      </div>
    </div>
  );
}

/** Another mode and, on the Rift, lane to copy the setup to, with what will not go along. Its
 *  spells go to another mode only by what a catalog a client gave in this run says it offers, as
 *  the core goes by: without one, such a copy waits for a client. */
function CopyEditor({
  saved,
  taken,
  busy,
  blocked,
  onCopy,
  onCancel,
}: {
  saved: SavedSetup;
  /** The keys a setup is saved under now. */
  taken: ReadonlySet<string>;
  /** This copy is under way. */
  busy: boolean;
  /** Another request is under way. */
  blocked: boolean;
  onCopy: (to: PresetKey) => void;
  onCancel: () => void;
}) {
  const t = useT();
  const language = useLanguage();
  const catalog = useCatalog();
  const notesId = useId();
  const [mode, setMode] = useState<Mode>(() => copyTarget(saved.key).mode);
  // Kept apart from the mode, so a mode without lanes chosen on the way loses none.
  const [lane, setLane] = useState<Position | null>(saved.key.lane);
  const to: PresetKey = {
    championId: saved.key.championId,
    mode,
    lane: isRift(mode) ? lane : null,
  };
  const same = keyOf(to) === keyOf(saved.key);
  const modeName = t(MODE_LABEL[to.mode]);
  const offered = catalog?.modeSpells.get(to.mode) ?? [];
  const spells = saved.setup.spells;
  // The spells go by the mode's list, as the core takes them, the same mode's too; while no
  // list is known, to another lane of the same mode as they are, and to another mode not at all.
  const sameMode = to.mode === saved.key.mode;
  const unknown = spells !== null && !sameMode && offered.length === 0;
  const runesGo = saved.setup.runes !== null && to.mode !== "hextech";
  const spellsGo =
    spells !== null &&
    (offered.length === 0 ? sameMode : spells.every((id) => offered.includes(id)));
  const hasItems = setupItems(saved.setup.items).length > 0;
  const itemsGo = hasItems && takesItems(to.mode);
  const nothing = !runesGo && !spellsGo && !itemsGo;
  const notes: string[] = [];
  if (taken.has(keyOf(to)) && !same) notes.push(t("setups.copyReplace"));
  if (saved.setup.runes && to.mode === "hextech") notes.push(t("setups.copyNoRunes"));
  if (unknown) notes.push(t("setups.copyNeedsClient", { mode: modeName }));
  else if (spells && !spellsGo) notes.push(t("setups.copyNoSpells", { mode: modeName }));
  if (hasItems && !itemsGo) notes.push(t("setups.copyNoItems", { mode: modeName }));
  if (nothing && !unknown) notes.push(t("setups.copyNothing", { mode: modeName }));
  const laneValue = to.lane ?? "none";
  return (
    <div className="flex flex-col gap-2 rounded-8 bg-inset px-3 py-2.5 hairline">
      <div className="flex flex-wrap items-center gap-2">
        <Segmented<Mode>
          size="sm"
          label={t("setups.copyMode")}
          value={mode}
          onChange={setMode}
          options={SETUP_MODES.map((option) => ({ value: option, label: t(MODE_LABEL[option]) }))}
        />
        {isRift(mode) && (
          <Segmented<Position | "none">
            size="sm"
            label={t("setups.copyLane")}
            value={laneValue}
            onChange={(choice) => setLane(choice === "none" ? null : choice)}
            options={[
              { value: "none", label: t("setups.laneNone") },
              ...LANES.map((lane) => ({ value: lane, label: positionLabel(lane, language) })),
            ]}
          />
        )}
      </div>
      {/* Read out as the mode or lane changes, and with 复制 when it takes the focus: a copy
          replaces a setup there without asking again. */}
      <div id={notesId} aria-live="polite" className="flex flex-col gap-2 empty:-mt-2">
        {notes.map((note) => (
          <p key={note} className="text-[12px] leading-4 text-fg-muted">
            {note}
          </p>
        ))}
      </div>
      <div className="flex items-center justify-end gap-2">
        <Button size="sm" variant="ghost" onClick={onCancel}>
          {t("common.cancel")}
        </Button>
        <Button
          size="sm"
          variant="accent"
          icon={Copy}
          data-action="copyDo"
          aria-describedby={notes.length > 0 ? notesId : undefined}
          loading={busy}
          disabled={blocked || same || nothing || unknown}
          onClick={() => onCopy(to)}
        >
          {t("setups.copyDo")}
        </Button>
      </div>
    </div>
  );
}

/** 自动应用我的方案, the Automation page's switch, here too: its modes and 没有我的方案时用推荐 stay
 *  on that page. */
function RuleRow() {
  const t = useT();
  const store = useStore();
  const rule = useSettings().automation.loadout;
  return (
    <Row label={t("loadout.rule")} help={t("setups.ruleHint")}>
      <Toggle
        checked={rule.applyMine}
        onChange={(applyMine) =>
          void store
            .updateSettings((settings) => ({
              ...settings,
              automation: {
                ...settings.automation,
                loadout: { ...settings.automation.loadout, applyMine },
              },
            }))
            .catch((error: unknown) => toast(errorMessage(error), "danger"))
        }
        label={t("loadout.rule")}
      />
    </Row>
  );
}

type Busy = { key: string; action: "update" | "spells" | "copy" | "delete" } | null;

/** A button of a setup's row (`data-action`): the row's own, or its open editor's. */
type Spot = {
  key: string | null;
  action: "update" | "spells" | "copy" | "delete" | "save" | "copyDo";
};

export function SetupsSection() {
  const t = useT();
  const store = useStore();
  const language = useLanguage();
  const catalog = useCatalog();
  // A setup saved in champ select draws champ select again: the list is read again then.
  const revision = useLive((snapshot) => snapshot.champSelect?.loadout?.revision ?? 0);
  // The champion in hand and its mode, which a setup can be taken from the client for.
  const inHand = useLive((snapshot) => {
    const view = snapshot.champSelect?.loadout;
    return view ? `${view.championId}:${view.mode}` : null;
  });
  const loaded = useAsync(() => store.backend.call("list_loadout_presets"), [revision]);
  const [list, setList] = useState<SavedSetup[] | null>(null);
  const [open, setOpen] = useState<{ key: string; editor: "spells" | "copy" } | null>(null);
  const [busy, setBusy] = useState<Busy>(null);
  const [confirming, setConfirming] = useState<string | null>(null);
  const root = useRef<HTMLDivElement>(null);
  // Where the focus goes once the section is drawn again, where the button that held it went or
  // was turned off meanwhile: left on the page's body, it is out of the dialog's reach, whose Esc
  // and Tab then do nothing. A focus the user moved elsewhere stays there. Without that button,
  // the section's own tab takes it, which shows the focus and from which Tab goes on.
  const refocus = useRef<Spot | null>(null);
  useEffect(() => {
    const spot = refocus.current;
    if (!spot) return;
    refocus.current = null;
    const active = document.activeElement;
    if (active && active !== document.body) return;
    const button =
      spot.key === null
        ? null
        : root.current?.querySelector<HTMLElement>(
            `[data-setup="${spot.key}"] [data-action="${spot.action}"]`,
          );
    (button ?? document.getElementById(SECTION_TAB))?.focus();
  });

  useEffect(() => {
    if (loaded.data) setList(loaded.data);
  }, [loaded.data]);
  // A delete asks once more, briefly.
  useEffect(() => {
    if (confirming === null) return undefined;
    const timer = setTimeout(() => setConfirming(null), 4000);
    return () => clearTimeout(timer);
  }, [confirming]);

  const name = (championId: number) =>
    catalog?.champions.get(championId)?.shortName || `#${championId}`;
  const where = (key: PresetKey) =>
    [
      t(MODE_LABEL[key.mode]),
      ...(isRift(key.mode)
        ? [key.lane ? positionLabel(key.lane, language) : t("setups.laneNone")]
        : []),
    ].join(" · ");

  // By champion, then mode and lane in the window's order.
  const sorted = useMemo(() => {
    const lane = (key: PresetKey) => (key.lane ? LANES.indexOf(key.lane) + 1 : 0);
    const named = (key: PresetKey) =>
      catalog?.champions.get(key.championId)?.shortName ?? `#${key.championId}`;
    return [...(list ?? [])].sort(
      (a, b) =>
        named(a.key).localeCompare(named(b.key), "zh-CN") ||
        MODES.indexOf(a.key.mode) - MODES.indexOf(b.key.mode) ||
        lane(a.key) - lane(b.key),
    );
  }, [list, catalog]);
  const taken = useMemo(() => new Set((list ?? []).map((saved) => keyOf(saved.key))), [list]);

  /** Runs a change of `saved`, one at a time: `call` answers with the list and what to say. Done,
   *  the focus goes to `done`: the setup next to a deleted one, the button that opened an editor;
   *  failed, it stays on the button that asked. */
  const run = async (
    saved: SavedSetup,
    action: NonNullable<Busy>["action"],
    call: () => Promise<{ setups: SavedSetup[]; said: string }>,
    done: Spot,
  ) => {
    if (busy !== null) return;
    const key = keyOf(saved.key);
    setBusy({ key, action });
    try {
      const { setups, said } = await call();
      setList(setups);
      setOpen(null);
      refocus.current = done;
      // The automation page counts the setups.
      store.setupsChanged.update((count) => count + 1);
      toast(said, "ok");
    } catch (error) {
      refocus.current = {
        key,
        action: action === "spells" ? "save" : action === "copy" ? "copyDo" : action,
      };
      if (errorCode(error) === "stale" && action !== "update") {
        // Gone meanwhile, or changed from champ select: the list is read again.
        loaded.reload();
        toast(t("setups.gone"), "danger");
      } else if (errorCode(error) === "stale" || errorCode(error) === "busy") {
        toast(t("setups.updateOff"), "danger");
      } else if (errorCode(error) === "notConnected" && action !== "update") {
        // Spells for another mode, before a client said what it offers.
        toast(t("setups.needsClient"), "danger");
      } else if (errorCode(error) === "invalid" && action === "copy") {
        // Nothing of it goes there by the core's list of the mode's spells, where the window
        // had none to say so beforehand (a catalog read again while no client was connected).
        toast(t("setups.copyRefused"), "danger");
      } else {
        toast(errorMessage(error), "danger");
      }
    } finally {
      setBusy(null);
    }
  };

  const remove = (saved: SavedSetup) => {
    const key = keyOf(saved.key);
    if (confirming !== key) {
      setConfirming(key);
      return;
    }
    setConfirming(null);
    // The one after it takes the focus, else the one before it: on a button that deletes nothing,
    // so a key still held does not go on to the next setup.
    const at = sorted.findIndex((other) => keyOf(other.key) === key);
    const next = sorted[at + 1] ?? sorted[at - 1];
    void run(
      saved,
      "delete",
      async () => ({
        setups: await store.backend.call("delete_loadout_preset", { key: saved.key }),
        said: t("setups.deleted"),
      }),
      { key: next ? keyOf(next.key) : null, action: "spells" },
    );
  };

  /** Closes the editor `key`'s `opener` opened, the focus going back to that button. */
  const close = (key: string, opener: "spells" | "copy") => {
    refocus.current = { key, action: opener };
    setOpen(null);
  };

  if (loaded.error !== undefined && list === null)
    return (
      <div className="flex flex-col gap-3 py-3">
        <RuleRow />
        <ErrorNote
          title={t("setups.loadFailed")}
          detail={errorMessage(loaded.error)}
          retryLabel={t("common.retry")}
          onRetry={loaded.reload}
        />
      </div>
    );
  if (list === null)
    return (
      <div className="flex flex-col gap-2 py-3">
        <RuleRow />
        <Skeleton className="h-16 w-full" />
        <Skeleton className="h-16 w-full" />
      </div>
    );
  return (
    <div ref={root} className="flex flex-col gap-3 py-3">
      <RuleRow />
      <p className="text-[12px] leading-4 text-fg-muted">{t("setups.hint")}</p>
      {sorted.length === 0 ? (
        <EmptyState compact icon={Bookmark} title={t("setups.empty")}>
          {t("setups.emptyHint")}
        </EmptyState>
      ) : (
        <ul aria-label={t("setups.list")} className="flex flex-col">
          {sorted.map((saved) => {
            const key = keyOf(saved.key);
            const label = `${name(saved.key.championId)} · ${where(saved.key)}`;
            const updatable = inHand === `${saved.key.championId}:${saved.key.mode}`;
            const working = (action: NonNullable<Busy>["action"]) =>
              busy?.key === key && busy.action === action;
            const editor = open?.key === key ? open.editor : null;
            const asking = confirming === key;
            return (
              <li
                key={key}
                aria-label={label}
                data-setup={key}
                className="flex flex-col gap-2 border-b border-border py-3 last:border-b-0"
              >
                <div className="flex items-center gap-3">
                  <ChampionIcon id={saved.key.championId} size={36} />
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-[14px] font-medium text-fg">
                      {name(saved.key.championId)}
                    </p>
                    <p className="truncate text-[12px] text-fg-muted">
                      {where(saved.key)}
                      <span aria-hidden> · </span>
                      <span title={backupTime(saved.setup.savedAt)}>
                        {t("setups.savedAt", {
                          time: relativeTime(saved.setup.savedAt, Date.now(), language),
                        })}
                      </span>
                    </p>
                  </div>
                  <span className="flex shrink-0 items-center gap-1">
                    {updatable && (
                      <Button
                        size="sm"
                        variant="accent"
                        icon={RefreshCw}
                        title={updateHint(saved.key.mode, t)}
                        data-action="update"
                        loading={working("update")}
                        disabled={busy !== null}
                        onClick={() =>
                          void run(
                            saved,
                            "update",
                            async () => {
                              const update = await store.backend.call("update_loadout_preset", {
                                key: saved.key,
                              });
                              return {
                                setups: update.setups,
                                said: updatedText(update, saved.key.mode, t),
                              };
                            },
                            { key, action: "update" },
                          )
                        }
                      >
                        {t("setups.update")}
                      </Button>
                    )}
                    <Button
                      size="sm"
                      variant="ghost"
                      icon={Pencil}
                      aria-expanded={editor === "spells"}
                      data-action="spells"
                      disabled={busy !== null}
                      onClick={() =>
                        setOpen(editor === "spells" ? null : { key, editor: "spells" })
                      }
                    >
                      {t("setups.spells")}
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      icon={Copy}
                      aria-expanded={editor === "copy"}
                      data-action="copy"
                      disabled={busy !== null}
                      onClick={() => setOpen(editor === "copy" ? null : { key, editor: "copy" })}
                    >
                      {t("setups.copy")}
                    </Button>
                    {/* One button that asks once more: the focus stays on it either way. */}
                    <Button
                      size="sm"
                      variant={asking ? "danger" : "ghost"}
                      icon={asking ? undefined : Trash2}
                      aria-label={asking ? undefined : t("setups.delete")}
                      title={asking ? undefined : t("setups.delete")}
                      className={asking ? undefined : "w-7 px-0! text-fg-muted! hover:text-danger!"}
                      data-action="delete"
                      disabled={busy !== null}
                      // A held key repeats: only its first press asks or deletes. The browser
                      // clicks on Enter's keypress, which a cancelled keydown never sends.
                      onKeyDown={(event) => {
                        if (event.key === "Enter" && event.repeat) event.preventDefault();
                      }}
                      // A double click's second click lands on the button already asking: only
                      // the first counts (a click from the keyboard counts none, `detail` 0).
                      onClick={(event) => {
                        if (event.detail > 1) return;
                        remove(saved);
                      }}
                    >
                      {asking ? t("setups.confirmDelete") : null}
                    </Button>
                  </span>
                </div>
                <div className="pl-12">
                  <SetupLine setup={saved.setup} t={t} />
                </div>
                {editor === "spells" && (
                  <div className="pl-12">
                    <SpellsEditor
                      saved={saved}
                      busy={working("spells")}
                      blocked={busy !== null && !working("spells")}
                      onCancel={() => close(key, "spells")}
                      onSave={(spells) =>
                        void run(
                          saved,
                          "spells",
                          async () => ({
                            setups: await store.backend.call("set_loadout_preset_spells", {
                              key: saved.key,
                              spells,
                            }),
                            said: t("setups.spellsSaved"),
                          }),
                          { key, action: "spells" },
                        )
                      }
                    />
                  </div>
                )}
                {editor === "copy" && (
                  <div className="pl-12">
                    <CopyEditor
                      saved={saved}
                      taken={taken}
                      busy={working("copy")}
                      blocked={busy !== null && !working("copy")}
                      onCancel={() => close(key, "copy")}
                      onCopy={(to) =>
                        void run(
                          saved,
                          "copy",
                          async () => ({
                            setups: await store.backend.call("copy_loadout_preset", {
                              from: saved.key,
                              to,
                            }),
                            said: t("setups.copied", {
                              where: `${name(saved.key.championId)} · ${where(to)}`,
                            }),
                          }),
                          { key, action: "copy" },
                        )
                      }
                    />
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
