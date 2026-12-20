// The History page on its own, in the shell's place: the route's game and the way back, reading a
// busy server, a client's copy of the games, the list's keyboard, one column, and how the share
// dialog is opened (the dialog itself is the share work's, tested there).
import type { MatchPage, MatchSummary, Update } from "@winer/shared";
import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useMemo, useState } from "react";
import { describe, expect, it, onTestFinished, vi } from "vitest";

import type { Backend, CommandName } from "../../lib/backend";
import { demoBackend } from "../../lib/demo";
import { translate } from "../../lib/i18n";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../lib/store";
import { type Route, ShellContext } from "../../shell/navigation";
import { Toaster } from "../../ui";
import { HistoryPage } from "../History";
import { matchCard } from "./share/model";
import type { ShareDialogProps } from "./share/ShareDialog";

const share = vi.hoisted(() => ({ props: null as ShareDialogProps | null }));
vi.mock("./share/ShareDialog", () => ({
  ShareDialog: (props: ShareDialogProps) => {
    share.props = props;
    return null;
  },
}));

type HistoryRoute = Extract<Route, { page: "history" }>;

/** The demo client, with some commands answered differently. */
function backendWith(answers: Partial<Record<CommandName, (args: never) => unknown>>): Backend {
  const backend = demoBackend();
  const call = backend.call.bind(backend) as (
    command: CommandName,
    ...args: unknown[]
  ) => Promise<unknown>;
  return {
    ...backend,
    call: ((command: CommandName, ...args: unknown[]) => {
      const answer = answers[command];
      return answer
        ? Promise.resolve().then(() => answer(args[0] as never))
        : call(command, ...args);
    }) as Backend["call"],
  };
}

/** The shell's part: the route, changed by the page's own links. */
function Shell({
  store,
  start,
  routes,
}: {
  store: AppStore;
  start: HistoryRoute;
  routes: Route[];
}) {
  const [route, setRoute] = useState<Route>(start);
  const shell = useMemo(
    () => ({
      route,
      navigate: (next: Route) => {
        routes.push(next);
        setRoute(next);
      },
      openSettings: () => undefined,
      reveal: () => undefined,
      openSearch: () => undefined,
    }),
    [route, routes],
  );
  return (
    <StoreContext value={store}>
      <ShellContext value={shell}>
        {route.page === "history" && (
          <HistoryPage
            puuid={route.puuid}
            platformId={route.platformId}
            regions={route.regions}
            riotId={route.riotId}
          />
        )}
        {/* The shell's toasts, which the page's words go to. */}
        <Toaster closeLabel="关闭" />
      </ShellContext>
    </StoreContext>
  );
}

async function renderPage(start: HistoryRoute = { page: "history" }, backend = demoBackend()) {
  localStorage.removeItem("winer.history.pageSize");
  share.props = null;
  const store = new AppStore(backend);
  await store.start();
  await waitFor(() => expect(store.catalog.get()).not.toBeNull());
  const routes: Route[] = [];
  const user = userEvent.setup();
  render(<Shell store={store} start={start} routes={routes} />);
  // Toasts an earlier test left: the toaster keeps them until they have been shown a while.
  for (const close of screen.queryAllByRole("button", { name: "关闭" })) await user.click(close);
  return { user, routes, store };
}

/** Another visit to the page, with the same store and so the same cache. */
function visit(store: AppStore, start: HistoryRoute) {
  cleanup();
  render(<Shell store={store} start={start} routes={[]} />);
}

/** jsdom lays nothing out and has no scrollIntoView: what each call asked, of which element,
 *  stands in for where the page would scroll. */
function scrolls() {
  const calls: { element: Element; options: unknown }[] = [];
  Object.defineProperty(Element.prototype, "scrollIntoView", {
    configurable: true,
    writable: true,
    value(this: Element, options?: unknown) {
      calls.push({ element: this, options });
    },
  });
  onTestFinished(() => {
    Reflect.deleteProperty(Element.prototype, "scrollIntoView");
  });
  return calls;
}

/** Where each history request began, in order. */
const begins = (call: { mock: { calls: unknown[][] } }) =>
  call.mock.calls
    .filter(([name]) => name === "get_match_history")
    .map(([, args]) => (args as { begin: number }).begin);

/** A page body `width` px wide: below 932px the page is one column. Returns a way to make the body
 *  another width, as a window being resized does. */
function contentWidth(width: number): (next: number) => void {
  const observed: { target: Element; observer: ResizeObserver; report: ResizeObserverCallback }[] =
    [];
  const report = (entry: (typeof observed)[number], at: number) =>
    entry.report(
      [
        {
          target: entry.target,
          contentRect: { width: at, height: 600 },
        } as unknown as ResizeObserverEntry,
      ],
      entry.observer,
    );
  class Observer {
    readonly #report: ResizeObserverCallback;
    constructor(report: ResizeObserverCallback) {
      this.#report = report;
    }
    observe(target: Element) {
      const entry = { target, observer: this as unknown as ResizeObserver, report: this.#report };
      observed.push(entry);
      report(entry, width);
    }
    unobserve() {}
    disconnect() {}
  }
  vi.stubGlobal("ResizeObserver", Observer);
  onTestFinished(() => {
    vi.unstubAllGlobals();
  });
  return (next) => {
    for (const entry of observed) report(entry, next);
  };
}

const list = () => screen.getByRole("listbox", { name: zhCN["history.list"] });
const options = () => within(list()).getAllByRole("option");
const chosen = () => within(list()).getByRole("option", { selected: true });
const detail = () => screen.getByLabelText(zhCN["history.detail"]);
const pager = () => screen.getByRole("navigation", { name: zhCN["history.pages"] });
/** 多选: the list head's switch, the bar over the pager, a row's box. The box is drawn only, and
 *  hidden from assistive technology: the row says whether it is picked. */
const pickMode = () => screen.getByRole("button", { name: zhCN["history.pick.mode"] });
const pickBar = () => screen.getByRole("group", { name: zhCN["history.pick.actions"] });
const pickButton = (name: string) => within(pickBar()).getByRole("button", { name });
const box = (row: HTMLElement) => row.querySelector<HTMLElement>("[data-pick-box]");
const picked = (row: HTMLElement) => row.getAttribute("aria-checked") === "true";
const pickedCount = (n: number) => within(pickBar()).getByText(`已选 ${n} 场`);
/** Lets the page's effects and the answers they wait for run out. */
const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 50)));

/** The demo player's games as the page lists them: custom games hidden. */
async function myGames(): Promise<MatchSummary[]> {
  const backend = demoBackend();
  const pages = await Promise.all(
    [0, 50].map((begin) =>
      backend.call("get_match_history", { puuid: "demo-me", begin, count: 50 }),
    ),
  );
  return pages.flatMap((page) => page.games).filter((game) => game.kind !== "custom");
}

describe("the History page", () => {
  it("keeps a most-played champion from Overview selected past the first busy batch", async () => {
    const demo = demoBackend();
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", { ...args, count: 10 });
        return {
          ...page,
          games: page.games.map((game, at) => ({
            ...game,
            kind: "matched" as const,
            line: { ...game.line, championId: args.begin + at === 14 ? 60_103 : 86 },
          })),
        };
      },
    });
    const call = vi.spyOn(backend, "call");
    const second = await demo.call("get_match_history", { puuid: "demo-me", begin: 10, count: 10 });
    const gameId = second.games[4]!.gameId;
    const { user } = await renderPage({ page: "history", gameId, championId: 103 }, backend);
    expect(await screen.findByText(zhCN["history.notice.busy"])).toBeInTheDocument();
    expect(within(detail()).getByText(zhCN["history.noGame"])).toBeInTheDocument();
    expect(call.mock.calls.some(([name]) => name === "get_match_detail")).toBe(false);
    expect(begins(call)).toEqual([0]);
    await user.click(screen.getByRole("button", { name: zhCN["history.notice.readMore"] }));
    expect(await screen.findByText(`#${gameId}`)).toBeInTheDocument();
    expect(options()).toHaveLength(1);
    expect(begins(call)).toEqual([0, 10]);
  });

  it("replaces a cached filter and selection when the Overview champion is beyond game 50", async () => {
    const demo = demoBackend();
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", args);
        return {
          ...page,
          games: page.games.map((game, at) => ({
            ...game,
            kind: "matched" as const,
            queueId: args.begin + at === 50 ? 430 : 420,
            line: { ...game.line, championId: args.begin + at === 50 ? 103 : 86 },
          })),
        };
      },
    });
    const later = await demo.call("get_match_history", { puuid: "demo-me", begin: 50, count: 10 });
    const gameId = later.games[0]!.gameId;
    const { store } = await renderPage({ page: "history" }, backend);
    await waitFor(() => expect(store.history.list("demo-me", "demo-me")?.more).toBe(false));
    const kept = store.history.list("demo-me", "demo-me")!;
    store.history.putList("demo-me", "demo-me", {
      ...kept,
      games: kept.games.slice(0, 50),
      next: 50,
      more: true,
      filter: "ranked",
      selected: kept.games[0]!.gameId,
    });
    visit(store, { page: "history", gameId, championId: 103 });
    expect(await screen.findByText(`#${gameId}`)).toBeInTheDocument();
    expect(options()).toHaveLength(1);
    expect(chosen()).toBe(options()[0]);
  });

  it("opens on the route's game, its page turned to", async () => {
    const target = (await myGames())[14]!;
    await renderPage({ page: "history", gameId: target.gameId });
    expect(await screen.findByText("第 11–20 场 · 共 60 场")).toBeInTheDocument();
    expect(chosen()).toBe(options()[4]);
    expect(within(pager()).getByTitle(/点击输入页码$/)).toHaveTextContent("2 / 6");
    expect(within(detail()).getByText(`#${target.gameId}`)).toBeInTheDocument();
  });

  it("selects the newest game when the route's game is not among those read", async () => {
    const newest = (await myGames())[0]!;
    await renderPage({ page: "history", gameId: 1 });
    expect(await screen.findByText("第 1–10 场 · 共 60 场")).toBeInTheDocument();
    expect(chosen()).toBe(options()[0]);
    expect(within(detail()).getByText(`#${newest.gameId}`)).toBeInTheDocument();
  });

  it("goes back from a teammate to the player, the filters and the game, region and all", async () => {
    const backend = demoBackend();
    const call = vi.spyOn(backend, "call");
    const found = await backend.call("find_player", { riotId: "周周喵#0520" });
    const { user, routes } = await renderPage(
      {
        page: "history",
        puuid: found.puuid,
        platformId: "HN1",
        regions: ["HN1", "TJ100"],
        riotId: "周周喵#0520",
      },
      backend,
    );
    await screen.findByText(/^第 1–10 场 · /);
    // Ranked games only, on their second page, one of them chosen.
    await user.click(screen.getByRole("radio", { name: zhCN["history.ranked"] }));
    await user.click(within(pager()).getByRole("button", { name: zhCN["history.next"] }));
    const game = within(list()).getAllByRole("option", { selected: false })[1]!;
    const label = game.getAttribute("aria-label");
    await user.click(game);
    const teammates = await within(detail()).findAllByRole("button", { name: /^[^#]+#\d+$/ });
    await user.click(teammates[1]!);

    // The teammate's history, from the same region, with the way back to that game.
    const teammate = routes.at(-1) as HistoryRoute;
    expect(teammate).toMatchObject({
      page: "history",
      platformId: "HN1",
      from: {
        puuid: found.puuid,
        platformId: "HN1",
        regions: ["HN1", "TJ100"],
        riotId: "周周喵#0520",
        name: "周周喵",
      },
    });
    expect(teammate.regions, "a teammate's regions are not known").toBeUndefined();
    expect(teammate.riotId).toBeUndefined();
    const back = await screen.findByRole("button", { name: "返回 周周喵 的这一局" });
    expect(screen.queryByRole("group", { name: zhCN["history.alsoIn"] })).toBeNull();
    expect(screen.getByRole("radio", { name: zhCN["history.all"] })).toHaveAttribute(
      "aria-checked",
      "true",
    );

    await user.click(back);
    expect(routes.at(-1)).toEqual({
      page: "history",
      puuid: found.puuid,
      platformId: "HN1",
      regions: ["HN1", "TJ100"],
      riotId: "周周喵#0520",
      gameId: teammate.from?.gameId,
    });
    const also = await screen.findByRole("group", { name: zhCN["history.alsoIn"] });
    expect(within(also).getByRole("button", { name: zhCN["history.region.tj100"] })).toBeVisible();
    expect(screen.getByText(zhCN["history.crossRegionRanks"])).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: zhCN["history.ranked"] })).toHaveAttribute(
      "aria-checked",
      "true",
    );
    await waitFor(() => expect(chosen()).toHaveAttribute("aria-label", label ?? ""));
    expect(within(pager()).getByTitle(/点击输入页码$/)).toHaveTextContent(/^2 \//);
    expect(screen.queryByRole("button", { name: /^返回 / }), "one way back only").toBeNull();
    expect(call).toHaveBeenLastCalledWith(
      expect.any(String),
      expect.objectContaining({ platformId: "HN1" }),
    );
  });

  it("reads a busy server only as far as the page in view, whatever the filters leave, and one batch a press", async () => {
    const demo = demoBackend();
    // A busy server: ten games a page, whatever was asked.
    const backend = backendWith({
      get_match_history: (args: { puuid: string; begin: number; count: number }) =>
        demo.call("get_match_history", { ...args, count: Math.min(args.count, 10) }),
    });
    const call = vi.spyOn(backend, "call");
    const begins = () =>
      call.mock.calls
        .filter(([name]) => name === "get_match_history")
        .map(([, args]) => (args as { begin: number }).begin);
    const { user } = await renderPage({ page: "history" }, backend);
    expect(await screen.findByText(zhCN["history.notice.busy"])).toBeInTheDocument();
    expect(begins()).toEqual([0]);

    // MVP leaves a few of the ten: the page is not full, and still nothing more is read.
    await user.click(screen.getByRole("button", { name: "MVP" }));
    await settle();
    expect(options().length).toBeLessThan(10);
    expect(begins(), "a sparse filter reads no further").toEqual([0]);
    await user.click(screen.getByRole("button", { name: zhCN["history.notice.readMore"] }));
    await waitFor(() => expect(begins()).toEqual([0, 10]));
    await settle();
    expect(begins(), "one press, one batch").toEqual([0, 10]);

    // 五杀 instead: the same.
    await user.click(screen.getByRole("button", { name: "MVP" }));
    await user.click(screen.getByRole("button", { name: zhCN["history.filter.moreLabel"] }));
    await user.click(screen.getByRole("button", { name: /^五杀/ }));
    await settle();
    expect(begins()).toEqual([0, 10]);
    await user.click(screen.getByRole("button", { name: zhCN["history.notice.readMore"] }));
    await waitFor(() => expect(begins()).toEqual([0, 10, 20]));
    await settle();
    expect(begins()).toEqual([0, 10, 20]);
  });

  it("disables only MVP and SVP for the client's own copy of the games", async () => {
    const demo = demoBackend();
    // The client's copy: the newest twenty, the player's line alone, no score and no award.
    const own = new Set(["afk", "double", "triple", "quadra", "penta", "legendary", "firstBlood"]);
    const backend = backendWith({
      get_match_history: async (args: { puuid: string }): Promise<MatchPage> => {
        const page = await demo.call("get_match_history", { ...args, begin: 0, count: 20 });
        return {
          ...page,
          next: 20,
          hasMore: false,
          source: "client",
          games: page.games.map((game) => ({
            ...game,
            line: {
              ...game.line,
              score: null,
              grade: null,
              award: null,
              damageShare: null,
              killParticipation: null,
              feats: game.line.feats.filter((feat) => own.has(feat)),
            },
          })),
        };
      },
    });
    const { user } = await renderPage({ page: "history" }, backend);
    expect(await screen.findByText(zhCN["history.notice.clientOnly"])).toBeInTheDocument();
    for (const award of ["MVP", "SVP"]) {
      const pill = screen.getByRole("button", { name: award });
      expect(pill).toBeDisabled();
      expect(pill).toHaveAttribute("title", zhCN["history.filter.noAward"]);
    }
    expect(screen.getByRole("button", { name: zhCN["history.victory"] })).toBeEnabled();
    expect(screen.getByRole("button", { name: zhCN["history.defeat"] })).toBeEnabled();
    await user.click(screen.getByRole("button", { name: zhCN["history.filter.moreLabel"] }));
    const penta = screen.getByRole("button", { name: /^五杀/ });
    expect(penta, "a line's own feats are in the client's copy").toBeEnabled();
    await user.click(penta);
    const pentas = (
      await demo.call("get_match_history", { puuid: "demo-me", begin: 0, count: 20 })
    ).games.filter((game) => game.line.feats.includes("penta"));
    expect(pentas.length).toBeGreaterThan(0);
    expect(options()).toHaveLength(pentas.length);
    for (const option of options()) expect(option).toHaveAccessibleName(/五杀/);
  });

  it("moves through the list by keyboard across pages, and to 分享 and back", async () => {
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    expect(chosen()).toBe(options()[0]);
    list().focus();
    await user.keyboard("{ArrowDown}");
    expect(chosen()).toBe(options()[1]);
    await user.keyboard("{PageDown}");
    expect(screen.getByText("第 11–20 场 · 共 60 场")).toBeInTheDocument();
    expect(chosen()).toBe(options()[0]);
    await user.keyboard("{End}");
    expect(chosen()).toBe(options()[9]);
    await user.keyboard("{ArrowDown}");
    expect(screen.getByText("第 21–30 场 · 共 60 场"), "past the page's end").toBeInTheDocument();
    expect(chosen()).toBe(options()[0]);
    await user.keyboard("{ArrowUp}");
    expect(screen.getByText("第 11–20 场 · 共 60 场")).toBeInTheDocument();
    expect(chosen()).toBe(options()[9]);
    await user.keyboard("{Home}");
    expect(chosen()).toBe(options()[0]);
    await user.keyboard("{PageUp}{ArrowUp}");
    expect(screen.getByText("第 1–10 场 · 共 60 场")).toBeInTheDocument();
    expect(chosen(), "the newest has none newer").toBe(options()[0]);

    await within(detail()).findAllByRole("button", { name: /·对手/ });
    await user.keyboard("{Enter}");
    expect(within(detail()).getByRole("button", { name: zhCN["history.shareGame"] })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(list()).toHaveFocus();
  });

  it("puts a row's award right after its result, and before its score in 多选", async () => {
    const games = (await myGames()).slice(0, 10);
    const at = games.findIndex(
      ({ line }) => line.award !== null && line.score !== null && line.placement === null,
    );
    expect(at, "an award on the first page").toBeGreaterThanOrEqual(0);
    const { line } = games[at]!;
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const row = () => options()[at]!;
    const chip = () => within(row()).getByText(line.award === "mvp" ? "MVP" : "SVP");
    const result = () =>
      within(row()).getByText(line.win ? zhCN["history.victory"] : zhCN["history.defeat"]);
    const score = () => within(row()).getByText(line.score!.toFixed(1));
    const follows = (first: Element, then: Element) =>
      Boolean(first.compareDocumentPosition(then) & Node.DOCUMENT_POSITION_FOLLOWING);
    expect(chip().parentElement, "on the result's line").toBe(result().parentElement);
    expect(follows(result(), chip()), "after the result").toBe(true);

    // 多选's box takes room from the first line: the award moves down, before the score, and the
    // queue's name keeps the room.
    await user.click(pickMode());
    expect(chip().parentElement, "on the score's line").toBe(score().parentElement);
    expect(follows(chip(), score()), "before the score").toBe(true);
    await user.keyboard("{Escape}");
    expect(chip().parentElement, "back after the result").toBe(result().parentElement);
  });

  it("says on a row's time when its game started, to the minute, and how long it ran", async () => {
    const demo = demoBackend();
    // Another year's game: the date says which.
    const startedAt = new Date(2025, 10, 28, 23, 24, 30).getTime();
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", args);
        return {
          ...page,
          games: page.games.map((game, index) =>
            index === 0 && args.begin === 0 ? { ...game, startedAt, duration: 999 } : game,
          ),
        };
      },
    });
    const { user } = await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    const time = () => within(options()[0]!).getByTitle("2025-11-28 23:24 · 16分39秒");
    expect(time()).toHaveTextContent(/^2025-11-28\s*·\s*16分39秒$/);
    // 多选 leaves the length to the tooltip: the award and the score share its line.
    await user.click(pickMode());
    expect(time()).toHaveTextContent(/^2025-11-28$/);
  });

  it("lets a summary readout the list's head has no room for drop out whole, never cut", async () => {
    await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const summary = screen.getByTitle("已读取的全部 60 场");
    // jsdom lays nothing out, so the line's own rules stand in: one 18px line that wraps what does
    // not fit out of sight, readouts that neither shrink nor break, the last of them first to go.
    expect(summary).toHaveClass("flex", "flex-wrap", "h-[18px]", "overflow-hidden");
    const readouts = [...summary.children].filter((child) => !child.classList.contains("sr-only"));
    expect(readouts.map((readout) => readout.textContent)).toEqual([
      expect.stringMatching(/^\d+胜\d+负$/),
      expect.stringMatching(/^\d+%$/),
      expect.stringMatching(/^KDA\d+(\.\d+)?$/),
      expect.stringMatching(/^MVP\d+$/),
      expect.stringMatching(/^SVP\d+$/),
    ]);
    for (const readout of readouts) expect(readout).toHaveClass("shrink-0", "whitespace-nowrap");
    // The MVP's label in winer's gold, as its chip is; the SVP's stays muted.
    expect(within(readouts[3] as HTMLElement).getByText("MVP")).toHaveClass("text-brand-text");
    expect(within(readouts[4] as HTMLElement).getByText("SVP")).toHaveClass("text-fg-muted");
  });

  it("swaps the list for the game in one column, and goes back to it with Esc", async () => {
    contentWidth(728);
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const rows = within(screen.getByRole("list", { name: zhCN["history.list"] })).getAllByRole(
      "button",
    );
    expect(screen.queryByLabelText(zhCN["history.detail"]), "nothing opened unasked").toBeNull();
    await user.click(rows[2]!);
    expect(screen.getByRole("button", { name: zhCN["history.backToList"] })).toBeInTheDocument();
    expect(screen.getByText("第 3 / 60 场")).toBeInTheDocument();
    expect(screen.queryByRole("radiogroup", { name: zhCN["history.filter.mode"] })).toBeNull();
    expect(detail()).toBeInTheDocument();

    await user.keyboard("{Escape}");
    expect(screen.queryByLabelText(zhCN["history.detail"])).toBeNull();
    expect(screen.getByRole("radiogroup", { name: zhCN["history.filter.mode"] })).toBeVisible();
    const again = within(screen.getByRole("list", { name: zhCN["history.list"] })).getAllByRole(
      "button",
    );
    expect(again[2], "the focus back on the game it came from").toHaveFocus();
    expect(again[2]).toHaveAttribute("aria-pressed", "true");
  });

  it("opens 分享 on the selected game, 分享近期战绩 on what the filters leave", async () => {
    const games = await myGames();
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const button = within(detail()).getByRole("button", { name: zhCN["history.shareGame"] });
    await waitFor(() => expect(button).toBeEnabled());
    expect(share.props?.kind, "closed to begin with").toBeNull();

    await user.click(button);
    expect(share.props).toMatchObject({
      kind: "match",
      puuid: "demo-me",
      isMe: true,
      game: games[0],
      champion: null,
      scope: "已读取的全部 60 场",
    });
    expect(share.props?.platformId).toBeUndefined();
    expect(share.props?.games).toHaveLength(60);
    act(() => share.props?.onClose());
    expect(share.props?.kind).toBeNull();

    await user.click(screen.getByRole("radio", { name: zhCN["history.ranked"] }));
    await user.click(screen.getByRole("button", { name: zhCN["history.shareRecent"] }));
    const ranked = games.filter((game) => [420, 440].includes(game.queueId));
    expect(share.props).toMatchObject({
      kind: "record",
      scope: `排位 · ${ranked.filter((game) => !game.line.remake).length} 场（不含重开）`,
    });
    expect(share.props?.games).toEqual(ranked);
  });

  it("reads the newest games and the player's record again from 刷新战绩", async () => {
    const demo = demoBackend();
    const games = await myGames();
    const played = { ...games[0]!, gameId: 9_100_000_001, startedAt: Date.now() - 60_000 };
    let ended = false;
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", args);
        if (!ended || args.begin > 0) return page;
        return { ...page, games: [played, ...page.games.slice(0, -1)] };
      },
    });
    const call = vi.spyOn(backend, "call");
    const { user } = await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    const count = (name: CommandName) => call.mock.calls.filter(([asked]) => asked === name).length;
    const refresh = screen.getByRole("button", { name: zhCN["history.refresh"] });

    // Nothing new: one read of the newest page, the record read again, and a word that it is so.
    const [histories, summaries] = [count("get_match_history"), count("get_player_summary")];
    await user.click(refresh);
    expect(await screen.findByText(zhCN["history.upToDate"])).toBeInTheDocument();
    expect(count("get_match_history")).toBe(histories + 1);
    expect(begins(call).at(-1)).toBe(0);
    await waitFor(() => expect(count("get_player_summary")).toBe(summaries + 1));

    // A game since: it comes in on top, marked, as after a game ends. A game is chosen first, so
    // the new one is not selected (and so looked at) when it comes.
    await user.click(options()[2]!);
    ended = true;
    await user.click(screen.getByRole("button", { name: zhCN["history.refresh"] }));
    expect(await screen.findByText("有 1 场新对局")).toBeInTheDocument();
    expect(options()[0]).toHaveAccessibleName(/^新对局，/);
  });

  it("takes the rows 刷新战绩 reads again though no game came in", async () => {
    // Read before the client's champion list came, the newest game was scored with its champions'
    // roles unknown; the core scores it with them now.
    const demo = demoBackend();
    let early = true;
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", args);
        const [newest, ...rest] = page.games;
        if (!early || args.begin > 0 || !newest) return page;
        return { ...page, games: [{ ...newest, line: { ...newest.line, score: 1.5 } }, ...rest] };
      },
    });
    const now = await demo.call("get_match_history", { puuid: "demo-me", begin: 0, count: 50 });
    const score = now.games[0]?.line.score?.toFixed(1);
    const { user } = await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    expect(options()[0]).toHaveAccessibleName(/评分 1\.5/);

    early = false;
    await user.click(screen.getByRole("button", { name: zhCN["history.refresh"] }));
    expect(await screen.findByText(zhCN["history.upToDate"])).toBeInTheDocument();
    await waitFor(() => expect(options()[0]).toHaveAccessibleName(new RegExp(`评分 ${score}`)));
  });

  it("shows the player's ability card from 能力 in place of the list, and reads it again from 刷新战绩", async () => {
    const backend = demoBackend();
    const call = vi.spyOn(backend, "call");
    const page = await renderPage({ page: "history" }, backend);
    const { user } = page;
    await screen.findByText("第 1–10 场 · 共 60 场");
    // Each row names the role its game was played in.
    expect(options()[0]).toHaveAccessibleName(/，(坦克|辅助|法师|刺客|射手|战士)，\d+\/\d+\/\d+，/);
    const views = screen.getByRole("radiogroup", { name: zhCN["history.view"] });
    await user.click(within(views).getByRole("radio", { name: zhCN["history.ability"] }));
    expect(
      await screen.findByRole("img", { name: /^能力图，海克斯大乱斗 · 法师：/ }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("listbox", { name: zhCN["history.list"] })).toBeNull();
    // None of the list's filters narrows the card: it reads its own games by mode.
    expect(screen.queryByRole("group", { name: zhCN["history.filter.result"] })).toBeNull();
    const asked = () => call.mock.calls.filter(([name]) => name === "get_ability");
    expect(asked().at(-1)?.[1]).toEqual({ puuid: "demo-me", mode: null, role: null });
    const before = asked().length;
    await user.click(screen.getByRole("button", { name: zhCN["history.refresh"] }));
    await waitFor(() => expect(asked().length).toBe(before + 1));
    expect(asked().at(-1)?.[1]).toEqual({ puuid: "demo-me", mode: "hextech", role: null });
    // A game over reads it again too.
    const store = page.store;
    act(() => store.live.set({ ...store.live.get(), phase: "EndOfGame" }));
    await waitFor(() => expect(asked().length).toBe(before + 2));
    // Back to the games, the list as it was.
    await user.click(within(views).getByRole("radio", { name: zhCN["history.games"] }));
    expect(await screen.findByText("第 1–10 场 · 共 60 场")).toBeInTheDocument();
  });

  it("keeps the toolbar on 能力 when a game opened wide is left in one column", async () => {
    const resize = contentWidth(1232);
    const games = await myGames();
    const { user } = await renderPage({ page: "history", gameId: games[2]!.gameId });
    await screen.findByText("第 1–10 场 · 共 60 场");
    const views = () => screen.queryByRole("radiogroup", { name: zhCN["history.view"] });
    await user.click(within(views()!).getByRole("radio", { name: zhCN["history.ability"] }));
    await screen.findByRole("img", { name: /^能力图/ });
    act(() => resize(728));
    expect(views(), "the views can still be switched").not.toBeNull();
    // Back to the games in one column: the game opened has its own way back.
    await user.click(within(views()!).getByRole("radio", { name: zhCN["history.games"] }));
    expect(
      await screen.findByRole("button", { name: zhCN["history.backToList"] }),
    ).toBeInTheDocument();
    expect(views()).toBeNull();
  });

  it("still reads the newest games for a 刷新战绩 pressed while an earlier re-read was on its way", async () => {
    const demo = demoBackend();
    const games = await myGames();
    const played = { ...games[0]!, gameId: 9_100_000_002, startedAt: Date.now() - 60_000 };
    let ended = false;
    let release: () => void = () => undefined;
    let hold = false;
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        // The page asked before the press: it is answered with what the core had kept.
        const stale = ended;
        if (hold && args.begin === 0) {
          hold = false;
          await new Promise<void>((resolve) => (release = resolve));
        }
        const page = await demo.call("get_match_history", args);
        if (!stale || args.begin > 0) return page;
        return { ...page, games: [played, ...page.games.slice(0, -1)] };
      },
    });
    const call = vi.spyOn(backend, "call");
    const { user, store } = await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    // A game chosen, so the new one is not selected (and so looked at) when it comes: its notice
    // stays.
    await user.click(options()[2]!);
    // A game ends: its re-read of the newest page is held on its way…
    hold = true;
    act(() => store.live.set({ ...store.live.get(), phase: "EndOfGame" }));
    await waitFor(() => expect(begins(call).filter((begin) => begin === 0).length).toBe(2));
    // …the game shows up on the server, and 刷新战绩 is pressed before that read lands.
    ended = true;
    await user.click(screen.getByRole("button", { name: zhCN["history.refresh"] }));
    await waitFor(() =>
      expect(call.mock.calls.some(([name]) => name === "refresh_player")).toBe(true),
    );
    act(() => release());
    // The press is not swallowed by the read that was already on its way: it reads again.
    expect(await screen.findByText("有 1 场新对局")).toBeInTheDocument();
    expect(begins(call).filter((begin) => begin === 0).length).toBe(3);
  });

  it("cannot be refreshed twice at once, nor without the client", async () => {
    const demo = demoBackend();
    let release: () => void = () => undefined;
    let hold = false;
    let held = false;
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        if (hold && args.begin === 0) {
          held = true;
          await new Promise<void>((resolve) => (release = resolve));
        }
        return demo.call("get_match_history", args);
      },
    });
    const { user, store } = await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    hold = true;
    await user.click(screen.getByRole("button", { name: zhCN["history.refresh"] }));
    const busy = await screen.findByRole("button", { name: zhCN["history.refreshing"] });
    expect(busy).toBeDisabled();
    expect(busy).toHaveAttribute("aria-busy", "true");
    // The newest games asked for, after the core let its copies go: still waiting for them.
    await waitFor(() => expect(held).toBe(true));
    expect(busy).toBeDisabled();
    act(() => release());
    expect(await screen.findByRole("button", { name: zhCN["history.refresh"] })).toBeEnabled();

    act(() =>
      store.live.set({ ...store.live.get(), connection: { status: "searching" } as never }),
    );
    expect(
      await screen.findByRole("button", { name: zhCN["history.refreshOffline"] }),
    ).toBeDisabled();
  });

  it("lets the core's cached copies go before 刷新战绩 reads the newest games and the record", async () => {
    let answer: () => void = () => undefined;
    const backend = backendWith({
      refresh_player: () => new Promise<null>((resolve) => (answer = () => resolve(null))),
    });
    const call = vi.spyOn(backend, "call");
    const { user } = await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    const count = (name: CommandName) => call.mock.calls.filter(([asked]) => asked === name).length;
    const [histories, summaries] = [count("get_match_history"), count("get_player_summary")];

    await user.click(screen.getByRole("button", { name: zhCN["history.refresh"] }));
    expect(call).toHaveBeenCalledWith("refresh_player", { puuid: "demo-me" });
    expect(screen.getByRole("button", { name: zhCN["history.refreshing"] })).toBeDisabled();
    await settle();
    expect(count("get_match_history"), "nothing read before the core lets go").toBe(histories);
    expect(count("get_player_summary")).toBe(summaries);

    act(() => answer());
    await waitFor(() => expect(count("get_match_history")).toBe(histories + 1));
    expect(begins(call).at(-1)).toBe(0);
    await waitFor(() => expect(count("get_player_summary")).toBe(summaries + 1));
    expect(await screen.findByText(zhCN["history.upToDate"])).toBeInTheDocument();
    expect(screen.getByRole("button", { name: zhCN["history.refresh"] })).toBeEnabled();
  });

  it("asks for the standing again only once 刷新战绩's record is in, so the core reads the player once", async () => {
    const demo = demoBackend();
    let release: () => void = () => undefined;
    let hold = false;
    const backend = backendWith({
      get_player_summary: async (args: { puuid: string; platformId?: string }) => {
        if (hold) {
          hold = false;
          await new Promise<void>((resolve) => (release = resolve));
        }
        // Each answer a new object, as one through IPC is.
        return { ...(await demo.call("get_player_summary", args)) };
      },
    });
    const call = vi.spyOn(backend, "call");
    const { user } = await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    await settle();
    const count = (name: CommandName) => call.mock.calls.filter(([asked]) => asked === name).length;
    const [summaries, standings] = [count("get_player_summary"), count("get_player_standing")];
    expect(standings, "asked once the record was in").toBe(1);

    hold = true;
    await user.click(screen.getByRole("button", { name: zhCN["history.refresh"] }));
    await waitFor(() => expect(count("get_player_summary")).toBe(summaries + 1));
    await settle();
    expect(count("get_player_standing"), "not beside the record's own read").toBe(standings);

    act(() => release());
    await waitFor(() => expect(count("get_player_standing")).toBe(standings + 1));
    await settle();
    expect(count("get_player_standing")).toBe(standings + 1);
    expect(count("get_player_summary")).toBe(summaries + 1);
  });

  it("reads again from 刷新战绩 when the core could not let its copies go, and says why", async () => {
    const backend = backendWith({
      refresh_player: () => {
        throw { code: "internal", message: "the cached history could not be let go" };
      },
    });
    const call = vi.spyOn(backend, "call");
    const { user } = await renderPage(
      { page: "history", puuid: "demo-3", platformId: "HN1" },
      backend,
    );
    await screen.findByText(/^第 1–10 场 · 共 \d+ 场$/);
    const count = (name: CommandName) => call.mock.calls.filter(([asked]) => asked === name).length;
    const [histories, summaries] = [count("get_match_history"), count("get_player_summary")];

    await user.click(screen.getByRole("button", { name: zhCN["history.refresh"] }));
    // The region the history is shown from.
    expect(call).toHaveBeenCalledWith("refresh_player", { puuid: "demo-3", platformId: "HN1" });
    expect(await screen.findByText("the cached history could not be let go")).toBeInTheDocument();
    await waitFor(() => expect(count("get_match_history")).toBe(histories + 1));
    expect(begins(call).at(-1)).toBe(0);
    await waitFor(() => expect(count("get_player_summary")).toBe(summaries + 1));
    expect(await screen.findByRole("button", { name: zhCN["history.refresh"] })).toBeEnabled();
  });

  it("reads the first page again from 刷新战绩 after it failed", async () => {
    const demo = demoBackend();
    let failing = true;
    const backend = backendWith({
      get_match_history: (args: { puuid: string; begin: number; count: number }) => {
        if (failing)
          throw { code: "unavailable", message: "the match-history server is busy (503)" };
        return demo.call("get_match_history", args);
      },
    });
    const call = vi.spyOn(backend, "call");
    const { user } = await renderPage({ page: "history" }, backend);
    expect(await screen.findByText(zhCN["history.serverBusy"])).toBeInTheDocument();
    expect(begins(call)).toEqual([0]);

    failing = false;
    await user.click(screen.getByRole("button", { name: zhCN["history.refresh"] }));
    await waitFor(() => expect(begins(call).slice(0, 2)).toEqual([0, 0]));
    expect(await screen.findByText("第 1–10 场 · 共 60 场")).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: zhCN["history.refresh"] })).toBeEnabled();
    // The games themselves are the news.
    expect(screen.queryByText(zhCN["history.upToDate"])).toBeNull();
  });

  it("stops turning when the newest games 刷新战绩 asks for do not come, and says so", async () => {
    const demo = demoBackend();
    let failing = false;
    const backend = backendWith({
      get_match_history: (args: { puuid: string; begin: number; count: number }) => {
        if (failing && args.begin === 0)
          throw { code: "unavailable", message: "the match-history server is busy (503)" };
        return demo.call("get_match_history", args);
      },
    });
    const call = vi.spyOn(backend, "call");
    const { user } = await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    const before = begins(call).length;

    failing = true;
    await user.click(screen.getByRole("button", { name: zhCN["history.refresh"] }));
    await waitFor(() => expect(begins(call).length).toBe(before + 1));
    expect(begins(call).at(-1)).toBe(0);
    // The list as it was, a word that the newest did not come, and the button back to pressing.
    expect(await screen.findByText(zhCN["history.notice.staleTop"])).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: zhCN["history.refresh"] })).toBeEnabled();
    expect(screen.queryByText(zhCN["history.upToDate"])).toBeNull();

    // Pressed again once the server answers: read, and nothing new.
    failing = false;
    await user.click(screen.getByRole("button", { name: zhCN["history.refresh"] }));
    expect(await screen.findByText(zhCN["history.upToDate"])).toBeInTheDocument();
    expect(screen.getByRole("button", { name: zhCN["history.refresh"] })).toBeEnabled();
  });

  it("reads the newest games again once a game ends, the new one marked until looked at", async () => {
    const demo = demoBackend();
    const games = await myGames();
    const played = { ...games[0]!, gameId: 9_100_000_000, startedAt: Date.now() - 60_000 };
    let ended = false;
    // Once the game is over its line is on top of the history, every other game one place down.
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", args);
        if (!ended || args.begin > 0) return page;
        return { ...page, games: [played, ...page.games.slice(0, -1)] };
      },
    });
    const call = vi.spyOn(backend, "call");
    const { user, store } = await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    // A game chosen by the user stays chosen.
    await user.click(options()[2]!);
    const label = chosen().getAttribute("aria-label");
    const before = call.mock.calls.filter(([name]) => name === "get_match_history").length;
    ended = true;
    act(() => store.live.set({ ...store.live.get(), phase: "EndOfGame" }));
    expect(await screen.findByText("有 1 场新对局")).toBeInTheDocument();
    expect(call.mock.calls.filter(([name]) => name === "get_match_history").length).toBe(
      before + 1,
    );
    expect(chosen()).toHaveAttribute("aria-label", label ?? "");
    // The notice takes the range's place; the pager's tooltip has it.
    expect(within(pager()).getByTitle(/点击输入页码$/)).toHaveAttribute(
      "title",
      "第 1–10 场 · 共 61 场 · 点击输入页码",
    );
    expect(options()[0]).toHaveAccessibleName(/^新对局，/);

    await user.click(screen.getByRole("button", { name: zhCN["history.notice.view"] }));
    expect(chosen()).toBe(options()[0]);
    expect(within(detail()).getByText(`#${played.gameId}`)).toBeInTheDocument();
    expect(screen.queryByText("有 1 场新对局")).toBeNull();
    expect(options()[0], "looked at").not.toHaveAccessibleName(/^新对局/);
  });

  it("names a new game in one column too, where only a dot marks it", async () => {
    contentWidth(728);
    const demo = demoBackend();
    const games = await myGames();
    const played = { ...games[0]!, gameId: 9_100_000_002, startedAt: Date.now() - 60_000 };
    let ended = false;
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", args);
        if (!ended || args.begin > 0) return page;
        return { ...page, games: [played, ...page.games.slice(0, -1)] };
      },
    });
    const { user, store } = await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    const rows = () =>
      within(screen.getByRole("list", { name: zhCN["history.list"] })).getAllByRole("button");
    // A game chosen and left, so the new one is not selected (and so looked at) when it comes.
    await user.click(rows()[2]!);
    await user.keyboard("{Escape}");
    ended = true;
    act(() => store.live.set({ ...store.live.get(), phase: "EndOfGame" }));
    expect(await screen.findByText("有 1 场新对局")).toBeInTheDocument();
    expect(rows()[0], "the new game's dot says so").toHaveAccessibleName(/新对局/);
    expect(rows()[1]).not.toHaveAccessibleName(/新对局/);
  });

  it("has nothing to share for a remake", async () => {
    const demo = demoBackend();
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", args);
        return {
          ...page,
          games: page.games.map((game, index) =>
            index === 0 && args.begin === 0
              ? { ...game, line: { ...game.line, remake: true, score: null, award: null } }
              : game,
          ),
        };
      },
    });
    await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    const button = within(detail()).getByRole("button", { name: zhCN["history.shareGame"] });
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute("title", zhCN["history.shareRemake"]);
    expect(within(detail()).getByText(zhCN["history.remakeNoScore"])).toBeInTheDocument();
  });

  /** 本局表现 of the selected game. */
  const hero = () => within(detail()).getByRole("region", { name: zhCN["history.hero"] });

  /** What the personal card says of the demo player's line in `game`. */
  async function cardOf(store: AppStore, game: MatchSummary) {
    const scoreboard = await demoBackend().call("get_match_detail", { gameId: game.gameId });
    const card = matchCard({
      game,
      detail: scoreboard,
      puuid: "demo-me",
      catalog: store.catalog.get(),
      titles: true,
      showMine: false,
      showOthers: false,
      region: "",
      t: (key, params) => translate("zh-CN", key, params),
      language: "zh-CN",
    });
    if (!card) throw new Error(`no card for ${game.gameId}`);
    return card;
  }

  it("reads 本局表现 as the personal card does: the crest, the 称号, its reason, the quip and the six figures in their places", async () => {
    const { store } = await renderPage({ page: "history" });
    await screen.findByText("第 1–10 场 · 共 60 场");
    const card = await cardOf(store, (await myGames())[0]!);
    // The reason and the places come with the scoreboard.
    expect(await within(hero()).findByText(card.why!.text)).toBeInTheDocument();
    const { grade, score } = card.crest!;
    expect(
      within(hero()).getByRole("img", {
        name: (name) =>
          name.startsWith(`单局评级 ${grade.letter} · `) && name.endsWith(`评分 ${score}`),
      }),
    ).toBeInTheDocument();
    expect(within(hero()).getByText(card.ribbon!.text)).toBeInTheDocument();
    expect(within(hero()).getByText(card.evaluation!.quoted)).toBeInTheDocument();
    for (const cell of card.grid) {
      const figure = within(hero()).getByRole("group", { name: cell.label });
      expect(figure, cell.label).toHaveTextContent(cell.value);
      if (cell.place) expect(within(figure).getByText(cell.place)).toBeInTheDocument();
    }
    // The game's highest, held alone, is the card's amber 第1.
    const top = card.grid.find((cell) => cell.best)!;
    expect(
      within(within(hero()).getByRole("group", { name: top.label })).getByText(top.place!),
    ).toHaveClass("text-best");
  });

  it("leads the quip with the grade's own name under a roast title", async () => {
    const { user, store } = await renderPage({ page: "history" });
    await screen.findByText("第 1–10 场 · 共 60 场");
    const games = (await myGames()).slice(0, 10);
    const cards = await Promise.all(games.map((game) => cardOf(store, game)));
    const roasted = cards.findIndex((card) => card.ribbon?.roast);
    expect(roasted, "a roast title among the first page's games").not.toBe(-1);
    const card = cards[roasted]!;
    await user.click(options()[roasted]!);
    expect(await within(hero()).findByText(card.why!.text)).toBeInTheDocument();
    expect(within(hero()).getByText(card.ribbon!.text)).toBeInTheDocument();
    expect(within(hero()).getByText(card.evaluation!.grade!.text)).toBeInTheDocument();
    expect(within(hero()).getByText(card.evaluation!.quoted)).toBeInTheDocument();
  });

  it("counts healing and assists among the six outside the Rift, as the personal card does, and names the augments", async () => {
    const demo = demoBackend();
    const backend = backendWith({
      get_match_detail: async (args: { gameId: number }) => {
        const scoreboard = await demo.call("get_match_detail", args);
        return {
          ...scoreboard,
          queueId: 2400,
          gameMode: "KIWI",
          teams: scoreboard.teams.map((team) => ({
            ...team,
            players: team.players.map((player) =>
              player.puuid === "demo-me" ? { ...player, augments: [1004, 2103] } : player,
            ),
          })),
        };
      },
    });
    await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    // Once the scoreboard is in, the figures carry the line's places.
    await within(hero()).findAllByText(/^第\d+$/);
    for (const label of ["伤害", "承伤", "经济", "参团", "治疗", "助攻"])
      expect(within(hero()).getByRole("group", { name: label })).toBeInTheDocument();
    expect(within(hero()).queryByRole("group", { name: "补刀" })).toBeNull();
    expect(within(hero()).queryByRole("group", { name: "视野" })).toBeNull();
    expect(within(hero()).queryByText(/\/分$/), "nor CS a minute").toBeNull();
    // CS stays the scoreboard's.
    expect(within(detail()).getAllByText(zhCN["history.cs"]).length).toBeGreaterThan(0);
    expect(within(hero()).getByText("回归基本功")).toBeInTheDocument();
    expect(within(hero()).getByText("狙神飞星")).toBeInTheDocument();
  });

  /** The demo history, `played` on top of it once `ended()` says so, every other game one place
   *  down, as a game over leaves it. */
  function playedSince(played: MatchSummary, ended: () => boolean) {
    const demo = demoBackend();
    return backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", args);
        if (!ended() || args.begin > 0) return page;
        return { ...page, games: [played, ...page.games.slice(0, -1)] };
      },
    });
  }

  it("waits for the route's game while the cached list is read again, and opens on it", async () => {
    const games = await myGames();
    const played = { ...games[0]!, gameId: 9_100_000_000, startedAt: Date.now() - 60_000 };
    let ended = false;
    const { store } = await renderPage(
      { page: "history" },
      playedSince(played, () => ended),
    );
    await screen.findByText("第 1–10 场 · 共 60 场");

    // A game played since, clicked in the overview: the page draws the cached list first.
    ended = true;
    visit(store, { page: "history", gameId: played.gameId });
    expect(await within(detail()).findByText(`#${played.gameId}`)).toBeInTheDocument();
    expect(chosen()).toBe(options()[0]);
  });

  it("lets the filters left on the last visit go when they would hide the route's game", async () => {
    const games = await myGames();
    const aram = games.find((game) => ![420, 440].includes(game.queueId))!;
    const { user, store } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    await user.click(screen.getByRole("radio", { name: zhCN["history.ranked"] }));

    // Read already: shown at once, the filters as they were before 排位.
    visit(store, { page: "history", gameId: aram.gameId });
    expect(within(detail()).getByText(`#${aram.gameId}`)).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: zhCN["history.all"] })).toHaveAttribute(
      "aria-checked",
      "true",
    );

    // Read only now, over a list left on 排位: the same.
    cleanup();
    const played = {
      ...games[0]!,
      gameId: 9_100_000_000,
      queueId: 2400,
      gameMode: "KIWI",
      startedAt: Date.now() - 60_000,
    };
    let ended = false;
    const second = await renderPage(
      { page: "history" },
      playedSince(played, () => ended),
    );
    await screen.findByText("第 1–10 场 · 共 60 场");
    await second.user.click(screen.getByRole("radio", { name: zhCN["history.ranked"] }));
    ended = true;
    visit(second.store, { page: "history", gameId: played.gameId });
    expect(await within(detail()).findByText(`#${played.gameId}`)).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: zhCN["history.all"] })).toHaveAttribute(
      "aria-checked",
      "true",
    );
  });

  it("scrolls one column to the game opened, and to the list's top when a page turns", async () => {
    contentWidth(728);
    const calls = scrolls();
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const rows = within(screen.getByRole("list", { name: zhCN["history.list"] })).getAllByRole(
      "button",
    );
    await user.click(rows[7]!);
    // The back bar and the game, from their top: taller than the window, `nearest` would leave
    // the page where it was.
    const opened = calls.at(-1);
    expect(opened?.options).toEqual({ block: "start" });
    expect(opened?.element).toContainElement(
      screen.getByRole("button", { name: zhCN["history.backToList"] }),
    );
    expect(opened?.element).toContainElement(detail());
    expect(opened?.element, "not the whole page, the player strip and all").not.toContainElement(
      screen.getByRole("button", { name: zhCN["history.searchOpen"] }),
    );

    await user.keyboard("{Escape}");
    calls.length = 0;
    await user.click(within(pager()).getByRole("button", { name: zhCN["history.next"] }));
    // A short mark over the list, which `nearest` brings back into view as the old page's
    // toolbar row did; the list itself is taller than the window.
    const turned = calls.at(-1);
    expect(turned?.options).toEqual({ block: "nearest" });
    expect(turned?.element.childElementCount).toBe(0);
    expect(turned?.element).not.toContainElement(
      screen.getByRole("list", { name: zhCN["history.list"] }),
    );
  });

  it("gives the focus to 返回列表 when a game opens in one column", async () => {
    contentWidth(728);
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const rows = within(screen.getByRole("list", { name: zhCN["history.list"] })).getAllByRole(
      "button",
    );
    rows[2]!.focus();
    await user.keyboard("{Enter}");
    expect(detail()).toBeInTheDocument();
    expect(screen.getByRole("button", { name: zhCN["history.backToList"] })).toHaveFocus();
  });

  it("keeps the list's focus across a page whose games are still to be read", async () => {
    const demo = demoBackend();
    // A busy server: ten games a page, so the second page is read once it is turned to.
    const backend = backendWith({
      get_match_history: (args: { puuid: string; begin: number; count: number }) =>
        demo.call("get_match_history", { ...args, count: Math.min(args.count, 10) }),
    });
    const call = vi.spyOn(backend, "call");
    const { user } = await renderPage({ page: "history" }, backend);
    expect(await screen.findByText(zhCN["history.notice.busy"])).toBeInTheDocument();
    list().focus();
    await user.keyboard("{PageDown}");
    await waitFor(() => expect(begins(call)).toEqual([0, 10]));
    await waitFor(() => expect(options()).toHaveLength(10));
    expect(list()).toHaveFocus();
    // The page's first game, selected once it is read; the keys go on from it.
    await waitFor(() => expect(chosen()).toBe(options()[0]));
    await user.keyboard("{ArrowDown}");
    expect(chosen()).toBe(options()[1]);
    expect(within(pager()).getByTitle(/点击输入页码$/)).toHaveTextContent(/^2 \//);
  });

  it("gives the focus back to the page readout once its field is done with", async () => {
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const readout = () => within(pager()).getByTitle(/点击输入页码$/);
    await user.click(readout());
    const jump = within(pager()).getByRole("spinbutton", { name: zhCN["history.jump"] });
    await user.clear(jump);
    await user.type(jump, "2{Enter}");
    expect(readout()).toHaveTextContent("2 / 6");
    expect(readout()).toHaveFocus();
    await user.click(readout());
    await user.keyboard("{Escape}");
    expect(readout()).toHaveFocus();
  });

  it("reads on with 继续读取 after the newest games failed to come while reading was paused", async () => {
    const demo = demoBackend();
    let failing = false;
    // A busy server, ten games a page, that refuses the newest page for a while.
    const backend = backendWith({
      get_match_history: (args: { puuid: string; begin: number; count: number }) => {
        if (failing && args.begin === 0)
          throw { code: "unavailable", message: "the match-history server is busy (503)" };
        return demo.call("get_match_history", { ...args, count: Math.min(args.count, 10) });
      },
    });
    const call = vi.spyOn(backend, "call");
    const { user, store } = await renderPage({ page: "history" }, backend);
    expect(await screen.findByText(zhCN["history.notice.busy"])).toBeInTheDocument();
    failing = true;
    act(() => store.live.set({ ...store.live.get(), phase: "EndOfGame" }));
    await waitFor(() => expect(begins(call)).toEqual([0, 0]));
    await settle();

    failing = false;
    await user.click(screen.getByRole("button", { name: zhCN["history.notice.readMore"] }));
    // The newest games asked for again, then the one batch the press was for, and no more.
    await waitFor(() => expect(begins(call)).toEqual([0, 0, 0, 10]));
    expect(
      await screen.findByTitle("战绩服务器繁忙，翻页时再继续读取（已读取 20 场）"),
    ).toBeInTheDocument();
    await settle();
    expect(begins(call)).toEqual([0, 0, 0, 10]);
  });

  it("closes a popover over the game open in one column with Esc, the game left open", async () => {
    contentWidth(728);
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const rows = within(screen.getByRole("list", { name: zhCN["history.list"] })).getAllByRole(
      "button",
    );
    await user.click(rows[2]!);
    await user.click(screen.getByRole("button", { name: zhCN["history.searchOpen"] }));
    expect(screen.getByRole("dialog", { name: zhCN["history.searchOpen"] })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: zhCN["history.searchOpen"] })).toBeNull();
    expect(detail()).toBeInTheDocument();
    expect(screen.getByRole("button", { name: zhCN["history.backToList"] })).toBeInTheDocument();
  });

  it("takes the focus into 更多 and the list's menus as they open, and back to their buttons", async () => {
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const more = screen.getByRole("button", { name: zhCN["history.filter.moreLabel"] });
    more.focus();
    await user.keyboard("{Enter}");
    const panel = screen.getByRole("dialog", { name: zhCN["history.filter.moreLabel"] });
    expect(panel).toContainElement(document.activeElement as HTMLElement);
    expect(document.activeElement).toHaveAttribute("role", "radio");
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: zhCN["history.filter.moreLabel"] })).toBeNull();
    expect(more).toHaveFocus();

    const exporting = screen.getByRole("button", { name: zhCN["history.exportFiltered"] });
    await waitFor(() => expect(exporting).toBeEnabled());
    exporting.focus();
    await user.keyboard("{Enter}");
    expect(screen.getByRole("menuitem", { name: zhCN["history.exportCsv"] })).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(exporting).toHaveFocus();

    const sizes = screen.getByRole("button", { name: "每页 自动" });
    sizes.focus();
    await user.keyboard("{Enter}");
    expect(screen.getAllByRole("menuitemradio")[0]).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(screen.queryByRole("menu", { name: zhCN["history.pageSizeMenu"] })).toBeNull();
    expect(sizes).toHaveFocus();
  });

  it("says the game selected once, not again each minute the page is drawn", async () => {
    const games = await myGames();
    const recent = { ...games[0]!, gameId: 9_100_000_000, startedAt: Date.now() - 5 * 60_000 };
    const { store } = await renderPage(
      { page: "history" },
      playedSince(recent, () => true),
    );
    await screen.findByText("第 1–10 场 · 共 60 场");
    await within(detail()).findByText(`#${recent.gameId}`);
    const said = detail().querySelector('[aria-live="polite"]');
    expect(said).toHaveTextContent(/5 分钟前$/);

    // A minute on the page is drawn again (useNow's tick; any redraw will do).
    vi.spyOn(Date, "now").mockReturnValue(Date.now() + 60_000);
    act(() => store.live.set({ ...store.live.get(), phase: "Lobby" }));
    expect(said).toHaveTextContent(/5 分钟前$/);
  });

  it("reads a history that was empty again once its first game ends", async () => {
    const demo = demoBackend();
    const first = (await myGames())[0]!;
    let ended = false;
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", args);
        const games = ended && args.begin === 0 ? [first] : [];
        return { ...page, games, next: args.begin + games.length, hasMore: false };
      },
    });
    const { store } = await renderPage({ page: "history" }, backend);
    expect(await screen.findByText(zhCN["history.empty"])).toBeInTheDocument();
    ended = true;
    act(() => store.live.set({ ...store.live.get(), phase: "EndOfGame" }));
    expect(await within(detail()).findByText(`#${first.gameId}`)).toBeInTheDocument();
    expect(options()).toHaveLength(1);
  });

  it("says a page past the games the filters leave waits for more, while reading is paused", async () => {
    const demo = demoBackend();
    // A busy server, ten games a page: the second ten are not ranked, the rest are.
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", {
          ...args,
          count: Math.min(args.count, 10),
        });
        return {
          ...page,
          games: page.games.map((game, at) => ({
            ...game,
            kind: "matched" as const,
            queueId: Math.floor((args.begin + at) / 10) === 1 ? 430 : 420,
            gameMode: "CLASSIC",
          })),
        };
      },
    });
    const call = vi.spyOn(backend, "call");
    const { user } = await renderPage({ page: "history" }, backend);
    expect(await screen.findByText(zhCN["history.notice.busy"])).toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: zhCN["history.ranked"] }));
    await user.click(within(pager()).getByRole("button", { name: zhCN["history.next"] }));
    // Page 2 asks for twenty games read, and the ten that came are not ranked.
    const said = await screen.findByText("还在读取更早的对局（已读 20 场）");
    expect(begins(call)).toEqual([0, 10]);
    const waiting = said.closest('[role="status"]');
    expect(waiting, "said by the page, not under skeleton rows").not.toBeNull();
    expect(screen.queryByText(/已读取的 20 场里没有/), "page 1 has ten ranked games").toBeNull();

    await user.click(
      within(waiting as HTMLElement).getByRole("button", {
        name: zhCN["history.notice.readMore"],
      }),
    );
    await waitFor(() => expect(begins(call)).toEqual([0, 10, 20]));
    await waitFor(() => expect(options()).toHaveLength(10));
    await waitFor(() => expect(chosen()).toBe(options()[0]));
  });

  it("opens 分享 on a game's cards, whose first card the share defaults choose, and 近期战绩 apart", async () => {
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const button = within(detail()).getByRole("button", { name: zhCN["history.shareGame"] });
    await waitFor(() => expect(button).toBeEnabled());
    await user.click(button);
    // 个人 or 全场 is the dialog's own choice, from settings.history.share.card (ShareDialog.test).
    expect(share.props?.kind).toBe("match");
    act(() => share.props?.onClose());
    await user.click(button);
    expect(share.props?.kind, "every time, whatever was shown before").toBe("match");
    act(() => share.props?.onClose());
    const recent = screen.getByRole("button", { name: zhCN["history.shareRecent"] });
    await waitFor(() => expect(recent).toBeEnabled());
    await user.click(recent);
    expect(share.props?.kind).toBe("record");
  });

  it("picks games in 多选 by a click or Space, shows the game in focus, and leaves with Esc", async () => {
    const games = await myGames();
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    expect(box(options()[2]!), "none outside 多选").toBeNull();
    expect(options()[2]).not.toHaveAttribute("aria-checked");
    expect(screen.queryByRole("group", { name: zhCN["history.pick.actions"] })).toBeNull();

    await user.click(pickMode());
    expect(pickMode()).toHaveAttribute("aria-pressed", "true");
    // Every row says whether it is picked, and draws a box no reader is given: an option holds no
    // control of its own.
    expect(options()).toHaveLength(10);
    for (const row of options()) expect(row).toHaveAttribute("aria-checked", "false");
    expect(within(list()).queryAllByRole("checkbox")).toHaveLength(0);
    expect(box(options()[2]!)).toHaveAttribute("aria-hidden", "true");
    const label = options()[2]!.getAttribute("aria-label") ?? "";
    expect(pickedCount(0)).toBeInTheDocument();

    // A click picks the game, and the game is the one shown.
    await user.click(options()[2]!);
    expect(options()[2]).toHaveAttribute("aria-checked", "true");
    expect(options()[2], "the name stays the game's").toHaveAccessibleName(label);
    expect(chosen()).toBe(options()[2]);
    expect(within(detail()).getByText(`#${games[2]!.gameId}`)).toBeInTheDocument();

    // Space picks the game in focus, and lets it go again.
    list().focus();
    await user.keyboard("{ArrowDown} ");
    expect(chosen()).toBe(options()[3]);
    expect(options()[3]).toHaveAttribute("aria-checked", "true");
    expect(within(detail()).getByText(`#${games[3]!.gameId}`)).toBeInTheDocument();
    expect(pickedCount(2)).toBeInTheDocument();
    await user.keyboard(" ");
    expect(options()[3]).toHaveAttribute("aria-checked", "false");
    expect(pickedCount(1)).toBeInTheDocument();

    // The box picks too, once, and the keys stay the list's.
    pickMode().focus();
    await user.click(box(options()[5]!)!);
    expect(options()[5]).toHaveAttribute("aria-checked", "true");
    expect(pickedCount(2)).toBeInTheDocument();
    expect(list()).toHaveFocus();

    await user.keyboard("{Escape}");
    expect(pickMode()).toHaveAttribute("aria-pressed", "false");
    expect(box(options()[2]!)).toBeNull();
    expect(options()[2]).not.toHaveAttribute("aria-checked");
    expect(screen.queryByRole("group", { name: zhCN["history.pick.actions"] })).toBeNull();
    expect(options()[2], "the rows as before").toHaveAccessibleName(label);
    await user.click(pickMode());
    expect(pickedCount(0), "back in 多选, nothing picked").toBeInTheDocument();
  });

  it("picks ten games at most, keeps them across pages, and never a remake", async () => {
    const demo = demoBackend();
    const backend = backendWith({
      get_match_history: async (args: { puuid: string; begin: number; count: number }) => {
        const page = await demo.call("get_match_history", args);
        return {
          ...page,
          games: page.games.map((game, index) =>
            index === 0 && args.begin === 0
              ? { ...game, line: { ...game.line, remake: true, score: null, award: null } }
              : game,
          ),
        };
      },
    });
    const { user } = await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    await user.click(pickMode());
    expect(options()[0], "a remake has nothing to share").not.toHaveAttribute("aria-checked");
    expect(box(options()[0]!)).toHaveAttribute("title", zhCN["history.shareRemake"]);
    await user.click(options()[0]!);
    expect(picked(options()[0]!)).toBe(false);
    expect(pickedCount(0)).toBeInTheDocument();

    await user.click(pickButton(zhCN["history.pick.page"]));
    expect(pickedCount(9)).toBeInTheDocument();
    for (const row of options().slice(1)) expect(picked(row)).toBe(true);
    expect(pickButton(zhCN["history.pick.page"]), "nothing left to pick here").toBeDisabled();

    // The next page: the nine kept, room for one more.
    await user.click(within(pager()).getByRole("button", { name: zhCN["history.next"] }));
    expect(within(pager()).getByTitle(/点击输入页码$/)).toHaveTextContent("2 / 6");
    expect(pickedCount(9)).toBeInTheDocument();
    await user.click(options()[0]!);
    expect(pickedCount(10)).toBeInTheDocument();
    await user.click(options()[1]!);
    expect(await screen.findByText("最多选 10 场")).toBeInTheDocument();
    expect(picked(options()[1]!)).toBe(false);
    await user.click(pickButton(zhCN["history.pick.page"]));
    expect(pickedCount(10), "本页全选 stops at ten too").toBeInTheDocument();
    expect(options().filter(picked)).toHaveLength(1);

    await user.click(within(pager()).getByRole("button", { name: zhCN["history.previous"] }));
    for (const row of options().slice(1)) expect(picked(row)).toBe(true);

    await user.click(pickButton(zhCN["history.pick.clear"]));
    expect(pickedCount(0)).toBeInTheDocument();
    expect(options().filter(picked)).toHaveLength(0);
  });

  it("drops the picks a filter change no longer shows", async () => {
    const games = (await myGames()).slice(0, 10);
    const ranked = games.findIndex((game) => [420, 440].includes(game.queueId));
    const other = games.findIndex((game) => ![420, 440].includes(game.queueId));
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    await user.click(pickMode());
    await user.click(options()[ranked]!);
    await user.click(options()[other]!);
    expect(pickedCount(2)).toBeInTheDocument();

    await user.click(screen.getByRole("radio", { name: zhCN["history.ranked"] }));
    expect(pickedCount(1)).toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: zhCN["history.all"] }));
    expect(pickedCount(1), "dropped, not hidden").toBeInTheDocument();
    expect(picked(options()[ranked]!)).toBe(true);
    expect(picked(options()[other]!)).toBe(false);
  });

  it("opens 分享所选 on the games picked, newest first, the detail left on the game in focus", async () => {
    const games = await myGames();
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    await user.click(pickMode());
    expect(pickButton(zhCN["history.pick.share"]), "nothing picked yet").toBeDisabled();
    await user.click(options()[4]!);
    await user.click(within(pager()).getByRole("button", { name: zhCN["history.next"] }));
    await user.click(options()[2]!);
    await user.click(within(pager()).getByRole("button", { name: zhCN["history.previous"] }));
    await user.click(options()[1]!);

    await user.click(pickButton(zhCN["history.pick.share"]));
    expect(share.props).toMatchObject({ kind: "picked", awardsKnown: true });
    expect(share.props?.picked).toEqual([games[1], games[4], games[12]]);
    expect(within(detail()).getByText(`#${games[1]!.gameId}`)).toBeInTheDocument();

    // The picks stay for another card.
    act(() => share.props?.onClose());
    expect(pickedCount(3)).toBeInTheDocument();
  });

  it("picks in one column without opening the games, and opens them again out of 多选", async () => {
    contentWidth(728);
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const rows = () => within(screen.getByRole("list", { name: zhCN["history.list"] }));
    await user.click(pickMode());
    await user.click(rows().getAllByRole("button")[2]!);
    expect(screen.queryByLabelText(zhCN["history.detail"]), "no game opened").toBeNull();
    expect(rows().getAllByRole("button")[2], "the row says it is picked").toHaveAttribute(
      "aria-pressed",
      "true",
    );
    // The box beside a row picks it too, and is drawn only: the row's button is the control.
    expect(rows().queryAllByRole("checkbox")).toHaveLength(0);
    const fifth = box(rows().getAllByRole("listitem")[4]!)!;
    expect(fifth).toHaveAttribute("aria-hidden", "true");
    await user.click(fifth);
    expect(rows().getAllByRole("button")[4]).toHaveAttribute("aria-pressed", "true");
    expect(pickedCount(2)).toBeInTheDocument();

    await user.keyboard("{Escape}");
    expect(screen.queryByRole("group", { name: zhCN["history.pick.actions"] })).toBeNull();
    expect(box(rows().getAllByRole("listitem")[4]!)).toBeNull();
    await user.click(rows().getAllByRole("button")[2]!);
    expect(detail()).toBeInTheDocument();
  });

  it("keeps the focus on the row it was on when Esc leaves 多选 in one column", async () => {
    contentWidth(728);
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    const rows = () => within(screen.getByRole("list", { name: zhCN["history.list"] }));
    await user.click(pickMode());
    rows().getAllByRole("button")[2]!.focus();
    await user.keyboard(" ");
    expect(rows().getAllByRole("button")[2]).toHaveAttribute("aria-pressed", "true");

    await user.keyboard("{Escape}");
    expect(pickMode()).toHaveAttribute("aria-pressed", "false");
    // The same row, out of 多选: the next Tab goes on from it, not from the top of the page.
    expect(rows().getAllByRole("button")[2]).toHaveFocus();
  });

  it("leaves 多选 with Esc from its bar, the focus on 多选, and not when Esc closes a menu", async () => {
    const { user } = await renderPage();
    await screen.findByText("第 1–10 场 · 共 60 场");
    await user.click(pickMode());
    await user.click(options()[1]!);
    await user.click(screen.getByRole("button", { name: "每页 自动" }));
    expect(screen.getByRole("menu", { name: zhCN["history.pageSizeMenu"] })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu", { name: zhCN["history.pageSizeMenu"] })).toBeNull();
    expect(pickedCount(1), "the menu closed, 多选 still on").toBeInTheDocument();

    pickButton(zhCN["history.pick.page"]).focus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("group", { name: zhCN["history.pick.actions"] })).toBeNull();
    expect(pickMode()).toHaveFocus();
  });
});

describe("the history cache (战绩缓存)", () => {
  it("with no client shows the account's own games kept, as of their last confirmation", async () => {
    const backend = demoBackend({ offline: true });
    const call = vi.spyOn(backend, "call");
    const { user } = await renderPage({ page: "history" }, backend);
    expect(await screen.findByText(zhCN["history.notice.offlineStored"])).toBeInTheDocument();
    expect(options().length).toBeGreaterThan(0);
    // The strip: 离线 · 截至 and the time, the rule as its tooltip; refreshing needs the client.
    const badge = await screen.findByText(zhCN["history.asOfOffline"]);
    expect(badge).toHaveTextContent(/^离线 · 截至 \d+-\d{2} \d{2}:\d{2}$/);
    expect(badge.closest("[title]")?.getAttribute("title")).toMatch(/^最后一次和战绩服务器核对是/);
    expect(screen.getByRole("button", { name: zhCN["history.refreshOffline"] })).toBeDisabled();
    // Every game kept is there to read, past the first page too.
    await waitFor(() => expect(begins(call)).toEqual([0, 50]));
    // A scoreboard comes from the cache.
    await user.click(options()[1] as HTMLElement);
    await waitFor(() =>
      expect(call.mock.calls.some(([name]) => name === "get_match_detail")).toBe(true),
    );
    // The ability card reads the server a mode at a time: it waits for the client.
    const views = screen.getByRole("radiogroup", { name: zhCN["history.view"] });
    await user.click(within(views).getByRole("radio", { name: zhCN["history.ability"] }));
    expect(await screen.findByText(zhCN["ability.offline"])).toBeInTheDocument();
    expect(call.mock.calls.some(([name]) => name === "get_ability")).toBe(false);
  });

  it("with no client lists the players kept in the search and opens one, saying where it ends", async () => {
    const backend = demoBackend({ offline: true });
    const { user, routes } = await renderPage({ page: "history" }, backend);
    await screen.findByText(zhCN["history.notice.offlineStored"]);
    await user.click(screen.getByRole("button", { name: zhCN["history.searchOpen"] }));
    const popover = await screen.findByRole("dialog", { name: zhCN["history.searchOpen"] });
    expect(within(popover).getByText(zhCN["history.offlineStore"])).toBeInTheDocument();
    expect(within(popover).getByText(zhCN["history.storedPlayers"])).toBeInTheDocument();
    expect(within(popover).getByText(zhCN["history.stored.me"])).toBeInTheDocument();
    const met = within(popover).getByRole("button", {
      name: /野区观光客.*对局中遇到 ·.*30 场.*最近/,
    });
    await user.click(met);
    expect(routes.at(-1)).toMatchObject({ page: "history", puuid: "demo-3" });
    expect(await screen.findByText("本机只存了最近 30 场")).toBeInTheDocument();
    // A Riot ID the cache keeps opens too; one it does not says so.
    await user.click(screen.getByRole("button", { name: zhCN["history.searchOpen"] }));
    const again = await screen.findByRole("dialog", { name: zhCN["history.searchOpen"] });
    await user.type(
      within(again).getByRole("textbox", { name: zhCN["history.search"] }),
      "没存过#1",
    );
    await user.click(within(again).getByRole("button", { name: zhCN["history.find"] }));
    expect(await screen.findByText(zhCN["history.offlineMissingStored"])).toBeInTheDocument();
  });

  it("draws a kept player at once, then says when the newest games could not be confirmed", async () => {
    const demo = demoBackend({ kept: true });
    const checkedAt = Date.now() - 3 * 3_600_000;
    let confirmed = false;
    const backend: Backend = {
      ...demo,
      call: ((command: CommandName, ...args: unknown[]) => {
        const asked = args[0] as { begin?: number } | undefined;
        if (command === "get_match_history" && asked?.begin === 0 && !confirmed)
          // The server too busy for the newest ten: the core answers with what it keeps.
          return demo.call("get_stored_history", { puuid: "demo-me" }).then((page) => ({
            ...page,
            checkedAt,
            unconfirmed: true,
          }));
        return (demo.call as (command: CommandName, ...args: unknown[]) => Promise<unknown>)(
          command,
          ...args,
        );
      }) as Backend["call"],
    };
    const call = vi.spyOn(backend, "call");
    const { user } = await renderPage({ page: "history" }, backend);
    // The cache's page first, at once, then the newest games asked for.
    expect(await screen.findByText(zhCN["history.notice.staleTop"])).toBeInTheDocument();
    const names = call.mock.calls.map(([name]) => name);
    expect(names.indexOf("get_stored_history")).toBeLessThan(names.indexOf("get_match_history"));
    const notice = screen.getByText(zhCN["history.notice.staleTop"]).closest("[title]");
    expect(notice?.getAttribute("title")).toMatch(/^没有读到最新的对局，下面是本机保存的，截至 /);
    expect(await screen.findByText(zhCN["history.asOf"])).toHaveTextContent(
      /^截至 \d+-\d{2} \d{2}:\d{2}$/,
    );
    // 重试 asks again; confirmed now, the notice and 截至 go.
    confirmed = true;
    await user.click(screen.getByRole("button", { name: zhCN["common.retry"] }));
    await waitFor(() => expect(screen.queryByText(zhCN["history.notice.staleTop"])).toBeNull());
    expect(screen.queryByText(zhCN["history.asOf"])).toBeNull();
  });

  it("reads a player the cache does not keep as before", async () => {
    const backend = demoBackend();
    const call = vi.spyOn(backend, "call");
    await renderPage({ page: "history" }, backend);
    await screen.findByText("第 1–10 场 · 共 60 场");
    expect(call).toHaveBeenCalledWith("get_stored_history", { puuid: "demo-me" });
    expect(screen.queryByRole("img", { name: zhCN["history.local"] })).toBeNull();
    expect(screen.queryByText(zhCN["history.asOf"])).toBeNull();
  });
});

describe("the history cache when the client comes", () => {
  it("confirms the list read without a client once it connects", async () => {
    const demo = demoBackend({ offline: true });
    let connected = false;
    const backend: Backend = {
      ...demo,
      call: ((command: CommandName, ...args: unknown[]) => {
        if (connected && command === "get_match_history") {
          const asked = args[0] as { begin: number };
          return Promise.resolve({
            puuid: "demo-me",
            begin: asked.begin,
            next: asked.begin,
            games: [],
            hasMore: false,
            source: "server",
            checkedAt: Date.now(),
            unconfirmed: false,
            partial: false,
          });
        }
        return (demo.call as (command: CommandName, ...args: unknown[]) => Promise<unknown>)(
          command,
          ...args,
        );
      }) as Backend["call"],
    };
    const call = vi.spyOn(backend, "call");
    const { store } = await renderPage({ page: "history" }, backend);
    expect(await screen.findByText(zhCN["history.notice.offlineStored"])).toBeInTheDocument();
    await waitFor(() => expect(begins(call)).toEqual([0, 50]));
    connected = true;
    const live = store.live.get();
    act(() => {
      store.apply({
        rev: live.rev + 1,
        patch: { key: "connection", value: { status: "connected", port: 1, platformId: "HN10" } },
      });
      store.apply({
        rev: live.rev + 2,
        patch: {
          key: "me",
          value: {
            puuid: "demo-me",
            name: { gameName: "暗夜里的光", tagLine: "10003" },
            level: 1,
            iconId: 1,
            ranked: { solo: null, flex: null },
          },
        },
      } satisfies Update);
    });
    await waitFor(() => expect(begins(call)).toEqual([0, 50, 0]));
    await waitFor(() =>
      expect(screen.queryByText(zhCN["history.notice.offlineStored"])).toBeNull(),
    );
  });
});

it("reuses the client's champion art on automatic hero covers only, preserving the selected game", async () => {
  const backend = demoBackend();
  const spy = vi.spyOn(backend, "call");
  const { store } = await renderPage(undefined, backend);
  const selected = await waitFor(chosen);
  const reads = () => spy.mock.calls.filter(([name]) => name === "get_skins");
  expect(reads()).toHaveLength(0);
  const apply = (cover: "auto" | "mist" | "none") =>
    act(async () => {
      await store.updateSettings((settings) => ({
        ...settings,
        appearance: { ...settings.appearance, theme: "moon", cover },
      }));
    });
  await apply("none");
  await apply("mist");
  expect(reads()).toHaveLength(0);
  await apply("auto");
  await waitFor(() => expect(reads()).toHaveLength(1));
  const hero = () => document.querySelector(".match-splash img");
  await waitFor(() => expect(hero()?.getAttribute("src")).toContain("/Skins/Base/"));
  await apply("mist");
  expect(hero()).toBeNull();
  await apply("auto");
  expect(reads()).toHaveLength(1);
  expect(chosen()).toBe(selected);
  expect(selected).toHaveAttribute("aria-selected", "true");
});
