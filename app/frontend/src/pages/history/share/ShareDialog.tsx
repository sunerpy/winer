// 分享这一局 / 分享近期战绩 / 分享所选对局: one dialog whose preview is the PNG it copies or saves (the
// personal card, the whole game, the recent record for the page's filters, or the games picked in
// the list) with the text beside it. The cards are worked out in ./model and drawn in ./render;
// none prints a #tag, a game id, a puuid or a note.
import type { MatchSummary } from "@winer/shared";
import { Copy, Download, Flame, MessageCircle, TriangleAlert, Type } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { type ChatApp, errorMessage } from "../../../lib/backend";
import { cx } from "../../../lib/cx";
import { FEATS } from "../../../lib/feats";
import { useCached } from "../../../lib/historyCache";
import { type MessageKey, useLanguage, useT } from "../../../lib/i18n";
import { type AppStore, useCatalog, useLive, useSettings, useStore } from "../../../lib/store";
import { useAsync } from "../../../lib/useAsync";
import { Logo } from "../../../shell/Logo";
import { noteShared } from "../../../shell/prompts";
import {
  Button,
  Dialog,
  EmptyState,
  ErrorNote,
  Segmented,
  Skeleton,
  Toggle,
  toast,
} from "../../../ui";
import { exportStem } from "../records";
import { regionArgs, regionName } from "../regions";
import { SCALE, WIDTH, readKit } from "./canvas";
import {
  type ShareCard,
  boardAvailable,
  boardCard,
  matchCard,
  pickedCard,
  pickedGames,
  recordCard,
} from "./model";
import { HEIGHT, type Rendered, heightOf, pickedHeight, renderCard } from "./render";
import { shareText } from "./text";

export type ShareKind = "match" | "board" | "record" | "picked";

export interface ShareDialogProps {
  /** What the dialog shares, `null` while it is closed: the selected game ("match" and "board"
   *  alike, on the card 战绩 › 更多 › 分享图 names), the recent record, or the picked games. */
  kind: ShareKind | null;
  onClose: () => void;
  /** Whose history: the cards read this player's line. */
  puuid: string;
  /** The region the history is shown from; absent for the connected one. */
  platformId?: string;
  /** The user's own history: 显示我的名字 starts from 默认显示我的名字. On someone else's the card's
   *  subject is another player, so it starts from 默认显示其他玩家名字. */
  isMe: boolean;
  /** The selected game, for 个人 and 全场. */
  game: MatchSummary | null;
  /** The games the current filters leave, newest first, for 近期战绩. */
  games: MatchSummary[];
  /** 近期战绩's scope in words, as the page counts it: `排位 · 近 7 天 · 27 场（不含重开）`. */
  scope: string;
  /** The champion the filters pick, if any: 近期战绩's art. */
  champion: number | null;
  /** The games picked in the list's 多选, newest first, for kind "picked". */
  picked: MatchSummary[];
  /** Whether a game without an award is known to have none: false for the client's own copy of
   *  the games, which carries no awards (`awardsUnknown`). */
  awardsKnown: boolean;
}

export function ShareDialog(props: ShareDialogProps) {
  // Closed, nothing is read or drawn: the page keeps the dialog mounted beside every history.
  if (props.kind === null) return null;
  return <OpenShare {...props} kind={props.kind} />;
}

/** Every champion's base splash by champion: one answer lists every skin (2,635 on the client
 *  measured), so it is read once a session and kept. A failed read is asked again next time. */
const splashes = new WeakMap<AppStore, Promise<Map<number, string>>>();

function baseSplashes(store: AppStore): Promise<Map<number, string>> {
  let read = splashes.get(store);
  if (!read) {
    read = store.backend.call("get_skins").then(
      (skins) =>
        new Map(
          skins
            .filter((skin) => skin.base && skin.splash)
            .map((skin) => [skin.championId, skin.splash] as const),
        ),
      (error: unknown) => {
        splashes.delete(store);
        throw error;
      },
    );
    splashes.set(store, read);
  }
  return read;
}

/** The glyphs the cards draw, rendered into the probe so the renderer reads Lucide's own paths. */
const GLYPHS = [
  ["flame", Flame] as const,
  ...Object.entries(FEATS).flatMap(([feat, look]) =>
    typeof look.icon === "number" ? [] : [[feat, look.icon] as const],
  ),
];

/** The PNG as a data URL, `data:image/png;base64,…`. The preview shows it: the window's CSP lets
 *  images come from data: URLs, not from blob: ones. */
function dataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () =>
      typeof reader.result === "string"
        ? resolve(reader.result)
        : reject(new Error("the image could not be read"));
    reader.onerror = () => reject(reader.error ?? new Error("the image could not be read"));
    reader.readAsDataURL(blob);
  });
}

/** What save_export takes: the base64 after the data URL's comma. */
async function base64(blob: Blob): Promise<string> {
  return (await dataUrl(blob)).replace(/^data:[^,]*,/u, "");
}

type Drawn =
  | { card: ShareCard; rendered: Rendered; url: string }
  | { card: ShareCard; error: unknown };

/** The picked games as their rows, or as the recent card over them. */
type PickedView = "list" | "summary";

/** The chat apps a card can be pasted into, in the order their buttons stand, with the words of
 *  each button and of the toast that says to open the app where it shows no window. */
const CHAT_APPS: readonly ChatApp[] = ["wechat", "qq"];
const CHAT: Record<ChatApp, { label: MessageKey; open: MessageKey }> = {
  wechat: { label: "share.copyToWechat", open: "share.openWechat" },
  qq: { label: "share.copyToQq", open: "share.openQq" },
};

/** 分享这一局's two cards. */
type GameCard = "match" | "board";

function OpenShare({
  kind,
  onClose,
  puuid,
  platformId,
  isMe,
  game,
  games,
  scope,
  champion,
  picked,
  awardsKnown,
}: ShareDialogProps & { kind: ShareKind }) {
  const t = useT();
  const language = useLanguage();
  const store = useStore();
  const catalog = useCatalog();
  const settings = useSettings();
  const me = useLive((snapshot) => snapshot.me?.puuid);
  const current = useLive((snapshot) =>
    snapshot.connection.status === "connected" ? snapshot.connection.platformId : "",
  );
  const viewer = me ?? store.history.viewer ?? "";
  // Back to the defaults (战绩 › 更多 › 分享图) each time the dialog opens, its switches changing
  // this share only: a name shown once for a friend never rides along afterwards.
  const defaults = settings.history.share;
  const [showMine, setShowMine] = useState(isMe ? defaults.ownName : defaults.otherNames);
  const [showOthers, setShowOthers] = useState(defaults.otherNames);
  const [gameCard, setGameCard] = useState<GameCard>(defaults.card === "full" ? "board" : "match");
  const [now] = useState(() => Date.now());
  const [fitWidth, setFitWidth] = useState(false);
  const [saving, setSaving] = useState(false);
  const [pickedView, setPickedView] = useState<PickedView>("list");
  const recent = kind === "record";
  const picking = kind === "picked";
  // 个人 and 全场 read one game's scoreboard; 近期战绩 and the picked games read the player's record.
  const single = !recent && !picking;
  const chosen = useMemo(() => pickedGames(picked), [picked]);
  const region = regionName(t, platformId ?? current);
  const { titles } = settings.general;
  const { tiers, customTiers } = settings.automation.callout;

  // The game's scoreboard, through the page's cache: a client copy's score and award live there.
  const gameId = game?.gameId ?? 0;
  const detail = useCached(
    game ? store.history.detail(viewer, game.gameId, platformId) : undefined,
    () => store.backend.call("get_match_detail", { gameId, ...regionArgs(platformId) }),
    (value) => store.history.putDetail(viewer, value, platformId),
    { refresh: false, deps: [gameId, platformId], enabled: single && game !== null },
  );
  const summary = useCached(
    store.history.summary(viewer, puuid, platformId),
    () => store.backend.call("get_player_summary", { puuid, ...regionArgs(platformId) }),
    (value) => store.history.putSummary(viewer, value, platformId),
    { refresh: false, deps: [puuid, platformId], enabled: !single },
  );
  // Asked as the page asks it, once the record is in, so its words follow the rating settings. The
  // picked games ask it with the dialog, so that 汇总 is there as soon as it is chosen.
  const standing = useAsync(
    () => store.backend.call("get_player_standing", { puuid, ...regionArgs(platformId) }),
    [puuid, platformId, tiers, customTiers.join("\n"), language, titles],
    !single && summary.data !== undefined,
  );
  // The chat apps running as the dialog opens, a button each; none where none runs (or the
  // platform has none to bring forward).
  const chats = useAsync(() => store.backend.call("get_chat_apps"), [store]);
  const apps = CHAT_APPS.filter((app) => chats.data?.includes(app));
  const standingRead = standing.data !== undefined || standing.error !== undefined;

  const line = detail.data?.teams
    .flatMap((team) => team.players)
    .find((entry) => entry.puuid === puuid);
  const remake = single && Boolean(game?.line.remake || line?.remake);
  const boardOk = detail.data
    ? boardAvailable(detail.data)
    : game?.gameMode.toUpperCase() !== "CHERRY";
  // Of a game's two cards, the one shown: 全场 waits for a board of two sides, so a game without
  // one (Arena) shows 个人 whatever the default says.
  const shown: GameCard = gameCard === "board" && boardOk ? "board" : "match";

  const card = useMemo<ShareCard | null>(() => {
    if (!single) {
      if (!summary.data) return null;
      if (picking && pickedView === "list")
        return pickedCard({
          games: chosen,
          summary: summary.data,
          region,
          showMine,
          awardsKnown,
          now,
          catalog,
          t,
          language,
        });
      if (!standingRead) return null;
      // 近期战绩 over the filters' games, or 汇总 over the picked ones.
      return recordCard({
        games: picking ? chosen : games,
        scope: picking ? t("share.pickedScope", { n: chosen.length }) : scope,
        champion: picking ? null : champion,
        summary: summary.data,
        standing: standing.data ?? null,
        crossRegion: platformId !== undefined,
        region,
        showMine,
        awardsKnown,
        now,
        catalog,
        t,
        language,
      });
    }
    if (!game || !detail.data || remake) return null;
    const context = {
      game,
      detail: detail.data,
      puuid,
      catalog,
      titles,
      showMine,
      showOthers,
      region,
      t,
      language,
    };
    return shown === "board" ? boardCard(context) : matchCard(context);
  }, [
    single,
    picking,
    pickedView,
    chosen,
    awardsKnown,
    summary.data,
    standingRead,
    standing.data,
    games,
    scope,
    champion,
    platformId,
    region,
    showMine,
    now,
    catalog,
    t,
    language,
    game,
    detail.data,
    remake,
    puuid,
    titles,
    showOthers,
    shown,
  ]);
  const text = useMemo(() => (card ? shareText(card, t) : ""), [card, t]);
  // The card's own height, or, until it is worked out, the one it will have.
  const height = card
    ? heightOf(card)
    : single
      ? HEIGHT[shown]
      : picking && pickedView === "list"
        ? pickedHeight(chosen.length)
        : HEIGHT.record;

  const art = card?.art ?? null;
  const skins = useAsync(() => baseSplashes(store), [store], art !== null);
  const splash = art !== null ? (skins.data?.get(art) ?? null) : null;
  const splashRead = art === null || skins.data !== undefined || skins.error !== undefined;

  // Drawn whenever what the card says changes; the newest drawing is what the buttons hand over,
  // while the preview keeps the last one finished.
  const probe = useRef<HTMLDivElement>(null);
  const pending = useRef<Promise<Blob> | null>(null);
  const [drawn, setDrawn] = useState<Drawn | null>(null);
  const [nonce, setNonce] = useState(0);
  const accent = settings.appearance.accent;
  useEffect(() => {
    const element = probe.current;
    if (!card || !splashRead || !element) {
      pending.current = null;
      return undefined;
    }
    let live = true;
    const job = Promise.resolve().then(() => renderCard(card, readKit(element), splash));
    const blob = job.then((rendered) => rendered.blob);
    blob.catch(() => undefined);
    pending.current = blob;
    job
      .then((rendered) => dataUrl(rendered.blob).then((url) => ({ rendered, url })))
      .then(
        ({ rendered, url }) => {
          if (live) setDrawn({ card, rendered, url });
        },
        (error: unknown) => {
          if (live) setDrawn({ card, error });
        },
      );
    return () => {
      live = false;
    };
  }, [card, splash, splashRead, accent, nonce]);
  const image = drawn && "url" in drawn ? drawn : null;
  const failed = drawn && drawn.card === card && "error" in drawn ? drawn.error : null;

  // The preview fits the well, or its width with the well scrolling.
  const well = useRef<HTMLDivElement>(null);
  const [box, setBox] = useState({ width: 0, height: 0 });
  useLayoutEffect(() => {
    const element = well.current;
    if (!element || typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setBox({ width: entry.contentRect.width, height: entry.contentRect.height });
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const imageHeight = image ? heightOf(image.card) : height;
  const scale = fitWidth
    ? box.width / WIDTH
    : Math.min(box.width / WIDTH, box.height / imageHeight);

  const ready = card !== null;
  // The image buttons hand over a drawing, which starts once the splashes have answered (or
  // failed to); one that failed is the well's to say and to draw again.
  const drawable = ready && splashRead && !failed;
  /** Hands the newest drawing to the clipboard; `copied` follows once the clipboard has it. */
  const writeImage = (copied: () => void) => {
    const blob = pending.current;
    if (!drawable || !blob) return;
    try {
      // The promise itself goes to the clipboard inside the click, so a card still being drawn
      // keeps the click's permission to write.
      navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]).then(
        copied,
        // Refused because the drawing failed, or by the clipboard itself.
        () =>
          blob.then(
            () => toast(t("share.imageRefused"), "danger"),
            () => toast(t("share.failed"), "danger"),
          ),
      );
    } catch {
      toast(t("share.imageRefused"), "danger");
    }
  };
  // Each image that went out counts for the Star invitation's 分享战报后 (`shell/prompts.ts`); the
  // text alone does not.
  const copyImage = () =>
    writeImage(() => {
      toast(t("share.imageCopied"), "ok");
      noteShared();
    });
  // 复制并切到微信 / QQ: the image as 复制图片 copies it, then the app's window comes forward. winer
  // starts no program: an app without a window to show is the user's to open.
  const copyTo = (app: ChatApp) =>
    writeImage(() => {
      noteShared();
      store.backend.call("focus_chat_app", { app }).then(
        (focus) =>
          focus === "focused"
            ? toast(t("share.pasteInChat"), "ok")
            : toast(t(CHAT[app].open), "info"),
        () => toast(t(CHAT[app].open), "info"),
      );
    });
  const saveImage = async () => {
    const blob = pending.current;
    if (!card || !drawable || !blob || saving) return;
    setSaving(true);
    try {
      const name =
        card.kind === "match"
          ? card.championName
          : card.kind === "board"
            ? (card.sides[0].rows.find((row) => row.own)?.championName ?? "")
            : t(picking ? "share.pickedStem" : "share.recentStem");
      const file = await store.backend.call("save_export", {
        stem: exportStem(t("share.brand"), name, new Date(single ? (game?.startedAt ?? now) : now)),
        format: "png",
        contents: await base64(await blob),
      });
      toast(t("history.exported", { name: file }), "ok");
      noteShared();
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      setSaving(false);
    }
  };
  const copyText = async () => {
    if (!ready) return;
    try {
      await navigator.clipboard.writeText(text);
      toast(t("share.textCopied"), "ok");
    } catch {
      toast(t("share.textRefused"), "danger");
    }
  };

  const loadError = single
    ? detail.data
      ? null
      : detail.error
    : summary.data
      ? null
      : summary.error;
  const [metaBefore = "", metaAfter = ""] = t("share.meta", { size: "{size}" }).split("{size}");
  const idle = ready ? undefined : true;
  const undrawn = drawable ? undefined : true;
  return (
    <Dialog
      open
      onClose={onClose}
      size="lg"
      title={t(recent ? "share.recentTitle" : picking ? "share.pickedTitle" : "share.gameTitle")}
      closeLabel={t("common.close")}
      footer={
        <>
          {apps.length > 0 && (
            <div className="mr-auto flex items-center gap-2">
              {apps.map((app) => (
                <Button
                  key={app}
                  icon={MessageCircle}
                  aria-disabled={undrawn}
                  className="aria-disabled:opacity-50"
                  onClick={() => copyTo(app)}
                >
                  {t(CHAT[app].label)}
                </Button>
              ))}
            </div>
          )}
          <Button
            icon={Type}
            aria-disabled={idle}
            className="aria-disabled:opacity-50"
            onClick={copyText}
          >
            {t("share.copyText")}
          </Button>
          <Button
            icon={Download}
            loading={saving}
            aria-disabled={undrawn}
            className="aria-disabled:opacity-50"
            onClick={saveImage}
          >
            {t("share.saveImage")}
          </Button>
          <Button
            variant="primary"
            icon={Copy}
            data-autofocus
            aria-disabled={undrawn}
            className="aria-disabled:opacity-50"
            onClick={copyImage}
          >
            {t("share.copyImage")}
          </Button>
        </>
      }
    >
      <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_240px] gap-4 p-5">
        <div className="flex min-h-0 flex-col gap-2">
          <div className="flex min-h-0 flex-1 flex-col rounded-10 bg-inset p-4 hairline">
            <div
              ref={well}
              className={cx("min-h-0 flex-1", fitWidth ? "overflow-y-auto" : "overflow-hidden")}
            >
              {image && !failed ? (
                <button
                  type="button"
                  title={t(fitWidth ? "share.fitWhole" : "share.fitWidth")}
                  onClick={() => setFitWidth((value) => !value)}
                  className={cx(
                    "mx-auto block overflow-hidden shadow-[0_0_0_1px_var(--border)]",
                    fitWidth ? "cursor-zoom-out" : "cursor-zoom-in",
                  )}
                  style={{ width: WIDTH * scale, height: imageHeight * scale }}
                >
                  <img
                    src={image.url}
                    alt={image.card === card ? text : ""}
                    width={WIDTH * SCALE}
                    height={imageHeight * SCALE}
                    draggable={false}
                    className="block size-full"
                  />
                </button>
              ) : remake ? (
                <EmptyState compact title={t("share.remake")} />
              ) : failed || loadError ? (
                <ErrorNote
                  title={failed ? t("share.failed") : t("common.loadFailed")}
                  detail={errorMessage(failed ?? loadError)}
                  retryLabel={t("common.retry")}
                  onRetry={() => {
                    if (failed) setNonce((value) => value + 1);
                    else if (single) detail.reload();
                    else summary.reload();
                  }}
                />
              ) : (
                <Skeleton
                  className="mx-auto"
                  style={{ width: WIDTH * scale, height: height * scale }}
                />
              )}
            </div>
          </div>
          {image && image.card === card && image.rendered.missing > 0 && (
            <p className="flex items-start gap-1.5 text-[12px] leading-4 text-warning">
              <TriangleAlert size={13} strokeWidth={2} aria-hidden className="mt-0.5 shrink-0" />
              {t("share.missingIcons", { n: image.rendered.missing })}
            </p>
          )}
          {image && image.card === card && image.rendered.splashMissing && (
            <p className="text-[12px] leading-4 text-fg-muted">{t("share.noSplash")}</p>
          )}
        </div>
        <aside className="flex min-h-0 min-w-0 flex-col gap-4 overflow-y-auto">
          {picking && (
            <section className="flex flex-col gap-2">
              <h3 className="eyebrow">{t("share.card")}</h3>
              <Segmented<PickedView>
                size="sm"
                label={t("share.card")}
                value={pickedView}
                onChange={setPickedView}
                options={[
                  { value: "list", label: t("share.card.list") },
                  { value: "summary", label: t("share.card.summary") },
                ]}
              />
            </section>
          )}
          {single && (
            <section className="flex flex-col gap-2">
              <h3 className="eyebrow">{t("share.card")}</h3>
              <Segmented<GameCard>
                size="sm"
                label={t("share.card")}
                value={shown}
                onChange={setGameCard}
                options={[
                  { value: "match", label: t("share.card.personal") },
                  {
                    value: "board",
                    label: t("share.card.full"),
                    disabled: !boardOk,
                    title: boardOk ? undefined : t("share.card.arena"),
                  },
                ]}
              />
              {!boardOk && (
                <p className="text-[11px] leading-4 text-fg-subtle">{t("share.card.arena")}</p>
              )}
            </section>
          )}
          <section className="flex flex-col gap-2.5">
            <h3 className="eyebrow">{t("share.names")}</h3>
            <label className="flex items-center justify-between gap-3 text-[12.5px] text-fg">
              {t("share.showMine")}
              <Toggle checked={showMine} onChange={setShowMine} label={t("share.showMine")} />
            </label>
            {single && (
              <label
                className={cx(
                  "flex items-center justify-between gap-3 text-[12.5px]",
                  shown === "match" ? "text-fg-subtle" : "text-fg",
                )}
              >
                {t("share.showOthers")}
                <Toggle
                  checked={showOthers}
                  onChange={setShowOthers}
                  disabled={shown === "match"}
                  label={t("share.showOthers")}
                />
              </label>
            )}
            <p className="text-[11px] leading-4 text-fg-subtle">{t("share.privacy")}</p>
          </section>
          <section className="flex flex-col gap-2">
            <h3 className="eyebrow">{t("share.text")}</h3>
            <pre className="rounded-6 bg-inset px-3 py-2 font-[inherit] text-[12px] leading-[18px] whitespace-pre-wrap text-fg-muted select-text hairline">
              {text || "—"}
            </pre>
          </section>
          <p className="mt-auto text-[11px] text-fg-subtle">
            {metaBefore}
            <span className="mono">
              {WIDTH * SCALE} × {height * SCALE}
            </span>
            {metaAfter}
          </p>
        </aside>
      </div>
      {/* The card's palette (Hextech with the user's accent, dark), and the glyphs and logo the
          renderer reads from the app's own SVG instead of copies of their values. */}
      <div
        ref={probe}
        hidden
        aria-hidden
        data-theme="hextech"
        data-mode="dark"
        data-accent={accent}
      >
        <span data-ink />
        <span data-logo>
          <Logo size={20} />
        </span>
        {GLYPHS.map(([name, Icon]) => (
          <span key={name} data-glyph={name}>
            <Icon />
          </span>
        ))}
      </div>
    </Dialog>
  );
}
