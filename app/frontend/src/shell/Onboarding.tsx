// The shell's side of onboarding: reads the record, shows the usage statistics' one-time notice, the
// new-features introduction, a Star prompt or the WeChat card when `nextPrompt` says one may show,
// closes them when champ select or a game begins, and keeps the title bar's 还有 N 项新功能 for the
// rest of the run. `prompts.ts` holds the rules.
import { Sparkles, X } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";

import { errorMessage } from "../lib/backend";
import { useT } from "../lib/i18n";
import { useObservable } from "../lib/observable";
import { useLive, useOnboarding, useStore } from "../lib/store";
import { WhatsNewDialog } from "../whats-new/WhatsNewDialog";
import {
  MANIFEST_ENTRIES,
  RELEASES,
  type ReleaseNotes,
  type Target,
  compareVersions,
  entriesOf,
  releaseOf,
} from "../whats-new/releases";
import { dismissToast, toast } from "../ui";
import {
  LONG_USE_UPTIME_MS,
  type Leave,
  interrupts,
  nextPrompt,
  phaseKnown,
  resumeAt,
  shares,
  typing,
} from "./prompts";
import { StarDialog, starToast } from "./StarPrompt";
import { TelemetryNotice } from "./TelemetryNotice";
import { WechatCard } from "./WechatPrompt";

interface Introduction {
  /** Tells two openings apart: each starts over at `start`. */
  id: number;
  releases: ReleaseNotes[];
  title: string;
  earlier: boolean;
  start: number;
  /** Shown by itself after an update (or resumed from the title bar), not from 设置 › 关于. */
  automatic: boolean;
}

function focused(): boolean {
  return document.visibilityState === "visible" && document.hasFocus();
}

/** Another dialog is open (settings, the update, a share card …), or the user is typing. */
function occupied(): boolean {
  return document.querySelector('[role="dialog"]') !== null || typing(document.activeElement);
}

export interface OnboardingPrompts {
  /** The title bar's note, while the introduction was left unfinished. */
  pill: ReactNode;
  /** The usage statistics' notice, the introduction, the Star dialog and the WeChat card. */
  layers: ReactNode;
  /** 设置 › 关于 › 新功能介绍: every bundled version, on the running one's first page. */
  openAll: () => void;
  /** A jump elsewhere (the search, a toast's link): the introduction is left as by 去看看, its
   *  note resuming after the page it was on, and the Star dialog and the WeChat card close. */
  close: () => void;
}

export function useOnboardingPrompts({
  go,
}: {
  /** 去看看: closes nothing itself; opens the page or the settings section and lights it. */
  go: (target: Target) => void;
}): OnboardingPrompts {
  const t = useT();
  const store = useStore();
  const phase = useLive((snapshot) => snapshot.phase);
  const known = useLive(phaseKnown);
  const onboarding = useOnboarding();
  const shared = useObservable(shares);
  const [intro, setIntro] = useState<Introduction | null>(null);
  const [pill, setPill] = useState<(Introduction & { total: number }) | null>(null);
  const [starDialog, setStarDialog] = useState(false);
  const [notice, setNotice] = useState(false);
  const [wechatCard, setWechatCard] = useState(false);
  const [version, setVersion] = useState<string | null>(null);
  const [tick, setTick] = useState(0);
  const openings = useRef(0);
  const page = useRef(0);
  const started = useRef(Date.now());
  // One prompt by itself a run; `asking` covers the wait for the core's answer.
  const shownThisRun = useRef(false);
  // The statistics notice showed this run: only the introduction may still follow it.
  const noticeShownThisRun = useRef(false);
  const asking = useRef(false);
  const starToastId = useRef<number | null>(null);
  // A share card went out and has not been answered by a prompt or the caps.
  const sharePending = useRef(false);
  const sharesSeen = useRef(shared);

  const reload = useCallback(() => void store.loadOnboarding(MANIFEST_ENTRIES), [store]);

  // The record at start, again with every phase (the core counts a game before announcing its
  // end) and whenever the window comes back to the front.
  useEffect(() => {
    reload();
  }, [reload, phase]);
  useEffect(() => {
    window.addEventListener("focus", reload);
    return () => window.removeEventListener("focus", reload);
  }, [reload]);
  useEffect(() => {
    void store.backend
      .call("get_app_info")
      .then((info) => setVersion(info.version))
      .catch(() => undefined);
  }, [store]);

  // Whatever may change the answer asks again: the focus, a dialog opening or closing, a field
  // taking the focus, the minute after the start.
  useEffect(() => {
    const again = () => setTick((value) => value + 1);
    window.addEventListener("focus", again);
    window.addEventListener("blur", again);
    document.addEventListener("visibilitychange", again);
    document.addEventListener("focusin", again);
    document.addEventListener("focusout", again);
    const observer =
      typeof MutationObserver === "function" ? new MutationObserver(again) : undefined;
    observer?.observe(document.body, { childList: true });
    const minute = setTimeout(again, LONG_USE_UPTIME_MS - (Date.now() - started.current) + 50);
    return () => {
      window.removeEventListener("focus", again);
      window.removeEventListener("blur", again);
      document.removeEventListener("visibilitychange", again);
      document.removeEventListener("focusin", again);
      document.removeEventListener("focusout", again);
      observer?.disconnect();
      clearTimeout(minute);
    };
  }, []);
  useEffect(() => {
    if (shared === sharesSeen.current) return;
    sharesSeen.current = shared;
    sharePending.current = true;
    reload();
  }, [shared, reload]);

  // The introduction as last drawn, for the ways out that close it.
  const introNow = useRef(intro);
  introNow.current = intro;
  /** Closes the introduction left on page `at` of `total`; an automatic one leaves the title bar's
   *  note where there is more to see. */
  const leave = useCallback((at: number, total: number, how: Leave) => {
    const open = introNow.current;
    if (open?.automatic) {
      const next = resumeAt(at, total, how);
      setPill(next === null ? null : { ...open, start: next, total });
    }
    setIntro(null);
  }, []);

  // Champ select, the queue or a game closes whatever is open; it counted as shown already.
  useEffect(() => {
    if (!interrupts(phase)) return;
    const open = introNow.current;
    if (open) leave(page.current, entriesOf(open.releases).length, "interrupted");
    setStarDialog(false);
    setNotice(false);
    setWechatCard(false);
    if (starToastId.current !== null) dismissToast(starToastId.current);
    starToastId.current = null;
  }, [phase, leave]);

  const titleOf = (versions: string[], since: string | null) =>
    versions.length === 1 && versions[0]
      ? t("whatsNew.title", { version: versions[0] })
      : since
        ? t("whatsNew.titleSince", { version: since })
        : t("whatsNew.titleAll");

  // The decision.
  useEffect(() => {
    if (!onboarding || intro || starDialog || notice || wechatCard || asking.current) return;
    if (
      sharePending.current &&
      (shownThisRun.current || !onboarding.starMoments.includes("shared"))
    )
      sharePending.current = false;
    const prompt = nextPrompt({
      phase,
      known,
      focused: focused(),
      busy: occupied(),
      uptimeMs: Date.now() - started.current,
      shownThisRun: shownThisRun.current,
      noticeShownThisRun: noticeShownThisRun.current,
      telemetryNoticeDue: onboarding.telemetryNotice,
      whatsNewDue: onboarding.whatsNew.versions.some((due) => releaseOf(due)),
      starMoments: onboarding.starMoments,
      shared: sharePending.current,
      wechatDue: onboarding.wechat,
    });
    if (!prompt) return;
    if (prompt.kind === "telemetry") {
      noticeShownThisRun.current = true;
      setNotice(true);
      // Seen the moment it shows, however it is closed: ✕, Esc and the scrim count as 知道了.
      void store.backend
        .call("mark_telemetry_notice_seen")
        .catch(() => undefined)
        .finally(reload);
      return;
    }
    if (prompt.kind === "whatsNew") {
      shownThisRun.current = true;
      const releases = onboarding.whatsNew.versions.flatMap((due) => releaseOf(due) ?? []);
      setIntro({
        id: ++openings.current,
        releases,
        title: titleOf(
          releases.map((release) => release.version),
          onboarding.whatsNew.since,
        ),
        earlier: onboarding.whatsNew.earlier,
        start: 0,
        automatic: true,
      });
      // Seen the moment it shows, whether or not it is read to its end.
      void store.backend
        .call("mark_whats_new_seen")
        .catch(() => undefined)
        .finally(reload);
      return;
    }
    if (prompt.kind === "wechat") {
      // Recorded as shown the moment the caps allow it, whatever the answer.
      asking.current = true;
      void store.backend
        .call("record_wechat_prompt")
        .catch(() => false)
        .then((allowed) => {
          asking.current = false;
          reload();
          if (!allowed || interrupts(store.live.get().phase)) return;
          shownThisRun.current = true;
          setWechatCard(true);
        });
      return;
    }
    const { moment, form } = prompt;
    asking.current = true;
    void store.backend
      .call("record_star_prompt", { moment })
      .catch(() => false)
      .then((allowed) => {
        asking.current = false;
        if (moment === "shared") sharePending.current = false;
        reload();
        if (!allowed || interrupts(store.live.get().phase)) return;
        shownThisRun.current = true;
        if (form === "dialog") setStarDialog(true);
        else starToastId.current = starToast(store, t, moment);
      });
    // `tick` stands for everything read from the page itself: focus, dialogs, typing, the clock.
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `titleOf` follows `t`
  }, [onboarding, phase, known, tick, intro, starDialog, notice, wechatCard, store, t, reload]);

  const close = useCallback(() => {
    const open = introNow.current;
    if (open) leave(page.current, entriesOf(open.releases).length, "go");
    setStarDialog(false);
    setNotice(false);
    setWechatCard(false);
  }, [leave]);

  const openAll = useCallback(() => {
    const releases = RELEASES.slice(0, 5);
    const entries = entriesOf(releases);
    // The newest version not newer than the running one; a test build bundling the next opens on it.
    const own =
      releases.find((release) => version && compareVersions(release.version, version) <= 0) ??
      releases[0];
    const start = Math.max(
      0,
      entries.findIndex((entry) => entry.release === own),
    );
    setIntro({
      id: ++openings.current,
      releases,
      title:
        releases.length === 1 && releases[0]
          ? t("whatsNew.title", { version: releases[0].version })
          : t("whatsNew.titleAll"),
      earlier: false,
      start,
      automatic: false,
    });
  }, [t, version]);

  const quiet = !interrupts(phase);
  const remaining = pill ? pill.total - pill.start : 0;
  return {
    pill:
      pill && quiet && remaining > 0 ? (
        <span className="inline-flex h-7 items-center gap-1 rounded-6 bg-accent-soft pr-1 pl-2 text-[12px] font-medium text-accent-text">
          <button
            type="button"
            onClick={() => {
              setIntro({ ...pill, id: ++openings.current });
              setPill(null);
            }}
            className="inline-flex items-center gap-1.5 hover:brightness-110"
          >
            <Sparkles size={14} strokeWidth={2} aria-hidden />
            {t("whatsNew.remaining", { n: remaining })}
          </button>
          <button
            type="button"
            aria-label={t("whatsNew.remainingHide")}
            title={t("whatsNew.remainingHide")}
            onClick={() => setPill(null)}
            className="grid size-5 place-items-center rounded-4 hover-wash"
          >
            <X size={12} strokeWidth={2} />
          </button>
        </span>
      ) : null,
    layers: (
      <>
        {notice && <TelemetryNotice onClose={() => setNotice(false)} />}
        {intro && (
          <WhatsNewDialog
            key={intro.id}
            releases={intro.releases}
            title={intro.title}
            earlier={intro.earlier}
            current={version}
            start={intro.start}
            againHint={intro.automatic}
            onPage={(at) => {
              page.current = at;
            }}
            onLeave={leave}
            onGo={(target, at, total) => {
              leave(at, total, "go");
              go(target);
            }}
            onReleases={() =>
              void store.backend
                .call("open_releases")
                .catch((error: unknown) => toast(errorMessage(error), "danger"))
            }
          />
        )}
        {starDialog && onboarding && (
          <StarDialog
            days={onboarding.days}
            games={onboarding.games}
            onClose={() => setStarDialog(false)}
          />
        )}
        {wechatCard && <WechatCard onClose={() => setWechatCard(false)} />}
      </>
    ),
    openAll,
    close,
  };
}
