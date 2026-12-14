// 设置 › 关于 › 使用统计, read-only (the design's client.html, state 2): what winer sends and why,
// the last report and how it went, the next one exactly as it will go out, and the install id to
// quote for a deletion. No switch, no reset, no delete: the owner's decision (2026-12-14). A build
// without a statistics server says so in one line and nothing else.
import type { TelemetrySend, TelemetryStatus } from "@winer/shared";
import { ChevronDown, ChevronUp, Copy, Eye } from "lucide-react";
import { useId, useState } from "react";

import { errorMessage } from "../../lib/backend";
import { type Translate, useT } from "../../lib/i18n";
import { useStore } from "../../lib/store";
import { useAsync } from "../../lib/useAsync";
import { Button, ErrorNote, IconButton, Lamp, Row, Skeleton, toast } from "../../ui";

const PATH = "/v1/beat";

/** The request a report is, exactly as the shell sends it: its line and its body. */
export function TelemetryPayload({ status }: { status: TelemetryStatus }) {
  if (!status.endpoint || !status.next) return null;
  return (
    <pre
      data-testid="telemetry-payload"
      className="mono m-0 rounded-6 bg-inset px-3 py-2.5 text-[11.5px] leading-[18px] break-all whitespace-pre-wrap text-fg-muted hairline"
    >
      <span className="text-fg-subtle">
        POST {status.endpoint}
        {PATH}
      </span>
      {"\n"}
      <span className="text-fg">{status.next}</span>
    </pre>
  );
}

/** `7f3c9a2e…41d8`: enough to recognise, the whole to copy. */
export function maskedId(id: string): string {
  return id.length > 12 ? `${id.slice(0, 8)}…${id.slice(-4)}` : id;
}

function sentAt(at: number, t: Translate): string {
  const date = new Date(at);
  const pad = (n: number) => String(n).padStart(2, "0");
  const time = `${pad(date.getHours())}:${pad(date.getMinutes())}`;
  return new Date().toDateString() === date.toDateString()
    ? t("telemetry.today", { time })
    : `${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${time}`;
}

function outcomeText(last: TelemetrySend, t: Translate): string {
  switch (last.outcome.kind) {
    case "delivered":
      return t("telemetry.delivered");
    case "unreachable":
      return t("telemetry.unreachable");
    case "refused":
      return t("telemetry.refused", { status: last.outcome.status });
  }
}

function LastSend({ last }: { last: TelemetrySend | null }) {
  const t = useT();
  if (!last) return <span className="text-fg-subtle">{t("telemetry.lastNone")}</span>;
  const ok = last.outcome.kind === "delivered";
  return (
    <>
      <span className="flex items-center gap-1.5 text-fg">
        <Lamp tone={ok ? "ok" : "idle"} size={6} />
        <span className="mono">{sentAt(last.at, t)}</span>
        <span aria-hidden>·</span>
        {outcomeText(last, t)}
      </span>
      {!ok && <span className="mt-0.5 block text-fg-subtle">{t("telemetry.failedNote")}</span>}
    </>
  );
}

export function TelemetryRows() {
  const t = useT();
  const store = useStore();
  const title = useId();
  const status = useAsync(() => store.backend.call("telemetry_status"), []);
  const [open, setOpen] = useState(false);
  const data = status.data;

  const privacy = () =>
    void store.backend
      .call("open_docs", { page: "privacy" })
      .catch((error: unknown) => toast(errorMessage(error), "danger"));
  const copy = async (id: string) => {
    try {
      await navigator.clipboard.writeText(id);
      toast(t("telemetry.idCopied"), "ok");
    } catch {
      toast(t("telemetry.idCopyFailed", { id }), "danger");
    }
  };

  return (
    <section
      aria-labelledby={title}
      data-setting="about.telemetry"
      data-spot-row=""
      className="border-b border-border py-3"
    >
      <h3 id={title} className="text-[14px] font-medium text-fg">
        {t("telemetry.title")}
      </h3>
      {status.error !== undefined ? (
        <ErrorNote
          title={t("telemetry.loadFailed")}
          detail={errorMessage(status.error)}
          retryLabel={t("common.retry")}
          onRetry={status.reload}
        />
      ) : !data ? (
        <Skeleton className="mt-2 h-8 w-full" />
      ) : !data.endpoint ? (
        <p className="mt-0.5 text-[12px] leading-4 text-fg-muted">{t("telemetry.none")}</p>
      ) : (
        <>
          <p className="mt-1 text-[12px] leading-5 text-fg-muted">
            {t("telemetry.intro", { host: data.endpoint.replace(/^https?:\/\//, "") })}
            <button
              type="button"
              onClick={privacy}
              className="ml-1 font-medium text-accent-text underline-offset-4 hover:underline"
            >
              {t("telemetry.privacy")}
            </button>
          </p>
          <Row
            label={t("telemetry.last")}
            help={
              <>
                {t("telemetry.lastHint")}
                <span className="mt-1.5 block text-[12px]">
                  <LastSend last={data.last} />
                </span>
              </>
            }
          />
          <Row label={t("telemetry.payload")} help={t("telemetry.payloadHint")}>
            <Button
              size="sm"
              icon={open ? ChevronUp : ChevronDown}
              aria-expanded={open}
              onClick={() => setOpen((value) => !value)}
            >
              {open ? t("telemetry.collapse") : t("telemetry.expand")}
            </Button>
          </Row>
          {open && (
            <div className="flex flex-col gap-2 border-b border-border pb-3.5">
              <TelemetryPayload status={data} />
              <p className="flex items-start gap-1.5 text-[12px] leading-[18px] text-fg-muted">
                <Eye
                  size={13}
                  strokeWidth={2}
                  aria-hidden
                  className="mt-[3px] shrink-0 text-fg-subtle"
                />
                {t("telemetry.ipNote")}
              </p>
            </div>
          )}
          {data.id && (
            <Row label={t("telemetry.id")} help={t("telemetry.idHint")}>
              <span className="mono text-[12px] text-fg">{maskedId(data.id)}</span>
              <IconButton
                icon={Copy}
                size={24}
                label={t("telemetry.copyId")}
                onClick={() => data.id && void copy(data.id)}
              />
            </Row>
          )}
        </>
      )}
    </section>
  );
}
