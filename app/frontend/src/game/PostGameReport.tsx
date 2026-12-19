// 赛后战报 (the post-game report): the page of the small window in the bottom right corner of the
// client's screen after a matched game (app/src-tauri/src/postgame.rs, DESIGN.md › Post-game
// report), which its title row drags elsewhere for the rest of its life. The
// user's own team alone: its five lines with their K/D/A, scores and grades, the award one of them
// holds, the user's own line marked; then 复制图片, 发到微信 / 发到 QQ while they run, and 更多, which
// opens 分享这一局 in the main window. Nothing of the other team shows, its award included; the card
// shared is History's own, as 战绩 › 更多 › 分享图 sets it. The window shows without taking the
// keyboard: nothing here takes the focus until the user clicks, and Esc closes it after that. It
// goes by itself after 自动收起's seconds, held while the pointer is over it.
import { duration, riotId, type PlayerLine, type PostGameView } from "@winer/shared";
import { Copy, X } from "lucide-react";
import {
  type PointerEvent,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import type { ChatApp } from "../lib/backend";
import { cx } from "../lib/cx";
import { type MessageKey, useLanguage, useT } from "../lib/i18n";
import { queueShort } from "../lib/queues";
import { useCatalog, useLive, useSettings, useStore } from "../lib/store";
import { useAsync } from "../lib/useAsync";
import { createWindowControls } from "../lib/window";
import {
  type GameContext,
  boardAvailable,
  boardCard,
  matchCard,
} from "../pages/history/share/model";
import { useShareImage } from "../pages/history/share/useShareImage";
import { regionName } from "../pages/history/regions";
import { Logo } from "../shell/Logo";
import { Button, IconButton } from "../ui";
import { ChampionIcon } from "./icons";
import { AwardChip, GradeHex, outcome, resultText, scoreTone } from "./marks";

/** The time left once the pointer leaves the report, at least. */
const AFTER_LEAVE_MS = 5_000;
/** An image copied: the report goes this soon, so the chat it is pasted into is not covered. */
const AFTER_COPY_MS = 3_000;

/** The chat apps a card can be sent to, in the order their buttons stand, with each button's
 *  words and what to say where the app shows no window. */
const CHAT_APPS: readonly ChatApp[] = ["wechat", "qq"];
const CHAT: Record<ChatApp, { label: MessageKey; open: MessageKey }> = {
  wechat: { label: "postGameReport.toWechat", open: "postGameReport.openWechat" },
  qq: { label: "postGameReport.toQq", open: "postGameReport.openQq" },
};

/** The report as the core holds it, read as the page loads and again for each one announced: the
 *  window may load before or after the announcement. */
export function PostGameReport() {
  const t = useT();
  const store = useStore();
  const [report, setReport] = useState<PostGameView | null>(null);
  useEffect(() => {
    let live = true;
    let asked = 0;
    const read = () => {
      const id = ++asked;
      store.backend.call("get_post_game").then(
        (view) => {
          if (live && id === asked) setReport(view);
        },
        () => undefined,
      );
    };
    const off = store.backend.onEvent((event) => {
      if (event.type === "postGame") read();
    });
    read();
    return () => {
      live = false;
      off();
    };
  }, [store]);
  // Nothing is drawn before the report is read, and the window stays hidden till then. Another
  // game is another report: its own timer, its own card.
  return (
    <main aria-label={t("postGameReport.title")}>
      {report && <Report key={report.game.gameId} report={report} />}
    </main>
  );
}

/** The time the report stays: `ms` from when it is drawn, held while the pointer is over it, and
 *  at least `AFTER_LEAVE_MS` once the pointer leaves; `shorten` brings the end nearer. */
function useStay(ms: number, done: () => void) {
  const left = useRef(ms);
  const since = useRef(0);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const over = useRef(false);
  // Pressed on its title row to be moved: the system's move loop takes the pointer, and the page
  // may hear it leave though it is still on the window. Held until the page hears it again.
  const moving = useRef(false);
  const finish = useRef(done);
  useEffect(() => {
    finish.current = done;
  }, [done]);
  const stop = useCallback(() => {
    if (timer.current !== null) clearTimeout(timer.current);
    timer.current = null;
  }, []);
  const run = useCallback(() => {
    stop();
    since.current = Date.now();
    timer.current = setTimeout(
      () => {
        timer.current = null;
        finish.current();
      },
      Math.max(0, left.current),
    );
  }, [stop]);
  /** The time left now, running or held. */
  const remaining = useCallback(
    () => (timer.current === null ? left.current : left.current - (Date.now() - since.current)),
    [],
  );
  useEffect(() => {
    left.current = ms;
    if (!over.current) run();
    return stop;
  }, [ms, run, stop]);
  return useMemo(
    () => ({
      release: () => {
        if (moving.current) return;
        over.current = false;
        left.current = Math.max(remaining(), AFTER_LEAVE_MS);
        run();
      },
      /** The title row pressed to move the window: held through the move. */
      moving: () => {
        moving.current = true;
        if (!over.current) {
          over.current = true;
          left.current = remaining();
          stop();
        }
      },
      /** The pointer over the page: held while it is there, and a move it was in is over. */
      over: () => {
        moving.current = false;
        if (!over.current) {
          over.current = true;
          left.current = remaining();
          stop();
        }
      },
      shorten: (to: number) => {
        left.current = Math.min(remaining(), to);
        if (!over.current) run();
      },
    }),
    [remaining, run, stop],
  );
}

/** What the line under the buttons says after a share: the outcome, in its tone. */
interface Said {
  key: MessageKey;
  tone: "ok" | "danger" | "info";
}

const SAID_TONE: Record<Said["tone"], string> = {
  ok: "text-ok-text",
  danger: "text-danger",
  info: "text-fg-muted",
};

function Report({ report }: { report: PostGameView }) {
  const t = useT();
  const language = useLanguage();
  const store = useStore();
  const catalog = useCatalog();
  const settings = useSettings();
  const platformId = useLive((snapshot) =>
    snapshot.connection.status === "connected" ? snapshot.connection.platformId : "",
  );
  const { game, detail, fromClient } = report;
  const gameId = game.gameId;
  const me = game.line.puuid;
  const ours = detail.teams.find((team) => team.players.some((line) => line.puuid === me));
  const theirKills = detail.teams
    .filter((team) => team !== ours)
    .reduce((sum, team) => sum + team.kills, 0);
  const result = outcome(game, t);

  // Its timer, ✕, Esc or a share closes it, once.
  const closed = useRef(false);
  const close = useCallback(() => {
    if (closed.current) return;
    closed.current = true;
    void store.backend.call("close_post_game", { gameId }).catch(() => undefined);
  }, [store, gameId]);
  const stay = useStay(settings.general.postGame.hideAfter * 1000, close);
  // The title row moves the window. Tauri's drag script starts the move on a mouse press anywhere
  // in it (`data-tauri-drag-region="deep"`) but on ✕, a button; it listens to the mouse only, so a
  // touch or a pen starts it here, ✕ again left out. The shell keeps the window where it is put,
  // and the timer holds through the move.
  const controls = useMemo(createWindowControls, []);
  const pressTitle = (event: PointerEvent) => {
    if (event.target instanceof Element && event.target.closest("button")) return;
    if (event.pointerType === "mouse") {
      // Tauri's drag script moves it on this press of the main button.
      if (event.button === 0) stay.moving();
      return;
    }
    stay.moving();
    void controls?.startDragging().catch(() => undefined);
  };
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [close]);

  // Drawn: its height in window pixels (the 字号 setting zooms the page, and the rectangle with
  // it) tells the shell how tall to make the window before it shows; again whenever it changes.
  const root = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const element = root.current;
    if (!element) return undefined;
    let last = -1;
    const drawn = () => {
      const height = Math.ceil(element.getBoundingClientRect().height);
      if (height === last) return;
      last = height;
      void store.backend.call("post_game_drawn", { gameId, height }).catch(() => undefined);
    };
    drawn();
    if (typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(drawn);
    observer.observe(element);
    return () => observer.disconnect();
  }, [store, gameId]);

  // The share card, as 分享这一局 opens it on one's own game: 战绩 › 更多 › 分享图's card and names.
  const defaults = settings.history.share;
  const full = defaults.card === "full" && boardAvailable(detail);
  const region = regionName(t, platformId);
  const { titles } = settings.general;
  const card = useMemo(() => {
    if (game.line.remake) return null;
    const context: GameContext = {
      game,
      detail,
      puuid: me,
      catalog,
      titles,
      showMine: defaults.ownName,
      showOthers: defaults.otherNames,
      region,
      t,
      language,
    };
    return full ? boardCard(context) : matchCard(context);
  }, [
    game,
    detail,
    me,
    catalog,
    titles,
    defaults.ownName,
    defaults.otherNames,
    region,
    t,
    language,
    full,
  ]);
  // Drawn in the background from the start, so it is ready when a button is pressed.
  const share = useShareImage(card);
  const chats = useAsync(() => store.backend.call("get_chat_apps"), [store]);
  const apps = CHAT_APPS.filter((app) => chats.data?.includes(app));
  const [said, setSaid] = useState<Said | null>(null);
  // Each image that went out counts in the main window, where the Star invitation is decided.
  const sent = () => void store.backend.call("note_shared").catch(() => undefined);
  const refused = (result: "refused" | "failed") =>
    setSaid({
      key: result === "refused" ? "postGameReport.refused" : "share.failed",
      tone: "danger",
    });
  const copy = () =>
    void share.copy()?.then((result) => {
      if (result !== "copied") refused(result);
      else {
        sent();
        setSaid({ key: "postGameReport.copied", tone: "ok" });
        stay.shorten(AFTER_COPY_MS);
      }
    });
  // The image copied and the app in front: the report goes, as it would cover the chat's corner.
  // An app that shows no window is the user's to open; the report says so and stays a moment.
  const copyTo = (app: ChatApp) =>
    void share.copyTo(app)?.then(({ outcome: result, focus }) => {
      if (result !== "copied") refused(result);
      else {
        sent();
        if (focus === "focused") close();
        else {
          setSaid({ key: CHAT[app].open, tone: "info" });
          stay.shorten(AFTER_COPY_MS);
        }
      }
    });
  // The shell brings the main window up on 分享这一局 and takes the report away.
  const more = () =>
    void store.backend.call("open_post_game_share", { gameId }).catch(() => undefined);
  const undrawn = share.drawable ? undefined : true;
  const made = [
    t(full ? "postGameReport.card.full" : "postGameReport.card.personal"),
    t(defaults.ownName ? "postGameReport.mine.on" : "postGameReport.mine.off"),
    full && t(defaults.otherNames ? "postGameReport.others.on" : "postGameReport.others.off"),
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <div
      ref={root}
      onPointerEnter={stay.over}
      onPointerMove={stay.over}
      onPointerLeave={stay.release}
      className="flex flex-col border border-border-strong bg-surface select-none"
    >
      <header
        data-tauri-drag-region="deep"
        onPointerDown={pressTitle}
        className="flex h-7 shrink-0 items-center gap-2 pr-1 pl-3"
      >
        <Logo size={16} />
        <h1 className="eyebrow">{t("postGameReport.title")}</h1>
        <IconButton
          icon={X}
          size={24}
          label={t("common.close")}
          className="ml-auto"
          onClick={close}
        />
      </header>
      <p className="mb-1.5 flex h-6 min-w-0 items-baseline gap-2 px-3">
        <span className={cx("shrink-0 text-[14px] font-semibold", resultText(result.tone))}>
          {result.word}
        </span>
        <span className="truncate text-[12px] text-fg-muted">{queueShort(game, catalog, t)}</span>
        <span className="mono shrink-0 text-[12px] text-fg-muted">{duration(game.duration)}</span>
        {ours && (
          <span
            title={t("postGameReport.kills")}
            className="mono ml-auto shrink-0 text-[12px] text-fg-muted"
          >
            {`${ours.kills} : ${theirKills}`}
          </span>
        )}
      </p>
      <ul aria-label={t("live.myTeam")} className="border-y border-border">
        {(ours?.players ?? []).map((line, index) => (
          <Line key={line.puuid || `line-${index}`} line={line} self={line.puuid === me} />
        ))}
      </ul>
      {fromClient && (
        <p className="px-3 pt-2 text-[11px] leading-4 text-fg-subtle">
          {t("postGameReport.fromClient")}
        </p>
      )}
      <div className="flex flex-wrap items-center gap-1.5 px-3 pt-2.5">
        <Button
          size="sm"
          variant="primary"
          icon={Copy}
          aria-disabled={undrawn}
          className="aria-disabled:opacity-50"
          onClick={copy}
        >
          {t("postGameReport.copy")}
        </Button>
        {apps.map((app) => (
          <Button
            key={app}
            size="sm"
            aria-disabled={undrawn}
            className="aria-disabled:opacity-50"
            onClick={() => copyTo(app)}
          >
            {t(CHAT[app].label)}
          </Button>
        ))}
        <Button
          size="sm"
          variant="ghost"
          title={t("postGameReport.moreHint")}
          className="ml-auto"
          onClick={more}
        >
          {t("postGameReport.more")}
        </Button>
      </div>
      <p
        role="status"
        title={said ? undefined : t("postGameReport.defaultsHint")}
        className={cx(
          "px-3 pt-1.5 pb-2.5 text-[11px] leading-4",
          said ? SAID_TONE[said.tone] : "text-fg-subtle",
        )}
      >
        {said ? t(said.key) : made}
      </p>
      {share.probe}
    </div>
  );
}

/** One of the team's lines: the champion, the game name (the Riot ID its tooltip) and the award
 *  it holds, K/D/A, then the score beside its grade's hexagon, as on the scoreboard. */
function Line({ line, self }: { line: PlayerLine; self: boolean }) {
  const t = useT();
  const name = line.name?.gameName || t("common.hidden");
  return (
    <li
      data-self={self || undefined}
      className={cx(
        "relative flex h-9 items-center gap-2 border-b border-border px-3 last:border-b-0",
        self && "bg-accent-soft",
      )}
    >
      {self && (
        <span
          aria-hidden
          className="absolute top-2 bottom-2 left-0.5 w-[3px] rounded-pill bg-accent"
        />
      )}
      <ChampionIcon id={line.championId} size={28} className="rounded-4" />
      <span className="flex min-w-0 flex-1 items-center gap-1.5">
        <span
          title={riotId(line.name) || t("common.hidden")}
          className="min-w-0 truncate text-[13px] leading-4 text-fg"
        >
          {name}
        </span>
        {line.award && <AwardChip award={line.award} />}
      </span>
      <span className="mono shrink-0 text-right text-[12px] leading-4 whitespace-nowrap text-fg">
        {line.kills}
        <span className="text-fg-subtle">/</span>
        <span className="text-loss">{line.deaths}</span>
        <span className="text-fg-subtle">/</span>
        {line.assists}
      </span>
      <span className="flex w-[58px] shrink-0 items-center justify-end gap-1">
        {line.grade !== null && <GradeHex grade={line.grade} />}
        <span
          className={cx(
            "mono text-[13px] font-semibold",
            line.score === null ? "text-fg-subtle" : scoreTone(line.score, line.award),
          )}
        >
          {line.score === null ? "—" : line.score.toFixed(1)}
        </span>
      </span>
    </li>
  );
}
