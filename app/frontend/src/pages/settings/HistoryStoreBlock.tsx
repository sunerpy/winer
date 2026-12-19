// Settings › About › Storage › 战绩缓存 (DESIGN.md › Settings, the storage block): the history kept on
// this machine. The switch (off asks first, then the file goes), the space used against the cap in
// three kinds, the cap as a Segmented (a lower one takes effect at once and says what went), and
// 清除战绩缓存, asked again within 4 s as 我的方案's delete is. 清理缓存 leaves all of it alone.
import type { HistoryStoreReport, HistoryTrim, StoredShare } from "@winer/shared";
import { Trash2 } from "lucide-react";
import { type CSSProperties, useEffect, useId, useState } from "react";

import { errorMessage } from "../../lib/backend";
import { type Translate, useLanguage, useT } from "../../lib/i18n";
import { capText } from "../../lib/settingsIndex";
import { useSettings, useStore } from "../../lib/store";
import { Button, Lamp, Segmented, Toggle, toast } from "../../ui";
import { formatSize } from "./storage";

/** The caps offered, in MB (`HistoryStoreSettings::CAPS`). */
export const CAPS = [128, 256, 512, 1024, 2048] as const;
type Cap = `${(typeof CAPS)[number]}`;

/** How long 确认清除 waits for the second click. */
const CONFIRM_MS = 4000;

/** Each kind's colour on the meter and in its legend: one's own in the accent, those looked at
 *  half of it, those met a neutral. */
const SWATCH: Record<"me" | "viewed" | "met", CSSProperties> = {
  me: { background: "var(--accent)" },
  viewed: { background: "color-mix(in oklab, var(--accent) 50%, var(--inset2))" },
  met: { background: "color-mix(in oklab, var(--fg-subtle) 55%, var(--inset2))" },
};

/** What a lower cap removed, as one line; nothing when nothing went. */
export function trimLine(trim: HistoryTrim, t: Translate, language: string): string | null {
  if (trim.players === 0 && trim.games === 0) return null;
  return t(trim.own ? "storage.history.trimmedOwn" : "storage.history.trimmed", {
    players: trim.players.toLocaleString(language),
    games: trim.games.toLocaleString(language),
    size: formatSize(trim.bytes),
  });
}

function Legend({
  kind,
  share,
  t,
  language,
}: {
  kind: "me" | "viewed" | "met";
  share: StoredShare;
  t: Translate;
  language: string;
}) {
  const count =
    kind === "me"
      ? t(
          share.complete || share.games === 0
            ? "storage.history.games"
            : "storage.history.recentGames",
          {
            n: share.games.toLocaleString(language),
          },
        )
      : t("storage.history.players", { n: share.players.toLocaleString(language) });
  return (
    <span className="flex items-center gap-1.5 whitespace-nowrap">
      <i aria-hidden className="block size-2 rounded-[2px]" style={SWATCH[kind]} />
      {t(`storage.history.${kind}`)}{" "}
      <span className="mono text-[11.5px] text-fg">{formatSize(share.bytes)}</span>
      <span> · {count}</span>
    </span>
  );
}

export function HistoryStoreBlock({
  report,
  onChanged,
}: {
  /** The cache's figures, once the storage report has come. */
  report: HistoryStoreReport | undefined;
  /** Something changed: the storage report is read again. */
  onChanged: () => void;
}) {
  const t = useT();
  const language = useLanguage();
  const store = useStore();
  const { enabled, capMb } = useSettings().history.store;
  const title = useId();
  const [asking, setAsking] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<string | null>(null);

  useEffect(() => {
    if (!confirming) return undefined;
    const timer = setTimeout(() => setConfirming(false), CONFIRM_MS);
    return () => clearTimeout(timer);
  }, [confirming]);

  const save = (change: Partial<{ enabled: boolean; capMb: number }>) =>
    store.updateSettings((settings) => ({
      ...settings,
      history: { ...settings.history, store: { ...settings.history.store, ...change } },
    }));

  const run = async (work: () => Promise<void>) => {
    setBusy(true);
    try {
      await work();
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      setBusy(false);
      onChanged();
    }
  };

  const toggle = (next: boolean) => {
    setResult(null);
    if (!next) {
      setAsking(true);
      return;
    }
    // Pressed again while it asks: the question is taken back, and the switch stays on.
    if (asking) {
      setAsking(false);
      return;
    }
    void run(() => save({ enabled: true }));
  };
  const turnOff = () =>
    void run(async () => {
      setAsking(false);
      await save({ enabled: false });
      // What the window drew from it goes too.
      store.history.clear();
    });
  const chooseCap = (value: Cap) => {
    const next = Number(value);
    if (next === capMb) return;
    setResult(null);
    void run(async () => {
      await save({ capMb: next });
      // A higher cap removes nothing.
      if (next > capMb) return;
      const trim = await store.backend.call("trim_history_store");
      setResult(trimLine(trim, t, language));
    });
  };
  const clear = () => {
    setResult(null);
    if (!confirming) {
      setConfirming(true);
      return;
    }
    setConfirming(false);
    void run(async () => {
      await store.backend.call("clear_history_store");
      store.history.clear();
      setResult(t("storage.history.cleared"));
    });
  };

  const used = report?.bytes ?? 0;
  const cap = capMb * 1024 * 1024;
  const share = (bytes: number) => `${Math.min(100, (bytes / cap) * 100)}%`;
  const problem = report?.problem ?? null;
  return (
    <section
      aria-labelledby={title}
      data-setting="history.store"
      data-spot-row=""
      className="mt-3 flex flex-col gap-2.5 rounded-6 bg-inset px-3.5 py-3 hairline"
    >
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <h4 id={title} className="text-[13px] font-medium text-fg">
            {t("storage.history.title")}
          </h4>
          <p className="mt-px text-[11.5px] leading-4 text-fg-subtle">
            {t("storage.history.hint")}
          </p>
        </div>
        <label className="flex items-center gap-2 text-[12.5px] whitespace-nowrap text-fg">
          {t("storage.history.switch")}
          <Toggle checked={enabled && !asking} onChange={toggle} disabled={busy} />
        </label>
      </div>
      {asking && (
        <p role="alert" className="flex items-center gap-2 text-[12px] leading-5 text-fg-muted">
          <span className="min-w-0 flex-1">{t("storage.history.offAsk")}</span>
          <Button size="sm" variant="ghost" onClick={() => setAsking(false)}>
            {t("common.cancel")}
          </Button>
          <Button size="sm" variant="danger" onClick={turnOff}>
            {t("storage.history.offConfirm")}
          </Button>
        </p>
      )}
      {problem && (
        <p role="status" className="flex items-baseline gap-2 text-[12px] leading-5 text-fg-muted">
          <Lamp tone="warn" size={6} />
          {t(`storage.history.problem.${problem}`)}
        </p>
      )}
      {!enabled ? (
        <p className="text-[12px] leading-5 text-fg-muted">{t("storage.history.off")}</p>
      ) : (
        <>
          <div className="flex items-baseline gap-1.5 text-[12.5px]">
            <span className="mono text-[16px] text-fg">{formatSize(used)}</span>
            <span className="text-fg-subtle">/ {capText(capMb)}</span>
            <span className="mono ml-auto text-[11px] text-fg-subtle">
              {Math.round((used / cap) * 100)}%
            </span>
          </div>
          <div
            role="img"
            aria-label={t("storage.history.meter", {
              used: formatSize(used),
              cap: capText(capMb),
            })}
            title={t("storage.history.meter", { used: formatSize(used), cap: capText(capMb) })}
            className="flex h-1.5 overflow-hidden rounded-[3px] bg-inset2 hairline"
          >
            {report &&
              (["me", "viewed", "met"] as const).map((kind) => (
                <i
                  key={kind}
                  className="block h-full"
                  style={{ ...SWATCH[kind], width: share(report[kind].bytes) }}
                />
              ))}
          </div>
          {report && (
            <div className="flex flex-wrap gap-x-4 gap-y-1 text-[11.5px] text-fg-muted">
              {(["me", "viewed", "met"] as const).map((kind) => (
                <Legend key={kind} kind={kind} share={report[kind]} t={t} language={language} />
              ))}
            </div>
          )}
          <div
            className="flex items-center gap-2.5"
            data-setting="history.storeCap"
            data-spot-row=""
          >
            <span className="text-[12.5px] text-fg">{t("storage.history.cap")}</span>
            <Segmented<Cap>
              size="sm"
              label={t("storage.history.capLabel")}
              value={String(capMb) as Cap}
              onChange={chooseCap}
              options={CAPS.map((each) => ({ value: String(each) as Cap, label: capText(each) }))}
            />
            <span className="ml-auto" data-setting="action.clearHistoryStore" data-spot-row="">
              <Button
                size="sm"
                variant={confirming ? "danger" : "ghost"}
                icon={Trash2}
                disabled={busy}
                className={confirming ? undefined : "text-danger!"}
                onClick={(event) => {
                  // A double click's second click lands on the button already asking.
                  if (event.detail > 1) return;
                  clear();
                }}
              >
                {confirming
                  ? t("storage.history.confirmClear", { size: formatSize(used) })
                  : t("storage.history.clear")}
              </Button>
            </span>
          </div>
          <p className="text-[11.5px] leading-4 text-fg-subtle">{t("storage.history.rule")}</p>
          {confirming && (
            <p className="text-[11.5px] leading-4 text-fg-muted">
              {t("storage.history.confirmClearHint")}
            </p>
          )}
        </>
      )}
      {result && (
        <p role="status" className="flex items-baseline gap-2 text-[12px] leading-5 text-fg-muted">
          <Lamp tone="ok" size={6} />
          {result}
        </p>
      )}
    </section>
  );
}
