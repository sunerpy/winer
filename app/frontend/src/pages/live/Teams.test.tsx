// The 对局 page's board with both teams side by side: the default order (lanes where every seat of
// both teams has one, else the client's), moving seats by the keyboard and the pointer for one game
// only, the narrow fallback to one team at a time, and ranked champ select's hidden enemies.
import type { ChampSelectView, GameView, Position, Seat, Snapshot } from "@winer/shared";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, onTestFinished, vi } from "vitest";

import { demoBackend, demoGame } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, EMPTY_SNAPSHOT, StoreContext } from "../../lib/store";
import { ShellContext } from "../../shell/navigation";
import { LivePage } from "../Live";
import { defaultOrder, inOrder, laneOrder, moved } from "./seatOrder";

function seat(puuid: string, position: Position | null = null, isSelf = false): Seat {
  return {
    puuid,
    name: { gameName: puuid, tagLine: "1" },
    championId: 1,
    intent: false,
    position,
    spells: [4, 14],
    isSelf,
    premade: null,
    premadeInferred: false,
    note: null,
    autofilled: false,
    rating: null,
    stats: { state: "loading" },
  };
}

/** Five seats `prefix-1` to `prefix-5` in `lanes`' order, the client's. */
const team = (prefix: string, lanes: (Position | null)[], self = -1): Seat[] =>
  lanes.map((lane, index) => seat(`${prefix}-${index + 1}`, lane, index === self));

const SHUFFLED: Position[] = ["middle", "utility", "top", "bottom", "jungle"];

function game(gameId: number, mine: Seat[], theirs: Seat[]): GameView {
  return {
    gameId,
    queueId: 420,
    teams: [mine, theirs],
    sides: true,
    callout: [],
    allyCallout: [],
    marked: [],
  };
}

function champSelect(gameId: number, mine: Seat[], theirs: Seat[]): ChampSelectView {
  return {
    gameId,
    queueId: 420,
    timer: { phase: "BAN_PICK", endsAt: 0, totalMs: 0 },
    myTeam: mine.map((entry, cellId) => ({ ...entry, cellId })),
    theirTeam: theirs.map((entry, index) => ({ ...entry, cellId: index + 5 })),
    myBans: [],
    theirBans: [],
    benchEnabled: false,
    bench: [],
    rerollsRemaining: 0,
    callout: [],
    side: "blue",
    recommendations: [],
    marked: [],
  };
}

/** The Live page over a store holding `snapshot`; `live` changes what the client shows, `page`
 *  swaps the page for another and back, as a page switch does. */
async function livePage(snapshot: Partial<Snapshot>) {
  const store = new AppStore(demoBackend());
  store.settings.set(await demoBackend().call("get_settings"));
  let rev = 1;
  /** What the core sends as the client moves on: the phase, champ select and the game, each a
   *  patch, as `AppStore.apply` takes them. */
  const live = (next: Pick<Snapshot, "phase"> & Partial<Pick<Snapshot, "champSelect" | "game">>) =>
    act(() => {
      store.apply({ rev: (rev += 1), patch: { key: "phase", value: next.phase } });
      store.apply({
        rev: (rev += 1),
        patch: { key: "champSelect", value: next.champSelect ?? null },
      });
      store.apply({ rev: (rev += 1), patch: { key: "game", value: next.game ?? null } });
    });
  store.live.set({
    ...EMPTY_SNAPSHOT,
    rev,
    connection: { status: "connected", port: 1, platformId: "NJ100" },
    ...snapshot,
  });
  const navigate = vi.fn();
  const tree = (shown: boolean) => (
    <StoreContext value={store}>
      <ShellContext
        value={{
          route: { page: "live" },
          navigate,
          openSettings: vi.fn(),
          reveal: vi.fn(),
          openSearch: vi.fn(),
        }}
      >
        {shown ? <LivePage /> : <p>elsewhere</p>}
      </ShellContext>
    </StoreContext>
  );
  const rendered = render(tree(true));
  return {
    store,
    live,
    navigate,
    user: userEvent.setup(),
    page: (shown: boolean) => rendered.rerender(tree(shown)),
  };
}

/** A board `width` px wide, as the ResizeObserver reports it; what it returns reports another
 *  width to every board still observed, as a resize does. */
function boardWidth(width: number) {
  const observed = new Set<(next: number) => void>();
  class Observer {
    readonly #report: ResizeObserverCallback;
    #send: ((next: number) => void) | null = null;
    constructor(report: ResizeObserverCallback) {
      this.#report = report;
    }
    observe(target: Element) {
      this.#send = (next) =>
        this.#report(
          [{ target, contentRect: { width: next, height: 600 } } as unknown as ResizeObserverEntry],
          this as unknown as ResizeObserver,
        );
      observed.add(this.#send);
      this.#send(width);
    }
    unobserve() {}
    disconnect() {
      if (this.#send) observed.delete(this.#send);
    }
  }
  vi.stubGlobal("ResizeObserver", Observer);
  onTestFinished(() => {
    vi.unstubAllGlobals();
  });
  return (next: number) =>
    act(() => {
      for (const send of observed) send(next);
    });
}

const columns = () => screen.getAllByRole("region").slice(0, 2) as [HTMLElement, HTMLElement];
/** The players a column lists, top to bottom, by the name each history button carries. */
const names = (column: HTMLElement) =>
  within(column)
    .getAllByRole("listitem")
    .filter((item) => item.parentElement?.parentElement === column)
    .map(
      (item) =>
        /查看 (.+)#1 的战绩/.exec(
          item.querySelector("button[aria-label^='查看']")?.getAttribute("aria-label") ?? "",
        )?.[1] ?? "",
    );
const handle = (name: string) => screen.getByRole("button", { name: `调整 ${name}#1 的位置` });
const said = () => document.querySelector('p[aria-live="polite"]')?.textContent;

describe("the board's default order", () => {
  it("puts each team top to support only where every seat of both teams has a lane", () => {
    const mine = team("me", SHUFFLED);
    const theirs = team("them", ["bottom", "top", "jungle", "utility", "middle"]);
    expect(laneOrder([mine, theirs])).toBe(true);
    const [left, right] = defaultOrder([mine, theirs]);
    expect(left?.map((entry) => entry.seat.position)).toEqual([
      "top",
      "jungle",
      "middle",
      "bottom",
      "utility",
    ]);
    expect(right?.map((entry) => entry.seat.puuid)).toEqual([
      "them-2",
      "them-3",
      "them-5",
      "them-1",
      "them-4",
    ]);
    // Each keeps its place in the client's list, which a quick phrase calls it by.
    expect(left?.map((entry) => entry.place)).toEqual([2, 4, 0, 3, 1]);

    // One seat without a lane, on either team: both keep the client's order.
    const missing = team("them", ["bottom", "top", null, "utility", "middle"]);
    expect(laneOrder([mine, missing])).toBe(false);
    expect(defaultOrder([mine, missing])[0]?.map((entry) => entry.seat.puuid)).toEqual([
      "me-1",
      "me-2",
      "me-3",
      "me-4",
      "me-5",
    ]);
    expect(laneOrder([mine]), "one team has nothing to pair with").toBe(false);
    expect(laneOrder([mine, []])).toBe(false);
  });

  it("puts an order by hand over the default, the seats it does not name after it", () => {
    const [entries] = defaultOrder([team("me", [null, null, null])]);
    const keys = entries!.map((entry) => entry.key);
    expect(keys).toEqual(["player:me-1", "player:me-2", "player:me-3"]);
    expect(moved(keys, 0, 2)).toEqual(["player:me-2", "player:me-3", "player:me-1"]);
    expect(
      inOrder(entries!, ["player:me-3", "cell:7"]).map((entry) => entry.seat.puuid),
      "a key no seat has (champ select's hidden cell) is passed over",
    ).toEqual(["me-3", "me-1", "me-2"]);
  });

  it("shows lane matchups on a row and says so, else the client's order", async () => {
    await livePage({
      phase: "InProgress",
      game: game(
        2,
        team("me", SHUFFLED, 0),
        team("them", ["bottom", "top", "jungle", "utility", "middle"]),
      ),
    });
    const [left, right] = columns();
    expect(names(left)).toEqual(["me-3", "me-5", "me-1", "me-4", "me-2"]);
    expect(names(right)).toEqual(["them-2", "them-3", "them-5", "them-1", "them-4"]);
    expect(screen.getByText(zhCN["live.order.lanes"])).toBeInTheDocument();
  });

  it("keeps the client's order where a seat has no lane", async () => {
    await livePage({
      phase: "InProgress",
      game: game(2, team("me", SHUFFLED, 0), team("them", [null, "top", "jungle", null, "middle"])),
    });
    const [left] = columns();
    expect(names(left)).toEqual(["me-1", "me-2", "me-3", "me-4", "me-5"]);
    expect(screen.getByText(zhCN["live.order.client"])).toBeInTheDocument();
  });
});

describe("moving a seat", () => {
  const view = (gameId: number) =>
    game(gameId, team("me", [null, null, null, null, null], 0), team("them", [null, null, null]));

  it("by the keyboard: picked up, moved, put down, said aloud; Alt moves at once; Esc puts back", async () => {
    const { user } = await livePage({ phase: "InProgress", game: view(2) });
    const [left, right] = columns();
    handle("me-2").focus();
    await user.keyboard(" ");
    expect(said()).toBe("已拿起 me-2#1，在第 2 位，共 5 位");
    expect(handle("me-2")).toHaveAttribute("aria-pressed", "true");
    await user.keyboard("{ArrowDown}{ArrowDown}");
    expect(names(left)).toEqual(["me-1", "me-3", "me-4", "me-2", "me-5"]);
    expect(said()).toBe("me-2#1 移到第 4 位，共 5 位");
    expect(handle("me-2"), "the focus stays with the seat").toHaveFocus();
    await user.keyboard(" ");
    expect(said()).toBe("me-2#1 放在第 4 位");
    expect(handle("me-2")).toHaveAttribute("aria-pressed", "false");
    // Put down, the arrows alone move nothing; with Alt they move it at once.
    await user.keyboard("{ArrowUp}");
    expect(names(left)).toEqual(["me-1", "me-3", "me-4", "me-2", "me-5"]);
    await user.keyboard("{Alt>}{ArrowUp}{/Alt}");
    expect(names(left)).toEqual(["me-1", "me-3", "me-2", "me-4", "me-5"]);
    // Picked up again and moved, Esc puts it back where it was picked up.
    await user.keyboard(" {ArrowUp}{ArrowUp}");
    expect(names(left)).toEqual(["me-2", "me-1", "me-3", "me-4", "me-5"]);
    await user.keyboard("{Escape}");
    expect(names(left)).toEqual(["me-1", "me-3", "me-2", "me-4", "me-5"]);
    expect(said()).toBe("已取消，me-2#1 回到第 3 位");
    expect(names(right), "the other column stays as it was").toEqual([
      "them-1",
      "them-2",
      "them-3",
    ]);
    // 恢复默认顺序 shows while the order is changed, and puts it back.
    expect(screen.getByText(zhCN["live.order.hand"])).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: zhCN["live.order.reset"] }));
    expect(names(left)).toEqual(["me-1", "me-2", "me-3", "me-4", "me-5"]);
    expect(screen.queryByRole("button", { name: zhCN["live.order.reset"] })).toBeNull();
    expect(said()).toBe(zhCN["live.order.restored"]);
  });

  it("by the pointer: the seat takes the place of each seat whose middle it passes", async () => {
    await livePage({ phase: "InProgress", game: view(2) });
    const [, right] = columns();
    // jsdom lays nothing out: each row is 100px tall, one under the other.
    const rows = () =>
      within(right)
        .getAllByRole("listitem")
        .filter((item) => item.parentElement?.parentElement === right);
    for (const [index, row] of rows().entries())
      vi.spyOn(row, "getBoundingClientRect").mockReturnValue({
        top: index * 100,
        height: 100,
      } as DOMRect);
    fireEvent.pointerDown(handle("them-1"), { button: 0, isPrimary: true, clientY: 50 });
    expect(rows()[0]).toHaveAttribute("data-lifted", "true");
    fireEvent.pointerMove(window, { clientY: 140 });
    expect(names(right), "not past the next seat's middle").toEqual(["them-1", "them-2", "them-3"]);
    fireEvent.pointerMove(window, { clientY: 260 });
    expect(names(right)).toEqual(["them-2", "them-3", "them-1"]);
    fireEvent.pointerUp(window);
    expect(names(right)).toEqual(["them-2", "them-3", "them-1"]);
    expect(said()).toBe("them-1#1 放在第 3 位");
    expect(screen.getByRole("button", { name: zhCN["live.order.reset"] })).toBeInTheDocument();

    // Esc during a drag puts the seat back.
    fireEvent.pointerDown(handle("them-2"), { button: 0, isPrimary: true, clientY: 50 });
    fireEvent.pointerMove(window, { clientY: 260 });
    expect(names(right)).toEqual(["them-3", "them-1", "them-2"]);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(names(right)).toEqual(["them-2", "them-3", "them-1"]);
    fireEvent.pointerMove(window, { clientY: 260 });
    expect(names(right), "the drag is over").toEqual(["them-2", "them-3", "them-1"]);
  });

  it.each([
    ["one team at a time", 719],
    ["side by side", 720],
  ])("raises the seat being moved, %s: `raised` in place of `surface`", async (_, width) => {
    boardWidth(width);
    const { user } = await livePage({ phase: "InProgress", game: view(2) });
    const row = () => handle("me-2").closest("li");
    expect(row()).toHaveClass("bg-surface");
    handle("me-2").focus();
    await user.keyboard(" ");
    expect(row()).toHaveAttribute("data-lifted", "true");
    expect(row()).toHaveClass("bg-raised");
    // Both on one element, the stylesheet's later `bg-surface` would cover the raised background.
    expect(row()).not.toHaveClass("bg-surface");
    await user.keyboard(" ");
    expect(row()).toHaveClass("bg-surface");
    expect(row()).not.toHaveClass("bg-raised");
  });

  it("keeps the order across a page switch in the same game, and drops it for the next", async () => {
    const { user, live, page } = await livePage({ phase: "InProgress", game: view(2) });
    handle("me-1").focus();
    await user.keyboard("{Alt>}{ArrowDown}{/Alt}");
    expect(names(columns()[0])).toEqual(["me-2", "me-1", "me-3", "me-4", "me-5"]);
    page(false);
    expect(screen.queryByRole("region")).toBeNull();
    page(true);
    expect(names(columns()[0]), "kept in memory for this game").toEqual([
      "me-2",
      "me-1",
      "me-3",
      "me-4",
      "me-5",
    ]);
    // The same game drawn again, its stats in: still kept.
    live({ phase: "InProgress", game: view(2) });
    expect(names(columns()[0])).toEqual(["me-2", "me-1", "me-3", "me-4", "me-5"]);
    // The next game, whatever came between: the default again.
    live({ phase: "InProgress", game: view(3) });
    expect(names(columns()[0])).toEqual(["me-1", "me-2", "me-3", "me-4", "me-5"]);
    expect(screen.queryByRole("button", { name: zhCN["live.order.reset"] })).toBeNull();
  });

  it("keeps the order from champ select into its game, and forgets it outside a game", async () => {
    const mine = team("me", [null, null, null, null, null], 0);
    const { user, live } = await livePage({
      phase: "ChampSelect",
      champSelect: champSelect(9, mine, team("them", [null, null, null, null, null])),
    });
    handle("me-1").focus();
    await user.keyboard("{Alt>}{ArrowDown}{ArrowDown}{/Alt}");
    expect(names(columns()[0])).toEqual(["me-2", "me-3", "me-1", "me-4", "me-5"]);
    // The game of the same id: the user's team keeps its order.
    live({
      phase: "InProgress",
      game: game(9, mine, team("them", [null, null, null, null, null])),
    });
    expect(names(columns()[0])).toEqual(["me-2", "me-3", "me-1", "me-4", "me-5"]);
    // Back in the lobby, then a champ select of the same id (a custom game's can be 0): default.
    live({ phase: "Lobby" });
    expect(screen.queryByRole("region")).toBeNull();
    live({
      phase: "ChampSelect",
      champSelect: champSelect(9, mine, team("them", [null, null, null, null, null])),
    });
    expect(names(columns()[0])).toEqual(["me-1", "me-2", "me-3", "me-4", "me-5"]);
  });

  it("keeps each teammate's quick phrase on the user's team, by their place in champ select", async () => {
    const mine = team("me", [null, null, null, null, null], 0);
    const { user } = await livePage({
      phase: "ChampSelect",
      champSelect: champSelect(9, mine, team("them", [null, null, null, null, null])),
    });
    const [left, right] = columns();
    expect(within(left).getAllByRole("button", { name: /发快捷语$/ })).toHaveLength(4);
    expect(within(right).queryByRole("button", { name: /发快捷语$/ })).toBeNull();
    handle("me-2").focus();
    await user.keyboard("{Alt>}{ArrowDown}{ArrowDown}{/Alt}");
    await user.click(within(left).getByRole("button", { name: "给 me-2#1 发快捷语" }));
    // Still the second in champ select's list, wherever the board has it.
    expect(await screen.findByRole("menuitem", { name: /^2L/ })).toBeInTheDocument();
  });
});

describe("the board's width", () => {
  it("shows one team at a time below 720px, and both side by side from it", async () => {
    boardWidth(719);
    const narrow = await livePage({
      phase: "InProgress",
      game: game(2, team("me", [null, null], 0), team("them", [null, null])),
    });
    const teams = screen.getByRole("radiogroup", { name: zhCN["live.board"] });
    expect(within(teams).getByRole("radio", { name: "我方 · 蓝色方" })).toBeChecked();
    expect(screen.queryByRole("region", { name: "我方 · 蓝色方" })).toBeNull();
    expect(screen.getByRole("button", { name: "查看 me-1#1 的战绩" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "查看 them-1#1 的战绩" })).toBeNull();
    // The rows move here too.
    handle("me-1").focus();
    await narrow.user.keyboard("{Alt>}{ArrowDown}{/Alt}");
    expect(said()).toBe("me-1#1 移到第 2 位，共 2 位");
    await narrow.user.click(within(teams).getByRole("radio", { name: "敌方 · 红色方" }));
    expect(screen.getByRole("button", { name: "查看 them-1#1 的战绩" })).toBeInTheDocument();
    narrow.page(false);
    vi.unstubAllGlobals();

    boardWidth(720);
    narrow.page(true);
    expect(screen.queryByRole("radiogroup", { name: zhCN["live.board"] })).toBeNull();
    const [left, right] = columns();
    expect(names(left), "the order moved while narrow").toEqual(["me-2", "me-1"]);
    expect(names(right)).toEqual(["them-1", "them-2"]);
  });

  it("goes back to two columns only past 732px, so the page's scroll bar cannot flip it", async () => {
    const resize = boardWidth(725);
    await livePage({
      phase: "InProgress",
      game: game(2, team("me", [null, null], 0), team("them", [null, null])),
    });
    const sideBySide = () =>
      screen.queryByRole("radiogroup", { name: zhCN["live.board"] }) === null;
    expect(sideBySide()).toBe(true);
    // Two taller columns bring the main view's 10px scroll bar: one team at a time.
    resize(715);
    expect(sideBySide()).toBe(false);
    // One team is shorter, the scroll bar goes and gives the 10px back: still one team.
    resize(725);
    expect(sideBySide(), "a scroll bar's width does not switch it back").toBe(false);
    resize(731);
    expect(sideBySide()).toBe(false);
    resize(732);
    expect(sideBySide()).toBe(true);
    // Back to two columns, they hold down to 720px again.
    resize(720);
    expect(sideBySide()).toBe(true);
    resize(719);
    expect(sideBySide()).toBe(false);
  });

  it("gives a spectator's columns their side's dot, the side named once", async () => {
    const narrow = boardWidth(719);
    const watched = await livePage({
      phase: "InProgress",
      game: game(2, team("a", [null, null]), team("b", [null, null])),
    });
    const teams = screen.getByRole("radiogroup", { name: zhCN["live.board"] });
    expect(
      within(teams)
        .getAllByRole("radio")
        .map((radio) => radio.textContent),
    ).toEqual(["蓝色方", "红色方"]);
    narrow(800);
    const [left, right] = columns();
    expect(left).toHaveAccessibleName("蓝色方");
    expect(right).toHaveAccessibleName("红色方");
    expect(within(left).getByRole("heading").querySelector(".bg-side-blue")).not.toBeNull();
    expect(within(right).getByRole("heading").querySelector(".bg-side-red")).not.toBeNull();
    watched.page(false);
  });

  it("keeps a map without two sides as it was: one team at a time, nothing to move", async () => {
    await livePage({
      phase: "InProgress",
      game: { ...game(2, team("me", [null], 0), team("them", [null])), sides: false },
    });
    expect(screen.getByRole("radiogroup", { name: zhCN["live.board"] })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^调整/ })).toBeNull();
  });
});

describe("ranked champ select's enemies", () => {
  /** An enemy as ranked champ select gives one: no player, no stats; a pick and a lane if shown. */
  const hidden = (cellId: number, championId: number, position: Position | null): Seat => ({
    cellId,
    ...seat("x", position),
    puuid: null,
    name: null,
    championId,
    stats: { state: "hidden" },
  });

  it("shows what is known of them, and never a way to their history", async () => {
    const view = champSelect(5, team("me", ["top", "jungle"], 0), []);
    await livePage({
      phase: "ChampSelect",
      champSelect: {
        ...view,
        theirTeam: [hidden(5, 0, null), hidden(6, 1, "jungle")],
      },
    });
    const [left, right] = columns();
    expect(left).toHaveAccessibleName("我方 · 蓝色方");
    expect(right).toHaveAccessibleName("敌方 · 红色方");
    expect(within(right).getAllByText(zhCN["common.hidden"])).toHaveLength(2);
    expect(
      within(right).getByText("打野"),
      "the lane where champ select gives one",
    ).toBeInTheDocument();
    expect(within(right).queryByRole("button", { name: /的战绩$/ })).toBeNull();
    expect(within(right).queryByRole("list", { name: zhCN["live.recentGames"] })).toBeNull();
    // A lane missing on their side: the client's order, and the hidden seats still move.
    expect(screen.getByText(zhCN["live.order.client"])).toBeInTheDocument();
    expect(within(right).getAllByRole("button", { name: /^调整/ })).toHaveLength(2);
  });

  it("keeps the scope line 8px over the user's team alone, as before", async () => {
    await livePage({
      phase: "ChampSelect",
      champSelect: champSelect(5, demoGame().teams[0] ?? [], []),
    });
    expect(screen.getByText(zhCN["live.scope.rift"])).toHaveClass("mb-2");
  });

  it("shows the user's team alone, as before, with no enemy seats at all", async () => {
    await livePage({
      phase: "ChampSelect",
      champSelect: champSelect(5, team("me", ["top", "jungle"], 0), []),
    });
    expect(screen.queryByRole("region")).toBeNull();
    expect(screen.queryByRole("radiogroup", { name: zhCN["live.board"] })).toBeNull();
    expect(screen.getByText("我方 · 蓝色方")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^调整/ })).toBeNull();
    expect(screen.queryByText(zhCN["live.order.lanes"])).toBeNull();
  });
});
