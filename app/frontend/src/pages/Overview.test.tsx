import { type Theme, percent, winRate } from "@winer/shared";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, onTestFinished, vi } from "vitest";

import { demoBackend } from "../lib/demo";
import { AppStore, StoreContext } from "../lib/store";
import { ShellContext } from "../shell/navigation";
import { OverviewPage } from "./Overview";
import { modeOf } from "./history/filters";

async function open(theme: Theme, offline = false) {
  const backend = demoBackend({ idle: true, offline });
  const store = new AppStore(backend);
  onTestFinished(await store.start());
  const choose = (next: Theme) =>
    store.updateSettings((settings) => ({
      ...settings,
      appearance: { ...settings.appearance, theme: next },
    }));
  await choose(theme);
  const call = vi.spyOn(backend, "call");
  const navigate = vi.fn();
  const reveal = vi.fn();
  render(
    <StoreContext value={store}>
      <ShellContext
        value={{
          route: { page: "overview" },
          navigate,
          reveal,
          openSearch: vi.fn(),
          openSettings: vi.fn(),
        }}
      >
        <OverviewPage />
      </ShellContext>
    </StoreContext>,
  );
  return { backend, call, choose, navigate, reveal, user: userEvent.setup(), store };
}

describe("Overview themes", () => {
  it("includes the champion and contribution for wide match rows and keeps unrated queues distinct", async () => {
    const { store } = await open("moon");
    await screen.findByText("近期战力");
    await act(async () =>
      store.live.update((s) => ({
        ...s,
        me: s.me && { ...s.me, ranked: { solo: null, flex: null } },
      })),
    );
    const card = screen.getByRole("region", { name: "召唤师" });
    expect(within(card).getAllByText("未定级")).toHaveLength(2);
    expect(within(card).getByText("单双排")).toBeInTheDocument();
    expect(within(card).getByText("灵活组排")).toBeInTheDocument();
    const games = await within(screen.getByRole("region", { name: "最近对局" })).findAllByRole(
      "button",
      { pressed: false },
    );
    expect(games).toHaveLength(5);
    const first = games[0]!;
    expect(first.querySelector(".overview-champion")).toHaveTextContent("安妮");
    expect(first).toHaveTextContent("参团");
    expect(first).toHaveTextContent("伤害");
    expect(first).toHaveTextContent("补刀");
  });

  it("uses the signed-in player's actual form, keeps summary links and opens cover settings", async () => {
    const { backend, user, reveal, navigate, store } = await open("aurora");
    expect(await screen.findByText("近期战力")).toBeInTheDocument();
    expect(await screen.findByText("峡谷通天代")).toBeInTheDocument();
    const form = (await backend.call("get_player_summary", { puuid: "demo-me" })).recent;
    const panel = screen.getByRole("region", { name: "近期状态" });
    expect(within(panel).getByText(percent(winRate(form.wins, form.games)))).toBeInTheDocument();
    expect(within(panel).getByText(form.score!.toFixed(1))).toBeInTheDocument();
    expect(
      within(screen.getByRole("region", { name: "常用英雄" })).getAllByRole("listitem"),
    ).toHaveLength(form.champions.length);
    const top = form.champions[0]!;
    await user.click(
      within(screen.getByRole("region", { name: "常用英雄" })).getAllByRole("button")[0]!,
    );
    expect(navigate).toHaveBeenCalledWith({
      page: "history",
      championId: top.championId,
      gameId: form.matches.find((g) => g.championId === top.championId)!.gameId,
    });
    expect(screen.getByTitle(/单双排的胜负场次/)).toBeInTheDocument();
    expect(document.querySelector('[data-spot="overview.summary"]')).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "动态" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /封面/ }));
    expect(reveal).toHaveBeenCalledWith("appearance.cover");
    await act(() =>
      store.updateSettings((settings) => ({
        ...settings,
        automation: {
          ...settings.automation,
          callout: {
            ...settings.automation.callout,
            tiers: "custom",
            customTiers: ["北斗", "南星"],
          },
        },
      })),
    );
    expect(await screen.findByText("北斗")).toBeInTheDocument();
    await act(async () => store.live.update((live) => ({ ...live, me: null })));
    expect(screen.queryByText("近期战力")).not.toBeInTheDocument();
  });

  it("keeps the filter and local game selection while switching showcase themes", async () => {
    const { backend, call, choose, navigate, user } = await open("moon");
    const recent = await screen.findByRole("region", { name: "最近对局" });
    const filter = await within(recent).findByRole("radio", { name: "大乱斗" });
    await user.click(filter);
    await act(() => choose("ember"));
    expect(within(recent).getByRole("radio", { name: "大乱斗" })).toBeChecked();
    expect(call.mock.calls.filter(([command]) => command === "get_match_history")).toHaveLength(1);
    const page = await backend.call("get_match_history", { puuid: "demo-me", begin: 0, count: 10 });
    const games = page.games
      .filter((game) => game.kind !== "custom" && modeOf(game) === "aram")
      .slice(0, 5);
    const rows = within(recent).getAllByRole("button", { pressed: false });
    expect(rows).toHaveLength(games.length);
    await user.click(rows[0]!);
    expect(navigate).toHaveBeenCalledWith({ page: "history", gameId: games[0]!.gameId });
  });

  it("pairs activity with friends in the same bounded row below the illustrated dashboard", async () => {
    await open("moon");
    await screen.findByRole("img", { name: /^能力图/ });
    const panel = (name: string) =>
      screen.getByRole("heading", { name }).closest(".winer-card") as HTMLElement;
    const activity = panel("动态");
    const friends = panel("好友动态");
    expect(activity.parentElement).toBe(friends.parentElement);
    expect(activity.parentElement).toHaveClass("grid", "grid-cols-12");
    expect(activity).toHaveClass("col-span-12", "@[900px]:col-span-5");
    expect(friends).toHaveClass("col-span-12", "@[900px]:col-span-7");
    for (const card of [activity, friends]) {
      expect(card.lastElementChild).toHaveClass("max-h-[232px]", "overflow-y-auto");
    }
    expect(within(friends).getByRole("list")).toHaveClass("@[520px]:grid-cols-2");
    const recent = panel("最近对局");
    expect(
      recent.compareDocumentPosition(activity) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
  });

  it("switches role and mode in the full ability view using the overview's existing request", async () => {
    const { user, call } = await open("mist");
    await screen.findByRole("img", { name: /^能力图/ });
    await user.click(screen.getByRole("button", { name: "模式与明细" }));
    const modal = screen.getByRole("dialog", { name: "能力评价" });
    expect(within(modal).getByRole("table")).toBeInTheDocument();
    // The dialog keeps the full comparison grid even though the overview leads with one chart.
    const grid = within(modal).getByRole("table").parentElement!;
    const chart = within(modal).getByRole("img", { name: /^能力图/ }).parentElement!;
    const note = within(modal).getByText(/^样本平均 · 联盟四区/);
    expect(chart.parentElement).toBe(grid);
    expect(chart).toHaveClass("@[600px]:row-start-1", "@[600px]:row-end-3", "@[600px]:self-center");
    // At dialog widths, stretch the auto track so the footnote reaches the far edge.
    expect(grid).toHaveClass("@[600px]:justify-stretch");
    expect(note.parentElement).toBe(grid);
    expect(note).toHaveClass("[contain:inline-size]", "@[880px]:col-start-3");
    expect(call.mock.calls.filter(([command]) => command === "get_ability")).toHaveLength(1);
    await user.click(within(modal).getByRole("radio", { name: "灵活组排" }));
    expect(await within(modal).findByRole("radio", { name: "战士，5 局" })).toBeChecked();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(
      await screen.findByRole("img", { name: /^能力图，灵活组排 · 战士/ }),
    ).toBeInTheDocument();
  });

  it("avoids player requests when offline", async () => {
    const { call } = await open("arcade", true);
    expect(
      call.mock.calls.some(([cmd]) =>
        ["get_match_history", "get_player_summary", "get_ability"].includes(cmd),
      ),
    ).toBe(false);
    expect(screen.queryByRole("heading", { name: "召唤师" })).toBeNull();
  });

  it("leaves the legacy theme's ability controls inline", async () => {
    await open("hextech");
    expect(await screen.findByRole("radio", { name: "法师，21 局" })).toBeChecked();
    expect(screen.queryByRole("button", { name: "模式与明细" })).toBeNull();
  });
});
