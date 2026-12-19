// winer's WeChat account (公众号): the card that suggests it now and then, at rest (`prompts.ts`),
// and 设置 › 关于's QR code. Following is never asked for anything: nothing in winer waits on it and
// nothing is offered for it (WeChat's 运营规范 3.3.2 forbids both), and both say so. The QR code is
// an image bundled with the window: showing it reads nothing from the network, and winer neither
// knows nor checks whether anyone follows; 已关注 is the user's word, recorded on this PC.
import { Info } from "lucide-react";

import wechatQr from "../assets/wechat-qr.png";
import { useT, type Translate } from "../lib/i18n";
import { type AppStore, useStore } from "../lib/store";
import { MANIFEST_ENTRIES } from "../whats-new/releases";
import { Button, Dialog, toast } from "../ui";

/** The account's name, which the copy adds where it fits (`null` drops it: the copy needs none).
 *  「FirLab」 is the account README.md names, renamed on 2026-12-19 (the same account and QR code);
 *  its QR matches the owner's, module for module outside the logo (checked 2026-12-17). */
export const WECHAT_NAME: string | null = "FirLab";

/** The image is 258 px square at 6 px a module (37 modules and a margin of 3): drawn at 129 px,
 *  3 px a module, scaled without smoothing so every module stays a sharp square. */
export const QR_SIZE = 129;

/** The QR code on white, whatever the theme (a QR code reads dark on light), its own margin and
 *  the padding around it the quiet zone. */
export function WechatQr({ name = WECHAT_NAME }: { name?: string | null }) {
  const t = useT();
  return (
    <span className="block shrink-0 rounded-6 bg-white p-1.5 hairline">
      <img
        src={wechatQr}
        width={QR_SIZE}
        height={QR_SIZE}
        alt={name ? t("wechat.qrAltNamed", { name }) : t("wechat.qrAlt")}
        draggable={false}
        className="block"
        style={{ imageRendering: "pixelated" }}
      />
    </span>
  );
}

/** The QR code and its three lines: what the account posts with the suggestion to scan the code,
 *  that its name can be searched in WeChat too (how to scan, while no name is known), and that
 *  following or not changes nothing in winer. The card and 设置 › 关于's dialog show the same. */
function WechatBody({ name }: { name: string | null }) {
  const t = useT();
  return (
    <div className="flex items-start gap-[18px] px-5 pt-4 pb-[18px]">
      <WechatQr name={name} />
      <div className="min-w-0 flex-1">
        <p className="text-[13px] leading-5 text-fg">
          {name ? t("wechat.bodyNamed", { name }) : t("wechat.body")}
        </p>
        <p className="mt-2 text-[12px] leading-[18px] text-fg-muted">
          {name ? t("wechat.scanNamed", { name }) : t("wechat.scan")}
        </p>
        <p className="mt-2 flex gap-1.5 text-[12px] leading-[18px] text-fg-muted">
          <Info
            size={13}
            strokeWidth={2}
            aria-hidden
            className="mt-[2.5px] shrink-0 text-fg-subtle"
          />
          <span>{t("wechat.free")}</span>
        </p>
      </div>
    </div>
  );
}

/** 已关注: said once, with where the QR code still is. Nothing follows from it but the card not
 *  coming again. */
export async function wechatFollowed(store: AppStore, t: Translate): Promise<void> {
  try {
    await store.backend.call("wechat_followed");
    toast(t("wechat.followedSaid"), "ok");
  } catch {
    // Nothing recorded: the card's caps still hold, and the next one is a version and 14 days away.
  }
  void store.loadOnboarding(MANIFEST_ENTRIES);
}

/** The card by itself (关注 winer 的公众号). Its first focus is 以后再说, so Enter records nothing;
 *  ✕, Esc and the scrim are 以后再说 too. It counted as shown when it opened. */
export function WechatCard({
  onClose,
  name = WECHAT_NAME,
}: {
  onClose: () => void;
  name?: string | null;
}) {
  const t = useT();
  const store = useStore();
  return (
    <Dialog
      open
      onClose={onClose}
      title={t("wechat.title")}
      closeLabel={t("common.close")}
      size="sm"
      dismissOnScrim
      footer={
        <>
          <Button size="sm" data-autofocus onClick={onClose}>
            {t("wechat.later")}
          </Button>
          <Button
            size="sm"
            variant="accent"
            onClick={() => {
              onClose();
              void wechatFollowed(store, t);
            }}
          >
            {t("wechat.followed")}
          </Button>
        </>
      }
    >
      <WechatBody name={name} />
    </Dialog>
  );
}

/** 设置 › 关于 › 公众号's 显示二维码: the same QR code and lines, and nothing to answer. It never
 *  counts as a prompt. */
export function WechatQrDialog({
  onClose,
  name = WECHAT_NAME,
}: {
  onClose: () => void;
  name?: string | null;
}) {
  const t = useT();
  return (
    <Dialog
      open
      onClose={onClose}
      title={t("wechat.title")}
      closeLabel={t("common.close")}
      size="sm"
      dismissOnScrim
    >
      <WechatBody name={name} />
    </Dialog>
  );
}
