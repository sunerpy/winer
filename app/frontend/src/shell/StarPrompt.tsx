// The GitHub Star invitation: a toast after the first game or a share card, a dialog after a while
// of use, and what every answer says. winer opens the repository's page in the browser through the
// shell (`open_repo`, the address fixed in Rust); it never asks GitHub anything.
import type { StarMoment } from "@winer/shared";
import { Star } from "lucide-react";
import { useId } from "react";

import { useT, type Translate } from "../lib/i18n";
import { type AppStore, useStore } from "../lib/store";
import { MANIFEST_ENTRIES } from "../whats-new/releases";
import { Dialog, GitHubTile, toast } from "../ui";
import { STAR_TOAST_MS } from "./prompts";

/** Only to copy, where the browser did not open: the window never opens an address itself. */
export const REPO_ADDRESS = "https://github.com/sunerpy/winer";

function StarGlyph({ size }: { size: number }) {
  return <Star size={size} strokeWidth={2} fill="currentColor" aria-hidden />;
}

async function copyLink(t: Translate): Promise<void> {
  try {
    await navigator.clipboard.writeText(REPO_ADDRESS);
    toast(t("star.copied"), "ok");
  } catch {
    toast(t("star.copyFailed"), "danger");
  }
}

/** 前往 GitHub Star, wherever it is pressed: opened, it is thanked and no prompt comes again; a
 *  browser that did not open counts nothing and offers the address. */
export async function openRepo(store: AppStore, t: Translate): Promise<boolean> {
  try {
    await store.backend.call("open_repo");
  } catch {
    toast(t("star.failed"), "danger", {
      actions: [{ label: t("star.copyLink"), variant: "outline", onClick: () => void copyLink(t) }],
    });
    return false;
  }
  toast(t("star.opened"), "ok");
  void store.loadOnboarding(MANIFEST_ENTRIES);
  return true;
}

/** 不再提示: said once, with where the Star still is. */
export async function starNever(store: AppStore, t: Translate): Promise<void> {
  try {
    await store.backend.call("star_never");
    toast(t("star.neverSaid"), "info");
  } catch {
    // Nothing recorded: the caps still hold, and the next prompt is days away.
  }
  void store.loadOnboarding(MANIFEST_ENTRIES);
}

/** The toast of 第一次成功使用 or 分享战报后: 20 s, held while pointed at, never taking the focus.
 *  ✕ and 以后再说 only close it (it counted as asked when it showed). Returns its id. */
export function starToast(store: AppStore, t: Translate, moment: StarMoment): number {
  const shared = moment === "shared";
  return toast(t(shared ? "star.sharedBody" : "star.firstBody"), "info", {
    title: t(shared ? "star.sharedTitle" : "star.firstTitle"),
    icon: <GitHubTile size={32} />,
    wide: true,
    duration: STAR_TOAST_MS,
    actions: [
      {
        label: t("star.goShort"),
        variant: "accent",
        icon: <StarGlyph size={13} />,
        onClick: () => void openRepo(store, t),
      },
      { label: t("star.later"), variant: "ghost", onClick: () => undefined },
      { label: t("star.never"), variant: "quiet", onClick: () => void starNever(store, t) },
    ],
  });
}

/** 用了一段时间's dialog. Its first focus is 以后再说, so Enter never opens the browser; ✕, Esc and
 *  the scrim are 以后再说 too. */
export function StarDialog({
  days,
  games,
  onClose,
}: {
  days: number;
  games: number;
  onClose: () => void;
}) {
  const t = useT();
  const store = useStore();
  const titleId = useId();
  const [before, after] = t("star.dialogSub", { days: "\u0000", games: "\u0001" }).split("\u0000");
  const [middle, end] = (after ?? "").split("\u0001");
  return (
    <Dialog
      open
      bare
      size="xs"
      labelledBy={titleId}
      title={t("star.dialogTitle")}
      closeLabel={t("common.close")}
      onClose={onClose}
      dismissOnScrim
    >
      <div className="flex flex-col items-center px-7 pt-7 pb-5 text-center">
        <GitHubTile size={52} />
        <h2 id={titleId} className="mt-4 text-[16px] font-semibold text-fg">
          {t("star.dialogTitle")}
        </h2>
        <p className="mt-1 text-[12.5px] text-fg-muted">
          {before}
          <span className="mono">{days}</span>
          {middle}
          <span className="mono">{games}</span>
          {end}
        </p>
        <p className="mt-3.5 text-[13px] leading-[21px] text-fg">{t("star.dialogBody")}</p>
        <button
          type="button"
          onClick={() => {
            onClose();
            void openRepo(store, t);
          }}
          className="mt-5 flex h-10 w-full items-center justify-center gap-2 rounded-pill bg-accent text-[14px] font-semibold text-accent-fg transition-[filter] duration-150 hover:brightness-105 active:brightness-95"
        >
          <StarGlyph size={15} />
          {t("star.go")}
        </button>
        <div className="mt-2 flex gap-1">
          <button
            type="button"
            data-autofocus
            onClick={onClose}
            className="h-7 rounded-6 px-2.5 text-[12px] text-fg-muted hover:text-fg hover-wash"
          >
            {t("star.later")}
          </button>
          <button
            type="button"
            onClick={() => {
              onClose();
              void starNever(store, t);
            }}
            className="h-7 rounded-6 px-2.5 text-[12px] text-fg-muted hover:text-fg hover-wash"
          >
            {t("star.never")}
          </button>
        </div>
        <p className="mt-3.5 w-full border-t border-border pt-3 text-[11.5px] leading-[17px] text-fg-subtle">
          {t("star.foot")}
        </p>
      </div>
    </Dialog>
  );
}
