// The 对局 page's analysis board (对局分析), laid out as the user chooses (`boardLayout.ts`): 单排, one
// team at a time behind a switch (the default), or 并排对比, both teams side by side, the seats on
// one row a pair: the user's team on the left and the enemy on the right, a spectator's blue side
// left and red right. 并排对比 needs a board with room for two readable columns and two sides with
// players on both; narrower it is disabled and the board shows one team, and with one team there is
// no layout to choose. Either way each team's seats move by their handle, with the pointer or the
// keyboard, for this game only (`seatOrder.ts`).
import { riotId, type MarkedPlayer, type NoteTag, type Seat, type Side } from "@winer/shared";
import { GripVertical, RotateCcw } from "lucide-react";
import {
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { SeatCard, TeamBoard } from "../../game/TeamBoard";
import { formFamily, formScope } from "../../game/stats";
import { cx } from "../../lib/cx";
import { useT } from "../../lib/i18n";
import { useCatalog } from "../../lib/store";
import { useShell } from "../../shell/navigation";
import { Button, Panel, Segmented } from "../../ui";
import { type BoardLayout, readBoardLayout, saveBoardLayout } from "./boardLayout";
import { type Placed, moved, useSeatOrder } from "./seatOrder";

/** Board width from which the two teams sit side by side: two columns of 354px and the 12px gap.
 *  Measured in the browser preview on the demo game, a quick-phrase button's room added to the
 *  user's team as champ select has it: from 720px every card keeps the name and its badges whole,
 *  the form on two lines at most, the champion's games and mastery on one line and three recent
 *  games or more; at 700px that line wraps on the user's side and the form on the enemy's. The
 *  字号 setting zooms the window, which CSS pixels already account for. At 1240px, the window's
 *  default width, the board is 924px wide with the sidebar open and 1092px folded; at 1000px,
 *  its narrowest, 684px (one team at a time) or 852px. */
export const SIDE_BY_SIDE = 720;

/** How far past `SIDE_BY_SIDE` a board showing one team must grow to go back to two columns: more
 *  than the main view's 10px scroll bar (`app.css`). Two columns are taller than one team, so near
 *  the threshold they can bring the scroll bar, which narrows the board to one team, which is
 *  shorter and lets the scroll bar go; without the margin the board would flip between the two. */
const GROW_BACK = 12;

const SIDE_DOT: Record<Side, string> = { blue: "bg-side-blue", red: "bg-side-red" };

export interface TeamTab {
  /** What the team's order by hand is kept under: `mine` and `theirs`, a spectator's `team-N`. */
  name: string;
  /** What the team is called before its side; a spectator's team on a side goes by the side. */
  title?: string;
  side: Side | null;
  seats: Seat[];
  /** What a seat offers at its end, by its place in the client's list from 0: champ select's
   *  quick phrases, on the user's own team. */
  action?: (seat: Seat, place: number) => ReactNode;
}

/** Whether the board is wide enough for two columns, measured before anything is painted and
 *  again on every change; taken as wide until it is measured. Narrower than `SIDE_BY_SIDE`, it is
 *  wide again only from `GROW_BACK` past it. */
function useWide(frame: RefObject<HTMLDivElement | null>): boolean {
  const [wide, setWide] = useState(true);
  useLayoutEffect(() => {
    const element = frame.current;
    if (!element) return undefined;
    const apply = (value: number) => {
      if (value > 0) setWide((was) => value >= SIDE_BY_SIDE + (was ? 0 : GROW_BACK));
    };
    apply(element.clientWidth);
    if (typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(([entry]) => apply(entry?.contentRect.width ?? 0));
    observer.observe(element);
    return () => observer.disconnect();
  }, [frame]);
  return wide;
}

/** A seat being moved: by the keyboard (picked up with Space) or the pointer (held). */
interface Lift {
  /** `team/key`, as the handles are known by. */
  id: string;
  team: string;
  key: string;
  by: "keys" | "pointer";
  /** Its place when it was picked up, from 0, and the team's order by hand then, to go back to. */
  from: number;
  before: readonly string[] | undefined;
}

/** The analysis board of game `gameId`: one team at a time, the local player's first (`initial`),
 *  or where the teams are the map's two sides (`versus`) and the user chose 并排对比, both side by
 *  side while they fit. */
export function Teams({
  teams,
  initial = 0,
  queueId,
  gameId,
  versus,
  marked = [],
}: {
  teams: TeamTab[];
  initial?: number;
  queueId: number;
  gameId: number;
  /** The two teams face each other on the map's two sides: not Arena's or Swarm's. */
  versus: boolean;
  /** 玩家标记: the players the alert names (`ChampSelectView.marked`, `GameView.marked`): their
   *  seats take their mark's stripe. */
  marked?: readonly MarkedPlayer[];
}) {
  const t = useT();
  const catalog = useCatalog();
  const { navigate } = useShell();
  const [shown, setShown] = useState(initial);
  const [layout, setLayout] = useState<BoardLayout>(readBoardLayout);
  const frame = useRef<HTMLDivElement>(null);
  const wide = useWide(frame);
  const order = useSeatOrder(gameId, teams);
  const [lift, setLift] = useState<Lift | null>(null);
  const [said, say] = useState("");
  const handles = useRef(new Map<string, HTMLButtonElement>());
  /** The handle to focus again once a move by the keyboard is drawn: React may move its node. */
  const refocus = useRef<string | null>(null);
  /** Ends a drag with the pointer that is still on when the board goes. */
  const stopDrag = useRef<(() => void) | null>(null);
  const keysHint = useId();
  const headings = useId();

  useLayoutEffect(() => {
    const id = refocus.current;
    if (id === null) return;
    refocus.current = null;
    handles.current.get(id)?.focus();
  });
  useEffect(() => () => stopDrag.current?.(), []);

  const team = teams[shown] ?? teams[0];
  if (!team) return null;
  // Two sides' players to set against each other; else the board is as it always was.
  const pair = versus && teams.length === 2 && teams.every((tab) => tab.seats.length > 0);
  const sideBySide = pair && wide && layout === "pair";
  const columns = [initial, 1 - initial];

  // Every player is read within the kind of game being played; the board says which once.
  const scope = formScope(
    formFamily((sideBySide ? teams.flatMap((tab) => tab.seats) : team.seats).map((s) => s.stats)),
    t,
    catalog?.queues.get(queueId)?.name.trim(),
  );
  const title = (tab: TeamTab) =>
    [tab.title, tab.side && t(`live.${tab.side}`)].filter(Boolean).join(" · ");
  const nameOf = (seat: Seat) =>
    riotId(seat.name ?? (seat.stats.state === "ready" ? seat.stats.name : null)) ||
    catalog?.champions.get(seat.championId)?.shortName ||
    t("common.hidden");

  const drop = (current: Lift, name: string) => {
    setLift(null);
    const place = order.keysOf(current.team).indexOf(current.key);
    say(t("live.order.dropped", { name, n: place + 1 }));
  };
  const cancel = (current: Lift, name: string) => {
    order.set(current.team, current.before);
    setLift(null);
    say(t("live.order.cancelled", { name, n: current.from + 1 }));
  };

  // The keyboard: Space (or Enter) picks the seat up and puts it down, ↑ ↓ move it while it is up,
  // Esc puts it back; Alt with ↑ ↓ moves it at once.
  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>, tab: TeamTab, entry: Placed) => {
    const id = `${tab.name}/${entry.key}`;
    const up = lift?.id === id && lift.by === "keys";
    if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      if (!up && !event.altKey) return;
      event.preventDefault();
      const keys = order.keysOf(tab.name);
      const from = keys.indexOf(entry.key);
      const to = from + (event.key === "ArrowUp" ? -1 : 1);
      if (from === -1 || to < 0 || to >= keys.length) return;
      refocus.current = id;
      order.set(tab.name, moved(keys, from, to));
      say(t("live.order.moved", { name: nameOf(entry.seat), n: to + 1, total: keys.length }));
    } else if (event.key === "Escape" && up && lift) {
      event.preventDefault();
      event.stopPropagation();
      cancel(lift, nameOf(entry.seat));
    }
  };
  const onClick = (tab: TeamTab, entry: Placed) => {
    const id = `${tab.name}/${entry.key}`;
    if (lift?.id === id) {
      drop(lift, nameOf(entry.seat));
      return;
    }
    const keys = order.keysOf(tab.name);
    const from = keys.indexOf(entry.key);
    setLift({
      id,
      team: tab.name,
      key: entry.key,
      by: "keys",
      from,
      before: order.handOf(tab.name),
    });
    say(t("live.order.grabbed", { name: nameOf(entry.seat), n: from + 1, total: keys.length }));
  };

  // The pointer: held on the handle, the seat takes the place of each seat whose middle it passes,
  // in its own list; let go, it stays; Esc or a cancelled pointer puts it back.
  const onPointerDown = (event: PointerEvent<HTMLButtonElement>, tab: TeamTab, entry: Placed) => {
    if (event.button !== 0 || !event.isPrimary) return;
    const list = event.currentTarget.closest("ul");
    if (!list) return;
    event.preventDefault();
    event.currentTarget.focus();
    stopDrag.current?.();
    const name = nameOf(entry.seat);
    const current: Lift = {
      id: `${tab.name}/${entry.key}`,
      team: tab.name,
      key: entry.key,
      by: "pointer",
      from: order.keysOf(tab.name).indexOf(entry.key),
      before: order.handOf(tab.name),
    };
    setLift(current);
    const move = (moving: globalThis.PointerEvent) => {
      const keys = order.keysOf(tab.name);
      const at = keys.indexOf(entry.key);
      if (at === -1) return;
      let to = 0;
      Array.from(list.children).forEach((row, index) => {
        if (index === at) return;
        const box = row.getBoundingClientRect();
        if (moving.clientY > box.top + box.height / 2) to += 1;
      });
      if (to !== at) order.set(tab.name, moved(keys, at, to));
    };
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", back);
      window.removeEventListener("keydown", escape, true);
      stopDrag.current = null;
    };
    const up = () => {
      stop();
      drop(current, name);
    };
    const back = () => {
      stop();
      cancel(current, name);
    };
    const escape = (key: globalThis.KeyboardEvent) => {
      if (key.key !== "Escape") return;
      key.preventDefault();
      key.stopPropagation();
      back();
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", back);
    window.addEventListener("keydown", escape, true);
    stopDrag.current = stop;
  };

  const handle = (tab: TeamTab, entry: Placed) => {
    const id = `${tab.name}/${entry.key}`;
    const up = lift?.id === id;
    return (
      <button
        ref={(element) => {
          if (element) handles.current.set(id, element);
          else handles.current.delete(id);
        }}
        type="button"
        aria-label={t("live.order.handle", { name: nameOf(entry.seat) })}
        aria-describedby={keysHint}
        aria-pressed={up && lift.by === "keys"}
        title={t("live.order.handleTip")}
        // A click from the keyboard or assistive technology (no pointer press behind it) picks the
        // seat up or puts it down; the pointer drags instead.
        onClick={(event) => {
          if (event.detail === 0) onClick(tab, entry);
        }}
        onKeyDown={(event) => onKeyDown(event, tab, entry)}
        onBlur={() => {
          if (lift?.id === id && lift.by === "keys" && refocus.current === null)
            drop(lift, nameOf(entry.seat));
        }}
        onPointerDown={(event) => onPointerDown(event, tab, entry)}
        className={cx(
          "flex w-5 shrink-0 cursor-grab touch-none items-center justify-center self-stretch rounded-4 text-fg-subtle select-none hover:text-fg hover-wash",
          up && "cursor-grabbing text-accent-text",
        )}
      >
        <GripVertical size={14} strokeWidth={2} aria-hidden />
      </button>
    );
  };
  /** A seat's action by its place in the client's list; on a team that has them, a seat without one
   *  keeps the room, so the columns line up. */
  const action = (tab: TeamTab, entry: Placed) =>
    tab.action
      ? (tab.action(entry.seat, entry.place) ?? <span aria-hidden className="block w-7" />)
      : undefined;

  const onPlayer = (puuid: string) => navigate({ page: "history", puuid });
  const markOf = (seat: Seat): NoteTag | null =>
    (seat.puuid && marked.find((player) => player.puuid === seat.puuid)?.tag) || null;
  const shownIndex = teams.indexOf(team);
  const entries = order.teams[shownIndex] ?? [];

  return (
    <Panel
      eyebrow={t("live.board")}
      data-spot="live.board"
      title={
        teams.length === 1 ? undefined : t(sideBySide ? "live.boardPairHint" : "live.boardHint")
      }
      right={
        <>
          {sideBySide ? null : teams.length > 1 ? (
            <Segmented
              size="sm"
              label={t("live.board")}
              value={String(shown)}
              options={teams.map((tab, index) => ({ value: String(index), label: title(tab) }))}
              onChange={(value) => setShown(Number(value))}
            />
          ) : (
            <span className="flex items-center gap-1.5 text-[12px] font-medium text-fg-muted">
              {team.side && (
                <span aria-hidden className={cx("size-2 rounded-full", SIDE_DOT[team.side])} />
              )}
              {title(team)}
            </span>
          )}
          {/* The layout last, so it keeps its place as the team switch comes and goes; checked as
              the board shows it, the choice itself kept while too narrow. */}
          {pair && (
            <Segmented<BoardLayout>
              size="sm"
              label={t("live.layout")}
              value={sideBySide ? "pair" : "single"}
              options={[
                { value: "single", label: t("live.layoutSingle") },
                {
                  value: "pair",
                  label: t("live.layoutPair"),
                  disabled: !wide,
                  title: wide ? undefined : t("live.layoutNarrow"),
                },
              ]}
              // What the board shows already is no change: while too narrow, an arrow key or a
              // click on 单排, the one option left, keeps 并排对比 for when it is wide again.
              onChange={(next) => {
                if (next === (sideBySide ? "pair" : "single")) return;
                setLayout(next);
                saveBoardLayout(next);
              }}
            />
          )}
        </>
      }
    >
      <div ref={frame} tabIndex={-1} className="min-w-0 outline-none">
        {/* Over the order's line 4px, over the seats 8px as before. */}
        {scope && (
          <p className={cx(pair ? "mb-1" : "mb-2", "text-[11.5px] text-fg-subtle")}>{scope}</p>
        )}
        {pair && (
          <p className="mb-2 flex min-h-5 flex-wrap items-center gap-x-1 text-[11.5px] text-fg-subtle">
            {order.changed ? (
              <>
                <span>{t("live.order.hand")}</span>
                <Button
                  size="sm"
                  variant="link"
                  icon={RotateCcw}
                  className="ml-1 h-5"
                  onClick={() => {
                    order.reset();
                    say(t("live.order.restored"));
                    frame.current?.focus();
                  }}
                >
                  {t("live.order.reset")}
                </Button>
              </>
            ) : (
              <>
                {/* A row is a lane matchup only where the two teams share it. */}
                <span>
                  {t(
                    !order.lanes
                      ? "live.order.client"
                      : sideBySide
                        ? "live.order.lanes"
                        : "live.order.lanesSingle",
                  )}
                </span>
                <span>{t("live.order.drag")}</span>
              </>
            )}
          </p>
        )}
        {sideBySide ? (
          <div
            className="grid grid-cols-2 gap-x-3 gap-y-1.5"
            style={{
              gridTemplateRows: `auto repeat(${Math.max(...teams.map((tab) => tab.seats.length))}, auto)`,
            }}
          >
            {columns.map((index) => {
              const tab = teams[index];
              if (!tab) return null;
              return (
                <section
                  key={tab.name}
                  aria-labelledby={`${headings}-${index}`}
                  className="row-span-full grid min-w-0 grid-rows-subgrid"
                >
                  <h3
                    id={`${headings}-${index}`}
                    className="flex items-center gap-1.5 text-[12px] font-medium text-fg-muted"
                  >
                    {tab.side && (
                      <span aria-hidden className={cx("size-2 rounded-full", SIDE_DOT[tab.side])} />
                    )}
                    {title(tab)}
                  </h3>
                  <ul className="row-[2/-1] grid min-w-0 grid-rows-subgrid">
                    {(order.teams[index] ?? []).map((entry) => (
                      <SeatCard
                        key={entry.key}
                        seat={entry.seat}
                        onPlayer={onPlayer}
                        queueId={queueId}
                        handle={handle(tab, entry)}
                        action={action(tab, entry)}
                        lifted={lift?.id === `${tab.name}/${entry.key}`}
                        mark={markOf(entry.seat)}
                      />
                    ))}
                  </ul>
                </section>
              );
            })}
          </div>
        ) : (
          <TeamBoard
            seats={entries.map((entry) => entry.seat)}
            onPlayer={onPlayer}
            queueId={queueId}
            keyOf={(_, index) => entries[index]?.key ?? `seat-${index}`}
            handle={pair ? (_, index) => entries[index] && handle(team, entries[index]) : undefined}
            lifted={lift?.team === team.name ? lift.key : null}
            markOf={markOf}
            action={
              team.action
                ? (_, index) => {
                    const entry = entries[index];
                    return entry ? team.action?.(entry.seat, entry.place) : null;
                  }
                : undefined
            }
          />
        )}
        {pair && (
          <>
            <p id={keysHint} className="sr-only">
              {t("live.order.keys")}
            </p>
            <p aria-live="polite" className="sr-only">
              {said}
            </p>
          </>
        )}
      </div>
    </Panel>
  );
}
