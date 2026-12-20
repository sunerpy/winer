// The 28px line under the content: where the client connection stands, the phase, and the
// shortcuts. What is in effect is counted once, on the overview's summary; the title bar's search
// icon opens the search from every page.
import { useT } from "../lib/i18n";
import { useLive } from "../lib/store";
import { Lamp } from "../ui";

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
      {/* The shortcuts give way, cut short with an ellipsis; Ctrl K's note shows only from xl (the
          title bar's search icon says it in its tooltip at every width). */}
      <span className="ml-auto flex min-w-0 items-center gap-2">
        <span className="hidden shrink-0 xl:inline">{t("status.search")}</span>
        <span aria-hidden className="hidden shrink-0 xl:inline">
          ·
        </span>
        <span className="hidden min-w-0 truncate lg:inline">{t("status.shortcuts")}</span>
      </span>
    </footer>
  );
}
