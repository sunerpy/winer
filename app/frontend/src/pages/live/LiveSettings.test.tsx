// The Live page's own settings, under the board and outside the connection check, folded under
// 对局页设置: 对局详情's shortcut and how it shows, 赛后战报, and WeGame 生涯数据, experimental, on only
// once its risk is confirmed.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { demoBackend } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../lib/store";
import { Toaster } from "../../ui";
import { UNFOLD_EVENT } from "../../shell/spotlight";
import { LivePage } from "../Live";

/** The Live page with no client connected: the board's place says so, the settings are there,
 *  unfolded with their bar's click unless `folded`. `shown` swaps the page for another and back,
 *  as a page switch does. */
async function openLive({ folded = false }: { folded?: boolean } = {}) {
  const backend = demoBackend();
  const call = vi.spyOn(backend, "call");
  const store = new AppStore(backend);
  await store.start();
  store.live.set({ ...store.live.get(), connection: { status: "searching" } });
  const tree = (shown: boolean) => (
    <StoreContext value={store}>
      {shown ? <LivePage /> : <p>elsewhere</p>}
      <Toaster closeLabel="关闭" />
    </StoreContext>
  );
  const { container, rerender } = render(tree(true));
  if (!folded) fireEvent.click(bar());
  return { call, store, page: container, shown: (shown: boolean) => rerender(tree(shown)) };
}

/** 对局页设置's bar: the one button that folds the page's settings. */
const bar = () => screen.getByRole("button", { name: new RegExp(`^${zhCN["live.settings"]}`) });

describe("对局页设置", () => {
  it("folds the page's three settings panels under one bar, closed by default", async () => {
    const user = userEvent.setup();
    const { page } = await openLive({ folded: true });
    expect(bar()).toHaveAttribute("aria-expanded", "false");
    // The bar says what it holds.
    for (const key of ["details.title", "postGameReport.title", "wegame.title"] as const)
      expect(bar()).toHaveTextContent(zhCN[key]);
    // Named by its title alone, what it holds read after it as its description, not run into it.
    expect(bar()).toHaveAccessibleName(zhCN["live.settings"]);
    expect(bar()).toHaveAccessibleDescription(
      [zhCN["details.title"], zhCN["postGameReport.title"], zhCN["wegame.title"]].join(" · "),
    );
    // Folded, the rows are kept in the page (so a jump finds them) but not shown.
    for (const id of ["general.detailsHotkey", "general.postGame", "experimental.wegame"]) {
      const row = page.querySelector(`[data-setting="${id}"]`);
      expect(row, id).not.toBeNull();
      expect(row, id).not.toBeVisible();
    }
    expect(screen.queryByRole("switch", { name: zhCN["postGameReport.switch"] })).toBeNull();
    const body = document.getElementById(bar().getAttribute("aria-controls") ?? "");
    expect(body).not.toBeNull();

    await user.click(bar());
    expect(bar()).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("switch", { name: zhCN["postGameReport.switch"] })).toBeVisible();
    expect(
      within(page).getByRole("heading", { level: 2, name: zhCN["wegame.title"] }),
    ).toBeVisible();
    await user.click(bar());
    expect(bar()).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByRole("switch", { name: zhCN["postGameReport.switch"] })).toBeNull();
  });

  it("stays open across a page switch for this run only", async () => {
    const user = userEvent.setup();
    const { store, shown } = await openLive({ folded: true });
    await user.click(bar());
    shown(false);
    expect(
      screen.queryByRole("button", { name: new RegExp(`^${zhCN["live.settings"]}`) }),
    ).toBeNull();
    shown(true);
    expect(bar(), "kept in memory for the run").toHaveAttribute("aria-expanded", "true");
    // Nothing is saved: a new run (a new store) starts folded.
    expect(store.settings.get()).not.toHaveProperty("live");
    const next = new AppStore(demoBackend());
    expect(next.liveSettingsOpen.get()).toBe(false);
  });

  it("opens for what asks to land inside it (the spotlight's unfold)", async () => {
    const { page } = await openLive({ folded: true });
    const row = page.querySelector(`[data-setting="general.postGame"]`) as HTMLElement;
    const fold = row.closest("[data-fold]") as HTMLElement;
    expect(fold).toHaveAttribute("data-fold", "closed");
    act(() => {
      fold.dispatchEvent(new Event(UNFOLD_EVENT));
    });
    expect(fold).toHaveAttribute("data-fold", "open");
    expect(bar()).toHaveAttribute("aria-expanded", "true");
    expect(row).toBeVisible();
  });
});

describe("对局's own settings", () => {
  it("are drawn without a client, under what says one is needed", async () => {
    const { page } = await openLive();
    const offline = within(page).getByText(zhCN["live.offline"]);
    const details = within(page).getByRole("heading", { level: 2, name: zhCN["details.title"] });
    const wegame = within(page).getByRole("heading", { level: 2, name: zhCN["wegame.title"] });
    expect(
      offline.compareDocumentPosition(details) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
    expect(details.compareDocumentPosition(wegame) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    for (const id of ["general.detailsHotkey", "experimental.wegame"])
      expect(page.querySelector(`[data-setting="${id}"]`), id).not.toBeNull();
    // WeGame's is badged experimental, as the item sets' panel is.
    const panel = wegame.closest("div.rounded-10") as HTMLElement;
    expect(within(panel).getByText(zhCN["loadout.experimental"])).toBeVisible();
  });
});

describe("对局 › 对局详情", () => {
  it("starts off, switches on with Ctrl+` in one click, then offers its two modes", async () => {
    const user = userEvent.setup();
    const { call, store, page } = await openLive();
    const row = within(page).getByRole("group", { name: zhCN["details.hotkey"] });
    expect(within(row).getByText(zhCN["social.hotkeyOff"])).toBeVisible();
    expect(
      within(page).queryByRole("radiogroup", { name: zhCN["details.mode"] }),
      "no mode to choose while it is off",
    ).toBeNull();

    await user.click(within(row).getByRole("button", { name: "使用 Ctrl+`" }));
    await waitFor(() =>
      expect(call).toHaveBeenCalledWith("set_settings", {
        settings: expect.objectContaining({
          general: expect.objectContaining({
            detailsHotkey: "Ctrl+Backquote",
            detailsMode: "hold",
          }),
        }),
      }),
    );
    expect(within(row).queryByRole("button", { name: "使用 Ctrl+`" })).toBeNull();

    const modes = await within(page).findByRole("radiogroup", { name: zhCN["details.mode"] });
    expect(within(modes).getByRole("radio", { name: zhCN["details.modeHold"] })).toHaveAttribute(
      "aria-checked",
      "true",
    );
    await user.click(within(modes).getByRole("radio", { name: zhCN["details.modeToggle"] }));
    await waitFor(() => expect(store.settings.get()?.general.detailsMode).toBe("toggle"));
    expect(store.settings.get()?.general.detailsHotkey, "the shortcut stays").toBe(
      "Ctrl+Backquote",
    );
  });

  it("offers no one-click combination another shortcut holds", async () => {
    const user = userEvent.setup();
    const { store, page } = await openLive();
    await store.updateSettings((value) => ({
      ...value,
      automation: {
        ...value.automation,
        callout: { ...value.automation.callout, hotkey: "Ctrl+Backquote" },
      },
    }));
    const row = within(page).getByRole("group", { name: zhCN["details.hotkey"] });
    await waitFor(() =>
      expect(within(row).queryByRole("button", { name: "使用 Ctrl+`" })).toBeNull(),
    );
    expect(within(row).getByRole("button", { name: zhCN["social.hotkeyRecord"] })).toBeVisible();
    await user.click(within(row).getByRole("button", { name: zhCN["social.hotkeyRecord"] }));
    fireEvent.keyDown(window, { code: "Backquote", key: "`", ctrlKey: true });
    expect(await within(row).findByText(zhCN["callout.hotkeyTakenByCallout"])).toBeVisible();
    expect(store.settings.get()?.general.detailsHotkey).toBeNull();
  });
});

describe("对局 › WeGame 生涯数据", () => {
  it("is off, says what it risks in one line that opens it, and comes on only once that is confirmed", async () => {
    const user = userEvent.setup();
    const { call, store, page } = await openLive();
    // The risk is one warning line, a button that shows the whole text.
    const risk = within(page).getByRole("button", { name: zhCN["wegame.riskToggle"] });
    expect(risk).toHaveAttribute("aria-expanded", "false");
    expect(risk).toHaveClass("text-warning");
    expect(within(page).getByText(zhCN["wegame.risk"])).not.toBeVisible();
    await user.click(risk);
    expect(risk).toHaveAttribute("aria-expanded", "true");
    expect(within(page).getByText(zhCN["wegame.risk"])).toBeVisible();
    await user.click(risk);
    expect(within(page).getByText(zhCN["wegame.risk"])).not.toBeVisible();
    const toggle = within(page).getByRole("switch", { name: zhCN["wegame.title"] });
    expect(toggle).toHaveAttribute("aria-checked", "false");
    expect(within(page).queryByText(zhCN["wegame.status"]), "no login while off").toBeNull();

    // Asked to confirm, the risk it confirms is shown by itself.
    await user.click(toggle);
    expect(within(page).getByText(zhCN["wegame.confirmText"])).toBeVisible();
    expect(within(page).getByText(zhCN["wegame.risk"])).toBeVisible();
    expect(risk).toHaveAttribute("aria-expanded", "true");
    expect(call).not.toHaveBeenCalledWith("set_settings", expect.anything());
    await user.click(within(page).getByRole("button", { name: zhCN["common.cancel"] }));
    expect(within(page).queryByText(zhCN["wegame.confirmText"])).toBeNull();
    expect(store.settings.get()?.experimental.wegame).toBe(false);

    await user.click(toggle);
    await user.click(within(page).getByRole("button", { name: zhCN["wegame.confirm"] }));
    await waitFor(() => expect(store.settings.get()?.experimental.wegame).toBe(true));
    expect(within(page).getByText(zhCN["wegame.status.starting"])).toBeVisible();

    // The core's word on the login, as it changes.
    store.live.set({ ...store.live.get(), wegame: { state: "loggedOut" } });
    expect(await within(page).findByText(zhCN["wegame.status.loggedOut"])).toBeVisible();
    expect(
      within(page).queryByRole("button", { name: zhCN["wegame.logout"] }),
      "nothing to log out of",
    ).toBeNull();
    await user.click(within(page).getByRole("button", { name: zhCN["wegame.login"] }));
    expect(call).toHaveBeenCalledWith("wegame_login");

    store.live.set({ ...store.live.get(), wegame: { state: "expired" } });
    expect(await within(page).findByText(zhCN["wegame.status.expired"])).toBeVisible();
    expect(within(page).getByRole("button", { name: zhCN["wegame.relogin"] })).toBeVisible();

    store.live.set({ ...store.live.get(), wegame: { state: "incompatible" } });
    expect(await within(page).findByText(zhCN["wegame.status.incompatible"])).toBeVisible();
    expect(within(page).getByText(zhCN["wegame.statusHint.incompatible"])).toBeVisible();
    expect(within(page).queryByRole("button", { name: zhCN["wegame.relogin"] })).toBeNull();

    store.live.set({ ...store.live.get(), wegame: { state: "loggedIn" } });
    expect(await within(page).findByText(zhCN["wegame.status.loggedIn"])).toBeVisible();
    await user.click(within(page).getByRole("button", { name: zhCN["wegame.logout"] }));
    expect(call).toHaveBeenCalledWith("wegame_logout");
    expect(await screen.findByText(zhCN["wegame.loggedOutRemoved"])).toBeInTheDocument();
  });

  it("logs out before it goes off, and says when the old login data is still in use", async () => {
    const user = userEvent.setup();
    const { call, store, page } = await openLive();
    await store.updateSettings((value) => ({
      ...value,
      experimental: { ...value.experimental, wegame: true },
    }));
    store.live.set({ ...store.live.get(), wegame: { state: "loggedIn" } });
    const toggle = within(page).getByRole("switch", { name: zhCN["wegame.title"] });
    await waitFor(() => expect(toggle).toHaveAttribute("aria-checked", "true"));
    call.mockClear();
    // The first call the switch makes: WebView2 still holds the old folder.
    call.mockImplementationOnce(async () => false as never);
    await user.click(toggle);
    expect(await screen.findByText(zhCN["wegame.loggedOutHeld"])).toBeInTheDocument();
    await waitFor(() => expect(store.settings.get()?.experimental.wegame).toBe(false));
    const order = call.mock.calls.map(([command]) => command);
    expect(order.indexOf("wegame_logout")).toBeGreaterThanOrEqual(0);
    expect(order.indexOf("wegame_logout")).toBeLessThan(order.indexOf("set_settings"));
  });
});

describe("对局 › 赛后战报", () => {
  it("sits between 对局详情 and WeGame, on by default for 15 s, and keeps the time chosen", async () => {
    const user = userEvent.setup();
    const { call, store, page } = await openLive();
    const heading = (name: string) => within(page).getByRole("heading", { level: 2, name });
    const report = heading(zhCN["postGameReport.title"]);
    const follows = (first: Element, then: Element) =>
      Boolean(first.compareDocumentPosition(then) & Node.DOCUMENT_POSITION_FOLLOWING);
    expect(follows(heading(zhCN["details.title"]), report)).toBe(true);
    expect(follows(report, heading(zhCN["wegame.title"]))).toBe(true);
    for (const id of ["general.postGame", "general.postGameHide"])
      expect(page.querySelector(`[data-setting="${id}"]`), id).not.toBeNull();

    const toggle = within(page).getByRole("switch", { name: zhCN["postGameReport.switch"] });
    expect(toggle).toHaveAttribute("aria-checked", "true");
    expect(within(page).getByText(zhCN["postGameReport.switchHint"])).toBeVisible();
    const times = within(page).getByRole("radiogroup", { name: zhCN["postGameReport.hide"] });
    expect(
      within(times)
        .getAllByRole("radio")
        .map((radio) => radio.textContent),
    ).toEqual(["10 秒", "15 秒", "30 秒", "60 秒"]);
    expect(within(times).getByRole("radio", { name: "15 秒" })).toHaveAttribute(
      "aria-checked",
      "true",
    );

    await user.click(within(times).getByRole("radio", { name: "30 秒" }));
    await waitFor(() => expect(store.settings.get()?.general.postGame.hideAfter).toBe(30));
    expect(call).toHaveBeenCalledWith("set_settings", {
      settings: expect.objectContaining({
        general: expect.objectContaining({ postGame: { enabled: true, hideAfter: 30 } }),
      }),
    });

    // Off, the report never shows: how long it would stay is not asked.
    await user.click(toggle);
    await waitFor(() =>
      expect(store.settings.get()?.general.postGame).toEqual({ enabled: false, hideAfter: 30 }),
    );
    expect(
      within(page).queryByRole("radiogroup", { name: zhCN["postGameReport.hide"] }),
    ).toBeNull();
  });
});
