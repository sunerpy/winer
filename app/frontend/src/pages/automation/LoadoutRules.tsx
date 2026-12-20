// The Automation page's runes and spells and its item sets: each a rule card like the others, with
// the user's own setups (我的方案, listed in a dialog of their own from 管理), the setups an older
// winer remembered, and a way to take winer's own changes back out.
import type { LoadoutRule } from "@winer/shared";
import { Bookmark, Eraser, Trash2 } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";

import { errorMessage } from "../../lib/backend";
import { useT } from "../../lib/i18n";
import { useLive, useSetupsChanged, useStore } from "../../lib/store";
import { useAsync } from "../../lib/useAsync";
import { useShell } from "../../shell/navigation";
import { Badge, Button, Panel, Row, Toggle, toast } from "../../ui";
import { MoreHint } from "../common";
import { AttentionLine } from "../related";
import { SetupsDialog } from "../settings/SetupsSection";

export function LoadoutPanel({
  eyebrow,
  rule,
  onChange,
  scope,
}: {
  eyebrow: string;
  rule: LoadoutRule;
  onChange: (change: (rule: LoadoutRule) => LoadoutRule) => void;
  scope: ReactNode;
}) {
  const t = useT();
  const store = useStore();
  const [managing, setManaging] = useState(false);
  // A jump to a setting on this page (the search, a toast's link) lands under the dialog: it
  // closes, as the settings dialog does for a page's setting.
  const { route } = useShell();
  useEffect(() => {
    if (route.jump) setManaging(false);
  }, [route.jump]);
  // A setup saved in champ select is one more: champ select's view moving is when to count again,
  // and so is any change made in 我的方案's dialog, which keeps this page under it.
  const revision = useLive((snapshot) => snapshot.champSelect?.loadout?.revision ?? 0);
  const phase = useLive((snapshot) => snapshot.phase);
  const managed = useSetupsChanged();
  const summary = useAsync(
    () => store.backend.call("get_loadout_summary"),
    [phase, revision, managed],
  );
  const [busy, setBusy] = useState<"presets" | "legacy" | null>(null);
  const presets = summary.data?.presets ?? 0;
  const legacy = summary.data?.legacy ?? null;
  const clear = async (what: "presets" | "legacy") => {
    setBusy(what);
    try {
      await store.backend.call(what === "presets" ? "clear_loadout_presets" : "clear_loadouts");
      summary.reload();
      toast(t(what === "presets" ? "loadout.forgotten" : "loadout.legacyDeleted"), "ok");
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      setBusy(null);
    }
  };
  return (
    <Panel eyebrow={eyebrow} className="col-span-12">
      <Row
        setting="automation.loadout"
        label={t("loadout.rule")}
        more={<MoreHint label={t("loadout.rule")} text={t("loadout.ruleMore")} />}
        help={
          <>
            {t("loadout.ruleHint")}
            <AttentionLine id="automation.loadout" />
          </>
        }
      >
        <Toggle
          checked={rule.applyMine}
          onChange={(applyMine) => onChange((value) => ({ ...value, applyMine }))}
          label={t("loadout.rule")}
        />
      </Row>
      {scope}
      <Row
        setting="automation.loadout.recommended"
        label={t("loadout.recommended")}
        more={<MoreHint label={t("loadout.recommended")} text={t("loadout.recommendedMore")} />}
        help={
          <>
            {t("loadout.recommendedHint")}
            <AttentionLine id="automation.loadout.recommended" />
          </>
        }
      >
        <Toggle
          checked={rule.recommended}
          onChange={(recommended) => onChange((value) => ({ ...value, recommended }))}
          label={t("loadout.recommended")}
        />
      </Row>
      <Row
        spot="action.forgetSetups"
        setting="action.forgetSetups"
        label={t("loadout.presets", { n: presets })}
        help={t("loadout.presetsHint")}
      >
        <Button size="sm" variant="ghost" icon={Bookmark} onClick={() => setManaging(true)}>
          {t("loadout.presetsManage")}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          icon={Eraser}
          loading={busy === "presets"}
          disabled={presets === 0 || busy !== null}
          onClick={() => void clear("presets")}
        >
          {t("loadout.forget")}
        </Button>
      </Row>
      {legacy !== null && (
        <Row
          setting="action.deleteLegacy"
          label={t("loadout.legacy")}
          help={legacy > 0 ? t("loadout.legacyCount", { n: legacy }) : t("loadout.legacyNone")}
        >
          <Button
            size="sm"
            variant="ghost"
            icon={Trash2}
            loading={busy === "legacy"}
            disabled={busy !== null}
            onClick={() => void clear("legacy")}
          >
            {t("loadout.legacyDelete")}
          </Button>
        </Row>
      )}
      <p className="pt-3 text-[12px] leading-4 text-fg-muted">{t("loadout.pageNote")}</p>
      <SetupsDialog open={managing} onClose={() => setManaging(false)} />
    </Panel>
  );
}

export function ItemSetsPanel({
  eyebrow,
  enabled,
  onChange,
  scope,
}: {
  eyebrow: string;
  enabled: boolean;
  onChange: (enabled: boolean) => void;
  scope: ReactNode;
}) {
  const t = useT();
  const store = useStore();
  const connected = useLive((snapshot) => snapshot.connection.status === "connected");
  const [busy, setBusy] = useState(false);
  const clear = async () => {
    setBusy(true);
    try {
      const removed = await store.backend.call("clear_item_sets");
      toast(t("loadout.clearedItemSets", { n: removed }), "ok");
    } catch (error) {
      toast(errorMessage(error), "danger");
    } finally {
      setBusy(false);
    }
  };
  return (
    <Panel
      eyebrow={eyebrow}
      right={<Badge tone="warning">{t("loadout.experimental")}</Badge>}
      className="col-span-12"
    >
      <Row
        setting="automation.itemSets"
        label={t("loadout.itemSets")}
        help={
          <>
            {t("loadout.itemSetsHint")}
            <AttentionLine id="automation.itemSets" />
          </>
        }
      >
        <Toggle checked={enabled} onChange={onChange} label={t("loadout.itemSets")} />
      </Row>
      {scope}
      <Row
        setting="action.clearItemSets"
        label={t("loadout.clearItemSets")}
        help={t("loadout.itemSetsNote")}
      >
        <Button
          size="sm"
          variant="ghost"
          icon={Trash2}
          loading={busy}
          disabled={!connected}
          onClick={() => void clear()}
        >
          {t("loadout.clearItemSets")}
        </Button>
      </Row>
    </Panel>
  );
}
