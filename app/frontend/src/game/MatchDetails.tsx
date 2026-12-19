// Match details (对局详情): both teams as the panel above the game shows them while its shortcut
// is held (app/src-tauri/src/details.rs). The panel's window never takes a click or a key, so it
// holds no control: only what the 对局 page's rows say, without the games' tiles. 玩家标记: the
// players the alert names (`GameView.marked`, the enemies only with their switch on) take their
// mark's stripe, and the head counts them; a mark is shown, never made, here.
import type { GameView, MarkedPlayer, NoteTag, Seat, Side } from "@winer/shared";
import { Bookmark } from "lucide-react";
import { useLayoutEffect, useRef } from "react";

import { cx } from "../lib/cx";
import { useT } from "../lib/i18n";
import { useCatalog, useLive } from "../lib/store";
import { ChampionIcon } from "./icons";
import { markStripe } from "./notes";
import { queueName } from "./MatchRow";
import { CareerColumn, formFamily, formScope } from "./stats";
import { SeatSummary } from "./TeamBoard";

/** A side's colour, as the 对局 page's team tabs mark it. */
const SIDE_DOT: Record<Side, string> = { blue: "bg-side-blue", red: "bg-side-red" };

export function MatchDetails() {
  const t = useT();
  const game = useLive((snapshot) => snapshot.game);
  const main = useRef<HTMLElement>(null);
  const content = useRef<HTMLDivElement>(null);
  // The window cannot scroll, nor be resized: a game with more players than its rows hold (a
  // mode not played five against five) is drawn smaller rather than cut.
  // The room changes with the window and the font size (the page's zoom): fit again then.
  useLayoutEffect(() => {
    const fit = () => {
      const [room, inner] = [main.current, content.current];
      if (!room || !inner) return;
      inner.style.zoom = "1";
      const natural = inner.scrollHeight;
      const available = room.clientHeight - 24;
      inner.style.zoom =
        natural > available ? String(Math.floor((available / natural) * 100) / 100) : "1";
    };
    fit();
    const room = main.current;
    if (!room || typeof ResizeObserver === "undefined") return undefined;
    // Only the room is watched: the zoom set here changes the content's size, never the room's.
    const observer = new ResizeObserver(fit);
    observer.observe(room);
    return () => observer.disconnect();
  }, [game]);
  return (
    <main
      ref={main}
      aria-label={t("details.title")}
      className="flex h-full flex-col overflow-hidden bg-canvas p-3 select-none"
    >
      {game ? (
        <div ref={content} className="flex min-h-0 flex-col">
          <Teams game={game} />
        </div>
      ) : (
        <p className="m-auto text-[13px] text-fg-subtle">{t("details.waiting")}</p>
      )}
    </main>
  );
}

function Teams({ game }: { game: GameView }) {
  const t = useT();
  const catalog = useCatalog();
  const mine = game.teams.findIndex((team) => team.some((seat) => seat.isSelf));
  // Every player is read within the kind of game being played; the panel says which once.
  const scope = formScope(
    formFamily(game.teams.flat().map((seat) => seat.stats)),
    t,
    catalog?.queues.get(game.queueId)?.name.trim(),
  );
  const sideOf = (index: number): Side | null =>
    game.sides ? (index === 0 ? "blue" : "red") : null;
  const title = (index: number) => {
    const side = sideOf(index);
    const name = side && t(`live.${side}`);
    if (mine === -1) return name ?? t("live.team", { n: index + 1 });
    const team = t(index === mine ? "live.myTeam" : "live.theirTeam");
    return name ? `${team} · ${name}` : team;
  };
  return (
    <>
      <header className="mb-2 flex min-w-0 items-baseline gap-2.5">
        <h1 className="shrink-0 text-[14px] font-semibold text-fg">
          {queueName(game.queueId, "", catalog, t("details.title"))}
        </h1>
        {scope && <span className="truncate text-[11.5px] text-fg-subtle">{scope}</span>}
        <MarkedCount marked={game.marked} />
      </header>
      {/* Blue on the left, as the game's own scoreboard has it. */}
      <div className="grid grid-cols-2 items-start gap-3">
        {game.teams.map((seats, index) => (
          // The game's two teams, in its order: their place is their name.
          <section
            key={index}
            aria-label={title(index)}
            className="flex min-h-0 min-w-0 flex-col gap-1.5"
          >
            <h2 className="flex items-center gap-1.5 text-[12px] font-medium text-fg-muted">
              {sideOf(index) && (
                <span
                  aria-hidden
                  className={cx("size-2 rounded-full", SIDE_DOT[sideOf(index) as Side])}
                />
              )}
              {title(index)}
            </h2>
            <ul className="flex min-h-0 flex-col gap-1.5">
              {seats.map((seat, at) => (
                <Row
                  key={seat.puuid ?? `seat-${at}`}
                  seat={seat}
                  queueId={game.queueId}
                  mark={markOf(seat, game.marked)}
                />
              ))}
            </ul>
          </section>
        ))}
      </div>
    </>
  );
}

/** The mark the alert names a seat's player by. */
function markOf(seat: Seat, marked: readonly MarkedPlayer[]): NoteTag | null {
  return (seat.puuid && marked.find((player) => player.puuid === seat.puuid)?.tag) || null;
}

/** `你标记过：队友 2 · 对面 1`, at the head's end; nothing while none is named. */
function MarkedCount({ marked }: { marked: readonly MarkedPlayer[] }) {
  const t = useT();
  if (marked.length === 0) return null;
  const allies = marked.filter((player) => player.ally).length;
  const enemies = marked.length - allies;
  const parts = [
    allies > 0 && t("marks.details.allies", { n: allies }),
    enemies > 0 && t("marks.details.enemies", { n: enemies }),
  ].filter(Boolean);
  return (
    <span
      data-marks-count=""
      className="ml-auto inline-flex shrink-0 items-center gap-1.5 text-[12px] text-fg-muted"
    >
      <Bookmark size={13} strokeWidth={2} aria-hidden className="text-info" />
      {t("marks.details")}
      {parts.join(" · ")}
    </span>
  );
}

function Row({ seat, queueId, mark }: { seat: Seat; queueId: number; mark: NoteTag | null }) {
  const summary = seat.stats.state === "ready" ? seat.stats : null;
  return (
    <li
      data-self={seat.isSelf || undefined}
      data-marked={mark ?? undefined}
      className={cx(
        "flex min-w-0 items-center gap-2.5 rounded-10 bg-surface px-2 py-1.5 hairline",
        seat.isSelf ? "shadow-[inset_3px_0_0_0_var(--accent)]" : markStripe(mark),
      )}
    >
      <ChampionIcon id={seat.championId} size={36} />
      <span className="min-w-0 flex-1">
        <SeatSummary seat={seat} summary={summary} queueId={queueId} compact />
      </span>
      {seat.career && <CareerColumn career={seat.career} />}
    </li>
  );
}
