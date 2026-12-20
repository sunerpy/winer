// 玩家标记 on the 对局 page: the bookmark at the end of every seat but the user's (a seat whose
// identity the client hides included), the stripe of the players the alert names, the banner over
// champ select and the game, and the editor it opens.
import type {
  ChampSelectView,
  GameView,
  MarkedPlayer,
  PlayerNote,
  PlayerSummary,
  Seat,
  Snapshot,
} from "@winer/shared";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, onTestFinished, vi } from "vitest";

import { demoBackend } from "../../lib/demo";
import { zhCN } from "../../lib/i18n/zh-CN";
import { AppStore, EMPTY_SNAPSHOT, StoreContext } from "../../lib/store";
import { ShellContext } from "../../shell/navigation";
import { LivePage } from "../Live";
import { BOARD_LAYOUT_KEY, type BoardLayout } from "./boardLayout";

function summary(puuid: string, gameName: string): PlayerSummary {
  return {
    asOf: null,
    puuid,
    name: { gameName, tagLine: "1" },
    level: 30,
    iconId: 1,
    private: false,
    ranked: { solo: null, flex: null },
    recent: {
      games: 0,
      wins: 0,
      kills: 0,
      deaths: 0,
      assists: 0,
      streak: 0,
      matches: [],
      champions: [],
      score: null,
      source: null,
      family: null,
      away: 0,
    },
  };
}

const note = (tag: PlayerNote["tag"], text: string): PlayerNote => ({
  tag,
  text,
  name: null,
  updatedAt: 1,
});

function seat(puuid: string, extra: Partial<Seat> = {}): Seat {
  return {
    puuid,
    name: { gameName: puuid, tagLine: "1" },
    championId: 1,
    intent: false,
    position: null,
    spells: [4, 14],
    isSelf: false,
    premade: null,
    premadeInferred: false,
    note: null,
    autofilled: false,
    rating: null,
    stats: { state: "loading" },
    ...extra,
  };
}

/** The user, a marked ace, a teammate whose identity the client hides (no name of their own: the
 *  record's, under the puuid winer recovered) marked weak, and one unmarked. */
const MINE: Seat[] = [
  seat("me", { isSelf: true, cellId: 0 }),
  seat("ace", { note: note("ace", "中路很稳"), cellId: 1 }),
  seat("hidden", {
    name: null,
    note: note("weak", "不看小地图"),
    stats: { state: "ready", ...summary("hidden", "藏名的人") },
    cellId: 2,
  }),
  seat("plain", { cellId: 3 }),
];

function marked(puuid: string, tag: MarkedPlayer["tag"], place: number, ally = true): MarkedPlayer {
  return {
    puuid,
    name: { gameName: puuid, tagLine: "1" },
    tag,
    text: `${puuid} 的备注`,
    ally,
    place,
    championId: 1,
  };
}

function champSelect(gameId: number, marks: MarkedPlayer[]): ChampSelectView {
  return {
    gameId,
    queueId: 420,
    timer: { phase: "BAN_PICK", endsAt: 0, totalMs: 0 },
    myTeam: MINE,
    theirTeam: [seat("them-1", { puuid: null, name: null, stats: { state: "hidden" } })],
    myBans: [],
    theirBans: [],
    benchEnabled: false,
    bench: [],
    rerollsRemaining: 0,
    callout: [],
    side: "blue",
    recommendations: [],
    marked: marks,
  };
}

function game(gameId: number, marks: MarkedPlayer[]): GameView {
  return {
    gameId,
    queueId: 420,
    teams: [MINE, [seat("enemy", { note: note("toxic", "打字骂人") }), seat("other")]],
    sides: true,
    callout: [],
    allyCallout: [],
    marked: marks,
  };
}

/** The Live page over `snapshot`, the board in the layout the user last chose (`layout`; none
 *  chosen, 单排, otherwise). */
async function livePage(snapshot: Partial<Snapshot>, layout?: BoardLayout) {
  if (layout) localStorage.setItem(BOARD_LAYOUT_KEY, layout);
  onTestFinished(() => localStorage.removeItem(BOARD_LAYOUT_KEY));
  const backend = demoBackend();
  const call = vi.spyOn(backend, "call");
  const store = new AppStore(backend);
  store.settings.set(await demoBackend().call("get_settings"));
  store.live.set({
    ...EMPTY_SNAPSHOT,
    connection: { status: "connected", port: 1, platformId: "NJ100" },
    ...snapshot,
  });
  const navigate = vi.fn();
  render(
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
        <LivePage />
      </ShellContext>
    </StoreContext>,
  );
  return { store, navigate, call, user: userEvent.setup() };
}

/** A board `width` px wide, as the ResizeObserver reports it. */
function boardWidth(width: number) {
  class Observer {
    readonly #report: ResizeObserverCallback;
    constructor(report: ResizeObserverCallback) {
      this.#report = report;
    }
    observe(target: Element) {
      this.#report(
        [{ target, contentRect: { width, height: 600 } } as unknown as ResizeObserverEntry],
        this as unknown as ResizeObserver,
      );
    }
    unobserve() {}
    disconnect() {}
  }
  vi.stubGlobal("ResizeObserver", Observer);
  onTestFinished(() => {
    vi.unstubAllGlobals();
  });
}

/** The board's seat whose history button names `name`. */
const seatOf = (name: string) =>
  screen.getByRole("button", { name: `查看 ${name} 的战绩` }).closest("li") as HTMLElement;

describe("marks on the Live board", () => {
  it("offers the bookmark on every known seat but the user's, the hidden one's too, and stripes those the alert names", async () => {
    await livePage(
      {
        phase: "ChampSelect",
        champSelect: champSelect(9, [marked("ace", "ace", 2), marked("hidden", "weak", 3)]),
      },
      "pair",
    );
    // Side by side (并排对比 chosen): each seat a card.
    expect(within(seatOf("ace#1")).getByRole("button", { name: "修改对 ace#1 的标记" })).toBe(
      within(seatOf("ace#1")).getByRole("button", { name: /的标记$/ }),
    );
    expect(
      within(seatOf("藏名的人#1")).getByRole("button", { name: "修改对 藏名的人#1 的标记" }),
    ).toBeInTheDocument();
    expect(
      within(seatOf("plain#1")).getByRole("button", { name: "给 plain#1 打标记" }),
    ).toBeInTheDocument();
    expect(within(seatOf("me#1")).queryByRole("button", { name: /标记/ })).toBeNull();
    // The hidden enemy has no identity to mark.
    expect(screen.getAllByRole("button", { name: /打标记$|的标记$/ })).toHaveLength(3);
    expect(seatOf("ace#1")).toHaveAttribute("data-marked", "ace");
    expect(seatOf("藏名的人#1")).toHaveAttribute("data-marked", "weak");
    expect(seatOf("plain#1")).not.toHaveAttribute("data-marked");
  });

  it("keeps the bookmark on the narrow board's rows, beside the quick phrases", async () => {
    boardWidth(700);
    await livePage({
      phase: "ChampSelect",
      champSelect: champSelect(9, [marked("ace", "ace", 2)]),
    });
    const row = seatOf("ace#1");
    expect(within(row).getByRole("button", { name: "给 ace#1 发快捷语" })).toBeInTheDocument();
    expect(within(row).getByRole("button", { name: "修改对 ace#1 的标记" })).toBeInTheDocument();
    expect(row).toHaveAttribute("data-marked", "ace");
  });

  it("marks a player from their seat in the editor, the five marks to choose from", async () => {
    const { call, user, store } = await livePage({
      phase: "ChampSelect",
      champSelect: champSelect(9, []),
    });
    await user.click(screen.getByRole("button", { name: "给 plain#1 打标记" }));
    const tags = await screen.findByRole("radiogroup", { name: zhCN["note.tag"] });
    expect(
      within(tags)
        .getAllByRole("radio")
        .map((radio) => radio.textContent),
    ).toEqual(["无", "大神", "靠谱", "带不动", "喷子", "演员"]);
    await user.click(within(tags).getByRole("radio", { name: zhCN["note.tag.ace"] }));
    await user.click(screen.getByRole("button", { name: zhCN["note.save"] }));
    expect(call).toHaveBeenCalledWith("set_player_note", {
      puuid: "plain",
      tag: "ace",
      text: "",
      name: { gameName: "plain", tagLine: "1" },
    });
    // Every list of the marks reads them again; the editor goes.
    await waitFor(() => expect(store.marksChanged.get()).toBe(1));
    expect(screen.queryByRole("radiogroup", { name: zhCN["note.tag"] })).toBeNull();
  });
});

describe("the banner of the players you marked", () => {
  it("names them over champ select with their place, mark and note, and only that", async () => {
    const { navigate, user, store } = await livePage({
      phase: "ChampSelect",
      champSelect: champSelect(9, [
        marked("ace", "ace", 2),
        { ...marked("hidden", "weak", 3), name: { gameName: "藏名的人", tagLine: "1" } },
      ]),
    });
    const banner = screen.getByRole("region", { name: zhCN["marks.banner"] });
    expect(banner).toHaveTextContent("本局有 2 位你标记过的玩家");
    const entries = within(banner).getAllByRole("listitem");
    expect(entries.map((entry) => entry.textContent)).toEqual([
      "2 楼ace#1大神ace 的备注",
      "3 楼藏名的人#1带不动hidden 的备注",
    ]);
    // It says what the user wrote, never what to do.
    expect(banner.textContent).not.toMatch(/建议|小心|秒退/);

    await user.click(within(banner).getByRole("button", { name: /管理/ }));
    expect(navigate).toHaveBeenCalledWith({ page: "marks" });
    await user.click(within(banner).getByRole("button", { name: zhCN["marks.banner.close"] }));
    expect(screen.queryByRole("region", { name: zhCN["marks.banner"] })).toBeNull();
    expect(store.marksBannerClosed.get()).toBe(9);
    // The next game has its own.
    act(() => {
      store.live.set({
        ...store.live.get(),
        champSelect: champSelect(10, [marked("ace", "ace", 2)]),
      });
    });
    expect(screen.getByRole("region", { name: zhCN["marks.banner"] })).toHaveTextContent(
      "本局有 1 位你标记过的玩家",
    );
  });

  it("names the enemies too in the game once their switch has put them in, and stripes them", async () => {
    const { user } = await livePage({
      phase: "InProgress",
      game: game(9, [marked("ace", "ace", 2), marked("enemy", "toxic", 1, false)]),
    });
    const banner = screen.getByRole("region", { name: zhCN["marks.banner"] });
    expect(banner).toHaveTextContent("本局有 2 位你标记过的玩家：队友 1 · 对面 1");
    expect(banner).toHaveTextContent("对面 1 楼enemy#1喷子");
    // 单排: the enemies behind the board's team switch.
    await user.click(
      within(screen.getByRole("radiogroup", { name: zhCN["live.board"] })).getByRole("radio", {
        name: /^敌方/,
      }),
    );
    expect(seatOf("enemy#1")).toHaveAttribute("data-marked", "toxic");
    // Every known player of the game can be marked, the enemies included.
    expect(
      within(seatOf("other#1")).getByRole("button", { name: "给 other#1 打标记" }),
    ).toBeInTheDocument();
  });

  it("shows nothing while the alert names no one: a mark of the enemies with their switch off keeps its badge only", async () => {
    await livePage({ phase: "InProgress", game: game(9, []) }, "pair");
    expect(screen.queryByRole("region", { name: zhCN["marks.banner"] })).toBeNull();
    expect(seatOf("enemy#1")).not.toHaveAttribute("data-marked");
    expect(within(seatOf("enemy#1")).getByText(zhCN["note.tag.toxic"])).toBeInTheDocument();
  });
});
