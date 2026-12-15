// 战绩 › 更多: the filters it holds, and the two settings kept there: 隐藏自定义对局, and 分享图,
// where the share dialog starts each time it opens (`HistorySettings::share`).
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";

import { demoBackend } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, StoreContext, useSettings } from "../../lib/store";
import { NO_FILTERS } from "./filters";
import { Toolbar } from "./Toolbar";

/** The bar as the History page draws it, its 更多 kept in the page's hands. */
function Bar({ open = false }: { open?: boolean }) {
  const [more, setMore] = useState(open);
  const hideCustom = useSettings().history.hideCustomGames;
  return (
    <Toolbar
      games={[]}
      filters={NO_FILTERS}
      scope={{ hideCustom, now: Date.now() }}
      hidden={0}
      noAwards={false}
      view="games"
      flow={false}
      more={more}
      onMore={setMore}
      onFilters={() => undefined}
      onHideCustom={() => undefined}
      onView={() => undefined}
    />
  );
}

async function renderBar(open = false) {
  const backend = demoBackend();
  const call = vi.spyOn(backend, "call");
  const store = new AppStore(backend);
  await store.start();
  render(
    <StoreContext value={store}>
      <Bar open={open} />
    </StoreContext>,
  );
  return { call, store };
}

describe("战绩 › 更多", () => {
  it("opens from its button, and marks each setting it holds on its own row", async () => {
    const user = userEvent.setup();
    await renderBar();
    const button = screen.getByRole("button", { name: zhCN["history.filter.moreLabel"] });
    expect(button.closest("[data-setting]"), "the button marks none of them").toBeNull();
    await user.click(button);
    const popover = screen.getByRole("dialog", { name: zhCN["history.filter.moreLabel"] });
    for (const id of [
      "history.hideCustom",
      "general.share.ownName",
      "general.share.otherNames",
      "general.share.card",
    ])
      expect(popover.querySelector(`[data-setting="${id}"]`), id).not.toBeNull();
    expect(within(popover).getByRole("heading", { name: zhCN["settings.share"] })).toBeVisible();
  });

  it("starts the share card with my name, no other names and the personal card, and saves each switch", async () => {
    const user = userEvent.setup();
    const { call, store } = await renderBar(true);
    const popover = screen.getByRole("dialog", { name: zhCN["history.filter.moreLabel"] });
    const own = within(popover).getByRole("switch", { name: zhCN["settings.share.ownName"] });
    const others = within(popover).getByRole("switch", {
      name: zhCN["settings.share.otherNames"],
    });
    const card = within(popover).getByRole("radiogroup", { name: zhCN["settings.share.card"] });
    const choice = (label: "share.card.personal" | "share.card.full") =>
      within(card).getByRole("radio", { name: zhCN[label] });
    expect(own).toHaveAttribute("aria-checked", "true");
    expect(others).toHaveAttribute("aria-checked", "false");
    expect(choice("share.card.personal")).toHaveAttribute("aria-checked", "true");
    // What each name switch prints is said under it, and read with it.
    expect(own).toHaveAccessibleDescription(zhCN["settings.share.ownNameHint"]);
    expect(within(popover).getByText(zhCN["settings.share.ownNameHint"])).toBeVisible();
    expect(others).toHaveAccessibleDescription(zhCN["settings.share.otherNamesHint"]);
    expect(within(popover).getByText(zhCN["settings.share.otherNamesHint"])).toBeVisible();

    // Each change keeps the others and the history's own switches as they were.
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
