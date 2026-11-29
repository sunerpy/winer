// 分享这一局 / 分享近期战绩: one dialog whose preview is the PNG it copies or saves (the personal card,
// the whole game, or the recent record for the page's filters) with the text beside it. The cards
// are worked out in ./model and drawn in ./render; none prints a #tag, a game id, a puuid or a note.
import type { MatchSummary } from "@winer/shared";
import { Copy, Download, Flame, TriangleAlert, Type } from "lucide-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

import { errorMessage } from "../../../lib/backend";
import { cx } from "../../../lib/cx";
import { FEATS } from "../../../lib/feats";
import { useCached } from "../../../lib/historyCache";
import { useLanguage, useT } from "../../../lib/i18n";
import { type AppStore, useCatalog, useLive, useSettings, useStore } from "../../../lib/store";
import { useAsync } from "../../../lib/useAsync";
import { Logo } from "../../../shell/Logo";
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
import { type ShareCard, boardAvailable, boardCard, matchCard, recordCard } from "./model";
import { HEIGHT, type Rendered, renderCard } from "./render";
import { shareText } from "./text";

export type ShareKind = "match" | "board" | "record";

export interface ShareDialogProps {
  /** The card the dialog shows; `null` while it is closed. */
  kind: ShareKind | null;
  onKind: (kind: ShareKind) => void;
  onClose: () => void;
  /** Whose history: the cards read this player's line. */
  puuid: string;
  /** The region the history is shown from; absent for the connected one. */
  platformId?: string;
  /** The user's own history: 显示我的名字 starts on. */
  isMe: boolean;
  /** The selected game, for 个人 and 全场. */
  game: MatchSummary | null;
  /** The games the current filters leave, newest first, for 近期战绩. */
  games: MatchSummary[];
  /** 近期战绩's scope in words, as the page counts it: `排位 · 近 7 天 · 27 场（不含重开）`. */
  scope: string;
  /** The champion the filters pick, if any: 近期战绩's art. */
  champion: number | null;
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

function OpenShare({
  kind,
  onKind,
  onClose,
  puuid,
  platformId,
  isMe,
  game,
  games,
  scope,
  champion,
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
  // Back to the defaults each time the dialog opens: a name shown once for a friend never rides
  // along afterwards. The card is the page's to remember.
  const [showMine, setShowMine] = useState(isMe);
  const [showOthers, setShowOthers] = useState(false);
  const [now] = useState(() => Date.now());
  const [fitWidth, setFitWidth] = useState(false);
  const [saving, setSaving] = useState(false);
  const recent = kind === "record";
  const region = regionName(t, platformId ?? current);
  const { titles } = settings.general;
  const { tiers, customTiers } = settings.automation.callout;

  // The game's scoreboard, through the page's cache: a client copy's score and award live there.
  const gameId = game?.gameId ?? 0;
  const detail = useCached(
    game ? store.history.detail(viewer, game.gameId, platformId) : undefined,
    () => store.backend.call("get_match_detail", { gameId, ...regionArgs(platformId) }),
    (value) => store.history.putDetail(viewer, value, platformId),
    { refresh: false, deps: [gameId, platformId], enabled: !recent && game !== null },
  );
  const summary = useCached(
    store.history.summary(viewer, puuid, platformId),
    () => store.backend.call("get_player_summary", { puuid, ...regionArgs(platformId) }),
    (value) => store.history.putSummary(viewer, value, platformId),
    { refresh: false, deps: [puuid, platformId], enabled: recent },
  );
  // Asked as the page asks it, once the record is in, so its words follow the rating settings.
  const standing = useAsync(
    () => store.backend.call("get_player_standing", { puuid, ...regionArgs(platformId) }),
    [puuid, platformId, tiers, customTiers.join("\n"), language, titles],
    recent && summary.data !== undefined,
  );
  const standingRead = standing.data !== undefined || standing.error !== undefined;

  const line = detail.data?.teams
    .flatMap((team) => team.players)
    .find((entry) => entry.puuid === puuid);
  const remake = !recent && Boolean(game?.line.remake || line?.remake);
  const boardOk = detail.data
    ? boardAvailable(detail.data)
    : game?.gameMode.toUpperCase() !== "CHERRY";
  const shown: ShareKind = kind === "board" && !boardOk ? "match" : kind;

  const card = useMemo<ShareCard | null>(() => {
    if (recent) {
      if (!summary.data || !standingRead) return null;
      return recordCard({
        games,
        scope,
        champion,
        summary: summary.data,
        standing: standing.data ?? null,
        crossRegion: platformId !== undefined,
        region,
        showMine,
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
    recent,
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
  const height = HEIGHT[card?.kind ?? (recent ? "record" : shown)];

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
  const imageHeight = image ? HEIGHT[image.card.kind] : height;
  const scale = fitWidth
    ? box.width / WIDTH
    : Math.min(box.width / WIDTH, box.height / imageHeight);

  const ready = card !== null;
  // The image buttons hand over a drawing, which starts once the splashes have answered (or
  // failed to); one that failed is the well's to say and to draw again.
  const drawable = ready && splashRead && !failed;
  const copyImage = () => {
    const blob = pending.current;
    if (!drawable || !blob) return;
    try {
      // The promise itself goes to the clipboard inside the click, so a card still being drawn
      // keeps the click's permission to write.
      navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]).then(
        () => toast(t("share.imageCopied"), "ok"),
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
            : t("share.recentStem");
      const file = await store.backend.call("save_export", {
        stem: exportStem(
          t("share.brand"),
          name,
          new Date(card.kind === "record" ? now : (game?.startedAt ?? now)),
        ),
        format: "png",
        contents: await base64(await blob),
      });
      toast(t("history.exported", { name: file }), "ok");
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

  const loadError = recent
    ? summary.data
      ? null
      : summary.error
    : detail.data
      ? null
      : detail.error;
  const [metaBefore = "", metaAfter = ""] = t("share.meta", { size: "{size}" }).split("{size}");
  const idle = ready ? undefined : true;
  const undrawn = drawable ? undefined : true;
  return (
    <Dialog
      open
      onClose={onClose}
      size="lg"
      title={t(recent ? "share.recentTitle" : "share.gameTitle")}
      closeLabel={t("common.close")}
      footer={
        <>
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
                    else if (recent) summary.reload();
                    else detail.reload();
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
          {!recent && (
            <section className="flex flex-col gap-2">
              <h3 className="eyebrow">{t("share.card")}</h3>
              <Segmented<ShareKind>
                size="sm"
                label={t("share.card")}
                value={shown}
                onChange={onKind}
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
            {!recent && (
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
