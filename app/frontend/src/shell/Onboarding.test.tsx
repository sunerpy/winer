// The whole window's onboarding against the demo client: when the introduction, the Star prompts and
// the WeChat card show, what closes them, the title bar's note, 去看看's jump, 设置 › 关于's rows and
// the 开始使用 card.
import type { Connection, Event, Phase } from "@winer/shared";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { App } from "../App";
import type { Backend } from "../lib/backend";
import { type DemoOnboarding, demoBackend } from "../lib/demo";
import { translate } from "../lib/i18n";
import { zhCN } from "../lib/i18n/zh-CN";
import { clearToasts } from "../ui";
import { RELEASES } from "../whats-new/releases";
import { noteShared } from "./prompts";

const VERSION = RELEASES[0]?.version ?? "";
const TITLE = `winer ${VERSION} 新功能`;
const TOTAL = (RELEASES[0]?.highlights.length ?? 0) + 1;

let rev = 10_000;

/** The demo client with its events in the test's hand; `telemetryServer` false is a build without
 *  a statistics server. */
function demo(onboarding: Partial<DemoOnboarding> = {}, telemetryServer = true) {
  const base = demoBackend({ onboarding, telemetryServer });
  const through = base.call.bind(base) as (command: string, ...args: unknown[]) => Promise<unknown>;
  const call = vi.spyOn(base, "call");
  /** `command` allowed with the demo's record left as it was: the other prompt stays due, as if the
   *  core's three days between two asks did not hold it back, so only the window's one prompt a run
   *  does. */
  const allowAlone = (command: "record_star_prompt" | "record_wechat_prompt") =>
    call.mockImplementation(((name: string, ...args: unknown[]) =>
      name === command ? Promise.resolve(true) : through(name, ...args)) as never);
  const handlers = new Set<(event: Event) => void>();
  const backend: Backend = {
    ...base,
    onEvent: (handler) => {
      handlers.add(handler);
      const off = base.onEvent(handler);
      return () => {
        handlers.delete(handler);
        off();
      };
    },
  };
  const phase = (value: Phase) =>
    act(async () => {
      handlers.forEach((handler) =>
        handler({ type: "update", data: { rev: ++rev, patch: { key: "phase", value } } }),
      );
    });
  const connection = (value: Connection) =>
    act(async () => {
      handlers.forEach((handler) =>
        handler({ type: "update", data: { rev: ++rev, patch: { key: "connection", value } } }),
      );
    });
  return { backend, call, allowAlone, phase, connection };
}

async function start(
  onboarding: Partial<DemoOnboarding>,
  phase: Phase = "None",
  telemetryServer = true,
) {
  const client = demo(onboarding, telemetryServer);
  const user = userEvent.setup();
  render(<App backend={client.backend} />);
  await screen.findByRole("navigation", { name: zhCN["nav.label"] });
  // The demo opens in champ select; the client goes idle.
  await client.phase(phase);
  return { ...client, user };
}

/** Lets the window's reads of the record answer and its effects run. */
const settle = () => act(() => new Promise<void>((resolve) => setTimeout(resolve, 50)));

let focus: ReturnType<typeof vi.spyOn>;
beforeEach(() => {
  focus = vi.spyOn(document, "hasFocus").mockReturnValue(true);
});
afterEach(() => act(() => clearToasts()));

describe("新功能介绍 by itself", () => {
  it("shows once the client is idle, and counts as seen at once", async () => {
    const { call } = await start({ whatsNew: [VERSION] });
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    expect(within(dialog).getByText(`1 / ${TOTAL}`)).toBeVisible();
    await waitFor(() => expect(call).toHaveBeenCalledWith("mark_whats_new_seen"));
  });

  it("waits through champ select, and for the window to come to the front", async () => {
    const { phase } = await start({ whatsNew: [VERSION] }, "ChampSelect");
    focus.mockReturnValue(false);
    await phase("EndOfGame");
    expect(screen.queryByRole("dialog", { name: TITLE })).toBeNull();
    focus.mockReturnValue(true);
    act(() => {
      window.dispatchEvent(new FocusEvent("focus"));
    });
    expect(await screen.findByRole("dialog", { name: TITLE })).toBeVisible();
  });

  it("waits while winer cannot read the client's phase, or has not read it yet", async () => {
    const { call, connection, phase } = await start({ whatsNew: [VERSION] }, "ChampSelect");
    // An elevated client: the phase stays None, unread, and UAC may restart winer any moment.
    await connection({ status: "accessDenied" });
    await phase("None");
    await settle();
    expect(screen.queryByRole("dialog", { name: TITLE }), "access denied").toBeNull();
    await connection({ status: "connecting", port: 1 });
    await settle();
    expect(screen.queryByRole("dialog", { name: TITLE }), "not answering yet").toBeNull();
    expect(call).not.toHaveBeenCalledWith("mark_whats_new_seen");
    await connection({ status: "connected", port: 1, platformId: "HN1" });
    expect(await screen.findByRole("dialog", { name: TITLE })).toBeVisible();
  });

  it("waits for another dialog to close", async () => {
    const { phase, user } = await start({ whatsNew: [VERSION] }, "ChampSelect");
    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
    const settings = screen.getByRole("dialog", { name: zhCN["settings.title"] });
    await phase("None");
    expect(screen.queryByRole("dialog", { name: TITLE }), "the settings are open").toBeNull();
    await user.click(within(settings).getByRole("button", { name: zhCN["common.close"] }));
    expect(await screen.findByRole("dialog", { name: TITLE })).toBeVisible();
  });

  it("leaves 还有 N 项新功能 in the title bar, which resumes after the page left", async () => {
    const { user } = await start({ whatsNew: [VERSION] });
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    await user.click(within(dialog).getByRole("button", { name: zhCN["whatsNew.next"] }));
    await user.click(within(dialog).getByRole("button", { name: zhCN["common.close"] }));
    const note = await screen.findByRole("button", {
      name: new RegExp(`还有 ${TOTAL - 2} 项新功能`),
    });
    await user.click(note);
    const again = await screen.findByRole("dialog", { name: TITLE });
    expect(within(again).getByText(`3 / ${TOTAL}`)).toBeVisible();
    await user.click(within(again).getByRole("button", { name: zhCN["common.close"] }));
    await user.click(await screen.findByRole("button", { name: zhCN["whatsNew.remainingHide"] }));
    expect(screen.queryByRole("button", { name: /项新功能/ })).toBeNull();
  });

  it("closes when champ select begins, hides its note there, and resumes on the page cut short", async () => {
    const { phase, user } = await start({ whatsNew: [VERSION] });
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    await user.click(within(dialog).getByRole("button", { name: zhCN["whatsNew.next"] }));
    await phase("ReadyCheck");
    expect(screen.queryByRole("dialog", { name: TITLE })).toBeNull();
    expect(screen.queryByRole("button", { name: /项新功能/ })).toBeNull();
    await phase("ChampSelect");
    expect(screen.queryByRole("dialog", { name: TITLE }), "never again by itself").toBeNull();
    await phase("Lobby");
    await user.click(
      await screen.findByRole("button", { name: new RegExp(`还有 ${TOTAL - 1} 项新功能`) }),
    );
    expect(
      within(await screen.findByRole("dialog", { name: TITLE })).getByText(`2 / ${TOTAL}`),
    ).toBeVisible();
  });

  it("goes to a setting and lights its row up", async () => {
    const { user } = await start({ whatsNew: [VERSION] });
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    await user.click(within(dialog).getByRole("button", { name: zhCN["whatsNew.next"] }));
    await user.click(within(dialog).getByRole("button", { name: zhCN["whatsNew.go"] }));
    // Match details' shortcut lives on the Live page now, under the board.
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["live.title"]);
    expect(screen.queryByRole("dialog", { name: zhCN["settings.title"] })).toBeNull();
    const row = await screen.findByRole("group", { name: zhCN["details.hotkey"] });
    await waitFor(() => expect(row).toHaveAttribute("data-spotlit", "on"));
    expect(await screen.findByRole("button", { name: /项新功能/ })).toBeVisible();
  });

  it("goes to a page and lights its target up", async () => {
    const { user } = await start({ whatsNew: [VERSION] });
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    // 选人标签和信息卡 → 客户端增强 › 选人阶段队友面板.
    await user.click(within(dialog).getByRole("button", { name: zhCN["whatsNew.go"] }));
    expect(screen.queryByRole("dialog", { name: TITLE })).toBeNull();
    const toggle = await screen.findByRole("switch", { name: zhCN["plugin.teamPanel"] });
    await waitFor(() =>
      expect(toggle.closest("[data-spot]")).toHaveAttribute("data-spotlit", "on"),
    );
  });

  it("puts back the mode filter of the page it goes to, so its target is drawn", async () => {
    const { phase, user } = await start({ whatsNew: [VERSION] }, "ChampSelect");
    const nav = screen.getByRole("navigation", { name: zhCN["nav.label"] });
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.automation"] }));
    // 斗魂竞技场 has no rune page: 符文与召唤师技能, which holds 我的方案, is not drawn for it.
    const modes = screen.getByRole("radiogroup", { name: zhCN["auto.byMode"] });
    await user.click(within(modes).getByRole("radio", { name: zhCN["mode.arena"] }));
    expect(document.querySelector('[data-spot="action.forgetSetups"]')).toBeNull();
    await phase("None");
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    const rail = within(dialog).getByRole("navigation", { name: zhCN["whatsNew.list"] });
    await user.click(within(rail).getAllByRole("button").at(-1) as HTMLElement);
    // 我的方案、自动换心愿英雄和 WeGame 生涯数据, one of the other improvements: its 去看看.
    const setups = within(dialog)
      .getByText(zhCN["wn.0028.champSelect.title"])
      .closest("li") as HTMLElement;
    await user.click(within(setups).getByRole("button", { name: zhCN["whatsNew.go"] }));
    await waitFor(() =>
      expect(document.querySelector('[data-spot="action.forgetSetups"]')).toHaveAttribute(
        "data-spotlit",
        "on",
      ),
    );
    expect(within(modes).getByRole("radio", { name: zhCN["auto.byModeAll"] })).toHaveAttribute(
      "aria-checked",
      "true",
    );
  });

  it("closes for a jump from the search over it, which keeps its arrows to itself", async () => {
    const { user } = await start({ whatsNew: [VERSION] });
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    const box = await screen.findByRole("combobox", { name: zhCN["search.open"] });
    await user.type(box, "自动接受对局");
    // ← and → move in the field, not through the introduction under it.
    await user.keyboard("{ArrowLeft}{ArrowRight}{ArrowRight}");
    expect(within(dialog).getByText(`1 / ${TOTAL}`)).toBeVisible();
    await user.keyboard("{Enter}");
    expect(screen.queryByRole("dialog", { name: zhCN["search.open"] })).toBeNull();
    expect(screen.queryByRole("dialog", { name: TITLE })).toBeNull();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["nav.automation"]);
    const row = document.querySelector('[data-setting="automation.accept"]');
    await waitFor(() => expect(row).toHaveAttribute("data-spotlit", "on"));
    // Left by the jump, it resumes after the page it was on.
    expect(
      await screen.findByRole("button", { name: new RegExp(`还有 ${TOTAL - 1} 项新功能`) }),
    ).toBeVisible();
  });
});

describe("the Star invitation by itself", () => {
  it("asks after a share card, once its dialog has closed", async () => {
    const { call } = await start({ starMoments: ["shared"] });
    act(() => noteShared());
    expect(await screen.findByText(zhCN["star.sharedTitle"])).toBeVisible();
    expect(call).toHaveBeenCalledWith("record_star_prompt", { moment: "shared" });
  });

  it("does not ask in the run the introduction showed", async () => {
    const { call, user } = await start({ whatsNew: [VERSION], starMoments: ["shared"] });
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    await user.click(within(dialog).getByRole("button", { name: zhCN["common.close"] }));
    act(() => noteShared());
    await act(async () => {
      window.dispatchEvent(new FocusEvent("focus"));
    });
    expect(screen.queryByText(zhCN["star.sharedTitle"])).toBeNull();
    expect(call).not.toHaveBeenCalledWith("record_star_prompt", expect.anything());
  });

  it("asks after the first game at the end of game, and goes when the next queue starts", async () => {
    const { phase } = await start({ starMoments: ["firstSuccess"] }, "EndOfGame");
    expect(await screen.findByText(zhCN["star.firstTitle"])).toBeVisible();
    await phase("Matchmaking");
    await waitFor(() => expect(screen.queryByText(zhCN["star.firstTitle"])).toBeNull());
  });

  it("asks by its dialog when idle a minute after the start, its focus on 以后再说", async () => {
    await start({ starMoments: ["longUse"], days: 9, games: 23 });
    expect(screen.queryByRole("dialog", { name: zhCN["star.dialogTitle"] })).toBeNull();
    // The window's clock starts while `start` renders it: read after, a slow start (a loaded full
    // run takes over a second) still leaves the minute behind.
    vi.spyOn(Date, "now").mockReturnValue(Date.now() + 61_000);
    await act(async () => {
      window.dispatchEvent(new FocusEvent("focus"));
    });
    const dialog = await screen.findByRole("dialog", { name: zhCN["star.dialogTitle"] });
    // The dialog takes the focus in an effect, which may run after it is found.
    await waitFor(() =>
      expect(within(dialog).getByRole("button", { name: zhCN["star.later"] })).toHaveFocus(),
    );
  });
});

describe("the WeChat card by itself", () => {
  const CARD = zhCN["wechat.title"];
  /** A minute after the window started, as the card waits for, and the window asked again. */
  const aMinuteOn = () =>
    act(async () => {
      vi.spyOn(Date, "now").mockReturnValue(Date.now() + 61_000);
      window.dispatchEvent(new FocusEvent("focus"));
    });

  it("shows idle a minute after the start, counted as shown, its focus on 以后再说", async () => {
    const { call } = await start({ wechat: true });
    await settle();
    expect(screen.queryByRole("dialog", { name: CARD }), "not as winer starts").toBeNull();
    expect(call).not.toHaveBeenCalledWith("record_wechat_prompt");
    await aMinuteOn();
    const dialog = await screen.findByRole("dialog", { name: CARD });
    expect(call).toHaveBeenCalledWith("record_wechat_prompt");
    expect(within(dialog).getByText(zhCN["wechat.free"])).toBeVisible();
    await waitFor(() =>
      expect(within(dialog).getByRole("button", { name: zhCN["wechat.later"] })).toHaveFocus(),
    );
  });

  it("never comes in a lobby, at the end of a game, in the queue, champ select or a game", async () => {
    const { call, phase } = await start({ wechat: true }, "ChampSelect");
    await aMinuteOn();
    for (const value of [
      "ChampSelect",
      "Lobby",
      "Matchmaking",
      "ReadyCheck",
      "InProgress",
      "EndOfGame",
    ] as const) {
      await phase(value);
      await settle();
      expect(screen.queryByRole("dialog", { name: CARD }), value).toBeNull();
    }
    expect(call).not.toHaveBeenCalledWith("record_wechat_prompt");
    await phase("None");
    expect(await screen.findByRole("dialog", { name: CARD })).toBeVisible();
  });

  it("closes when the queue starts, and has counted as shown", async () => {
    const { call, phase } = await start({ wechat: true });
    await aMinuteOn();
    await screen.findByRole("dialog", { name: CARD });
    await phase("Matchmaking");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: CARD })).toBeNull());
    await phase("None");
    await settle();
    expect(screen.queryByRole("dialog", { name: CARD }), "one a run").toBeNull();
    expect(call.mock.calls.filter(([command]) => command === "record_wechat_prompt")).toHaveLength(
      1,
    );
  });

  it("stops for good on 已关注, and only closes on 以后再说", async () => {
    const { call, user } = await start({ wechat: true });
    await aMinuteOn();
    const dialog = await screen.findByRole("dialog", { name: CARD });
    await user.click(within(dialog).getByRole("button", { name: zhCN["wechat.followed"] }));
    expect(screen.queryByRole("dialog", { name: CARD })).toBeNull();
    expect(call).toHaveBeenCalledWith("wechat_followed");
    expect(await screen.findByText(zhCN["wechat.followedSaid"])).toBeVisible();
  });

  it("waits for the next run where the introduction showed", async () => {
    const { call, user } = await start({ whatsNew: [VERSION], wechat: true });
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    await user.click(within(dialog).getByRole("button", { name: zhCN["common.close"] }));
    await aMinuteOn();
    await settle();
    expect(screen.queryByRole("dialog", { name: CARD })).toBeNull();
    expect(call).not.toHaveBeenCalledWith("record_wechat_prompt");
  });

  it("waits for the next run where the Star's dialog showed", async () => {
    const { call, user } = await start({ starMoments: ["longUse"], wechat: true });
    await aMinuteOn();
    const star = await screen.findByRole("dialog", { name: zhCN["star.dialogTitle"] });
    await user.click(within(star).getByRole("button", { name: zhCN["star.later"] }));
    await act(async () => {
      window.dispatchEvent(new FocusEvent("focus"));
    });
    await settle();
    expect(screen.queryByRole("dialog", { name: CARD })).toBeNull();
    expect(call).not.toHaveBeenCalledWith("record_wechat_prompt");
  });

  it("does not ask for a Star in the run it showed", async () => {
    const { call } = await start({ wechat: true, starMoments: ["shared"] });
    await aMinuteOn();
    const dialog = await screen.findByRole("dialog", { name: CARD });
    fireEvent.keyDown(dialog, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: CARD })).toBeNull();
    act(() => noteShared());
    await act(async () => {
      window.dispatchEvent(new FocusEvent("focus"));
    });
    await settle();
    expect(screen.queryByText(zhCN["star.sharedTitle"])).toBeNull();
    expect(call).not.toHaveBeenCalledWith("record_star_prompt", expect.anything());
    expect(call).not.toHaveBeenCalledWith("wechat_followed");
  });

  it("holds a Star prompt back in the run it showed, even where the record would allow one", async () => {
    const { allowAlone, call } = await start({ wechat: true, starMoments: ["shared"] });
    allowAlone("record_wechat_prompt");
    await aMinuteOn();
    const dialog = await screen.findByRole("dialog", { name: CARD });
    fireEvent.keyDown(dialog, { key: "Escape" });
    act(() => noteShared());
    await act(async () => {
      window.dispatchEvent(new FocusEvent("focus"));
    });
    await settle();
    expect(screen.queryByText(zhCN["star.sharedTitle"])).toBeNull();
    expect(call).not.toHaveBeenCalledWith("record_star_prompt", expect.anything());
    expect(screen.queryByRole("dialog", { name: CARD }), "one a run").toBeNull();
    expect(call.mock.calls.filter(([command]) => command === "record_wechat_prompt")).toHaveLength(
      1,
    );
  });

  it("waits for the next run where a Star prompt showed, even where the record would allow it", async () => {
    const { allowAlone, call } = await start({ starMoments: ["shared"], wechat: true });
    allowAlone("record_star_prompt");
    act(() => noteShared());
    expect(await screen.findByText(zhCN["star.sharedTitle"])).toBeVisible();
    await aMinuteOn();
    await settle();
    expect(screen.queryByRole("dialog", { name: CARD })).toBeNull();
    expect(call).not.toHaveBeenCalledWith("record_wechat_prompt");
  });
});

describe("设置 › 关于", () => {
  it("opens the introduction again, with no note left when it closes", async () => {
    const { user } = await start({});
    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
    const settings = screen.getByRole("dialog", { name: zhCN["settings.title"] });
    await user.click(within(settings).getByRole("tab", { name: zhCN["settings.about"] }));
    await user.click(
      await within(settings).findByRole("button", { name: zhCN["settings.whatsNew"] }),
    );
    const dialog = await screen.findByRole("dialog", { name: TITLE });
    expect(screen.queryByRole("dialog", { name: zhCN["settings.title"] })).toBeNull();
    expect(within(dialog).queryByText(zhCN["whatsNew.again"])).toBeNull();
    await user.click(within(dialog).getByRole("button", { name: zhCN["common.close"] }));
    expect(screen.queryByRole("button", { name: /项新功能/ })).toBeNull();
  });

  it("shows the WeChat account's QR code between 交流群 and 支持 winer, never as a prompt", async () => {
    const { call, user } = await start({});
    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
    const settings = screen.getByRole("dialog", { name: zhCN["settings.title"] });
    await user.click(within(settings).getByRole("tab", { name: zhCN["settings.about"] }));
    const row = await waitFor(() => {
      const found = settings.querySelector<HTMLElement>('[data-setting="action.wechat"]');
      expect(found).not.toBeNull();
      return found as HTMLElement;
    });
    expect(within(row).getByText(zhCN["settings.wechat"])).toBeVisible();
    expect(
      within(row).getByText(translate("zh-CN", "settings.wechatHintNamed", { name: "六月水蓝" })),
    ).toBeVisible();
    const community = settings.querySelector('[data-setting="action.community"]') as HTMLElement;
    const support = within(settings).getByText(zhCN["settings.support"]);
    expect(community.compareDocumentPosition(row) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(row.compareDocumentPosition(support) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

    await user.click(within(row).getByRole("button", { name: zhCN["settings.wechatShow"] }));
    const qr = await screen.findByRole("dialog", { name: zhCN["wechat.title"] });
    expect(
      within(qr).getByRole("img", {
        name: translate("zh-CN", "wechat.qrAltNamed", { name: "六月水蓝" }),
      }),
    ).toBeVisible();
    expect(within(qr).getByText(zhCN["wechat.free"])).toBeVisible();
    // Nothing to answer, and nothing recorded.
    expect(within(qr).queryByRole("button", { name: zhCN["wechat.followed"] })).toBeNull();
    // Tab stays in it; Esc closes it alone, the settings stay open under it.
    await user.tab();
    expect(qr.contains(document.activeElement)).toBe(true);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: zhCN["wechat.title"] })).toBeNull();
    expect(screen.getByRole("dialog", { name: zhCN["settings.title"] })).toBeVisible();
    expect(call).not.toHaveBeenCalledWith("record_wechat_prompt");
    expect(call).not.toHaveBeenCalledWith("wechat_followed");
  });

  it("keeps 支持 winer, which thanks the user once GitHub opened", async () => {
    const { call, user } = await start({});
    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
    const settings = screen.getByRole("dialog", { name: zhCN["settings.title"] });
    await user.click(within(settings).getByRole("tab", { name: zhCN["settings.about"] }));
    expect(await within(settings).findByText(zhCN["settings.supportHint"])).toBeVisible();
    await user.click(within(settings).getByRole("button", { name: zhCN["settings.supportStar"] }));
    expect(call).toHaveBeenCalledWith("open_repo");
    expect(await within(settings).findByText(zhCN["settings.supportThanks"])).toBeVisible();
  });
});

describe("开始使用", () => {
  it("shows a new install's three steps, which lead to their pages", async () => {
    const { user } = await start({ welcome: true });
    const heading = await screen.findByRole("heading", { name: zhCN["welcome.eyebrow"] });
    const card = heading.closest("section, div.rounded-10") as HTMLElement;
    for (const step of ["welcome.step1", "welcome.step2", "welcome.step3"] as const)
      expect(within(card).getByRole("heading", { name: zhCN[step] })).toBeVisible();
    expect(within(card).getByText(zhCN["connection.connected"])).toBeVisible();
    await user.click(within(card).getByRole("button", { name: zhCN["welcome.step3Go"] }));
    expect(await screen.findByRole("switch", { name: zhCN["plugin.teamPanel"] })).toBeVisible();
  });

  it("goes for good with its ✕", async () => {
    const { call, user } = await start({ welcome: true });
    await user.click(await screen.findByRole("button", { name: zhCN["welcome.hide"] }));
    expect(screen.queryByRole("heading", { name: zhCN["welcome.eyebrow"] })).toBeNull();
    expect(call).toHaveBeenCalledWith("dismiss_welcome");
  });

  it("is not there for an update", async () => {
    await start({});
    await screen.findByRole("heading", { name: zhCN["overview.me"] });
    expect(screen.queryByRole("heading", { name: zhCN["welcome.eyebrow"] })).toBeNull();
  });
});

describe("使用统计's one-time notice", () => {
  const NOTICE = zhCN["telemetry.noticeTitle"];

  it("comes before 新功能介绍 at rest, counts as seen at once, and the introduction follows it", async () => {
    const { call, user } = await start({ whatsNew: [VERSION], telemetryNotice: true });
    const dialog = await screen.findByRole("dialog", { name: NOTICE });
    await waitFor(() => expect(call).toHaveBeenCalledWith("mark_telemetry_notice_seen"));
    expect(screen.queryByRole("dialog", { name: TITLE })).toBeNull();
    expect(within(dialog).getByText(zhCN["telemetry.sendId"])).toBeVisible();
    expect(within(dialog).getByText(zhCN["telemetry.noSend"])).toBeVisible();
    // It tells, it does not ask: 知道了 is its one button besides its links and the ✕.
    expect(within(dialog).queryByRole("switch")).toBeNull();
    expect(within(dialog).getByRole("button", { name: zhCN["telemetry.gotIt"] })).toHaveFocus();

    await user.click(within(dialog).getByRole("button", { name: zhCN["telemetry.showPayload"] }));
    const payload = await within(dialog).findByTestId("telemetry-payload");
    expect(payload).toHaveTextContent("POST https://stats.example.com/v1/beat");
    expect(payload).toHaveTextContent('"event":"beat"');
    await user.click(within(dialog).getByRole("button", { name: zhCN["telemetry.privacy"] }));
    expect(call).toHaveBeenCalledWith("open_docs", { page: "privacy" });

    await user.click(within(dialog).getByRole("button", { name: zhCN["telemetry.gotIt"] }));
    expect(screen.queryByRole("dialog", { name: NOTICE })).toBeNull();
    // The owner's choice (2026-12-19): the introduction comes in the same run, not at the next
    // start, which for a window in the tray may be days away.
    expect(
      await screen.findByRole("dialog", { name: TITLE }),
      "the introduction next",
    ).toBeVisible();
    await waitFor(() => expect(call).toHaveBeenCalledWith("mark_whats_new_seen"));
  });

  it("waits through champ select and the end of a game, then shows in a lobby", async () => {
    const { phase } = await start({ whatsNew: [VERSION], telemetryNotice: true }, "ChampSelect");
    await settle();
    expect(screen.queryByRole("dialog", { name: NOTICE })).toBeNull();
    await phase("EndOfGame");
    await settle();
    expect(screen.queryByRole("dialog", { name: NOTICE }), "not at the end of a game").toBeNull();
    expect(
      screen.queryByRole("dialog", { name: TITLE }),
      "nor the introduction in its place",
    ).toBeNull();
    await phase("Lobby");
    expect(await screen.findByRole("dialog", { name: NOTICE })).toBeVisible();
  });

  it("closes when champ select begins, seen all the same", async () => {
    const { call, phase } = await start({ telemetryNotice: true });
    await screen.findByRole("dialog", { name: NOTICE });
    await phase("ChampSelect");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: NOTICE })).toBeNull());
    expect(call).toHaveBeenCalledWith("mark_telemetry_notice_seen");
  });

  it("never shows in a build without a statistics server", async () => {
    const { call } = await start({ whatsNew: [VERSION], telemetryNotice: true }, "None", false);
    expect(
      await screen.findByRole("dialog", { name: TITLE }),
      "the introduction as before",
    ).toBeVisible();
    expect(screen.queryByRole("dialog", { name: NOTICE })).toBeNull();
    expect(call).not.toHaveBeenCalledWith("mark_telemetry_notice_seen");
  });
});
