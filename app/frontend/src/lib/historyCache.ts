// What the History page has shown, kept so that going back to a player draws at once, where the
// page was left, and only then asks whether new games came in. The core keeps the requests behind
// it as well (crates/core/src/history.rs, and on disk history_store.rs); this saves the round trip
// and the page's place.
// Everything belongs to the account signed in when it was shown: another account empties it.
import type { HistorySource, MatchDetail, MatchSummary, PlayerSummary } from "@winer/shared";
import type { DependencyList } from "react";

import { type AsyncState, useAsync } from "./useAsync";

/** A map that lets the least recently used entries go past `limit`. */
export class Lru<K, V> {
  readonly #entries = new Map<K, V>();

  constructor(readonly limit: number) {}

  get(key: K): V | undefined {
    const value = this.#entries.get(key);
    if (value !== undefined) {
      this.#entries.delete(key);
      this.#entries.set(key, value);
    }
    return value;
  }

  set(key: K, value: V): void {
    this.#entries.delete(key);
    this.#entries.set(key, value);
    for (const oldest of this.#entries.keys()) {
      if (this.#entries.size <= this.limit) break;
      this.#entries.delete(oldest);
    }
  }

  clear(): void {
    this.#entries.clear();
  }

  get size(): number {
    return this.#entries.size;
  }
}

/** One player's list as the History page left it: the games, the filters and the game selected.
 *  The filters are kept as plain values; the page takes back only those it knows
 *  (`pages/history/filters.ts`, `filtersFrom`). */
export interface HistoryList {
  /** Every game read so far, newest first. */
  games: MatchSummary[];
  /** Where the next request starts. */
  next: number;
  more: boolean;
  source: HistorySource | null;
  page: number;
  /** 模式. */
  filter: string;
  result: string | null;
  awards: string[];
  champion: number | null;
  time: string;
  highlights: string[];
  /** The game selected beside the list, if any. */
  selected: number | null;
}

export class HistoryCache {
  #viewer: string | null = null;
  readonly #lists = new Lru<string, HistoryList>(12);
  readonly #details = new Lru<string, MatchDetail>(200);
  readonly #summaries = new Lru<string, PlayerSummary>(40);
  readonly #aliases = new Lru<string, string>(80);

  /** The account signed in now; another than before empties the cache. While none is (the client
   *  closed), what there is stays for the same account to come back to. */
  scope(viewer: string | null): void {
    if (viewer === null || viewer === this.#viewer) return;
    this.#viewer = viewer;
    this.#lists.clear();
    this.#details.clear();
    this.#summaries.clear();
    this.#aliases.clear();
  }

  get viewer(): string | null {
    return this.#viewer;
  }

  /** With no client and nobody signed in this run: the account the history cache shows (the last
   *  one connected) is the cache's, so what is drawn for it is kept for the same account. */
  adopt(viewer: string): void {
    if (this.#viewer === null) this.#viewer = viewer;
  }

  /** Lets go of everything shown, still the same account's (Settings › About's cleanup). */
  clear(): void {
    this.#lists.clear();
    this.#details.clear();
    this.#summaries.clear();
    this.#aliases.clear();
  }

  list(viewer: string, puuid: string, platformId?: string): HistoryList | undefined {
    return viewer === this.#viewer ? this.#lists.get(regionKey(puuid, platformId)) : undefined;
  }

  /** Keeps `list`, unless it was read for an account that has signed out since. */
  putList(viewer: string, puuid: string, list: HistoryList, platformId?: string): void {
    if (viewer === this.#viewer) this.#lists.set(regionKey(puuid, platformId), list);
  }

  detail(viewer: string, gameId: number, platformId?: string): MatchDetail | undefined {
    return viewer === this.#viewer ? this.#details.get(regionKey(gameId, platformId)) : undefined;
  }

  putDetail(viewer: string, detail: MatchDetail, platformId?: string): void {
    if (viewer === this.#viewer) this.#details.set(regionKey(detail.gameId, platformId), detail);
  }

  summary(viewer: string, puuid: string, platformId?: string): PlayerSummary | undefined {
    return viewer === this.#viewer ? this.#summaries.get(regionKey(puuid, platformId)) : undefined;
  }

  putSummary(viewer: string, summary: PlayerSummary, platformId?: string): void {
    if (viewer !== this.#viewer) return;
    this.#summaries.set(regionKey(summary.puuid, platformId), summary);
    this.remember(viewer, summary, platformId);
  }

  /** Remembers how a Riot ID resolved during this run, without persisting account data to disk. */
  remember(
    viewer: string,
    player: { puuid: string; name: { gameName: string; tagLine: string } | null },
    platformId?: string,
  ): void {
    if (viewer !== this.#viewer || !player.name) return;
    this.#aliases.set(
      regionKey(alias(player.name.gameName, player.name.tagLine), platformId),
      player.puuid,
    );
  }

  /** A player already resolved during this run, usable while the League client is signed out. */
  find(viewer: string, riotId: string, platformId?: string): string | undefined {
    return viewer === this.#viewer
      ? this.#aliases.get(regionKey(aliasOf(riotId), platformId))
      : undefined;
  }
}

function regionKey(id: string | number, platformId?: string): string {
  return JSON.stringify([platformId?.trim().toUpperCase() ?? "", id]);
}

function alias(gameName: string, tagLine: string): string {
  return `${gameName.trim().toLowerCase()}#${tagLine.trim().toLowerCase()}`;
}

function aliasOf(riotId: string): string {
  const [gameName, tagLine = ""] = riotId.trim().split(/\s*#\s*/, 2);
  return alias(gameName ?? "", tagLine);
}

/** `load`'s answer, drawn from `cached` at once where there is one. With `refresh` it is still
 *  asked for and replaces what was drawn; without, a cached value is final. Every answer goes to
 *  `keep`. */
export function useCached<T>(
  cached: T | undefined,
  load: () => Promise<T>,
  keep: (value: T) => void,
  { refresh, deps, enabled = true }: { refresh: boolean; deps: DependencyList; enabled?: boolean },
): AsyncState<T> {
  const state = useAsync(
    () =>
      load().then((value) => {
        keep(value);
        return value;
      }),
    deps,
    enabled && (refresh || cached === undefined),
  );
  return { ...state, data: state.data ?? cached };
}
