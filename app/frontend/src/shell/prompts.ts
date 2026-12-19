// The schedule of winer's interruptions, the usage statistics' one-time notice (使用统计), the
// new-features introduction (新功能介绍), the GitHub Star invitation and the WeChat card (关注 winer
// 的公众号): at most one shows by itself in a run, in that order (the notice alone lets the
// introduction follow it in the same run), only while the window is in front,
// nothing else is open or being typed in, and the client is idle, in a lobby or at the end of a game
// (the notice at rest alone: idle, no client, or a lobby; the Star's dialog and the WeChat card idle
// alone, a minute after the start). The core keeps the caps (crates/core/src/onboarding.rs); this
// decides the moment.
import type { Phase, Snapshot, StarMoment } from "@winer/shared";

import { Observable } from "../lib/observable";

/** 用了一段时间's dialog and the WeChat card wait this long after the window started. */
export const LONG_USE_UPTIME_MS = 60_000;
/** The Star toasts stay this long, held while the pointer is over them. */
export const STAR_TOAST_MS = 20_000;

/** Where a prompt may come: no client or idle, a lobby, the end of a game. */
export function quietPhase(phase: Phase): boolean {
  return phase === "None" || phase === "Lobby" || phase === "EndOfGame";
}

/** Whether the phase is the client's own: no client is running, or a live connection has read it.
 *  Otherwise it reads `None` without meaning idle: a client winer cannot read (`accessDenied`, when
 *  UAC may restart winer any moment), one not answering yet (the core reads the phase before it
 *  says `connected`), and a connection just lost, whose player goes before its phase. */
export function phaseKnown(snapshot: Pick<Snapshot, "connection" | "me">): boolean {
  const { status } = snapshot.connection;
  return status === "searching" || (status === "connected" && snapshot.me !== null);
}

/** At rest, where the usage statistics' notice may come: no client or idle, or a lobby. */
export function restPhase(phase: Phase): boolean {
  return phase === "None" || phase === "Lobby";
}

/** Where an open prompt closes by itself, and the title bar's note hides: from the queue on, the
 *  ready check, champ select, the game and a reconnect. */
export function interrupts(phase: Phase): boolean {
  return !quietPhase(phase);
}

export interface PromptState {
  phase: Phase;
  /** `phase` is the client's own (`phaseKnown`). */
  known: boolean;
  /** The window is shown and has the focus. */
  focused: boolean;
  /** Another dialog is open, or the focus is in a text field. */
  busy: boolean;
  /** Since the window started. */
  uptimeMs: number;
  /** A prompt other than the statistics notice has shown by itself in this run already. */
  shownThisRun: boolean;
  /** The statistics notice has shown in this run: the introduction may still follow it, nothing
   *  else. */
  noticeShownThisRun: boolean;
  /** The usage statistics' notice is due: a build that sends, its notice not shown yet. */
  telemetryNoticeDue: boolean;
  /** The core has versions to introduce. */
  whatsNewDue: boolean;
  /** The Star moments the core's caps allow now. */
  starMoments: readonly StarMoment[];
  /** A share card went out (copied, saved, or copied for WeChat or QQ) and has not been answered. */
  shared: boolean;
  /** The WeChat card's caps allow it now. */
  wechatDue: boolean;
}

export type Prompt =
  | { kind: "telemetry" }
  | { kind: "whatsNew" }
  | { kind: "star"; moment: StarMoment; form: "toast" | "dialog" }
  | { kind: "wechat" };

/** What may show now, if anything. */
export function nextPrompt(state: PromptState): Prompt | null {
  if (state.shownThisRun || !state.focused || state.busy) return null;
  if (!state.known || !quietPhase(state.phase)) return null;
  // The notice goes before everything else, at rest; while it waits, nothing takes its turn.
  // Shown once a run at most, whether or not the core's record of it has caught up yet.
  if (state.telemetryNoticeDue && !state.noticeShownThisRun)
    return restPhase(state.phase) ? { kind: "telemetry" } : null;
  if (state.whatsNewDue) return { kind: "whatsNew" };
  // After the notice the introduction alone, so an upgrade is not met by a third prompt.
  if (state.noticeShownThisRun) return null;
  const allowed = (moment: StarMoment) => state.starMoments.includes(moment);
  // The two toasts come while the user looks at what just happened: a card sent, a first game.
  if (state.shared && allowed("shared")) return { kind: "star", moment: "shared", form: "toast" };
  if (allowed("firstSuccess")) return { kind: "star", moment: "firstSuccess", form: "toast" };
  // The dialog, the one that asks properly, only at rest: idle, and not as winer starts.
  const settled = state.phase === "None" && state.uptimeMs >= LONG_USE_UPTIME_MS;
  if (allowed("longUse") && settled) return { kind: "star", moment: "longUse", form: "dialog" };
  // The WeChat card last, at rest alone, like the Star's dialog: never in a lobby or at a game's end.
  if (state.wechatDue && settled) return { kind: "wechat" };
  return null;
}

/** How the introduction was left. */
export type Leave = "done" | "close" | "go" | "interrupted";

/** The page the title bar's 还有 N 项新功能 resumes from, the introduction having been left on page
 *  `at` of `total`, or `null` for no note: read to its end, or left on its last page. Champ select
 *  cuts the page short, so it resumes there; any other way out resumes after it. */
export function resumeAt(at: number, total: number, leave: Leave): number | null {
  if (leave === "done") return null;
  const next = leave === "interrupted" ? at : at + 1;
  return next < total ? next : null;
}

/** Counts the share cards that went out (`noteShared`): the Star invitation's 分享战报后. */
export const shares = new Observable(0);

/** A share card went out: copied as an image, saved, or copied for WeChat or QQ. */
export function noteShared(): void {
  shares.update((count) => count + 1);
}

/** The focus is in somewhere one types. */
export function typing(element: Element | null): boolean {
  if (!(element instanceof HTMLElement)) return false;
  if (element.isContentEditable) return true;
  if (element instanceof HTMLTextAreaElement || element instanceof HTMLSelectElement) return true;
  if (!(element instanceof HTMLInputElement)) return false;
  return !["button", "checkbox", "radio", "range", "submit", "reset", "color", "file"].includes(
    element.type,
  );
}
