// Finding settings, in the whole window against the demo client: every registered setting marked
// on its page (and every mark registered), the Ctrl K search, the jump and its light (战绩 › 更多's
// popover opened for its rows), the links in the activity feed and the toasts, the overview's
// summary (the one count in the window) and the title bar's search icon, and the lines on a row
// that say what keeps a feature from working.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, onTestFinished, vi } from "vitest";

import type { Event, NoticeKind, PluginStatus, Settings } from "@winer/shared";

import { App } from "./App";
import type { Backend } from "./lib/backend";
import { demoBackend } from "./lib/demo";
import { translate } from "./lib/i18n";
import { en } from "./lib/i18n/en";
import { type MessageKey, zhCN } from "./lib/i18n/zh-CN";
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
  /** A lobby member clicked in the client: the shell opens that player's history. */
  const openHistory = (puuid: string) =>
    act(async () => {
      handlers.forEach((handler) => handler({ type: "openHistory", data: { puuid } }));
    });
  return { backend, base, notice, changed, openHistory };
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

    await page(zhCN["nav.live"], ["general.detailsMode", "experimental.wegame"]);
    await page(zhCN["nav.automation"], [
      "action.deleteLegacy",
      "automation.callout.delayMs",
      "general.builds",
      "plugin.benchNoCooldown",
    ]);
    await page(zhCN["nav.tools"], ["tools.presence.mobileMessage", "action.backup"]);
    await page(zhCN["nav.plugin"], ["plugin.auto", "plugin.loaderDir"]);
    await page(zhCN["nav.comeback"], ["comeback.library.level", "comeback.messages.hotkey"]);
    // 玩家标记's four, in its right column.
    await page(zhCN["nav.marks"], ["marks.alert", "marks.alertTags", "marks.highlight"]);
    await page(zhCN["nav.comeback"], []);
    const tabs = screen.getByRole("radiogroup", { name: zhCN["comeback.tabs"] });
    await user.click(within(tabs).getByRole("radio", { name: zhCN["phrase.title"] }));
    await waitFor(() => expect(setting("comeback.trade.thanks")).not.toBeNull());
    collect();
    // 战绩 › 更多's rows are in its popover: each marks its own row once it is open.
    await page(zhCN["nav.history"], []);
    await user.click(await screen.findByRole("button", { name: zhCN["history.filter.moreLabel"] }));
    for (const id of [
      "history.hideCustom",
      "general.share.ownName",
      "general.share.otherNames",
      "general.share.card",
    ])
      await waitFor(() => expect(setting(id), id).not.toBeNull());
    collect();
    await user.keyboard("{Escape}");

    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
    const dialog = screen.getByRole("dialog", { name: zhCN["settings.title"] });
    for (const section of [
      "settings.appearance",
      "settings.general",
      "settings.rating",
      "settings.about",
    ] as const) {
      await user.click(within(dialog).getByRole("tab", { name: zhCN[section] }));
      if (section === "settings.rating")
        await waitFor(() => expect(setting("rating.customTiers")).not.toBeNull());
      collect();
    }

    const registered = SETTINGS.map((entry) => entry.id).sort();
    expect([...marks].sort(), "the marks on the pages and the registry").toEqual(registered);
  });
});

describe("the settings search (Ctrl K)", () => {
  it("opens and closes with Ctrl K and Esc, and starts with what needs attention, what is in effect, what goes online and what happened", async () => {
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
    expect(
      within(dialog)
        .getAllByRole("group")
        .map((group) => group.getAttribute("aria-label")),
    ).toEqual([
      zhCN["search.attention"],
      zhCN["search.active"],
      zhCN["search.network"],
      zhCN["search.recent"],
    ]);
    const recent = within(dialog).getByRole("group", { name: zhCN["search.recent"] });
    expect(
      within(recent).getByRole("option", {
        name: /^自动换心愿英雄.*已从备选席换到.*自动化 › 备选席/,
      }),
    ).toBeInTheDocument();
    const attention = within(dialog).getByRole("group", { name: zhCN["search.attention"] });
    const fix = within(attention).getByRole("option", { name: /^配装推荐/ });
    expect(fix).toHaveTextContent("自动写入装备方案：配装推荐关着，这项不会写入");
    expect(fix, "the first result, chosen").toHaveAttribute("aria-selected", "true");
    expect(
      within(dialog).getByText(translate("zh-CN", "search.total", { n: 115 })),
    ).toBeInTheDocument();

    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: zhCN["search.open"] })).toBeNull();
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(await screen.findByRole("dialog", { name: zhCN["search.open"] })).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    expect(screen.queryByRole("dialog", { name: zhCN["search.open"] })).toBeNull();
    // The title bar's icon opens the same search: the shortcut is in its name and its tooltip.
    const icon = screen.getByRole("button", { name: zhCN["search.openButton"] });
    expect(icon).toHaveAttribute("title", zhCN["search.openButton"]);
    expect(icon).toHaveAttribute("aria-keyshortcuts", "Control+K");
    expect(zhCN["search.openButton"]).toContain("Ctrl K");
    expect(icon, "an icon, no words beside it").toHaveTextContent("");
    await user.click(icon);
    expect(await screen.findByRole("dialog", { name: zhCN["search.open"] })).toBeInTheDocument();
  });

  it("opens 对局页设置 before it lands on a row folded inside it", async () => {
    const { backend } = await demo();
    const { user } = await renderApp(backend);
    await search(user, zhCN["postGameReport.switch"]);
    await user.keyboard("{Enter}");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["live.title"]);
    const row = await lit("general.postGame");
    expect(row).toBeVisible();
    expect(
      screen.getByRole("button", { name: new RegExp(`^${zhCN["live.settings"]}`) }),
    ).toHaveAttribute("aria-expanded", "true");
    await waitFor(() =>
      expect(
        within(row).getByRole("switch", { name: zhCN["postGameReport.switch"] }),
      ).toHaveFocus(),
    );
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
    expect(groups).toEqual([zhCN["nav.automation"], zhCN["nav.comeback"]]);
    const first = within(dialog).getByRole("option", { name: /^自动换心愿英雄/ });
    expect(first).toHaveAttribute("aria-selected", "true");
    expect(first).toHaveTextContent("自动化 › 备选席");
    expect(within(first).getByText(zhCN["search.on"])).toBeInTheDocument();
    // Read-only: no switch in a result.
    expect(within(dialog).queryByRole("switch")).toBeNull();

    // The bench's other switch, on the same page's 备选席, is the second.
    await user.keyboard("{ArrowDown}");
    const click = within(dialog).getByRole("option", { name: /^在客户端里随时点换备选席英雄/ });
    expect(click).toHaveAttribute("aria-selected", "true");
    expect(click).toHaveTextContent("自动化 › 备选席 › 在客户端里点换");
    await user.keyboard("{ArrowUp}{Enter}");
    expect(screen.queryByRole("dialog", { name: zhCN["search.open"] })).toBeNull();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["nav.automation"]);
    const row = await lit("automation.bench");
    const toggle = within(row).getByRole("switch", { name: zhCN["auto.bench"] });
    await waitFor(() => expect(toggle).toHaveFocus());
    // Going there changes nothing.
    expect(call.mock.calls.filter(([command]) => command === "set_settings")).toEqual([]);
  });

  it("finds bench swap timing and saves either choice with the arrow keys", async () => {
    const { backend, base } = await demo();
    const before = await base.call("get_settings");
    const { user } = await renderApp(backend);
    await search(user, "等客户端确认可换");
    const option = screen.getByRole("option", { name: /^换人时机/ });
    expect(option).toHaveTextContent("自动化 › 备选席");
    await user.keyboard("{Enter}");
    const row = await lit("automation.bench.timing");
    expect(row).toHaveTextContent("只在对局页提示，不会自动换人");
    const group = within(row).getByRole("radiogroup", { name: "换人时机" });
    expect(group).toHaveAccessibleDescription(zhCN["auto.benchTimingHint"]);
    const early = within(group).getByRole("radio", { name: "尽早尝试" });
    const wait = within(group).getByRole("radio", { name: "等客户端确认可换" });
    expect(early).toBeChecked();
    expect(early).toHaveAttribute("tabindex", "0");
    await waitFor(() => expect(early).toHaveFocus());
    await user.keyboard("{ArrowRight}");
    expect(wait).toHaveFocus();
    expect(wait).toBeChecked();
    await waitFor(async () => {
      const after = await base.call("get_settings");
      expect(after.automation.bench).toEqual({
        ...before.automation.bench,
        timing: "whenAvailable",
      });
      expect(after.plugin.benchNoCooldown).toBe(before.plugin.benchNoCooldown);
    });
    expect(screen.getByRole("switch", { name: "提示手动换心愿英雄" })).toBeChecked();
    await search(user, "自动换心愿英雄");
    const manual = screen.getByRole("option", { name: /^提示手动换心愿英雄/ });
    expect(manual).toHaveTextContent("自动化 › 备选席");
    expect(within(manual).getByText(zhCN["search.on"])).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(wait).toHaveFocus());
    await user.keyboard("{ArrowLeft}");
    expect(early).toHaveFocus();
    expect(screen.getByRole("switch", { name: "自动换心愿英雄" })).toBeChecked();
    await waitFor(async () =>
      expect((await base.call("get_settings")).automation.bench.timing).toBe("earliest"),
    );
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

  it("finds 玩家标记 by 黑名单, 备注 and 大神, and lands on its row without a client", async () => {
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
    for (const word of ["黑名单", "备注", "大神"]) {
      const box = await search(user, word);
      const dialog = screen.getByRole("dialog", { name: zhCN["search.open"] });
      expect(
        within(dialog).getByRole("group", { name: zhCN["nav.marks"] }),
        `${word} finds the page's rows`,
      ).toBeInTheDocument();
      await user.clear(box);
      await user.keyboard("{Escape}");
    }
    await search(user, "黑名单");
    const group = screen.getByRole("group", { name: zhCN["nav.marks"] });
    expect(within(group).getAllByRole("option")[0]).toHaveTextContent(/^进对局时提醒/);
    await user.click(within(group).getAllByRole("option")[0] as HTMLElement);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["marks.title"]);
    // The page is this PC's: no word that it needs the client.
    expect(screen.queryByText(zhCN["search.needsClient"])).toBeNull();
    await lit("marks.alert");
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

  it("returns Ctrl K and the global shortcuts when folding the Live settings during recording", async () => {
    const { backend } = await demo();
    const call = vi.spyOn(backend, "call");
    const { user, nav } = await renderApp(backend);
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.live"] }));
    const fold = screen.getByRole("button", { name: zhCN["live.settings"] });
    await user.click(fold);
    const row = setting("general.detailsHotkey") as HTMLElement;
    await user.click(within(row).getByRole("button", { name: zhCN["social.hotkeyRecord"] }));
    expect(call).toHaveBeenCalledWith("suspend_hotkey", { suspended: true });
    await user.click(fold);
    expect(row).not.toBeVisible();
    expect(call).toHaveBeenCalledWith("suspend_hotkey", { suspended: false });
    fireEvent.keyDown(window, { key: "k", ctrlKey: true, code: "KeyK" });
    expect(await screen.findByRole("combobox", { name: zhCN["search.open"] })).toHaveFocus();
    expect((await backend.call("get_settings")).general.detailsHotkey).toBeNull();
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

  it("closes 我的方案's dialog for a jump to the page under it", async () => {
    const { backend } = await demo();
    const { user, nav } = await renderApp(backend);
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.automation"] }));
    const presets = setting("action.forgetSetups") as HTMLElement;
    await user.click(within(presets).getByRole("button", { name: zhCN["loadout.presetsManage"] }));
    expect(screen.getByRole("dialog", { name: zhCN["settings.setups"] })).toBeVisible();
    await search(user, "自动接受对局");
    await user.keyboard("{Enter}");
    await lit("automation.accept");
    expect(screen.queryByRole("dialog", { name: zhCN["settings.setups"] })).toBeNull();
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
    await search(user, zhCN["settings.closeToTray"]);
    await user.keyboard("{Enter}");
    const dialog = await screen.findByRole("dialog", { name: zhCN["settings.title"] });
    expect(within(dialog).getByRole("tab", { name: zhCN["settings.general"] })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    await lit("general.closeToTray");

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

  it("lands on 关于 › 新功能介绍, a row of its own with its 查看", async () => {
    const { backend } = await demo();
    const { user } = await renderApp(backend);
    await search(user, zhCN["settings.whatsNew"]);
    const results = screen.getByRole("dialog", { name: zhCN["search.open"] });
    expect(within(results).getByRole("option", { name: /^新功能介绍/ })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    await user.keyboard("{Enter}");
    const dialog = await screen.findByRole("dialog", { name: zhCN["settings.title"] });
    expect(within(dialog).getByRole("tab", { name: zhCN["settings.about"] })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    const row = await lit("action.whatsNew");
    // The row is named 新功能介绍 itself, not 版本 with a button at its end.
    expect(row.querySelector("label")).toHaveTextContent(/^新功能介绍$/);
    expect(within(row).getByRole("button", { name: "查看" })).toBeVisible();
  });

  it("lists the settings on other pages in the dialog's rail, each opening its page", async () => {
    const { backend } = await demo();
    const { user } = await renderApp(backend);
    fireEvent.keyDown(window, { key: ",", ctrlKey: true });
    const dialog = screen.getByRole("dialog", { name: zhCN["settings.title"] });
    const elsewhere = within(dialog).getByRole("navigation", { name: zhCN["search.elsewhere"] });
    // In the sidebar's order: 对局 and 战绩 now hold settings of their own too.
    expect(
      within(elsewhere)
        .getAllByRole("button")
        .map((button) => button.textContent),
    ).toEqual(["对局5", "战绩4", "自动化47", "工具9", "客户端增强10", "快捷喊话19", "玩家标记4"]);
    await user.click(within(elsewhere).getByRole("button", { name: /自动化\s*47/ }));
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

describe("the overview's summary", () => {
  /** The overview's one line. */
  const summary = () => document.querySelector<HTMLElement>('[data-spot="overview.summary"]');
  /** The N of 「N 项生效」 in `text`, or 0 without one. */
  const inEffect = (text: string | null | undefined) =>
    Number(/(\d+) 项生效/.exec(text ?? "")?.[1] ?? 0);

  it("counts what is in effect and what needs attention, alone in the window, and opens the search on the first to fix", async () => {
    const { backend } = await demo((settings) => ({
      ...settings,
      builds: { ...settings.builds, enabled: false },
      automation: { ...settings.automation, itemSets: true },
    }));
    const { user, nav } = await renderApp(backend);
    await waitFor(() => expect(summary()).toHaveTextContent("1 项需处理"));
    const line = summary() as HTMLElement;
    expect(line).toHaveTextContent(/^\d+ 项生效·1 项需处理查看$/);
    expect(within(line).queryByRole("switch"), "no switch on the overview").toBeNull();
    // The status bar says it no more: one count on the screen.
    const status = screen.getByRole("contentinfo");
    expect(status).not.toHaveTextContent("项生效");
    expect(status).not.toHaveTextContent("需处理");
    expect(inEffect(line.textContent)).toBeGreaterThan(0);

    await user.click(line);
    const dialog = await screen.findByRole("dialog", { name: zhCN["search.open"] });
    const attention = within(dialog).getByRole("group", { name: zhCN["search.attention"] });
    const first = within(attention).getAllByRole("option")[0] as HTMLElement;
    expect(first).toHaveAttribute("aria-selected", "true");
    expect(first).toHaveTextContent("自动写入装备方案：配装推荐关着，这项不会写入");
    // 正在生效 counts as the summary does: the blocked one is not among them.
    const active = within(dialog).getByRole("group", { name: zhCN["search.active"] });
    expect(within(active).getAllByRole("option")).toHaveLength(inEffect(line.textContent));
    expect(within(active).queryByRole("option", { name: /^自动写入装备方案/ })).toBeNull();

    await user.keyboard("{Enter}");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["nav.automation"]);
    expect(screen.queryByRole("dialog", { name: zhCN["settings.title"] })).toBeNull();
    const builds = await lit("general.builds");
    // The focus goes to the row's switch, not to the link in its help.
    await waitFor(() =>
      expect(within(builds).getByRole("switch", { name: zhCN["loadout.builds"] })).toHaveFocus(),
    );
    // Both rows say it: the switch that keeps it from working, and the row it keeps.
    expect(builds).toHaveTextContent(
      translate("zh-CN", "deps.offWrites", { feature: zhCN["loadout.itemSets"] }),
    );
    expect(
      within(builds).getByRole("button", { name: /^自动化 › 装备方案 › 自动写入装备方案/ }),
    ).toBeInTheDocument();
    const itemSets = setting("automation.itemSets") as HTMLElement;
    expect(itemSets).toHaveTextContent(zhCN["active.block.buildsOff"]);
    expect(
      within(itemSets).getByRole("button", { name: /^去打开 · 自动化 › 配装推荐/ }),
    ).toHaveAttribute("title", "前往 自动化 › 配装推荐");
    // The 清除 row's help no longer speaks of it.
    expect(setting("action.clearItemSets")).toHaveTextContent(zhCN["loadout.itemSetsNote"]);

    await user.click(within(builds).getByRole("switch", { name: zhCN["loadout.builds"] }));
    await waitFor(() => expect(itemSets.querySelector("[data-attention]")).toBeNull());
    expect(builds.querySelector("[data-attention]")).toBeNull();
    // Back on the overview, the one count has nothing to fix any more.
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.overview"] }));
    await waitFor(() => expect(summary()).not.toHaveTextContent("需处理"));
  });

  it("opens the search on 正在生效 while nothing needs attention, each with its parameters, and what goes online beside it", async () => {
    const { backend } = await demo();
    const { user, nav } = await renderApp(backend);
    await waitFor(() => expect(summary()).toHaveTextContent(/^\d+ 项生效查看$/));
    const n = inEffect(summary()?.textContent);
    await user.click(summary() as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: zhCN["search.open"] });
    expect(within(dialog).queryByRole("group", { name: zhCN["search.attention"] })).toBeNull();
    const active = within(dialog).getByRole("group", { name: zhCN["search.active"] });
    expect(active).toHaveTextContent(`${zhCN["search.active"]}${n}`);
    const accept = within(active).getByRole("option", { name: /^自动接受对局/ });
    expect(accept).toHaveAttribute("aria-selected", "true");
    expect(accept).toHaveTextContent("自动接受对局自动化 › 匹配成功等 1.5 秒 · 全部模式");
    // Read-only, as every result.
    expect(within(dialog).queryByRole("switch")).toBeNull();
    // 联网: where what is on connects, not counted.
    const online = within(dialog).getByRole("group", { name: zhCN["search.network"] });
    expect(online).toHaveTextContent(zhCN["search.notCounted"]);
    expect(within(online).getByRole("option", { name: /^自动检查更新/ })).toHaveTextContent(
      "download.firlab.app · GitHub",
    );
    expect(within(online).getByRole("option", { name: /^配装推荐/ })).toHaveTextContent("OP.GG");
    await user.keyboard("{Enter}");
    await lit("automation.accept");

    // From any other page the title bar's search opens the same list; the status bar holds no
    // count to open it from.
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.history"] }));
    expect(screen.queryByRole("button", { name: /项生效/ })).toBeNull();
    await user.click(screen.getByRole("button", { name: zhCN["search.openButton"] }));
    const again = await screen.findByRole("dialog", { name: zhCN["search.open"] });
    expect(
      within(within(again).getByRole("group", { name: zhCN["search.active"] })).getAllByRole(
        "option",
      )[0],
    ).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["history.title"]);
  });

  it("lets a long value give way to the label: the value is capped and cut, the label and its path cut too", async () => {
    const { backend } = await demo();
    const { user } = await renderApp(backend);
    await waitFor(() => expect(summary()).toHaveTextContent(/^\d+ 项生效查看$/));
    await search(user, "");
    const dialog = await screen.findByRole("dialog", { name: zhCN["search.open"] });
    const active = within(dialog).getByRole("group", { name: zhCN["search.active"] });
    // 客户端增强's value names its six in-client features: the longest of the list.
    const plugin = within(active).getByRole("option", {
      name: new RegExp(`^${zhCN["nav.plugin"]}`),
    });
    const value = plugin.querySelector<HTMLElement>("[data-part='value']");
    expect(value).toHaveTextContent(/项客户端内功能/);
    // jsdom lays nothing out: the classes are the layout. The value shrinks, up to a cap…
    expect(value).toHaveClass("min-w-0");
    expect(value).not.toHaveClass("shrink-0");
    expect(value?.className).toMatch(/max-w-\[\d+%\]/);
    // …its words are cut with an ellipsis and read whole on hover…
    const words = within(value as HTMLElement).getByText(/项客户端内功能/);
    expect(words).toHaveClass("truncate");
    expect(words).toHaveAttribute("title", words.textContent);
    // …and the side that keeps the room is the label's: its name and its path cut, never squeezed
    // to a character by a value that does not give way.
    const label = plugin.querySelector<HTMLElement>("[data-part='label']");
    expect(label).toHaveClass("min-w-0", "flex-1");
    expect(within(label as HTMLElement).getByText(zhCN["nav.plugin"])).toHaveClass("truncate");
    expect(label?.querySelector("[data-part='path']")).toHaveClass("truncate");
    // 联网's hosts give way the same, on one line.
    const online = within(dialog).getByRole("group", { name: zhCN["search.network"] });
    const hosts = within(within(online).getByRole("option", { name: /^配装推荐/ })).getByText(
      /OP\.GG/,
    );
    expect(hosts).toHaveClass("truncate");
    expect(hosts).toHaveAttribute("title", hosts.textContent);
  });

  it("lists a feature that something keeps from working under 需要处理 alone", async () => {
    const { backend } = await demo((settings) => ({
      ...settings,
      automation: { ...settings.automation, loadout: { applyMine: false, recommended: true } },
      plugin: { ...settings.plugin, auto: false },
    }));
    const { user } = await renderApp(backend);
    await waitFor(() => expect(summary()).toHaveTextContent("2 项需处理"));
    await user.click(summary() as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: zhCN["search.open"] });
    const attention = within(dialog).getByRole("group", { name: zhCN["search.attention"] });
    expect(attention).toHaveTextContent("没有我的方案时用推荐：自动应用我的方案关着，这项不会生效");
    expect(attention).toHaveTextContent(translate("zh-CN", "active.block.pluginOff", { n: 6 }));
    const active = within(dialog).getByRole("group", { name: zhCN["search.active"] });
    expect(within(active).queryByRole("option", { name: /^没有我的方案时用推荐/ })).toBeNull();
    expect(within(active).queryByRole("option", { name: /^客户端/ })).toBeNull();
  });

  it("says nothing is on and goes to 自动化, counting no shortcut and no online feature", async () => {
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
      // 玩家标记: the demo has a marked player, so the alert would act.
      quiet.marks.alert = false;
      // 赛后战报 acts at each game's end by itself.
      quiet.general.postGame.enabled = false;
      quiet.general.hotkey = "Alt+Backquote";
      quiet.general.autoUpdate = true;
      return quiet;
    });
    const { user, nav } = await renderApp(backend);
    await waitFor(() => expect(summary()).toHaveTextContent(zhCN["summary.none"]));
    expect(summary()).toHaveTextContent(zhCN["summary.goAutomation"]);
    expect(screen.getByRole("contentinfo")).not.toHaveTextContent("项生效");
    await user.click(summary() as HTMLElement);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["nav.automation"]);
    await user.click(
      within(setting("automation.accept") as HTMLElement).getByRole("switch", {
        name: zhCN["auto.accept"],
      }),
    );
    expect(screen.getByRole("contentinfo")).not.toHaveTextContent("项生效");
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.overview"] }));
    await waitFor(() => expect(summary()).toHaveTextContent(/^1 项生效查看$/));
  });

  it("says what is on waits for the client while none is connected", async () => {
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
    await renderApp(offline);
    await waitFor(() => expect(summary()).toHaveTextContent(/^\d+ 项已打开，连上客户端后生效/));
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
    await waitFor(() => expect(reads).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(summary()).toHaveTextContent(/^\d+ 项生效查看$/));
    // The summary, the status bar and the search share one read.
    await search(user, "");
    expect(reads).toHaveBeenCalledTimes(1);
    await user.keyboard("{Escape}");
    expect(summary()).not.toHaveTextContent("需处理");

    // The shell's set-up on connecting found the link needs the rights.
    const current = await backend.call("get_plugin_status");
    await act(async () => {
      plugin.forEach((handler) =>
        handler({ ...current, active: false, needsElevation: true, setupError: "denied" }),
      );
    });
    expect(summary()).toHaveTextContent("1 项需处理");
    expect(screen.getByRole("contentinfo")).not.toHaveTextContent("需处理");
    await search(user, "");
    expect(
      within(screen.getByRole("group", { name: zhCN["search.attention"] })).getByRole("option", {
        name: /^启用客户端增强/,
      }),
    ).toHaveTextContent(zhCN["plugin.loaderNeedsAdmin"]);
    expect(reads).toHaveBeenCalledTimes(1);
  });
});

describe("what keeps a feature from working, said on its row", () => {
  it("keeps the bench's two switches in one panel, and says on each side what 客户端增强 switched off keeps", async () => {
    const { backend } = await demo((settings) => ({
      ...settings,
      plugin: { ...settings.plugin, auto: false },
    }));
    const { user, nav } = await renderApp(backend);
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.automation"] }));
    const bench = await waitFor(() => {
      const found = setting("automation.bench");
      expect(found).not.toBeNull();
      return found as HTMLElement;
    });
    const click = setting("plugin.benchNoCooldown") as HTMLElement;
    const panel = bench.closest("div.rounded-10");
    expect(click.closest("div.rounded-10"), "one panel for the bench").toBe(panel);
    expect(panel?.querySelector("[data-related]"), "no 相关 line between them").toBeNull();
    expect(
      within(click).getByRole("switch", { name: zhCN["plugin.benchNoCooldown"] }),
    ).toBeChecked();
    expect(click).toHaveTextContent(zhCN["attention.pluginOff"]);
    await user.click(
      within(click).getByRole("button", { name: /^去打开 · 客户端增强 › 状态 › 启用客户端增强/ }),
    );
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["plugin.title"]);
    await lit("plugin.auto");
    // 客户端增强's own panel counts its rows only: the bench's click is not one of them.
    expect(setting("plugin.benchNoCooldown")).toBeNull();
    const line = document.querySelector('[data-attention="plugin.features"]') as HTMLElement;
    expect(line).toHaveTextContent(translate("zh-CN", "attention.pluginOffPanel", { n: 5 }));
    expect(within(line).getByRole("button", { name: zhCN["plugin.enable"] })).toBeInTheDocument();
    cleanup();

    // The bench's click alone switched on: the panel has nothing of its own to say.
    const alone = await demo((settings) => {
      const plugin = { ...settings.plugin, auto: false };
      for (const key of [
        "teamPanel",
        "friendStatus",
        "lobbyPanel",
        "historyInClient",
        "loadoutPanel",
        "hidePromotions",
      ] as const)
        plugin[key] = false;
      return { ...settings, plugin: { ...plugin, benchNoCooldown: true } };
    });
    const again = await renderApp(alone.backend);
    await again.user.click(within(again.nav).getByRole("button", { name: zhCN["nav.plugin"] }));
    await waitFor(() => expect(setting("plugin.teamPanel")).not.toBeNull());
    expect(document.querySelector('[data-attention="plugin.features"]')).toBeNull();
    await again.user.click(within(again.nav).getByRole("button", { name: zhCN["nav.automation"] }));
    await waitFor(() =>
      expect(setting("plugin.benchNoCooldown")).toHaveTextContent(zhCN["attention.pluginOff"]),
    );
  });

  it("says an empty champion order, no mode chosen and a missing shortcut where they are, while the rule is on", async () => {
    /** Every lane of a champion order, empty. */
    const empty = <T extends object>(pool: T): T =>
      Object.fromEntries(Object.keys(pool).map((lane) => [lane, []])) as T;
    const { backend } = await demo((settings) => ({
      ...settings,
      automation: {
        ...settings.automation,
        pick: {
          ...settings.automation.pick,
          enabled: true,
          champions: empty(settings.automation.pick.champions),
        },
        ban: {
          ...settings.automation.ban,
          enabled: false,
          champions: empty(settings.automation.ban.champions),
        },
        accept: { ...settings.automation.accept, enabled: true },
        playAgain: false,
        scopes: { ...settings.automation.scopes, accept: [], playAgain: [] },
        callout: { ...settings.automation.callout, inGame: true, hotkey: null },
      },
    }));
    const { user, nav } = await renderApp(backend);
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.automation"] }));
    const pool = await waitFor(() => {
      const found = setting("automation.pick.champions");
      expect(found).not.toBeNull();
      return found as HTMLElement;
    });
    expect(pool).toHaveTextContent(
      translate("zh-CN", "attention.noPickChampions", { feature: zhCN["auto.pick"] }),
    );
    // The rule's own list is empty: said in the muted tone, with no warning triangle, and not
    // counted as needing attention (an ARAM player has nothing to fix here).
    const unsetLine = pool.querySelector("[data-attention]") as HTMLElement;
    expect(unsetLine).toHaveAttribute("data-quiet");
    expect(unsetLine).toHaveClass("text-fg-subtle");
    expect(unsetLine).not.toHaveClass("text-warning");
    expect(unsetLine.querySelector("svg")).toBeNull();
    // 自动禁用英雄 is off: its empty order is nobody's concern.
    expect(setting("automation.ban.champions")?.querySelector("[data-attention]")).toBeNull();
    // No mode: the warning tone while the rule is on, the plain help while it is off.
    expect(setting("automation.accept.modes")?.querySelector("[data-attention]")).toHaveTextContent(
      zhCN["auto.scopeNone"],
    );
    const playAgain = setting("automation.playAgain.modes") as HTMLElement;
    expect(playAgain).toHaveTextContent(zhCN["auto.scopeNone"]);
    expect(playAgain.querySelector("[data-attention]")).toBeNull();
    // The shortcut and the switch that needs it, far apart in one panel: both say it.
    expect(setting("automation.callout.hotkey")).toHaveTextContent(
      translate("zh-CN", "attention.noCalloutHotkey", { feature: zhCN["callout.inGame"] }),
    );
    const inGame = setting("automation.callout.inGame") as HTMLElement;
    expect(inGame).toHaveTextContent(zhCN["active.block.noCalloutHotkey"]);
    // All of them the rules' own unfinished setup: the status bar counts nothing to fix.
    expect(document.body).not.toHaveTextContent("需处理");
    await user.click(
      within(inGame).getByRole("button", {
        name: /^去设置 · 自动化 › 战力喊话 › 发送喊话的快捷键/,
      }),
    );
    await lit("automation.callout.hotkey");
  });
});

describe("a jump to 战绩 › 更多", () => {
  /** A page body `width` px wide: below 932px the History page is one column. */
  function contentWidth(width: number) {
    class Observer {
      readonly #report: ResizeObserverCallback;
      constructor(report: ResizeObserverCallback) {
        this.#report = report;
      }
      observe(target: Element) {
        this.#report(
          [{ target, contentRect: { width, height: 600 } } as unknown as ResizeObserverEntry],
          this as unknown as ResizeObserver,
        );
      }
      unobserve() {}
      disconnect() {}
    }
    vi.stubGlobal("ResizeObserver", Observer);
    onTestFinished(() => {
      vi.unstubAllGlobals();
    });
  }

  /** Searches for 分享这一局默认卡片 and goes there. */
  async function jump(user: ReturnType<typeof userEvent.setup>) {
    await search(user, zhCN["settings.share.card"]);
    await user.keyboard("{Enter}");
    const popover = await screen.findByRole("dialog", { name: zhCN["history.filter.moreLabel"] });
    const row = await lit("general.share.card");
    expect(popover).toContainElement(row);
    await waitFor(() =>
      expect(within(row).getByRole("radio", { name: zhCN["share.card.personal"] })).toHaveFocus(),
    );
    return popover;
  }

  it("opens the popover from another page, and from the ability view back on the games", async () => {
    const { backend } = await demo();
    const { user, nav } = await renderApp(backend);
    await jump(user);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["history.title"]);
    await user.keyboard("{Escape}");

    const view = screen.getByRole("radiogroup", { name: zhCN["history.view"] });
    await user.click(within(view).getByRole("radio", { name: zhCN["history.ability"] }));
    expect(screen.queryByRole("button", { name: zhCN["history.filter.moreLabel"] })).toBeNull();
    await jump(user);
    expect(within(view).getByRole("radio", { name: zhCN["history.games"] })).toHaveAttribute(
      "aria-checked",
      "true",
    );
    // A jump to the page alone opens no popover.
    await user.keyboard("{Escape}");
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.overview"] }));
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.history"] }));
    await screen.findByRole("button", { name: zhCN["history.filter.moreLabel"] });
    expect(screen.queryByRole("dialog", { name: zhCN["history.filter.moreLabel"] })).toBeNull();
  });

  it("goes back to the list from a game opened in one column", async () => {
    contentWidth(728);
    const { backend } = await demo();
    const { user, nav } = await renderApp(backend);
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.history"] }));
    const list = await screen.findByRole("list", { name: zhCN["history.list"] });
    await user.click(within(list).getAllByRole("button")[1] as HTMLElement);
    expect(screen.getByRole("button", { name: zhCN["history.backToList"] })).toBeInTheDocument();
    await jump(user);
    expect(screen.queryByRole("button", { name: zhCN["history.backToList"] })).toBeNull();
  });

  it("stays on the history shown, a teammate's", async () => {
    const { backend, openHistory } = await demo();
    const { user } = await renderApp(backend);
    await openHistory("demo-3");
    expect(await screen.findByText("野区观光客#10005")).toBeInTheDocument();
    await jump(user);
    expect(screen.getByText("野区观光客#10005")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: zhCN["history.mine"] })).not.toBeNull();
  });

  it("keeps the other regions of a player searched for by Riot ID", async () => {
    const { backend: base } = await demo();
    const call = base.call.bind(base) as (command: string, ...args: unknown[]) => Promise<unknown>;
    const backend: Backend = {
      ...base,
      call: ((command: string, ...args: unknown[]) =>
        command === "get_player_regions"
          ? Promise.resolve(["HN1"])
          : call(command, ...args)) as Backend["call"],
    };
    const { user, nav } = await renderApp(backend);
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.history"] }));
    await user.type(await screen.findByRole("textbox", { name: zhCN["history.search"] }), "某人#1");
    await user.click(screen.getByRole("button", { name: zhCN["history.find"] }));
    const also = await screen.findByRole("group", { name: zhCN["history.alsoIn"] });
    expect(within(also).getByRole("button", { name: zhCN["history.region.hn1"] })).toBeVisible();
    await jump(user);
    const after = screen.getByRole("group", { name: zhCN["history.alsoIn"] });
    expect(within(after).getByRole("button", { name: zhCN["history.region.hn1"] })).toBeVisible();
  });
});

describe("the help under a row", () => {
  /** The ten longest help lines of 0.0.29, each now one line, with its details in `<key>More`
   *  (`postGame.more` for `postGame.hint`). */
  const SHORTENED: [help: MessageKey, more: MessageKey][] = [
    ["loadout.ruleHint", "loadout.ruleMore"],
    ["comeback.inGameHint", "comeback.inGameMore"],
    ["callout.inGameHint", "callout.inGameMore"],
    ["loadout.recommendedHint", "loadout.recommendedMore"],
    ["auto.templateHint", "auto.templateMore"],
    ["callout.linesHint", "callout.linesMore"],
    ["postGame.hint", "postGame.more"],
    ["details.hotkeyHint", "details.hotkeyMore"],
    ["phrase.listHint", "phrase.listMore"],
    ["plugin.penguIfeoHint", "plugin.penguIfeoMore"],
  ];

  it("keeps the ten longest to one line, both languages, their details kept for the question mark", () => {
    for (const [help, more] of SHORTENED) {
      // One line of a row's help at the window's default width, 868px of 12px text (measured at
      // 1240px): about 70 Chinese characters (840px), or 150 English ones (about 840px).
      expect(zhCN[help].length, help).toBeLessThanOrEqual(70);
      expect(en[help].length, help).toBeLessThanOrEqual(150);
      expect(zhCN[more].trim(), more).not.toBe("");
      expect(en[more].trim(), more).not.toBe("");
    }
  });

  it("opens a row's details from the question mark beside its label, and the search still finds their words", async () => {
    const { backend } = await demo();
    const { user, nav } = await renderApp(backend);
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.automation"] }));
    await waitFor(() => expect(setting("automation.loadout")).not.toBeNull());
    const row = setting("automation.loadout") as HTMLElement;
    expect(row).toHaveTextContent(zhCN["loadout.ruleHint"]);
    expect(row).not.toHaveTextContent(zhCN["loadout.ruleMore"]);
    const more = within(row).getByRole("button", {
      name: translate("zh-CN", "common.moreAbout", { label: zhCN["loadout.rule"] }),
    });
    expect(more).toHaveAttribute("aria-expanded", "false");
    await user.click(more);
    expect(more).toHaveAttribute("aria-expanded", "true");
    expect(await screen.findByText(zhCN["loadout.ruleMore"])).toBeVisible();
    await user.keyboard("{Escape}");
    expect(screen.queryByText(zhCN["loadout.ruleMore"])).toBeNull();
    // A jump's focus goes to the row's own control, never to the question mark before it.
    await search(user, zhCN["loadout.rule"]);
    await user.keyboard("{Enter}");
    const landed = await lit("automation.loadout");
    await waitFor(() =>
      expect(within(landed).getByRole("switch", { name: zhCN["loadout.rule"] })).toHaveFocus(),
    );

    // 无边框 is only in 对局详情快捷键's details: the search reads them as it reads the help.
    expect(zhCN["details.hotkeyHint"]).not.toContain("无边框");
    expect(zhCN["details.hotkeyMore"]).toContain("无边框");
    await search(user, "无边框");
    const dialog = screen.getByRole("dialog", { name: zhCN["search.open"] });
    expect(
      within(dialog).getByRole("option", { name: new RegExp(`^${zhCN["details.hotkey"]}`) }),
    ).toBeInTheDocument();
  });
});
