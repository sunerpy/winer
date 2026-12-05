// 设置 › 通用 › 分享图: where the share dialog starts each time it opens, kept in the history's
// settings (`HistorySettings::share`).
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { demoBackend } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../lib/store";
import { ComebackHotkeyRow } from "./HotkeyRow";
import { SettingsDialog } from "./SettingsDialog";

async function openGeneral() {
  const backend = demoBackend();
  const call = vi.spyOn(backend, "call");
  const store = new AppStore(backend);
  await store.start();
  render(
    <StoreContext value={store}>
      <SettingsDialog
        section="general"
        onSection={() => undefined}
        onClose={() => undefined}
        onOpenUpdate={() => undefined}
      />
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

  it("offers to keep the panel up over full screen as an experiment, disabled without a shortcut", async () => {
    const user = userEvent.setup();
    const { call, store, dialog } = await openGeneral();
    const label = within(dialog).getByText(zhCN["details.fullScreenForce"]);
    expect(
      within(label).getByText(zhCN["loadout.experimental"]),
      "marked experimental",
    ).toBeVisible();
    expect(within(dialog).getByText(zhCN["details.fullScreenForceHint"])).toBeVisible();
    const force = () =>
      within(dialog).getByRole("switch", { name: zhCN["details.fullScreenForce"] });
    const saved = (on: boolean) =>
      expect(call).toHaveBeenCalledWith("set_settings", {
        settings: expect.objectContaining({
          general: expect.objectContaining({ detailsFullScreenForce: on }),
        }),
      });
    expect(force()).toHaveAttribute("aria-checked", "false");
    expect(force(), "nothing to keep up without a shortcut").toBeDisabled();
    fireEvent.click(force());
    // A click that went through would have changed the store at once; its save comes later.
    expect(store.settings.get()?.general.detailsFullScreenForce, "the click did nothing").toBe(
      false,
    );
    expect(force()).toHaveAttribute("aria-checked", "false");

    const row = within(dialog).getByRole("group", { name: zhCN["details.hotkey"] });
    await user.click(within(row).getByRole("button", { name: "使用 Ctrl+`" }));
    await waitFor(() => expect(force()).toBeEnabled());
    await user.click(force());
    await waitFor(() => saved(true));
    await waitFor(() => expect(force()).toHaveAttribute("aria-checked", "true"));
    const general = store.settings.get()?.general;
    expect(general?.detailsHotkey, "the shortcut stays").toBe("Ctrl+Backquote");
    expect(general?.detailsMode, "and the mode").toBe("hold");

    await user.click(force());
    await waitFor(() => expect(store.settings.get()?.general.detailsFullScreenForce).toBe(false));
    expect(force()).toHaveAttribute("aria-checked", "false");

    await user.click(within(row).getByRole("button", { name: zhCN["social.hotkeyClear"] }));
    await waitFor(() => expect(force(), "the shortcut cleared").toBeDisabled());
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
          settings: expect.objectContaining({ history: { hideCustomGames: true, share } }),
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
