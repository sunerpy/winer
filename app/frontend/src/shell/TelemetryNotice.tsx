// The usage statistics' one-time notice (the design's client.html, state 1): winer already sends,
// so it tells and asks nothing; 知道了 is its only button, and ✕, Esc and the scrim close it too,
// all counting as seen (`Onboarding.tsx` records it the moment it shows). 查看会发送的原样内容 opens
// the next report in place; 数据与隐私 opens the site's page in the browser.
import type { TelemetryStatus } from "@winer/shared";
import { Ban, Check, ExternalLink, Eye } from "lucide-react";
import { useState } from "react";

import { errorMessage } from "../lib/backend";
import { useT } from "../lib/i18n";
import { useStore } from "../lib/store";
import { TelemetryPayload } from "../pages/settings/TelemetryRows";
import { Button, Dialog, toast } from "../ui";

export function TelemetryNotice({ onClose }: { onClose: () => void }) {
  const t = useT();
  const store = useStore();
  const [shown, setShown] = useState(false);
  const [status, setStatus] = useState<TelemetryStatus | null>(null);

  const toggle = () => {
    if (!shown && !status)
      void store.backend
        .call("telemetry_status")
        .then(setStatus)
        .catch((error: unknown) => toast(errorMessage(error), "danger"));
    setShown((value) => !value);
  };
  const privacy = () =>
    void store.backend
      .call("open_docs", { page: "privacy" })
      .catch((error: unknown) => toast(errorMessage(error), "danger"));

  const sent = [
    ["telemetry.sendId", "telemetry.sendIdHint"],
    ["telemetry.sendVersions", "telemetry.sendVersionsHint"],
    ["telemetry.sendClient", "telemetry.sendClientHint"],
  ] as const;
  return (
    <Dialog
      open
      onClose={onClose}
      title={t("telemetry.noticeTitle")}
      closeLabel={t("common.close")}
      size="sm"
      dismissOnScrim
      footer={
        <Button variant="accent" className="min-w-[88px]" data-autofocus onClick={onClose}>
          {t("telemetry.gotIt")}
        </Button>
      }
    >
      <div className="flex min-h-0 flex-col gap-3 overflow-y-auto px-5 pt-4 pb-[18px]">
        <p className="text-[13px] leading-5 text-fg">{t("telemetry.noticeBody")}</p>
        <ul className="m-0 flex list-none flex-col rounded-6 bg-inset px-3 py-1 hairline">
          {sent.map(([title, hint]) => (
            <li key={title} className="flex gap-2.5 border-b border-border py-2 last:border-b-0">
              <Check
                size={14}
                strokeWidth={2}
                aria-hidden
                className="mt-[3px] shrink-0 text-accent-text"
              />
              <span>
                <b className="block text-[13px] font-medium text-fg">{t(title)}</b>
                <span className="text-[12px] leading-[18px] text-fg-muted">{t(hint)}</span>
              </span>
            </li>
          ))}
        </ul>
        <p className="flex gap-2 text-[12px] leading-[18px] text-fg-muted">
          <Ban size={14} strokeWidth={2} aria-hidden className="mt-0.5 shrink-0 text-fg-subtle" />
          <span>{t("telemetry.noSend")}</span>
        </p>
        <p className="text-[12px] leading-[18px] text-fg-muted">{t("telemetry.noticeWhen")}</p>
        {shown && status && <TelemetryPayload status={status} />}
        <div className="flex gap-4">
          <Button size="sm" variant="link" icon={Eye} aria-expanded={shown} onClick={toggle}>
            {shown ? t("telemetry.hidePayload") : t("telemetry.showPayload")}
          </Button>
          <Button size="sm" variant="link" icon={ExternalLink} onClick={privacy}>
            {t("telemetry.privacy")}
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
