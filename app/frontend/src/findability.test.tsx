// Finding settings, in the whole window against the demo client: every registered setting marked
// on its page (and every mark registered), the Ctrl K search, the jump and its light, the links in
// the activity feed and the toasts, 正在生效 and the status bar's readout.
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import type { Event, NoticeKind, PluginStatus, Settings } from "@winer/shared";

import { App } from "./App";
import type { Backend } from "./lib/backend";
import { demoBackend } from "./lib/demo";
import { translate } from "./lib/i18n";
import { zhCN } from "./lib/i18n/zh-CN";
import { SETTINGS } from "./lib/settingsIndex";

/** The demo client with its settings changed first and the core's events in the test's hand. */
async function demo(change: (settings: Settings) => Settings = (settings) => settings) {
  const base = demoBackend();
  const current = await base.call("get_settings");
  await base.call("set_settings", { settings: change(structuredClone(current)) });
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
  const notice = (kind: NoticeKind) =>
    act(async () => {
      handlers.forEach((handler) => handler({ type: "notice", data: { at: Date.now(), kind } }));
    });
  /** The core's word that its settings changed (from the tray, say). */
  const changed = (settings: Settings) =>
    act(async () => {
      handlers.forEach((handler) => handler({ type: "settings", data: settings }));
    });
  return { backend, base, notice, changed };
}

async function renderApp(backend: Backend) {
  const user = userEvent.setup();
  render(<App backend={backend} />);
  const nav = await screen.findByRole("navigation", { name: zhCN["nav.label"] });
  return { user, nav };
}

const setting = (id: string) => document.querySelector<HTMLElement>(`[data-setting="${id}"]`);

/** Waits for the row of `id` to be lit up. */
async function lit(id: string): Promise<HTMLElement> {
  await waitFor(() => expect(setting(id)).toHaveAttribute("data-spotlit", "on"));
  return setting(id) as HTMLElement;
}

async function search(user: ReturnType<typeof userEvent.setup>, query: string) {
  fireEvent.keyDown(window, { key: "k", ctrlKey: true });
  const box = await screen.findByRole("combobox", { name: zhCN["search.open"] });
  if (query) await user.type(box, query);
  return box;
}

describe("the settings registry on the pages", () => {
  it("marks every registered setting on its page, and registers every mark", async () => {
    const { base, backend } = await demo((settings) => ({
      ...settings,
      general: { ...settings.general, detailsHotkey: "Control+Backquote" },
      automation: {
        ...settings.automation,
        callout: {
          ...settings.automation.callout,
          delay: true,
          audience: "team",
          tiers: "custom",
        },
      },
      comeback: {
        ...settings.comeback,
        spacing: { on: true, intervalMs: 500 },
        messages: [{ text: "gg", hotkey: null, all: false }],
      },
    }));
    // The client's answers that decide rows: the mobile state, a downloaded library.
    await base.call("set_availability", { availability: "mobile" });
    await base.call("download_comeback_library");
    const { user, nav } = await renderApp(backend);
    const marks = new Set<string>();
    const collect = () =>
      document
        .querySelectorAll<HTMLElement>("[data-setting]")
        .forEach((element) => marks.add(element.dataset.setting ?? ""));
    const page = async (name: string, waitFor_: string[]) => {
      await user.click(within(nav).getByRole("button", { name }));
      for (const id of waitFor_) await waitFor(() => expect(setting(id), id).not.toBeNull());
      collect();
    };

    await page(zhCN["nav.automation"], ["action.deleteLegacy", "automation.callout.delayMs"]);
    await page(zhCN["nav.tools"], ["tools.presence.mobileMessage", "action.backup"]);
    await page(zhCN["nav.plugin"], ["plugin.auto", "plugin.loaderDir"]);
    await page(zhCN["nav.comeback"], ["comeback.library.level", "comeback.messages.hotkey"]);
    const tabs = screen.getByRole("radiogroup", { name: zhCN["comeback.tabs"] });
    await user.click(within(tabs).getByRole("radio", { name: zhCN["phrase.title"] }));
    await waitFor(() => expect(setting("comeback.trade.thanks")).not.toBeNull());
    collect();
    await page(zhCN["nav.history"], ["history.hideCustom"]);

    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
    const dialog = screen.getByRole("dialog", { name: zhCN["settings.title"] });
    for (const section of [
      "settings.appearance",
      "settings.general",
      "settings.setups",
      "settings.rating",
      "settings.experimental",
      "settings.about",
    ] as const) {
      await user.click(within(dialog).getByRole("tab", { name: zhCN[section] }));
      if (section === "settings.general")
        await waitFor(() => expect(setting("general.detailsMode")).not.toBeNull());
      if (section === "settings.rating")
        await waitFor(() => expect(setting("rating.customTiers")).not.toBeNull());
      collect();
    }

    const registered = SETTINGS.map((entry) => entry.id).sort();
    expect([...marks].sort(), "the marks on the pages and the registry").toEqual(registered);
  });
});

describe("the settings search (Ctrl K)", () => {
  it("opens and closes with Ctrl K and Esc, and starts with what happened and what needs attention", async () => {
    const { backend, notice } = await demo((settings) => ({
      ...settings,
      builds: { ...settings.builds, enabled: false },
      automation: { ...settings.automation, itemSets: true },
    }));
    const { user } = await renderApp(backend);
    await notice({ kind: "swapped", championId: 157 });
    const box = await search(user, "");
    const dialog = screen.getByRole("dialog", { name: zhCN["search.open"] });
    expect(box).toHaveFocus();
    const recent = within(dialog).getByRole("group", { name: zhCN["search.recent"] });
    expect(
      within(recent).getByRole("option", {
        name: /^自动换心愿英雄.*已从备选席换到.*自动化 › 备选席/,
      }),
    ).toBeInTheDocument();
    const attention = within(dialog).getByRole("group", { name: zhCN["search.attention"] });
    const fix = within(attention).getByRole("option", { name: /^配装推荐/ });
    expect(fix).toHaveTextContent("自动写入装备方案：配装推荐关着，这项不会写入");
    expect(
      within(dialog).getByText(translate("zh-CN", "search.total", { n: 106 })),
    ).toBeInTheDocument();

    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: zhCN["search.open"] })).toBeNull();
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(await screen.findByRole("dialog", { name: zhCN["search.open"] })).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(screen.queryByRole("dialog", { name: zhCN["search.open"] })).toBeNull();
    // The title bar's button opens the same search.
    await user.click(screen.getByRole("button", { name: zhCN["search.open"] }));
    expect(await screen.findByRole("dialog", { name: zhCN["search.open"] })).toBeInTheDocument();
  });

  it("finds settings by their words across pages, read-only, and jumps with Enter to the lit row", async () => {
    const { backend } = await demo();
    const call = vi.spyOn(backend, "call");
    const { user } = await renderApp(backend);
    await search(user, "换英雄");
    const dialog = screen.getByRole("dialog", { name: zhCN["search.open"] });
    const groups = within(dialog)
      .getAllByRole("group")
      .map((group) => group.getAttribute("aria-label"));
    expect(groups).toEqual([zhCN["nav.automation"], zhCN["nav.plugin"], zhCN["nav.comeback"]]);
    const first = within(dialog).getByRole("option", { name: /^自动换心愿英雄/ });
    expect(first).toHaveAttribute("aria-selected", "true");
    expect(first).toHaveTextContent("自动化 › 备选席");
    expect(within(first).getByText(zhCN["search.on"])).toBeInTheDocument();
    // Read-only: no switch in a result.
    expect(within(dialog).queryByRole("switch")).toBeNull();

    // The wishlist (a synonym) is the page's second; then the next page's.
    await user.keyboard("{ArrowDown}{ArrowDown}");
    expect(
      within(dialog).getByRole("option", { name: /^在客户端里随时点换备选席英雄/ }),
    ).toHaveAttribute("aria-selected", "true");
    await user.keyboard("{ArrowUp}{ArrowUp}{Enter}");
    expect(screen.queryByRole("dialog", { name: zhCN["search.open"] })).toBeNull();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["nav.automation"]);
    const row = await lit("automation.bench");
    const toggle = within(row).getByRole("switch", { name: zhCN["auto.bench"] });
    await waitFor(() => expect(toggle).toHaveFocus());
    // Going there changes nothing.
    expect(call.mock.calls.filter(([command]) => command === "set_settings")).toEqual([]);
  });

  it("reads each result with its place and its value, so results of one name differ", async () => {
    const { backend } = await demo();
    const { user } = await renderApp(backend);
    await search(user, zhCN["auto.scope"]);
    const dialog = screen.getByRole("dialog", { name: zhCN["search.open"] });
    expect(within(dialog).queryAllByRole("option", { name: zhCN["auto.scope"] })).toEqual([]);
    expect(
      within(dialog).getByRole("option", { name: /^适用模式.*自动化 › 匹配成功.*全部模式/ }),
    ).toBeInTheDocument();
    expect(
      within(dialog).getByRole("option", { name: /^适用模式.*自动化 › 备选席/ }),
    ).toBeInTheDocument();
  });

  it("joins a line of 需要处理 in the window's language", async () => {
    const { backend } = await demo((settings) => ({
      ...settings,
      general: { ...settings.general, language: "en" },
      builds: { ...settings.builds, enabled: false },
      automation: { ...settings.automation, itemSets: true },
    }));
    render(<App backend={backend} />);
    await screen.findByRole("navigation", { name: translate("en", "nav.label") });
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    const dialog = screen.getByRole("dialog", { name: translate("en", "search.open") });
    const attention = within(dialog).getByRole("group", {
      name: translate("en", "search.attention"),
    });
    expect(attention).toHaveTextContent(
      `${translate("en", "loadout.itemSets")}: ${translate("en", "active.block.buildsOff")}`,
    );
    expect(attention).not.toHaveTextContent("：");
  });

  it("says why when the row is not drawn and has no parent to land on", async () => {
    const { backend } = await demo();
    const offline: Backend = {
      ...backend,
      call: (async (command: string, ...args: unknown[]) => {
        const answer = await (backend.call as (c: string, ...a: unknown[]) => Promise<unknown>)(
          command,
          ...args,
        );
        return command === "get_snapshot"
          ? { ...(answer as object), connection: { status: "searching" } }
          : answer;
      }) as Backend["call"],
    };
    const { user } = await renderApp(offline);
    await search(user, zhCN["history.hideCustom"]);
    await user.keyboard("{Enter}");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["history.title"]);
    expect(setting("history.hideCustom")).toBeNull();
    expect(
      await screen.findByText(
        translate("zh-CN", "search.notShown", {
          label: zhCN["history.hideCustom"],
          when: zhCN["search.whenHistory"],
        }),
      ),
    ).toBeInTheDocument();
  });

  it("says when nothing goes by that name, and offers words to try", async () => {
    const { backend } = await demo();
    const { user } = await renderApp(backend);
    const box = await search(user, "");
    const dialog = screen.getByRole("dialog", { name: zhCN["search.open"] });
    await user.click(within(dialog).getByRole("button", { name: "托盘" }));
    expect(box).toHaveValue("托盘");
    expect(
      within(dialog).getByRole("option", { name: new RegExp(`^${zhCN["settings.closeToTray"]}`) }),
    ).toBeInTheDocument();
    await user.clear(box);
    await user.type(box, "画面帧率");
    expect(within(dialog).getByRole("status")).toHaveTextContent(zhCN["search.none"]);
    expect(within(dialog).queryByRole("option")).toBeNull();
  });

  it("leaves Ctrl K to a shortcut being recorded", async () => {
    const { backend } = await demo();
    const { user } = await renderApp(backend);
    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
    const dialog = screen.getByRole("dialog", { name: zhCN["settings.title"] });
    await user.click(within(dialog).getByRole("tab", { name: zhCN["settings.general"] }));
    const row = setting("general.hotkey") as HTMLElement;
    await user.click(within(row).getByRole("button", { name: zhCN["social.hotkeyChange"] }));
    fireEvent.keyDown(window, { key: "k", ctrlKey: true, code: "KeyK" });
    expect(screen.queryByRole("dialog", { name: zhCN["search.open"] })).toBeNull();
    expect(within(row).getByRole("status")).toHaveTextContent("Ctrl");
  });

  it("puts back the mode filter and the tab that hide a row", async () => {
    const { backend } = await demo();
    const { user, nav } = await renderApp(backend);
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.automation"] }));
    const modes = screen.getByRole("radiogroup", { name: zhCN["auto.byMode"] });
    await user.click(within(modes).getByRole("radio", { name: zhCN["mode.ranked"] }));
    expect(setting("automation.bench")).toBeNull();
    await search(user, "自动换心愿英雄");
    await user.keyboard("{Enter}");
    await lit("automation.bench");
    expect(within(modes).getByRole("radio", { name: zhCN["auto.byModeAll"] })).toHaveAttribute(
      "aria-checked",
      "true",
    );

    await user.click(within(nav).getByRole("button", { name: zhCN["nav.comeback"] }));
    const tabs = screen.getByRole("radiogroup", { name: zhCN["comeback.tabs"] });
    await user.click(within(tabs).getByRole("radio", { name: zhCN["phrase.title"] }));
    await search(user, "随机发一句到队伍");
    await user.keyboard("{Enter}");
    await lit("comeback.hotkey");
    expect(within(tabs).getByRole("radio", { name: zhCN["comeback.title"] })).toHaveAttribute(
      "aria-checked",
      "true",
    );
  });

  it("lands on the parent row while the row is not drawn, and says why", async () => {
    const { backend } = await demo((settings) => ({
      ...settings,
      automation: {
        ...settings.automation,
        callout: { ...settings.automation.callout, delay: false },
      },
    }));
    const { user } = await renderApp(backend);
    await search(user, "进入选人后等待");
    await user.keyboard("{Enter}");
    await lit("automation.callout.delay");
    expect(setting("automation.callout.delayMs")).toBeNull();
    expect(
      await screen.findByText(
        translate("zh-CN", "search.notShown", {
          label: zhCN["auto.calloutDelayTime"],
          when: translate("zh-CN", "search.whenOn", { parent: zhCN["auto.calloutDelay"] }),
        }),
      ),
    ).toBeInTheDocument();
  });

  it("opens the Tools page alone without a client, and says its settings need one", async () => {
    const { backend } = await demo();
    const offline: Backend = {
      ...backend,
      call: (async (command: string, ...args: unknown[]) => {
        const answer = await (backend.call as (c: string, ...a: unknown[]) => Promise<unknown>)(
          command,
          ...args,
        );
        return command === "get_snapshot"
          ? { ...(answer as object), connection: { status: "searching" } }
          : answer;
      }) as Backend["call"],
    };
    const { user } = await renderApp(offline);
    await search(user, "记住在线状态");
    await user.keyboard("{Enter}");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["tools.title"]);
    expect(await screen.findByText(zhCN["search.needsClient"])).toBeInTheDocument();
  });

  it("opens the dialog's section for one of its settings, and closes the dialog for a page's", async () => {
    const { backend } = await demo();
    const { user } = await renderApp(backend);
    await search(user, "配装推荐");
    await user.keyboard("{Enter}");
    const dialog = await screen.findByRole("dialog", { name: zhCN["settings.title"] });
    expect(within(dialog).getByRole("tab", { name: zhCN["settings.general"] })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    await lit("general.builds");

    // Over the open dialog: the rail's search, then a page's setting.
    await user.click(within(dialog).getByRole("button", { name: /搜索设置/ }));
    const box = await screen.findByRole("combobox", { name: zhCN["search.open"] });
    await user.type(box, "自动接受对局");
    await user.keyboard("{Enter}");
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: zhCN["settings.title"] })).toBeNull(),
    );
    await lit("automation.accept");
  });

  it("lists the settings on other pages in the dialog's rail, each opening its page", async () => {
    const { backend } = await demo();
    const { user } = await renderApp(backend);
    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
    const dialog = screen.getByRole("dialog", { name: zhCN["settings.title"] });
    const elsewhere = within(dialog).getByRole("navigation", { name: zhCN["search.elsewhere"] });
    expect(within(elsewhere).getByRole("button", { name: /快捷喊话\s*19/ })).toBeInTheDocument();
    await user.click(within(elsewhere).getByRole("button", { name: /自动化\s*38/ }));
    expect(screen.queryByRole("dialog", { name: zhCN["settings.title"] })).toBeNull();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["nav.automation"]);
  });
});

describe("where a notice came from", () => {
  it("links each toast to its setting, or to what fixes the failure, and goes there", async () => {
    const { backend, notice } = await demo();
    const call = vi.spyOn(backend, "call");
    const { user } = await renderApp(backend);
    await notice({ kind: "swapped", championId: 157 });
    // The toasts' stack, apart from the overview's activity feed with the same links.
    const toasts = () => document.querySelector<HTMLElement>("ol[aria-live]") as HTMLElement;
    const link = await within(toasts()).findByRole("button", {
      name: /^自动化 › 备选席 › 自动换心愿英雄/,
    });
    expect(link).toHaveAttribute("title", "前往 自动化 › 备选席 › 自动换心愿英雄");

    await notice({
      kind: "comebackSkipped",
      place: "champSelect",
      reason: "noLines",
      message: null,
      spacingMs: null,
    });
    const fix = await within(toasts()).findByRole("button", {
      name: /^去添加 · 快捷喊话 › 随机语句/,
    });
    // The tooltip names the place, not the verb a second time.
    expect(fix).toHaveAttribute("title", "前往 快捷喊话 › 随机语句");
    await user.click(fix);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["comeback.title"]);
    await lit("comeback.lines");
    // The toast went with its click.
    expect(
      within(toasts()).queryByRole("button", { name: /^去添加 · 快捷喊话 › 随机语句/ }),
    ).toBeNull();

    await notice({ kind: "calloutSkipped", reason: "needsAdmin" });
    const alert = await within(toasts()).findByRole("alert");
    await user.click(within(alert).getByRole("button", { name: zhCN["connection.relaunch"] }));
    expect(call).toHaveBeenCalledWith("relaunch_elevated");
  });

  it("names the failed automation, and keeps a toast while the pointer is over it", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const { backend, notice } = await demo();
      await renderApp(backend);
      await notice({ kind: "failed", action: "swap", message: "the client said no" });
      const alert = await screen.findByRole("alert");
      expect(alert).toHaveTextContent("自动换心愿英雄没有成功：the client said no");
      fireEvent.pointerEnter(alert);
      await act(async () => {
        vi.advanceTimersByTime(9000);
      });
      expect(screen.getByRole("alert")).toBeInTheDocument();
      fireEvent.pointerLeave(alert);
      await act(async () => {
        vi.advanceTimersByTime(7100);
      });
      expect(screen.queryByRole("alert")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("gives every line of the activity feed its source", async () => {
    const { backend, notice } = await demo();
    const { user } = await renderApp(backend);
    await notice({ kind: "rewardsClaimed", claimed: 2, left: 0 });
    const feed = screen
      .getByRole("heading", { level: 2, name: zhCN["overview.activity"] })
      .closest("div.rounded-10") as HTMLElement;
    const line = await within(feed).findByText("自动领取了 2 个奖励");
    const item = line.closest("li") as HTMLElement;
    await user.click(within(item).getByRole("button", { name: /^工具 › 奖励领取 › 自动领取/ }));
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["tools.title"]);
    await lit("tools.rewards.auto");
  });
});

describe("正在生效 and the status bar", () => {
  it("lists what is on with where it is set, says what blocks a feature, and fixes it in one click", async () => {
    const { backend } = await demo((settings) => ({
      ...settings,
      builds: { ...settings.builds, enabled: false },
      automation: { ...settings.automation, itemSets: true },
    }));
    const { user } = await renderApp(backend);
    const card = (
      await screen.findByRole("heading", { level: 2, name: zhCN["active.title"] })
    ).closest("div.rounded-10") as HTMLElement;
    const accept = card.querySelector('[data-feature="automation.accept"]') as HTMLElement;
    expect(accept).toHaveTextContent("自动接受对局等 1.5 秒 · 全部模式");
    expect(within(accept).getByRole("button", { name: /^自动化 › 匹配成功/ })).toBeInTheDocument();
    const itemSets = card.querySelector('[data-feature="automation.itemSets"]') as HTMLElement;
    expect(
      within(itemSets).getByRole("img", { name: zhCN["active.state.warn"] }),
    ).toBeInTheDocument();
    expect(itemSets).toHaveTextContent(zhCN["active.block.buildsOff"]);
    // The status bar says the same, and goes back to this card.
    expect(screen.getByRole("contentinfo")).toHaveTextContent(/\d+ 项生效·1 项需处理/);

    await user.click(
      within(itemSets).getByRole("button", { name: /^去打开 · 设置 › 通用 › 配装推荐/ }),
    );
    const dialog = await screen.findByRole("dialog", { name: zhCN["settings.title"] });
    const builds = await lit("general.builds");
    // The focus goes to the row's switch, not to the link in its help.
    await waitFor(() =>
      expect(within(builds).getByRole("switch", { name: zhCN["loadout.builds"] })).toHaveFocus(),
    );
    // The switch that blocks it says so, linked back.
    expect(builds).toHaveTextContent(
      translate("zh-CN", "deps.off", {
        page: zhCN["nav.automation"],
        feature: zhCN["loadout.itemSets"],
      }),
    );
    await user.click(within(builds).getByRole("switch", { name: zhCN["loadout.builds"] }));
    await waitFor(() => expect(builds).not.toHaveTextContent(zhCN["nav.automation"]));
    await user.click(within(dialog).getByRole("button", { name: zhCN["common.close"] }));
    await waitFor(() => expect(screen.getByRole("contentinfo")).not.toHaveTextContent("需处理"));
  });

  it("keeps a row switched off on the overview until it is left, to switch it back", async () => {
    const { backend } = await demo();
    const { user, nav } = await renderApp(backend);
    await screen.findByRole("heading", { level: 2, name: zhCN["active.title"] });
    const row = () => document.querySelector('[data-feature="automation.accept"]') as HTMLElement;
    await user.click(within(row()).getByRole("switch", { name: zhCN["auto.accept"] }));
    await waitFor(() => expect(row()).toHaveTextContent(zhCN["active.offHere"]));
    await user.click(within(row()).getByRole("switch", { name: zhCN["auto.accept"] }));
    await waitFor(() => expect(row()).not.toHaveTextContent(zhCN["active.offHere"]));
    await user.click(within(row()).getByRole("switch", { name: zhCN["auto.accept"] }));
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.live"] }));
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.overview"] }));
    await screen.findByRole("heading", { level: 2, name: zhCN["active.title"] });
    expect(document.querySelector('[data-feature="automation.accept"]')).toBeNull();
  });

  it("says 已在这里关闭 only for a row switched off on the card itself", async () => {
    const { backend, base, changed } = await demo();
    const { user } = await renderApp(backend);
    await screen.findByRole("heading", { level: 2, name: zhCN["active.title"] });
    const row = (key: string) => document.querySelector<HTMLElement>(`[data-feature="${key}"]`);
    await waitFor(() => expect(row("automation.loadout")).not.toBeNull());
    // 我的方案 off: the recommendation alone does nothing, and says so.
    await user.click(
      within(row("automation.loadout") as HTMLElement).getByRole("switch", {
        name: zhCN["loadout.rule"],
      }),
    );
    const recommended = await waitFor(() => {
      const found = row("automation.loadout.recommended");
      expect(found).not.toBeNull();
      return found as HTMLElement;
    });
    expect(recommended).toHaveTextContent(zhCN["active.block.applyMineOff"]);
    expect(within(recommended).queryByRole("switch")).toBeNull();
    // Back on: the recommendation is part of its row again, not a row switched off here.
    await user.click(
      within(row("automation.loadout") as HTMLElement).getByRole("switch", {
        name: zhCN["loadout.rule"],
      }),
    );
    await waitFor(() => expect(row("automation.loadout.recommended")).toBeNull());

    // Switched off elsewhere (the tray, say): it goes. The window's own save lands first: the store
    // holds back the core's word while one of its saves is on its way.
    const settings = await waitFor(async () => {
      const saved = await base.call("get_settings");
      expect(saved.automation.loadout.applyMine).toBe(true);
      return saved;
    });
    await changed({
      ...settings,
      automation: {
        ...settings.automation,
        accept: { ...settings.automation.accept, enabled: false },
      },
    });
    await waitFor(() => expect(row("automation.accept")).toBeNull());
  });

  it("counts the rows in effect, not the shortcuts and online features, and offers 去配置 without any", async () => {
    const { backend } = await demo((settings) => {
      const quiet = structuredClone(settings);
      quiet.automation.accept.enabled = false;
      quiet.automation.pick.enabled = false;
      quiet.automation.ban.enabled = false;
      quiet.automation.bench.enabled = false;
      quiet.automation.callout.auto = false;
      quiet.automation.callout.inGame = false;
      quiet.automation.playAgain = false;
      quiet.automation.itemSets = false;
      quiet.automation.claimRewards = false;
      quiet.automation.loadout = { applyMine: false, recommended: false };
      quiet.comeback.inGame = false;
      quiet.comeback.trade = { ...quiet.comeback.trade, onAsk: false, onDone: false };
      quiet.plugin.auto = false;
      for (const key of [
        "teamPanel",
        "benchNoCooldown",
        "friendStatus",
        "lobbyPanel",
        "historyInClient",
        "loadoutPanel",
        "hidePromotions",
      ] as const)
        quiet.plugin[key] = false;
      quiet.profile.presence.remember = false;
      quiet.profile.rankDisguise.enabled = false;
      quiet.experimental.wegame = false;
      quiet.general.hotkey = "Alt+Backquote";
      quiet.general.autoUpdate = true;
      return quiet;
    });
    const { user } = await renderApp(backend);
    const card = (
      await screen.findByRole("heading", { level: 2, name: zhCN["active.title"] })
    ).closest("div.rounded-10") as HTMLElement;
    // The chips show, but nothing acts for the player: no count, no readout.
    await waitFor(() =>
      expect(card.querySelector('[data-feature="about.autoUpdate"]')).not.toBeNull(),
    );
    expect(screen.getByRole("contentinfo")).not.toHaveTextContent("项生效");
    expect(within(card).getByText(zhCN["active.noRows"])).toBeInTheDocument();
    // 去配置 is the way to switch one on.
    await user.click(within(card).getByRole("button", { name: zhCN["overview.configure"] }));
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["nav.automation"]);
    await user.click(
      within(setting("automation.accept") as HTMLElement).getByRole("switch", {
        name: zhCN["auto.accept"],
      }),
    );
    await waitFor(() => expect(screen.getByRole("contentinfo")).toHaveTextContent("1 项生效"));
  });

  it("reads the plugin's state once for every reader, and again when the shell has set it up", async () => {
    const { backend } = await demo();
    const plugin = new Set<(status: PluginStatus) => void>();
    const reads = vi.fn();
    const watched: Backend = {
      ...backend,
      call: ((command: string, ...args: unknown[]) => {
        if (command === "get_plugin_status") reads();
        return (backend.call as (c: string, ...a: unknown[]) => Promise<unknown>)(command, ...args);
      }) as Backend["call"],
      onPlugin: (handler) => {
        plugin.add(handler);
        return () => plugin.delete(handler);
      },
    };
    const { user } = await renderApp(watched);
    const card = (
      await screen.findByRole("heading", { level: 2, name: zhCN["active.title"] })
    ).closest("div.rounded-10") as HTMLElement;
    await waitFor(() => expect(card).toHaveTextContent("已连接 2 个客户端页面"));
    // The card, the status bar and the search share one read.
    await search(user, "");
    expect(reads).toHaveBeenCalledTimes(1);
    await user.keyboard("{Escape}");
    expect(screen.getByRole("contentinfo")).not.toHaveTextContent("需处理");

    // The shell's set-up on connecting found the link needs the rights.
    const current = await backend.call("get_plugin_status");
    await act(async () => {
      plugin.forEach((handler) =>
        handler({ ...current, active: false, needsElevation: true, setupError: "denied" }),
      );
    });
    expect(card.querySelector('[data-feature="plugin.auto"]')).toHaveTextContent(
      zhCN["plugin.loaderNeedsAdmin"],
    );
    expect(screen.getByRole("contentinfo")).toHaveTextContent("1 项需处理");
  });

  it("goes back to 正在生效 from the status bar's readout, from any page", async () => {
    const { backend } = await demo();
    const { user, nav } = await renderApp(backend);
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.history"] }));
    const readout = await screen.findByRole("button", { name: /项生效/ });
    await user.click(readout);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["overview.title"]);
    await waitFor(() =>
      expect(document.querySelector('[data-spot="overview.active"]')).toHaveAttribute(
        "data-spotlit",
        "on",
      ),
    );
  });

  it("ties the bench's two places together with their values", async () => {
    const { backend } = await demo();
    const { user, nav } = await renderApp(backend);
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.automation"] }));
    const related = document.querySelector(
      '[data-related="plugin.benchNoCooldown"]',
    ) as HTMLElement;
    expect(related).toHaveTextContent(zhCN["related.benchClient"]);
    expect(within(related).getByText(zhCN["search.on"])).toBeInTheDocument();
    await user.click(
      within(related).getByRole("button", {
        name: /^客户端增强 › 客户端内功能 › 在客户端里随时点换备选席英雄/,
      }),
    );
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["plugin.title"]);
    const row = await lit("plugin.benchNoCooldown");
    expect(within(row).getByText(zhCN["related.benchWishlist"])).toBeInTheDocument();
  });
});
