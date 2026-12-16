// The 玩家标记 page against the demo client: the sidebar's last page and Ctrl 8, with or without a
// client; the list (search, the marks with their counts, the order, 50 a page, edit, delete with an
// undo), 添加 by Riot ID, 清空全部 with its export first, export and import; the feature's settings
// in the right column; and the alert's toast elsewhere in the window.
import type { Event, NoteTag } from "@winer/shared";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { App } from "../App";
import type { Backend, CommandName } from "../lib/backend";
import { demoBackend } from "../lib/demo";
import { translate } from "../lib/i18n";
import { zhCN } from "../lib/i18n/zh-CN";

/** The demo client: with `events`, the core's events in the test's hand. */
function withEvents(base: Backend) {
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
  const push = (event: Event) =>
    act(async () => {
      handlers.forEach((handler) => handler(event));
    });
  return { backend, push };
}

/** `base` with some commands answered differently. */
function answering(
  base: Backend,
  answers: Partial<Record<CommandName, (args: never) => unknown>>,
): Backend {
  const call = base.call.bind(base) as (command: CommandName, ...args: unknown[]) => unknown;
  return {
    ...base,
    call: ((command: CommandName, ...args: unknown[]) => {
      const answer = answers[command];
      return answer
        ? Promise.resolve().then(() => answer(args[0] as never))
        : Promise.resolve(call(command, ...args));
    }) as Backend["call"],
  };
}

/** Marks `puuid` as `name` in the demo's notes before the page opens. */
async function mark(
  backend: Backend,
  puuid: string,
  gameName: string,
  tag: NoteTag | null,
  text = "",
) {
  await backend.call("set_player_note", {
    puuid,
    tag,
    text,
    name: { gameName, tagLine: "1" },
  });
}

async function openMarks(backend: Backend) {
  const user = userEvent.setup();
  render(<App backend={backend} />);
  const nav = await screen.findByRole("navigation", { name: zhCN["nav.label"] });
  await user.click(within(nav).getByRole("button", { name: zhCN["nav.marks"] }));
  return { user, nav };
}

const list = () => screen.findByRole("list", { name: zhCN["marks.list"] });
const filters = () => screen.getByRole("group", { name: zhCN["marks.filter"] });
const filter = (name: RegExp) => within(filters()).getByRole("button", { name });
const names = async () =>
  within(await list())
    .getAllByRole("listitem")
    .map((row) => within(row).getAllByRole("button")[0]?.textContent);

describe("the 玩家标记 page", () => {
  it("opens from the sidebar's last place and with Ctrl 8 without a client, Ctrl 1–7 keeping their pages", async () => {
    const backend = demoBackend({ offline: true });
    const { user, nav } = await openMarks(backend);
    const title = screen.getByRole("heading", { level: 1 });
    expect(title).toHaveTextContent(zhCN["marks.title"]);
    const entries = within(nav).getAllByRole("button");
    expect(
      entries.findIndex((entry) => entry.textContent === zhCN["nav.marks"]),
      "after 快捷喊话",
    ).toBe(entries.findIndex((entry) => entry.textContent === zhCN["nav.comeback"]) + 1);
    // No connection check: the demo's mark is listed with no client.
    expect(await names()).toEqual(["上等马#10010"]);
    fireEvent.keyDown(window, { key: "7", ctrlKey: true });
    expect(title).toHaveTextContent(zhCN["comeback.title"]);
    fireEvent.keyDown(window, { key: "8", ctrlKey: true });
    expect(title).toHaveTextContent(zhCN["marks.title"]);
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.tools"] }));
    expect(screen.queryByRole("list", { name: zhCN["marks.list"] }), "gone from 工具").toBeNull();
  });

  it("filters by mark with the counts the search leaves, and sorts by name", async () => {
    const backend = demoBackend();
    await mark(backend, "p-ace", "夜行的风", "ace", "中路很稳");
    await mark(backend, "p-rel", "老司机", "reliable", "会报点");
    await mark(backend, "p-text", "晚风", null, "只玩亚索");
    const { user } = await openMarks(backend);
    expect(await names()).toEqual(["晚风#1", "老司机#1", "夜行的风#1", "上等马#10010"]);
    expect(screen.getByText(translate("zh-CN", "marks.count", { n: 4 }))).toBeInTheDocument();
    expect(filters().textContent).toBe("全部4大神1靠谱1带不动1喷子0演员0只有备注1");

    await user.click(filter(/^大神/));
    expect(await names()).toEqual(["夜行的风#1"]);
    expect(filter(/^大神/)).toHaveAttribute("aria-pressed", "true");
    await user.click(filter(/^只有备注/));
    expect(await names()).toEqual(["晚风#1"]);
    await user.click(filter(/^全部/));

    // By name, or by what the note says.
    await user.type(screen.getByRole("textbox", { name: zhCN["marks.search"] }), "夜行");
    expect(await names()).toEqual(["夜行的风#1"]);
    expect(filters().textContent, "the counts follow the search").toBe(
      "全部1大神1靠谱0带不动0喷子0演员0只有备注0",
    );
    await user.clear(screen.getByRole("textbox", { name: zhCN["marks.search"] }));
    await user.type(screen.getByRole("textbox", { name: zhCN["marks.search"] }), "亚索");
    expect(await names()).toEqual(["晚风#1"]);
    await user.clear(screen.getByRole("textbox", { name: zhCN["marks.search"] }));

    const sort = screen.getByRole("radiogroup", { name: zhCN["marks.sort"] });
    await user.click(within(sort).getByRole("radio", { name: zhCN["marks.sort.name"] }));
    const sorted = await names();
    expect(sorted).toEqual([...sorted].sort((a, b) => String(a).localeCompare(String(b))));
  });

  it("lists 50 a page", async () => {
    const backend = demoBackend();
    for (let index = 0; index < 120; index += 1)
      await mark(backend, `p-${index}`, `玩家${String(index).padStart(3, "0")}`, "weak");
    const { user } = await openMarks(backend);
    expect(within(await list()).getAllByRole("listitem")).toHaveLength(50);
    const pager = screen.getByRole("navigation", { name: zhCN["marks.pages"] });
    await user.click(within(pager).getByRole("button", { name: "第 3 页" }));
    expect(within(await list()).getAllByRole("listitem")).toHaveLength(21);
  });

  it("edits a mark in place and says the note's limit", async () => {
    const backend = demoBackend();
    const call = vi.spyOn(backend, "call");
    const { user } = await openMarks(backend);
    await user.click(await screen.findByRole("button", { name: "修改对 上等马#10010 的标记" }));
    const tags = await screen.findByRole("radiogroup", { name: zhCN["note.tag"] });
    expect(within(tags).getByRole("radio", { name: "带不动" })).toBeChecked();
    await user.click(within(tags).getByRole("radio", { name: "演员" }));
    await user.click(screen.getByRole("button", { name: zhCN["note.save"] }));
    expect(call).toHaveBeenCalledWith(
      "set_player_note",
      expect.objectContaining({ puuid: "demo-7", tag: "troll" }),
    );
    await waitFor(async () =>
      expect(within(await list()).getByText(zhCN["note.tag.troll"])).toBeInTheDocument(),
    );
    expect(
      screen.getByText(translate("zh-CN", "marks.footer", { limit: 5000, text: 200 })),
    ).toBeInTheDocument();
  });

  it("adds a player by Riot ID, and edits the one mark a player already has", async () => {
    const backend = demoBackend();
    const call = vi.spyOn(backend, "call");
    const { user } = await openMarks(backend);
    await user.click(screen.getByRole("button", { name: zhCN["marks.add"] }));
    const dialog = await screen.findByRole("dialog", { name: zhCN["marks.addTitle"] });
    const field = within(dialog).getByRole("textbox", { name: zhCN["marks.addInput"] });
    await user.type(field, "野区观光客");
    await user.click(within(dialog).getByRole("button", { name: zhCN["marks.find"] }));
    expect(within(dialog).getByText(zhCN["marks.needTag"])).toBeInTheDocument();
    await user.type(field, "#10005");
    await user.click(within(dialog).getByRole("button", { name: zhCN["marks.find"] }));
    expect(call).toHaveBeenCalledWith("find_player", { riotId: "野区观光客#10005" });
    const tags = await within(dialog).findByRole("radiogroup", { name: zhCN["note.tag"] });
    await user.click(within(tags).getByRole("radio", { name: "靠谱" }));
    await user.click(within(dialog).getByRole("button", { name: zhCN["note.save"] }));
    expect(call).toHaveBeenCalledWith("set_player_note", {
      puuid: "demo-3",
      tag: "reliable",
      text: "",
      name: { gameName: "野区观光客", tagLine: "10005" },
    });
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: zhCN["marks.addTitle"] })).toBeNull(),
    );
    await waitFor(async () => expect(await names()).toContain("野区观光客#10005"));

    // Found again: the mark they have, to change; never a second one.
    await user.click(screen.getByRole("button", { name: zhCN["marks.add"] }));
    const again = await screen.findByRole("dialog", { name: zhCN["marks.addTitle"] });
    await user.type(
      within(again).getByRole("textbox", { name: zhCN["marks.addInput"] }),
      "野区观光客#10005{Enter}",
    );
    expect(await within(again).findByText(zhCN["marks.already"])).toBeInTheDocument();
    expect(
      await within(again).findByRole("radio", { name: "靠谱", checked: true }),
    ).toBeInTheDocument();
  });

  it("finds only the players this PC kept while no client is connected, and says so", async () => {
    const backend = demoBackend({ offline: true });
    const call = vi.spyOn(backend, "call");
    const { user } = await openMarks(backend);
    await user.click(screen.getByRole("button", { name: zhCN["marks.add"] }));
    const dialog = await screen.findByRole("dialog", { name: zhCN["marks.addTitle"] });
    expect(within(dialog).getByText(zhCN["marks.offline"])).toBeInTheDocument();
    const field = within(dialog).getByRole("textbox", { name: zhCN["marks.addInput"] });
    await user.type(field, "风一样的男子#0001{Enter}");
    expect(await within(dialog).findByText(zhCN["marks.notFound"])).toBeInTheDocument();
    await user.clear(field);
    await user.type(field, "野区观光客#10005{Enter}");
    expect(call).toHaveBeenCalledWith("find_stored_player", { riotId: "野区观光客#10005" });
    expect(
      await within(dialog).findByRole("radiogroup", { name: zhCN["note.tag"] }),
    ).toBeInTheDocument();
  });

  it("clears every mark only once asked, offering the export first", async () => {
    const backend = demoBackend();
    await mark(backend, "p-ace", "夜行的风", "ace");
    const call = vi.spyOn(backend, "call");
    const { user } = await openMarks(backend);
    await list();
    await user.click(screen.getByRole("button", { name: zhCN["marks.more"] }));
    await user.click(screen.getByRole("menuitem", { name: zhCN["marks.clear"] }));
    const dialog = await screen.findByRole("dialog", {
      name: translate("zh-CN", "marks.clearTitle", { n: 2 }),
    });
    expect(dialog).toHaveTextContent("大神 1 · 带不动 1");
    expect(dialog).toHaveTextContent(zhCN["marks.clearBody"]);
    expect(call).not.toHaveBeenCalledWith("clear_player_notes");

    await user.click(within(dialog).getByRole("button", { name: zhCN["marks.clearExport"] }));
    expect(call).toHaveBeenCalledWith("export_player_notes", {
      stem: expect.stringMatching(/^winer-player-marks-\d{4}-\d{2}-\d{2}$/),
    });
    expect(
      await screen.findByText(/^已导出 2 人到 下载 › winer-player-marks-/),
    ).toBeInTheDocument();
    expect(screen.getByText(zhCN["marks.exportHint"])).toBeInTheDocument();

    await user.click(within(dialog).getByRole("button", { name: zhCN["marks.clearConfirm"] }));
    expect(call).toHaveBeenCalledWith("clear_player_notes");
    expect(
      await screen.findByText(translate("zh-CN", "marks.cleared", { n: 2 })),
    ).toBeInTheDocument();
    expect(await screen.findByText(zhCN["marks.empty"])).toBeInTheDocument();
  });

  it("imports an export, each player's newer mark winning, and refuses another file", async () => {
    const backend = demoBackend();
    const { user } = await openMarks(backend);
    await list();
    const file = (name: string, contents: unknown) =>
      new File([JSON.stringify(contents)], name, { type: "application/json" });
    const input = screen.getByLabelText(zhCN["marks.import"], { selector: "input" });
    await user.upload(
      input,
      file("winer-player-marks.json", {
        format: "winer-player-marks",
        version: 1,
        exportedAt: 1,
        marks: [
          { puuid: "p-new", tag: "reliable", mark: "ace", text: "新", name: null, updatedAt: 5 },
          { puuid: "demo-7", tag: "weak", text: "旧的", name: null, updatedAt: 1 },
        ],
      }),
    );
    expect(
      await screen.findByText(
        translate("zh-CN", "marks.imported", { n: 2, added: 1, updated: 0, skipped: 1 }),
      ),
    ).toBeInTheDocument();
    // An export keeps 大神 in its own field: it reads back as 大神.
    await waitFor(async () =>
      expect(within(await list()).getByText(zhCN["note.tag.ace"])).toBeInTheDocument(),
    );

    await user.upload(input, file("settings.json", { general: {} }));
    expect(await screen.findByText(zhCN["marks.notMarks"])).toBeInTheDocument();
  });

  it("says when the file was set aside, and when the list is full", async () => {
    const backend = answering(demoBackend(), {
      get_player_notes_status: () => ({
        count: 1,
        limit: 1,
        textLimit: 200,
        movedAside: true,
        unreadable: false,
      }),
    });
    await openMarks(backend);
    expect(await screen.findByText(zhCN["marks.movedAside"])).toBeInTheDocument();
    expect(await screen.findByText(translate("zh-CN", "marks.full", { n: 1 }))).toBeInTheDocument();
    expect(screen.getByRole("button", { name: zhCN["marks.add"] })).toBeDisabled();
  });

  it("lists a mark whose time no date can show, with a dash for its day", async () => {
    const backend = answering(demoBackend(), {
      list_player_notes: () => [
        {
          puuid: "far",
          note: {
            tag: "weak",
            text: "时间坏了",
            name: { gameName: "远方", tagLine: "1" },
            updatedAt: 9_000_000_000_000_000,
          },
        },
      ],
    });
    await openMarks(backend);
    const row = (await within(await list()).findByText("时间坏了")).closest("li") as HTMLElement;
    expect(within(row).getByText("—")).toBeInTheDocument();
    expect(
      within(row).getByRole("button", {
        name: translate("zh-CN", "note.deleteOf", { name: "远方#1" }),
      }),
      "still deletable",
    ).toBeInTheDocument();
  });
});

describe("the 玩家标记 page's settings", () => {
  it("keeps the alert, its marks, the enemies and the client's marks here, saving each", async () => {
    const backend = demoBackend();
    const call = vi.spyOn(backend, "call");
    const { user } = await openMarks(backend);
    const saved = () =>
      (
        call.mock.calls.filter(([name]) => name === "set_settings").at(-1)?.[1] as {
          settings: { marks: unknown };
        }
      )?.settings.marks;
    await user.click(screen.getByRole("switch", { name: zhCN["marks.enemies"] }));
    await waitFor(() => expect(saved()).toMatchObject({ enemies: true }));
    // Every mark chosen by default; one taken out.
    const tags = screen.getByRole("group", { name: zhCN["marks.alertTags"] });
    expect(within(tags).getAllByRole("button", { pressed: true })).toHaveLength(5);
    await user.click(within(tags).getByRole("button", { name: "靠谱" }));
    await waitFor(() =>
      expect(saved()).toMatchObject({ alertTags: expect.objectContaining({ reliable: false }) }),
    );
    // None chosen: both rows say nothing will alert, quietly (the rule's own unfinished setup).
    for (const name of ["大神", "带不动", "喷子", "演员"])
      await user.click(within(tags).getByRole("button", { name }));
    await waitFor(() =>
      expect(
        document.querySelectorAll(
          '[data-attention="marks.alert"], [data-attention="marks.alertTags"]',
        ),
      ).toHaveLength(2),
    );
    for (const line of document.querySelectorAll(
      '[data-attention="marks.alert"], [data-attention="marks.alertTags"]',
    ))
      expect(line).toHaveAttribute("data-quiet", "true");
    expect(document.querySelector('[data-attention="marks.alert"]')).toHaveTextContent(
      zhCN["marks.block.noTags"],
    );
    await user.click(screen.getByRole("switch", { name: zhCN["marks.alert"] }));
    await waitFor(() => expect(saved()).toMatchObject({ alert: false }));
    expect(document.querySelector('[data-related="plugin.teamPanel"]')).toHaveTextContent(
      /^相关：客户端增强 › .+ › 选人阶段队友面板开$/,
    );
  });

  it("says where the client's marks go missing: 客户端增强 off", async () => {
    const base = demoBackend();
    const settings = await base.call("get_settings");
    await base.call("set_settings", {
      settings: { ...settings, plugin: { ...settings.plugin, auto: false } },
    });
    await openMarks(base);
    const missing = await waitFor(() => {
      const line = document.querySelector<HTMLElement>('[data-attention="marks.highlight"]');
      expect(line).not.toBeNull();
      return line as HTMLElement;
    });
    expect(missing).toHaveTextContent(zhCN["marks.highlightOff"]);
    expect(
      within(missing).getByRole("button", { name: /^去打开 · 客户端增强/ }),
    ).toBeInTheDocument();
  });
});

describe("the alert in the window", () => {
  it("pops up a toast away from the Live page, with 查看 and its source, counting alone", async () => {
    const { backend, push } = withEvents(demoBackend());
    const user = userEvent.setup();
    render(<App backend={backend} />);
    const nav = await screen.findByRole("navigation", { name: zhCN["nav.label"] });
    const notice = (allies: number, enemies: number) =>
      push({
        type: "notice",
        data: { at: Date.now(), kind: { kind: "markedPlayers", allies, enemies } },
      });
    /** The toast saying `text`: the activity feed says it too. */
    const toastOf = async (text: string) => {
      await waitFor(() =>
        expect(
          screen.getAllByText(text).some((element) => element.closest("[role='status']")),
        ).toBe(true),
      );
      return screen
        .getAllByText(text)
        .map((element) => element.closest<HTMLElement>("[role='status']"))
        .find(Boolean) as HTMLElement;
    };
    await notice(2, 0);
    const toast = await toastOf(translate("zh-CN", "marks.notice.alert", { n: 2 }));
    expect(within(toast).getByRole("button", { name: /^玩家标记 › 提醒/ })).toBeInTheDocument();
    await user.click(within(toast).getByRole("button", { name: zhCN["marks.notice.view"] }));
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent(zhCN["live.title"]);

    // On the Live page the banner says it: no toast.
    await notice(0, 1);
    expect(screen.queryByText(translate("zh-CN", "marks.notice.enemies", { n: 1 }))).toBeNull();
    await user.click(within(nav).getByRole("button", { name: zhCN["nav.overview"] }));
    await notice(1, 1);
    expect(
      await toastOf(translate("zh-CN", "marks.notice.both", { n: 2, allies: 1, enemies: 1 })),
    ).toBeInTheDocument();
  });
});
