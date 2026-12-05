// The ability card (能力评价) on its own: the tab it opens on, a tab's loading state, a failure and
// 重试, too few games, the drawn radar with its text alternative and table, and the tabs and role
// chips by pointer and keyboard. The demo backend answers as the core would (lib/demoAbility.ts).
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

describe("AbilityCard", () => {
  it("opens on the tab of the newest game and draws the radar with every value in words", async () => {
    await renderCard(backendWith().backend);
    const radar = await screen.findByRole("img", { name: /^能力图/ });
    expect(radar).toHaveAccessibleName(
      expect.stringMatching(/^能力图，海克斯大乱斗 · 全部：击杀 \d+（平均 \d+），生存 \d+/),
    );
    for (const axis of ["击杀", "生存", "助攻", "输出", "防御", "控制", "金钱"])
      expect(radar.getAttribute("aria-label")).toContain(`${axis} `);
    expect(screen.getByRole("radio", { name: "海克斯大乱斗" })).toBeChecked();
    expect(screen.getByText("近 46 局 · 海克斯大乱斗")).toBeInTheDocument();

    // The per-minute table, the player's figures beside the sample's.
    const table = screen.getByRole("table", { name: "每分钟数据：我和样本平均" });
    for (const row of ["输出", "承伤 + 减免", "控制（秒）", "助攻", "死亡", "金钱"])
      expect(within(table).getByRole("rowheader", { name: row })).toBeInTheDocument();
    expect(screen.getByText(/^物理 \d+% · 魔法 \d+% · 真实 \d+%$/)).toBeInTheDocument();
    expect(screen.getByText("我 · 全部 46 局")).toBeInTheDocument();
    expect(screen.getByText("样本平均 · 海克斯大乱斗")).toBeInTheDocument();
    // The sample is winer's own and says so: games, players, region, when.
    expect(
      screen.getByText(/^样本平均：海克斯大乱斗 2,980 局，120 名玩家，艾欧尼亚，2026-12 抽样/),
    ).toBeInTheDocument();
    expect(screen.queryByText(/占位数据/)).toBeNull();

    // Each chip with the mode's count of its role; a role with none cannot be chosen.
    expect(screen.getByRole("radio", { name: "全部，46 局" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "法师，21 局" })).toBeEnabled();
    expect(screen.getByRole("radio", { name: "辅助，18 局" })).not.toBeChecked();
    expect(screen.getByRole("radio", { name: "射手，0 局" })).toBeDisabled();
  });

  it("asks the core for the opening tab, then for the tab chosen", async () => {
    const { backend, asked } = backendWith((args) => answer(args.mode ?? "hextech", args.role));
    const { user } = await renderCard(backend);
    await screen.findByRole("img", { name: /^能力图/ });
    expect(asked).toEqual([{ puuid: "demo-me", mode: null, role: null }]);
    await user.click(screen.getByRole("radio", { name: "灵活组排" }));
    await screen.findByText("近 12 局 · 灵活组排");
    expect(asked.at(-1)).toEqual({ puuid: "demo-me", mode: "flex", role: null });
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
    expect(await screen.findByText("战绩里没有单双排对局")).toBeInTheDocument();
    // Its chips have nothing to choose but 全部.
    expect(screen.getByRole("radio", { name: "全部，0 局" })).toBeChecked();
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

  it("draws no radar from fewer than five games of the role chosen", async () => {
    const { user } = await renderCard(backendWith().backend);
    await screen.findByRole("img", { name: /^能力图/ });
    await user.click(screen.getByRole("radio", { name: "匹配" }));
    expect(await screen.findByText("匹配只有 3 局，满 5 局才画能力图")).toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "灵活组排" }));
    await user.click(await screen.findByRole("radio", { name: "刺客，4 局" }));
    expect(await screen.findByText("刺客只有 4 局，满 5 局才画能力图")).toBeInTheDocument();
    expect(screen.queryByRole("img", { name: /^能力图/ })).toBeNull();
  });

  it("narrows the radar to a role, and draws a role gone back to at once", async () => {
    const { backend, asked } = backendWith((args) => answer(args.mode ?? "hextech", args.role));
    const { user } = await renderCard(backend);
    await screen.findByRole("img", { name: /^能力图/ });
    await user.click(screen.getByRole("radio", { name: "辅助，18 局" }));
    expect(await screen.findByText("我 · 辅助 18 局")).toBeInTheDocument();
    expect(screen.getByText("样本平均 · 海克斯大乱斗 · 辅助")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /^能力图，海克斯大乱斗 · 辅助：/ })).toBeInTheDocument();
    expect(asked.at(-1)).toEqual({ puuid: "demo-me", mode: "hextech", role: "support" });
    const before = asked.length;
    await user.click(screen.getByRole("radio", { name: "全部，46 局" }));
    expect(screen.getByText("我 · 全部 46 局")).toBeInTheDocument();
    expect(asked, "drawn from what was read").toHaveLength(before);
    // Another tab starts from 全部.
    await user.click(screen.getByRole("radio", { name: "辅助，18 局" }));
    await user.click(screen.getByRole("radio", { name: "大乱斗" }));
    expect(await screen.findByText("我 · 全部 24 局")).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "全部，24 局" })).toBeChecked();
  });

  it("moves along the tabs and the chips that can be chosen with the arrow keys", async () => {
    const { user } = await renderCard(backendWith().backend);
    await screen.findByRole("img", { name: /^能力图/ });
    screen.getByRole("radio", { name: "全部，46 局" }).focus();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: "法师，21 局" })).toHaveFocus();
    expect(screen.getByRole("radio", { name: "法师，21 局" })).toBeChecked();
    await user.keyboard("{ArrowRight}{ArrowRight}");
    // 战士 and 坦克 have games; 射手 and 刺客 none, so the next is 辅助.
    expect(screen.getByRole("radio", { name: "坦克，6 局" })).toHaveFocus();
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: "辅助，18 局" })).toHaveFocus();
    // Both groups are named for a screen reader.
    expect(screen.getByRole("radiogroup", { name: "模式" })).toBeInTheDocument();
    expect(screen.getByRole("radiogroup", { name: "职责" })).toBeInTheDocument();
    screen.getByRole("radio", { name: "海克斯大乱斗" }).focus();
    await user.keyboard("{ArrowLeft}");
    expect(screen.getByRole("radio", { name: "大乱斗" })).toHaveFocus();
    expect(await screen.findByText("我 · 全部 24 局")).toBeInTheDocument();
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
    expect(await screen.findByText("他 · 全部 46 局")).toBeInTheDocument();
    expect(screen.getByRole("table", { name: "每分钟数据：他和样本平均" })).toBeInTheDocument();
  });

  it("says when its sample is the placeholder, and marks figures better or worse", async () => {
    const view = demoAbility("demo-me", "hextech", null);
    const placeholder: AbilityView = {
      ...view,
      sample: view.sample && { ...view.sample, placeholder: true, platform: "" },
      axes: view.axes.map((axis) =>
        axis.key === "damage"
          ? { ...axis, perMinute: 1_120, averagePerMinute: 1_240 }
          : axis.key === "survival"
            ? { ...axis, perMinute: 0.39, averagePerMinute: 0.47 }
            : axis.key === "gold"
              ? { ...axis, perMinute: 980, averagePerMinute: 1_010 }
              : axis,
      ),
    };
    await renderCard(backendWith(() => Promise.resolve(placeholder)).backend);
    expect(
      await screen.findByText("这份样本是开发用的占位数据，不是真实统计。"),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/^样本平均：海克斯大乱斗 2,980 局，120 名玩家，2026-12 抽样/),
    ).toBeInTheDocument();
    const row = (name: string) =>
      screen.getByRole("rowheader", { name }).closest("tr") as HTMLElement;
    // 1,120 damage against 1,240 is worse; 0.39 deaths against 0.47 better; 980 gold against
    // 1,010 the same.
    expect(within(row("输出")).getByText("不如平均")).toBeInTheDocument();
    expect(within(row("输出")).getByText("1,120")).toBeInTheDocument();
    expect(within(row("死亡")).getByText("好于平均")).toBeInTheDocument();
    expect(within(row("金钱")).queryByText(/平均$/)).toBeNull();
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
