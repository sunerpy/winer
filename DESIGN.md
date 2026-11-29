# winer design system

The desktop window is a task tool people keep open beside the client for hours: dense, calm,
legible at a glance. Its visual language is a neutral system (hairline cards, mono readouts, status
lamps, one accent) with one addition that gives winer its own identity — the **Hextech** theme,
navy and gold after the League client itself — and the game's own imagery (champion, item and
profile icons) as the only pictures on screen.

Every value below is a token in `app/frontend/src/styles/tokens.css`. A literal colour, radius or
shadow in a component is a defect. The in-client plugin reuses the palette by value (it renders
inside the client's Chromium 108, where `color-mix()` and `oklch()` do not exist), so a token change
here is mirrored in `plugin/src/style.css`.

## Mark

A gold hexagon with a W cut out of it: navy `#0f1a26`, gold `#e3bd66` (a `#f7dc92` → `#c08e34`
gradient at 64px and up). `scripts/brand/icons.py` draws it natively at every size it ships in, so no
size is a downscale of another: `icon.ico` (16–256px, the 32px layer first), the PNGs, the masters
`app-icon.svg` and `tray-icon.svg`, and one tray glyph per display scale (16–48px). From 32px it sits
on the navy plate; below, it has no plate, fills the canvas with its vertical edges on whole pixels
and carries a navy outline, which is what keeps it visible on a light taskbar (gold on `#f3f3f3` is
1.6:1). The window's `Logo` draws the same two shapes.

## Themes

`data-theme` on `<html>` selects one of four palettes; `data-mode` (`light` | `dark`) is derived
from it and selects the accent's text tone. `System` follows the OS between Light and Dark.

| token           | Light 明亮 | Dark 暗黑 | Graphite 石墨 | Hextech 海克斯 (default) |
| --------------- | ---------- | --------- | ------------- | ------------------------ |
| `canvas`        | #f2f3f6    | #0c0d11   | #22252b       | #0a1017                  |
| `surface`       | #ffffff    | #14161b   | #2a2e35       | #101923                  |
| `inset`         | #f7f8fa    | #1c1f26   | #333840       | #162230                  |
| `inset2`        | #eef0f3    | #22252d   | #3a4048       | #1b2939                  |
| `border`        | #e1e4ea    | #2a2e37   | #414750       | #223142                  |
| `border-strong` | #d2d7df    | #363b45   | #4c535d       | #2e4157                  |
| `fg`            | #1b1d22    | #f1f2f4   | #eceef1       | #ece6d6                  |
| `fg-muted`      | #5f6570    | #9aa1ac   | #a5acb6       | #9ba7b3                  |
| `fg-subtle`     | #7d838d    | #737a86   | #868e99       | #748190                  |
| `nav`           | #eceef2    | #111317   | #262a30       | #0d151f                  |
| `nav-active`    | #e1e5eb    | #22252d   | #363b43       | #19263a                  |
| default accent  | blue       | blue      | blue          | gold                     |

Surfaces are three levels apart (canvas recessed, surface raised, inset sunk), so a wall of cards
still separates without shadows. Borders are opaque: a translucent border vanishes exactly at a
card edge in dark themes.

Accents (`data-accent`, `default` = the theme's own): **gold** #c8aa6e, **blue** #339cff,
**teal** #0ac8b9, **green** #04b84c, **orange** #fb6a22, **pink** #ff66ad, **purple** #8a45ef.
Each has a fill, a text colour on the fill, and a text tone per mode, all ≥ 4.5:1 on canvas,
surface and inset (checked when the palette was chosen). `accent-soft` is the fill mixed 16% into
the surface.

Semantic colours, per mode: `ok`, `danger`, `warning`, `info`, and the two game results —
`win` / `loss` (green and red, whatever the accent: blue is a side, never a result) with `-soft`
tints for row backgrounds. The map's two sides have their own pair, `side-blue` / `side-red`, used
only as a dot or chip beside the side's name. Groups (friends in one game or party, a premade party)
take `group-1` … `group-6` in turn: colour-blind-safe hues after Okabe and Ito, set per theme and
each ≥ 3:1 on canvas, surface and both insets, drawn as a dot or a 3px stripe and always beside the
group's number, never as text. `best` (amber, with `best-soft`) marks a game's best
value. The game's line-art icons (augments, runes) sit on `glyph-plate`, the game's own dark ground,
in every theme: drawn for it, they vanish on a light surface. Rank tiers have fixed colours (`TIER_COLORS` in `@winer/shared`) used only as a dot or
an emblem stroke next to the tier's name, never as text.

## Type

- UI: Instrument Sans (self-hosted, variable) with the OS CJK face behind it (Microsoft YaHei UI on
  Windows, PingFang SC on macOS). Mono: JetBrains Mono, for numbers, ids and readouts.
- Base size 13px (setting: 12–16), line height 1.5. Steps: 11 eyebrow and meta · 12 secondary ·
  13 body · 14 labels and row titles · 16 section titles · 20 page figures · 28 hero figures.
- Every table cell and every figure uses tabular numerals (global rule on `td`, `th`, `.mono`).
- Eyebrows are mono 11px, tracking 0.08em, `fg-subtle`, in the locale's own words.

## Space, radius, elevation

- 4px grid. Page padding 24px; card padding 16px (12px compact); gaps 8 / 12 / 16.
- Radius: 4 (chips inside rows) · 6 (controls) · 10 (cards) · 14 (dialogs) · pill.
- Elevation is for floating things only: `shadow-pop` (menus, toasts), `shadow-win` (dialogs).
  Cards are flat: surface plus hairline.
- Density `compact` shrinks row height 32 → 28 and card padding 16 → 12; nothing else changes.

## Layout and scroll ownership

```
┌─────────┬──────────────────────────────────────────────┐
│ brand   │ title bar: page title · readout ····· actions │ 40px drag strip, one region
├─────────┼──────────────────────────────────────────────┤
│ nav     │ page content                         ← scrolls│
│ groups  │                                              │
│         │                                              │
│ footer  ├──────────────────────────────────────────────┤
│ entries │ status bar: connection · phase · shortcuts    │ 28px
└─────────┴──────────────────────────────────────────────┘
```

- Shell primitive: `fixed-sidenav-shell`. The sidebar is full height, 224px or a 56px icon rail;
  its 40px brand row and the title bar form one continuous `data-tauri-drag-region="deep"` strip,
  with the window controls (44×40) at its right end on Windows. On macOS the brand row clears the
  traffic lights (80px).
- **Only the page content scrolls.** The title bar, status bar and sidebar never do; the sidebar's
  nav list scrolls on its own only if it overflows. Every flex/grid child on the way to a scroller
  has `min-h-0`; grid tracks are `minmax(0, 1fr)`. The one exception is 战绩: from 932px of content
  width it fills the page body's height and its two panes, the game list and the selected game,
  scroll on their own (the player strip and the filter bar stay put); below 932px it is one column
  and the page scrolls as everywhere else.
- Page body: `max-w-[1280px]` centred, cards in a 12-column grid that collapses to one column below
  1100px of content width (container queries, not viewport queries).
- Window minimum 1000×660, so there is no mobile layout to maintain.

## Navigation

Groups and entries (glyph + label; the rail keeps the label as name and tooltip):

- 工作台 Workbench: 概览 Overview · 对局 Live game · 战绩 History
- 助手 Assistant: 自动化 Automation · 工具 Tools · 客户端增强 In-client · 反击 Comebacks · 快捷语 Phrases
  (the last two added at the end, so Ctrl+1 … Ctrl+6 keep their pages)

Footer entries: the theme switch (opens a menu) and 设置 Settings (opens a dialog; carries
`aria-haspopup="dialog"`, never `aria-current`). Collapse lives in the brand row, not the footer.

The settings dialog's sections are 外观, 通用, 评级 and 关于, a vertical tab rail on the left. 通用
holds the global shortcut that summons the window: its keys as `Kbd` caps, 更改快捷键 (a recorder
that takes the next combination, Esc cancelling, while the shell lets the old one go) and a ✕ that
turns it off; a lamp says 已生效, or the row says in `danger` that the system refused it. Under the
配装推荐 and 选人推荐 switches, a 数据源 eyebrow heads where each mode's numbers come from: 召唤师峡谷 as a Segmented
(腾讯 101 · OP.GG), 大乱斗 and 斗魂竞技场 as Segmented (OP.GG · 关闭), then the Hextech ARAM.GG fallback and
the augment descriptions as switches; the hints name each source's terms. 关于 holds 交流群 (the QQ
group's name and number, 加入 QQ 群 and 复制群号) and 诊断: 立即检查 lists
one line a check (a lamp by status, the check's name, why, and in mono the routes a client lost), and
复制 copies the report as text, falling back to a read-only text box when the clipboard refuses. 评级
holds the rating scheme as radio cards (name, one-line hint, the tiers best to worst; two columns
from 520px), the custom names as five inputs while 自定义 is chosen, the titles switch, and 评价依据
in an inset block whose 完整说明 opens the site's rating page (`docs/site/rating.md`). 自动化 › 喊话 shows the scheme by
name with 去设置, which opens this section. The same card holds the callout's own shortcut, recorded
the way 通用's is (neither takes the other's combination), and under a hairline its 游戏中喊话
section: the in-game sending switch, whose risk line is `warning` with a triangle; 游戏中输入哪一方
as a Segmented (对面 · 我方 · 双方), its hint naming the most lines one press types; the two enemy
lines and the team's line as inputs, and what one press would type as their preview.

反击 Comebacks is a page of Panels: 反击语句, the user's lines as a numbered list of CommitInputs
(each with a danger ✕) over an add row, with its count; 快捷键, two rows recorded as 通用's is (反击发到队伍,
反击发到全体; none of the five shortcuts takes another's combination, and one recorder listens at a time),
under a `warning` line while there is no line to send and the library is off;
游戏内发送, the 在游戏里输入 switch with its `warning` risk line and, while winer is not elevated, the
rights note with 以管理员身份重启 (shared with 自动化's 游戏内发送); and 在线语录, which says whose library it is, its licence and its risk, then 下载, which opens a Dialog whose
only download button is 我已了解，下载 (the initial focus is 取消). Downloaded, it shows the counts, the
date and 已修改 once edited, 查看和编辑 and 移除 (which asks first, focus on 取消, once the library is
edited), the 使用在线语录 switch (disabled until there is a library) and the level as a Segmented
(口吐芬芳 · 火力全开 · 两者). 查看和编辑 opens a large Dialog: a Segmented of the two sets with their
counts and a search field, a subtle line saying edits save at once, an add row (new lines go on top),
a scrolling list of 50 numbered CommitInputs a page, each with a danger ✕, and a footer with the range
shown and a Pager.

快捷语 Phrases (page title 选人快捷语) is a page of two Panels, kept apart from the comebacks: 快捷语, the
phrases as the comebacks' numbered list, with the default one marked 默认 while the user has none and the
first marked 交换时发送 (an `info` Badge: the one a trade sends), the placeholders and a preview for a
sample teammate; and 交换英雄, what goes out around a trade: its own shortcut row (发给交换的队友), the
two switches (发起交换时自动发送, 交换成功后道谢, both off), the 感谢语 template as a CommitInput with its
own 恢复默认 and a preview line, and a subtle line saying the champ-select chat's 3-second spacing counts
comebacks and phrases alike. On the Live page's champ-select board, each teammate but the user ends their
row with a phrase IconButton whose Popover lists the phrases filled in for that seat and links to this
page.

## Components

Primitives (`app/frontend/src/ui`), each with its states:

| primitive    | anatomy                                                                          | states                                                                                                                                 |
| ------------ | -------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Button       | 32px (28 small), radius 6, label + optional glyph                                | primary · outline · ghost · danger · link; hover, focus-visible ring, active, disabled (`not-allowed`), loading (spinner, keeps width) |
| IconButton   | 28/24px square, glyph 16/14, required label                                      | as Button; hover background is `fg/8`, never a surface token                                                                           |
| Card / Panel | surface, hairline, radius 10; Panel adds an eyebrow header row with a right slot | interactive cards darken their border on hover                                                                                         |
| Badge        | 20px, radius 4, label + optional readout                                         | neutral · accent · ok · danger · warning · info · win · loss                                                                           |
| Lamp         | 6/8px dot                                                                        | ok · warn · danger · idle (ring) · off; `pulse` while something is in progress                                                         |
| Toggle       | 32×19 switch, accent when on                                                     | on, off, disabled; label click flips it                                                                                                |
| Segmented    | inset track, raised selection                                                    | selected, hover, disabled; none selected while the state is one no option stands for                                                   |
| Input        | 32px, radius 6, optional leading glyph                                           | focus ring, invalid (danger border + message), disabled                                                                                |
| CommitInput  | an Input that saves on blur or Enter, never per key                              | commits only when the text changed while focused; a saved value comes back normalized                                                  |
| Dialog       | sized frame `min(absolute, viewport)`, lifted surface, corner ✕                  | focus trapped (edges only), Esc and scrim close, focus restored by the shell                                                           |
| Popover      | a layer of its own (portal, fixed), anchored to its trigger                      | prefers a side, flips when that side has no room, never leaves the window; closes on an outside pointer or Esc                         |
| Hint         | a 20px help glyph (14px circle-help) beside a figure; a Popover with the rule    | the glyph's name is the question, also its tooltip; the panel takes the focus when it opens and gives it back on Esc                   |
| Toast        | bottom-right stack, auto-dismiss 4s                                              | ok · danger · info                                                                                                                     |
| Pager        | ‹ · page numbers · ›, mono 12px, the current page in `accent-soft`               | the first, the last known and two either side of the current; a trailing … while more pages may follow; ‹ and › disable at the ends    |
| EmptyState   | glyph, title, one sentence saying what to do, optional action                    |                                                                                                                                        |
| Skeleton     | pulsing inset block shaped like the content it replaces                          |                                                                                                                                        |

Game primitives (`app/frontend/src/game`): `ChampionIcon` (rounded square, hairline ring; initials
while the client is not connected), `ProfileIcon` (circle), `AssetIcon` (items, spells, runes),
`RankBadge` (tier dot + tier name + division + LP), `ResultStrip` (last games as W/L ticks; `dense` packs the fifty-game window into about 300px: 4px ticks 2px apart),
`KdaValue`, `WinRate`, `StreakBadge`, `TeamBoard` (a team in champ select or in game), `MatchRow`,
`MatchDetailView` (the scoreboard) and `ChampionList` / `ChampionPoolEditor`.

### Game surfaces

- **Scoreboard.** One grid row per player: player (champion, spells, name, award) · KDA · score
  (the grade's letter under it, its name as the tooltip) · damage (number, team share, bar against
  the game's highest) · taken · healing (healing done as the client counts it, the champion's own
  included; under it, in 10.5px `fg-subtle` with a 10px Lucide hand-heart, the healing and shields
  given to teammates, where the server's copy says and it is above zero) · KP · gold · CS · items.
  Taken, healing and gold drop out below 790px of scoreboard width (container query); where they
  show, 48px each, the other numbers keep their narrow widths (damage 108px, items at 18px, 6px
  gaps), so the player's column has 136px at 790px. The team of the player whose history is open
  comes first. On a map of two sides each team's header is its side's dot, 蓝色方 or 红色方, 胜利 or
  失败 in the result's colour and its bans greyed on the right; Arena's squads keep their own heads. A header row names every column; the score header carries the formula as its
  tooltip, the healing header what it counts. `MVP` is a solid accent chip, `SVP` a neutral
  `fg/15` chip; the MVP's score is drawn in `accent-text`, a score under 4.5 in `fg-subtle`. The
  row of the player whose history is open is `accent-soft`. The game's best values (most damage,
  most taken, most healing, most gold, fewest deaths, best score) sit in an amber `best-soft` pill
  that says what it is best at as its tooltip; a stat everyone ties on, a remake and a game of one
  pick out nobody. Dragons and barons are counted only where someone took one. While titles are
  on, the title a line earned sits under the name as a title chip.
- **History.** A list beside the selected game, as WeGame shows it. From 932px of content width the
  page is a 64px player strip, one 28px filter bar, then two panes: the game list (288px, 320px from
  1200px) and the selected game, each scrolling on its own; below 932px one column, where choosing a
  game swaps the list for it under a 返回列表 bar (Esc goes back). The filter bar: the mode Segmented
  (全部 · 排位 · 匹配 · 大乱斗 · 其他), 胜利 / 失败, MVP / SVP as pill toggles, an 英雄 popover listing the
  champions played with games and win rate, and 更多 (时间, 高光, 隐藏自定义对局, kept in the settings),
  whose conditions show as chips from 1100px; 清除筛选 when anything is narrowed; 对局 | 英雄 at the
  right. Each pill's count is its tooltip; a pill that would leave nothing is disabled unless it is
  on. The list's head gives the range (第 1–10 场 · 共 N 场), export and 分享近期战绩, and one summary
  line for what the filters leave (N 胜 M 负 · 胜率 · KDA · MVP n · SVP n). A row is 52px: the
  result's 4px edge, the 36px champion with its MVP or SVP in the corner (solid accent and `raised`
  with a hairline: a translucent chip on artwork cannot be read), result and short queue name, time
  and length with at most two feat marks, K/D/A, the score and its grade's letter. The selected row
  has an accent border with an inset accent line; exactly one row is selected. The list is a
  listbox: ↑ / ↓ move across pages, PageUp / PageDown, Home / End. Under it a compact pager
  (‹‹ ‹ 3 / 16 › ››, the readout opens a page field) and 每页: 自动 (as many rows as fit), 10, 15,
  25, 50, remembered. 多选 (ListChecks, `aria-pressed`) in the list's head puts a box before every
  row, drawn only: the row says whether it is picked (`aria-checked` on an option, `aria-pressed`
  on a one-column row). A click or Space picks the row, Esc leaves; a bar above the pager reads
  已选 N 场 · 本页全选 · 清空 · 分享所选. At most 10 games, kept across pages, dropped when the
  filters no longer show them; a remake cannot be picked. Every available page is read in the
  background, 50 a request; while the server is busy and sends short pages, reading stops once the page in view is full whatever the
  filters leave, and 战绩服务器繁忙 · 继续读取 reads one batch a click. A game from the client's own
  copy lacks score and award in the list, so MVP / SVP are disabled there; its scoreboard is
  complete. The selected game's 48px head holds the result Badge, the queue, when, how long and
  the patch, the game id to copy, newer / older, and 分享; then 本局表现, 双方对比 (kills, gold,
  towers, dragons and barons as a : b over an accent bar, two-sided maps only) and the scoreboard.
  A teammate's line opens their history with a way back to this game; the overview's recent games
  open on the game clicked. 刷新战绩 (RefreshCw) in the player strip lets the core's copies of the
  player's newest games and record go, then reads them again; it turns while it reads, a read with
  nothing new says 已是最新. Without a client, the page can search and show players cached during
  this process, but says plainly that a new lookup needs the client's sign-in credentials. A player
  seen a moment ago is drawn at once from what was shown, with the filters and the game left
  selected, and checked for new games behind it.
- **Share cards.** 分享这一局 and 分享近期战绩 open one Dialog (lg) whose preview is the PNG itself, with
  the card's options, the text and 复制文字 · 保存图片 · 复制图片 (primary). Three cards, drawn with
  Canvas 2D at 540 logical px and saved at twice that: 个人 (1080×1440), 全场 (1080×1920) and 近期战绩
  (1080×1440). Whatever the window's theme, a card is the Hextech palette with the user's accent, so
  a card looks the same in every chat: an opaque `canvas` ground, a 1px accent line 8px inside with a
  2px bracket at each corner, the champion's base splash across the top fading into the ground (the
  only place splash art is used), small dark plates over it for the queue, time and patch. The focal
  point is a hexagon crest: the grade's letter (S+ in the accent's gradient, then the tier tones)
  over the score, MVP as a solid accent tab or SVP as a neutral one on its top vertex. Under the
  result a ribbon holds the 称号: a roast title with the `warning` flame and what earned it, or the
  grade's name with a diamond and what the numbers say (全场输出、击杀、经济第一); then the grade's
  quip in 「」. Every figure is mono; a game's figures carry the line's place in the game (第1 in
  `best`). Text is 12px at least. A card never prints a #tag, a game id, a puuid or a note; the own
  name is a switch (on for one's own history), other players' names a second one, off by default
  and on the full-game card only; both reset each time the dialog opens. 分享所选 has a fourth card,
  540 wide and 380 + 56 a game tall (940 for ten): the recent card's head, a summary of the picked
  games, and one row a game in the full-game card's row style; its 卡片 switch is 列表 · 汇总, 汇总
  being the recent card over the picked games. Where the client's own copy left awards unknown,
  no card counts or draws MVP and SVP, and an empty score is —. When WeChat or QQ runs, the footer
  offers 复制并切到微信 / 复制并切到 QQ: the image goes to the clipboard and the app's window to the
  front, to be pasted with Ctrl+V; winer never starts a program for it.
- **Player header.** One 64px strip on 战绩: the profile, both ranks, then recent form under a
  label that says what it counts (近 18 场 · 所有模式, in the ranks' 11px `fg-subtle`) with a Hint
  giving the rule: the games looked at, the modes counted, the remakes and the games passed over.
  Then 近期战力: the tier Badge and title chip of champ select and the quip as a `fg-subtle` line,
  with a Hint saying how one player's tier is read. At the right end the search field from 1200px
  of content width (a 查询 button with a popover below that); on someone else's history the note
  and 我的战绩 before it, and an arrow back to the game they were opened from at the left end. A
  summary of form anywhere (the overview's 近期状态, a team board's 近 N 场) names the same scope,
  as a label or a tooltip; ranked wins and losses say they are the queue's.
- **Team board.** Champ select and the running game show one team at a time in a Panel (对局分析),
  the local player's team first; a Segmented switches to the other where both are known. One row
  per player: champion, name, tier and party badges, rank, recent win rate, KDA and streak on the
  left (a button that opens the player's history; a premade party's badge is led by its group's
  colour), the latest games on the right as 64px tiles:
  champion, K/D/A in mono, the mode's short name, tinted and underlined `win` / `loss` (a remake
  neutral), the queue, result and age as the tooltip. Six tiles show, eight to twelve where the row
  is wider (container queries). The local player's row carries the accent's inset edge.
- **Lobby.** While the client shows the lobby, the live page lists the party as the team board's
  rows: profile icon, name, 你 / 房主 badges and the lanes asked for, rank and recent form, the
  form score in mono, and the latest games as tiles on the right. A row opens the member's history.
- **Friends.** The overview's 好友动态 lists the friends in champ select or in a game, an inset row
  each: profile icon, name, mode · state, an eye where the game can be spectated and the elapsed
  time in mono, ticking by the second. Friends in one game or party carry their group's stripe and
  a neutral badge led by its colour, with the number. A row opens the friend's history. In the
  client, a friend in a game gets the same `mode · time` line under their name in Hextech gold,
  and a group the same stripe; the lobby's members get one line of form above their banner.
- **History in the client.** A click on a lobby member (their line or picture) or a champ-select
  teammate's line opens a 320px card beside them over the client page, in the plugin's panel
  frame: profile icon, Riot ID (the tag in `fg-muted`), the line's summary as chips (tier, title,
  rank, win rate, KDA, form score, streak), then the latest ten games as rows tinted `win-soft` /
  `loss-soft` with a 3px edge of the result's colour: champion, 胜 / 负 in that colour, queue, age
  and length, K / D / A, MVP and SVP as on the history rows; 在 winer 中查看完整战绩 at the foot.
  One card at a time; it takes the focus and gives it back, and Esc, its ✕, a second click on the
  player, leaving the lobby or champ select, and the match-found dialog close it.
- **Sides.** On a map of two sides a team carries its side: the board's switch says 我方 · 红色方,
  a lone team a `side-blue` or `side-red` dot and its name. The callout's first line names the side
  (【蓝色方】) before the opening line. In the client the local player's line starts with the same
  chip, in the map's colours.
- **Modes.** Every automation rule is scoped to kinds of game (排位, 匹配, 极地大乱斗, 海克斯大乱斗,
  斗魂竞技场, 其他模式), and only to those it can act in at all: no picks or bans in the two ARAMs,
  a bench only there. Under each switch a row of pill toggles (`aria-pressed`, `accent-soft` when
  on) holds its modes; a section only some modes have names them in its eyebrow. 按模式查看 at the
  top of 自动化 shows the sections one mode has and says in a sentence what acts there. The
  overview's switches carry their modes as a second line.
- **Tiers.** A seat's tier is a Badge before its other badges, coloured by where the tier sits
  between best and worst (`tierTone` in `@winer/shared`): best → `accent`, good → `win`, middle →
  `neutral`, weak → `warning`, worst → `loss`; three tiers use best, middle and worst. The label is
  the user's word for the tier, led by the grade's letter in mono where the scheme grades (峡谷八档);
  the score is its tooltip. The tier's quip is a third, `fg-subtle` line of the player's cell. The
  plugin draws the same chip, the same colours by value, at the start of each party row's line, the
  score and the quip as its tooltip.
- **Feats.** What a line did that a badge names, computed by the core from the whole game
  (`view::Feat`): its best multikill (双杀, 三杀, 四杀, 五杀), 超神 (eight kills without dying), 一血,
  逃兵 (the server marked the player away), and the game's leads (杀人最多, 输出最高, 推塔最多, 助攻最多,
  治疗最多, 金币最多, 承伤最高, 补兵最多; a tie leads together, a lead everyone shares names nobody). Tones:
  multikills climb `feat-double` blue → `feat-triple` violet → `feat-quadra` orange → `feat-penta`
  gold, 超神 is `feat-legend` crimson, 一血 `feat-blood`, the leads the scoreboard's amber `best`, and
  逃兵 `danger`; 五杀 and 超神 alone carry a ring and a sheen of their colour. A history row shows the
  first three as 18px chips (glyph and name; two in the overview's short list) and `+N` for the
  rest; the scoreboard shows every one as an 18px mark beside the augments, a multikill by its count
  in mono, the rest by a Lucide glyph (swords, zap, castle, helping hand, heart-pulse, coins, shield,
  wheat, droplet, crown, log-out). The name and what earned it are the tooltip and the screen reader's text.
- **Titles.** A roast title (版本答案, 院长) is a chip of its own after the tier: a dashed
  `border-strong` outline, `fg-muted` text and a `warning` flame, so it never reads as another
  tier; what earned it is the tooltip where it is known. The plugin draws it as a dashed outline in
  the client's amber. 设置 › 评级 turns titles off everywhere.
- **Callout.** A Panel beside the team in one-team modes (ARAM) and under both teams otherwise:
  the lines exactly as they will be sent, in an inset block. The Chinese team-safe default uses
  a seat-first scan order (`1L: 档位|胜率|KDA|战力`) and omits free-form names, titles and quips. The whole
  block goes out as one message, to the team and to the user alike; 发送方式 can send the team a
  short message a line instead, with a measured gap between them. Then 发送到队伍 (accent) and
  仅自己可见 (outline). An accent badge in the header says when automatic sending is on. A last line
  under a hairline names the callout's shortcut in `Kbd` caps after a lamp (ok; `danger` when the
  system refused it; off without one), with 去设置 as a link to 自动化. In the game the panel holds
  two inset blocks under their names, 对面 (the enemy to watch and the one to go after) and 我方
  (every rated teammate, as in champ select), side by side from 720px of panel width and stacked
  below it, every player named by champion; and no buttons, since the game's chat has no API: the
  header's badge says whether in-game sending is on (accent) or off (neutral), the last line what
  the shortcut types there (which side, and for both the most lines a press types). A map without
  two sides has no such panel.
- **Augments.** Hextech ARAM and Arena lines show their augments instead of runes: the client's
  icon in a 1.5px ring of its rarity (`--rarity-silver`, `--rarity-gold`, `--rarity-prismatic`,
  the game's own colours in every theme), name, rarity and description as the tooltip. On the
  scoreboard they sit in a strip under the player's name.
- **Bench.** A strip under the champ-select header, shown only in modes with a bench: each
  champion is a 36px button that swaps at once; wishlist champions carry a small accent star;
  the reroll button with its count sits at the right end.
- **Builds.** A Panel (配装推荐) under the team board in champ select and in the game, and on an
  idle Live page with a champion and a mode chosen by hand (查看英雄配装). The header names the
  source and patch (数据：腾讯 101 · 16.19), the games behind the numbers and the source's own tier
  as a Badge. A Segmented holds the sections (出装 · 符文 · 召唤师技能 · 技能加点, 对位 on the Rift,
  强化符文 in Arena and Hextech ARAM), only those the source has numbers for; a second one the lane,
  on the Rift. Each option is an inset row: icons (items and spells 28px; runes 30 / 20 / 15, the
  keystone first, each style's glyph before its runes), then pick rate, win rate and games as mono
  readouts at the right end, a win rate two points off half in `win` / `loss`. Augments are grouped
  by rarity (a dot in its colour), best first: icon, name, the source's grade as a Badge (S accent,
  A win, B and C neutral) or Arena's average place and first-place share, and what it does. A button
  that writes to the client (应用符文, 应用召唤师技能, 写入装备方案) says what came of it on a line of
  its own; a source that did not answer is an ErrorNote with a retry, never an empty grid.

Icons: one family, Lucide (24-unit grid, stroke 2), rendered at 14 / 16 / 20.

## Copy

zh-CN is the source language; en follows key-for-key (a compile-time check). Labels are short and
specific (自动接受对局, not 开启功能). Empty and error states say what to do next. Numbers carry their
unit in `fg-subtle` (`56 LP`, `1,240 ms`).

## Motion

150ms ease-out for hover and colour; 200ms for panels and dialogs; no ambient motion. Everything
honours `prefers-reduced-motion` and the in-app 减少动态 setting.

## Accessibility

- Every interactive element shows `cursor: pointer`; disabled shows `not-allowed` (Tailwind v4's
  preflight dropped the former, so it is a base rule here).
- `:focus-visible` draws a 2px `accent-text` ring.
- Colour never carries meaning alone: results also say 胜/负, tiers carry their name, lamps their label.
- Text selection is off for chrome (buttons, labels, nav), on for data.

## Accepted debt

- The Windows 11 Snap Layouts flyout is lost to the self-drawn title bar
  (`docs/accepted-tradeoffs.md` T-001).
- Champion and rank imagery comes from the connected client; with no client the window shows
  initials and tier names. From the internet come what augments do (ARAM.GG, a third-party host)
  and the build panel's statistics (Tencent's League app, OP.GG, ARAM.GG), each switchable in
  设置 › 通用; both can lag a patch, and some augment values arrive as `?`.
