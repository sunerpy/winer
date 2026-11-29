// 设置 › 通用 › 分享图: where the share dialog starts each time it opens, kept in the history's
// settings (`HistorySettings::share`).
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { demoBackend } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../lib/store";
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
