// A setting's current value as the search and the 相关 lines confirm it, never to change it: 开 or
// 关, a count, the combination or 未设置, a word.
import { useT } from "../lib/i18n";
import type { SettingValue } from "../lib/settingsIndex";
import { Badge } from "../ui";
import { Keycaps } from "../pages/settings/HotkeyRow";

export function ValueReadout({ value }: { value: SettingValue | null }) {
  const t = useT();
  if (!value) return null;
  switch (value.kind) {
    case "switch":
      return (
        <Badge tone={value.on ? "accent" : "neutral"}>
          {t(value.on ? "search.on" : "search.off")}
        </Badge>
      );
    case "count":
      return <span className="mono">{t("common.count", { n: value.n })}</span>;
    case "hotkey":
      return value.combo ? (
        <Keycaps combo={value.combo} />
      ) : (
        <span className="text-fg-subtle">{t("social.hotkeyOff")}</span>
      );
    case "text":
      return <span className="max-w-[180px] truncate">{value.text}</span>;
  }
}
