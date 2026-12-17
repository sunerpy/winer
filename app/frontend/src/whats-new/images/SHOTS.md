# What's-new screenshots

Each highlight in `../releases.ts` shows one picture: 1104 × 622 WebP (552 × 311 at 2×), at most
60 KB, and at most 300 KB for one version's folder (`releases.test.ts` checks both). `<id>.webp` is
the Chinese window, `<id>.en.webp` the English one; a highlight without an English file shows the
Chinese one. Capture from `pnpm dev` (the demo data: no real Riot ID, `docs/site` style), Hextech
theme, dark, at a window of 1280 × 800, then crop or scale to 1104 × 622.

## 0.0.28 — three pictures still need a capture

`details`, `findability` and `post-game` (both languages) are captures of the demo window. The match
details panel was taken at its own width (1080, `details.rs`) in a 1080 × 608 tab. A browser tab has
no client behind it, so every game image (champions, runes, spells, items) shows its fallback tile.
The demo data does not follow the language as the core does: the English captures show its tier
names, titles and champion names in Chinese (`details.en.webp`, the 九尾妖狐 in the old
`findability.en.webp`), which a real English window would show in English.

`findability` is 自动化 scrolled to 配装推荐 (`?idle`, the demo's 配装推荐 switched off and 自动写入装备方案 on, so both
rows show their line), cropped with the status bar's 「5 项生效 · 1 项需处理」 (CSS 224–1280 × 205–800), WebP quality 25
(25 KB and 22 KB; the text stays readable).

`post-game` is 快捷喊话 › 赛后喊话 with three sentences (gg 大家辛苦了 下把继续; the English one gg, well played, all, see you
next game), the shortcut Ctrl Alt G and 在游戏里输入 on, cropped with the page's header (CSS 224–1280 × 0–595), WebP
quality 35; retaken on 2026-12-17 when the sentences moved from the end-of-game room to the game's chat for everyone.

`ability` and `history-cache` moved to 其他改进, which carry no picture, and their files left the folder.

`pills(.en).webp` is still a plain placeholder (the Hextech canvas with the highlight's title and
where it lives): it cannot be captured honestly from `pnpm dev`. `marks` and `side-by-side` have no
file yet: `releases.ts` points at them with `new URL`, so the window shows a blank picture and only
`releases.test.ts`'s picture check fails until they are in the folder.

| file                            | needs a real capture of                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `0.0.28/pills(.en).webp`        | the client's champ select (a custom game; the plugin has no test page that renders its rows with `plugin/src/style.css`): teammates' tag rows under their names, one player card pinned beside its row                                                                                                                                                                                                                                                    |
| `0.0.28/marks(.en).webp`        | 玩家标记 (Ctrl 8) from `pnpm dev`: 我标记过的玩家 with a 大神 row and a 带不动 row, each with its note (the demo holds one 带不动, 上等马; add a 大神 from a seat's bookmark on 对局 first), and the 提醒 panel beside the list; cropped with the page's header                                                                                                                                                                                           |
| `0.0.28/side-by-side(.en).webp` | 对局 › 对局分析 with both teams side by side, each row a lane matchup, and the order line under the title (按上单、打野、中单、下路、辅助排列 … 拖动左边的把手). The demo's Live page is an ARAM champ select with one team, and its game (`demoGame`, no lanes) is drawn only in the match details view (`?details`): the capture needs the demo game on the Live page with every seat's lane set, a local change to `lib/demo.ts` that is not committed |

The folder holds 171 KB of its 300 KB budget (`releases.test.ts`), `pills` 24 KB of it as placeholders.
About 128 KB is left for the four `marks` and `side-by-side` files, 32 KB a file, or about 30 KB once a
real `pills` capture (about 15 KB a language at WebP quality 25, like `findability`) replaces the
placeholders. Quality 25–35 keeps the text readable, as `findability` and `post-game` show (22–25 KB).

Replace a file under the same name, or add a missing one and turn its `new URL` in `releases.ts` into
an import like the others, and run `pnpm --filter @winer/desktop test` for the size and budget checks;
then drop its row here.
