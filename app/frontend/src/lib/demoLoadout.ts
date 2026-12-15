// The demo client's builds, runes, spells and item sets (`demo.ts`): believable numbers for any
// champion, from the source the core would ask, and the commands that write them answered.
import type {
  AppliedLoadout,
  AssetInfo,
  AugmentInfo,
  Build,
  BuildSource,
  ItemBuild,
  ItemOption,
  LoadoutAction,
  LoadoutCurrent,
  LoadoutDone,
  LoadoutRecommendation,
  LoadoutSummary,
  LoadoutTarget,
  LoadoutView,
  Mode,
  ModeSpells,
  Position,
  PresetKey,
  Rates,
  RunePage,
  SavedSetup,
  Settings,
  Setup,
  SetupUpdate,
} from "@winer/shared";

import type { Commands } from "./backend";

const asset = ([id, name]: [number, string]): AssetInfo => ({ id, name, icon: "" });

export const DEMO_ITEMS: AssetInfo[] = (
  [
    [1055, "多兰之刃"],
    [1056, "多兰之戒"],
    [1082, "黑暗封印"],
    [2003, "生命药水"],
    [3006, "狂战士胫甲"],
    [3009, "轻灵之靴"],
    [3020, "法师之靴"],
    [3031, "无尽之刃"],
    [3036, "多米尼克领主的致意"],
    [3072, "饮血剑"],
    [3089, "灭世者的死亡之帽"],
    [3094, "疾射火炮"],
    [3135, "虚空之杖"],
    [3157, "中娅沙漏"],
    [3165, "莫雷洛秘典"],
    [3340, "监视图腾"],
    [4645, "影焰"],
    [6655, "卢登的伙伴"],
    [6676, "收集者"],
  ] as [number, string][]
).map(asset);

export const DEMO_SPELLS: AssetInfo[] = (
  [
    [4, "闪现"],
    [6, "幽灵疾步"],
    [7, "治疗术"],
    [12, "传送"],
    [14, "引燃"],
    [21, "屏障"],
    [32, "标记"],
  ] as [number, string][]
).map(asset);

/** The spells each kind of game offers in the demo's catalog, as the core reads them from the
 *  client's (`catalog::mode_spells`): the Rift's for the other modes too. */
export const DEMO_MODE_SPELLS: ModeSpells[] = (
  [
    ["ranked", [4, 6, 7, 12, 14, 21]],
    ["normal", [4, 6, 7, 12, 14, 21]],
    ["aram", [4, 6, 7, 14, 21, 32]],
    ["hextech", [4, 6, 7, 14, 21, 32]],
    ["arena", []],
    ["other", [4, 6, 7, 12, 14, 21]],
  ] as [Mode, number[]][]
).map(([mode, spells]) => ({ mode, spells }));

export const DEMO_PERKS: AssetInfo[] = (
  [
    [8000, "精密"],
    [8100, "主宰"],
    [8200, "巫术"],
    [8112, "电刑"],
    [8126, "恶意中伤"],
    [8138, "眼球收集器"],
    [8135, "寻宝猎人"],
    [8139, "血之滋味"],
    [8229, "奥术彗星"],
    [8226, "法力流系带"],
    [8210, "超然"],
    [8237, "灼烧"],
    [8009, "气定神闲"],
    [9103, "传说：血统"],
    [5008, "适应之力"],
    [5001, "成长生命值"],
    [5007, "技能急速"],
  ] as [number, string][]
).map(asset);

/** Beside the demo's own four: Hextech ARAM's (1000 and up) and Arena's (below). */
export const DEMO_AUGMENTS: AugmentInfo[] = [
  { id: 1336, name: "升级：无尽之刃", icon: "", rarity: "gold" },
  { id: 1220, name: "连拨击锤", icon: "", rarity: "prismatic" },
  { id: 1320, name: "升级：收集者", icon: "", rarity: "silver" },
  { id: 220, name: "连拨击锤", icon: "", rarity: "prismatic" },
  { id: 195, name: "巨人杀手", icon: "", rarity: "prismatic" },
  { id: 84, name: "穿针引线", icon: "", rarity: "gold" },
  { id: 206, name: "魔法转物理", icon: "", rarity: "silver" },
];

const rates = (pick: number, win: number, games: number | null = null): Rates => ({
  pick,
  win,
  games,
  placement: null,
  first: null,
});

const arena = (pick: number, placement: number, first: number): Rates => ({
  pick,
  win: null,
  games: null,
  placement,
  first,
});

const items = (list: number[], pick: number, win: number): ItemOption => ({
  items: list,
  rates: rates(pick, win),
});

/** Where the core reads a mode's numbers from (`builds::sources`). */
function sourceOf(mode: Mode, settings: Settings): BuildSource {
  if (mode === "hextech") return "tencentHextech";
  if (mode === "ranked" || mode === "normal") {
    return settings.builds.riftSource === "opGg" ? "opGg" : "tencent";
  }
  return "opGg";
}

/** A believable build for any champion: the numbers move a little with the champion and lane. */
export function demoBuild(
  championId: number,
  mode: Mode,
  lane: Position | null,
  settings: Settings,
): Build {
  if (mode === "other") throw { code: "invalid", message: "no numbers for other games" };
  if (
    (mode === "aram" && settings.builds.aramSource === "off") ||
    (mode === "arena" && settings.builds.arenaSource === "off")
  ) {
    throw { code: "invalid", message: `no numbers for ${mode} games` };
  }
  const rift = mode === "ranked" || mode === "normal";
  const source = sourceOf(mode, settings);
  const nudge = ((championId * 7 + (lane?.length ?? 0)) % 9) / 1000;
  const build: Build = {
    source,
    patch: source === "tencentHextech" ? "" : "16.19",
    championId,
    mode,
    lane: rift ? (lane ?? "middle") : null,
    tier: source === "opGg" ? 2 : null,
    sample: source === "tencent" ? 1_241_522 : source === "opGg" ? 384_427 : null,
    spells: [],
    runes: [],
    starting: [],
    boots: [],
    core: [],
    late: [],
    skillOrders: [
      {
        priority: ["Q", "W", "E"],
        sequence: ["Q", "W", "E", "Q", "Q", "R", "Q", "W", "Q", "W", "R", "W", "W", "E", "E"],
        rates: mode === "arena" ? arena(0.83, 4.21, 0.14) : rates(0.83 - nudge, 0.511 + nudge),
      },
      {
        priority: ["Q", "E", "W"],
        sequence: ["Q", "E", "W", "Q", "Q", "R", "Q", "E", "Q", "E", "R", "E", "E", "W", "W"],
        rates: mode === "arena" ? arena(0.15, 4.48, 0.11) : rates(0.15, 0.487),
      },
    ],
    matchups: { good: [], bad: [] },
    augments: [],
    dropped: 0,
  };
  if (mode !== "hextech" && mode !== "arena") {
    build.spells = [
      { spells: [4, mode === "aram" ? 32 : 14], rates: rates(0.712 - nudge, 0.503 + nudge) },
      { spells: [4, mode === "aram" ? 14 : 12], rates: rates(0.203, 0.496) },
    ];
    build.runes = [
      {
        page: {
          primaryStyle: 8100,
          subStyle: 8200,
          perks: [8112, 8126, 8138, 8135, 8210, 8237, 5008, 5008, 5001],
        },
        rates: rates(0.4718 - nudge, 0.4914 + nudge, 585_750),
      },
      {
        page: {
          primaryStyle: 8200,
          subStyle: 8100,
          perks: [8229, 8226, 8210, 8237, 8139, 8135, 5008, 5008, 5001],
        },
        rates: rates(0.2133, 0.5031, 264_782),
      },
    ];
  }
  if (mode !== "arena") {
    build.starting = [items([1056, 2003, 2003], 0.745, 0.497), items([1082, 2003], 0.113, 0.488)];
  }
  build.boots = [items([3020], 0.899, 0.506), items([3006], 0.061, 0.494)];
  build.core = [
    items([6655, 4645, 3089], 0.203 - nudge, 0.552 + nudge),
    items([6655, 3089, 3135], 0.072, 0.539),
  ];
  build.late = [
    items([3157], 0.366, 0.596),
    items([3135], 0.201, 0.573),
    items([3165], 0.161, 0.577),
  ];
  if (rift) {
    build.matchups = {
      good: [
        { championId: 81, rates: rates(0, 0.5409) },
        { championId: 99, rates: rates(0, 0.5316) },
      ],
      bad: [
        { championId: 238, rates: rates(0, 0.4398) },
        { championId: 157, rates: rates(0, 0.4553) },
      ],
    };
  }
  if (mode === "hextech") {
    build.augments = [
      { id: 1336, rarity: "gold", tier: "S", rates: rates(0.2073, 0.511) },
      { id: 1220, rarity: "prismatic", tier: "S", rates: rates(0.1468, 0.523) },
      { id: 1004, rarity: "prismatic", tier: "A", rates: rates(0.0501, 0.518) },
      { id: 2103, rarity: "gold", tier: "A", rates: rates(0.0412, 0.502) },
      { id: 1320, rarity: "silver", tier: "B", rates: rates(0.1081, 0.489) },
      { id: 2102, rarity: "silver", tier: "C", rates: rates(0.0233, 0.461) },
    ];
  }
  if (mode === "arena") {
    build.augments = [
      { id: 220, rarity: "prismatic", tier: null, rates: arena(0.1468, 4.14, 0.201) },
      { id: 195, rarity: "prismatic", tier: null, rates: arena(0.0811, 4.26, 0.176) },
      { id: 84, rarity: "gold", tier: null, rates: arena(0.0688, 4.33, 0.181) },
      { id: 206, rarity: "silver", tier: null, rates: arena(0.0954, 4.33, 0.181) },
    ];
  }
  return build;
}

// Champ select's runes and spells (`LoadoutView`): the demo's Hextech ARAM, set up from the
// client's own recommended page, Flash and Snowball.

const NO_RATES: Rates = { pick: null, win: null, games: null, placement: null, first: null };
const DOMINATION: RunePage = {
  primaryStyle: 8100,
  subStyle: 8000,
  perks: [8112, 8139, 8138, 8135, 8009, 9103, 5008, 5008, 5001],
};
const SORCERY_FALLBACK: RunePage = {
  primaryStyle: 8200,
  subStyle: 8000,
  perks: [8229, 8226, 8210, 8237, 8009, 9103, 5008, 5008, 5001],
};
const SORCERY: RunePage = {
  primaryStyle: 8200,
  subStyle: 8100,
  perks: [8229, 8226, 8210, 8237, 8139, 8135, 5008, 5008, 5001],
};

/** The items a save keeps in the demo: winer's set for the champion, as the client holds it. */
const DEMO_SAVED_ITEMS: ItemBuild = {
  blocks: [
    {
      name: "起始装备 · 腾讯 101 16.19",
      items: [
        { id: 1056, count: 1 },
        { id: 2003, count: 2 },
      ],
    },
    { name: "鞋子 · 腾讯 101 16.19", items: [{ id: 3020, count: 1 }] },
    {
      name: "核心装备 · 腾讯 101 16.19",
      items: [
        { id: 6655, count: 1 },
        { id: 4645, count: 1 },
        { id: 3089, count: 1 },
      ],
    },
    {
      name: "后期可选 · 腾讯 101 16.19",
      items: [
        { id: 3157, count: 1 },
        { id: 3135, count: 1 },
      ],
    },
  ],
};

/** Where a setup lives, as the core keys it (`loadout::preset_key`). */
export function presetKey({ championId, mode, lane }: PresetKey): string {
  const rift = mode === "ranked" || mode === "normal";
  return rift && lane ? `${championId}:${mode}:${lane}` : `${championId}:${mode}`;
}

function parseKey(key: string): PresetKey {
  const [champion, mode, lane] = key.split(":");
  return {
    championId: Number(champion),
    mode: mode as Mode,
    lane: (lane as Position | undefined) ?? null,
  };
}

/** The setups the demo starts with, beside the one the champ select saves. */
function demoPresets(now: number): Map<string, Setup> {
  const hour = 3_600_000;
  return new Map<string, Setup>([
    [
      "222:ranked:bottom",
      {
        runes: {
          primaryStyle: 8000,
          subStyle: 8100,
          perks: [8008, 8009, 9104, 8014, 8139, 8135, 5005, 5008, 5001],
        },
        spells: [4, 7],
        items: {
          blocks: [
            {
              name: "核心装备",
              items: [
                { id: 6676, count: 1 },
                { id: 3031, count: 1 },
                { id: 3094, count: 1 },
              ],
            },
            { name: "鞋子", items: [{ id: 3006, count: 1 }] },
          ],
        },
        savedAt: now - 26 * hour,
      },
    ],
    [
      "103:hextech",
      { runes: null, spells: [4, 6], items: DEMO_SAVED_ITEMS, savedAt: now - 3 * hour },
    ],
    [
      "89:aram",
      { runes: SORCERY_FALLBACK, spells: [4, 14], items: null, savedAt: now - 72 * hour },
    ],
  ]);
}

/** The demo's champ select runes and spells, and what the panels ask of them, as the core answers:
 *  a request made against an older view is refused as stale. */
export interface DemoLoadout {
  view(): LoadoutView;
  act(target: LoadoutTarget, action: LoadoutAction): LoadoutDone;
  presets(): number;
  clearPresets(): void;
  /** 我的方案's dialog. */
  list(): SavedSetup[];
  remove(key: PresetKey): SavedSetup[];
  copy(from: PresetKey, to: PresetKey): SavedSetup[];
  setSpells(key: PresetKey, spells: [number, number]): SavedSetup[];
  update(key: PresetKey): SetupUpdate;
}

export function demoLoadout(
  gameId: number,
  championId: number,
  changed: () => void,
  /** Start with a few setups saved, for the browser preview. */
  seeded = false,
  /** Whether the build panel is on: back to recommended writes the recommended item set then. */
  buildsOn: () => boolean = () => true,
): DemoLoadout {
  let revision = 1;
  const presets = seeded ? demoPresets(Date.now()) : new Map<string, Setup>();
  // The demo's champ select is a ranked game (queue 420) with no lane assigned.
  const here: PresetKey = { championId, mode: "ranked", lane: null };
  const own = presetKey(here);
  let current: LoadoutCurrent = { runes: DOMINATION, page: "winer · 阿狸", spells: [4, 32] };
  let applied: AppliedLoadout = { runes: "client", spells: "client", noPage: false };
  const recommendation: LoadoutRecommendation = {
    runes: [
      { page: DOMINATION, rates: NO_RATES },
      { page: SORCERY, rates: NO_RATES },
    ],
    spells: [
      { spells: [4, 32], rates: NO_RATES },
      { spells: [4, 6], rates: NO_RATES },
    ],
    runesFrom: "client",
    spellsFrom: "client",
    patch: "",
    augments: [],
    core: [],
    boots: [],
    buildFrom: null,
  };
  const stale = () => ({ code: "stale", message: "champ select has changed since" });
  const gone = () => ({ code: "stale", message: "that setup is not there any more" });
  const invalid = (message: string) => ({ code: "invalid", message });
  const set = (runes: RunePage | null, spells: [number, number] | null) => {
    if (runes) current = { ...current, runes };
    if (spells) current = { ...current, spells };
  };
  /** A change to the setups draws champ select again, as the core does. */
  const touched = () => {
    revision += 1;
    changed();
  };
  /** One made in 我的方案's dialog changes the view only where it shows that setup: the core's view
   *  keeps its revision while its contents stay. */
  const touchedAt = (key: string) => {
    if (key === own) touched();
  };
  const list = (): SavedSetup[] =>
    [...presets.entries()].map(([key, setup]) => ({ key: parseKey(key), setup }));
  const offered = (mode: Mode) =>
    DEMO_MODE_SPELLS.find((entry) => entry.mode === mode)?.spells ?? [];
  return {
    view: () => ({
      gameId,
      championId,
      // The demo's champ select is a ranked game (queue 420).
      mode: "ranked",
      lane: null,
      held: true,
      revision,
      // The demo's rule is on: the setup and the recommendation go up at lock-in.
      auto: "mineOrRecommended",
      takesRunes: true,
      current,
      mine: presets.get(own) ?? null,
      // The demo's champ select assigns no lane: its setup is the one every lane falls back to.
      mineLane: null,
      recommendation: { state: "ready", recommendation },
      applied,
      assets: [],
    }),
    act: (target, action) => {
      if (
        target.gameId !== gameId ||
        target.championId !== championId ||
        target.revision !== revision
      )
        throw stale();
      const mine = presets.get(own) ?? null;
      let done: LoadoutDone = {
        runes: null,
        spells: false,
        itemSet: false,
        itemSetsFull: false,
        itemsLeft: null,
      };
      switch (action.kind) {
        case "saveMine":
          // With winer's item set for the champion, as the client holds it.
          presets.set(own, {
            runes: current.runes,
            spells: current.spells,
            items: DEMO_SAVED_ITEMS,
            savedAt: Date.now(),
          });
          break;
        case "applyMine":
          if (!mine) throw stale();
          set(mine.runes, mine.spells);
          applied = {
            runes: mine.runes ? "mine" : applied.runes,
            spells: mine.spells ? "mine" : applied.spells,
            noPage: false,
          };
          done = {
            runes: mine.runes ? "written" : null,
            spells: mine.spells !== null,
            itemSet: mine.items !== null,
            itemSetsFull: false,
            itemsLeft: null,
          };
          break;
        case "applyRunes": {
          const option = recommendation.runes[action.index];
          if (!option) throw stale();
          set(option.page, null);
          applied = { ...applied, runes: "client", noPage: false };
          done = {
            runes: "written",
            spells: false,
            itemSet: false,
            itemSetsFull: false,
            itemsLeft: null,
          };
          break;
        }
        case "applySpells": {
          const option = recommendation.spells[action.index];
          if (!option) throw stale();
          set(null, option.spells);
          applied = { ...applied, spells: "client" };
          done = {
            runes: null,
            spells: true,
            itemSet: false,
            itemSetsFull: false,
            itemsLeft: null,
          };
          break;
        }
        case "restoreRecommended":
          presets.delete(own);
          set(DOMINATION, [4, 32]);
          applied = { runes: "client", spells: "client", noPage: false };
          // The demo's ranked game has a map for an item set: the recommended one goes up with
          // the build panel on.
          done = {
            runes: "written",
            spells: true,
            itemSet: buildsOn(),
            itemSetsFull: false,
            itemsLeft: buildsOn() ? null : "buildsOff",
          };
          break;
      }
      touched();
      return done;
    },
    presets: () => presets.size,
    clearPresets: () => {
      presets.clear();
      touched();
    },
    list,
    remove: (key) => {
      if (!presets.delete(presetKey(key))) throw gone();
      touchedAt(presetKey(key));
      return list();
    },
    copy: (from, to) => {
      const target: PresetKey = { ...to, championId: from.championId };
      const setup = presets.get(presetKey(from));
      if (!setup) throw gone();
      if (target.mode === "arena" || presetKey(target) === presetKey(from))
        throw invalid("a setup cannot be copied there");
      const spells =
        setup.spells && setup.spells.every((spell) => offered(target.mode).includes(spell))
          ? setup.spells
          : null;
      const runes = target.mode === "hextech" ? null : setup.runes;
      // No item set is written in the other modes, whose map the queue does not say.
      const items = target.mode === "other" ? null : setup.items;
      if (!runes && !spells && !items)
        throw invalid("nothing of the setup is for that kind of game");
      presets.set(presetKey(target), { runes, spells, items, savedAt: Date.now() });
      touchedAt(presetKey(target));
      return list();
    },
    setSpells: (key, spells) => {
      const setup = presets.get(presetKey(key));
      if (!setup) throw gone();
      if (spells[0] === spells[1] || !spells.every((spell) => offered(key.mode).includes(spell)))
        throw invalid(`not two summoner spells of ${key.mode} games`);
      presets.set(presetKey(key), { ...setup, spells, savedAt: Date.now() });
      touchedAt(presetKey(key));
      return list();
    },
    update: (key) => {
      if (key.championId !== here.championId || key.mode !== here.mode)
        throw { code: "stale", message: "champ select has another champion or kind of game" };
      const setup = presets.get(presetKey(key));
      if (!setup) throw gone();
      presets.set(presetKey(key), {
        runes: current.runes ?? setup.runes,
        spells: current.spells,
        items: DEMO_SAVED_ITEMS,
        savedAt: Date.now(),
      });
      touchedAt(presetKey(key));
      return { setups: list(), runes: current.runes !== null, spells: true };
    },
  };
}

type LoadoutCommand =
  | "get_build"
  | "apply_runes"
  | "apply_spells"
  | "write_item_set"
  | "clear_item_sets"
  | "get_loadout_summary"
  | "clear_loadouts"
  | "clear_loadout_presets"
  | "loadout_action"
  | "list_loadout_presets"
  | "delete_loadout_preset"
  | "copy_loadout_preset"
  | "set_loadout_preset_spells"
  | "update_loadout_preset";

/** The demo's answers to the build panel, the runes panels and the rule cards. */
export function demoLoadoutHandlers(
  settings: () => Settings,
  loadout: DemoLoadout,
): {
  [K in LoadoutCommand]: (args: Commands[K]["args"]) => Commands[K]["result"];
} {
  /** Setups an older winer remembered, until deleted. */
  let legacy: number | null = 3;
  const summary = (): LoadoutSummary => ({ presets: loadout.presets(), legacy });
  const sets = new Set<string>();
  return {
    get_build: ({ championId, mode, lane }) => demoBuild(championId, mode, lane, settings()),
    apply_runes: () => "written",
    apply_spells: () => null,
    write_item_set: ({ championId, mode }) => {
      sets.add(`${championId}-${mode}`);
      return null;
    },
    clear_item_sets: () => {
      const removed = sets.size;
      sets.clear();
      return removed;
    },
    get_loadout_summary: summary,
    clear_loadouts: () => {
      legacy = null;
      return summary();
    },
    clear_loadout_presets: () => {
      loadout.clearPresets();
      return summary();
    },
    loadout_action: ({ target, action }) => loadout.act(target, action),
    list_loadout_presets: () => loadout.list(),
    delete_loadout_preset: ({ key }) => loadout.remove(key),
    copy_loadout_preset: ({ from, to }) => loadout.copy(from, to),
    set_loadout_preset_spells: ({ key, spells }) => loadout.setSpells(key, spells),
    update_loadout_preset: ({ key }) => loadout.update(key),
  };
}
