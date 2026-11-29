// The History page on its own, in the shell's place: the route's game and the way back, reading a
// busy server, a client's copy of the games, the list's keyboard, one column, and how the share
// dialog is opened (the dialog itself is the share work's, tested there).
import type { MatchPage, MatchSummary } from "@winer/shared";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useMemo, useState } from "react";
import { describe, expect, it, onTestFinished, vi } from "vitest";

import type { Backend, CommandName } from "../../lib/backend";
import { demoBackend } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, StoreContext } from "../../lib/store";
import { type Route, ShellContext } from "../../shell/navigation";
import { HistoryPage } from "../History";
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
  return { user, routes, store };
}

/** A page body `width` px wide: below 932px the page is one column. */
function contentWidth(width: number) {
  class Observer {
    readonly #report: ResizeObserverCallback;
    constructor(report: ResizeObserverCallback) {
      this.#report = report;
    }
    observe(target: Element) {
      const entry = {
        target,
        contentRect: { width, height: 600 },
      } as unknown as ResizeObserverEntry;
      this.#report([entry], this as unknown as ResizeObserver);
    }
    unobserve() {}
    disconnect() {}
  }
  vi.stubGlobal("ResizeObserver", Observer);
  onTestFinished(() => {
    vi.unstubAllGlobals();
  });
}

const list = () => screen.getByRole("listbox", { name: zhCN["history.list"] });
const options = () => within(list()).getAllByRole("option");
const chosen = () => within(list()).getByRole("option", { selected: true });
const detail = () => screen.getByLabelText(zhCN["history.detail"]);
const pager = () => screen.getByRole("navigation", { name: zhCN["history.pages"] });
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
    act(() => share.props?.onKind("board"));
    expect(share.props?.kind).toBe("board");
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
});
