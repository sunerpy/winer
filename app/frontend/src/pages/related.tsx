// Two lines that tie a setting to another place: 相关, where one feature has a switch in two pages
// (typing into the game), naming the other place and its value; and the line on a row that says
// what keeps a feature switched on from working, on the row of the feature and on the row that
// fixes it, both read from the one judgement (`lib/activeFeatures.ts`).
import type { Settings } from "@winer/shared";
import { ChevronRight, Link2, TriangleAlert } from "lucide-react";
import { useContext } from "react";

import {
  type Feature,
  type PluginFeature,
  isPluginFeature,
  useActiveFeatures,
} from "../lib/activeFeatures";
import { cx } from "../lib/cx";
import { type MessageKey, type Translate, useT } from "../lib/i18n";
import { type SettingId, pageName, pageOf, settingEntry, valueOf } from "../lib/settingsIndex";
import { useSettings } from "../lib/store";
import { type JumpTarget, ShellContext } from "../shell/navigation";
import { fixLabel, targetPath } from "../shell/noticeSource";
import { linkTitle } from "../shell/notices";
import { ValueReadout } from "../shell/ValueReadout";

/** A link to a row (or a page), in the accent, as the window names its place (or as `label` says
 *  it). */
export function PlaceLink({ target, label }: { target: JumpTarget; label?: string }) {
  const t = useT();
  const shell = useContext(ShellContext);
  const text = label ?? targetPath(target, t);
  // Outside the shell (a dialog drawn on its own) there is nowhere to go: the place is named.
  if (!shell) return <span className="font-medium text-fg">{text}</span>;
  return (
    <button
      type="button"
      onClick={() => shell.reveal(target)}
      title={linkTitle(target, shell.route.page, t)}
      className="inline-flex min-w-0 items-center gap-0.5 text-left font-medium text-accent-text hover:brightness-110"
    >
      <span className="min-w-0">{text}</span>
      <ChevronRight size={12} strokeWidth={2} aria-hidden className="shrink-0" />
    </button>
  );
}

/** 相关: the same feature's other half, set elsewhere, with its value. */
export function RelatedLine({
  lead,
  target,
  className,
}: {
  lead: MessageKey;
  target: SettingId;
  className?: string;
}) {
  const t = useT();
  const settings = useSettings();
  return (
    <span
      data-related={target}
      className={cx(
        "flex flex-wrap items-center gap-x-1.5 gap-y-1 text-[12px] text-fg-muted",
        className,
      )}
    >
      <Link2 size={13} strokeWidth={2} aria-hidden className="shrink-0 text-fg-subtle" />
      <span>{t(lead)}</span>
      <PlaceLink target={target} />
      <ValueReadout value={valueOf(target, settings, t)} />
    </span>
  );
}

/** One problem a row shows: what it says, and where its link goes (none where the fix is this
 *  row, or right beside it). */
export interface Attention {
  key: string;
  text: string;
  link: { target: JumpTarget; label: string } | null;
  /** The feature's own setup is unfinished (`FeatureBlock.setup`): said in the muted tone. */
  quiet: boolean;
}

/** The same panel: no link is needed to go from one of its rows to another it names. */
function samePanel(a: SettingId, b: SettingId): boolean {
  const [one, other] = [settingEntry(a), settingEntry(b)];
  return pageOf(one) === pageOf(other) && one.section === other.section;
}

/** What the row that fixes `feature` says of it: what this row lacks for it (a mode, a champion,
 *  the shortcut), or what this switch, off, keeps from working. */
function fixText(feature: Feature, id: SettingId, t: Translate): string {
  const block = feature.block as NonNullable<Feature["block"]>;
  const named = { feature: feature.label };
  switch (block.reason.key) {
    case "active.block.noModes":
      return t("auto.scopeNone");
    case "active.block.noChampions":
      return t(
        feature.id === "automation.ban" ? "attention.noBanChampions" : "attention.noPickChampions",
        named,
      );
    case "active.block.noWishlist":
      return t("attention.noWishlist", named);
    case "active.block.noCalloutHotkey":
      return t("attention.noCalloutHotkey", named);
    // 赛后喊话's shortcut, set above 在游戏里输入 on its page: no switch of its own to be on.
    case "active.block.postGameInGameOff":
      return t("attention.postGameInGameOff", named);
  }
  if (block.fix.kind !== "setting" || block.fix.verb !== "open")
    return t(block.reason.key, block.reason.params);
  const page = pageOf(settingEntry(feature.id));
  if (page !== pageOf(settingEntry(id)))
    return t("deps.offOn", { ...named, page: pageName(page, t) });
  return t(feature.id === "automation.itemSets" ? "deps.offWrites" : "deps.off", named);
}

/** The line on the row that fixes `feature`, linked to the feature's row unless that is in the
 *  same panel. */
function fixSide(feature: Feature, id: SettingId, t: Translate): Attention {
  return {
    key: `fix-${feature.key}`,
    text: fixText(feature, id, t),
    quiet: feature.block?.setup ?? false,
    link: samePanel(feature.id, id)
      ? null
      : { target: feature.id, label: targetPath(feature.id, t) },
  };
}

/** What a blocked feature's own row says: why it does nothing, and the way to what fixes it (none
 *  where it is something to add right above it). */
function ownSide(feature: Feature, id: SettingId, t: Translate): Attention {
  const block = feature.block as NonNullable<Feature["block"]>;
  const fix = block.fix;
  return {
    key: `own-${feature.key}`,
    quiet: block.setup,
    text:
      block.reason.key === "active.block.noPostGameLines"
        ? t("attention.noPostGameLines")
        : t(block.reason.key, block.reason.params),
    link:
      fix.kind === "setting" && fix.target !== id && fix.verb !== "add"
        ? { target: fix.target, label: fixLabel(fix, t) }
        : null,
  };
}

/** What a row of an in-client feature switched on says while the loader keeps it from working:
 *  客户端增强 switched off, or the loader not running. */
function pluginSide(
  key: PluginFeature,
  features: readonly Feature[],
  settings: Settings,
  t: Translate,
): Attention[] {
  if (settings.plugin[key] !== true) return [];
  const out: Attention[] = [];
  const off = features.find((feature) => feature.key === "plugin.features");
  if (off?.on && off.block?.fix.kind === "setting")
    out.push({
      key: "plugin-off",
      text: t("attention.pluginOff"),
      link: { target: "plugin.auto", label: fixLabel(off.block.fix, t) },
      quiet: false,
    });
  const loader = features.find((feature) => feature.key === "plugin.auto");
  if (loader?.on && loader.block?.fix.kind === "setting")
    out.push({
      key: "plugin-loader",
      text: t(loader.block.reason.key, loader.block.reason.params),
      link: { target: "plugin.auto", label: fixLabel(loader.block.fix, t) },
      quiet: false,
    });
  return out;
}

/** The problems row `id` shows, from the judgement: of the features switched on that something
 *  keeps from working, those this row fixes, and the row's own. A refused shortcut says so in its
 *  own row (`HotkeyRow`), and the rights that typing into the game needs in their note
 *  (`GameRightsNote`): neither is repeated. */
export function attentionOf(
  id: SettingId,
  features: readonly Feature[],
  settings: Settings,
  t: Translate,
): Attention[] {
  if (isPluginFeature(id))
    return pluginSide(id.slice("plugin.".length) as PluginFeature, features, settings, t);
  const out: Attention[] = [];
  for (const feature of features) {
    const block = feature.block;
    if (!feature.on || !block || block.fix.kind !== "setting") continue;
    if (block.reason.key === "active.block.hotkeyRefused") continue;
    if (block.fix.target === id && feature.id !== id) out.push(fixSide(feature, id, t));
    // Its own row: the modes say theirs in the modes' row.
    else if (feature.id === id && block.reason.key !== "active.block.noModes")
      out.push(ownSide(feature, id, t));
  }
  return out;
}

/** The problems row `id` shows, as the window judges them now. */
export function useAttention(id: SettingId): Attention[] {
  const t = useT();
  const settings = useSettings();
  const features = useActiveFeatures();
  return attentionOf(id, features, settings, t);
}

/** Under a row, while a feature switched on does nothing: why, and the way to what fixes it. In
 *  the warning tone with its triangle when something else is in the way; in the muted tone, with
 *  no triangle, when the feature's own setup is unfinished (an empty list, no mode). Nothing while
 *  all is well. `className` places it (4px above it otherwise). */
export function AttentionLine({ id, className = "mt-1" }: { id: SettingId; className?: string }) {
  const items = useAttention(id);
  if (items.length === 0) return null;
  return (
    <>
      {items.map((item) => (
        <span
          key={item.key}
          data-attention={id}
          data-quiet={item.quiet || undefined}
          className={cx(
            "flex flex-wrap items-start gap-x-1.5 gap-y-1 text-[12px] leading-4",
            item.quiet ? "text-fg-subtle" : "text-warning",
            className,
          )}
        >
          {!item.quiet && (
            <TriangleAlert size={12} strokeWidth={2} aria-hidden className="mt-0.5 shrink-0" />
          )}
          <span>{item.text}</span>
          {item.link && <PlaceLink target={item.link.target} label={item.link.label} />}
        </span>
      ))}
    </>
  );
}
