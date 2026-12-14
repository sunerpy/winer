// Two lines that tie a setting to another place: 相关, where one feature is set in two pages (the
// bench, typing into the game), naming the other place and its value; and the line under a switch
// that keeps a feature switched on elsewhere from working, while it does.
import { ChevronRight, Link2, TriangleAlert } from "lucide-react";
import { useContext } from "react";

import { activeFeatures } from "../lib/activeFeatures";
import { cx } from "../lib/cx";
import { type MessageKey, useT } from "../lib/i18n";
import { type SettingId, pageName, pageOf, settingEntry, valueOf } from "../lib/settingsIndex";
import { useSettings } from "../lib/store";
import { ShellContext } from "../shell/navigation";
import { targetPath } from "../shell/noticeSource";
import { linkTitle } from "../shell/notices";
import { ValueReadout } from "../shell/ValueReadout";

/** A link to a row, in the accent, as the window names its place. */
function PlaceLink({ target }: { target: SettingId }) {
  const t = useT();
  const shell = useContext(ShellContext);
  const path = targetPath(target, t);
  // Outside the shell (a dialog drawn on its own) there is nowhere to go: the place is named.
  if (!shell) return <span className="font-medium text-fg">{path}</span>;
  return (
    <button
      type="button"
      onClick={() => shell.reveal(target)}
      title={linkTitle(target, shell.route.page, t)}
      className="inline-flex min-w-0 items-center gap-0.5 text-left font-medium text-accent-text hover:brightness-110"
    >
      <span className="min-w-0">{path}</span>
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

/** Under a switch that is off: the features switched on elsewhere that it keeps from working,
 *  each linked. Nothing while it keeps none. */
export function BlocksLine({ id }: { id: SettingId }) {
  const t = useT();
  const settings = useSettings();
  // What only the settings decide: whether this switch is the fix of a feature that is on.
  const blocked = activeFeatures(
    {
      settings,
      notices: [],
      elevated: null,
      hotkeys: null,
      plugin: null,
      connected: true,
      wegame: null,
    },
    t,
  ).filter(
    (feature) =>
      feature.on &&
      feature.id !== id &&
      feature.block?.fix.kind === "setting" &&
      feature.block.fix.target === id &&
      feature.block.fix.verb === "open",
  );
  if (blocked.length === 0) return null;
  return (
    <>
      {blocked.map((feature) => (
        <span
          key={feature.key}
          data-blocks={feature.id}
          className="mt-1.5 flex flex-wrap items-center gap-x-1.5 gap-y-1 text-[12px] text-warning"
        >
          <TriangleAlert size={12} strokeWidth={2} aria-hidden className="shrink-0" />
          <span>
            {t("deps.off", {
              page: pageName(pageOf(settingEntry(feature.id)), t),
              feature: feature.label,
            })}
          </span>
          <PlaceLink target={feature.id} />
        </span>
      ))}
    </>
  );
}
