// Settings › About › Storage › 战绩缓存 against the demo client: its figures, the cap, 清除战绩缓存
// asked twice within 4 s, and the switch that asks before it removes the file.
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { demoBackend } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../lib/store";
import { Toaster } from "../../ui";
import { trimLine } from "./HistoryStoreBlock";
import { StorageRows } from "./StorageRows";

async function renderRows(fake = false) {
  const backend = demoBackend();
  const call = vi.spyOn(backend, "call");
  const store = new AppStore(backend);
  await store.start();
  const user = userEvent.setup(
    fake ? { advanceTimers: vi.advanceTimersByTime.bind(vi) } : undefined,
  );
  render(
    <StoreContext value={store}>
      <StorageRows />
      <Toaster closeLabel="关闭" />
    </StoreContext>,
  );
  const block = await screen.findByRole("region", { name: zhCN["storage.history.title"] });
  await within(block).findByText("我的战绩");
  return { user, call, store, block };
}

describe("the history cache's block in Settings › About › Storage", () => {
  it("says what it keeps, by whose games, against the cap, and that the cleanup leaves it", async () => {
    const { user, call, block } = await renderRows();
    expect(
      screen.getByText(
        "winer 在本机保存的内容和各自的上限。清理缓存只删除缓存、旧日志和用过的更新安装包，不会删除战绩缓存、游戏设置备份、设置和我的方案。",
      ),
    ).toBeInTheDocument();
    expect(within(block).getByRole("switch")).toHaveAttribute("aria-checked", "true");
    expect(block).toHaveTextContent("173 MB/ 256 MB68%");
    expect(within(block).getByRole("img", { name: "已用 173 MB / 256 MB" })).toBeInTheDocument();
    expect(block).toHaveTextContent("我的战绩 7.1 MB · 1,284 场");
    expect(block).toHaveTextContent("查看过的玩家 95 MB · 41 位");
    expect(block).toHaveTextContent("对局中遇到的玩家 71 MB · 160 位");
    expect(block).toHaveTextContent(zhCN["storage.history.rule"]);
    const cap = within(block).getByRole("radiogroup", { name: zhCN["storage.history.capLabel"] });
    expect(within(cap).getByRole("radio", { name: "256 MB" })).toHaveAttribute(
      "aria-checked",
      "true",
    );
    // 清理缓存 leaves the history cache alone.
    await user.click(screen.getByRole("button", { name: zhCN["storage.clear"] }));
    await waitFor(() => expect(call).toHaveBeenCalledWith("clear_caches"));
    await waitFor(() => expect(block).toHaveTextContent("我的战绩 7.1 MB · 1,284 场"));
    expect(call).not.toHaveBeenCalledWith("clear_history_store");
  });

  it("removes what a lower cap leaves no room for at once and says so, and a higher removes nothing", async () => {
    const { user, call, block } = await renderRows();
    const cap = within(block).getByRole("radiogroup", { name: zhCN["storage.history.capLabel"] });
    await user.click(within(cap).getByRole("radio", { name: "128 MB" }));
    const result = await within(block).findByRole("status");
    expect(result).toHaveTextContent(
      /^已按新上限删除 \d+ 位玩家的 [\d,]+ 场对局，释放 [\d.]+ MB；你自己的战绩都在。$/,
    );
    expect(call).toHaveBeenCalledWith("set_settings", {
      settings: expect.objectContaining({
        history: expect.objectContaining({ store: { enabled: true, capMb: 128 } }),
      }),
    });
    await waitFor(() => expect(block).toHaveTextContent("/ 128 MB"));
    expect(block).toHaveTextContent("我的战绩 7.1 MB · 1,284 场");
    const trims = () => call.mock.calls.filter(([name]) => name === "trim_history_store").length;
    expect(trims()).toBe(1);
    await user.click(within(cap).getByRole("radio", { name: "1 GB" }));
    await waitFor(() => expect(block).toHaveTextContent("/ 1 GB"));
    expect(trims()).toBe(1);
    expect(trimLine({ players: 0, games: 0, bytes: 0, own: false }, (key) => key, "zh-CN")).toBe(
      null,
    );
  });

  it("clears only on a second press within 4 seconds", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const { user, call, block } = await renderRows(true);
      const clear = within(block).getByRole("button", { name: zhCN["storage.history.clear"] });
      await user.click(clear);
      expect(clear).toHaveTextContent(/^确认清除 173 MB$/);
      expect(block).toHaveTextContent(zhCN["storage.history.confirmClearHint"]);
      // Not pressed again within 4 s: it asks no more, and nothing went.
      act(() => {
        vi.advanceTimersByTime(4000);
      });
      expect(clear).toHaveTextContent(zhCN["storage.history.clear"]);
      expect(call).not.toHaveBeenCalledWith("clear_history_store");
      await user.click(clear);
      await user.click(clear);
      await waitFor(() => expect(call).toHaveBeenCalledWith("clear_history_store"));
      expect(await within(block).findByText(zhCN["storage.history.cleared"])).toBeInTheDocument();
      await waitFor(() => expect(block).toHaveTextContent("我的战绩 0 B · 0 场"));
    } finally {
      vi.useRealTimers();
    }
  });

  it("asks before the switch goes off, then removes what was kept", async () => {
    const { user, call, store, block } = await renderRows();
    const toggle = within(block).getByRole("switch");
    await user.click(toggle);
    const ask = within(block).getByRole("alert");
    expect(ask).toHaveTextContent(zhCN["storage.history.offAsk"]);
    expect(toggle).toHaveAttribute("aria-checked", "false");
    await user.click(within(ask).getByRole("button", { name: zhCN["common.cancel"] }));
    expect(toggle).toHaveAttribute("aria-checked", "true");
    expect(call).not.toHaveBeenCalledWith("set_settings", expect.anything());

    const clearWindow = vi.spyOn(store.history, "clear");
    await user.click(toggle);
    await user.click(
      within(block).getByRole("button", { name: zhCN["storage.history.offConfirm"] }),
    );
    await waitFor(() =>
      expect(call).toHaveBeenCalledWith("set_settings", {
        settings: expect.objectContaining({
          history: expect.objectContaining({ store: { enabled: false, capMb: 256 } }),
        }),
      }),
    );
    await waitFor(() => expect(clearWindow).toHaveBeenCalled());
    expect(await within(block).findByText(zhCN["storage.history.off"])).toBeInTheDocument();
    expect(within(block).queryByRole("radiogroup")).toBeNull();
    // On again: nothing asked first.
    await user.click(within(block).getByRole("switch"));
    await waitFor(() => expect(within(block).getByRole("radiogroup")).toBeInTheDocument());
  });

  it("takes the question back when the switch is pressed again while it asks", async () => {
    const { user, call, block } = await renderRows();
    const toggle = within(block).getByRole("switch");
    await user.click(toggle);
    expect(within(block).getByRole("alert")).toHaveTextContent(zhCN["storage.history.offAsk"]);
    await user.click(toggle);
    expect(within(block).queryByRole("alert")).toBeNull();
    expect(toggle).toHaveAttribute("aria-checked", "true");
    expect(call).not.toHaveBeenCalledWith("set_settings", expect.anything());
  });
});
