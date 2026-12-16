// The order of the Live page's team board: each team top to support where every seat of both teams
// has a lane, so that a row is the lane's matchup; else the client's own order (champ select's
// cells, the game's teams as it lists them). On top of it, the order the user dragged a team into,
// kept in memory for that game only (`AppStore.seatOrder`).
import type { Seat } from "@winer/shared";

import { type SeatOrder, useStore } from "../../lib/store";
import { useObservable } from "../../lib/observable";
import { LANES } from "./builds";

/** A seat on the board, with what it is known by in an order and its place in the client's list. */
export interface Placed {
  seat: Seat;
  /** The player, else champ select's cell, else the place in the client's list (a bot). */
  key: string;
  /** From 0, in the client's order: what a quick phrase calls the seat (`2L`). */
  place: number;
}

function placed(team: readonly Seat[]): Placed[] {
  return team.map((seat, place) => ({
    seat,
    key: seat.puuid
      ? `player:${seat.puuid}`
      : seat.cellId !== undefined
        ? `cell:${seat.cellId}`
        : `place:${place}`,
    place,
  }));
}

/** Whether every seat of both teams has a lane: only then does lane order pair the rows up. */
export function laneOrder(teams: readonly (readonly Seat[])[]): boolean {
  return (
    teams.length === 2 &&
    teams.every((team) => team.length > 0 && team.every((seat) => seat.position !== null))
  );
}

/** Each team as the board shows it by default: top, jungle, middle, bottom, support where
 *  `laneOrder` holds (a lane twice keeps the client's order between them), else as listed. */
export function defaultOrder(teams: readonly (readonly Seat[])[]): Placed[][] {
  const lanes = laneOrder(teams);
  const rank = (entry: Placed) =>
    entry.seat.position === null ? LANES.length : LANES.indexOf(entry.seat.position);
  return teams.map((team) => {
    const entries = placed(team);
    return lanes ? entries.sort((a, b) => rank(a) - rank(b)) : entries;
  });
}

/** `team` in the order `keys` gives: the seats it names first, as it names them, then the others
 *  in their own order (a champ select's hidden cell is a player in the game). */
export function inOrder(team: readonly Placed[], keys: readonly string[] | undefined): Placed[] {
  if (!keys) return [...team];
  const at = new Map(keys.map((key, index) => [key, index]));
  const named = team.filter((entry) => at.has(entry.key));
  named.sort((a, b) => (at.get(a.key) ?? 0) - (at.get(b.key) ?? 0));
  return [...named, ...team.filter((entry) => !at.has(entry.key))];
}

/** `keys` with the one at `from` moved to `to`. */
export function moved(keys: readonly string[], from: number, to: number): string[] {
  const next = [...keys];
  const [key] = next.splice(from, 1);
  if (key !== undefined) next.splice(Math.max(0, Math.min(to, next.length)), 0, key);
  return next;
}

const same = (a: readonly Placed[], b: readonly Placed[]) =>
  a.length === b.length && a.every((entry, index) => entry.key === b[index]?.key);

/** The board's teams (each by its `name`, with its `seats`) in game `gameId`: as shown, whether
 *  in lane order, whether the user changed any, and the ways to change them. What a handler reads
 *  (`keysOf`, `handOf`) is read when it is called, so a drag in progress sees its own moves. */
export function useSeatOrder(gameId: number, teams: readonly { name: string; seats: Seat[] }[]) {
  const store = useStore();
  const kept = useObservable(store.seatOrder);
  const defaults = defaultOrder(teams.map((team) => team.seats));
  const handIn = (order: SeatOrder | null) => (order?.gameId === gameId ? order.teams : undefined);
  const arrange = (order: SeatOrder | null) =>
    defaults.map((team, index) => inOrder(team, handIn(order)?.[teams[index]?.name ?? ""]));
  const shown = arrange(kept);
  /** Team `name` in the order `keys`; `undefined` puts it back to the default. */
  const set = (name: string, keys: readonly string[] | undefined) => {
    const others: Record<string, readonly string[]> = { ...handIn(store.seatOrder.get()) };
    if (keys) others[name] = keys;
    else delete others[name];
    store.seatOrder.set(
      Object.keys(others).length > 0 ? ({ gameId, teams: others } satisfies SeatOrder) : null,
    );
  };
  return {
    teams: shown,
    lanes: laneOrder(teams.map((team) => team.seats)),
    changed: shown.some((team, index) => !same(team, defaults[index] ?? [])),
    /** Team `name`'s keys as they stand now. */
    keysOf: (name: string): string[] =>
      (arrange(store.seatOrder.get())[teams.findIndex((team) => team.name === name)] ?? []).map(
        (entry) => entry.key,
      ),
    /** Team `name`'s order by hand as it stands now, to put back on a cancel. */
    handOf: (name: string): readonly string[] | undefined => handIn(store.seatOrder.get())?.[name],
    set,
    reset: () => store.seatOrder.set(null),
  };
}
