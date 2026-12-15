// The 28px line under the content: where the client connection stands, how many features are in
// effect and how many need attention (opening the search on them, as the overview's summary
// does), and the shortcuts.
import { TriangleAlert, Zap } from "lucide-react";

import { needingAttention, useActiveFeatures, working } from "../lib/activeFeatures";
import { useT } from "../lib/i18n";
import { useLive } from "../lib/store";
import { Lamp } from "../ui";
import { useShell } from "./navigation";

/** 「N 项生效 · M 项需处理」, the second part in the warning tone, counted as the overview's
 *  summary counts them (`working`, `needingAttention`). Nothing while neither has anything to
 *  say. */
function ActiveReadout() {
  const t = useT();
  const { openSearch } = useShell();
  const features = useActiveFeatures();
  const active = working(features).length;
  const attention = needingAttention(features).length;
  if (active === 0 && attention === 0) return null;
  return (
    <button
      type="button"
      onClick={() => openSearch(attention > 0 ? "attention" : "active")}
      title={t("status.activeTitle")}
      className="mono inline-flex h-5 shrink-0 items-center gap-1.5 rounded-4 px-1.5 text-[11px] text-fg-muted transition-colors duration-150 hover-wash"
    >
      <Zap size={11} strokeWidth={2} aria-hidden />
      {active > 0 && t("status.active", { n: active })}
      {attention > 0 && (
        <>
          {active > 0 && <span aria-hidden>·</span>}
          <span className="inline-flex items-center gap-[3px] text-warning">
            <TriangleAlert size={11} strokeWidth={2} aria-hidden />
            {t("status.attention", { n: attention })}
          </span>
        </>
      )}
    </button>
  );
}

export function StatusBar() {
  const t = useT();
  const connection = useLive((snapshot) => snapshot.connection);
  const phase = useLive((snapshot) => snapshot.phase);
  const status = connection.status;
  return (
    <footer className="mono flex h-7 shrink-0 items-center gap-3 overflow-hidden border-t border-border bg-surface px-6 text-[11px] whitespace-nowrap text-fg-subtle">
      <span className="flex items-center gap-1.5">
        <Lamp
          tone={status === "connected" ? "ok" : status === "accessDenied" ? "danger" : "idle"}
          size={6}
          pulse={status === "connecting"}
        />
        {status === "connected"
          ? `${t("connection.connected")} · ${connection.platformId || "LCU"} · :${connection.port}`
          : status === "accessDenied"
            ? t("connection.accessDenied")
            : status === "connecting"
              ? t("connection.connecting")
              : t("connection.searching")}
      </span>
      {status === "connected" && (
        <>
          <span aria-hidden>·</span>
          <span>{t(`phase.${phase}`)}</span>
        </>
      )}
      {/* The readout stays whole; the shortcuts give way first, cut short with an ellipsis, and
          Ctrl K's note shows only from xl (the title bar says it at every width). */}
      <span className="ml-auto flex min-w-0 items-center gap-2">
        <ActiveReadout />
        <span className="hidden shrink-0 xl:inline">{t("status.search")}</span>
        <span aria-hidden className="hidden shrink-0 xl:inline">
          ·
        </span>
        <span className="hidden min-w-0 truncate lg:inline">{t("status.shortcuts")}</span>
      </span>
    </footer>
  );
}
