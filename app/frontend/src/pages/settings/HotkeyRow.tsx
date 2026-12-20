// The global shortcuts as settings rows: Settings › 通用's, which brings winer up from anywhere,
// 自动化 › 战力喊话's, which sends the callout, the Quick chat page's (its two random-line shortcuts
// and one for each quick message) and the Phrases page's one; and the Live page's match details
// shortcut, heard in the game alone.
// The recorder takes the window's next keydown before anything else does (capture phase: the
// shell's own shortcuts and the dialog's Escape never see it), and the shell lets every shortcut go
// while it listens, or pressing one would act instead of being recorded. No shortcut takes another's
// combination.
import type { DetailsMode, Settings } from "@winer/shared";
import { Keyboard, X } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";

import { errorMessage } from "../../lib/backend";
import { DETAILS_HOTKEY, keycaps, record } from "../../lib/hotkey";
import { type Translate, useT } from "../../lib/i18n";
import type { SettingId } from "../../lib/settingsIndex";
import { useHotkeyStatus, useSettings, useStore } from "../../lib/store";
import { Button, IconButton, Kbd, Lamp, Row, Segmented, toast } from "../../ui";
import { GameRightsNote, MoreHint } from "../common";
import { AttentionLine } from "../related";

export function Keycaps({ combo }: { combo: string }) {
  return (
    <span className="inline-flex items-center gap-1">
      {keycaps(combo).map((key, index) => (
        <Kbd key={`${key}-${index}`}>{key}</Kbd>
      ))}
    </span>
  );
}

/** What the system made of a combination, once it has said. */
interface Held {
  active: boolean;
  error: string | null;
}

/** A combination another shortcut holds, and what to say when it is pressed for this one. */
interface Taken {
  combo: string | null;
  message: string;
}

/** The recorder listening now: starting another ends it, so a page with several rows (the Quick
 *  chat page) records each combination once. */
let recording: (() => void) | null = null;
/** Recorders holding the shortcuts let go; the shell takes them back when the last one ends. */
let suspending = 0;

/** Ends the recorder listening now, if any: a row about to move (a quick message removed above it)
 *  must not take the next combination for the message that moves into its place. */
export function stopRecording(): void {
  recording?.();
}

/** One shortcut: its keys, a recorder for a new combination and a ✕ that turns it off. */
function ShortcutRow({
  label,
  hint,
  more,
  combo,
  held,
  taken,
  suggested,
  onSave,
  spot,
  setting,
}: {
  label: string;
  hint: ReactNode;
  /** Beside the label: what the one-line hint leaves out (`MoreHint`). */
  more?: ReactNode;
  combo: string | null;
  /** What the system said about `combo`; `null` until it has. */
  held: Held | null;
  /** The other shortcuts' combinations, which this one cannot take. */
  taken: Taken[];
  /** A combination offered in one click while none is set, unless another shortcut holds it. */
  suggested?: string;
  onSave: (combo: string | null) => Promise<void>;
  /** Where 新功能介绍's 去看看 lights the row up. */
  spot?: string;
  /** The setting it records (`lib/settingsIndex.ts`). */
  setting: SettingId;
}) {
  const t = useT();
  const store = useStore();
  const [listening, setListening] = useState(false);
  const [keys, setKeys] = useState<string[]>([]);
  /** What is wrong with the keys just pressed, said in the row. */
  const [problem, setProblem] = useState<string | null>(null);
  // The listener lives as long as the recording; it reads the newest of these when a key comes.
  const latest = useRef({ taken, onSave, t });
  useEffect(() => {
    latest.current = { taken, onSave, t };
  });

  const save = (next: string | null) =>
    void latest.current
      .onSave(next)
      .catch((error: unknown) => toast(errorMessage(error), "danger"));

  useEffect(() => {
    if (!listening) return undefined;
    recording?.();
    const stop = () => setListening(false);
    recording = stop;
    const suspend = (suspended: boolean) =>
      void store.backend
        .call("suspend_hotkey", { suspended })
        .then((next) => store.hotkey.set(next))
        .catch(() => undefined);
    if (suspending++ === 0) suspend(true);
    const onKey = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopImmediatePropagation();
      const bare = !(event.ctrlKey || event.altKey || event.shiftKey || event.metaKey);
      if (event.key === "Escape" && bare) {
        setListening(false);
        return;
      }
      const result = record(event);
      const holder =
        result.kind === "done"
          ? latest.current.taken.find((other) => other.combo === result.combo)
          : undefined;
      if (result.kind === "partial") {
        setKeys(result.keys);
        setProblem(null);
      } else if (result.kind === "invalid") {
        setKeys([]);
        setProblem(latest.current.t("social.hotkeyInvalid"));
      } else if (holder) {
        setKeys([]);
        setProblem(holder.message);
      } else {
        setListening(false);
        void latest.current
          .onSave(result.combo)
          .catch((error: unknown) => toast(errorMessage(error), "danger"));
      }
    };
    // Another window took the focus: the keys go there now, so stop listening.
    const onBlur = () => setListening(false);
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("blur", onBlur);
      if (recording === stop) recording = null;
      // Done, cancelled or the settings closed: the shortcuts the settings name come back, once no
      // other recorder has taken over.
      if (--suspending === 0) suspend(false);
    };
  }, [listening, store]);

  const start = () => {
    setKeys([]);
    setProblem(null);
    setListening(true);
  };

  const offer =
    !combo && suggested && !taken.some((other) => other.combo === suggested) ? suggested : null;

  return (
    <Row
      group
      spot={spot}
      setting={setting}
      label={label}
      more={more}
      help={
        <>
          {hint}
          {listening ? (
            <span className="mt-1 block text-fg-subtle">
              {problem ? (
                <span className="text-danger">{problem}</span>
              ) : (
                t("social.hotkeyListeningHint")
              )}
            </span>
          ) : held?.error ? (
            <span className="mt-1 block text-danger" title={held.error}>
              {t("social.hotkeyFailed")}
            </span>
          ) : held?.active ? (
            <span className="mt-1 flex items-center gap-1.5 text-fg-subtle">
              <Lamp tone="ok" size={6} />
              {t("social.hotkeyActive")}
            </span>
          ) : null}
        </>
      }
    >
      <span
        role="status"
        aria-live="polite"
        className="inline-flex min-h-7 items-center gap-1 text-[12.5px] text-fg-muted"
      >
        {listening ? (
          keys.length > 0 ? (
            <Keycaps combo={`${keys.join("+")}+…`} />
          ) : (
            t("social.hotkeyListening")
          )
        ) : combo ? (
          <Keycaps combo={combo} />
        ) : (
          t("social.hotkeyOff")
        )}
      </span>
      {listening ? (
        <Button size="sm" onClick={() => setListening(false)}>
          {t("common.cancel")}
        </Button>
      ) : (
        <>
          {offer && (
            <Button size="sm" onClick={() => save(offer)}>
              {t("details.useSuggested", { combo: keycaps(offer).join("+") })}
            </Button>
          )}
          <Button size="sm" icon={Keyboard} onClick={start}>
            {combo ? t("social.hotkeyChange") : t("social.hotkeyRecord")}
          </Button>
          {combo && (
            <IconButton icon={X} label={t("social.hotkeyClear")} onClick={() => save(null)} />
          )}
        </>
      )}
    </Row>
  );
}

/** Settings › 通用: the shortcut that shows and hides winer. */
export function HotkeyRow() {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const hotkey = settings.general.hotkey;
  const status = useHotkeyStatus();
  // What the system said about the combination the settings name now, once it has said.
  const settled = status && !status.suspended && status.shortcut === hotkey ? status : null;
  return (
    <ShortcutRow
      setting="general.hotkey"
      label={t("social.hotkey")}
      hint={t("social.hotkeyHint")}
      combo={hotkey}
      held={settled}
      taken={[
        { combo: settings.automation.callout.hotkey, message: t("callout.hotkeyTakenByCallout") },
        ...chatTaken(settings, t),
        detailsTaken(settings, t),
      ]}
      onSave={(combo) =>
        store.updateSettings((value) => ({
          ...value,
          general: { ...value.general, hotkey: combo },
        }))
      }
    />
  );
}

// Callout: the second shortcut, on 自动化 › 战力喊话.

/** 自动化 › 战力喊话: the shortcut that sends the callout, off until a combination is set. */
export function CalloutHotkeyRow() {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const combo = settings.automation.callout.hotkey;
  const status = useHotkeyStatus();
  const settled =
    status && !status.suspended && status.callout.shortcut === combo ? status.callout : null;
  return (
    <ShortcutRow
      setting="automation.callout.hotkey"
      label={t("callout.hotkey")}
      hint={
        <>
          {t("callout.hotkeyHint")}
          <AttentionLine id="automation.callout.hotkey" />
        </>
      }
      combo={combo}
      held={settled}
      taken={[
        { combo: settings.general.hotkey, message: t("callout.hotkeyTakenByWindow") },
        ...chatTaken(settings, t),
        detailsTaken(settings, t),
      ]}
      onSave={(hotkey) =>
        store.updateSettings((value) => ({
          ...value,
          automation: {
            ...value.automation,
            callout: { ...value.automation.callout, hotkey },
          },
        }))
      }
    />
  );
}

// The Quick chat page's shortcuts and the Phrases page's one, beside the window's and the callout's.

/** Which of the Quick chat and Phrases pages' shortcuts a row records: a random line's, the quick
 *  phrase's or quick message `message`'s (counted from 0). */
type ChatShortcut = "team" | "all" | "phrase" | "postGame" | { message: number };

/** The Quick chat and Phrases pages' combinations, which no other shortcut takes: the random
 *  lines' two, the quick phrase's and each quick message's, the row's own (`own`) left out. */
function chatTaken(settings: Settings, t: Translate, own?: ChatShortcut): Taken[] {
  const rule = settings.comeback;
  const taken: Taken[] = [];
  if (own !== "team") taken.push({ combo: rule.hotkey, message: t("comeback.hotkeyTakenByTeam") });
  if (own !== "all") taken.push({ combo: rule.allHotkey, message: t("comeback.hotkeyTakenByAll") });
  if (own !== "phrase") taken.push({ combo: rule.phraseHotkey, message: t("phrase.hotkeyTaken") });
  rule.messages.forEach((message, index) => {
    if (typeof own === "object" && own.message === index) return;
    taken.push({
      combo: message.hotkey,
      message: t("comeback.hotkeyTakenByMessage", { n: index + 1 }),
    });
  });
  if (own !== "postGame")
    taken.push({ combo: rule.postGame.hotkey, message: t("postGame.hotkeyTaken") });
  return taken;
}

/** The window's and the callout's combinations, and match details', which no chat shortcut
 *  takes. */
function windowAndCallout(settings: Settings, t: Translate): Taken[] {
  return [
    { combo: settings.general.hotkey, message: t("callout.hotkeyTakenByWindow") },
    { combo: settings.automation.callout.hotkey, message: t("callout.hotkeyTakenByCallout") },
    detailsTaken(settings, t),
  ];
}

/** Match details' combination, which no other shortcut takes. */
function detailsTaken(settings: Settings, t: Translate): Taken {
  return { combo: settings.general.detailsHotkey, message: t("details.hotkeyTaken") };
}

/** The Quick chat page: the shortcut that sends a random line to the team, or with `all` to
 *  everyone in the game; off until a combination is set. */
export function ComebackHotkeyRow({ all }: { all: boolean }) {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const combo = all ? settings.comeback.allHotkey : settings.comeback.hotkey;
  const status = useHotkeyStatus();
  const slot = status && (all ? status.comebackAll : status.comeback);
  const settled = status && !status.suspended && slot?.shortcut === combo ? slot : null;
  return (
    <ShortcutRow
      setting={all ? "comeback.allHotkey" : "comeback.hotkey"}
      label={t(all ? "comeback.allHotkey" : "comeback.hotkey")}
      hint={t(all ? "comeback.allHotkeyHint" : "comeback.hotkeyHint")}
      combo={combo}
      held={settled}
      taken={[...windowAndCallout(settings, t), ...chatTaken(settings, t, all ? "all" : "team")]}
      onSave={(next) =>
        store.updateSettings((value) => ({
          ...value,
          comeback: all
            ? { ...value.comeback, allHotkey: next }
            : { ...value.comeback, hotkey: next },
        }))
      }
    />
  );
}

/** The Phrases page's 交换英雄: the shortcut that sends the first phrase to the teammate asked to
 *  trade in champ select; off until a combination is set. */
export function PhraseHotkeyRow() {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const combo = settings.comeback.phraseHotkey;
  const status = useHotkeyStatus();
  const settled =
    status && !status.suspended && status.phrase.shortcut === combo ? status.phrase : null;
  return (
    <ShortcutRow
      setting="comeback.phraseHotkey"
      label={t("phrase.hotkey")}
      hint={t("phrase.hotkeyHint")}
      combo={combo}
      held={settled}
      taken={[...windowAndCallout(settings, t), ...chatTaken(settings, t, "phrase")]}
      onSave={(next) =>
        store.updateSettings((value) => ({
          ...value,
          comeback: { ...value.comeback, phraseHotkey: next },
        }))
      }
    />
  );
}

/** The Quick chat page: the shortcut that sends quick message `index` (counted from 0); off until
 *  a combination is set. */
export function QuickMessageHotkeyRow({ index }: { index: number }) {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const combo = settings.comeback.messages[index]?.hotkey ?? null;
  const status = useHotkeyStatus();
  const slot = status?.messages[index];
  const settled = status && !status.suspended && slot && slot.shortcut === combo ? slot : null;
  return (
    <ShortcutRow
      setting="comeback.messages.hotkey"
      label={t("comeback.quickHotkey")}
      hint={t("comeback.quickHotkeyHint")}
      combo={combo}
      held={settled}
      taken={[...windowAndCallout(settings, t), ...chatTaken(settings, t, { message: index })]}
      onSave={(next) =>
        store.updateSettings((value) => ({
          ...value,
          comeback: {
            ...value.comeback,
            messages: value.comeback.messages.map((message, at) =>
              at === index ? { ...message, hotkey: next } : message,
            ),
          },
        }))
      }
    />
  );
}

/** The Quick chat page's 赛后喊话: the shortcut that types every post-game sentence into the game's
 *  chat for everyone while the game runs; off until a combination is set. Under its hint, what
 *  keeps it from working (no sentence yet, 在游戏里输入 off). */
export function PostGameHotkeyRow() {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const combo = settings.comeback.postGame.hotkey;
  const status = useHotkeyStatus();
  const settled =
    status && !status.suspended && status.postGame.shortcut === combo ? status.postGame : null;
  return (
    <ShortcutRow
      setting="comeback.postGame.hotkey"
      label={t("postGame.hotkey")}
      hint={
        <>
          {t("postGame.hotkeyHint")}
          <AttentionLine id="comeback.postGame.hotkey" />
        </>
      }
      combo={combo}
      held={settled}
      taken={[...windowAndCallout(settings, t), ...chatTaken(settings, t, "postGame")]}
      onSave={(next) =>
        store.updateSettings((value) => ({
          ...value,
          comeback: { ...value.comeback, postGame: { ...value.comeback.postGame, hotkey: next } },
        }))
      }
    />
  );
}

// Match details: both teams above the game while its shortcut is held.

/** 对局 › 对局详情: match details' shortcut, off until a combination is set, and how it shows the
 *  panel once one is. The game's keyboard hook alone hears it, so the system has nothing to say
 *  about it. */
export function DetailsHotkeyRows() {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const { detailsHotkey, detailsMode } = settings.general;
  const setMode = (mode: DetailsMode) =>
    void store
      .updateSettings((value) => ({
        ...value,
        general: { ...value.general, detailsMode: mode },
      }))
      .catch((error: unknown) => toast(errorMessage(error), "danger"));
  return (
    <>
      <ShortcutRow
        spot="general.detailsHotkey"
        setting="general.detailsHotkey"
        label={t("details.hotkey")}
        hint={t("details.hotkeyHint")}
        more={<MoreHint label={t("details.hotkey")} text={t("details.hotkeyMore")} />}
        combo={detailsHotkey}
        held={null}
        taken={[...windowAndCallout(settings, t).slice(0, 2), ...chatTaken(settings, t)]}
        suggested={DETAILS_HOTKEY}
        onSave={(combo) =>
          store.updateSettings((value) => ({
            ...value,
            general: { ...value.general, detailsHotkey: combo },
          }))
        }
      />
      {detailsHotkey && (
        <>
          <Row setting="general.detailsMode" label={t("details.mode")}>
            <Segmented
              size="sm"
              label={t("details.mode")}
              value={detailsMode}
              onChange={setMode}
              options={[
                { value: "hold", label: t("details.modeHold") },
                { value: "toggle", label: t("details.modeToggle") },
              ]}
            />
          </Row>
          {/* A game started from WeGame runs as administrator: its keys reach winer only if winer
              does too. */}
          <GameRightsNote message="details.rightsNote" />
        </>
      )}
    </>
  );
}
