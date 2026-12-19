import type { Me, Phase } from "@winer/shared";
import { describe, expect, it } from "vitest";

import {
  LONG_USE_UPTIME_MS,
  type PromptState,
  interrupts,
  nextPrompt,
  phaseKnown,
  quietPhase,
  resumeAt,
  typing,
} from "./prompts";

const AT_REST: PromptState = {
  phase: "None",
  known: true,
  focused: true,
  busy: false,
  uptimeMs: LONG_USE_UPTIME_MS,
  shownThisRun: false,
  noticeShownThisRun: false,
  telemetryNoticeDue: false,
  whatsNewDue: false,
  starMoments: [],
  shared: false,
  wechatDue: false,
};

const state = (change: Partial<PromptState>): PromptState => ({ ...AT_REST, ...change });

describe("the prompt schedule", () => {
  it("comes only while idle, in a lobby or at the end of a game", () => {
    const quiet: Phase[] = ["None", "Lobby", "EndOfGame"];
    const busy: Phase[] = [
      "Matchmaking",
      "ReadyCheck",
      "ChampSelect",
      "GameStart",
      "InProgress",
      "Reconnect",
      "WaitingForStats",
      "PreEndOfGame",
    ];
    for (const phase of quiet) {
      expect(quietPhase(phase), phase).toBe(true);
      expect(interrupts(phase), phase).toBe(false);
      expect(nextPrompt(state({ phase, whatsNewDue: true })), phase).toEqual({ kind: "whatsNew" });
    }
    for (const phase of busy) {
      expect(interrupts(phase), phase).toBe(true);
      expect(nextPrompt(state({ phase, whatsNewDue: true })), phase).toBeNull();
    }
  });

  it("waits until the phase is the client's: no client, or a connection that has read it", () => {
    expect(nextPrompt(state({ whatsNewDue: true, known: false }))).toBeNull();
    expect(nextPrompt(state({ starMoments: ["longUse"], known: false }))).toBeNull();
    expect(nextPrompt(state({ starMoments: ["shared"], shared: true, known: false }))).toBeNull();
    const me: Me = {
      puuid: "p",
      name: null,
      level: 30,
      iconId: 1,
      ranked: { solo: null, flex: null },
    };
    const connected = { status: "connected", port: 1, platformId: "HN1" } as const;
    expect(phaseKnown({ connection: { status: "searching" }, me: null }), "no client").toBe(true);
    expect(phaseKnown({ connection: connected, me })).toBe(true);
    expect(
      phaseKnown({ connection: { status: "accessDenied" }, me: null }),
      "an elevated client, unread",
    ).toBe(false);
    expect(
      phaseKnown({ connection: { status: "connecting", port: 1 }, me: null }),
      "a client not answering yet",
    ).toBe(false);
    expect(
      phaseKnown({ connection: connected, me: null }),
      "a connection just lost, about to be looked for again",
    ).toBe(false);
  });

  it("waits for the window in front, no other dialog and no typing", () => {
    expect(nextPrompt(state({ whatsNewDue: true, focused: false }))).toBeNull();
    expect(nextPrompt(state({ whatsNewDue: true, busy: true }))).toBeNull();
    expect(nextPrompt(state({ starMoments: ["shared"], shared: true, focused: false }))).toBeNull();
  });

  it("shows one prompt by itself a run, the introduction first", () => {
    expect(
      nextPrompt(state({ whatsNewDue: true, starMoments: ["longUse", "shared"], shared: true })),
    ).toEqual({ kind: "whatsNew" });
    expect(
      nextPrompt(state({ shownThisRun: true, starMoments: ["longUse", "shared"], shared: true })),
    ).toBeNull();
  });

  it("asks for a Star by a toast after a share card or the first game", () => {
    expect(nextPrompt(state({ starMoments: ["shared"], shared: true }))).toEqual({
      kind: "star",
      moment: "shared",
      form: "toast",
    });
    expect(nextPrompt(state({ starMoments: ["shared"], shared: false })), "no card went out").toBe(
      null,
    );
    expect(nextPrompt(state({ phase: "EndOfGame", starMoments: ["firstSuccess"] }))).toEqual({
      kind: "star",
      moment: "firstSuccess",
      form: "toast",
    });
    expect(nextPrompt(state({ shared: true, starMoments: [] })), "the caps say no").toBeNull();
  });

  it("asks by a dialog after a while of use, only idle and a minute after the start", () => {
    expect(nextPrompt(state({ starMoments: ["longUse"] }))).toEqual({
      kind: "star",
      moment: "longUse",
      form: "dialog",
    });
    expect(
      nextPrompt(state({ starMoments: ["longUse"], uptimeMs: LONG_USE_UPTIME_MS - 1 })),
    ).toBeNull();
    expect(nextPrompt(state({ starMoments: ["longUse"], phase: "Lobby" }))).toBeNull();
    expect(nextPrompt(state({ starMoments: ["longUse"], phase: "EndOfGame" }))).toBeNull();
  });

  it("tells about the usage statistics first, at rest only, and nothing else takes its turn", () => {
    const due = {
      telemetryNoticeDue: true,
      whatsNewDue: true,
      starMoments: ["longUse", "shared"] as const,
    };
    expect(nextPrompt(state({ ...due, shared: true }))).toEqual({ kind: "telemetry" });
    expect(nextPrompt(state({ ...due, phase: "Lobby" }))).toEqual({ kind: "telemetry" });
    expect(
      nextPrompt(state({ ...due, phase: "EndOfGame", shared: true })),
      "not at the end of a game, nor anything in its place",
    ).toBeNull();
    for (const phase of ["ChampSelect", "InProgress", "ReadyCheck"] as const)
      expect(nextPrompt(state({ ...due, phase })), phase).toBeNull();
    expect(nextPrompt(state({ ...due, focused: false })), "the window in the tray").toBeNull();
    expect(nextPrompt(state({ ...due, known: false }))).toBeNull();
    expect(nextPrompt(state({ ...due, busy: true }))).toBeNull();
    // Another prompt shown this run keeps everything for the next run.
    expect(nextPrompt(state({ ...due, shownThisRun: true }))).toBeNull();
    expect(nextPrompt(state({ ...due, telemetryNoticeDue: false }))).toEqual({ kind: "whatsNew" });
  });

  it("brings the introduction on right after the notice, in the same run, and nothing else", () => {
    // The notice closed: an upgrade's introduction follows at once rather than at the next start,
    // which for a window that lives in the tray may be days later, or after the next update.
    const after = { noticeShownThisRun: true, telemetryNoticeDue: false };
    expect(nextPrompt(state({ ...after, whatsNewDue: true }))).toEqual({ kind: "whatsNew" });
    expect(
      nextPrompt(state({ ...after, whatsNewDue: true, phase: "ChampSelect" })),
      "still only where a prompt may come",
    ).toBeNull();
    // The Star's and the WeChat card's turns stay for a later run.
    const uptimeMs = LONG_USE_UPTIME_MS;
    expect(
      nextPrompt(
        state({
          ...after,
          starMoments: ["firstSuccess", "longUse", "shared"],
          shared: true,
          uptimeMs,
        }),
      ),
    ).toBeNull();
    expect(nextPrompt(state({ ...after, wechatDue: true, uptimeMs }))).toBeNull();
    // The core's record may not have caught up yet: the notice, shown, never comes twice.
    expect(nextPrompt(state({ ...after, telemetryNoticeDue: true, whatsNewDue: true }))).toEqual({
      kind: "whatsNew",
    });
    expect(nextPrompt(state({ ...after, telemetryNoticeDue: true }))).toBeNull();
    // Once the introduction has shown too, this run has had its prompt.
    expect(nextPrompt(state({ ...after, whatsNewDue: true, shownThisRun: true }))).toBeNull();
  });

  it("suggests the WeChat account idle alone, a minute after the start, with nothing else open", () => {
    expect(nextPrompt(state({ wechatDue: true }))).toEqual({ kind: "wechat" });
    expect(nextPrompt(state({ wechatDue: false })), "the caps say no").toBeNull();
    expect(
      nextPrompt(state({ wechatDue: true, uptimeMs: LONG_USE_UPTIME_MS - 1 })),
      "not as winer starts",
    ).toBeNull();
    const elsewhere: Phase[] = [
      "Lobby",
      "EndOfGame",
      "Matchmaking",
      "ReadyCheck",
      "ChampSelect",
      "GameStart",
      "InProgress",
      "Reconnect",
      "WaitingForStats",
      "PreEndOfGame",
    ];
    for (const phase of elsewhere)
      expect(nextPrompt(state({ wechatDue: true, phase })), phase).toBeNull();
    expect(nextPrompt(state({ wechatDue: true, focused: false })), "in the tray").toBeNull();
    expect(nextPrompt(state({ wechatDue: true, busy: true })), "another dialog").toBeNull();
    expect(nextPrompt(state({ wechatDue: true, known: false })), "the phase unread").toBeNull();
  });

  it("puts the WeChat card after the notice, the introduction and the Star, one prompt a run", () => {
    const wechatDue = true;
    expect(nextPrompt(state({ wechatDue, telemetryNoticeDue: true }))).toEqual({
      kind: "telemetry",
    });
    expect(nextPrompt(state({ wechatDue, whatsNewDue: true }))).toEqual({ kind: "whatsNew" });
    expect(nextPrompt(state({ wechatDue, starMoments: ["longUse"] }))).toEqual({
      kind: "star",
      moment: "longUse",
      form: "dialog",
    });
    expect(nextPrompt(state({ wechatDue, starMoments: ["shared"], shared: true }))).toEqual({
      kind: "star",
      moment: "shared",
      form: "toast",
    });
    // A Star moment that cannot show now (no card went out) leaves the WeChat card its turn.
    expect(nextPrompt(state({ wechatDue, starMoments: ["shared"] }))).toEqual({ kind: "wechat" });
    expect(nextPrompt(state({ wechatDue, shownThisRun: true })), "one a run").toBeNull();
  });

  it("resumes the introduction after the page left, or on it when champ select cut it short", () => {
    expect(resumeAt(1, 7, "go")).toBe(2);
    expect(resumeAt(3, 7, "close")).toBe(4);
    expect(resumeAt(3, 7, "interrupted")).toBe(3);
    expect(resumeAt(6, 7, "close"), "left on its last page").toBeNull();
    expect(resumeAt(6, 7, "interrupted")).toBe(6);
    expect(resumeAt(2, 7, "done")).toBeNull();
  });

  it("tells a text field from a button", () => {
    const field = document.createElement("input");
    const box = document.createElement("input");
    box.type = "checkbox";
    expect(typing(field)).toBe(true);
    expect(typing(box)).toBe(false);
    expect(typing(document.createElement("textarea"))).toBe(true);
    expect(typing(document.createElement("button"))).toBe(false);
    expect(typing(null)).toBe(false);
  });
});
