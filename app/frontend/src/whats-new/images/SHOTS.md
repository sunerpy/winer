# What's-new screenshots

Each highlight in `../releases.ts` shows one picture: 1104 × 622 WebP (552 × 311 at 2×), at most
60 KB, and at most 300 KB for one version's folder (`releases.test.ts` checks both). `<id>.webp` is
the Chinese window, `<id>.en.webp` the English one; a highlight without an English file shows the
Chinese one. Use the browser demo with fictional players, then crop or scale to 1104 × 622.

## 0.0.30

Both languages use Moonlight. Capture the desktop demo with 13 px text at 2× in Chromium
with local champion and item artwork. The English UI retains the demo's Chinese player and champion names.

- `themes` shows Settings › Appearance, from Theme through the client theme, in a 1380 × 1000 window.
- `overview` shows the main dashboard in a 1590 × 935 window with recent games and player stats.
- `live` shows the board in a 1320 × 1040 window. Open `?ingame`, select Side by side and crop
  from the layout switch through the first three pairs.
- `client` uses the bundled plugin in a simulated 1280 × 720 champ select with fictional teammates.
  Hover over Lee Sin's row and pin the card. Capture the team list and card at CSS (0, 165), width 664.

All eight files total 284,088 bytes.

## 0.0.29

These use the dark Hextech theme at 1280 × 800 unless noted. They were taken for 0.0.28, which was withdrawn on the day it was released (2026-12-19); 0.0.29
carries its pages, and the files moved from `0.0.28/` unchanged.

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
page is an ARAM champ select with one team; to retake it, open the demo with `?ingame` (dev only, `main.tsx`): the
demo's game, in which `demoGame({ lanes: true })` in `lib/demo.ts` gives every seat its lane (blue 86 top, 64 jungle,
103 middle, 222 bottom, 412 utility; red 157 top, 121 jungle, 238 middle, 81 bottom, 89 utility) and lists the red
seats out of lane order, so the picture shows the board sorting them. The board opens on 单排 since its layout became
the user's choice: pick 并排对比 in its header first (the choice is remembered in the browser's `localStorage`). The
0.0.29 capture was taken before that, with a local change that did the same for a `?qagame` query.

`pills.webp` is the client's own champ select, the one picture here that is not the demo window: the owner's
screenshot of a Hextech ARAM champ select with winer 0.0.28's plugin (2000 × 1126, given for this on 2026-12-19, 「可以用截图打码」).
Every player name in the team list, the pinned card's Riot ID and #tag and the card's WeGame cell are covered with opaque
blocks (#010A13, a 1 px #463714 edge; no blur, which short text survives), and the chat (another player's nickname) and the
runes panel are cropped away: crop (0, 158, 1308, 895) of the original, scaled to 1104 × 622, WebP quality 50 (49 KB).
Champion names, winer's titles and the figures stay. It has no English file: a capture of the Chinese client is all
there is, and one file at quality 50 reads better than two at the quality two would leave in the budget.

The folder holds 296 KB of its 300 KB budget (`releases.test.ts`).

Replace a file under the same name and run `pnpm --filter @winer/desktop test` for the size and budget checks.
