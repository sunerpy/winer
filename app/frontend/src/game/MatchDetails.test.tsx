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
