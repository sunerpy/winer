// The ability card's words and rules on the window's side. The core reads the games and works out
// every figure (crates/core/src/ability.rs); here are the tabs and the role chips in its order, the
// table's rows, and when a figure is called better or worse than the sample's.
import type { AbilityKey, AbilityMode, Role } from "@winer/shared";

import type { MessageKey } from "./i18n";

/** The tabs, in the core's order (`ability::MODE_QUEUES`, which also says what each reads). */
export const ABILITY_MODES: readonly AbilityMode[] = [
  "normal",
  "swiftplay",
  "solo",
  "flex",
  "aram",
  "hextech",
];

export const MODE_NAME: Record<AbilityMode, MessageKey> = {
  normal: "ability.mode.normal",
  swiftplay: "ability.mode.swiftplay",
  solo: "ability.mode.solo",
  flex: "ability.mode.flex",
  aram: "ability.mode.aram",
  hextech: "ability.mode.hextech",
};

/** The role chips, in the core's order (`ability::ROLES`), which also decides between two roles
 *  played as often when a tab opens on the one played most. */
export const ROLE_ORDER: readonly Role[] = [
  "mage",
  "fighter",
  "tank",
  "marksman",
  "assassin",
  "support",
];

export const ROLE_NAME: Record<Role, MessageKey> = {
  tank: "role.tank",
  support: "role.support",
  mage: "role.mage",
  assassin: "role.assassin",
  marksman: "role.marksman",
  fighter: "role.fighter",
};

export const AXIS_NAME: Record<AbilityKey, MessageKey> = {
  kills: "ability.axis.kills",
  survival: "ability.axis.survival",
  assists: "ability.axis.assists",
  damage: "ability.axis.damage",
  defense: "ability.axis.defense",
  control: "ability.axis.control",
  gold: "ability.axis.gold",
};

/** The axes that say how a player plays rather than how well: their share of the team's damage
 *  taken, and how long they held enemies. Neither goes with winning in the sample, so neither is
 *  called better or worse than the average. */
export const NEUTRAL_AXES: ReadonlySet<AbilityKey> = new Set<AbilityKey>(["defense", "control"]);

/** The table beside the radar, as the owner's mockup has it: each row an axis, with the decimals
 *  it is written to. Survival's figure is deaths, the fewer the better; defence's is a share of the
 *  team's damage taken and mitigated, written as a percentage. */
export const TABLE_ROWS: readonly {
  key: AbilityKey;
  label: MessageKey;
  digits: number;
  fewerIsBetter?: boolean;
  share?: boolean;
}[] = [
  { key: "damage", label: "ability.row.damage", digits: 0 },
  { key: "defense", label: "ability.row.defense", digits: 0, share: true },
  { key: "control", label: "ability.row.control", digits: 2 },
  { key: "assists", label: "ability.row.assists", digits: 2 },
  { key: "survival", label: "ability.row.deaths", digits: 2, fewerIsBetter: true },
  { key: "gold", label: "ability.row.gold", digits: 0 },
];

/** A figure is better or worse than the sample's only past this share of the average, either
 *  way: 980 gold against 1,010 is the same, 1,120 damage against 1,240 is worse. */
export const TREND_SHARE = 0.05;

export type Trend = "better" | "worse" | null;

/** Whether `mine` is better or worse than `average` by more than [`TREND_SHARE`] of it. */
export function trend(mine: number, average: number, fewerIsBetter = false): Trend {
  if (!(average > 0)) return null;
  const change = (mine - average) / average;
  if (Math.abs(change) < TREND_SHARE) return null;
  return change > 0 !== fewerIsBetter ? "better" : "worse";
}

/** The radar's labels show the player's place in the result tones only this many points from the
 *  average's, either way. */
export const PLACE_GAP = 5;
