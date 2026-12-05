// A line's role in one game (坦克, 法师, …) as a quiet chip: the history's rows and the scoreboard
// show it. The core decides it (role::game_role in crates/core).
import type { Role } from "@winer/shared";

import { ROLE_NAME } from "../lib/ability";
import { cx } from "../lib/cx";
import { useT } from "../lib/i18n";

export function RoleChip({ role, className }: { role: Role | null; className?: string }) {
  const t = useT();
  if (!role) return null;
  const name = t(ROLE_NAME[role]);
  return (
    <span
      title={t("role.title", { role: name })}
      className={cx(
        "inline-flex h-4 shrink-0 items-center rounded-4 bg-fg/10 px-1 text-[11px] leading-none font-medium whitespace-nowrap text-fg-muted",
        className,
      )}
    >
      {name}
    </span>
  );
}
