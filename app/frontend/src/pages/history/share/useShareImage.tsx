// A share card's image, drawn and handed over: what 分享这一局 / 分享近期战绩 / 分享所选对局 and the
// post-game report (赛后战报, `game/PostGameReport.tsx`) share. The card is drawn again whenever it
// changes; the newest drawing is what the clipboard gets, while the last one finished stays to be
// shown. The hook says what came of a handover and leaves the telling to its caller: the dialog
// toasts it, the report writes it under its buttons.
import { Flame } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";

import type { ChatApp, ChatFocus } from "../../../lib/backend";
import { FEATS } from "../../../lib/feats";
import { type AppStore, useSettings, useStore } from "../../../lib/store";
import { useAsync } from "../../../lib/useAsync";
import { Logo } from "../../../shell/Logo";
import { readKit } from "./canvas";
import type { ShareCard } from "./model";
import { type Rendered, renderCard } from "./render";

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
export async function base64(blob: Blob): Promise<string> {
  return (await dataUrl(blob)).replace(/^data:[^,]*,/u, "");
}

type Drawn =
  | { card: ShareCard; rendered: Rendered; url: string }
  | { card: ShareCard; error: unknown };

/** A drawing finished: the card it shows, what the renderer said of it and the PNG as a data URL. */
export type DrawnImage = Extract<Drawn, { url: string }>;

/** What came of handing the image over: the clipboard has it, the clipboard refused it, or the
 *  drawing it waited for failed. */
export type ImageOutcome = "copied" | "refused" | "failed";

/** 复制并切到微信 / QQ: the image's outcome and, once the clipboard has it, where the app's window
 *  is (`null` where bringing it forward failed). */
export interface ChatOutcome {
  outcome: ImageOutcome;
  focus: ChatFocus | null;
}

export interface ShareImage {
  /** The last drawing finished, for a preview. */
  image: DrawnImage | null;
  /** Why the card's drawing failed; `null` unless it did. */
  failed: unknown;
  /** The image can be handed over: there is a card, its splash has answered (or failed to), and
   *  its drawing did not fail. */
  drawable: boolean;
  /** The newest drawing's PNG while the image can be handed over, still on its way perhaps. */
  blob: () => Promise<Blob> | null;
  /** Draws the card again, after a failure. */
  redraw: () => void;
  /** Hands the newest drawing to the clipboard: call it inside the click, so a card still being
   *  drawn keeps the click's permission to write. `null` while there is nothing to hand over. */
  copy: () => Promise<ImageOutcome> | null;
  /** `copy`, then the chat app's window to the front once the clipboard has the image. winer starts
   *  no program: an app without a window to show is the user's to open. */
  copyTo: (app: ChatApp) => Promise<ChatOutcome> | null;
  /** The hidden element the renderer reads the palette, the glyphs and the logo from: render it
   *  once, anywhere in the component. */
  probe: ReactNode;
}

export function useShareImage(card: ShareCard | null): ShareImage {
  const store = useStore();
  const accent = useSettings().appearance.accent;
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
  // The image hands over a drawing, which starts once the splashes have answered (or failed to);
  // one that failed is the caller's to say and to draw again.
  const drawable = card !== null && splashRead && !failed;

  const blob = () => (drawable ? pending.current : null);
  const copy = (): Promise<ImageOutcome> | null => {
    const png = blob();
    if (!png) return null;
    try {
      // The promise itself goes to the clipboard inside the click, so a card still being drawn
      // keeps the click's permission to write.
      return navigator.clipboard.write([new ClipboardItem({ "image/png": png })]).then(
        () => "copied" as const,
        // Refused because the drawing failed, or by the clipboard itself.
        () =>
          png.then(
            () => "refused" as const,
            () => "failed" as const,
          ),
      );
    } catch {
      return Promise.resolve("refused");
    }
  };
  const copyTo = (app: ChatApp): Promise<ChatOutcome> | null =>
    copy()?.then((outcome): ChatOutcome | Promise<ChatOutcome> =>
      outcome === "copied"
        ? store.backend.call("focus_chat_app", { app }).then(
            (focus) => ({ outcome, focus }),
            () => ({ outcome, focus: null }),
          )
        : { outcome, focus: null },
    ) ?? null;

  return {
    image,
    failed,
    drawable,
    blob,
    redraw: () => setNonce((value) => value + 1),
    copy,
    copyTo,
    // The card's palette (Hextech with the user's accent, dark), and the glyphs and logo the
    // renderer reads from the app's own SVG instead of copies of their values.
    probe: (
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
    ),
  };
}
