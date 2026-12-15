// 自动化 › 配装推荐: the Live page's build panel and the champion recommendation, and their data
// sources: where each mode's numbers come from, and the augment descriptions. It acts for no one,
// unlike the rules around it; two of them (没有我的方案时用推荐, 自动写入装备方案) read its numbers,
// which is why it lives on this page. Shown whatever mode the page looks at, as 战力喊话 is.
import type { ModeSource, RiftSource } from "@winer/shared";

import { errorMessage } from "../../lib/backend";
import { useT } from "../../lib/i18n";
import { useSettings, useStore } from "../../lib/store";
import { Panel, Row, Segmented, Toggle, toast } from "../../ui";
import { AttentionLine } from "../related";

export function BuildsPanel() {
  const t = useT();
  const store = useStore();
  const settings = useSettings();
  const builds = settings.builds;
  const report = (error: unknown) => toast(errorMessage(error), "danger");
  const set = (change: Partial<typeof builds>) =>
    void store
      .updateSettings((value) => ({ ...value, builds: { ...value.builds, ...change } }))
      .catch(report);
  const setAugmentDetails = (augmentDetails: boolean) =>
    void store
      .updateSettings((value) => ({ ...value, general: { ...value.general, augmentDetails } }))
      .catch(report);
  const off = !builds.enabled;
  const modeOptions = [
    { value: "opGg" as const, label: t("loadout.source.opGg"), disabled: off },
    { value: "off" as const, label: t("loadout.source.off"), disabled: off },
  ];
  return (
    <Panel eyebrow={t("loadout.builds")} className="col-span-12">
      <p className="pb-1 text-[12px] leading-[18px] text-fg-muted">{t("loadout.buildsLead")}</p>
      <Row
        spot="general.builds"
        setting="general.builds"
        label={t("loadout.builds")}
        help={
          <>
            {t("loadout.buildsHint")}
            <AttentionLine id="general.builds" />
          </>
        }
      >
        <Toggle
          checked={builds.enabled}
          onChange={(enabled) => set({ enabled })}
          label={t("loadout.builds")}
        />
      </Row>
      <Row
        setting="general.recommend"
        label={t("loadout.recommend")}
        help={t("loadout.recommendHint")}
      >
        <Toggle
          checked={builds.recommend}
          disabled={off}
          onChange={(recommend) => set({ recommend })}
          label={t("loadout.recommend")}
        />
      </Row>
      <h3 className="eyebrow pt-5 pb-1">{t("loadout.sources")}</h3>
      <Row
        setting="general.riftSource"
        label={t("loadout.riftSource")}
        help={t("loadout.riftSourceHint")}
      >
        <Segmented<RiftSource>
          size="sm"
          label={t("loadout.riftSource")}
          value={builds.riftSource}
          options={[
            { value: "tencent", label: t("loadout.source.tencent"), disabled: off },
            { value: "opGg", label: t("loadout.source.opGg"), disabled: off },
          ]}
          onChange={(riftSource) => set({ riftSource })}
        />
      </Row>
      <Row
        setting="general.aramSource"
        label={t("loadout.aramSource")}
        help={t("loadout.opggSourceHint")}
      >
        <Segmented<ModeSource>
          size="sm"
          label={t("loadout.aramSource")}
          value={builds.aramSource}
          options={modeOptions}
          onChange={(aramSource) => set({ aramSource })}
        />
      </Row>
      <Row
        setting="general.arenaSource"
        label={t("loadout.arenaSource")}
        help={t("loadout.opggSourceHint")}
      >
        <Segmented<ModeSource>
          size="sm"
          label={t("loadout.arenaSource")}
          value={builds.arenaSource}
          options={modeOptions}
          onChange={(arenaSource) => set({ arenaSource })}
        />
      </Row>
      <Row
        setting="general.hextechFallback"
        label={t("loadout.hextechFallback")}
        help={t("loadout.hextechFallbackHint")}
      >
        <Toggle
          checked={builds.hextechFallback}
          disabled={off}
          onChange={(hextechFallback) => set({ hextechFallback })}
          label={t("loadout.hextechFallback")}
        />
      </Row>
      <Row
        setting="general.augmentDetails"
        label={t("settings.augmentDetails")}
        help={t("settings.augmentDetailsHint")}
      >
        <Toggle
          checked={settings.general.augmentDetails}
          onChange={setAugmentDetails}
          label={t("settings.augmentDetails")}
        />
      </Row>
    </Panel>
  );
}
