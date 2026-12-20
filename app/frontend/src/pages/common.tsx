// Pieces every page uses: the page frame, what to show while the client is not connected, and the
// restart as administrator, which typing into a game started from WeGame needs as well.
import { PlugZap, ShieldAlert } from "lucide-react";
import type { ReactNode } from "react";

import { errorMessage } from "../lib/backend";
import { cx } from "../lib/cx";
import { type MessageKey, useT } from "../lib/i18n";
import { useLive, useStore } from "../lib/store";
import { useAsync } from "../lib/useAsync";
import { Button, EmptyState, Hint, Lamp, toast } from "../ui";

/** What a setting's one-line help leaves out, behind the question mark beside its label (or at the
 *  end of a panel's lead line): named 「{label}：详细说明」, titled by `label`. */
export function MoreHint({
  label,
  text,
  className,
}: {
  label: string;
  text: string;
  className?: string;
}) {
  const t = useT();
  return (
    <Hint label={t("common.moreAbout", { label })} title={label} className={className}>
      <p>{text}</p>
    </Hint>
  );
}

/** A panel's lead line with its details behind the question mark at its end. */
export function LeadLine({
  text,
  label,
  more,
  className,
}: {
  text: string;
  label: string;
  more: string;
  className?: string;
}) {
  return (
    <p className={cx("flex items-center gap-1 text-[12px] leading-4 text-fg-muted", className)}>
      <span className="min-w-0">{text}</span>
      {/* 20px glyph in a 16px line: its margin keeps the line's height. */}
      <MoreHint label={label} text={more} className="-my-0.5" />
    </p>
  );
}

export function PageBody({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className={cx("@container mx-auto w-full max-w-(--page-limit) px-6 pt-5 pb-8", className)}>
      {children}
    </div>
  );
}

/** Restarts winer as administrator; the system asks first, and a refusal shows as a toast. */
export function useRelaunch() {
  const store = useStore();
  return () =>
    void store.backend
      .call("relaunch_elevated")
      .catch((error: unknown) => toast(errorMessage(error), "danger"));
}

/** Where typing into the game is switched on (自动化 › 战力喊话 and the Quick chat page), while
 *  winer runs without administrator rights: a game started from WeGame has them, and Windows drops
 *  the keys of a program with fewer, so nothing would reach it; with the restart that fixes it.
 *  Nothing while the feature it is for is off (`on`). Match details' shortcut says its own
 *  `message`: such a game's keys never reach winer either. */
export function GameRightsNote({
  message = "elevation.gameNote",
  on = true,
}: {
  message?: MessageKey;
  on?: boolean;
}) {
  const t = useT();
  const store = useStore();
  const relaunch = useRelaunch();
  const info = useAsync(() => store.backend.call("get_app_info"), [], on);
  if (!on || info.data?.elevated !== false) return null;
  return (
    <div
      role="note"
      className="my-2 flex flex-wrap items-center gap-x-4 gap-y-2 rounded-6 bg-warning-soft px-3 py-2.5 hairline"
    >
      <p className="min-w-0 flex-1 basis-[320px] text-[12.5px] leading-5 text-fg">{t(message)}</p>
      <Button variant="primary" size="sm" icon={ShieldAlert} onClick={relaunch}>
        {t("connection.relaunch")}
      </Button>
    </div>
  );
}

/** The connection, as one sentence with a lamp, and what to do about it. */
export function ConnectionBanner({ actions }: { actions?: ReactNode }) {
  const t = useT();
  const relaunch = useRelaunch();
  const connection = useLive((snapshot) => snapshot.connection);
  const phase = useLive((snapshot) => snapshot.phase);

  const [tone, title, hint] =
    connection.status === "connected"
      ? ([
          "ok",
          `${t("connection.connected")} · ${t(`phase.${phase}`)}`,
          connection.platformId,
        ] as const)
      : connection.status === "accessDenied"
        ? (["danger", t("connection.accessDenied"), t("connection.accessDeniedHint")] as const)
        : connection.status === "connecting"
          ? (["warn", t("connection.connecting"), t("connection.connectingHint")] as const)
          : (["idle", t("connection.searching"), t("connection.searchingHint")] as const);

  return (
    <div
      role="status"
      className={cx(
        "flex min-h-14 flex-wrap items-center gap-x-3 gap-y-2 rounded-10 px-4 py-2.5 hairline",
        connection.status === "accessDenied" ? "bg-danger-soft" : "bg-surface",
      )}
    >
      <Lamp
        tone={tone}
        size={10}
        pulse={connection.status === "connecting" || connection.status === "searching"}
      />
      <p className="text-[15px] font-semibold text-fg">{title}</p>
      {hint && <p className="min-w-0 flex-1 truncate text-[12.5px] text-fg-muted">{hint}</p>}
      <div className="ml-auto flex items-center gap-2">
        {connection.status === "accessDenied" && (
          <Button variant="primary" size="sm" icon={ShieldAlert} onClick={relaunch}>
            {t("connection.relaunch")}
          </Button>
        )}
        {actions}
      </div>
    </div>
  );
}

/** Renders `children` only while the client is connected; otherwise says why there is nothing. */
export function ConnectionGate({ offline, children }: { offline: string; children: ReactNode }) {
  const t = useT();
  const relaunch = useRelaunch();
  const status = useLive((snapshot) => snapshot.connection.status);
  if (status === "connected") return children;
  return (
    <EmptyState
      icon={status === "accessDenied" ? ShieldAlert : PlugZap}
      title={
        status === "accessDenied"
          ? t("connection.accessDenied")
          : status === "connecting"
            ? t("connection.connecting")
            : t("connection.searching")
      }
      actions={
        status === "accessDenied" ? (
          <Button variant="primary" icon={ShieldAlert} onClick={relaunch}>
            {t("connection.relaunch")}
          </Button>
        ) : undefined
      }
    >
      {status === "accessDenied" ? t("connection.accessDeniedHint") : offline}
    </EmptyState>
  );
}
