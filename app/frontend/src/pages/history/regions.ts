// The Tencent regions a history can be read from, by the client's platform ids, and how they are
// named; shared by the page and its share cards.
import type { Translate } from "../../lib/i18n";

export const HISTORY_REGIONS = [
  ["HN1", "history.region.hn1"],
  ["HN10", "history.region.hn10"],
  ["TJ100", "history.region.tj100"],
  ["TJ101", "history.region.tj101"],
  ["NJ100", "history.region.nj100"],
  ["GZ100", "history.region.gz100"],
  ["CQ100", "history.region.cq100"],
  ["BGP2", "history.region.bgp2"],
] as const;

/** A region's name, `HN1` → 艾欧尼亚; the id itself for one winer does not know. */
export function regionName(t: Translate, platformId: string): string {
  const known = HISTORY_REGIONS.find(([id]) => id === platformId.trim().toUpperCase());
  return known ? t(known[1]) : platformId;
}

/** A history command's region argument: none for the connected region. */
export function regionArgs(platformId?: string): { platformId?: string } {
  return platformId ? { platformId } : {};
}
