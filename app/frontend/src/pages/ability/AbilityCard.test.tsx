// The ability card (能力评价) on its own: the tab and the role it opens on, a tab's loading state, a
// failure and 重试, too few games, the drawn radar with its text alternative, hover figures and
// table, and the tabs and role chips by pointer and keyboard. The demo backend answers as the core
// would (lib/demoAbility.ts).
import type { AbilityMode, AbilityView, Role } from "@winer/shared";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";

import type { Backend, CommandName, Commands } from "../../lib/backend";
import { demoBackend } from "../../lib/demo";
import { demoAbility } from "../../lib/demoAbility";
import { AppStore, StoreContext } from "../../lib/store";
import { AbilityCard } from "./AbilityCard";

type Asked = Commands["get_ability"]["args"];

/** The demo client, its ability card answered by `answer` and every request noted. */
function backendWith(answer?: (args: Asked) => Promise<AbilityView>): {
  backend: Backend;
  asked: Asked[];
} {
  const backend = demoBackend();
  const asked: Asked[] = [];
  const call = backend.call.bind(backend) as (
    command: CommandName,
    ...args: unknown[]
  ) => Promise<unknown>;
  return {
    asked,
    backend: {
      ...backend,
      call: ((command: CommandName, ...args: unknown[]) => {
        if (command !== "get_ability") return call(command, ...args);
        const request = args[0] as Asked;
        asked.push(request);
        return answer ? answer(request) : call(command, request);
      }) as Backend["call"],
    },
  };
}

async function renderCard(backend: Backend, isMe = true) {
  const store = new AppStore(backend);
  await store.start();
  const user = userEvent.setup();
  render(
    <StoreContext value={store}>
      <AbilityCard puuid="demo-me" isMe={isMe} />
    </StoreContext>,
  );
  return { user };
}

/** A promise settled from outside, for a request still on its way. */
function deferred<T>() {
  let resolve: (value: T) => void = () => undefined;
  let reject: (error: unknown) => void = () => undefined;
  const promise = new Promise<T>((settle, fail) => {
    resolve = settle;
    reject = fail;
  });
  return { promise, resolve, reject };
}

const answer = (mode: AbilityMode, role: Role | null) =>
  Promise.resolve(demoAbility("demo-me", mode, role));

const row = (name: string) => screen.getByRole("rowheader", { name }).closest("tr") as HTMLElement;

describe("AbilityCard", () => {
  it("opens on the newest game's tab and the role played most there, every value in words", async () => {
    await renderCard(backendWith().backend);
    const radar = await screen.findByRole("img", { name: /^能力图/ });
    expect(radar).toHaveAccessibleName(
      expect.stringMatching(
        /^能力图，海克斯大乱斗 · 法师：击杀 \d+，平均 \d+（击杀 [\d.]+\/分 · 样本平均 [\d.]+），生存 \d+/,
      ),
    );
    for (const axis of ["击杀", "生存", "助攻", "输出", "防御", "控制", "金钱"])
      expect(radar.getAttribute("aria-label")).toContain(`${axis} `);
    expect(screen.getByRole("radio", { name: "海克斯大乱斗" })).toBeChecked();
    expect(screen.getByText("近 46 局 · 海克斯大乱斗")).toBeInTheDocument();
    // Hovering an axis shows the figures both places come from.
    const hints = [...radar.querySelectorAll("title")].map((title) => title.textContent);
    expect(hints).toHaveLength(7);
    expect(hints).toContainEqual(expect.stringMatching(/^输出 [\d,]+\/分 · 样本平均 [\d,]+$/));
    expect(hints).toContainEqual(expect.stringMatching(/^死亡 [\d.]+\/分 · 样本平均 [\d.]+$/));
    expect(hints).toContainEqual(
      expect.stringMatching(/^控制时长 [\d.]+ 秒\/分 · 样本平均 [\d.]+$/),
    );
    expect(hints).toContainEqual(expect.stringMatching(/^承伤占本方 \d+% · 样本平均 \d+%$/));

    // The table, the player's figures beside the sample's; defence is a share of the team's.
    const table = screen.getByRole("table", { name: "每分钟数据和承伤占比：我和样本平均" });
    for (const name of ["输出", "承伤占本方", "控制时长（秒）", "助攻", "死亡", "金钱"])
      expect(within(table).getByRole("rowheader", { name })).toBeInTheDocument();
    expect(within(row("承伤占本方")).getAllByText(/^\d+%$/)).toHaveLength(2);
    expect(screen.getByText(/^物理 \d+% · 魔法 \d+% · 真实 \d+%$/)).toBeInTheDocument();
    expect(screen.getByText("我 · 法师 21 局")).toBeInTheDocument();
    expect(screen.getByText("样本平均 · 海克斯大乱斗 · 法师")).toBeInTheDocument();
    // The sample is winer's own and says so: where, when, how many games.
    expect(
      screen.getByText(
        /^样本平均 · 联盟四区 · 2026-12-05 · 1,890 局：winer 自己抽样的海克斯大乱斗对局，不是全服数据。/,
      ),
    ).toBeInTheDocument();

    // Each chip with the tab's count of its role; a role with none cannot be chosen; no 全部.
    expect(screen.getByRole("radio", { name: "法师，21 局" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "辅助，18 局" })).not.toBeChecked();
    expect(screen.getByRole("radio", { name: "射手，0 局" })).toBeDisabled();
    expect(screen.queryByRole("radio", { name: /^全部/ })).toBeNull();
  });

  it("fills its third column from 880px with the damage mix over the sample's footnote", async () => {
    await renderCard(backendWith().backend);
    await screen.findByRole("img", { name: /^能力图/ });
    const mix = screen.getByText(/^物理 \d+% · 魔法 \d+% · 真实 \d+%$/)
      .parentElement as HTMLElement;
    const footnote = screen.getByText(/^样本平均 · 联盟四区/);
    // One grid holds the radar, the table, the mix and the footnote (jsdom lays nothing out: the
    // classes are the layout): from 880px the third column takes the rest of the card's width…
    const grid = mix.parentElement as HTMLElement;
    expect(footnote.parentElement).toBe(grid);
    expect(grid.className).toContain("@[880px]:grid-cols-[minmax(0,390px)_auto_minmax(0,1fr)]");
    // …with the mix on its first row and the footnote under it, so the right holds no empty block…
    expect(mix).toHaveClass("@[880px]:col-start-3", "@[880px]:row-start-1");
    expect(footnote).toHaveClass("@[880px]:col-start-3", "@[880px]:row-start-2");
    // …while narrower the footnote spans the card under a hairline, as before.
    expect(footnote).toHaveClass("col-span-full", "border-t", "@[880px]:border-t-0");
    // Spanning the card, its line's width must not widen the table's column (an `auto` track) and
    // shrink the radar's beside it: measured in the browser, a 742px card drew a 280px radar.
    expect(footnote).toHaveClass("[contain:inline-size]");
  });

  it("asks the core for the opening tab, then for the tab chosen", async () => {
    const { backend, asked } = backendWith((args) => answer(args.mode ?? "hextech", args.role));
    const { user } = await renderCard(backend);
    await screen.findByRole("img", { name: /^能力图/ });
    expect(asked).toEqual([{ puuid: "demo-me", mode: null, role: null }]);
    await user.click(screen.getByRole("radio", { name: "灵活组排" }));
    await screen.findByText("近 12 局 · 灵活组排");
    expect(asked.at(-1)).toEqual({ puuid: "demo-me", mode: "flex", role: null });
    expect(screen.getByRole("radio", { name: "战士，5 局" })).toBeChecked();
    // Swiftplay has a tab of its own.
    await user.click(screen.getByRole("radio", { name: "快速模式" }));
    expect(await screen.findByText("我 · 战士 7 局")).toBeInTheDocument();
    expect(asked.at(-1)).toEqual({ puuid: "demo-me", mode: "swiftplay", role: null });
  });

  it("shows a tab loading while its games are read, then what they come to", async () => {
    const solo = deferred<AbilityView>();
    const { backend } = backendWith((args) =>
      args.mode === "solo" ? solo.promise : answer(args.mode ?? "hextech", args.role),
    );
    const { user } = await renderCard(backend);
    await screen.findByRole("img", { name: /^能力图/ });
    await user.click(screen.getByRole("radio", { name: "单双排" }));
    expect(screen.getByRole("radio", { name: "单双排" })).toBeChecked();
    expect(await screen.findByText("正在读取单双排的对局")).toBeInTheDocument();
    expect(screen.queryByRole("img", { name: /^能力图/ })).toBeNull();
    await act(async () => solo.resolve(demoAbility("demo-me", "solo", null)));
    expect(await screen.findByText("没有计入的单双排对局")).toBeInTheDocument();
    // Its chips have nothing to choose.
    const chips = screen.getByRole("radiogroup", { name: "职责" });
    expect(within(chips).queryByRole("radio", { checked: true })).toBeNull();
    expect(screen.getByRole("radio", { name: "法师，0 局" })).toBeDisabled();
  });

  it("says why a tab failed and reads it again on 重试", async () => {
    let tries = 0;
    const { backend } = backendWith((args) => {
      tries += 1;
      return tries === 1
        ? Promise.reject({ code: "unavailable", message: "the match-history server is busy" })
        : answer(args.mode ?? "hextech", args.role);
    });
    const { user } = await renderCard(backend);
    expect(await screen.findByText("腾讯战绩服务器繁忙，暂时读不到这些对局")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "重试" }));
    expect(await screen.findByRole("img", { name: /^能力图/ })).toBeInTheDocument();
    expect(tries).toBe(2);
  });

  it("keeps the tab's chips and count when another role fails to be read", async () => {
    const { backend } = backendWith((args) =>
      args.role === "support"
        ? Promise.reject({ code: "unavailable", message: "the match-history server is busy" })
        : answer(args.mode ?? "hextech", args.role),
    );
    const { user } = await renderCard(backend);
    await screen.findByRole("img", { name: /^能力图/ });
    await user.click(screen.getByRole("radio", { name: "辅助，18 局" }));
    expect(await screen.findByText("腾讯战绩服务器繁忙，暂时读不到这些对局")).toBeInTheDocument();
    expect(screen.getByText("近 46 局 · 海克斯大乱斗")).toBeInTheDocument();
    // A role read before is still there to be chosen, and is drawn at once.
    const mage = screen.getByRole("radio", { name: "法师，21 局" });
    expect(mage).toBeEnabled();
    await user.click(mage);
    expect(await screen.findByText("我 · 法师 21 局")).toBeInTheDocument();
  });

  it("says a region without a match-history server has no card, with nothing to retry", async () => {
    const { backend, asked } = backendWith(() =>
      Promise.reject({
        code: "unsupported",
        message: "this region has no match-history server winer can read",
      }),
    );
    await renderCard(backend);
    expect(await screen.findByText("这个大区读不到战绩服务器")).toBeInTheDocument();
    expect(screen.getByText("能力评价只在腾讯大区可用。")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "重试" })).toBeNull();
    expect(asked).toHaveLength(1);
  });

  it("waits for the catalog, and reads the card again when the catalog comes again", async () => {
    const { backend, asked } = backendWith((args) => answer(args.mode ?? "hextech", args.role));
    const catalog = deferred<unknown>();
    const call = backend.call.bind(backend) as (
      command: CommandName,
      ...args: unknown[]
    ) => Promise<unknown>;
    let first = true;
    const held: Backend = {
      ...backend,
      call: ((command: CommandName, ...args: unknown[]) => {
        if (command !== "get_game_data" || !first) return call(command, ...args);
        first = false;
        return catalog.promise;
      }) as Backend["call"],
    };
    const store = new AppStore(held);
    await store.start();
    render(
      <StoreContext value={store}>
        <AbilityCard puuid="demo-me" isMe />
      </StoreContext>,
    );
    await act(async () => undefined);
    expect(asked, "no role can be read without the catalog").toHaveLength(0);
    await act(async () => catalog.resolve(await call("get_game_data")));
    expect(await screen.findByRole("img", { name: /^能力图/ })).toBeInTheDocument();
    expect(asked).toHaveLength(1);
    // A client starting up lists its catalog again: the card is read again with it.
    await act(() => store.loadCatalog());
    await waitFor(() => expect(asked).toHaveLength(2));
    expect(asked[1]).toEqual({ puuid: "demo-me", mode: "hextech", role: null });
  });

  it("keeps no answer read before the catalog came again as one read after it", async () => {
    const answers: { resolve: (view: AbilityView) => void }[] = [];
    const { backend, asked } = backendWith(() => {
      const answer = deferred<AbilityView>();
      answers.push(answer);
      return answer.promise;
    });
    const store = new AppStore(backend);
    await store.start();
    render(
      <StoreContext value={store}>
        <AbilityCard puuid="demo-me" isMe />
      </StoreContext>,
    );
    await waitFor(() => expect(asked).toHaveLength(1));
    // The first answer lands as the catalog comes again: the card is read again with it…
    await act(async () => {
      answers[0]!.resolve(demoAbility("demo-me", "hextech", null));
      await store.loadCatalog();
    });
    await waitFor(() => expect(asked).toHaveLength(2));
    // …and draws that answer, not the first.
    await act(async () => answers[1]!.resolve(demoAbility("demo-me", "hextech", "support")));
    expect(await screen.findByText("我 · 辅助 18 局")).toBeInTheDocument();
  });

  it("draws no radar from fewer than five games of the role", async () => {
    const { user } = await renderCard(backendWith().backend);
    await screen.findByRole("img", { name: /^能力图/ });
    await user.click(screen.getByRole("radio", { name: "匹配" }));
    expect(await screen.findByText("射手只有 2 局，满 5 局才画能力图")).toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "灵活组排" }));
    await user.click(await screen.findByRole("radio", { name: "刺客，4 局" }));
    expect(await screen.findByText("刺客只有 4 局，满 5 局才画能力图")).toBeInTheDocument();
    expect(screen.queryByRole("img", { name: /^能力图/ })).toBeNull();
  });

  it("draws another role, and a role gone back to at once", async () => {
    const { backend, asked } = backendWith((args) => answer(args.mode ?? "hextech", args.role));
    const { user } = await renderCard(backend);
    await screen.findByRole("img", { name: /^能力图/ });
    await user.click(screen.getByRole("radio", { name: "辅助，18 局" }));
    expect(await screen.findByText("我 · 辅助 18 局")).toBeInTheDocument();
    expect(screen.getByText("样本平均 · 海克斯大乱斗 · 辅助")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /^能力图，海克斯大乱斗 · 辅助：/ })).toBeInTheDocument();
    expect(asked.at(-1)).toEqual({ puuid: "demo-me", mode: "hextech", role: "support" });
    const before = asked.length;
    await user.click(screen.getByRole("radio", { name: "法师，21 局" }));
    expect(screen.getByText("我 · 法师 21 局")).toBeInTheDocument();
    expect(asked, "drawn from what was read").toHaveLength(before);
    // Another tab opens on the role played most there.
    await user.click(screen.getByRole("radio", { name: "辅助，18 局" }));
    await user.click(screen.getByRole("radio", { name: "大乱斗" }));
    expect(await screen.findByText("我 · 法师 9 局")).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "法师，9 局" })).toBeChecked();
  });

  it("moves along the tabs and the chips that can be chosen with the arrow keys", async () => {
    const { user } = await renderCard(backendWith().backend);
    await screen.findByRole("img", { name: /^能力图/ });
    const mage = screen.getByRole("radio", { name: "法师，21 局" });
    expect(mage).toHaveAttribute("tabindex", "0");
    mage.focus();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: "战士，1 局" })).toHaveFocus();
    expect(screen.getByRole("radio", { name: "战士，1 局" })).toBeChecked();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: "坦克，6 局" })).toHaveFocus();
    // 射手 and 刺客 have no games, so the next is 辅助.
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: "辅助，18 局" })).toHaveFocus();
    // Both groups are named for a screen reader.
    expect(screen.getByRole("radiogroup", { name: "模式" })).toBeInTheDocument();
    expect(screen.getByRole("radiogroup", { name: "职责" })).toBeInTheDocument();
    screen.getByRole("radio", { name: "海克斯大乱斗" }).focus();
    await user.keyboard("{ArrowLeft}");
    expect(screen.getByRole("radio", { name: "大乱斗" })).toHaveFocus();
    expect(await screen.findByText("我 · 法师 9 局")).toBeInTheDocument();
  });

  it("keeps the chosen chip within reach when its games are gone", async () => {
    // Read again (a refresh, a new game), the role chosen has no games left: its chip stays
    // checked, enabled and the group's tab stop, as the history's filter pills do.
    const { backend } = backendWith((args) => {
      const view = demoAbility("demo-me", args.mode ?? "hextech", args.role);
      if (args.role !== "support") return Promise.resolve(view);
      return Promise.resolve({
        ...view,
        games: 0,
        axes: [],
        damageMix: null,
        averageMix: null,
        roles: view.roles.map((entry) =>
          entry.role === "support" ? { ...entry, games: 0 } : entry,
        ),
      });
    });
    const { user } = await renderCard(backend);
    await screen.findByRole("img", { name: /^能力图/ });
    await user.click(screen.getByRole("radio", { name: "辅助，18 局" }));
    expect(await screen.findByText("辅助只有 0 局，满 5 局才画能力图")).toBeInTheDocument();
    const chip = screen.getByRole("radio", { name: "辅助，0 局" });
    expect(chip).toBeChecked();
    expect(chip).toBeEnabled();
    expect(chip).toHaveAttribute("tabindex", "0");
  });

  it("names another player's line as theirs", async () => {
    await renderCard(backendWith().backend, false);
    expect(await screen.findByText("他 · 法师 21 局")).toBeInTheDocument();
    expect(
      screen.getByRole("table", { name: "每分钟数据和承伤占比：他和样本平均" }),
    ).toBeInTheDocument();
  });

  it("marks figures better or worse, but never defence or crowd-control time", async () => {
    const view = demoAbility("demo-me", "hextech", null);
    const figures: Partial<Record<string, [number, number]>> = {
      damage: [1_120, 1_240],
      survival: [0.39, 0.47],
      gold: [980, 1_010],
      control: [3.1, 1.2],
      defense: [0.41, 0.2],
    };
    const marked: AbilityView = {
      ...view,
      axes: view.axes.map((axis) => {
        const [figure, averageFigure] = figures[axis.key] ?? [axis.figure, axis.averageFigure];
        return { ...axis, figure, averageFigure };
      }),
    };
    await renderCard(backendWith(() => Promise.resolve(marked)).backend);
    await screen.findByRole("img", { name: /^能力图/ });
    // 1,120 damage against 1,240 is worse; 0.39 deaths against 0.47 better; 980 gold against
    // 1,010 the same.
    expect(within(row("输出")).getByText("不如平均")).toBeInTheDocument();
    expect(within(row("输出")).getByText("1,120")).toBeInTheDocument();
    expect(within(row("死亡")).getByText("好于平均")).toBeInTheDocument();
    expect(within(row("金钱")).queryByText(/平均$/)).toBeNull();
    // How long one holds enemies and how much of the team's damage one takes say how one plays.
    expect(within(row("控制时长（秒）")).queryByText(/平均$/)).toBeNull();
    expect(within(row("承伤占本方")).queryByText(/平均$/)).toBeNull();
    expect(within(row("承伤占本方")).getByText("41%")).toBeInTheDocument();
  });

  it("waits for the player before it asks", async () => {
    const { backend, asked } = backendWith();
    const store = new AppStore(backend);
    await store.start();
    render(
      <StoreContext value={store}>
        <AbilityCard puuid={undefined} isMe />
      </StoreContext>,
    );
    expect(screen.getByRole("status")).toHaveTextContent("正在加载");
    await waitFor(() => expect(asked).toEqual([]));
  });
});
