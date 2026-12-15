# What's-new screenshots

Each highlight in `../releases.ts` shows one picture: 1104 × 622 WebP (552 × 311 at 2×), at most
60 KB, and at most 300 KB for one version's folder (`releases.test.ts` checks both). `<id>.webp` is
the Chinese window, `<id>.en.webp` the English one; a highlight without an English file shows the
Chinese one. Capture from `pnpm dev` (the demo data: no real Riot ID, `docs/site` style), Hextech
theme, dark, at a window of 1280 × 800, then crop or scale to 1104 × 622.

## 0.0.28 — one picture still needs a real capture

`details`, `findability`, `history-cache`, `ability` and `post-game` (both languages) are captures of
the demo window. The match details panel was taken at its own width (1080, `details.rs`) in a
1080 × 608 tab. A browser tab has no client behind it, so every game image (champions, runes, spells,
items) shows its fallback tile. The demo data does not follow the language as the core does: the
English captures show its tier names, titles and champion names in Chinese (`details.en.webp`, the
九尾妖狐 in `findability.en.webp`), which a real English window would show in English.

`findability` is the overview (`?idle`) cropped to 正在生效, 动态 and the status bar (CSS 224–1280 ×
205–800). `history-cache` is 设置 › 关于 › 存储空间 with the demo's month of use (173 MB of 256 MB),
cropped to the settings dialog (CSS 230–1050 × 106–568). The history page without a client
(`?offline`) shows the 离线 · 截至 badge, but at 552 × 311 its text is too small to read and its
picture took about 38 KB at the same quality.

`pills(.en).webp` is still a plain placeholder (the Hextech canvas with the highlight's title and
where it lives): it cannot be captured honestly from `pnpm dev`.

| file                     | needs a real capture of                                                                                                                                                                                |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `0.0.28/pills(.en).webp` | the client's champ select (a custom game; the plugin has no test page that renders its rows with `plugin/src/style.css`): teammates' tag rows under their names, one player card pinned beside its row |

The folder holds 295 KB of its 300 KB budget (the four new captures are WebP quality 50, 25–31 KB
each; `pills` holds 24 KB of placeholders). A real `pills` capture fits at about 15 KB a language;
at the 28 KB of the others, those need a lower quality to stay in budget.

Replace a file under the same name and run `pnpm --filter @winer/desktop test` for the size and
budget checks; then drop its row here.
