// Reading one player's history: every page in the background, 50 games a request, so the total is
// known, the last page can be turned to and the champion view counts one complete list. A list
// drawn from the cache asks for the newest games first. While the shard's server is too busy for
// whole pages (it answers short ones), reading stops once the games read fill the page in view,
// whatever the filters leave of them: a sparse filter (五杀, MVP) would otherwise read the whole
// history a game at a time, against champ select's requests to the same server. 继续读取 then
// reads one more batch a press.
import type { HistorySource, MatchPage, MatchSummary } from "@winer/shared";
import { useCallback, useEffect, useRef, useState } from "react";

import type { HistoryList } from "../../lib/historyCache";
import type { AppStore } from "../../lib/store";

/** Games asked for at a time, the most one request returns. */
export const CHUNK = 50;

export interface Loaded {
  /** Every game so far, newest first; pages are cut from these. */
  games: MatchSummary[];
  /** Where the next request starts. */
  next: number;
  more: boolean;
  loading: boolean;
  error: unknown;
  source: HistorySource | null;
  /** Drawn from the cache: the newest games are asked for again before anything else. */
  stale: boolean;
  /** The last page held fewer games than asked while more remain: the server is too busy for
   *  whole pages. */
  short: boolean;
}

const NOTHING_YET: Loaded = {
  games: [],
  next: 0,
  more: true,
  loading: false,
  error: null,
  source: null,
  stale: false,
  short: false,
};

/** The newest page, read again over a list from the cache, when it reaches back into the list
 *  unchanged: the list with the new games on top (every later page has moved down by as many
 *  places, none when nothing came in) and the page's own rows for the games it holds, scored as
 *  the core scores them now (a row read before the client's champion list came was scored with the
 *  roles unknown); `null` when it does not, and the list starts over. */
export function mergeTop(
  before: { games: readonly MatchSummary[]; next: number },
  page: MatchPage,
): { games: MatchSummary[]; next: number; added: number[] } | null {
  const fresh = page.games;
  const same = fresh.every((game, index) => before.games[index]?.gameId === game.gameId);
  const top = same ? 0 : fresh.findIndex((game) => game.gameId === before.games[0]?.gameId);
  if (!same && top <= 0) return null;
  const rest = fresh.slice(top);
  if (!rest.every((game, index) => before.games[index]?.gameId === game.gameId)) return null;
  const added = fresh.slice(0, top);
  return {
    games: [...fresh, ...before.games.slice(rest.length)],
    next: before.next + added.length,
    added: added.map((game) => game.gameId),
  };
}

/** Whether a request may go out now: connected, nothing failed, something due, none on its way,
 *  and none whose answer this render has yet to show. An answer can land before the render of its
 *  own request has run its effects; that render still says the list is stale, and asking on its
 *  word would read the same page twice. The answer's own render says `loading: false`, and the
 *  effect looks again then. */
export function mayRead({
  connected,
  error,
  loading,
  due,
  inFlight,
}: {
  connected: boolean;
  /** The last request's failure, as this render shows it. */
  error: unknown;
  /** A request under way, as this render shows it. */
  loading: boolean;
  due: boolean;
  /** A request is on its way now, whatever the render shows. */
  inFlight: boolean;
}): boolean {
  return connected && !error && !inFlight && !loading && due;
}

export interface Reading {
  loaded: Loaded;
  /** A request is due or under way. */
  filling: boolean;
  /** Stopped for a busy server, the page in view being full: 继续读取 reads on. */
  paused: boolean;
  /** The games that came in on top of the cached list, newest first. */
  fresh: number[];
  /** One more batch past the pause. */
  readMore: () => void;
  /** Asks again after a failed request. */
  retry: () => void;
  /** Asks for the newest games again, as on a visit from the cache: a game has ended, or 刷新战绩.
   *  A first page that failed is asked for again. */
  refresh: () => void;
}

export function useReading({
  store,
  puuid,
  platformId,
  connected,
  kept,
  wanted,
}: {
  store: AppStore;
  puuid: string;
  platformId?: string;
  connected: boolean;
  /** The list as the page left it on the last visit. */
  kept: HistoryList | undefined;
  /** How many games, filtered or not, the view needs read before a busy server's pages stop:
   *  the page in view's last place, or everything for the champion view. */
  wanted: number;
}): Reading {
  const [loaded, setLoaded] = useState<Loaded>(() =>
    kept
      ? {
          ...NOTHING_YET,
          games: kept.games,
          next: kept.next,
          more: kept.more,
          source: kept.source,
          stale: true,
        }
      : NOTHING_YET,
  );
  // Batches asked for past the pause, one a press of 继续读取.
  const [extra, setExtra] = useState(0);
  const [fresh, setFresh] = useState<number[]>([]);
  const inFlight = useRef(false);
  // Refreshes asked for: one asked while a re-read of the newest games is on its way (begun before
  // the core let its copies go) is not answered by it, and reads again once it lands.
  const asks = useRef(0);
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const paused = loaded.short && loaded.more && loaded.games.length >= wanted;
  const due = loaded.stale || (loaded.more && (!paused || extra > 0));

  // One request at a time. The same newest games keep a cached list as it was; new ones go on top
  // of it, or start it over from them when the page does not reach back into it.
  useEffect(() => {
    if (
      !mayRead({
        connected,
        error: loaded.error,
        loading: loaded.loading,
        due,
        inFlight: inFlight.current,
      })
    )
      return;
    inFlight.current = true;
    const revalidating = loaded.stale;
    const asked = asks.current;
    const begin = revalidating ? 0 : loaded.next;
    const before = { games: loaded.games, next: loaded.next };
    if (!revalidating && paused) setExtra((n) => Math.max(0, n - 1));
    setLoaded((previous) => ({ ...previous, loading: true }));
    store.backend
      .call("get_match_history", {
        puuid,
        begin,
        count: CHUNK,
        ...(platformId ? { platformId } : {}),
      })
      .then((result) => {
        if (!mounted.current) return;
        const short = result.hasMore && result.next - begin < CHUNK;
        if (revalidating) {
          const merged = mergeTop(before, result);
          if (merged) {
            setLoaded((previous) => ({
              ...previous,
              games: merged.games,
              next: merged.next,
              loading: false,
              error: null,
              stale: asks.current !== asked,
            }));
            if (merged.added.length > 0) setFresh((before) => [...merged.added, ...before]);
            return;
          }
          const seen = new Set(before.games.map((game) => game.gameId));
          setLoaded({
            games: result.games,
            next: result.next,
            more: result.hasMore,
            loading: false,
            error: null,
            source: result.source,
            stale: asks.current !== asked,
            short,
          });
          setFresh(
            result.games.filter((game) => !seen.has(game.gameId)).map((game) => game.gameId),
          );
          return;
        }
        setLoaded((previous) => {
          const seen = new Set(previous.games.map((game) => game.gameId));
          return {
            games: [...previous.games, ...result.games.filter((game) => !seen.has(game.gameId))],
            next: result.next,
            more: result.hasMore,
            loading: false,
            error: null,
            source: result.source,
            // A refresh asked for meanwhile still comes.
            stale: previous.stale,
            short,
          };
        });
      })
      .catch((error: unknown) => {
        if (mounted.current) setLoaded((previous) => ({ ...previous, loading: false, error }));
      })
      .finally(() => {
        inFlight.current = false;
      });
  }, [
    connected,
    due,
    paused,
    loaded.error,
    loaded.next,
    loaded.stale,
    loaded.games,
    // A read that lands with a refresh still asked for changes nothing else this effect reads.
    loaded.loading,
    puuid,
    platformId,
    store,
  ]);

  // A failed request stops all reading: a press asks again too (the newest games, failed while
  // paused, are asked for first).
  const readMore = useCallback(() => {
    setLoaded((previous) => (previous.error ? { ...previous, error: null } : previous));
    setExtra((n) => n + 1);
  }, []);
  const retry = useCallback(() => setLoaded((previous) => ({ ...previous, error: null })), []);
  // Nothing read yet: the first page is on its way anyway, or is asked for again once it failed.
  // A history read to its end with no game in it is asked for again like any other.
  const refresh = useCallback(() => {
    asks.current += 1;
    setLoaded((previous) =>
      previous.games.length > 0 || !previous.more
        ? { ...previous, stale: true, error: null }
        : previous.error
          ? { ...previous, error: null }
          : previous,
    );
  }, []);
  return {
    loaded,
    filling: connected && !loaded.error && due,
    paused,
    fresh,
    readMore,
    retry,
    refresh,
  };
}
