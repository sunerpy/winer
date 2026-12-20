// 战绩 (DESIGN.md › History): one player's games as WeGame shows them, a 64px player strip and one
// filter bar over the list of games beside the selected one. From 932px of content width the page
// fills the window's height and the two panes scroll on their own; below, one column, where
// choosing a game swaps the list for it. What was shown is kept for the next visit (historyCache),
// the filters and the game selected with it. A player the history cache keeps (战绩缓存) is drawn
// from it at once, and with no client it is what the page shows, as of its last confirmation.
import { type ExportFormat, type MatchSummary, type StoredPlayer, riotId } from "@winer/shared";
import { ChevronLeft, ListFilter } from "lucide-react";
import {
  type RefObject,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { errorMessage } from "../lib/backend";
import { cx } from "../lib/cx";
import { useT } from "../lib/i18n";
import { useCatalog, useLive, useSettings, useStore } from "../lib/store";
import { useAsync } from "../lib/useAsync";
import { useNow } from "../lib/useNow";
import { type HistoryOrigin, useShell } from "../shell/navigation";
import { Button, Card, EmptyState, ErrorNote, Skeleton, Spinner, toast } from "../ui";
import { AbilityCard } from "./ability/AbilityCard";
import { ChampionTable } from "./history/ChampionTable";
import { historyFailure } from "./history/failure";
import {
  type Filters,
  NO_FILTERS,
  type Scope,
  awardsUnknown,
  dropWord,
  filtersFrom,
  matcher,
  narrowed,
  scopeParts,
  scopeWords,
  shareScope,
  since,
  suggestions,
  sums,
} from "./history/filters";
import { GameDetail } from "./history/GameDetail";
import { GameList, type ListNotice } from "./history/GameList";
import {
  DEFAULT_ROWS,
  type PageSize,
  edgeOf,
  pageCount,
  pageOf,
  readPageSize,
  rowsPerPage,
  savePageSize,
  stepFrom,
} from "./history/paging";
import { PICK_LIMIT, keepShown, pickPage, pickedGames, togglePick } from "./history/picking";
import { type Found, PlayerStrip } from "./history/PlayerStrip";
import { clock } from "./history/clock";
import { regionArgs } from "./history/regions";
import { useReading } from "./history/reading";
import { type ExportWords, championRows, exportStem, gamesCsv, gamesJson } from "./history/records";
import { ShareDialog, type ShareKind } from "./history/share/ShareDialog";
import { Toolbar, type View } from "./history/Toolbar";

/** Content width from which the list and the selected game sit side by side: the 288px list, the
 *  12px gap and a scoreboard of 632px, whose player column then keeps 104px (design-spec.json). */
const SIDE_BY_SIDE = 932;
/** Content width from which the list is 320px wide and the search a field. */
const WIDE = 1200;
/** The page body's widest content, 1280px less 24px either side: assumed until measured. */
const FULLEST = 1232;

/** The page body's content width, measured before anything is painted and again on every
 *  change; the 字号 setting zooms the window, which CSS pixels already account for. */
function useContentWidth(frame: RefObject<HTMLDivElement | null>): number {
  const [width, setWidth] = useState(FULLEST);
  useLayoutEffect(() => {
    const element = frame.current;
    if (!element) return undefined;
    const apply = (value: number) => {
      if (value > 0) setWidth(value);
    };
    const style = getComputedStyle(element);
    apply(element.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight));
    if (typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(([entry]) => apply(entry?.contentRect.width ?? 0));
    observer.observe(element);
    return () => observer.disconnect();
  }, [frame]);
  return width;
}

interface ViewProps {
  puuid: string;
  /** The route's own player: none for the user's own history. */
  routed?: string;
  viewer: string;
  connected: boolean;
  /** With no client: the history cache has the account's history, and these players kept. */
  stored?: StoredPlayer[];
  platformId?: string;
  current: string;
  regions?: string[];
  riotId?: string;
  isMe: boolean;
  /** A game to select on arrival. */
  gameId?: number;
  /** Only from Overview's most-played champions. */
  championId?: number;
  from?: HistoryOrigin;
  /** A jump to one of 更多's rows, counted: each one shows the list and opens the popover. */
  openMore?: number;
  /** 赛后战报's 更多, counted: each one selects `gameId` and opens 分享这一局 on it. */
  openShare?: number;
  split: boolean;
  wide: boolean;
  frame: RefObject<HTMLDivElement | null>;
}

/** One player's history: everything below the strip belongs to the player, so another one starts
 *  it over (the page keys it by player). */
function HistoryView({
  puuid,
  routed,
  viewer,
  connected,
  stored,
  platformId,
  current,
  regions,
  riotId: searched,
  isMe,
  gameId,
  championId,
  from,
  openMore,
  openShare,
  split,
  wide,
  frame,
}: ViewProps) {
  const t = useT();
  const store = useStore();
  const catalog = useCatalog();
  const { navigate } = useShell();
  const hideCustom = useSettings().history.hideCustomGames;
  // Minutes are enough for 今天 and 近 7 天.
  const now = useNow(60_000);
  const scope = useMemo<Scope>(() => ({ hideCustom, now }), [hideCustom, now]);
  const listId = useId();
  const shareId = useId();
  const listTop = useRef<HTMLDivElement>(null);

  // Where the list was left on the last visit, if it was this account's. The route's game comes
  // first: filters left that would hide it give way.
  const [kept] = useState(() => store.history.list(viewer, puuid, platformId));
  const [filters, setFiltersNow] = useState<Filters>(() => {
    // A form can reach beyond the first page. A busy server may not send the champion's
    // game until the user asks for another batch. Never show an unrelated game in its place.
    if (championId !== undefined) return { ...NO_FILTERS, champion: championId };
    const left = filtersFrom(kept);
    const routed = kept?.games.find((entry) => entry.gameId === gameId);
    return routed && !matcher(left, scope, "hideCustom")(routed) ? NO_FILTERS : left;
  });
  const [view, setView] = useState<View>("games");
  const [size, setSizeNow] = useState<PageSize>(readPageSize);
  const [fit, setFit] = useState(DEFAULT_ROWS);
  // The game selected decides the page; a page turned to before its games are read waits in
  // `page`, and its first game is selected once they are.
  const [selection, setSelection] = useState<{ selected: number | null; page: number | null }>(
    () => ({ selected: gameId ?? kept?.selected ?? null, page: null }),
  );
  // Whether the user chose a game (a route's game counts, and one left selected that was not the
  // newest): new games found on top select the newest only for a user who did not.
  const touched = useRef(
    gameId !== undefined || (kept?.selected != null && kept.selected !== kept.games[0]?.gameId),
  );
  // The route's game until it is shown or known not to come: a list from the cache is read again
  // first, and the game may be one of the newest. Any choice of the user's lets it go.
  const arriving = useRef(gameId);
  // One column opens on the route's game; side by side it is shown anyway. The width is not
  // measured yet on the first render, so this does not ask which layout it is.
  const [drilled, setDrilled] = useState(gameId !== undefined);
  // 更多's popover, opened by a jump to one of its rows as well as by its button.
  const [more, setMore] = useState(false);
  const [share, setShare] = useState<ShareKind | null>(null);
  // 赛后战报's 更多: the game 分享这一局 opened on, whichever is selected, and the report's own line
  // of it, which stands in while the list does not hold the game (still reading, or a busy server).
  const [sharing, setSharing] = useState<number | null>(null);
  const [reported, setReported] = useState<MatchSummary | null>(null);
  const [seen, setSeen] = useState<ReadonlySet<number>>(() => new Set());
  // One column: where the page was left for a game, and the game, for going back.
  const left = useRef<{ at: number; game: number | null } | null>(null);
  // One column: the back bar and the game, and whether the list has just opened one.
  const opened = useRef<HTMLDivElement>(null);
  const opening = useRef(false);

  const perPage = rowsPerPage(size, fit, !split);
  const selected = selection.selected;
  const passing = useMemo(() => matcher(filters, scope), [filters, scope]);

  const [wanted, setWanted] = useState(perPage);
  const reading = useReading({
    store,
    puuid,
    platformId,
    connected,
    stored: stored !== undefined,
    kept,
    wanted,
  });
  const { loaded } = reading;
  const games = loaded.games;
  const shown = useMemo(() => games.filter(passing), [games, passing]);
  const index = selected === null ? -1 : shown.findIndex((game) => game.gameId === selected);
  const pages = pageCount(shown.length, perPage);
  let page = selection.page ?? (index >= 0 ? pageOf(index, perPage) : 1);
  if (!loaded.more) page = Math.min(page, pages);
  const visible = shown.slice((page - 1) * perPage, page * perPage);
  const game = index >= 0 ? (shown[index] ?? null) : null;

  // A busy server's pages stop once the games read fill the page in view; the champion view
  // counts every game.
  const need = view === "champions" ? Number.POSITIVE_INFINITY : page * perPage;
  useEffect(() => setWanted(need), [need]);

  // A selection the filters no longer show gives way to the first game they leave; a page turned
  // to selects its first game once it is read, or the last one there is once nothing more comes.
  // The route's game is waited for while the newest games are read again, and filters left from
  // the last visit give way to it once it is read.
  const filling = reading.filling;
  useEffect(() => {
    if (selection.page !== null) {
      const first = edgeOf(shown, selection.page, perPage, "first");
      if (first !== null) setSelection({ selected: first, page: null });
      else if (!loaded.more)
        setSelection({ selected: shown.at(-1)?.gameId ?? selection.selected, page: null });
      return;
    }
    const routed = arriving.current;
    if (routed !== undefined) {
      const found = games.find((entry) => entry.gameId === routed);
      if (!found && loaded.stale && filling) return;
      arriving.current = undefined;
      if (found && index < 0 && !matcher(filters, scope, "hideCustom")(found)) {
        setFiltersNow(NO_FILTERS);
        return;
      }
    }
    if (shown.length > 0 && index < 0)
      setSelection({ selected: shown[0]?.gameId ?? null, page: null });
  }, [shown, index, selection, perPage, loaded.more, loaded.stale, filling, games, filters, scope]);

  // A game over is a new game on top of the history: the newest are read again, the ability
  // card's too (`ended`).
  const phase = useLive((snapshot) => snapshot.phase);
  const lastPhase = useRef(phase);
  const { refresh } = reading;
  const [ended, setEnded] = useState(0);
  useEffect(() => {
    if (phase === "EndOfGame" && lastPhase.current !== "EndOfGame") {
      refresh();
      setEnded((count) => count + 1);
    }
    lastPhase.current = phase;
  }, [phase, refresh]);

  // 刷新战绩: the core keeps the newest page and the record for a while (a game over lets them
  // go), so it lets this player's go first, failed or not; then the same read as after a game,
  // and the strip's record again. Until that read is done the button turns and waits; one that
  // found nothing new says so, new games have their notice and a failure its own. A first page
  // that had failed is simply read again: the games are the news.
  const [refreshes, setRefreshes] = useState(0);
  const [asked, setAsked] = useState<{
    fresh: number;
    /** Something was read before: the newest games are read again. */
    had: boolean;
    /** The core has let go, the read is asked for. */
    reading: boolean;
  } | null>(null);
  const pressRefresh = useCallback(() => {
    setAsked({
      fresh: reading.fresh.length,
      had: games.length > 0 || !loaded.more,
      reading: false,
    });
    void store.backend
      .call("refresh_player", { puuid, ...regionArgs(platformId) })
      .catch((error: unknown) => toast(errorMessage(error), "danger"))
      .then(() => {
        setAsked((before) => before && { ...before, reading: true });
        setRefreshes((count) => count + 1);
        refresh();
      });
  }, [store, puuid, platformId, reading.fresh.length, games.length, loaded.more, refresh]);
  useEffect(() => {
    // A re-read that failed leaves the list stale until 重试: the press is over all the same.
    if (asked === null || !asked.reading || loaded.loading) return;
    if (loaded.stale && !loaded.error) return;
    // The first page, still to come.
    if (games.length === 0 && loaded.more && !loaded.error) return;
    setAsked(null);
    if (asked.had && !loaded.error && reading.fresh.length <= asked.fresh)
      toast(t("history.upToDate"), "ok");
  }, [
    asked,
    games.length,
    loaded.stale,
    loaded.loading,
    loaded.more,
    loaded.error,
    reading.fresh.length,
    t,
  ]);

  // New games on top of a list from the cache: the newest is selected for a user who had not
  // chosen one; a row stays marked until it has been looked at.
  const fresh = reading.fresh;
  useEffect(() => {
    if (fresh.length > 0 && !touched.current)
      setSelection({ selected: fresh[0] ?? null, page: null });
  }, [fresh]);
  useEffect(() => {
    if (selected !== null && fresh.includes(selected) && !seen.has(selected))
      setSeen((before) => new Set(before).add(selected));
  }, [selected, fresh, seen]);
  const marked = useMemo(() => new Set(fresh.filter((id) => !seen.has(id))), [fresh, seen]);

  // Kept for the next visit: the games, the filters and the game selected.
  useEffect(() => {
    if (games.length === 0 && loaded.more) return;
    store.history.putList(
      viewer,
      puuid,
      {
        games,
        next: loaded.next,
        more: loaded.more,
        source: loaded.source,
        page,
        filter: filters.mode,
        result: filters.result,
        awards: [...filters.awards],
        champion: filters.champion,
        time: filters.time,
        highlights: [...filters.highlights],
        selected,
      },
      platformId,
    );
  }, [
    games,
    loaded.next,
    loaded.more,
    loaded.source,
    page,
    filters,
    selected,
    puuid,
    viewer,
    store,
    platformId,
  ]);

  const select = useCallback((next: number | null) => {
    touched.current = true;
    arriving.current = undefined;
    setSelection({ selected: next, page: null });
  }, []);
  const mainOf = () => frame.current?.closest("main") ?? null;
  // One column: a game replaces the list, where the page was left is where Esc goes back to.
  const drill = (next: number) => {
    select(next);
    if (split) return;
    left.current = { at: mainOf()?.scrollTop ?? 0, game: next };
    opening.current = true;
    setDrilled(true);
  };
  const undrill = useCallback(() => {
    if (left.current) left.current.game = selected;
    setDrilled(false);
  }, [selected]);
  // Back in the list: where it was left, the focus on the game it was left for.
  useLayoutEffect(() => {
    const back = left.current;
    if (drilled || !back) return;
    left.current = null;
    const main = frame.current?.closest("main");
    if (main) main.scrollTop = back.at;
    frame.current
      ?.querySelector<HTMLElement>(`[data-game="${back.game ?? ""}"] button`)
      ?.focus({ preventScroll: true });
  }, [drilled, frame]);
  useEffect(() => {
    if (split || !drilled || share) return undefined;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) undrill();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [split, drilled, share, undrill]);
  // A game opened from the list: shown from its top, the back bar's, the focus on 返回列表 (the row
  // clicked went with the list). Taller than the window, the game would not move with `nearest`.
  const showing = drilled && !split && game !== null;
  useLayoutEffect(() => {
    const element = opened.current;
    if (!showing || !opening.current || !element) return;
    opening.current = false;
    element.scrollIntoView?.({ block: "start" });
    element.querySelector("button")?.focus({ preventScroll: true });
  }, [showing]);

  // A jump to one of 更多's rows: the list again (the other views and a game opened in one column
  // draw no 更多), the popover open, and the shell lights the row once it is drawn. The game left
  // stays selected, without taking the focus back from the popover.
  useEffect(() => {
    if (openMore === undefined) return;
    left.current = null;
    setView("games");
    setDrilled(false);
    setMore(true);
  }, [openMore]);

  // 赛后战报's 更多: the game selected (the list waits for it as for any route's game) and 分享这一局
  // opened on it; the report's line is asked for at once, in case the list does not hold it.
  useEffect(() => {
    if (openShare === undefined || gameId === undefined) return undefined;
    touched.current = true;
    arriving.current = gameId;
    setSelection({ selected: gameId, page: null });
    setView("games");
    setDrilled(true);
    setSharing(gameId);
    setShare("match");
    let live = true;
    store.backend.call("get_post_game").then(
      (report) => {
        if (live && report?.game.gameId === gameId) setReported(report.game);
      },
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [openShare, gameId, store]);
  const shared =
    sharing === null
      ? game
      : (games.find((entry) => entry.gameId === sharing) ??
        (reported?.gameId === sharing ? reported : null));

  const step = (delta: number) => {
    const next = stepFrom(shown, selected, delta);
    if (next !== null) select(next);
  };
  const turn = (target: number) => {
    touched.current = true;
    arriving.current = undefined;
    const first = edgeOf(shown, target, perPage, "first");
    setSelection(first !== null ? { selected: first, page: null } : { selected, page: target });
    if (!split) listTop.current?.scrollIntoView?.({ block: "nearest" });
  };
  const setFilters = (next: Filters) => {
    arriving.current = undefined;
    setFiltersNow(next);
    setSelection((before) => ({ selected: before.selected, page: null }));
  };
  const setSize = (next: PageSize) => {
    setSizeNow(next);
    savePageSize(next);
    setSelection((before) => ({ selected: before.selected, page: null }));
  };
  const setHideCustom = (next: boolean) => {
    store
      .updateSettings((settings) => ({
        ...settings,
        history: { ...settings.history, hideCustomGames: next },
      }))
      .catch((error: unknown) => toast(errorMessage(error), "danger"));
  };

  // 多选: games picked for one card, ten at most, kept across pages. A click picks a game and shows
  // it, so the detail is the game in focus; a filter change drops the picks it no longer shows;
  // leaving the mode lets them all go.
  const [picking, setPicking] = useState(false);
  const [picks, setPicks] = useState<ReadonlySet<number>>(() => new Set());
  useEffect(() => setPicks((before) => keepShown(before, shown)), [shown]);
  const picked = useMemo(() => pickedGames(shown, picks), [shown, picks]);
  const full = () => toast(t("history.pick.full", { n: PICK_LIMIT }));
  const pick = {
    on: picking,
    picked: picks,
    count: picked.length,
    onMode: (on: boolean) => {
      setPicking(on);
      setPicks(new Set());
    },
    onToggle: (id: number) => {
      select(id);
      const entry = shown.find((candidate) => candidate.gameId === id);
      const next = entry ? togglePick(picks, entry) : picks;
      if (next === "full") full();
      else setPicks(next);
    },
    onPage: () => {
      const next = pickPage(picks, visible);
      setPicks(next.picked);
      if (next.full) full();
    },
    onClear: () => setPicks(new Set()),
    onShare: () => setShare("picked"),
  };

  // What the filters leave, in numbers and in words.
  const totals = useMemo(() => sums(shown), [shown]);
  const championName =
    filters.champion !== null ? catalog?.champions.get(filters.champion)?.shortName : undefined;
  const parts = scopeParts(filters, t, championName);
  const hidden = useMemo(
    () =>
      hideCustom
        ? games.filter(
            (entry) => entry.kind === "custom" && matcher(filters, scope, "hideCustom")(entry),
          ).length
        : 0,
    [games, filters, scope, hideCustom],
  );
  const words =
    scopeWords(parts, shown.length, totals.remakes, t) +
    (loaded.more ? `；${t("history.scopeReading")}` : "");
  // A time range is complete once the oldest game read is older than its start: its sums, export
  // and share need not wait for the rest.
  const oldest = games.at(-1);
  const complete =
    !loaded.more ||
    (filters.time !== "all" && oldest !== undefined && oldest.startedAt < since(filters.time, now));
  const blocked =
    shown.length === 0 ? t("history.emptyFiltered") : complete ? null : t("history.exportLater");

  const from1 = (page - 1) * perPage + 1;
  const count = loaded.more
    ? t("history.readSoFar", { n: games.length })
    : t("history.total", { n: shown.length });
  const range =
    visible.length > 0
      ? `${t("history.range", { from: from1, to: from1 + visible.length - 1 })} · ${count}`
      : count;
  const rangeTitle = [
    narrowed(filters) ? t("history.scopeFrom", { n: games.length }) : null,
    hidden > 0 ? t("history.scopeHidden", { n: hidden }) : null,
  ]
    .filter(Boolean)
    .join("；");

  const failure = loaded.error ? historyFailure(loaded.error, t) : null;
  // The history cache's copy: when its top was last confirmed, said where it could not be now.
  const asOf =
    loaded.checkedAt !== null && loaded.unconfirmed && (!connected || !loaded.stale)
      ? clock(loaded.checkedAt, Date.now())
      : null;
  const offlineNotice: ListNotice = loaded.partial
    ? {
        tone: "info",
        text: t("history.notice.offlineKept", { n: games.length }),
        title: t("history.offlineKept", { n: games.length }),
      }
    : loaded.checkedAt !== null
      ? {
          tone: "info",
          text: t("history.notice.offlineStored"),
          title: asOf ? `${t("history.asOfOffline")} ${asOf}` : t("history.offlineStore"),
        }
      : { tone: "info", text: t("history.notice.offline"), title: t("history.offline") };
  const notice: ListNotice | null =
    failure && games.length > 0 && !loaded.stale
      ? {
          tone: "danger",
          text: t("history.notice.olderFailed"),
          title: [failure.title, failure.detail].filter(Boolean).join(" · "),
          action: { label: t("common.retry"), onClick: reading.retry },
        }
      : reading.paused
        ? {
            tone: "warning",
            text: t("history.notice.busy"),
            title: t("history.paused", { n: games.length }),
            action: { label: t("history.notice.readMore"), onClick: reading.readMore },
          }
        : failure && games.length > 0
          ? {
              tone: "warning",
              text: t("history.notice.staleTop"),
              title: t("history.refreshFailed"),
              action: { label: t("common.retry"), onClick: reading.retry },
            }
          : connected && asOf !== null && games.length > 0
            ? {
                tone: "warning",
                text: t("history.notice.staleTop"),
                title: t("history.staleTopKept", { time: asOf }),
                action: { label: t("common.retry"), onClick: refresh },
              }
            : loaded.source === "client"
              ? {
                  tone: "info",
                  text: t("history.notice.clientOnly"),
                  title: t("history.clientOnly"),
                }
              : !connected
                ? offlineNotice
                : marked.size > 0
                  ? {
                      tone: "info",
                      text: t("history.notice.newGames", { n: marked.size }),
                      action: {
                        label: t("history.notice.view"),
                        onClick: () => {
                          setSeen(new Set(fresh));
                          if (fresh[0] !== undefined) select(fresh[0]);
                        },
                      },
                    }
                  : null;

  // The games as the filters leave them into a file in Downloads, the player's own lines.
  const exportGames = async (format: ExportFormat) => {
    const words: ExportWords = {
      header: t("history.exportHeader").split(","),
      champion: (id) => catalog?.champions.get(id)?.name ?? String(id),
      queue: (entry) => catalog?.queues.get(entry.queueId)?.name ?? entry.gameMode,
      result: (entry) =>
        entry.line.remake
          ? t("history.result.remake")
          : entry.line.win
            ? t("history.result.win")
            : t("history.result.loss"),
    };
    const contents = format === "csv" ? gamesCsv(shown, words) : gamesJson(shown, words);
    const name =
      riotId(store.history.summary(viewer, puuid, platformId)?.name ?? null) || puuid.slice(0, 8);
    try {
      const file = await store.backend.call("save_export", {
        stem: exportStem(
          t("history.exportPrefix"),
          parts.length > 0 ? `${name} ${parts.join(" ")}` : name,
          new Date(),
        ),
        format,
        contents,
      });
      toast(t("history.exported", { name: file }), "ok");
    } catch (error) {
      toast(errorMessage(error), "danger");
    }
  };

  const openPlayer = (other: string) => {
    if (!game) return;
    const name =
      store.history.summary(viewer, puuid, platformId)?.name?.gameName ?? t("common.hidden");
    navigate({
      page: "history",
      puuid: other,
      ...regionArgs(platformId),
      from: {
        ...(routed ? { puuid: routed } : {}),
        ...regionArgs(platformId),
        ...(regions ? { regions } : {}),
        ...(searched ? { riotId: searched } : {}),
        gameId: game.gameId,
        name,
      },
    });
  };
  const back = from
    ? {
        name: from.name,
        onBack: () =>
          navigate({
            page: "history",
            ...(from.puuid ? { puuid: from.puuid } : {}),
            ...regionArgs(from.platformId),
            ...(from.regions ? { regions: from.regions } : {}),
            ...(from.riotId ? { riotId: from.riotId } : {}),
            gameId: from.gameId,
          }),
      }
    : undefined;

  const awardsLocked = awardsUnknown(games, loaded.source);
  const waiting = games.length === 0 && (reading.filling || loaded.loading);
  const offered = useMemo(
    () => (shown.length === 0 && games.length > 0 ? suggestions(games, filters, scope) : []),
    [shown.length, games, filters, scope],
  );
  const empty = (() => {
    // No client, and the history cache does not keep this player.
    if (!connected && loaded.halted && games.length === 0)
      return (
        <EmptyState compact title={t("history.offlineEmpty")}>
          {stored ? t("history.offlineStore") : t("history.offline")}
        </EmptyState>
      );
    if (failure && games.length === 0)
      return <ErrorNote {...failure} retryLabel={t("common.retry")} onRetry={reading.retry} />;
    if (loaded.more && (reading.filling || loaded.loading))
      return (
        <div aria-busy className="flex flex-col gap-1">
          <p className="px-2 py-1.5 text-[12px] text-fg-muted">
            {t("history.readingOlder", { n: games.length })}
          </p>
          {[0, 1, 2].map((key) => (
            <Skeleton key={key} className="h-[52px] w-full" />
          ))}
        </div>
      );
    // A page past the games the filters leave, the rest not read: paused for a busy server, a
    // failed request, no client. The pages before it do have games.
    if (loaded.more && shown.length > 0)
      return (
        <EmptyState
          compact
          title={t("history.readingOlder", { n: games.length })}
          actions={
            connected ? (
              <Button size="sm" onClick={failure ? reading.retry : reading.readMore}>
                {failure ? t("common.retry") : t("history.notice.readMore")}
              </Button>
            ) : undefined
          }
        >
          {connected ? undefined : t("history.offlinePartial")}
        </EmptyState>
      );
    if (games.length === 0) return <EmptyState compact title={t("history.empty")} />;
    if (shown.length === 0 && hidden > 0 && !narrowed(filters))
      return (
        <EmptyState
          compact
          title={t("history.emptyHidden")}
          actions={
            <Button size="sm" onClick={() => setHideCustom(false)}>
              {t("history.showCustom")}
            </Button>
          }
        />
      );
    return (
      <EmptyState
        compact
        icon={ListFilter}
        title={t("history.emptyFiltered")}
        actions={
          narrowed(filters) ? (
            <span className="flex flex-wrap justify-center gap-2">
              {offered.map((entry) => (
                <Button
                  key={JSON.stringify(entry.drop)}
                  size="sm"
                  onClick={() => setFilters(entry.filters)}
                >
                  {t("history.suggestRemove", {
                    name: dropWord(entry.drop, filters, t, championName),
                    n: entry.gain,
                  })}
                </Button>
              ))}
              <Button size="sm" onClick={() => setFilters(NO_FILTERS)}>
                {t("history.filter.clear")}
              </Button>
            </span>
          ) : undefined
        }
      >
        {t("history.emptyFilteredHint", { n: games.length })}
      </EmptyState>
    );
  })();

  const list = (
    <GameList
      visible={visible}
      selected={selected}
      fresh={marked}
      page={page}
      pages={pages}
      perPage={perPage}
      canNext={page < pages || (loaded.more && shown.length >= page * perPage)}
      more={loaded.more}
      filling={reading.filling}
      waiting={waiting}
      range={range}
      local={
        // While a list drawn from the history cache is confirmed with the server.
        reading.filling && loaded.stale && loaded.local !== null && connected
          ? t("history.localTitle", { n: games.length, ms: loaded.local, check: 10 })
          : null
      }
      rangeTitle={rangeTitle}
      notice={notice}
      totals={totals}
      awards={!awardsLocked}
      scope={words}
      empty={empty}
      size={size}
      fit={fit}
      flow={!split}
      wide={wide}
      listId={listId}
      exportable={blocked}
      onPick={drill}
      onStep={step}
      onTurn={turn}
      onEdge={(edge) => {
        const id = edgeOf(shown, page, perPage, edge);
        if (id !== null) select(id);
      }}
      onEnter={() => document.getElementById(shareId)?.focus()}
      onSize={setSize}
      onFit={setFit}
      onExport={(format) => void exportGames(format)}
      onShareRecent={() => setShare("record")}
      pick={pick}
    />
  );
  const detail = (
    <GameDetail
      game={game}
      filteredOut={shown.length === 0 && games.length > 0}
      viewer={viewer}
      puuid={puuid}
      connected={connected}
      stored={stored !== undefined}
      platformId={platformId}
      flow={!split}
      shareId={shareId}
      onShare={() => setShare("match")}
      onPlayer={openPlayer}
      onNewer={index > 0 ? () => step(-1) : undefined}
      onOlder={index >= 0 && index < shown.length - 1 ? () => step(1) : undefined}
      onEscape={() => document.getElementById(listId)?.focus()}
    />
  );

  // The champion view: every champion's games among those read, mode, time and the custom-game
  // setting applied; a row narrows the games to that champion.
  const counted = useMemo(
    () => games.filter(matcher({ ...NO_FILTERS, mode: filters.mode, time: filters.time }, scope)),
    [games, filters.mode, filters.time, scope],
  );
  const champions = useMemo(
    () => (loaded.more ? [] : championRows(counted)),
    [loaded.more, counted],
  );
  const pickChampion = (championId: number) => {
    const next = { ...filters, champion: championId };
    setFilters(next);
    setView("games");
    const newest = games.find(matcher(next, scope));
    if (newest) select(newest.gameId);
  };
  const championView = (
    <Card
      padding="none"
      className={cx("flex flex-col overflow-hidden", split && "min-h-0 flex-1")}
      aria-label={t("history.champions")}
    >
      <p className="flex h-10 shrink-0 items-center border-b border-border px-3 text-[12px] text-fg-muted">
        {loaded.more
          ? t("history.loadingAll", { n: games.length })
          : t("history.counted", { n: counted.filter((entry) => !entry.line.remake).length })}
      </p>
      {loaded.more ? (
        loaded.error ? (
          <ErrorNote
            {...historyFailure(loaded.error, t)}
            retryLabel={t("common.retry")}
            onRetry={reading.retry}
          />
        ) : connected ? (
          <div className="flex items-center justify-center gap-2 py-6 text-[12px] text-fg-muted">
            <Spinner size={16} label={t("common.loading")} />
            {t("history.loadingAll", { n: games.length })}
          </div>
        ) : (
          <EmptyState compact title={t("history.offlinePartial")} />
        )
      ) : champions.length > 0 ? (
        <ChampionTable rows={champions} fill={split} onPick={pickChampion} />
      ) : (
        <EmptyState compact title={t("history.emptyFilter")} />
      )}
    </Card>
  );

  // 能力评价 of the player shown, in place of the list and the game; the strip's refresh and a game
  // over read it again too (each only adds to the key).
  const abilityView = (
    <div className={cx(split && "min-h-0 flex-1 overflow-y-auto")}>
      <AbilityCard
        puuid={puuid}
        platformId={platformId}
        isMe={isMe}
        refreshKey={refreshes + ended}
      />
    </div>
  );

  return (
    <>
      <PlayerStrip
        puuid={puuid}
        viewer={viewer}
        connected={connected}
        stored={stored}
        asOf={asOf === null ? null : loaded.checkedAt}
        platformId={platformId}
        current={current}
        regions={regions}
        isMe={isMe}
        inlineSearch={wide}
        flow={!split}
        back={back}
        refresh={{ refreshes, busy: asked !== null, onRefresh: pressRefresh }}
        onMine={() => navigate({ page: "history" })}
        onRegion={(region) =>
          navigate({
            page: "history",
            puuid,
            ...(region.toUpperCase() === current.toUpperCase() ? {} : { platformId: region }),
            ...(regions ? { regions } : {}),
            ...(searched ? { riotId: searched } : {}),
          })
        }
        onFound={(found: Found) =>
          navigate({
            page: "history",
            puuid: found.puuid,
            ...regionArgs(found.platformId),
            ...(found.regions ? { regions: found.regions } : {}),
            ...(found.riotId ? { riotId: found.riotId } : {}),
          })
        }
      />
      {/* A game opened in one column has its own way back; the other views keep the toolbar. */}
      {!(view === "games" && drilled && !split && game) && (
        <Toolbar
          games={games}
          filters={filters}
          scope={scope}
          hidden={hidden}
          noAwards={awardsLocked}
          view={view}
          flow={!split}
          more={more}
          onMore={setMore}
          onFilters={setFilters}
          onHideCustom={setHideCustom}
          onView={setView}
        />
      )}
      {view === "ability" ? (
        abilityView
      ) : view === "champions" ? (
        championView
      ) : split ? (
        <div
          className={cx(
            "grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)] gap-3",
            wide ? "grid-cols-[320px_minmax(0,1fr)]" : "grid-cols-[288px_minmax(0,1fr)]",
          )}
        >
          {list}
          {detail}
        </div>
      ) : drilled && game ? (
        <div ref={opened} className="flex scroll-mt-2 flex-col gap-2">
          <div className="flex h-10 shrink-0 items-center gap-2">
            <Button size="sm" variant="ghost" icon={ChevronLeft} onClick={undrill}>
              {t("history.backToList")}
            </Button>
            <span className="mono text-[11px] text-fg-subtle">
              {t("history.positionOf", { n: index + 1, total: shown.length })}
            </span>
            <span className="ml-auto text-[11px] text-fg-subtle">{t("history.backToListKey")}</span>
          </div>
          {detail}
        </div>
      ) : (
        <div>
          {/* The list's top, a mark short enough for `nearest` to bring back into view when a
              page turns, as the old page's toolbar row was; the list is taller than the window. */}
          <div ref={listTop} className="scroll-mt-2" />
          {list}
        </div>
      )}
      <ShareDialog
        kind={share}
        onClose={() => {
          setShare(null);
          setSharing(null);
        }}
        puuid={puuid}
        platformId={platformId}
        isMe={isMe}
        game={shared}
        games={shown}
        scope={shareScope(parts, totals.games, shown.length, t)}
        champion={filters.champion}
        picked={picked}
        awardsKnown={!awardsLocked}
      />
    </>
  );
}

export function HistoryPage({
  puuid: requested,
  platformId,
  regions: searched,
  riotId,
  openMore,
  openShare,
}: {
  puuid?: string;
  platformId?: string;
  regions?: string[];
  riotId?: string;
  /** A jump to one of 更多's rows, counted (`Route`'s `open`). */
  openMore?: number;
  /** 赛后战报's 更多, counted (`Route`'s `share`). */
  openShare?: number;
}) {
  const t = useT();
  const store = useStore();
  const { navigate, route } = useShell();
  // The game to open and the way back come with the route itself.
  const arrival = route.page === "history" ? route : undefined;
  const me = useLive((snapshot) => snapshot.me?.puuid);
  const connected = useLive((snapshot) => snapshot.connection.status === "connected");
  const current = useLive((snapshot) =>
    snapshot.connection.status === "connected" ? snapshot.connection.platformId : "",
  );
  const frame = useRef<HTMLDivElement>(null);
  const width = useContentWidth(frame);
  const split = width >= SIDE_BY_SIDE;
  const wide = width >= WIDE;
  // With no client: the account the history cache shows, the last one connected, and the players
  // it kept most recently shown (the search's 本机保存的玩家).
  const offline = useAsync(
    () => store.backend.call("get_offline_history"),
    [store, connected],
    !connected,
  );
  const kept = connected ? null : (offline.data ?? null);
  useEffect(() => {
    if (kept) store.history.adopt(kept.viewer);
  }, [store, kept]);
  // History: what is drawn belongs to the signed-in account; another one starts the page over.
  const viewer = me ?? store.history.viewer ?? kept?.viewer ?? "";
  const puuid = requested ?? me ?? (viewer || undefined);
  const cached = Boolean(
    puuid &&
    viewer &&
    (store.history.summary(viewer, puuid, platformId) ||
      store.history.list(viewer, puuid, platformId)),
  );
  // Found on the connected region: whether the account plays on others too is asked afterwards,
  // and its answer is taken only while the page still shows the player it was asked for.
  const [elsewhere, setElsewhere] = useState<{ key: string; regions: string[] } | null>(null);
  const asking = `${puuid ?? ""}\n${riotId ?? ""}`;
  useEffect(() => {
    if (!connected || !puuid || !riotId || platformId || searched || !current) return;
    let live = true;
    store.backend.call("get_player_regions", { riotId }).then(
      (others) => {
        if (live && others.length > 0) setElsewhere({ key: asking, regions: [current, ...others] });
      },
      () => {},
    );
    return () => {
      live = false;
    };
  }, [store, connected, puuid, riotId, platformId, searched, current, asking]);
  const regions = searched ?? (elsewhere?.key === asking ? elsewhere.regions : undefined);
  const shown = puuid && (connected || cached || kept) ? puuid : undefined;
  return (
    <div
      ref={frame}
      className={cx(
        "@container mx-auto flex w-full max-w-(--page-limit) flex-col gap-3 px-6",
        shown && split ? "h-full min-h-[520px] pt-4 pb-4" : "pt-5 pb-8",
      )}
    >
      {shown ? (
        <HistoryView
          key={`${viewer}:${platformId ?? ""}:${shown}`}
          puuid={shown}
          routed={requested}
          viewer={viewer}
          connected={connected}
          stored={kept?.players}
          platformId={platformId}
          current={current}
          regions={regions}
          riotId={riotId}
          isMe={!platformId && (shown === me || (!connected && shown === viewer))}
          gameId={arrival?.gameId}
          championId={arrival?.championId}
          from={arrival?.from}
          openMore={openMore}
          openShare={openShare}
          split={split}
          wide={wide}
          frame={frame}
        />
      ) : (
        <>
          <PlayerStrip
            viewer={viewer}
            connected={connected}
            stored={kept?.players}
            current={current}
            isMe
            inlineSearch={wide}
            flow={!split}
            onMine={() => navigate({ page: "history" })}
            onRegion={() => undefined}
            onFound={(found) =>
              navigate({
                page: "history",
                puuid: found.puuid,
                ...regionArgs(found.platformId),
                ...(found.regions ? { regions: found.regions } : {}),
                ...(found.riotId ? { riotId: found.riotId } : {}),
              })
            }
          />
          {!connected && (
            <Card>
              <EmptyState compact title={t("history.offlineEmpty")}>
                {t("history.offline")}
              </EmptyState>
            </Card>
          )}
        </>
      )}
    </div>
  );
}
