// The settings dialog: winer's own settings (外观, 通用, 关于) and 评级, the one feature setting it
// keeps; 通用's shortcut, which takes no other shortcut's combination; and the line for whoever
// looks there for what moved to the pages in 0.0.28.
import type { UpdateStatus } from "@winer/shared";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { demoBackend } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../lib/store";
import { Toaster } from "../../ui";
import { ComebackHotkeyRow } from "./HotkeyRow";
import { SettingsDialog } from "./SettingsDialog";

async function openGeneral(section: "appearance" | "general" | "about" = "general") {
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

describe("settings › 外观", () => {
  it("keeps theme, accent, artwork and client overrides independent across keyboard and pointer changes", async () => {
    const { dialog, store } = await openGeneral("appearance");
    const themes = within(within(dialog).getByRole("radiogroup", { name: "主题" }));
    expect(themes.getAllByRole("radio")).toHaveLength(14);
    expect(themes.getByRole("radio", { name: "海克斯" })).toBeChecked();
    const chosen = themes.getByRole("radio", { name: "极光" });
    expect(chosen.querySelector("[data-theme=aurora][data-cover=aurora]")).not.toBeNull();
    fireEvent.click(chosen);
    const covers = within(within(dialog).getByRole("radiogroup", { name: "名片封面" }));
    expect(covers.getAllByRole("radio")).toHaveLength(11);
    fireEvent.keyDown(covers.getByRole("radio", { checked: true }), { key: "ArrowRight" });
    expect(covers.getByRole("radio", { name: "净雪之月" })).toHaveFocus();
    const client = within(dialog).getByRole("combobox", { name: "客户端主题" });
    fireEvent.change(client, { target: { value: "arcade" } });
    fireEvent.click(within(dialog).getByRole("radio", { name: "青" }));
    fireEvent.keyDown(chosen, { key: "ArrowRight" });
    await waitFor(() =>
      expect(store.settings.get()?.appearance).toMatchObject({
        theme: "mist",
        cover: "moon",
        clientTheme: "arcade",
        accent: "teal",
      }),
    );
    expect(themes.getByRole("radio", { name: "青岚" })).toHaveFocus();
    fireEvent.change(client, { target: { value: "" } });
    await waitFor(() => expect(store.settings.get()?.appearance.clientTheme).toBeNull());
  });
});

describe("settings › 关于 › 下载源", () => {
  it("saves the source independently of automatic checks and keeps a verified download", async () => {
    const { call, store, dialog } = await openGeneral("about");
    const source = within(within(dialog).getByRole("radiogroup", { name: "下载源" }));
    const auto = source.getByRole("radio", { name: "自动（Cloudflare 优先）" });
    const github = source.getByRole("radio", { name: "GitHub" });
    expect(auto).toBeChecked();
    expect(dialog).toHaveTextContent(/签名校验未通过时，改从 GitHub 再试一次.*仍未通过时停止更新/);
    const toggle = within(dialog).getByRole("switch", { name: zhCN["settings.autoUpdate"] });
    fireEvent.click(toggle);
    fireEvent.click(github);
    await waitFor(() =>
      expect(call).toHaveBeenCalledWith("set_settings", {
        settings: expect.objectContaining({
          general: expect.objectContaining({ autoUpdate: false, updateSource: "github" }),
        }),
      }),
    );
    expect(github).toBeChecked();
    const ready = { state: "ready", version: "0.0.31" } as const;
    act(() => store.update.set(ready));
    fireEvent.keyDown(github, { key: "ArrowLeft" });
    await waitFor(() => expect(store.settings.get()?.general.updateSource).toBe("auto"));
    expect(store.update.get()).toEqual(ready);
    expect(toggle).not.toBeChecked();
    expect(call).not.toHaveBeenCalledWith("check_update");
    expect(call).not.toHaveBeenCalledWith("install_update");
  });

  it("locks the source only while an update is in progress", async () => {
    const { store, dialog } = await openGeneral("about");
    const radios = within(within(dialog).getByRole("radiogroup", { name: "下载源" })).getAllByRole(
      "radio",
    );
    const version = "0.0.31";
    const locked: UpdateStatus[] = [
      { state: "checking" },
      { state: "downloading", version, received: 4, total: 10 },
      { state: "installing", version },
    ];
    for (const status of locked) {
      act(() => store.update.set(status));
      for (const radio of radios) expect(radio, status.state).toBeDisabled();
    }
    const unlocked: UpdateStatus[] = [
      { state: "idle" },
      { state: "upToDate", version, checkedAt: 1 },
      { state: "available", version, current: "0.0.30", date: null, notes: null },
      { state: "ready", version },
      { state: "failed", message: "update signature verification failed" },
    ];
    for (const status of unlocked) {
      act(() => store.update.set(status));
      for (const radio of radios) expect(radio, status.state).toBeEnabled();
    }
    expect(dialog).toHaveTextContent("更新包签名校验失败");
    expect(dialog).not.toHaveTextContent("update signature verification failed");
  });
});

describe("settings › 通用", () => {
  it("has four sections, and 通用 holds winer's own four settings and where the rest went", async () => {
    const { dialog } = await openGeneral();
    expect(
      within(dialog)
        .getAllByRole("tab")
        .map((tab) => tab.textContent),
    ).toEqual([
      zhCN["settings.appearance"],
      zhCN["settings.general"],
      zhCN["settings.rating"],
      zhCN["settings.about"],
    ]);
    const marks = [...dialog.querySelectorAll<HTMLElement>("[data-setting]")].map(
      (element) => element.dataset.setting,
    );
    expect(marks).toEqual([
      "general.language",
      "general.closeToTray",
      "general.hotkey",
      "general.autostart",
    ]);
    // Drawn alone, out of the shell, the places are named rather than linked.
    expect(dialog).toHaveTextContent(
      "0.0.29 起，配装推荐和数据源在自动化 › 配装推荐，分享图在战绩 › 更多 › 分享图，对局详情在对局 › 对局详情",
    );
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
