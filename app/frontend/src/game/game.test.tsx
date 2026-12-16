import type { MatchDetail, ModeFamily, PlayerLine, RecentMatch, Seat } from "@winer/shared";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { demoBackend } from "../lib/demo";
import { AppStore, StoreContext, catalogOf } from "../lib/store";
import { MatchDetailView, standouts } from "./MatchDetailView";
import { MatchRow } from "./MatchRow";
import { type Translate, translate } from "../lib/i18n";
import { TeamBoard } from "./TeamBoard";
import { formFamily, formScope } from "./stats";

function line(
  name: string,
  score: number | null,
  award: PlayerLine["award"],
  damage: number,
  damageShare: number,
): PlayerLine {
  return {
    puuid: name,
    name: { gameName: name, tagLine: "1" },
    iconId: 1,
    championId: 1,
    championLevel: 18,
    position: null,
    role: null,
    spells: [4, 14],
    items: [0, 0, 0, 0, 0, 0, 0],
    augments: [],
    keystone: 0,
    subStyle: 0,
    kills: 10,
    deaths: 2,
    assists: 8,
    cs: 50,
    gold: 12_000,
    damage,
    damageTaken: 20_000,
    healing: 0,
    healingOnTeammates: null,
    healsOnTeammates: null,
    shieldsOnTeammates: null,
    vision: 0,
    largestMultiKill: 2,
    win: award === "mvp",
    remake: false,
    placement: null,
    damageShare,
    killParticipation: 0.6,
    score,
    grade: null,
    award,
    feats: [],
  };
}

const DETAIL: MatchDetail = {
  gameId: 7,
  queueId: 2400,
  gameMode: "KIWI",
  gameVersion: "16.19.821.7343",
  startedAt: 0,
  duration: 1433,
  teams: [
    {
      teamId: 100,
      win: true,
      bans: [],
      kills: 30,
      gold: 60_000,
      towers: 3,
      dragons: 0,
      barons: 0,
      players: [line("ann", 8.6, "mvp", 45_000, 0.31), line("bo", 6.1, null, 20_000, 0.14)],
    },
    {
      teamId: 200,
      win: false,
      bans: [],
      kills: 20,
      gold: 50_000,
      towers: 1,
      dragons: 0,
      barons: 0,
      players: [line("cy", 7.2, "svp", 30_000, 0.4)],
    },
  ],
};

describe("MatchDetailView", () => {
  it("marks another player from their line: the mark after the name, the stripe, never the user", async () => {
    const backend = demoBackend();
    await backend.call("set_player_note", {
      puuid: "bo",
      tag: "ace",
      text: "中路很稳",
      name: { gameName: "bo", tagLine: "1" },
    });
    const store = new AppStore(backend);
    store.live.set({
      ...store.live.get(),
      me: { puuid: "ann", name: null, level: 1, iconId: 1, ranked: { solo: null, flex: null } },
    });
    const user = userEvent.setup();
    render(
      <StoreContext value={store}>
        <MatchDetailView detail={DETAIL} highlight="cy" />
      </StoreContext>,
    );
    const row = (name: string) => screen.getByTitle(`${name}#1`).closest("li") as HTMLElement;
    const marked = await within(row("bo")).findByRole("button", { name: "修改对 bo#1 的标记" });
    expect(marked).toHaveTextContent("大神");
    expect(row("bo")).toHaveAttribute("data-marked", "ace");
    expect(within(row("ann")).queryByRole("button", { name: /标记/ }), "the user").toBeNull();
    // The player whose history this is can be marked too, their line keeping its own highlight.
    const bookmark = within(row("cy")).getByRole("button", { name: "给 cy#1 打标记" });
    expect(row("cy")).not.toHaveAttribute("data-marked");
    await user.click(bookmark);
    const tags = await screen.findByRole("radiogroup", { name: "标记" });
    await user.click(within(tags).getByRole("radio", { name: "喷子" }));
    await user.click(screen.getByRole("button", { name: "保存" }));
    expect(
      await within(row("cy")).findByRole("button", { name: "修改对 cy#1 的标记" }),
    ).toHaveTextContent("喷子");
    cleanup();
  });

  it("knows the user with no client by the account the history shows", async () => {
    const store = new AppStore(demoBackend());
    store.live.set({ ...store.live.get(), me: null });
    store.history.adopt("ann");
    render(
      <StoreContext value={store}>
        <MatchDetailView detail={DETAIL} highlight="ann" />
      </StoreContext>,
    );
    const row = (name: string) => screen.getByTitle(`${name}#1`).closest("li") as HTMLElement;
    expect(await within(row("bo")).findByRole("button", { name: "给 bo#1 打标记" })).toBeVisible();
    expect(within(row("ann")).queryByRole("button", { name: /标记/ }), "the user").toBeNull();
    cleanup();
  });

  it("shows each line's score, the MVP and SVP, and the damage share", () => {
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={DETAIL} highlight="bo" />
      </StoreContext>,
    );
    // A line by its Riot ID, the name's tooltip: the tag is drawn apart from the name.
    const row = (name: string) => screen.getByTitle(`${name}#1`).closest("li") as HTMLElement;
    expect(within(row("ann")).getByText("MVP")).toBeInTheDocument();
    expect(within(row("ann")).getByText("8.6")).toBeInTheDocument();
    expect(within(row("ann")).getByText("31%")).toBeInTheDocument();
    expect(within(row("cy")).getByText("SVP")).toBeInTheDocument();
    expect(within(row("bo")).queryByText(/MVP|SVP/)).toBeNull();
    expect(screen.getAllByText("60%")).toHaveLength(3);
    expect(screen.queryByText(/小龙|男爵/), "no dragons or barons on this map").toBeNull();
  });

  it("names each line's role in the game as a chip leading its second row", () => {
    const roled: MatchDetail = {
      ...DETAIL,
      teams: DETAIL.teams.map((team) => ({
        ...team,
        players: team.players.map((player) => ({
          ...player,
          role: player.puuid === "ann" ? ("tank" as const) : player.puuid === "cy" ? "mage" : null,
        })),
      })),
    };
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={roled} highlight="bo" />
      </StoreContext>,
    );
    const row = (name: string) => screen.getByTitle(`${name}#1`).closest("li") as HTMLElement;
    expect(within(row("ann")).getByText("坦克")).toHaveAttribute("title", "本局职责：坦克");
    expect(within(row("cy")).getByText("法师")).toBeInTheDocument();
    // A champion the catalog names no role for has no chip.
    expect(within(row("bo")).queryByTitle(/^本局职责/)).toBeNull();
    // On a history row too, after the time.
    cleanup();
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchRow
          now={0}
          game={{
            gameId: 1,
            queueId: 2400,
            gameMode: "KIWI",
            startedAt: 0,
            duration: 1433,
            line: { ...line("ann", 8.6, null, 45_000, 0.31), role: "support" },
            kind: "matched",
          }}
        />
      </StoreContext>,
    );
    expect(screen.getByText("辅助")).toHaveAttribute("title", "本局职责：辅助");
  });

  it("picks out the game's best values, and nothing everyone ties on", () => {
    expect(standouts(DETAIL), "only damage and score differ").toEqual({
      damage: 45_000,
      score: 8.6,
    });
    const varied: MatchDetail = {
      ...DETAIL,
      teams: [
        {
          ...DETAIL.teams[0]!,
          players: [
            { ...line("ann", 8.6, "mvp", 45_000, 0.31), deaths: 1, gold: 15_000 },
            { ...line("bo", 6.1, null, 20_000, 0.14), damageTaken: 31_000 },
          ],
        },
        DETAIL.teams[1]!,
      ],
    };
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={varied} />
      </StoreContext>,
    );
    // A line by its Riot ID, the name's tooltip: the tag is drawn apart from the name.
    const row = (name: string) => screen.getByTitle(`${name}#1`).closest("li") as HTMLElement;
    const picked = (name: string) =>
      [...row(name).querySelectorAll("[title^='全场']")].map((element) =>
        element.getAttribute("title"),
      );
    expect(picked("ann")).toEqual(["全场死亡最少", "全场评分最高", "全场伤害最高", "全场经济最高"]);
    expect(picked("bo")).toEqual(["全场承伤最高"]);
    expect(picked("cy")).toEqual([]);

    const remake: MatchDetail = {
      ...varied,
      teams: varied.teams.map((team) => ({
        ...team,
        players: team.players.map((player) => ({ ...player, remake: true })),
      })),
    };
    expect(standouts(remake), "a remake picks out nobody").toEqual({});
  });

  it("grades each score and, while titles are on, names what each line earned", () => {
    const graded: MatchDetail = {
      ...DETAIL,
      teams: [
        {
          ...DETAIL.teams[0]!,
          players: DETAIL.teams[0]!.players.map((player, index) => ({
            ...player,
            grade: index === 0 ? 1 : 3,
          })),
        },
        DETAIL.teams[1]!,
      ],
    };
    const { rerender } = render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={graded} />
      </StoreContext>,
    );
    // A line by its Riot ID, the name's tooltip: the tag is drawn apart from the name.
    const row = (name: string) => screen.getByTitle(`${name}#1`).closest("li") as HTMLElement;
    expect(within(row("ann")).getByTitle("单局评级 S · 人形防御塔")).toHaveTextContent("S");
    expect(within(row("bo")).getByTitle("单局评级 B · 有用之人")).toBeInTheDocument();
    expect(within(row("cy")).queryByTitle(/^单局评级/), "no grade, no letter").toBeNull();
    expect(screen.queryByText("人肉防御塔"), "titles are off").toBeNull();

    rerender(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={graded} titles />
      </StoreContext>,
    );
    // Both of the winners took half their team's damage; only one of them dealt much.
    expect(within(row("ann")).getByText("人肉防御塔")).toBeInTheDocument();
    expect(within(row("bo")).getByText("峡谷保K大师").closest("[title]")).toHaveAttribute(
      "title",
      "KDA 5 以上，伤害占比却不到一成五。",
    );
    expect(within(row("cy")).queryByText(/大师|防御塔/), "a team of one earns nothing").toBeNull();
  });

  it("shows each line's healing as the client counts it, with what went to teammates under it", () => {
    const healed: MatchDetail = {
      ...DETAIL,
      teams: [
        {
          ...DETAIL.teams[0]!,
          players: [
            {
              ...line("ann", 8.6, "mvp", 45_000, 0.31),
              healing: 50_332,
              healingOnTeammates: 808,
              healsOnTeammates: 808,
              shieldsOnTeammates: 0,
            },
            {
              ...line("bo", 6.1, null, 20_000, 0.14),
              healing: 60_536,
              healingOnTeammates: 85_200,
              healsOnTeammates: 50_100,
              shieldsOnTeammates: 35_100,
            },
          ],
        },
        {
          ...DETAIL.teams[1]!,
          players: [
            { ...line("cy", 7.2, "svp", 30_000, 0.4), healing: 163_277, healingOnTeammates: 0 },
          ],
        },
      ],
    };
    expect(standouts(healed).healing).toBe(163_277);
    const { rerender } = render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={healed} />
      </StoreContext>,
    );
    // A line by its Riot ID, the name's tooltip: the tag is drawn apart from the name.
    const row = (name: string) => screen.getByTitle(`${name}#1`).closest("li") as HTMLElement;
    // The most healing is the champion's own healing too, as in the client.
    expect(within(row("cy")).getByTitle("全场治疗最多")).toHaveTextContent("163k");
    expect(within(row("bo")).getByText("61k")).toBeInTheDocument();
    // More for teammates than the healing above it: the shields, which the client's healing leaves
    // out. The tooltip says both parts.
    expect(
      within(row("bo")).getByTitle(
        "为队友治疗 50,100、提供护盾 35,100，共 85,200（上面的治疗量不含护盾）；辅助的单局评分计这一项",
      ),
    ).toHaveTextContent("85k");
    expect(within(row("ann")).getByTitle(/^为队友治疗 808、提供护盾 0，共 808/)).toHaveTextContent(
      "808",
    );
    // The header and the score's hint say the same words, but without a number after them.
    const teammates = /^为队友治疗 \d/;
    expect(within(row("cy")).queryByTitle(teammates), "nothing for teammates, no line").toBeNull();
    expect(screen.getAllByText("治疗")[0]).toHaveAttribute(
      "title",
      "治疗量，和客户端里看到的一致，含英雄自己的回复，不含护盾。下方小字是为队友治疗和提供护盾的合计，所以可能比治疗量还大，只有战绩服务器的数据里有；单局评分只给辅助计这一项，和这个英雄当辅助时平常的量比，多了加分，少了减分。",
    );

    // The client's own copy of a game has the healing but nothing on teammates.
    rerender(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={DETAIL} />
      </StoreContext>,
    );
    expect(within(row("ann")).queryByText("—"), "healing is always a number").toBeNull();
    expect(screen.queryByTitle(teammates)).toBeNull();
    expect(standouts(DETAIL).healing, "everyone healed nothing").toBeUndefined();
  });

  it("counts dragons and barons for both sides once either took one", () => {
    const rift: MatchDetail = {
      ...DETAIL,
      teams: [{ ...DETAIL.teams[0]!, dragons: 2 }, DETAIL.teams[1]!],
    };
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={rift} />
      </StoreContext>,
    );
    // Both sides' totals are tug bars over the teams: ours on the left of each stat's name,
    // theirs on the right, and both said in words to a screen reader.
    const sides = screen.getByRole("region", { name: "双方对比" });
    const metric = (name: string) => within(sides).getByText(name).parentElement?.textContent;
    expect(metric("击杀")).toBe("30击杀20");
    expect(metric("经济")).toBe("60k经济50k");
    expect(metric("推塔")).toBe("3推塔1");
    expect(metric("小龙")).toBe("2小龙0");
    expect(metric("男爵")).toBe("0男爵0");
    expect(within(sides).getByText("小龙：我方 2，对方 0")).toBeInTheDocument();
    expect(within(sides).getAllByText("小龙"), "one bar a stat").toHaveLength(1);
    for (const head of screen.getAllByRole("banner"))
      expect(
        within(head).queryByText(/小龙|男爵/),
        "the teams' heads do not say it again",
      ).toBeNull();
  });

  it("puts the player's side first under its side's name, and both sides in one bar", () => {
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={DETAIL} highlight="cy" />
      </StoreContext>,
    );
    // Each head names its side, 我方 on the player's, the result, then the team's kills and gold.
    const heads = screen.getAllByRole("banner").map((head) => head.textContent);
    expect(heads, "the red side, whose player is shown, first").toEqual([
      "红色方我方失败击杀 20 · 金币 50k",
      "蓝色方胜利击杀 30 · 金币 60k",
    ]);
    const sides = screen.getByRole("region", { name: "双方对比" });
    expect(within(sides).getByText("击杀").parentElement).toHaveTextContent(/^20击杀30$/);
    expect(within(sides).getByText("击杀：我方 20，对方 30")).toBeInTheDocument();
    expect(within(sides).getByText("我方")).toBeInTheDocument();
    expect(within(sides).getByText("对方")).toBeInTheDocument();
  });

  it("keeps an Arena game's squads under their own heads, with no sides", () => {
    const squad = (
      teamId: number,
      win: boolean,
      names: string[],
    ): MatchDetail["teams"][number] => ({
      teamId,
      win,
      bans: [],
      kills: 9,
      gold: 21_000,
      towers: 0,
      dragons: 0,
      barons: 0,
      players: names.map((name) => ({ ...line(name, 6, null, 20_000, 0.5), placement: teamId })),
    });
    const arena: MatchDetail = {
      ...DETAIL,
      queueId: 1700,
      gameMode: "CHERRY",
      teams: [
        squad(1, true, ["ann", "bo"]),
        squad(2, false, ["cy", "di"]),
        squad(3, false, ["ed", "fu"]),
      ],
    };
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={arena} highlight="cy" />
      </StoreContext>,
    );
    expect(screen.queryByRole("region", { name: "双方对比" })).toBeNull();
    expect(screen.queryByText(/蓝色方|红色方/), "no red or blue side in Arena").toBeNull();
    const heads = screen.getAllByRole("banner").map((head) => head.textContent);
    expect(heads).toHaveLength(3);
    expect(heads[0], "the player's squad first, its result and totals").toMatch(
      /^失败击杀 9 · 金币 21k · 推塔 0$/,
    );
    // Even two squads of a CHERRY game are squads, not sides.
    cleanup();
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView
          detail={{ ...arena, teams: [squad(100, true, ["ann"]), squad(200, false, ["bo"])] }}
        />
      </StoreContext>,
    );
    expect(screen.queryByRole("region", { name: "双方对比" })).toBeNull();
    expect(screen.queryByText(/蓝色方|红色方/)).toBeNull();
  });

  it("shows a tag only where the whole line fits, judged by the widest its glyphs are drawn", () => {
    // Drawn widths: the name at 13px from the bundled Instrument Sans's advances, kerning left out
    // (M .906, O .786, N .736, W 1.089, A .728, L .588, K .692, E .638, R .656), a full-width
    // glyph an em in Microsoft YaHei; the tag at 11px in JetBrains Mono; MVP's chip 33.32px.
    const moonwalker = 129.675;
    const xiaoming = 5 * 13;
    const tag = 6 * 6.6;
    const named = (gameName: string, award: PlayerLine["award"]): PlayerLine => ({
      ...line(gameName, 6.1, award, 20_000, 0.2),
      name: { gameName, tagLine: "55821" },
    });
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView
          detail={{
            ...DETAIL,
            teams: [
              {
                ...DETAIL.teams[0]!,
                players: [named("MOONWALKERMAN", null), named("︶ㄣ灬小明", "mvp")],
              },
              DETAIL.teams[1]!,
            ],
          }}
        />
      </StoreContext>,
    );
    // jsdom lays nothing out, so the room a line waits for is read from the tag's style: its width
    // is pushed below zero, the tag hidden, while the name's column is no wider than that room.
    const tagOf = (gameName: string) =>
      within(screen.getByTitle(`${gameName}#55821`)).getByText("#55821");
    const room = (gameName: string) =>
      Number(/100cqw - (\d+)px/.exec(tagOf(gameName).style.maxWidth)?.[1] ?? Number.NaN);
    expect(room("MOONWALKERMAN"), "all of the line as drawn").toBeGreaterThanOrEqual(
      moonwalker + tag,
    );
    expect(room("MOONWALKERMAN"), "the name's 145px in the 1240 × 800 pane").toBeGreaterThanOrEqual(
      145,
    );
    expect(room("︶ㄣ灬小明"), "Bopomofo and compatibility forms are an em").toBeGreaterThanOrEqual(
      xiaoming + tag + 6 + 33.32,
    );
    // A tag cut by a face wider still ends in an ellipsis, so it never reads as a whole one.
    expect(tagOf("MOONWALKERMAN")).toHaveClass("truncate");
  });

  it("draws a grade's letter at 11px in a hexagon that holds S+ with room to spare", () => {
    const graded: MatchDetail = {
      ...DETAIL,
      teams: [
        {
          ...DETAIL.teams[0]!,
          players: DETAIL.teams[0]!.players.map((player) => ({ ...player, grade: 0 })),
        },
        DETAIL.teams[1]!,
      ],
    };
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={graded} />
      </StoreContext>,
    );
    const hex = within(screen.getByTitle("ann#1").closest("li")!).getByTitle(/^单局评级 S\+ ·/);
    expect(hex).toHaveStyle({ width: "20px", height: "22px" });
    expect(within(hex).getByText("S+")).toHaveClass("text-[11px]");
  });

  it("keeps a best 10.0 beside its hexagon inside the score's 60px, in a tighter pill", () => {
    const perfect: MatchDetail = {
      ...DETAIL,
      teams: [
        {
          ...DETAIL.teams[0]!,
          players: DETAIL.teams[0]!.players.map((player, index) =>
            index === 0 ? { ...player, score: 10, grade: 0 } : player,
          ),
        },
        DETAIL.teams[1]!,
      ],
    };
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={perfect} />
      </StoreContext>,
    );
    // 20 (hexagon) + 4 + 2 + 31.2 ("10.0" at 13px mono) + 2 = 59.2px, inside 60.
    const pill = screen.getByText("10.0").closest("span[title]")!;
    expect(pill).toHaveClass("px-0.5");
    expect(pill).not.toHaveClass("px-1");
  });
});

/** A store that knows two augments and what one of them does. */
function augmentStore(): AppStore {
  const store = new AppStore(demoBackend());
  store.catalog.set(
    catalogOf({
      champions: [],
      items: [],
      spells: [],
      perks: [],
      modeSpells: [],
      queues: [{ id: 2400, name: "海克斯大乱斗", gameMode: "KIWI", ranked: false }],
      augments: [
        { id: 1004, name: "回归基本功", icon: "", rarity: "prismatic" },
        { id: 1116, name: "闪现向前", icon: "", rarity: "gold" },
      ],
    }),
  );
  store.augmentDetails.set(new Map([[1004, "你的终极技能已被封印。"]]));
  return store;
}

describe("augments", () => {
  it("name their rarity and say what they do on the scoreboard", () => {
    const withAugments: MatchDetail = {
      ...DETAIL,
      teams: [
        {
          ...DETAIL.teams[0]!,
          players: [{ ...line("ann", 8.6, "mvp", 45_000, 0.31), augments: [1004, 1116] }],
        },
      ],
    };
    render(
      <StoreContext value={augmentStore()}>
        <MatchDetailView detail={withAugments} />
      </StoreContext>,
    );
    expect(screen.getByRole("img", { name: "回归基本功" })).toHaveAttribute(
      "title",
      "回归基本功 · 棱彩\n你的终极技能已被封印。",
    );
    expect(screen.getByRole("img", { name: "闪现向前" })).toHaveAttribute(
      "title",
      "闪现向前 · 金色",
    );
  });

  it("put a history row's award right after its result, before the queue", () => {
    const game = (award: PlayerLine["award"]) => ({
      gameId: 1,
      queueId: 2400,
      gameMode: "KIWI",
      startedAt: 0,
      duration: 1433,
      line: line("ann", 8.6, award, 45_000, 0.31),
      kind: "matched" as const,
    });
    const follows = (first: Element, then: Element) =>
      Boolean(first.compareDocumentPosition(then) & Node.DOCUMENT_POSITION_FOLLOWING);
    /** The award's chip sits on the result's line, between the result and the queue's name. */
    const afterResult = (chip: HTMLElement, result: string) => {
      const word = screen.getByText(result);
      expect(chip.parentElement, "on the result's line").toBe(word.parentElement);
      expect(follows(word, chip), "after the result").toBe(true);
      expect(follows(chip, screen.getByText("海克斯大乱斗")), "before the queue").toBe(true);
    };
    const { rerender } = render(
      <StoreContext value={augmentStore()}>
        <MatchRow game={game("mvp")} now={0} />
      </StoreContext>,
    );
    expect(screen.getByText("MVP")).toHaveAttribute("title", "MVP：胜方本局评分最高");
    afterResult(screen.getByText("MVP"), "胜利");
    rerender(
      <StoreContext value={augmentStore()}>
        <MatchRow game={game("svp")} now={0} />
      </StoreContext>,
    );
    expect(screen.getByText("SVP")).toHaveAttribute("title", "SVP：败方本局评分最高");
    afterResult(screen.getByText("SVP"), "失败");
    rerender(
      <StoreContext value={augmentStore()}>
        <MatchRow game={game(null)} now={0} />
      </StoreContext>,
    );
    expect(screen.queryByText(/^[MS]VP$/)).toBeNull();
  });

  it("say on a history row's time when its game started, to the minute, and how long it ran", () => {
    const startedAt = new Date(2026, 10, 28, 23, 24, 30).getTime();
    const row = (now: number) => (
      <StoreContext value={augmentStore()}>
        <MatchRow
          now={now}
          game={{
            gameId: 1,
            queueId: 2400,
            gameMode: "KIWI",
            startedAt,
            duration: 999,
            line: line("ann", 8.6, null, 45_000, 0.31),
            kind: "matched",
          }}
        />
      </StoreContext>
    );
    const { rerender } = render(row(startedAt + 3 * 3_600_000));
    expect(screen.getByTitle("11-28 23:24 · 16分39秒")).toHaveTextContent(
      /^3 小时前\s*·\s*16分39秒$/,
    );
    // Past a week the date, as the list beside the game has it; another year's says which.
    rerender(row(new Date(2027, 0, 2, 12).getTime()));
    expect(screen.getByTitle("2026-11-28 23:24 · 16分39秒")).toHaveTextContent(
      /^2026-11-28\s*·\s*16分39秒$/,
    );
  });

  it("name a history row's feats, the first three as chips and the rest on hover", () => {
    const game = (dense: boolean) => (
      <StoreContext value={augmentStore()}>
        <MatchRow
          dense={dense}
          now={0}
          game={{
            gameId: 1,
            queueId: 2400,
            gameMode: "KIWI",
            startedAt: 0,
            duration: 1433,
            line: {
              ...line("ann", 8.6, "mvp", 45_000, 0.31),
              feats: ["penta", "mostKills", "firstBlood", "mostGold"],
            },
            kind: "matched",
          }}
        />
      </StoreContext>
    );
    const { rerender } = render(game(false));
    const feats = screen.getByLabelText("本局成就");
    expect(within(feats).getByText("五杀")).toHaveAttribute("title", "五杀：拿下了五杀。");
    expect(within(feats).getByText("杀人最多")).toBeInTheDocument();
    expect(within(feats).getByText("一血")).toBeInTheDocument();
    expect(within(feats).getByText("+1")).toHaveAttribute("title", "金币最多");
    rerender(game(true));
    expect(within(screen.getByLabelText("本局成就")).getByText("+2")).toHaveAttribute(
      "title",
      "一血 · 金币最多",
    );
  });

  it("mark each scoreboard line's feats, a multikill by its count", () => {
    const marked: MatchDetail = {
      ...DETAIL,
      teams: [
        {
          ...DETAIL.teams[0]!,
          players: [
            { ...line("ann", 8.6, "mvp", 45_000, 0.31), feats: ["triple", "mostDamage"] },
            line("bo", 6.1, null, 20_000, 0.14),
          ],
        },
        DETAIL.teams[1]!,
      ],
    };
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={marked} />
      </StoreContext>,
    );
    // A line by its Riot ID, the name's tooltip: the tag is drawn apart from the name.
    const row = (name: string) => screen.getByTitle(`${name}#1`).closest("li") as HTMLElement;
    const triple = within(row("ann")).getByTitle("三杀：本局最多一次三杀。");
    expect(triple).toHaveTextContent("3");
    expect(within(row("ann")).getByTitle("输出最高：全场对英雄伤害最高。")).toBeInTheDocument();
    expect(within(row("bo")).queryByLabelText("本局成就"), "no feats, no marks").toBeNull();
  });

  it("take the runes' place in a history row", () => {
    const game = {
      gameId: 1,
      queueId: 2400,
      gameMode: "KIWI",
      startedAt: 0,
      duration: 1433,
      line: { ...line("ann", null, null, 1, 0), augments: [1004] },
      kind: "matched" as const,
    };
    render(
      <StoreContext value={augmentStore()}>
        <MatchRow game={game} now={0} />
      </StoreContext>,
    );
    expect(screen.getByRole("img", { name: "回归基本功" })).toBeInTheDocument();
  });
});

/** A seat whose player has `matches` as their latest games. */
function rated(puuid: string, matches: RecentMatch[], isSelf = false): Seat {
  return {
    puuid,
    name: { gameName: puuid, tagLine: "1" },
    championId: 1,
    intent: false,
    position: null,
    spells: [4, 14],
    isSelf,
    premade: null,
    premadeInferred: false,
    note: null,
    autofilled: false,
    rating: null,
    stats: {
      state: "ready",
      asOf: null,
      puuid,
      name: { gameName: puuid, tagLine: "1" },
      level: 30,
      iconId: 1,
      private: false,
      ranked: { solo: null, flex: null },
      recent: {
        games: matches.length,
        wins: matches.filter((game) => game.win).length,
        kills: 5,
        deaths: 2,
        assists: 7,
        streak: 0,
        matches,
        champions: [],
        score: null,
        source: null,
        family: null,
        away: 0,
      },
    },
  };
}

function played(gameId: number, queueId: number, win: boolean, remake = false): RecentMatch {
  return {
    gameId,
    queueId,
    championId: 1,
    win,
    remake,
    kills: 8,
    deaths: 2,
    assists: 10,
    startedAt: Date.now() - gameId * 3_600_000,
    score: null,
    away: false,
  };
}

describe("TeamBoard", () => {
  it("lines each player's form up with their latest games and opens their history", async () => {
    const store = new AppStore(demoBackend());
    store.catalog.set(
      catalogOf({
        champions: [],
        items: [],
        spells: [],
        perks: [],
        modeSpells: [],
        augments: [],
        queues: [
          { id: 2400, name: "海克斯大乱斗", gameMode: "KIWI", ranked: false },
          { id: 420, name: "单双排", gameMode: "CLASSIC", ranked: true },
        ],
      }),
    );
    const onPlayer = vi.fn();
    const hidden: Seat = { ...rated("x", []), puuid: null, name: null, stats: { state: "hidden" } };
    render(
      <StoreContext value={store}>
        <TeamBoard
          seats={[
            rated(
              "ann",
              [played(1, 2400, true), played(2, 420, false), played(3, 2400, false, true)],
              true,
            ),
            hidden,
          ]}
          onPlayer={onPlayer}
        />
      </StoreContext>,
    );
    const tiles = within(screen.getByRole("list", { name: "最近对局" })).getAllByRole("listitem");
    expect(tiles.map((tile) => tile.textContent)).toEqual([
      "8/2/10海克斯",
      "8/2/10排位",
      "8/2/10海克斯",
    ]);
    expect(tiles.map((tile) => /bg-(win|loss)-soft|bg-inset/.exec(tile.className)?.[0])).toEqual([
      "bg-win-soft",
      "bg-loss-soft",
      "bg-inset",
    ]);
    expect(tiles[0]).toHaveAttribute(
      "title",
      expect.stringMatching(/^海克斯大乱斗 · 胜利 · 8\/2\/10 \(9\.0\) · /),
    );
    expect(screen.getByText("隐藏的玩家")).toBeInTheDocument();
    expect(screen.getAllByRole("button"), "a hidden player has no history to open").toHaveLength(1);

    await userEvent.click(screen.getByRole("button", { name: "查看 ann#1 的战绩" }));
    expect(onPlayer).toHaveBeenCalledWith("ann");
  });

  it("shows a seat's grade letter, roast title and quip with its tier", () => {
    const seat: Seat = {
      ...rated("ann", [played(1, 2400, true)]),
      rating: {
        score: 7.8,
        tier: 0,
        tiers: 8,
        label: "峡谷通天代",
        grade: 0,
        title: "版本答案",
        quip: "对面五个人举报代练的水平",
      },
    };
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <TeamBoard seats={[seat, { ...seat, puuid: "bo", rating: null }]} onPlayer={vi.fn()} />
      </StoreContext>,
    );
    const tier = screen.getByTitle("评分 7.8");
    expect(tier).toHaveTextContent("S+峡谷通天代");
    expect(screen.getByText("版本答案")).toBeInTheDocument();
    expect(screen.getByText("“对面五个人举报代练的水平”")).toBeInTheDocument();
    expect(screen.getAllByText(/峡谷通天代/), "an unrated seat shows none of it").toHaveLength(1);
  });
});

/** `seat` with its recent form read within `family`, as the core reads it in a game of that kind. */
function readWithin(seat: Seat, family: ModeFamily | null): Seat {
  if (seat.stats.state !== "ready") return seat;
  return { ...seat, stats: { ...seat.stats, recent: { ...seat.stats.recent, family } } };
}

describe("the team board's picks, mastery and ranked records", () => {
  const store = () => {
    const store = new AppStore(demoBackend());
    store.catalog.set(
      catalogOf({
        champions: [{ id: 1, name: "黑暗之女", shortName: "安妮", alias: "Annie", icon: "" }],
        items: [],
        spells: [],
        perks: [],
        modeSpells: [],
        augments: [],
        queues: [{ id: 900, name: "无限乱斗 ", gameMode: "URF", ranked: false }],
      }),
    );
    return store;
  };
  const games = [played(1, 440, true), played(2, 440, true), played(3, 440, false)];

  it("shows the champion's games and mastery and the queue's record with that queue's rank", () => {
    const base = readWithin(rated("ann", games), "rift");
    const ann: Seat = {
      ...base,
      stats:
        base.stats.state === "ready"
          ? {
              ...base.stats,
              ranked: {
                solo: { tier: "DIAMOND", division: "II", lp: 56, wins: 120, losses: 110 },
                flex: { tier: "SILVER", division: "I", lp: 10, wins: 30, losses: 20 },
              },
            }
          : base.stats,
      pick: {
        championId: 1,
        games: 2,
        wins: 2,
        window: 3,
        mastery: { level: 24, points: 265_400, lastPlayed: Date.now() - 2 * 86_400_000 },
      },
      rankedRecord: {
        queue: "flex",
        rank: { tier: "SILVER", division: "I", lp: 10, wins: 30, losses: 20 },
      },
    };
    // Diamond in Solo/Duo, unranked in Flex: a Flex game says unranked.
    const bo: Seat = {
      ...ann,
      puuid: "bo",
      name: { gameName: "bo", tagLine: "1" },
      pick: undefined,
      rankedRecord: { queue: "flex", rank: null },
    };
    render(
      <StoreContext value={store()}>
        <TeamBoard seats={[ann, bo]} onPlayer={vi.fn()} queueId={440} />
      </StoreContext>,
    );
    const row = (name: string) =>
      within(
        screen.getByRole("button", { name: `查看 ${name}#1 的战绩` }).closest("li") as HTMLElement,
      );
    const mine = row("ann");
    expect(mine.getByText("近 3 场").parentElement).toHaveAttribute(
      "title",
      "近 3 场：只算召唤师峡谷（排位、匹配、快速模式），不含自定义、人机和重开局",
    );
    expect(mine.getByText("白银 I"), "the Flex game's own rank").toBeInTheDocument();
    expect(mine.queryByText("10 LP"), "the record takes the LP's place").toBeNull();
    expect(mine.getByText("50 场").parentElement).toHaveAttribute(
      "title",
      "灵活组排的胜负场次，来自客户端的段位数据，和近期战绩不是一回事。",
    );
    const pick = mine.getByText("其中安妮 2 场").parentElement;
    expect(pick).toHaveAttribute("title", "近期战绩的 3 场里用安妮打了 2 场：2 胜 0 负");
    expect(pick, "two games say little: their count, without a rate").toHaveTextContent(
      /^其中安妮 2 场$/,
    );
    expect(mine.getByText("熟练度 24级 26.5万")).toHaveAttribute(
      "title",
      "24 级，265,400 点，2 天前用过",
    );
    const theirs = row("bo");
    expect(
      theirs.getByText("未定级"),
      "unranked in Flex, whatever the Solo/Duo rank",
    ).toBeInTheDocument();
    expect(screen.queryByText(/钻石/)).toBeNull();
    expect(theirs.queryByText(/场 \d+%|^\d+ 场$/), "no Flex games, no record").toBeNull();
  });

  it("puts WeGame's record of the champion before its recent games, and why there is none", () => {
    const base = readWithin(rated("ann", games), "rift");
    const pick = { championId: 1, games: 2, wins: 2, window: 3, mastery: null };
    const seats: Seat[] = [
      {
        ...base,
        pick,
        career: {
          state: "found",
          total: 3000,
          wins: 1350,
          seasonTotal: null,
          seasonWins: null,
        },
      },
      {
        ...base,
        puuid: "bo",
        name: { gameName: "bo", tagLine: "1" },
        pick,
        career: { state: "hidden" },
      },
      {
        ...base,
        puuid: "cy",
        name: { gameName: "cy", tagLine: "1" },
        pick,
        career: { state: "found", total: 3, wins: 3, seasonTotal: 9, seasonWins: 4 },
      },
      { ...base, puuid: "di", name: { gameName: "di", tagLine: "1" }, pick },
      {
        ...base,
        puuid: "ed",
        name: { gameName: "ed", tagLine: "1" },
        pick,
        career: { state: "expired" },
      },
    ];
    render(
      <StoreContext value={store()}>
        <TeamBoard seats={seats} onPlayer={vi.fn()} queueId={420} />
      </StoreContext>,
    );
    const row = (name: string) =>
      within(
        screen.getByRole("button", { name: `查看 ${name}#1 的战绩` }).closest("li") as HTMLElement,
      );
    const career = row("ann").getByText("WeGame 生涯 3000 场").parentElement as HTMLElement;
    expect(career).toHaveAttribute("title", "WeGame 生涯（不含大乱斗）：3000 场 1350 胜");
    expect(within(career).getByText("45%")).toBeInTheDocument();
    expect(
      career.compareDocumentPosition(row("ann").getByText("其中安妮 2 场")) &
        Node.DOCUMENT_POSITION_FOLLOWING,
      "before the champion's recent games",
    ).toBeTruthy();
    expect(row("bo").getByText("WeGame 生涯 —")).toHaveAttribute(
      "title",
      "WeGame 生涯：对方隐藏了战绩",
    );
    const few = row("cy").getByText("WeGame 生涯 3 场").parentElement as HTMLElement;
    expect(few, "three games say little: their count alone").toHaveTextContent(
      /^WeGame 生涯 3 场$/,
    );
    expect(few).toHaveAttribute("title", "WeGame 生涯（不含大乱斗）：3 场 3 胜 · 本赛季 9 场 4 胜");
    expect(row("di").queryByText(/WeGame/), "the source off: nothing").toBeNull();
    expect(row("ed").getByText("WeGame 生涯 —")).toHaveAttribute(
      "title",
      "WeGame 生涯：登录已失效，在本页下方重新登录",
    );
  });

  it("colours the champion's win rate from five games on", () => {
    const ann: Seat = {
      ...readWithin(rated("ann", games), "rift"),
      pick: { championId: 1, games: 6, wins: 5, window: 20, mastery: null },
    };
    render(
      <StoreContext value={store()}>
        <TeamBoard seats={[ann]} onPlayer={vi.fn()} queueId={420} />
      </StoreContext>,
    );
    expect(screen.getByText("83%")).toHaveClass("text-win");
  });

  it("names a rotating mode by its queue and says when the champion was not played", () => {
    const bo: Seat = {
      ...readWithin(rated("bo", games), "other"),
      pick: {
        championId: 1,
        games: 0,
        wins: 0,
        window: 3,
        mastery: { level: 0, points: 0, lastPlayed: 0 },
      },
    };
    const cy: Seat = { ...readWithin(rated("cy", games), null), pick: undefined };
    render(
      <StoreContext value={store()}>
        <TeamBoard seats={[bo, cy]} onPlayer={vi.fn()} queueId={900} />
      </StoreContext>,
    );
    expect(
      screen.getAllByText("近 3 场").map((label) => label.parentElement?.getAttribute("title")),
      "a form over every kind of game keeps its old words",
    ).toEqual([
      "近 3 场：只算无限乱斗，不含自定义、人机和重开局",
      "近 3 场：所有模式，不含自定义、人机和重开局",
    ]);
    expect(screen.getByText("其中安妮 0 场")).toHaveAttribute(
      "title",
      "近期战绩的 3 场里没用过安妮",
    );
    expect(screen.getByText("熟练度 0")).toHaveAttribute("title", "这个号还没用安妮得过熟练度");
    expect(screen.getAllByText(/熟练度/), "no pick, no line").toHaveLength(1);
  });

  it("says once on the board what every form on it counts", () => {
    const t = (key: Parameters<Translate>[0], params?: Record<string, string | number>) =>
      translate("zh-CN", key, params);
    expect(formFamily([{ state: "loading" }, readWithin(rated("ann", games), "aram").stats])).toBe(
      "aram",
    );
    expect(formScope("aram", t)).toBe("近期战绩只算大乱斗：极地大乱斗和海克斯大乱斗合算");
    expect(formScope("other", t, "无限乱斗")).toBe("近期战绩只算无限乱斗");
    expect(formScope("other", t)).toBe("近期战绩只算这个模式");
    expect(formScope(null, t), "every kind of game: nothing to say").toBeNull();
  });
});

describe("the team board's own seat and failed records", () => {
  it("marks the local player autofilled and asks again for a record that failed", async () => {
    const backend = demoBackend();
    const call = vi.spyOn(backend, "call");
    const user = userEvent.setup();
    const me = { ...rated("me", [], true), autofilled: true };
    const failed: Seat = {
      ...rated("lost", []),
      stats: { state: "failed", message: "timed out" },
    };
    render(
      <StoreContext value={new AppStore(backend)}>
        <TeamBoard seats={[me, failed]} onPlayer={() => {}} />
      </StoreContext>,
    );
    expect(screen.getByText("补位")).toHaveAttribute("title", "你被分到了房间里没选的分路");
    expect(screen.getAllByText("补位"), "only the local player's own seat").toHaveLength(1);
    await user.click(screen.getByRole("button", { name: "重试" }));
    expect(call).toHaveBeenCalledWith("retry_player", { puuid: "lost" });
    expect(screen.getAllByRole("button", { name: "重试" })).toHaveLength(1);
  });
});

describe("the MVP's marks", () => {
  // The SVP tops the game's scores here, so the MVP's own score is drawn in the MVP's tone, not as
  // the game's best.
  const outscored: MatchDetail = {
    ...DETAIL,
    teams: [
      DETAIL.teams[0]!,
      { ...DETAIL.teams[1]!, players: [line("cy", 9.4, "svp", 30_000, 0.4)] },
    ],
  };

  it("are winer's gold and navy on the scoreboard, whatever the accent", () => {
    render(
      <StoreContext value={new AppStore(demoBackend())}>
        <MatchDetailView detail={outscored} highlight="bo" />
      </StoreContext>,
    );
    const row = (name: string) => screen.getByTitle(`${name}#1`).closest("li") as HTMLElement;
    const mvp = within(row("ann")).getByText("MVP");
    expect(mvp).toHaveClass("bg-brand", "text-brand-fg");
    expect(mvp.className).not.toMatch(/accent/u);
    expect(within(row("ann")).getByText("8.6")).toHaveClass("text-brand-text");
    expect(within(row("cy")).getByText("SVP")).toHaveClass("bg-fg/15", "text-fg");
  });

  it("are winer's gold and navy on a recent game's row", () => {
    render(
      <StoreContext value={augmentStore()}>
        <MatchRow
          now={0}
          game={{
            gameId: 1,
            queueId: 2400,
            gameMode: "KIWI",
            startedAt: 0,
            duration: 1433,
            line: line("ann", 8.6, "mvp", 45_000, 0.31),
            kind: "matched",
          }}
        />
      </StoreContext>,
    );
    expect(screen.getByText("MVP")).toHaveClass("bg-brand", "text-brand-fg");
    expect(screen.getByText("8.6")).toHaveClass("text-brand-text");
  });
});
