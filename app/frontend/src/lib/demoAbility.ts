// The browser preview's ability card (能力评价): believable numbers for every tab and role, in the
// shape of the core's view (crates/core/src/ability.rs). The demo player plays mostly Hextech ARAM,
// a little ARAM and Flex, a handful of normal games and no Solo/Duo, so every state of the card
// shows: drawn, too few games, none at all. Never part of a release bundle.
import type {
  AbilityAxis,
  AbilityKey,
  AbilityMode,
  AbilityView,
  DamageMix,
  Role,
} from "@winer/shared";

import type { Commands } from "./backend";

const KEYS: readonly AbilityKey[] = [
  "kills",
  "survival",
  "assists",
  "damage",
  "defense",
  "control",
  "gold",
];
const ROLES: readonly Role[] = ["mage", "fighter", "tank", "marksman", "assassin", "support"];

/** Each role's sample average on the scale, in KEYS' order: a tank's stands high on defense and
 *  low on damage, a marksman's the other way round. */
const AVERAGE: Record<Role | "all", readonly number[]> = {
  all: [48, 50, 47, 47, 49, 44, 50],
  mage: [55, 46, 50, 69, 35, 49, 52],
  fighter: [56, 47, 44, 60, 61, 44, 55],
  tank: [31, 42, 62, 34, 81, 71, 41],
  marksman: [63, 51, 41, 68, 29, 24, 63],
  assassin: [71, 44, 34, 63, 31, 19, 61],
  support: [30, 52, 72, 46, 50, 60, 41],
};

/** How the demo player leans against each role's average, in KEYS' order. */
const LEAN: Record<Role, readonly number[]> = {
  mage: [4, -6, 9, 7, -3, 5, -2],
  fighter: [-8, 3, 6, -5, 4, 2, -6],
  tank: [2, 9, 8, 5, -4, 6, 1],
  marksman: [-6, -4, 3, -9, 2, 1, -7],
  assassin: [5, -12, 4, 3, -1, 2, 4],
  support: [6, 12, 12, 1, 8, 11, 3],
};

/** Each role's damage to champions by type, as the sample has it. */
const MIX: Record<Role | "all", DamageMix> = {
  all: { physical: 0.45, magic: 0.47, true: 0.08 },
  mage: { physical: 0.08, magic: 0.88, true: 0.04 },
  fighter: { physical: 0.78, magic: 0.12, true: 0.1 },
  tank: { physical: 0.38, magic: 0.52, true: 0.1 },
  marksman: { physical: 0.86, magic: 0.07, true: 0.07 },
  assassin: { physical: 0.64, magic: 0.26, true: 0.1 },
  support: { physical: 0.18, magic: 0.74, true: 0.08 },
};

/** What the bottom and the top of each axis read a minute in Hextech ARAM. Survival's figure is
 *  deaths, so its bottom dies most. */
const RANGE: Record<AbilityKey, readonly [number, number]> = {
  kills: [0.05, 1.6],
  survival: [1.4, 0.15],
  assists: [0.4, 3.2],
  damage: [500, 3600],
  defense: [1100, 7400],
  control: [0.05, 3.2],
  gold: [620, 1320],
};

/** Each tab's pace against Hextech ARAM's: the Rift's games are slower. */
const PACE: Record<AbilityMode, number> = {
  hextech: 1,
  aram: 0.9,
  normal: 0.42,
  solo: 0.4,
  flex: 0.41,
};

/** The sample behind each tab's average: winer's own, named as the core names it. */
const SAMPLE: Record<AbilityMode, { games: number; players: number }> = {
  hextech: { games: 2980, players: 120 },
  aram: { games: 1240, players: 64 },
  normal: { games: 860, players: 52 },
  solo: { games: 3410, players: 131 },
  flex: { games: 1720, players: 88 },
};

/** The demo player's counted games of each role in each tab. */
const MINE: Record<AbilityMode, Partial<Record<Role, number>>> = {
  hextech: { mage: 21, support: 18, tank: 6, fighter: 1 },
  aram: { mage: 9, marksman: 6, tank: 5, support: 4 },
  flex: { fighter: 5, assassin: 4, marksman: 3 },
  normal: { marksman: 2, support: 1 },
  solo: {},
};

const DEMO_PLAYER = "demo-me";

/** Another player's games of each role: three roles by their puuid, none in one tab. */
function theirs(puuid: string, mode: AbilityMode): Partial<Record<Role, number>> {
  let seed = 0;
  for (let at = 0; at < puuid.length; at += 1) seed += puuid.charCodeAt(at);
  const modes: readonly AbilityMode[] = ["hextech", "solo", "flex", "aram", "normal"];
  const at = modes.indexOf(mode);
  if (at === seed % modes.length) return {};
  const pick = (step: number) => ROLES[(seed + at + step) % ROLES.length] ?? "mage";
  return { [pick(0)]: 17 + (seed % 9), [pick(2)]: 8 + (seed % 5), [pick(4)]: 3 };
}

const counts = (puuid: string, mode: AbilityMode) =>
  puuid === DEMO_PLAYER ? MINE[mode] : theirs(puuid, mode);

/** A place's figure a minute in `mode`. */
function reading(key: AbilityKey, place: number, mode: AbilityMode): number {
  const [bottom, top] = RANGE[key];
  return (bottom + ((top - bottom) * place) / 100) * PACE[mode];
}

const clamp = (value: number) => Math.max(2, Math.min(98, value));

/** The roles' shares, weighted by the games of each. */
function weighted<T extends readonly number[]>(
  games: Partial<Record<Role, number>>,
  of: (role: Role) => T,
): number[] {
  const total = ROLES.reduce((sum, role) => sum + (games[role] ?? 0), 0);
  return KEYS.map((_, index) =>
    ROLES.reduce((sum, role) => sum + ((games[role] ?? 0) * (of(role)[index] ?? 0)) / total, 0),
  );
}

/** The card as the core would answer it. */
export function demoAbility(puuid: string, mode: AbilityMode, role: Role | null): AbilityView {
  const games = counts(puuid, mode);
  const total = ROLES.reduce((sum, each) => sum + (games[each] ?? 0), 0);
  const chosen = role ? (games[role] ?? 0) : total;
  const view: AbilityView = {
    mode,
    role,
    window: 50,
    minGames: 5,
    games: chosen,
    total,
    roles: ROLES.map((each) => ({ role: each, games: games[each] ?? 0 })),
    axes: [],
    damageMix: null,
    averageMix: null,
    averageRole: null,
    sample: { ...SAMPLE[mode], platform: "HN1", date: "2026-12", placeholder: false },
  };
  if (chosen < view.minGames) return view;
  const average = role ? AVERAGE[role] : AVERAGE.all;
  const mine = role
    ? average.map((value, index) => clamp(value + (LEAN[role][index] ?? 0)))
    : weighted(games, (each) =>
        AVERAGE[each].map((value, index) => value + (LEAN[each][index] ?? 0)),
      );
  const axes: AbilityAxis[] = KEYS.map((key, index) => {
    const value = Math.round((mine[index] ?? 50) * 10) / 10;
    const middle = average[index] ?? 50;
    return {
      key,
      value,
      average: middle,
      perMinute: reading(key, value, mode),
      averagePerMinute: reading(key, middle, mode),
    };
  });
  const mix = role
    ? MIX[role]
    : (() => {
        const [physical = 0, magic = 0] = weighted(games, (each) => [
          MIX[each].physical,
          MIX[each].magic,
        ]);
        return { physical, magic, true: Math.max(0, 1 - physical - magic) };
      })();
  // The player's own mix leans a little off the sample's.
  const lean = Math.min(0.04, mix.physical);
  return {
    ...view,
    axes,
    damageMix: { physical: mix.physical - lean, magic: mix.magic + lean, true: mix.true },
    averageMix: role ? MIX[role] : MIX.all,
    averageRole: role,
  };
}

/** The tab a card opens on: the demo player's newest games are Hextech ARAM. */
function openingMode(puuid: string): AbilityMode {
  if (puuid === DEMO_PLAYER) return "hextech";
  const modes: readonly AbilityMode[] = ["hextech", "solo", "flex", "aram", "normal"];
  return modes.find((mode) => Object.keys(theirs(puuid, mode)).length > 0) ?? "normal";
}

export function demoAbilityHandlers(): {
  get_ability: (args: Commands["get_ability"]["args"]) => AbilityView;
} {
  return {
    get_ability: ({ puuid, mode, role }) => demoAbility(puuid, mode ?? openingMode(puuid), role),
  };
}
