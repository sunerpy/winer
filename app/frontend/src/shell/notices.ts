import type { CalloutSkip, NoticeKind, PhraseTrigger, Settings } from "@winer/shared";
import { ShieldAlert } from "lucide-react";
import { createElement, useEffect, useRef } from "react";

import { SPACING_MS, secondsText } from "../lib/comeback";
import type { MessageKey, Translate } from "../lib/i18n";
import { useT } from "../lib/i18n";
import { namedStatus } from "../lib/presence";
import { isSettingId, pageOf, settingEntry } from "../lib/settingsIndex";
import { type Catalog, useCatalog, useNotices, useStore } from "../lib/store";
import { type ToastAction, type ToastLink, toast } from "../ui";
import type { JumpTarget, Page } from "./navigation";
import { FAILED_ACTIONS, fixLabel, noticeSource, targetPath } from "./noticeSource";

/** What a quick phrase that went out says, by what sent it. */
const PHRASE_SENT: Record<PhraseTrigger, MessageKey> = {
  shortcut: "phrase.notice.sent",
  asked: "phrase.notice.asked",
  done: "phrase.notice.thanked",
};

/** Why a shortcut sent nothing; a too-soon skip names the spacing it fell within (`spacingMs`, the
 *  three seconds for a notice that carries none). */
function skipped(t: Translate, reason: CalloutSkip, spacingMs: number | null = null): string {
  return t(`callout.skip.${reason}`, { s: secondsText(spacingMs ?? SPACING_MS) });
}

/** Why the post-game sentences were not typed: in their own words where theirs differ from the
 *  other shortcuts' (only in a running game, their own sentences, the Quick chat page's switch),
 *  the typing's otherwise. */
const POST_GAME_SKIPS: Partial<Record<CalloutSkip, MessageKey>> = {
  notNow: "postGame.skip.notNow",
  noLines: "postGame.skip.noLines",
  inGameOff: "postGame.skip.inGameOff",
};

function postGameSkipped(t: Translate, reason: CalloutSkip): string {
  const own = POST_GAME_SKIPS[reason];
  return own ? t(own) : skipped(t, reason);
}

/** One line describing what the core did, in the window's language. */
export function noticeText(kind: NoticeKind, t: Translate, catalog: Catalog | null): string {
  const champion = (id: number) => catalog?.champions.get(id)?.name ?? `#${id}`;
  switch (kind.kind) {
    case "accepted":
      return t("notice.accepted");
    case "declared":
      return t("notice.declared", { champion: champion(kind.championId) });
    case "picked":
      return t(kind.locked ? "notice.locked" : "notice.picked", {
        champion: champion(kind.championId),
      });
    case "banned":
      return t("notice.banned", { champion: champion(kind.championId) });
    case "playedAgain":
      return t("notice.playedAgain");
    case "swapped":
      return t("notice.swapped", { champion: champion(kind.championId) });
    case "calledOut":
      return t("notice.calledOut", { n: kind.lines });
    case "presenceRestored": {
      const status = namedStatus(kind.availability);
      return t("profile.notice.restored", {
        status: status ? t(`tools.status.${status}` as MessageKey) : kind.availability,
      });
    }
    case "presenceRefused":
      return t("profile.notice.refused");
    case "foreignLoader":
      return t(kind.yielded ? "plugin.notice.foreign" : "plugin.notice.foreignOff", {
        program: kind.program,
      });
    case "diagnosticsFailed":
      return t("diag.notice.failed", { version: kind.version, failed: kind.failed });
    // The automation by name where the action is known: the core's message may be in English.
    case "failed": {
      const action = FAILED_ACTIONS[kind.action];
      return action
        ? t("notice.failedNamed", { feature: t(action.name), message: kind.message })
        : t("notice.failed", { message: kind.message });
    }
    case "detailsFullScreen":
      return t("details.notice.fullScreen");
    // Runes, spells and item sets.
    case "loadoutApplied": {
      const name = champion(kind.championId);
      const halves = [
        ["runes", kind.runes],
        ["spells", kind.spells],
      ] as const;
      // Each half set up, with where it came from: 我的方案, the recommendation, the client's own.
      const parts = halves
        .filter(([, origin]) => origin !== null && origin !== "yours")
        .map(([what, origin]) =>
          t("loadout.notice.part", {
            what: t(`loadout.what.${what}`),
            origin: t(`loadout.origin.${origin ?? "mine"}`),
          }),
        );
      let line =
        parts.length > 0
          ? t("loadout.notice.applied", {
              champion: name,
              parts: parts.join(t("loadout.notice.and")),
            })
          : null;
      // What the player made for the champion themselves, put back as it came back into hand.
      const yours = halves.filter(([, origin]) => origin === "yours").map(([what]) => what);
      if (yours.length > 0) {
        const what = t(`loadout.what.${yours.length > 1 ? "both" : (yours[0] ?? "runes")}`);
        line = line
          ? t("loadout.notice.restoredToo", { applied: line, what })
          : t("loadout.notice.restored", { champion: name, what });
      }
      if (kind.noPage)
        line = line
          ? t("loadout.notice.noPageToo", { applied: line })
          : t("loadout.notice.noPage", { champion: name });
      if (kind.kept.length > 0) {
        const what = t(
          `loadout.what.${kind.kept.length > 1 ? "both" : kind.kept[0] === "runes" ? "runes" : "spells"}`,
        );
        line = line
          ? `${line}；${t("loadout.notice.kept", { what })}`
          : t("loadout.notice.keptOnly", { champion: name, what });
      }
      return line ?? "";
    }
    case "itemSetWritten":
      return t(kind.origin === "mine" ? "loadout.notice.itemSetMine" : "loadout.notice.itemSet", {
        champion: champion(kind.championId),
      });
    case "itemSetsFull":
      return t("loadout.itemSetsFull");
    // Rewards.
    case "rewardsClaimed":
      return kind.left > 0
        ? t("rewards.notice.claimedLeft", { n: kind.claimed, left: kind.left })
        : t("rewards.notice.claimed", { n: kind.claimed });
    case "rewardsFailed":
      return t("rewards.notice.failed", { n: kind.failed });
    // The callout's shortcut.
    case "typedInGame":
      return t("callout.notice.typed", { n: kind.lines });
    case "typingStopped":
      return t("callout.notice.stopped", { n: kind.lines, reason: skipped(t, kind.reason) });
    case "calloutSkipped":
      return t("callout.notice.skipped", { reason: skipped(t, kind.reason) });
    // The Quick chat page's shortcuts: each says which line, a quick message or a random one, and
    // where it went, or would have gone.
    case "comebackSent": {
      const place = t(`comeback.place.${kind.place}`);
      const m = kind.message;
      if (m === null)
        return kind.messages > 1
          ? t("comeback.notice.sentParts", { place, n: kind.messages })
          : t("comeback.notice.sent", { place });
      return kind.messages > 1
        ? t("comeback.notice.messageSentParts", { m, place, n: kind.messages })
        : t("comeback.notice.messageSent", { m, place });
    }
    case "comebackStopped": {
      const values = {
        place: t(`comeback.place.${kind.place}`),
        n: kind.sent,
        reason: skipped(t, kind.reason),
      };
      return kind.message === null
        ? t("comeback.notice.stopped", values)
        : t("comeback.notice.messageStopped", { ...values, m: kind.message });
    }
    case "comebackSkipped": {
      const values = {
        place: t(`comeback.place.${kind.place}`),
        reason: skipped(t, kind.reason, kind.spacingMs),
      };
      return kind.message === null
        ? t("comeback.notice.skipped", values)
        : t("comeback.notice.messageSkipped", { ...values, m: kind.message });
    }
    // Champ select's quick phrases, sent by their shortcut or by a trade's switches.
    case "phraseSent":
      return t(PHRASE_SENT[kind.trigger]);
    case "phraseSkipped":
      return t(kind.trigger === "done" ? "phrase.notice.thanksSkipped" : "phrase.notice.skipped", {
        reason: t(`phrase.skip.${kind.reason}`, {
          s: secondsText(kind.spacingMs ?? SPACING_MS),
        }),
      });
    // 赛后喊话: the post-game shortcut, which types into the game's chat for everyone.
    case "postGameSent":
      return t("postGame.notice.sent", { n: kind.lines });
    case "postGameStopped":
      return t("postGame.notice.stopped", {
        sent: kind.sent,
        total: kind.total,
        reason: postGameSkipped(t, kind.reason),
      });
    case "postGameSkipped":
      return t("postGame.notice.skipped", { reason: postGameSkipped(t, kind.reason) });
    // 玩家标记: marked players came into the match. Counts alone: who they are is on the Live page.
    case "markedPlayers": {
      const n = kind.allies + kind.enemies;
      if (kind.enemies === 0) return t("marks.notice.alert", { n });
      if (kind.allies === 0) return t("marks.notice.enemies", { n });
      return t("marks.notice.both", { n, allies: kind.allies, enemies: kind.enemies });
    }
  }
}

/** A notice about something winer could not do, drawn in the danger tone. */
export function isFailure(kind: NoticeKind): boolean {
  return (
    kind.kind === "failed" ||
    kind.kind === "presenceRefused" ||
    kind.kind === "detailsFullScreen" ||
    kind.kind === "diagnosticsFailed" ||
    kind.kind === "itemSetsFull" ||
    kind.kind === "rewardsFailed" ||
    // The callout's shortcut.
    kind.kind === "typingStopped" ||
    kind.kind === "calloutSkipped" ||
    // The Quick chat and Phrases pages' shortcuts.
    kind.kind === "comebackStopped" ||
    kind.kind === "comebackSkipped" ||
    kind.kind === "phraseSkipped" ||
    kind.kind === "postGameStopped" ||
    kind.kind === "postGameSkipped"
  );
}

/** Where a notice's link goes and how it reads: to what fixes a failure where something does,
 *  else to the setting that did it. The restart as administrator is a button of its own. */
export interface NoticeLinks {
  link: { target: JumpTarget; label: string; tone: "path" | "fix" } | null;
  relaunch: boolean;
}

export function noticeLinks(kind: NoticeKind, settings: Settings, t: Translate): NoticeLinks {
  const { source, fix } = noticeSource(kind, settings);
  if (fix?.kind === "setting")
    return { link: { target: fix.target, label: fixLabel(fix, t), tone: "fix" }, relaunch: false };
  return {
    link: source === null ? null : { target: source, label: targetPath(source, t), tone: "path" },
    relaunch: fix?.kind === "relaunch",
  };
}

/** A link's tooltip: the place it goes to, and that it leaves the Live page when that is open and
 *  the place is on another page. A row on the Live page itself is scrolled to, and the settings
 *  dialog opens over it: neither leaves it. */
export function linkTitle(target: JumpTarget, page: Page, t: Translate): string {
  const where = isSettingId(target) ? pageOf(settingEntry(target)) : target;
  const stays = where === "live" || where === "settings";
  return t(page === "live" && !stays ? "source.goLeavesLive" : "source.go", {
    path: targetPath(target, t),
  });
}

/** Every new notice also pops up as a toast, with its link: pressing it goes there and lights the
 *  row up (`reveal`); a failure the rights explain offers the restart itself. */
export function useNoticeToasts({
  reveal,
  relaunch,
  page,
}: {
  reveal: (target: JumpTarget) => void;
  relaunch: () => void;
  /** The page open now, read when a toast goes up. */
  page: () => Page;
}): void {
  const t = useT();
  const store = useStore();
  const catalog = useCatalog();
  const notices = useNotices();
  const seen = useRef(0);
  const latest = useRef({ reveal, relaunch, page });
  useEffect(() => {
    latest.current = { reveal, relaunch, page };
  });
  useEffect(() => {
    const fresh = notices.filter((notice) => notice.id > seen.current);
    if (fresh.length === 0) return;
    seen.current = Math.max(...fresh.map((notice) => notice.id));
    const settings = store.settings.get();
    for (const notice of fresh.reverse()) {
      // 玩家标记: the Live page's banner says it there; elsewhere a toast, its 查看 going there.
      const marked = notice.kind.kind === "markedPlayers";
      if (marked && latest.current.page() === "live") continue;
      const links = settings ? noticeLinks(notice.kind, settings, t) : null;
      const target = links?.link;
      const link: ToastLink | undefined = target
        ? {
            label: target.label,
            tone: target.tone,
            title: linkTitle(target.target, latest.current.page(), t),
            onClick: () => latest.current.reveal(target.target),
          }
        : undefined;
      const actions: ToastAction[] | undefined = links?.relaunch
        ? [
            {
              label: t("connection.relaunch"),
              variant: "outline",
              icon: createElement(ShieldAlert, { size: 13, strokeWidth: 2, "aria-hidden": true }),
              onClick: () => latest.current.relaunch(),
            },
          ]
        : marked
          ? [
              {
                label: t("marks.notice.view"),
                variant: "ghost",
                onClick: () => latest.current.reveal("live"),
              },
            ]
          : undefined;
      toast(noticeText(notice.kind, t, catalog), isFailure(notice.kind) ? "danger" : "ok", {
        link,
        actions,
      });
    }
  }, [notices, t, catalog, store]);
}
