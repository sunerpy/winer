// 设置 › 通用 › 分享图: where the share dialog starts each time it opens, kept in the history's
// settings (`HistorySettings::share`).
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { demoBackend } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../lib/store";
import { Toaster } from "../../ui";
import { ComebackHotkeyRow } from "./HotkeyRow";
import { SettingsDialog } from "./SettingsDialog";

async function openGeneral(section: "general" | "experimental" = "general") {
  const backend = demoBackend();
  const call = vi.spyOn(backend, "call");
  const store = new AppStore(backend);
  await store.start();
  render(
    <StoreContext value={store}>
      <SettingsDialog
        section={section}
        onSection={() => undefined}
        onClose={() => undefined}
        onOpenUpdate={() => undefined}
      />
      <Toaster closeLabel="关闭" />
    </StoreContext>,
  );
  return { call, store, dialog: screen.getByRole("dialog", { name: zhCN["settings.title"] }) };
}

describe("settings › 通用 › 对局详情", () => {
  it("starts off, switches on with Ctrl+` in one click, then offers its two modes", async () => {
    const user = userEvent.setup();
    const { call, store, dialog } = await openGeneral();
    const row = within(dialog).getByRole("group", { name: zhCN["details.hotkey"] });
    expect(within(row).getByText(zhCN["social.hotkeyOff"])).toBeVisible();
    expect(
      within(dialog).queryByRole("radiogroup", { name: zhCN["details.mode"] }),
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

    const modes = await within(dialog).findByRole("radiogroup", { name: zhCN["details.mode"] });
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
    const { store, dialog } = await openGeneral();
    await store.updateSettings((value) => ({
      ...value,
      automation: {
        ...value.automation,
        callout: { ...value.automation.callout, hotkey: "Ctrl+Backquote" },
      },
    }));
    const row = within(dialog).getByRole("group", { name: zhCN["details.hotkey"] });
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

describe("the other shortcuts never take match details' combination", () => {
  it("refuses it in the window's row and in a quick chat row, and changes neither", async () => {
    const { call, store, dialog } = await openGeneral();
    await store.updateSettings((value) => ({
      ...value,
      general: { ...value.general, detailsHotkey: "Ctrl+Backquote" },
    }));
    const windowRow = within(dialog).getByRole("group", { name: zhCN["social.hotkey"] });
    fireEvent.click(within(windowRow).getByRole("button", { name: zhCN["social.hotkeyChange"] }));
    fireEvent.keyDown(window, { code: "Backquote", key: "`", ctrlKey: true });
    expect(await within(windowRow).findByText(zhCN["details.hotkeyTaken"])).toBeVisible();
    fireEvent.keyDown(window, { code: "Escape", key: "Escape" });
    cleanup();

    // The Quick chat page's rows refuse it as well.
    render(
      <StoreContext value={store}>
        <ComebackHotkeyRow all={false} />
      </StoreContext>,
    );
    const team = screen.getByRole("group", { name: zhCN["comeback.hotkey"] });
    fireEvent.click(within(team).getByRole("button", { name: zhCN["social.hotkeyRecord"] }));
    fireEvent.keyDown(window, { code: "Backquote", key: "`", ctrlKey: true });
    expect(await within(team).findByText(zhCN["details.hotkeyTaken"])).toBeVisible();
    const general = store.settings.get()?.general;
    expect(general?.hotkey, "the window's own is kept").toBe("Alt+Backquote");
    expect(general?.detailsHotkey).toBe("Ctrl+Backquote");
    expect(store.settings.get()?.comeback.hotkey).toBeNull();
    expect(call).not.toHaveBeenCalledWith(
      "set_settings",
      expect.objectContaining({
        settings: expect.objectContaining({
          general: expect.objectContaining({ hotkey: "Ctrl+Backquote" }),
        }),
      }),
    );
  });
});

describe("settings › 通用 › 分享图", () => {
  it("starts with my name, no other names and the personal card, and saves each switch", async () => {
    const user = userEvent.setup();
    const { call, store, dialog } = await openGeneral();
    expect(within(dialog).getByRole("heading", { name: zhCN["settings.share"] })).toBeVisible();
    const own = within(dialog).getByRole("switch", { name: zhCN["settings.share.ownName"] });
    const others = within(dialog).getByRole("switch", { name: zhCN["settings.share.otherNames"] });
    const card = within(dialog).getByRole("radiogroup", { name: zhCN["settings.share.card"] });
    const choice = (label: "share.card.personal" | "share.card.full") =>
      within(card).getByRole("radio", { name: zhCN[label] });
    expect(own).toHaveAttribute("aria-checked", "true");
    expect(others).toHaveAttribute("aria-checked", "false");
    expect(choice("share.card.personal")).toHaveAttribute("aria-checked", "true");

    // Each change keeps the others and the history's own switch as they were.
    const saved = (share: object) =>
      waitFor(() =>
        expect(call).toHaveBeenCalledWith("set_settings", {
          settings: expect.objectContaining({
            history: { hideCustomGames: true, share, store: { enabled: true, capMb: 256 } },
          }),
        }),
      );
    await user.click(others);
    await saved({ ownName: true, otherNames: true, card: "personal" });
    await user.click(choice("share.card.full"));
    await saved({ ownName: true, otherNames: true, card: "full" });
    await user.click(own);
    await saved({ ownName: false, otherNames: true, card: "full" });
    expect(store.settings.get()?.history.share).toEqual({
      ownName: false,
      otherNames: true,
      card: "full",
    });
    expect(own).toHaveAttribute("aria-checked", "false");
    expect(choice("share.card.full")).toHaveAttribute("aria-checked", "true");
  });
});

describe("settings › 实验功能 › WeGame 生涯数据", () => {
  it("is off, says what it risks, and comes on only once that is confirmed", async () => {
    const user = userEvent.setup();
    const { call, store, dialog } = await openGeneral("experimental");
    expect(within(dialog).getByText(zhCN["wegame.risk"])).toBeVisible();
    const toggle = within(dialog).getByRole("switch", { name: zhCN["wegame.title"] });
    expect(toggle).toHaveAttribute("aria-checked", "false");
    expect(within(dialog).queryByText(zhCN["wegame.status"]), "no login while off").toBeNull();

    await user.click(toggle);
    expect(within(dialog).getByText(zhCN["wegame.confirmText"])).toBeVisible();
    expect(call).not.toHaveBeenCalledWith("set_settings", expect.anything());
    await user.click(within(dialog).getByRole("button", { name: zhCN["common.cancel"] }));
    expect(within(dialog).queryByText(zhCN["wegame.confirmText"])).toBeNull();
    expect(store.settings.get()?.experimental.wegame).toBe(false);

    await user.click(toggle);
    await user.click(within(dialog).getByRole("button", { name: zhCN["wegame.confirm"] }));
    await waitFor(() => expect(store.settings.get()?.experimental.wegame).toBe(true));
    expect(within(dialog).getByText(zhCN["wegame.status.starting"])).toBeVisible();

    // The core's word on the login, as it changes.
    store.live.set({ ...store.live.get(), wegame: { state: "loggedOut" } });
    expect(await within(dialog).findByText(zhCN["wegame.status.loggedOut"])).toBeVisible();
    expect(
      within(dialog).queryByRole("button", { name: zhCN["wegame.logout"] }),
      "nothing to log out of",
    ).toBeNull();
    await user.click(within(dialog).getByRole("button", { name: zhCN["wegame.login"] }));
    expect(call).toHaveBeenCalledWith("wegame_login");

    store.live.set({ ...store.live.get(), wegame: { state: "expired" } });
    expect(await within(dialog).findByText(zhCN["wegame.status.expired"])).toBeVisible();
    expect(within(dialog).getByRole("button", { name: zhCN["wegame.relogin"] })).toBeVisible();

    store.live.set({ ...store.live.get(), wegame: { state: "incompatible" } });
    expect(await within(dialog).findByText(zhCN["wegame.status.incompatible"])).toBeVisible();
    expect(within(dialog).getByText(zhCN["wegame.statusHint.incompatible"])).toBeVisible();
    expect(within(dialog).queryByRole("button", { name: zhCN["wegame.relogin"] })).toBeNull();

    store.live.set({ ...store.live.get(), wegame: { state: "loggedIn" } });
    expect(await within(dialog).findByText(zhCN["wegame.status.loggedIn"])).toBeVisible();
    await user.click(within(dialog).getByRole("button", { name: zhCN["wegame.logout"] }));
    expect(call).toHaveBeenCalledWith("wegame_logout");
    expect(await screen.findByText(zhCN["wegame.loggedOutRemoved"])).toBeInTheDocument();
  });

  it("logs out before it goes off, and says when the old login data is still in use", async () => {
    const user = userEvent.setup();
    const { call, store, dialog } = await openGeneral("experimental");
    await store.updateSettings((value) => ({
      ...value,
      experimental: { ...value.experimental, wegame: true },
    }));
    store.live.set({ ...store.live.get(), wegame: { state: "loggedIn" } });
    const toggle = within(dialog).getByRole("switch", { name: zhCN["wegame.title"] });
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
