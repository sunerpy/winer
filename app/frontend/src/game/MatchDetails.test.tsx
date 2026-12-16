// The match details panel shown above the game while its shortcut is held: both teams, the rows
// of the 对局 page without the games' tiles, and nothing to press.
import { render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { App } from "../App";
import { demoBackend, demoGame } from "../lib/demo";
import { zhCN } from "../lib/i18n/zh-CN";
import { AppStore, EMPTY_SNAPSHOT, StoreContext } from "../lib/store";
import { MatchDetails } from "./MatchDetails";

async function panel(game: ReturnType<typeof demoGame> | null) {
  const store = new AppStore(demoBackend());
  await store.start();
  store.live.set({
    ...EMPTY_SNAPSHOT,
    rev: 99,
    connection: { status: "connected", port: 1, platformId: "HN10" },
    phase: game ? "InProgress" : "None",
    game,
  });
  render(
    <StoreContext value={store}>
      <MatchDetails />
    </StoreContext>,
  );
  return store;
}

describe("match details", () => {
  it("gives WeGame's record of each champion a column of its own", async () => {
    const game = demoGame();
    const [first, second, ...rest] = game.teams[1] ?? [];
    if (!first || !second) throw new Error("the demo game has an enemy team");
    game.teams[1] = [
      {
        ...first,
        career: { state: "found", total: 234, wins: 120, seasonTotal: null, seasonWins: null },
      },
      { ...second, career: { state: "overBudget" } },
      ...rest,
    ];
    await panel(game);
    const theirs = screen.getByRole("region", { name: "敌方 · 红色方" });
    const [row, other] = within(theirs).getAllByRole("listitem");
    const column = within(row as HTMLElement).getByText("WeGame 生涯").parentElement as HTMLElement;
    expect(column).toHaveTextContent("WeGame 生涯234 场51%");
    expect(column).toHaveAttribute("title", "WeGame 生涯（不含大乱斗）：234 场 120 胜");
    const none = within(other as HTMLElement).getByText("WeGame 生涯").parentElement as HTMLElement;
    expect(none).toHaveTextContent("WeGame 生涯—");
    expect(none).toHaveAttribute("title", "WeGame 生涯：本局查询已达上限");
    expect(
      within(theirs).getAllByText("WeGame 生涯"),
      "only where the source has something to say",
    ).toHaveLength(2);
  });

  it("lists both teams side by side, blue first, with the 对局 page's rows and nothing to press", async () => {
    await panel(demoGame());
    const main = screen.getByRole("main", { name: zhCN["details.title"] });
    const mine = within(main).getByRole("region", { name: "我方 · 蓝色方" });
    const theirs = within(main).getByRole("region", { name: "敌方 · 红色方" });
    expect(within(mine).getAllByRole("listitem")).toHaveLength(5);
    expect(within(theirs).getAllByRole("listitem")).toHaveLength(5);
    expect(
      mine.compareDocumentPosition(theirs) & Node.DOCUMENT_POSITION_FOLLOWING,
      "blue on the left, as the game's own scoreboard",
    ).toBeTruthy();

    // The enemy's rows say what the 对局 page says: name, the champion's games, the mode.
    expect(within(theirs).getByText("红方打野#20001")).toBeInTheDocument();
    expect(within(theirs).getAllByText(/^其中/u).length).toBeGreaterThan(0);
    expect(within(main).getByRole("heading", { level: 1 })).toHaveTextContent(/\S/u);
    expect(
      within(main).getByText(zhCN["live.scope.rift"]),
      "the mode, said once",
    ).toBeInTheDocument();
    const self = within(mine)
      .getAllByRole("listitem")
      .find((row) => row.dataset.self === "true");
    expect(self, "the user's own row is marked").toBeDefined();

    // The window takes no click: nothing in it is a control, and no quip crowds the rows.
    expect(within(main).queryAllByRole("button")).toHaveLength(0);
    expect(within(main).queryAllByRole("link")).toHaveLength(0);
    expect(
      within(mine).queryByText(/对面五个人准备举报代练/u),
      "the demo's first seat has a quip; the panel leaves it out",
    ).toBeNull();
  });

  it("stripes the players the alert names and counts them at its head, the enemies once their switch has them", async () => {
    const game = demoGame();
    const [ally] = (game.teams[0] ?? []).filter((seat) => !seat.isSelf);
    const [enemy, noted] = game.teams[1] ?? [];
    if (!ally?.puuid || !enemy?.puuid || !noted) throw new Error("the demo game has two teams");
    noted.note = { tag: null, text: "只写了字", name: null, updatedAt: 1 };
    const named = (puuid: string, tag: "ace" | "toxic", ally: boolean) => ({
      puuid,
      name: null,
      tag,
      text: "",
      ally,
      place: 1,
      championId: 0,
    });
    game.marked = [named(ally.puuid, "ace", true), named(enemy.puuid, "toxic", false)];
    await panel(game);
    const main = screen.getByRole("main", { name: zhCN["details.title"] });
    expect(main.querySelector("[data-marks-count]")).toHaveTextContent("你标记过：队友 1 · 对面 1");
    const rows = [...main.querySelectorAll<HTMLElement>("li[data-marked]")];
    expect(rows.map((row) => row.dataset.marked)).toEqual(["ace", "toxic"]);
    // A note of text alone keeps its badge only: no stripe, not counted.
    expect(within(main).getByText(zhCN["note.chip"]).closest("li")).not.toHaveAttribute(
      "data-marked",
    );
    // Nothing to press: a mark is shown here, never made.
    expect(within(main).queryByRole("button")).toBeNull();
  });

  it("counts only the team where the enemies' switch is off", async () => {
    const game = demoGame();
    const [ally] = (game.teams[0] ?? []).filter((seat) => !seat.isSelf);
    if (!ally?.puuid) throw new Error("the demo game has a team");
    game.marked = [
      { puuid: ally.puuid, name: null, tag: "weak", text: "", ally: true, place: 2, championId: 0 },
    ];
    await panel(game);
    expect(document.querySelector("[data-marks-count]")).toHaveTextContent("你标记过：队友 1");
    expect(document.querySelector("[data-marks-count]")).not.toHaveTextContent("对面");
  });

  it("waits for a game", async () => {
    await panel(null);
    expect(screen.getByText(zhCN["details.waiting"])).toBeInTheDocument();
    expect(screen.queryAllByRole("listitem")).toHaveLength(0);
  });

  it("is the whole page of its own window: no navigation, no title bar", async () => {
    render(<App backend={demoBackend({ inGame: true })} view="details" />);
    expect(await screen.findByRole("main", { name: zhCN["details.title"] })).toBeInTheDocument();
    expect(await screen.findByRole("region", { name: "敌方 · 红色方" })).toBeInTheDocument();
    expect(screen.queryByRole("navigation")).toBeNull();
    expect(screen.queryByRole("button", { name: zhCN["window.close"] })).toBeNull();
  });
});
