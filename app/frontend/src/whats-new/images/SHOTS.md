# What's-new screenshots

Each highlight in `../releases.ts` shows one picture: 1104 × 622 WebP (552 × 311 at 2×), at most
60 KB, and at most 300 KB for one version's folder (`releases.test.ts` checks both). `<id>.webp` is
the Chinese window, `<id>.en.webp` the English one; a highlight without an English file shows the
Chinese one. Capture from `pnpm dev` (the demo data: no real Riot ID, `docs/site` style), Hextech
theme, dark, at a window of 1280 × 800, then crop or scale to 1104 × 622.

## 0.0.28 — every picture still needs a real capture

None of the site's demo captures (`docs/site/public/screens/`) shows one of these features: they
predate them (live and history pages, 设置 › 评级, the share dialog). Each file below is a plain
placeholder (the Hextech canvas with the highlight's title and where it lives).

| file                         | needs a real capture of                                                                                                                            |
| ---------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| `0.0.28/pills(.en).webp`     | the client's champ select (the plugin's test page, or a custom game): teammates' tag rows under their names, one player card pinned beside its row |
| `0.0.28/details(.en).webp`   | the match details panel over a game (`?details` under `pnpm dev`), both teams, the panel shown while its shortcut is held                          |
| `0.0.28/setups(.en).webp`    | 设置 › 我的方案 with the demo's saved setups (`demoBackend({ setups: true })`): runes, spells and items in each row                                |
| `0.0.28/ability(.en).webp`   | 概览 › 能力评价, connected, a tab with five or more games of one role: the radar, the table and 伤害构成                                           |
| `0.0.28/post-game(.en).webp` | 快捷喊话 › 赛后喊话 with three sentences written and the shortcut set (发送赛后喊话 showing its keys, 每句间隔 0.1 秒)                             |
| `0.0.28/wegame(.en).webp`    | 对局 in champ select with 设置 › 实验功能 › WeGame 生涯数据 on and logged in: the WeGame career figure before each seat's recent games             |

Replace a file under the same name and run `pnpm --filter @winer/desktop test` for the size and
budget checks; then drop its row here.
