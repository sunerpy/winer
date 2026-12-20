// The Live page's own settings, under the board and outside the connection check, so they can be
// changed (and jumped to) with no client, folded under one bar (对局页设置): 对局详情, both teams
// above the game while its shortcut is held; 赛后战报, the user's team and the share card in a
// window of its own as each game ends; and WeGame 生涯数据, the experimental career numbers beside
// each player's champion.
import type { PostGameSettings, Settings, WegameStatus } from "@winer/shared";
import { ChevronDown, ChevronRight, LogIn, LogOut, TriangleAlert } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";

import { errorMessage } from "../../lib/backend";
import { cx } from "../../lib/cx";
import { type Translate, useLanguage, useT } from "../../lib/i18n";
import { useObservable } from "../../lib/observable";
import { useLive, useSettings, useStore } from "../../lib/store";
import { UNFOLD_EVENT } from "../../shell/spotlight";
import { Badge, Button, Lamp, type LampTone, Panel, Row, Segmented, Toggle, toast } from "../../ui";
import { DetailsHotkeyRows, stopRecording } from "../settings/HotkeyRow";

function useSave() {
  const store = useStore();
  return (change: (settings: Settings) => Settings) =>
    void store
      .updateSettings(change)
      .catch((error: unknown) => toast(errorMessage(error), "danger"));
}

/** 对局页设置: the page's three settings panels under one 40px bar, folded until the bar is clicked
 *  (in memory for the run, `AppStore.liveSettingsOpen`). Folded, the panels stay drawn but hidden,
 *  so every row's `data-setting` is in the page: a jump to one opens the fold first
 *  (`shell/spotlight.ts`, `UNFOLD_EVENT`). */
export function LiveSettings() {
  const t = useT();
  const store = useStore();
  const open = useObservable(store.liveSettingsOpen);
  const body = useId();
  const holds = useId();
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const element = root.current;
    if (!element) return undefined;
    const unfold = () => store.liveSettingsOpen.set(true);
    element.addEventListener(UNFOLD_EVENT, unfold);
    return () => element.removeEventListener(UNFOLD_EVENT, unfold);
  }, [store]);
  return (
    // Not a landmark: the bar names what it folds, and the board's regions stay the page's only ones.
    <div ref={root} data-fold={open ? "open" : "closed"} className="mt-4 flex flex-col gap-3">
      {/* Named by its title, what it holds its description, so a screen reader keeps the two apart. */}
      <button
        type="button"
        aria-label={t("live.settings")}
        aria-describedby={holds}
        aria-expanded={open}
        aria-controls={body}
        onClick={() => {
          // The hidden rows stay mounted, so folding must release the keyboard explicitly.
          if (open) stopRecording();
          store.liveSettingsOpen.set(!open);
        }}
        className="flex h-10 w-full min-w-0 items-center gap-2 rounded-10 bg-surface px-3.5 text-left transition-shadow duration-150 hairline hover:shadow-[0_0_0_1px_var(--border-strong)]"
      >
        <ChevronRight
          size={14}
          strokeWidth={2}
          aria-hidden
          className={cx(
            "shrink-0 text-fg-subtle transition-transform duration-150",
            open && "rotate-90",
          )}
        />
        <span className="shrink-0 text-[13px] font-medium text-fg">{t("live.settings")}</span>
        <span id={holds} className="min-w-0 truncate text-[12px] text-fg-subtle">
          {[t("details.title"), t("postGameReport.title"), t("wegame.title")].join(" · ")}
        </span>
      </button>
      <div id={body} hidden={!open} className="flex flex-col gap-3">
        <DetailsPanel />
        <PostGamePanel />
        <WegamePanel />
      </div>
    </div>
  );
}

/** 对局 › 对局详情: its shortcut, how it shows the panel once one is set, and the rights a game
 *  started from WeGame needs for it. */
export function DetailsPanel() {
  const t = useT();
  return (
    <Panel eyebrow={t("details.title")}>
      <DetailsHotkeyRows />
    </Panel>
  );
}

/** How long the report stays, as the core keeps it (`PostGameSettings::HIDE_AFTER`). */
const HIDE_AFTER = ["10", "15", "30", "60"] as const;
type HideAfter = (typeof HIDE_AFTER)[number];

/** 对局 › 赛后战报: its switch (on by default), and how long the report stays once it is on. */
export function PostGamePanel() {
  const t = useT();
  const save = useSave();
  const { enabled, hideAfter } = useSettings().general.postGame;
  const set = (change: Partial<PostGameSettings>) =>
    save((settings) => ({
      ...settings,
      general: { ...settings.general, postGame: { ...settings.general.postGame, ...change } },
    }));
  const shown = String(hideAfter);
  return (
    <Panel eyebrow={t("postGameReport.title")}>
      <Row
        label={t("postGameReport.switch")}
        help={t("postGameReport.switchHint")}
        spot="general.postGame"
        setting="general.postGame"
      >
        <Toggle
          checked={enabled}
          onChange={(on) => set({ enabled: on })}
          label={t("postGameReport.switch")}
        />
      </Row>
      {enabled && (
        <Row
          setting="general.postGameHide"
          label={t("postGameReport.hide")}
          help={t("postGameReport.hideHint")}
        >
          <Segmented<HideAfter>
            size="sm"
            label={t("postGameReport.hide")}
            value={HIDE_AFTER.find((value) => value === shown) ?? null}
            onChange={(value) => set({ hideAfter: Number(value) })}
            options={HIDE_AFTER.map((value) => ({
              value,
              label: t("common.seconds", { n: value }),
            }))}
          />
        </Row>
      )}
    </Panel>
  );
}

/** The WeGame login as the core says it is: its words, its lamp, and what can be done from it.
 *  `null` with the feature on is the moment before the core has looked. */
function wegameStatus(
  status: WegameStatus | null,
  t: Translate,
  language: string,
): { label: string; hint: string; tone: LampTone; logIn: boolean; logOut: boolean } {
  if (!status)
    return {
      label: t("wegame.status.starting"),
      hint: t("wegame.statusHint.starting"),
      tone: "idle",
      logIn: false,
      logOut: false,
    };
  switch (status.state) {
    case "loggedOut":
      return {
        label: t("wegame.status.loggedOut"),
        hint: t("wegame.statusHint.loggedOut"),
        tone: "off",
        logIn: true,
        logOut: false,
      };
    case "loggedIn":
      return {
        label: t("wegame.status.loggedIn"),
        hint: t("wegame.statusHint.loggedIn"),
        tone: "ok",
        logIn: false,
        logOut: true,
      };
    case "expired":
      return {
        label: t("wegame.status.expired"),
        hint: t("wegame.statusHint.expired"),
        tone: "warn",
        logIn: true,
        logOut: true,
      };
    case "paused": {
      const time = new Date(status.until).toLocaleTimeString(language, {
        hour: "2-digit",
        minute: "2-digit",
      });
      return {
        label: t("wegame.status.paused", { time }),
        hint: t("wegame.statusHint.paused"),
        tone: "warn",
        logIn: false,
        logOut: true,
      };
    }
    case "incompatible":
      return {
        label: t("wegame.status.incompatible"),
        hint: t("wegame.statusHint.incompatible"),
        tone: "danger",
        logIn: false,
        logOut: true,
      };
  }
}

/** 对局 › WeGame 生涯数据, experimental: what it shows and what it risks (the plan's words, which the
 *  owner may change), the risk folded into one 风险说明 line that opens it, open by itself while the
 *  switch asks to confirm it; the switch, on only once the risk is confirmed; then the login's status,
 *  登录 WeGame (or 重新登录) and 退出登录. Turning it off logs out first and says whether the login's
 *  data is gone. */
export function WegamePanel() {
  const t = useT();
  const language = useLanguage();
  const store = useStore();
  const save = useSave();
  const on = useSettings().experimental.wegame;
  const status = useLive((snapshot) => snapshot.wegame);
  const [confirming, setConfirming] = useState(false);
  const [riskOpen, setRiskOpen] = useState(false);
  const riskId = useId();
  const [loggingIn, setLoggingIn] = useState(false);
  const [loggingOut, setLoggingOut] = useState(false);
  const setOn = (wegame: boolean) =>
    save((settings) => ({ ...settings, experimental: { ...settings.experimental, wegame } }));
  const run = async (busy: (on: boolean) => void, work: () => Promise<void>) => {
    busy(true);
    try {
      await work();
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      busy(false);
    }
  };
  const logOut = async () => {
    const removed = await store.backend.call("wegame_logout");
    toast(t(removed ? "wegame.loggedOutRemoved" : "wegame.loggedOutHeld"), removed ? "ok" : "info");
  };
  const turn = (next: boolean) => {
    if (next) {
      // What is confirmed is the risk: it shows while the switch asks.
      setConfirming(true);
      setRiskOpen(true);
    } else if (confirming) setConfirming(false);
    else
      void run(setLoggingOut, async () => {
        try {
          await logOut();
        } finally {
          setOn(false);
        }
      });
  };
  const shown = wegameStatus(status, t, language);
  return (
    <Panel
      eyebrow={t("wegame.title")}
      right={<Badge tone="warning">{t("loadout.experimental")}</Badge>}
    >
      <div className="flex flex-col gap-1.5 border-b border-border pb-3 text-[12px] leading-5 text-fg-muted">
        <p>{t("wegame.about")}</p>
        <button
          type="button"
          aria-expanded={riskOpen}
          aria-controls={riskId}
          onClick={() => setRiskOpen((value) => !value)}
          className="inline-flex items-center gap-1.5 self-start rounded-4 text-warning hover:brightness-110"
        >
          <TriangleAlert size={13} strokeWidth={2} aria-hidden className="shrink-0" />
          {t("wegame.riskToggle")}
          <ChevronDown
            size={12}
            strokeWidth={2}
            aria-hidden
            className={cx("transition-transform duration-150", riskOpen && "rotate-180")}
          />
        </button>
        <p id={riskId} hidden={!riskOpen} className="pl-[19px] text-warning">
          {t("wegame.risk")}
        </p>
      </div>
      <Row
        label={t("wegame.title")}
        help={t("wegame.switchHint")}
        spot="experimental.wegame"
        setting="experimental.wegame"
      >
        <Toggle
          checked={on || confirming}
          disabled={loggingOut}
          onChange={turn}
          label={t("wegame.title")}
        />
      </Row>
      {confirming && !on && (
        <div className="flex flex-col gap-2.5 border-b border-border py-3">
          <p className="text-[12.5px] leading-5 text-fg">{t("wegame.confirmText")}</p>
          <span className="flex gap-2">
            <Button
              size="sm"
              variant="primary"
              onClick={() => {
                setConfirming(false);
                setOn(true);
              }}
            >
              {t("wegame.confirm")}
            </Button>
            <Button size="sm" variant="ghost" onClick={() => setConfirming(false)}>
              {t("common.cancel")}
            </Button>
          </span>
        </div>
      )}
      {on && (
        <Row label={t("wegame.status")} help={shown.hint} group>
          <span className="flex items-center gap-2 text-[12.5px] text-fg">
            <Lamp tone={shown.tone} size={6} />
            {shown.label}
          </span>
          {shown.logIn && (
            <Button
              size="sm"
              icon={LogIn}
              loading={loggingIn}
              onClick={() =>
                void run(setLoggingIn, async () => {
                  await store.backend.call("wegame_login");
                })
              }
            >
              {status?.state === "expired" ? t("wegame.relogin") : t("wegame.login")}
            </Button>
          )}
          {shown.logOut && (
            <Button
              size="sm"
              variant="ghost"
              icon={LogOut}
              loading={loggingOut}
              onClick={() => void run(setLoggingOut, logOut)}
            >
              {t("wegame.logout")}
            </Button>
          )}
        </Row>
      )}
    </Panel>
  );
}
