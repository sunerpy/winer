# What's-new screenshots

Each highlight in `../releases.ts` shows one picture: 1104 × 622 WebP (552 × 311 at 2×), at most
60 KB, and at most 300 KB for one version's folder (`releases.test.ts` checks both). `<id>.webp` is
the Chinese window, `<id>.en.webp` the English one; a highlight without an English file shows the
Chinese one. Capture from `pnpm dev` (the demo data: no real Riot ID, `docs/site` style), Hextech
theme, dark, at a window of 1280 × 800, then crop or scale to 1104 × 622.

## 0.0.28 — one picture still needs a capture

`details`, `findability`, `post-game`, `marks` and `side-by-side` (both languages) are captures of the demo window. The match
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

`marks` is 玩家标记 (Ctrl 8) with a 大神 row (野区观光客, added through its row's 标记 button on 对局 with the note
打野节奏好，能带) above the demo's 带不动 row (上等马), and the 提醒 panel beside the list, cropped with the page's header
(CSS 224–1280 × 0–595), WebP quality 35. The English one has both notes rewritten in English through 编辑 (Great
jungle tempo, carries games; Kept feeding when behind), as an English user would write them.

`side-by-side` is 对局 › 对局分析 with both teams side by side in lane order and the order line under the title, the
page scrolled until the board's top sits at CSS 53, cropped CSS 224–1280 × 40–635, WebP quality 30. The demo's Live
page is an ARAM champ select with one team, so the capture used a local change that was not committed: `main.tsx`
passed `inGame: true` to `demoBackend` for a `?qagame` query, and `demoGame` in `lib/demo.ts` gave every seat its
lane (blue 86 top, 64 jungle, 103 middle, 222 bottom, 412 utility; red 157 top, 121 jungle, 238 middle, 81 bottom, 89
utility) with the red seats listed out of lane order, so the picture shows the board sorting them.

`pills(.en).webp` is still a plain placeholder (the Hextech canvas with the highlight's title and
where it lives): it cannot be captured honestly from `pnpm dev`.

| file                     | needs a real capture of                                                                                                                                                                                |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `0.0.28/pills(.en).webp` | the client's champ select (a custom game; the plugin has no test page that renders its rows with `plugin/src/style.css`): teammates' tag rows under their names, one player card pinned beside its row |

The folder holds 278 KB of its 300 KB budget (`releases.test.ts`), `pills` 24 KB of it as placeholders. A
real `pills` capture at about 15 KB a language (WebP quality 25, like `findability`) leaves about 23 KB.

Replace a file under the same name and run `pnpm --filter @winer/desktop test` for the size and budget checks;
then drop its row here.
