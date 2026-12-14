# What's-new screenshots

Each highlight in `../releases.ts` shows one picture: 1104 × 622 WebP (552 × 311 at 2×), at most
60 KB, and at most 300 KB for one version's folder (`releases.test.ts` checks both). `<id>.webp` is
the Chinese window, `<id>.en.webp` the English one; a highlight without an English file shows the
Chinese one. Capture from `pnpm dev` (the demo data: no real Riot ID, `docs/site` style), Hextech
theme, dark, at a window of 1280 × 800, then crop or scale to 1104 × 622.

## 0.0.28 — three pictures still need a real capture

`details`, `ability` and `post-game` (both languages) are captures of the demo window. The match
details panel was taken at its own width (1080, `details.rs`) in a 1080 × 608 tab. A browser tab has
no client behind it, so every game image (champions, runes, spells, items) shows its fallback tile.
`details.en.webp` shows the demo's tier names and titles in Chinese (the demo data does not follow
the language as the core does): a capture from a real English window would show them in English.

The three files below are still plain placeholders (the Hextech canvas with the highlight's title
and where it lives): none can be captured honestly from `pnpm dev`.

| file                      | needs a real capture of                                                                                                                                                                                                          |
| ------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `0.0.28/pills(.en).webp`  | the client's champ select (a custom game; the plugin has no test page that renders its rows with `plugin/src/style.css`): teammates' tag rows under their names, one player card pinned beside its row                           |
| `0.0.28/setups(.en).webp` | 设置 › 我的方案 with a client connected, so each setup's items show as item icons (the demo shows blank tiles, and its third setup reads 没有出装, which says the opposite of the highlight); crop to the modal                  |
| `0.0.28/wegame(.en).webp` | 对局 in champ select with 设置 › 实验功能 › WeGame 生涯数据 on and logged in: the WeGame career figure before each seat's recent games. The demo backend has no WeGame login and no `career` on its seats, so it shows no figure |

The folder holds 234 KB of its 300 KB budget with these placeholders (each real capture so far is
about 28 KB): the three real ones need about 20 KB each, or the others a lower quality, to stay in
budget.

Replace a file under the same name and run `pnpm --filter @winer/desktop test` for the size and
budget checks; then drop its row here.
