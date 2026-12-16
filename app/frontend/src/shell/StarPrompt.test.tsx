// The Star invitation's two forms and what each answer does: the dialog's first focus on 以后再说,
// so Enter never opens the browser; the toast's three buttons; a browser that did not open.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { Backend } from "../lib/backend";
import { demoBackend } from "../lib/demo";
import { translate } from "../lib/i18n";
import { zhCN } from "../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../lib/store";
import { Toaster, clearToasts } from "../ui";
import { StarDialog, starToast } from "./StarPrompt";

afterEach(() => act(() => clearToasts()));

async function mount(backend: Backend = demoBackend({ onboarding: { starMoments: ["longUse"] } })) {
  const call = vi.spyOn(backend, "call");
  const store = new AppStore(backend);
  await store.start();
  const onClose = vi.fn();
  const t = (key: keyof typeof zhCN, params?: Record<string, string | number>) =>
    translate("zh-CN", key, params);
  const view = render(
    <StoreContext value={store}>
      <Toaster closeLabel="关闭" />
    </StoreContext>,
  );
  const dialog = () =>
    view.rerender(
      <StoreContext value={store}>
        <StarDialog days={9} games={23} onClose={onClose} />
        <Toaster closeLabel="关闭" />
      </StoreContext>,
    );
  return { call, store, onClose, t, dialog, user: userEvent.setup() };
}

describe("the Star dialog", () => {
  it("says the days and games, and starts on 以后再说 so Enter opens nothing", async () => {
    const { call, onClose, dialog, user } = await mount();
    dialog();
    const panel = screen.getByRole("dialog", { name: zhCN["star.dialogTitle"] });
    expect(panel).toHaveTextContent("这 9 天里，winer 陪你打了 23 局");
    expect(within(panel).getByText(/github\.com\/sunerpy\/winer/)).toBeVisible();
    const later = within(panel).getByRole("button", { name: zhCN["star.later"] });
    expect(later).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(call).not.toHaveBeenCalledWith("open_repo");
    fireEvent.keyDown(panel, { key: "Escape" });
    fireEvent.click(screen.getByTestId("dialog-scrim"));
    await user.click(within(panel).getByRole("button", { name: zhCN["common.close"] }));
    expect(onClose).toHaveBeenCalledTimes(4);
    expect(call).not.toHaveBeenCalledWith("open_repo");
  });

  it("opens GitHub through the shell and thanks the user", async () => {
    const { call, store, onClose, dialog, user } = await mount();
    dialog();
    await user.click(screen.getByRole("button", { name: zhCN["star.go"] }));
    expect(onClose).toHaveBeenCalled();
    expect(call).toHaveBeenCalledWith("open_repo");
    expect(await screen.findByText(zhCN["star.opened"])).toBeVisible();
    await waitFor(() => expect(store.onboarding.get()?.starStopped).toBe(true));
  });

  it("offers the Star and 以后再说 alone: no 不再提示 (the caps end the asking)", async () => {
    const { dialog } = await mount();
    dialog();
    const panel = screen.getByRole("dialog", { name: zhCN["star.dialogTitle"] });
    expect(
      within(panel)
        .getAllByRole("button")
        .map((button) => button.textContent?.trim() || button.getAttribute("aria-label")),
    ).toEqual([zhCN["common.close"], zhCN["star.go"], zhCN["star.later"]]);
    expect(panel).not.toHaveTextContent("不再提示");
  });

  it("counts nothing when the browser did not open, and offers the address", async () => {
    const backend = demoBackend();
    const call = backend.call.bind(backend);
    backend.call = ((command: string, ...args: unknown[]) =>
      command === "open_repo"
        ? Promise.reject({ code: "internal", message: "no browser" })
        : (call as (command: string, ...rest: unknown[]) => Promise<unknown>)(
            command,
            ...args,
          )) as Backend["call"];
    const { store, dialog, user } = await mount(backend);
    dialog();
    await user.click(screen.getByRole("button", { name: zhCN["star.go"] }));
    const failed = await screen.findByRole("alert");
    expect(failed).toHaveTextContent(zhCN["star.failed"]);
    await user.click(within(failed).getByRole("button", { name: zhCN["star.copyLink"] }));
    // user-event stands in for the clipboard.
    expect(await navigator.clipboard.readText()).toBe("https://github.com/sunerpy/winer");
    expect(await screen.findByText(zhCN["star.copied"])).toBeVisible();
    expect(store.onboarding.get()?.starOpened ?? false).toBe(false);
  });
});

describe("the Star toast", () => {
  it("has a title, two answers and no claim on the focus", async () => {
    const { call, store, t, user } = await mount(
      demoBackend({ onboarding: { starMoments: ["shared"] } }),
    );
    const before = document.activeElement;
    act(() => {
      starToast(store, t, "shared");
    });
    const shown = await screen.findByRole("status");
    expect(shown).toHaveTextContent(zhCN["star.sharedTitle"]);
    expect(shown).toHaveTextContent(zhCN["star.sharedBody"]);
    expect(document.activeElement).toBe(before);
    expect(within(shown).getByRole("button", { name: zhCN["star.later"] })).toBeVisible();
    expect(within(shown).queryByRole("button", { name: "不再提示" })).toBeNull();
    expect(within(shown).getByRole("button", { name: zhCN["star.goShort"] })).toBeVisible();

    act(() => {
      starToast(store, t, "firstSuccess");
    });
    const first = await screen.findByText(zhCN["star.firstTitle"]);
    const toast = first.closest("li") as HTMLElement;
    await user.click(within(toast).getByRole("button", { name: zhCN["star.goShort"] }));
    expect(call).toHaveBeenCalledWith("open_repo");
  });

  it("stays 20 seconds, held while the pointer is over it", async () => {
    vi.useFakeTimers();
    try {
      const backend = demoBackend();
      const store = new AppStore(backend);
      const t = (key: keyof typeof zhCN) => translate("zh-CN", key);
      render(
        <StoreContext value={store}>
          <Toaster closeLabel="关闭" />
        </StoreContext>,
      );
      act(() => {
        starToast(store, t, "shared");
      });
      const shown = screen.getByText(zhCN["star.sharedTitle"]).closest("li") as HTMLElement;
      act(() => {
        vi.advanceTimersByTime(19_000);
      });
      expect(shown).toBeInTheDocument();
      fireEvent.pointerEnter(shown);
      act(() => {
        vi.advanceTimersByTime(60_000);
      });
      expect(shown).toBeInTheDocument();
      fireEvent.pointerLeave(shown);
      act(() => {
        vi.advanceTimersByTime(1_100);
      });
      expect(screen.queryByText(zhCN["star.sharedTitle"])).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });
});
