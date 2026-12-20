// The Ctrl K search over `settingsIndex.ts`: what a query finds, best first, and which characters
// matched. A label that starts with the query beats one that holds it, which beats one that holds
// its words or its characters in order (换英雄 finds 自动换心愿英雄), then a synonym, then the
// section's name, then the help. Everything is local: no pinyin, no players, nothing fetched.
import type { Translate } from "./i18n";
import { SETTINGS, type SettingEntry, pageOf, pathOf } from "./settingsIndex";

/** A run of matched characters, `[start, end)` in the string shown. */
export interface Range {
  start: number;
  end: number;
}

export interface SettingMatch {
  entry: SettingEntry;
  /** Higher is better: 6 the label's start … 1 its help. */
  rank: number;
  label: string;
  /** Where it lives, page › section (› group), without the row. */
  path: string;
  /** Matched in the label. */
  labelRanges: Range[];
  /** Matched in the path (a section's name). */
  pathRanges: Range[];
}

export const RANK = {
  labelStart: 6,
  label: 5,
  labelWords: 4,
  synonym: 3,
  section: 2,
  help: 1,
} as const;

const CJK = /[㐀-鿿]/u;

function normalize(text: string): string {
  return text.toLocaleLowerCase().replace(/\s+/g, " ").trim();
}

/** The characters of `term` in order inside `text`, as single-character ranges; for CJK alone,
 *  where every character is a word. */
function subsequence(text: string, term: string): Range[] | null {
  if (!CJK.test(term)) return null;
  const ranges: Range[] = [];
  let from = 0;
  for (const char of term) {
    if (char === " ") continue;
    const at = text.indexOf(char, from);
    if (at < 0) return null;
    ranges.push({ start: at, end: at + char.length });
    from = at + char.length;
  }
  return ranges;
}

/** Merges touching ranges, so 换英雄 inside a word marks one run. */
function merged(ranges: Range[]): Range[] {
  const sorted = [...ranges].sort((a, b) => a.start - b.start);
  const out: Range[] = [];
  for (const range of sorted) {
    const last = out.at(-1);
    if (last && range.start <= last.end) last.end = Math.max(last.end, range.end);
    else out.push({ ...range });
  }
  return out;
}

/** Each word of the query inside `text` (contained, or its CJK characters in order). */
function words(text: string, query: string): Range[] | null {
  const ranges: Range[] = [];
  for (const term of query.split(" ")) {
    const at = text.indexOf(term);
    if (at >= 0) {
      ranges.push({ start: at, end: at + term.length });
      continue;
    }
    const chars = subsequence(text, term);
    if (!chars) return null;
    ranges.push(...chars);
  }
  return merged(ranges);
}

function match(entry: SettingEntry, query: string, t: Translate): SettingMatch | null {
  const label = t(entry.label);
  const path = pathOf(entry.id, t, { row: false }).join(" › ");
  const base = { entry, label, path, labelRanges: [] as Range[], pathRanges: [] as Range[] };
  const lowLabel = normalize(label);
  const at = lowLabel.indexOf(query);
  if (at === 0)
    return { ...base, rank: RANK.labelStart, labelRanges: [{ start: 0, end: query.length }] };
  if (at > 0)
    return { ...base, rank: RANK.label, labelRanges: [{ start: at, end: at + query.length }] };
  const inLabel = words(lowLabel, query);
  if (inLabel) return { ...base, rank: RANK.labelWords, labelRanges: inLabel };
  if (entry.synonyms) {
    const synonyms = normalize(t(entry.synonyms)).split(" ");
    if (
      synonyms.some(
        (word) =>
          word.includes(query) ||
          // A query holding a synonym, as long as the synonym is most of it (秒接对局 → 秒接).
          (word.length >= 2 && word.length * 2 >= query.length && query.includes(word)),
      )
    )
      return { ...base, rank: RANK.synonym };
  }
  const lowPath = normalize(path);
  const inPath = lowPath.indexOf(query);
  // The page's own name is not a section: 自动化 would find every row on the page.
  const pageLength = normalize(pathOf(entry.id, t, { row: false })[0] ?? "").length;
  if (inPath > pageLength)
    return {
      ...base,
      rank: RANK.section,
      pathRanges: [{ start: inPath, end: inPath + query.length }],
    };
  // The help, and what its question mark holds beyond it.
  if ([entry.help, entry.more].some((key) => key && normalize(t(key)).includes(query)))
    return { ...base, rank: RANK.help };
  return null;
}

/** What `query` finds, best first; settings in the registry's order among equals. */
export function searchSettings(query: string, t: Translate): SettingMatch[] {
  const needle = normalize(query);
  if (!needle) return [];
  const found: SettingMatch[] = [];
  for (const entry of SETTINGS) {
    const hit = match(entry, needle, t);
    if (hit) found.push(hit);
  }
  // Stable: equals keep the registry's order.
  return found.sort((a, b) => b.rank - a.rank);
}

/** The matches by page, the page with the best match first, each page's best first. */
export function byPage(
  matches: readonly SettingMatch[],
): { page: string; matches: SettingMatch[] }[] {
  const groups = new Map<string, SettingMatch[]>();
  for (const hit of matches) {
    const page = pageOf(hit.entry);
    const list = groups.get(page);
    if (list) list.push(hit);
    else groups.set(page, [hit]);
  }
  return [...groups].map(([page, list]) => ({ page, matches: list }));
}
