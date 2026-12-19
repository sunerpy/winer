// 赛后战报 (the post-game report): the user's own team alone, its award where one of them holds it,
// the share card a click away, and a window that never takes the focus and goes by itself. The
// card is drawn by a stand-in, as jsdom has no Canvas; the clipboard waits for the image it is
// given, as a browser's does.
import type { Event, MatchDetail, PostGameView, Settings, ShareDefaults } from "@winer/shared";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Backend, ChatApp, ChatFocus, CommandName } from "../lib/backend";
import { demoBackend } from "../lib/demo";
import type { MessageKey } from "../lib/i18n";
import { zhCN } from "../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../lib/store";
import {
  GAME_ID,
  MY_NAME,
  MY_TAG,
  mine,
  sampleDetail,
  summaryOf,
} from "../pages/history/share/fixtures";
import { type Rendered, renderCard } from "../pages/history/share/render";
import { PostGameReport } from "./PostGameReport";

// The report's own window, as Tauri's API hands it over: only its drag is asked of it.
const { startDragging } = vi.hoisted(() => ({
  startDragging: vi.fn(() => Promise.resolve()),
}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ startDragging }) }));
vi.mock("../pages/history/share/render", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../pages/history/share/render")>()),
  renderCard: vi.fn(),
}));
vi.mock("../pages/history/share/canvas", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../pages/history/share/canvas")>()),
  // jsdom has no Path2D for the probe's glyphs; the stand-in renderer reads no kit.
  readKit: () => ({
    color: () => "black",
    shadow: { color: "black", y: 0, blur: 0 },
    glyphs: new Map(),
    logo: [],
  }),
}));

const DRAWN: Rendered = {
  blob: new Blob(["png"], { type: "image/png" }),
  missing: 0,
  splashMissing: false,
};

/** A ClipboardItem as the hook makes one: each type's image still on its way. */
class Item {
  constructor(readonly items: Record<string, Promise<Blob>>) {}
}

const clipboard = {
  write: vi.fn(async (items: Item[]) => {
    await Promise.all(items.flatMap((item) => Object.values(item.items)));
  }),
};

beforeEach(() => {
  vi.mocked(renderCard).mockReset();
  vi.mocked(renderCard).mockResolvedValue(DRAWN);
  clipboard.write.mockClear();
  startDragging.mockClear();
  vi.stubGlobal("ClipboardItem", Item);
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: clipboard });
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  Reflect.deleteProperty(navigator, "clipboard");
});

/** The sample game, won: the user's 阿狸 holds the MVP, the other side's 瑟提 the SVP. */
function won(): PostGameView {
  const detail = sampleDetail();
  return { game: summaryOf(detail), detail, fromClient: false };
}

/** The sample game lost (another game id): the user holds the SVP, the other side's 瑟提 the MVP. */
function lost(): PostGameView {
  const base = sampleDetail(mine({ win: false, award: "svp" }));
  const [ours, theirs] = base.teams;
  if (!ours || !theirs) throw new Error("the sample game has two teams");
  const detail: MatchDetail = {
    ...base,
    gameId: GAME_ID + 1,
    teams: [
      ours,
      {
        ...theirs,
        players: theirs.players.map((line, at) => ({ ...line, award: at === 0 ? "mvp" : null })),
      },
    ],
  };
  return { game: summaryOf(detail), detail, fromClient: false };
}

interface Opening {
  report?: PostGameView | null;
  /** What get_chat_apps answers: none unless said. */
  apps?: ChatApp[];
  /** What focus_chat_app answers. */
  focus?: ChatFocus;
  /** 战绩 › 更多 › 分享图, over the demo's defaults. */
  share?: Partial<ShareDefaults>;
  /** 自动收起's seconds: the default's unless said. */
  hideAfter?: number;
}

/** The report's page as its window loads it, `report` the core's answer to get_post_game. */
async function openReport({
  report = won(),
  apps = [],
  focus = "focused",
  share = {},
  hideAfter,
}: Opening = {}) {
  const backend = demoBackend();
  const call = backend.call.bind(backend) as (
    command: CommandName,
    ...args: unknown[]
  ) => Promise<unknown>;
  let current = report;
  const asking = vi.fn((command: CommandName, ...args: unknown[]): Promise<unknown> => {
    switch (command) {
      case "get_settings":
        return call(command).then((value) => {
          const settings = value as Settings;
          const postGame = settings.general.postGame;
          return {
            ...settings,
            general: {
              ...settings.general,
              postGame: { ...postGame, hideAfter: hideAfter ?? postGame.hideAfter },
            },
            history: { ...settings.history, share: { ...settings.history.share, ...share } },
          };
        });
      case "get_post_game":
        return Promise.resolve(current);
      case "get_skins":
        return Promise.resolve([]);
      case "get_chat_apps":
        return Promise.resolve(apps);
      case "focus_chat_app":
        return Promise.resolve(focus);
      case "post_game_drawn":
      case "close_post_game":
      case "open_post_game_share":
      case "note_shared":
        return Promise.resolve(null);
      default:
        return call(command, ...args);
    }
  });
  const listeners = new Set<(event: Event) => void>();
  const store = new AppStore({
    ...backend,
    call: asking as Backend["call"],
    onEvent: (handler) => {
      listeners.add(handler);
      const off = backend.onEvent(handler);
      return () => {
        listeners.delete(handler);
        off();
      };
    },
  });
  await store.start();
  render(
    <StoreContext value={store}>
      <PostGameReport />
    </StoreContext>,
  );
  const main = screen.getByRole("main", { name: zhCN["postGameReport.title"] });
  const asked = (command: CommandName) =>
    asking.mock.calls.filter(([name]) => name === command).map(([, args]) => args);
  return {
    main,
    asked,
    /** The core announces a report: the page reads it again. */
    announce: (next: PostGameView) => {
      current = next;
      act(() =>
        listeners.forEach((listener) =>
          listener({ type: "postGame", data: { gameId: next.game.gameId } }),
        ),
      );
    },
  };
}

const button = (label: MessageKey) => screen.getByRole("button", { name: zhCN[label] });

/** The team's rows, in their order. */
async function rows(main: HTMLElement) {
  const team = await within(main).findByRole("list", { name: zhCN["live.myTeam"] });
  return within(team).getAllByRole("listitem");
}

/** Until the image buttons hand over a drawing. */
async function drawable() {
  await waitFor(() => expect(renderCard).toHaveBeenCalled());
  await waitFor(() => expect(button("postGameReport.copy")).not.toHaveAttribute("aria-disabled"));
}

/** The champions whose icons the page draws. */
const champions = (main: HTMLElement) =>
  [...main.querySelectorAll("img")]
    .map((image) => /champion-icons\/(\d+)\.png/u.exec(image.getAttribute("src") ?? "")?.[1])
    .filter(Boolean)
    .map(Number);

describe("the post-game report", () => {
  it("shows the user's team alone: names, K/D/A, scores and grades, the user's line marked", async () => {
    const { main } = await openReport();
    const lines = await rows(main);
    expect(lines).toHaveLength(5);
    expect(lines.map((line) => within(line).getByTitle(/#/u).textContent)).toEqual([
      "峡谷清道夫",
      "野区观光客",
      MY_NAME,
      "补刀不漏一个",
      "眼位守护者",
    ]);
    const self = lines.find((line) => line.dataset.self === "true");
    expect(self, "the user's own line is marked").toBe(lines[2]);
    // The game name alone on the line; the whole Riot ID is its tooltip.
    expect(within(self as HTMLElement).getByTitle(`${MY_NAME}#${MY_TAG}`)).toHaveTextContent(
      MY_NAME,
    );
    expect(self).toHaveTextContent("11/2/9");
    expect(within(self as HTMLElement).getByText("9.2")).toHaveClass("text-brand-text");
    expect(within(self as HTMLElement).getByText("单局评级 S+ · 峡谷通天代")).toBeInTheDocument();
    expect(lines[4]).toHaveTextContent("1/3/21");
    expect(within(lines[4] as HTMLElement).getByText("7.0")).toBeInTheDocument();

    // The result, the mode, the length and the kills.
    expect(within(main).getByText(zhCN["history.victory"])).toHaveClass("text-win");
    expect(main).toHaveTextContent(zhCN["queue.short.solo"]);
    expect(main).toHaveTextContent("31:42");
    expect(main).toHaveTextContent("36 : 16");
    // The award on the line that holds it, and nothing of the other team: no name, no champion,
    // no award.
    expect(within(self as HTMLElement).getByText("MVP")).toBeInTheDocument();
    expect(within(main).getAllByText("MVP")).toHaveLength(1);
    expect(within(main).queryByText("SVP")).toBeNull();
    expect(main).not.toHaveTextContent("对面");
    expect(champions(main).sort((a, b) => a - b)).toEqual([5, 21, 103, 114, 412]);
    expect(within(main).queryByText(zhCN["postGameReport.fromClient"])).toBeNull();
  });

  it("marks the SVP on the user's team after a loss and says nothing of the other team's MVP", async () => {
    const { main } = await openReport({ report: lost() });
    const lines = await rows(main);
    const self = lines.find((line) => line.dataset.self === "true") as HTMLElement;
    expect(within(self).getByText("SVP")).toBeInTheDocument();
    expect(within(self).getByText("9.2")).not.toHaveClass("text-brand-text");
    expect(within(main).getByText(zhCN["history.defeat"])).toHaveClass("text-loss");
    expect(within(main).queryByText("MVP"), "the other side's MVP is not shown").toBeNull();
    expect(main).not.toHaveTextContent("对面上单");
    expect(champions(main)).not.toContain(875);
  });

  it("says when the scores come from the client's own copy", async () => {
    const { main } = await openReport({ report: { ...won(), fromClient: true } });
    await rows(main);
    expect(within(main).getByText(zhCN["postGameReport.fromClient"])).toBeVisible();
  });

  it("says how the share image is made, as 分享图 sets it", async () => {
    const { main } = await openReport();
    await rows(main);
    const line = within(main).getByTitle(zhCN["postGameReport.defaultsHint"]);
    expect(line).toHaveTextContent(
      `${zhCN["postGameReport.card.personal"]} · ${zhCN["postGameReport.mine.on"]}`,
    );
    await waitFor(() =>
      expect(vi.mocked(renderCard).mock.lastCall?.[0]).toMatchObject({
        kind: "match",
        name: MY_NAME,
      }),
    );
  });

  it("shares the full-game card where 分享图 says so, with its names", async () => {
    const { main } = await openReport({
      share: { card: "full", ownName: false, otherNames: true },
    });
    await rows(main);
    expect(within(main).getByTitle(zhCN["postGameReport.defaultsHint"])).toHaveTextContent(
      [
        zhCN["postGameReport.card.full"],
        zhCN["postGameReport.mine.off"],
        zhCN["postGameReport.others.on"],
      ].join(" · "),
    );
    await waitFor(() =>
      expect(vi.mocked(renderCard).mock.lastCall?.[0]).toMatchObject({ kind: "board", name: null }),
    );
  });
});

describe("the post-game report's buttons", () => {
  it("offer WeChat and QQ only while they run", async () => {
    const { main } = await openReport({ apps: ["qq"] });
    await rows(main);
    expect(await screen.findByRole("button", { name: zhCN["postGameReport.toQq"] })).toBeVisible();
    expect(screen.queryByRole("button", { name: zhCN["postGameReport.toWechat"] })).toBeNull();
    expect(button("postGameReport.copy")).toBeVisible();
    expect(button("postGameReport.more")).toBeVisible();
  });

  it("show no chat app's while none runs", async () => {
    const { main } = await openReport({ apps: [] });
    await rows(main);
    await drawable();
    expect(screen.queryByRole("button", { name: zhCN["postGameReport.toWechat"] })).toBeNull();
    expect(screen.queryByRole("button", { name: zhCN["postGameReport.toQq"] })).toBeNull();
  });

  it("copy the image inside the click, count it in the main window and say so under them", async () => {
    const { main, asked } = await openReport();
    await drawable();
    fireEvent.click(button("postGameReport.copy"));
    expect(clipboard.write).toHaveBeenCalledTimes(1);
    expect(clipboard.write.mock.calls[0]?.[0][0]?.items["image/png"]).toBeInstanceOf(Promise);
    expect(await within(main).findByText(zhCN["postGameReport.copied"])).toBeVisible();
    expect(asked("note_shared")).toHaveLength(1);
    expect(asked("close_post_game"), "it stays to be pasted from").toHaveLength(0);
  });

  it("say a refusal under them and count nothing", async () => {
    clipboard.write.mockRejectedValueOnce(new DOMException("denied", "NotAllowedError"));
    const { main, asked } = await openReport();
    await drawable();
    fireEvent.click(button("postGameReport.copy"));
    expect(await within(main).findByText(zhCN["postGameReport.refused"])).toBeVisible();
    expect(asked("note_shared")).toHaveLength(0);
  });

  it("send to WeChat: copied, counted, the app brought forward and the report gone", async () => {
    const { asked } = await openReport({ apps: ["wechat", "qq"] });
    await drawable();
    fireEvent.click(button("postGameReport.toWechat"));
    expect(clipboard.write).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(asked("close_post_game")).toEqual([{ gameId: GAME_ID }]));
    expect(asked("focus_chat_app")).toEqual([{ app: "wechat" }]);
    expect(asked("note_shared")).toHaveLength(1);
  });

  it("stay where the chat app shows no window, and say where to open it", async () => {
    const { main, asked } = await openReport({ apps: ["qq"], focus: "noWindow" });
    await drawable();
    fireEvent.click(button("postGameReport.toQq"));
    expect(await within(main).findByText(zhCN["postGameReport.openQq"])).toBeVisible();
    expect(asked("note_shared")).toHaveLength(1);
    expect(asked("close_post_game")).toHaveLength(0);
  });

  it("open this game's share in the main window with 更多", async () => {
    const { main, asked } = await openReport();
    await rows(main);
    fireEvent.click(button("postGameReport.more"));
    await waitFor(() => expect(asked("open_post_game_share")).toEqual([{ gameId: GAME_ID }]));
  });
});

describe("the post-game report's window", () => {
  it("shows once drawn, its height measured, and never takes the focus", async () => {
    const { main, asked } = await openReport();
    await rows(main);
    await waitFor(() => expect(asked("post_game_drawn")).toHaveLength(1));
    expect(asked("post_game_drawn")[0]).toEqual({ gameId: GAME_ID, height: expect.any(Number) });
    expect(document.activeElement).toBe(document.body);
    expect(main.querySelector("[autofocus], [data-autofocus]")).toBeNull();
    // Nothing is drawn, nor shown, before the report is read.
    expect(asked("get_post_game")).toHaveLength(1);
  });

  it("waits for a report, and shows nothing without one", async () => {
    const { main, asked } = await openReport({ report: null });
    await waitFor(() => expect(asked("get_post_game")).toHaveLength(1));
    expect(within(main).queryAllByRole("listitem")).toHaveLength(0);
    expect(asked("post_game_drawn")).toHaveLength(0);
  });

  it("reads the report again for each one announced, and draws the new game", async () => {
    const { main, asked, announce } = await openReport();
    await rows(main);
    announce(lost());
    expect(await within(main).findByText(zhCN["history.defeat"])).toBeInTheDocument();
    await waitFor(() =>
      expect(asked("post_game_drawn").at(-1)).toMatchObject({ gameId: GAME_ID + 1 }),
    );
  });

  it("goes by itself after 15 s", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { main, asked } = await openReport();
    await rows(main);
    await waitFor(() => expect(asked("post_game_drawn")).toHaveLength(1));
    act(() => {
      vi.advanceTimersByTime(14_000);
    });
    expect(asked("close_post_game")).toHaveLength(0);
    act(() => {
      vi.advanceTimersByTime(1_500);
    });
    expect(asked("close_post_game")).toEqual([{ gameId: GAME_ID }]);
  });

  it("is held while the pointer is over it, and stays 5 s at least once it leaves", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { main, asked } = await openReport();
    // The pointer comes onto the window over one of its lines, and leaves it from there.
    const [line] = await rows(main);
    await waitFor(() => expect(asked("post_game_drawn")).toHaveLength(1));
    act(() => {
      vi.advanceTimersByTime(13_000);
    });
    fireEvent.pointerEnter(line as HTMLElement);
    act(() => {
      vi.advanceTimersByTime(60_000);
    });
    expect(asked("close_post_game")).toHaveLength(0);
    fireEvent.pointerLeave(line as HTMLElement);
    act(() => {
      vi.advanceTimersByTime(4_700);
    });
    expect(asked("close_post_game"), "5 s once the pointer leaves, not the 2 s left").toHaveLength(
      0,
    );
    act(() => {
      vi.advanceTimersByTime(800);
    });
    expect(asked("close_post_game")).toEqual([{ gameId: GAME_ID }]);
  });

  it("is held through a drag by its title row, whatever leave the move loop brings", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { main, asked } = await openReport();
    const [line] = await rows(main);
    await waitFor(() => expect(asked("post_game_drawn")).toHaveLength(1));
    const title = within(main).getByRole("heading", { name: zhCN["postGameReport.title"] });
    act(() => {
      vi.advanceTimersByTime(13_000);
    });
    // Pressed to move it: the system's move loop takes the pointer, and the page may hear it
    // leave though it never did.
    fireEvent.pointerEnter(title);
    fireEvent.pointerDown(title, { pointerType: "mouse", button: 0 });
    fireEvent.pointerLeave(title);
    act(() => {
      vi.advanceTimersByTime(60_000);
    });
    expect(asked("close_post_game"), "not gone while it is being moved").toHaveLength(0);
    // Dropped where the user wants it: the pointer moves over it again, then really leaves.
    fireEvent.pointerMove(line as HTMLElement);
    act(() => {
      vi.advanceTimersByTime(60_000);
    });
    expect(asked("close_post_game"), "held while the pointer is over it").toHaveLength(0);
    fireEvent.pointerLeave(line as HTMLElement);
    act(() => {
      vi.advanceTimersByTime(4_700);
    });
    expect(asked("close_post_game")).toHaveLength(0);
    act(() => {
      vi.advanceTimersByTime(800);
    });
    expect(asked("close_post_game")).toEqual([{ gameId: GAME_ID }]);
  });

  it("is not held by a press on ✕", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { main, asked } = await openReport();
    await rows(main);
    await waitFor(() => expect(asked("post_game_drawn")).toHaveLength(1));
    const close = within(main).getByRole("button", { name: zhCN["common.close"] });
    act(() => {
      vi.advanceTimersByTime(13_000);
    });
    // A press on ✕ starts no move: the leave after it counts.
    fireEvent.pointerEnter(close);
    fireEvent.pointerDown(close, { pointerType: "mouse", button: 0 });
    fireEvent.pointerLeave(close);
    act(() => {
      vi.advanceTimersByTime(60_000);
    });
    expect(asked("close_post_game")).toEqual([{ gameId: GAME_ID }]);
  });

  it("is not held by a press below the title row", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { main, asked } = await openReport();
    await rows(main);
    await waitFor(() => expect(asked("post_game_drawn")).toHaveLength(1));
    const victory = within(main).getByText(zhCN["history.victory"]);
    act(() => {
      vi.advanceTimersByTime(13_000);
    });
    fireEvent.pointerEnter(victory);
    fireEvent.pointerDown(victory, { pointerType: "mouse", button: 0 });
    fireEvent.pointerLeave(victory);
    act(() => {
      vi.advanceTimersByTime(5_500);
    });
    expect(asked("close_post_game")).toEqual([{ gameId: GAME_ID }]);
  });

  it("stays as long as 自动收起 says", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const { main, asked } = await openReport({ hideAfter: 30 });
    await rows(main);
    await waitFor(() => expect(asked("post_game_drawn")).toHaveLength(1));
    act(() => {
      vi.advanceTimersByTime(29_000);
    });
    expect(asked("close_post_game")).toHaveLength(0);
    act(() => {
      vi.advanceTimersByTime(1_500);
    });
    expect(asked("close_post_game")).toHaveLength(1);
  });

  it("goes with ✕", async () => {
    const { main, asked } = await openReport();
    await rows(main);
    fireEvent.click(within(main).getByRole("button", { name: zhCN["common.close"] }));
    await waitFor(() => expect(asked("close_post_game")).toEqual([{ gameId: GAME_ID }]));
  });

  it("goes with Esc once a click has given it the keyboard", async () => {
    const { main, asked } = await openReport();
    await rows(main);
    // Esc is heard through an effect, which runs after the rows are drawn.
    await act(async () => undefined);
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(asked("close_post_game")).toEqual([{ gameId: GAME_ID }]));
  });

  it("closes once, whatever closes it", async () => {
    const { main, asked } = await openReport();
    await rows(main);
    // Esc is heard through an effect, which runs after the rows are drawn.
    await act(async () => undefined);
    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.click(within(main).getByRole("button", { name: zhCN["common.close"] }));
    await waitFor(() => expect(asked("close_post_game")).toHaveLength(1));
  });

  it("moves by its title row, whose ✕ stays a button", async () => {
    const { main, asked } = await openReport();
    await rows(main);
    const title = within(main).getByRole("heading", { name: zhCN["postGameReport.title"] });
    const row = title.closest("header") as HTMLElement;
    const close = within(row).getByRole("button", { name: zhCN["common.close"] });
    // Tauri's drag script moves the window on a mouse press anywhere in the row but in a button
    // that carries no drag attribute of its own.
    expect(row).toHaveAttribute("data-tauri-drag-region", "deep");
    expect(close).not.toHaveAttribute("data-tauri-drag-region");
    expect(main.querySelectorAll("[data-tauri-drag-region]")).toHaveLength(1);

    // The mouse is that script's; a touch or a pen, which it does not hear, starts the drag here.
    fireEvent.pointerDown(title, { pointerType: "mouse" });
    expect(startDragging).not.toHaveBeenCalled();
    fireEvent.pointerDown(title, { pointerType: "touch" });
    expect(startDragging).toHaveBeenCalledTimes(1);
    fireEvent.pointerDown(row, { pointerType: "pen" });
    expect(startDragging).toHaveBeenCalledTimes(2);
    // Not on ✕, nor on its icon: ✕ closes.
    fireEvent.pointerDown(close, { pointerType: "touch" });
    fireEvent.pointerDown(close.firstElementChild as Element, { pointerType: "pen" });
    expect(startDragging).toHaveBeenCalledTimes(2);
    // Nothing below the title row moves it.
    fireEvent.pointerDown(within(main).getByText(zhCN["history.victory"]), {
      pointerType: "touch",
    });
    expect(startDragging).toHaveBeenCalledTimes(2);
    fireEvent.click(close);
    await waitFor(() => expect(asked("close_post_game")).toEqual([{ gameId: GAME_ID }]));
  });
});
