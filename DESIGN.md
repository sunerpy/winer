# winer design system

The desktop window is a task tool people keep open beside the client for hours: dense, calm,
legible at a glance. Its visual language is a neutral system (hairline cards, mono readouts, status
lamps, one accent) with Moonlight for new installations and the first upgrade to these themes. Later changes persist. Optional themes vary the shell, profile, typography and data surfaces. The only decorative pictures are bundled covers. Game data still supplies the live portraits and equipment.

The base tokens are in `app/frontend/src/styles/tokens.css`. Additional palettes and artwork are in `themes.css` and `covers.css` in the same folder. A literal colour, radius or
shadow in a component is a defect. The in-client plugin reuses the palette by value (it renders
inside the client's Chromium 108, where `color-mix()` and `oklch()` do not exist), so a token change
here is mirrored in `plugin/src/style.css` and `plugin/src/appearance.css`.

## Mark

A gold hexagon with a W cut out of it: navy `#0f1a26`, gold `#e3bd66` (a `#f7dc92` → `#c08e34`
gradient at 64px and up). `scripts/brand/icons.py` draws it natively at every size it ships in, so no
size is a downscale of another: `icon.ico` (16–256px, the 32px layer first), the PNGs, the masters
`app-icon.svg` and `tray-icon.svg`, and one tray glyph per display scale (16–48px). From 32px it sits
on the navy plate; below, it has no plate, fills the canvas with its vertical edges on whole pixels
and carries a navy outline, which is what keeps it visible on a light taskbar (gold on `#f3f3f3` is
1.6:1). The window's `Logo` draws the same two shapes.

The mark's colours are also tokens of their own, the same whatever the theme and the accent: `brand`
#e3bd66 with `brand-fg` #0f1a26 on it (9.8:1), and `brand-text` for words, the gold itself in dark
mode and #7f5d14 in light mode, where #e3bd66 is under 1.8:1 (≥ 4.9:1 on every ground and selected
row). They mark the MVP, and only the MVP: its chip, its score and its count, in the window, on the
share cards and in the client.

## Themes

`data-theme` on `<html>` selects one of thirteen palettes; `data-mode` (`light` | `dark`) is derived
from it and selects the accent's text tone. `System` follows the OS between Light and Dark.

| token           | Light 明亮 | Dark 暗黑 | Graphite 石墨 | Hextech 海克斯 |
| --------------- | ---------- | --------- | ------------- | -------------- |
| `canvas`        | #f2f3f6    | #0c0d11   | #22252b       | #0a1017        |
| `surface`       | #ffffff    | #14161b   | #2a2e35       | #101923        |
| `inset`         | #f7f8fa    | #1c1f26   | #333840       | #162230        |
| `inset2`        | #eef0f3    | #22252d   | #3a4048       | #1b2939        |
| `border`        | #e1e4ea    | #2a2e37   | #414750       | #223142        |
| `border-strong` | #d2d7df    | #363b45   | #4c535d       | #2e4157        |
| `fg`            | #1b1d22    | #f1f2f4   | #eceef1       | #ece6d6        |
| `fg-muted`      | #5f6570    | #9aa1ac   | #a5acb6       | #9ba7b3        |
| `fg-subtle`     | #7d838d    | #737a86   | #868e99       | #748190        |
| `nav`           | #eceef2    | #111317   | #262a30       | #0d151f        |
| `nav-active`    | #e1e5eb    | #22252d   | #363b43       | #19263a        |
| default accent  | blue       | blue      | blue          | gold           |

### Optional desktop themes

The system option and the four original palettes keep their saved names. Moonlight starts with its own cover and accent. Nine additional options share the real game data, commands, keyboard shortcuts, status indicators and scroll owners. Each has a default accent and an optional profile and history cover. Explicit accents persist across theme changes. The brand mark, MVP, outcomes, rank and side colours keep their meanings.

| Key    | Name | Ground  | Default accent | Layout and detail                                  |
| ------ | ---- | ------- | -------------- | -------------------------------------------------- |
| moon   | 月辉 | #090f1b | #9ec9ff        | Midnight blue, soft corners                        |
| gold   | 鎏金 | #0f100f | #ebca89        | Champagne trim, serif headings                     |
| neon   | 霓虹 | #0d0b19 | #c49aff        | Violet light, angled selection                     |
| sakura | 春樱 | #faf4f6 | #a83263        | Blush white, round controls                        |
| ink    | 墨影 | #101213 | #77dcc5        | Low-glare, compact readouts                        |
| aurora | 极光 | #071620 | #6bf1d6        | Short rail, portrait card, arctic skyline          |
| mist   | 青岚 | #f2f1e7 | #146351        | Paper, pine ink, serif headings                    |
| ember  | 赤焰 | #130f10 | #ff9376        | Wide top navigation, score panel beside the player |
| arcade | 街机 | #100e26 | #ffdb71        | Pixel skyline, block details, 6×8 numerals         |

The first time winer reads a valid settings file without the disk-only `_moonThemeApplied` marker, it sets `appearance.theme` to `moon` and writes the marker in the same atomic replacement. Accent, cover, the client override, other preferences and unrecognized fields survive this upgrade. A fresh install writes the marker at the first save. Subsequent launches respect the saved theme.

`appearance.cover` defaults to `auto`. Ink and the original palettes use no cover on auto. Other themes select their own art. A specific cover or `none` stays selected across theme changes. With an automatic hero cover, the selected match prefers the champion’s base splash from the client, using the same cached skin catalogue as the share card. The resolved `data-cover` gives each image a focal point and a contrasting text ground. Selecting a cover does not change the player's in-game profile. The nine local artworks comprise six Ahri splashes and three original landscapes.

`appearance.clientTheme` follows the desktop when null. The original palettes retain the client's Hextech style. A player can keep Hextech or select one of the nine looks independently. Only winer's contributions to the client use these tokens. The client's own interface and skin stay untouched.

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
value. The ability card's damage mix takes `damage-physical`, `damage-magic` and `damage-true`
(aliases of `feat-quadra`, `info` and `fg`), always with the shares written beside the bar. The
game's line-art icons (augments, runes) sit on `glyph-plate`, the game's own dark ground,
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

- Shell primitive: `fixed-sidenav-shell`. The original sidebar is full height, 224px or a 56px icon rail;
  its 40px brand row and the title bar form one continuous `data-tauri-drag-region="deep"` strip,
  with the window controls (44×40) at its right end on Windows. On macOS the brand row clears the
  traffic lights (80px).
- **Only the page content scrolls.** The title bar, status bar and sidebar never do; the sidebar's
  nav list scrolls on its own only if it overflows. Every flex/grid child on the way to a scroller
  has `min-h-0`; grid tracks are `minmax(0, 1fr)`. The one exception is 战绩: from 932px of content
  width it fills the page body's height and its two panes, the game list and the selected game,
  scroll on their own (the player strip and the filter bar stay put); below 932px it is one column
  and the page scrolls as everywhere else.
- Page bodies are centred with a 1280px limit, raised to 1536px from a 1600px viewport. Illustrated overviews can use up to 2192px with 24–48px gutters. The main window scales text and controls together on larger screens, multiplying the selected font scale. The dialogs use this same combined scale for their available height. The independent game windows keep their own sizing.
- Window minimum 1000×660, so there is no mobile layout to maintain.

## Navigation

Groups and entries (glyph + label; the rail keeps the label as name and tooltip):

- 工作台 Workbench: 概览 Overview · 对局 Live game · 战绩 History
- 助手 Assistant: 自动化 Automation · 工具 Tools · 客户端增强 In-client · 快捷喊话 Quick chat (its second tab
  选人快捷语; added at the end, so Ctrl+1 … Ctrl+6 keep their pages) · 玩家标记 Player marks (Bookmark;
  added after it, Ctrl+8, so Ctrl+1 … Ctrl+7 keep theirs; outside the connection check)

Footer entries: the theme switch (opens a menu) and 设置 Settings (opens a dialog; carries
`aria-haspopup="dialog"`, never `aria-current`). Collapse lives in the brand row, not the footer.

Each feature's settings live on its own page, in one panel, and the pages and their Ctrl numbers do
not move for it. The settings dialog keeps what is winer's own (外观, 通用, 关于) and two stated
exceptions: 评级, which sets the tiers of four places at once, and 关于's 战绩缓存, kept with the rest of
the disk. The search, the landing and the dialog's rail point into the pages, all from one registry
(`lib/settingsIndex.ts`: each setting's id, label key, page › section › row, current value and
synonyms) and one notice map (`shell/noticeSource.ts`). Every row the registry names carries
`data-setting="<id>"` on its page and every such mark is registered (a test renders every page, with
战绩's 更多 open, to check both ways).

- **搜索设置 (Ctrl K).** The title bar's right end holds a 28px IconButton: a 16px Search in `fg-muted`,
  no fill and no hairline, named and titled 搜索设置（Ctrl K）, `aria-keyshortcuts` Control+K. It, Ctrl K anywhere (not while a
  shortcut is being recorded, whose recorder takes the keys first) and the settings dialog's rail
  open one panel: 640px wide, 64px from the top, `raised`, radius 14, `shadow-win`, over a scrim and
  over the settings dialog. A 52px field (a 16px Search, the query at 15px, an `Esc` cap), the
  results, and a 36px `inset` footer (↑ ↓ 选择 · Enter 前往并高亮 · Esc 关闭, and at the right the count:
  `6 项，在 3 个页面` or `全部 N 项设置`). Results are grouped by page under an 11px `fg-subtle` head
  with the page's glyph; a result is a 14px label (the matched characters in `accent-text`
  semibold), an 操作 or 快捷键 Badge where it is one, the path in 11.5px `fg-subtle` with its help
  after a dot, and at the right its value: 开 (accent Badge) or 关 (neutral), `N 个` in mono, the
  combination as `Kbd` caps or 未设置. The value takes at most 45% of the row and gives way first: a
  long one (正在生效's parameters) is cut with an ellipsis, its whole text the tooltip, and the label
  and the path each truncate in the rest, so a name is never squeezed to its first character. The selected one is `accent-soft` with a 3px accent inset edge
  and a ↵ glyph. An option is read by its whole content (label, path, value), so the rows of one
  label (every rule's 适用模式) read apart. Results are read-only: no switch, so a risk line is
  always read in its own row.
  Ranking: the label's start, the label, the label's characters in order, a synonym (`search.syn.*`,
  both languages), the section's name, the help. Empty, it lists 需要处理 (what `lib/activeFeatures.ts`
  blocks, the restart as an 操作, each line `{feature}：{reason}` in the window's language), 正在生效
  (what the overview's summary counts: on and not blocked, its parameters at the right read from the
  feature itself, never its switch's value), 联网 (不计入 at the head's right: what is on and reaches
  the network, the host in mono at the right), 刚刚发生 (the last three notices, each to its fix or its
  source) and 试试搜索 as pills; the first two heads carry their counts. Opened from the overview's
  summary, the first of 需要处理 is chosen, or of 正在生效 with nothing to fix. The shortcuts have no
  group: searching 快捷键 lists all eight, each with its combination or 未设置. ← and → stay in
  the field: a dialog under the panel hears neither. Nothing found: 没有叫这个的设置；画面、按键这类客户端自己的设置要在客户端里改.
  No players, no pinyin, nothing fetched.
- **The landing.** A jump from a result, a notice, an attention line or a 相关 line goes to the row and lights
  it as 新功能介绍's jump does (below), for 2.4 s, the focus on the row's own control (never a link in
  its help) without changing it. It first closes what would hide the landing (the search, the update
  dialog, 新功能介绍 as by its 去看看, the Star dialog) and puts back what hides the row: 自动化's
  按模式查看 to 全部, the Quick chat page's tab, 战绩's 更多 for its four rows (the 对局 view back, a
  game opened in the single column closed, then the popover opened, the row lit once it is drawn;
  the player looked at stays, and from another page it is the user's own history), the settings
  section (the dialog closes for a page's row). A row drawn only under a condition lands on its
  parent row with an `info` toast saying when it shows; one with nothing drawn to land on (战绩
  without a history, which draws no toolbar) leaves the page as it opened and says so; the Tools page
  without a client opens alone and says its settings need one. The Live page's settings panels
  are drawn outside its connection check, so a jump always lands; folded under 对局页设置, they are
  drawn but hidden, and the light (`shell/spotlight.ts`) has a target inside a `data-fold="closed"`
  section open it first (`UNFOLD_EVENT`), then lights it once drawn. A link's tooltip is 前往 and the
  place; on the Live page, …，会离开对局页 unless the place is on the Live page itself or in the
  settings dialog, which opens over it.
- **The dialog's rail.** Above the sections a 32px `inset` search box (搜索设置 and `Ctrl` `K`) opens
  the same panel; under them, after a hairline, 其他页面的设置 lists the pages with settings, each a
  26px row with its glyph and its count in 11px mono, a click closing the dialog and opening the page.
- **相关 and what needs attention.** Where one feature is set in two pages (the two 游戏内发送
  switches, kept apart because their risk lines differ), each row's help ends with a 12px `fg-muted`
  line: a Link2 glyph, a sentence, the other place as an accent link and its value. A setting that is
  on but cannot work says why under its own row's help (`AttentionLine`, reading the one judgement
  the summary and the search read). Kept from working by something else (another setting, the
  rights, the system, the client), it is in 12px `warning` with a 12px TriangleAlert and counts as
  needing attention. The feature's own setup unfinished (an empty list, no mode, no line, no
  shortcut of its own) is in 12px `fg-subtle` with no triangle and counts nowhere: 英雄顺序是空的：「自动
  选择英雄」开着也不会选 says nothing is wrong to an ARAM player who never fills it. Where the fix is in another panel or page, 去打开 / 去设置 / 去查看 · its path follows
  as an accent link (medium, a ChevronRight); none where the fix is in the same panel or is something
  to add. The switch that blocks it says so under its help too, in the same-page wording
  关着时，下面开着的「自动写入装备方案」不会写入。 A rule's 一个模式都没选 takes the muted line while the
  rule is on (its own setup), the plain help while it is off. The rights a game needs stay the `warning-soft` block with a primary
  以管理员身份重启, drawn only while its 游戏内发送 is on (match details: while it has a shortcut); a
  shortcut the system refused stays `danger`. On 客户端增强 › 客户端内功能, while 客户端增强 is off, the
  panel's top says how many of its own rows are on and do nothing, beside 启用客户端增强 (the bench
  clicks, set on 自动化, say so on their own row and are not counted there).

The settings dialog's sections are 外观, 通用, 评级 and 关于, a vertical tab rail on the left.
我的方案 is a large Dialog of its own, opened by 管理 on 自动化 › 符文与召唤师技能 (the focus back on 管理
when it closes); it lists the user's saved setups by champion, one row each with hairlines between: the 36px champion, its name in 14px over the mode (and lane on the Rift) and 保存于 … in 12px `fg-muted`, then
under it the keystone (22px) and the two styles (14px), the two spells and the items (20px, a small gap
between the item set's blocks), a `fg-subtle` word where a part is missing. The row's actions sit at
its right: 从当前更新 (accent, only on the setups of the champion in hand in its mode), 改召唤师技能
and 复制到… (ghost), and a danger bin that turns into 确认删除 for four seconds. 改召唤师技能 and 复制到…
open an inset block under the row: the mode's spells as 26px toggles (`aria-pressed`, an accent ring,
two at most) with 取消 and 保存; or the mode as a Segmented, the lane as a second one on the Rift, the
lines saying what the copy replaces or leaves behind, and 取消 and 复制. 通用
holds the global shortcut that summons the window: its keys as `Kbd` caps, 更改快捷键 (a recorder
that takes the next combination, Esc cancelling, while the shell lets the old one go) and a ✕ that
turns it off; a lamp says 已生效, or the row says in `danger` that the system refused it. 通用 ends,
over a hairline, with a 12px `fg-muted` line, an Info glyph and three PlaceLinks saying where 0.0.29
moved 配装推荐 and its data sources (自动化 › 配装推荐), the share card's defaults (战绩 › 更多 › 分享图)
and match details (对局 › 对局详情), for whoever comes from 0.0.27; it goes in 0.0.30. 关于 opens
with 版本 (the number alone, in mono), under it 新功能介绍, a row of its own and a group named by its
label (a line of help and 查看, outline with a Sparkles glyph, which opens the introduction), and
关于 holds 交流群 (the QQ group's name and number, 加入 QQ 群
and 复制群号), under it 公众号 (a line of help ending 关注与否不影响 winer 的任何功能, and 显示二维码,
outline with a QrCode glyph, which opens the WeChat card's body in an sm Dialog with nothing to
answer, never counted as a prompt; keys pressed in it stay there, so Esc closes it alone), under it
支持 winer (a line of help and a ghost GitHub Star ↗ with the GitHub mark, as
plain as 发布页: no badge, no colour; once the page was opened the help thanks instead), and 诊断: 立即检查 lists
one line a check (a lamp by status, the check's name, why, and in mono the routes a client lost), and
复制 copies the report as text, falling back to a read-only text box when the clipboard refuses.
关于's 存储空间 opens with the 战绩缓存 block, under its hint and above the list of what is kept, in an
`inset` hairline card (radius 6, 12 × 14px padding, 10px between rows): the 13px title over its
11.5px `fg-subtle` hint with 在本机保存战绩 and its Toggle at the right; then the space used (16px mono)
over / the cap (`fg-subtle`) and the share in 11px mono at the right; a 6px meter in three parts
(我的战绩 the accent, 查看过的玩家 the accent at 50%, 对局中遇到的玩家 `fg-subtle` at 55%, all over
`inset2`), its legend naming each with its size in mono and its games or players, so no colour stands
alone; 上限 and a small mono Segmented (128 MB · 256 MB · 512 MB · 1 GB · 2 GB) with 清除战绩缓存 at the
right as a ghost in `danger`, which turns solid 确认清除 <size> for four seconds over a line saying
what it removes, as 我的方案's delete does; and the eviction rule in 11.5px `fg-subtle`. Turning the
switch off asks in a line first (取消 · 关掉并删除, danger); a lower cap removes at once and says
what went in a status line with an `ok` lamp; a file made again, a newer winer's set aside or a
failure during the run is one line with a `warn` lamp at the block's top. 清理缓存 never touches it,
and its hint says so. 评级
holds the rating scheme as radio cards (name, one-line hint, the tiers best to worst; two columns
from 520px), the custom names as five inputs while 自定义 is chosen, the titles switch, and 评价依据
in an inset block whose 完整说明 opens the site's rating page (`docs/site/rating.md`). 自动化 › 喊话 shows the scheme by
name with 去设置, which opens this section. The same card holds the callout's own shortcut, recorded
the way 通用's is (neither takes the other's combination), and under a hairline its 游戏中喊话
section: the in-game sending switch, whose risk line is `warning` with a triangle; 游戏中输入哪一方
as a Segmented (对面 · 我方 · 双方), its hint naming the most lines one press types; the two enemy
lines and the team's line as inputs, and what one press would type as their preview.

The settings that moved out of 通用 and 实验功能 keep their look on their new pages. 自动化 › 配装推荐 is a
Panel between 英雄禁用 and 符文与召唤师技能, shown whatever mode 按模式查看 looks at: a 12px `fg-muted`
lead saying it only shows the Live page's builds and their sources and acts for no one, the 配装推荐
and 选人推荐 switches, then a 数据源 eyebrow over where each mode's numbers come from: 召唤师峡谷 as a
Segmented (腾讯 101 · OP.GG), 大乱斗 and 斗魂竞技场 as Segmented (OP.GG · 关闭), then the Hextech ARAM.GG
fallback and the augment descriptions as switches, all but the last disabled while 配装推荐 is off;
the hints name each source's terms. 自动化 › 备选席 ends, under a hairline, with a 在客户端里点换
eyebrow over 在客户端里随时点换备选席英雄, its help saying it ignores the modes above and needs
客户端增强. 战绩's 更多 ends with a 分享图 section over 默认显示我的名字 (on), 默认显示其他玩家名字 (off)
and 分享这一局默认卡片 (个人 | 全场, 个人), each row 12.5px with its control and its hint under it in 11px
`fg-subtle` (the two name switches read theirs as their description), kept in settings.json under
`history.share`; a file without them reads the defaults. The Live page's two settings panels are
under Game surfaces.

反击 Comebacks is a page of Panels: 反击语句, the user's lines as a numbered list of CommitInputs
(each with a danger ✕) over an add row, with its count; 快捷键, two rows recorded as 通用's is (反击发到队伍,
反击发到全体; none of the five shortcuts takes another's combination, and one recorder listens at a time),
under a `warning` line while there is no line to send and the library is off;
赛后喊话, the sentences typed into the game's chat for everyone, as the same numbered list (6 at most)
under a hint that says so (每句一条消息, only while the game runs) and a 相关 line to 在游戏里输入 with
its value, then 发送赛后喊话 and 每句间隔 (the number field 自定义发送间隔 uses, added on top of the
0.6 s a game keeps): with no sentence its shortcut row takes the muted line, with 在游戏里输入 off the
`warning` one linked to that switch, whose row says in turn 关着时，上面设了快捷键的「发送赛后喊话」在游戏里按了也不会发。;
游戏内发送, the 在游戏里输入 switch with its `warning` risk line and, while winer is not elevated, the
rights note with 以管理员身份重启 (shared with 自动化's 游戏内发送); 自定义发送间隔, experimental (a
`warning` Badge 实验性 in its header), which says that one press sends one line and a press within the
interval sends nothing, that a game keeps 0.6 s between two lines anyway, then its `warning` risk
line, the 使用自定义间隔 switch (off) and, while it is on, 间隔 as a number field in seconds (0.1 to 3,
step 0.1, saved on blur or Enter) whose value the spacing line under 快捷消息 then names; and 在线语录, which says whose library it is, its licence and its risk, then 下载, which opens a Dialog whose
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
own 恢复默认 and a preview line, and a subtle line saying the champ-select chat's spacing (3 seconds, or
自定义发送间隔's interval while it is on) counts comebacks and phrases alike. On the Live page's champ-select board, each teammate but the user ends their
row with a phrase IconButton whose Popover lists the phrases filled in for that seat and links to this
page.

## Components

Primitives (`app/frontend/src/ui`), each with its states:

| primitive    | anatomy                                                                                                                                                                                             | states                                                                                                                                 |
| ------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Button       | 32px (28 small), radius 6, label + optional glyph                                                                                                                                                   | primary · outline · ghost · danger · link; hover, focus-visible ring, active, disabled (`not-allowed`), loading (spinner, keeps width) |
| IconButton   | 28/24px square, glyph 16/14, required label                                                                                                                                                         | as Button; hover background is `fg/8`, never a surface token                                                                           |
| Card / Panel | surface, hairline, radius 10; Panel adds an eyebrow header row with a right slot                                                                                                                    | interactive cards darken their border on hover                                                                                         |
| Badge        | 20px, radius 4, label + optional readout                                                                                                                                                            | neutral · accent · ok · danger · warning · info · win · loss                                                                           |
| Lamp         | 6/8px dot                                                                                                                                                                                           | ok · warn · danger · idle (ring) · off; `pulse` while something is in progress                                                         |
| Toggle       | 32×19 switch, accent when on                                                                                                                                                                        | on, off, disabled; label click flips it                                                                                                |
| Segmented    | inset track, raised selection                                                                                                                                                                       | selected, hover, disabled; none selected while the state is one no option stands for                                                   |
| Input        | 32px, radius 6, optional leading glyph                                                                                                                                                              | focus ring, invalid (danger border + message), disabled                                                                                |
| CommitInput  | an Input that saves on blur or Enter, never per key                                                                                                                                                 | commits only when the text changed while focused; a saved value comes back normalized                                                  |
| Dialog       | sized frame `min(absolute, viewport)` (xs 400, sm 460, lg 820×600), lifted surface, corner ✕, an optional mono readout before it                                                                    | focus trapped (edges only), Esc and scrim close, focus restored by the shell; `bare`: no header bar, the ✕ floats in the corner        |
| Popover      | a layer of its own (portal, fixed), anchored to its trigger                                                                                                                                         | prefers a side, flips when that side has no room, never leaves the window; closes on an outside pointer or Esc                         |
| Hint         | a 20px help glyph (14px circle-help) beside a figure, beside a setting's label (`Row`'s `more`) or at the end of a panel's lead line; a Popover with the rule or the setting's details              | the glyph's name is the question, also its tooltip; the panel takes the focus when it opens and gives it back on Esc                   |
| Toast        | bottom-right stack, auto-dismiss 4s (7s danger); optional bold title, own glyph, a source link (11.5px path, `fg-subtle`; a fix in `accent-text`), a row of 28px actions, a longer stay, 372px wide | ok · danger · info; the pointer over it holds its time; an action or the link dismisses it; never takes the focus                      |
| Pager        | ‹ · page numbers · ›, mono 12px, the current page in `accent-soft`                                                                                                                                  | the first, the last known and two either side of the current; a trailing … while more pages may follow; ‹ and › disable at the ends    |
| EmptyState   | glyph, title, one sentence saying what to do, optional action                                                                                                                                       |                                                                                                                                        |
| Skeleton     | pulsing inset block shaped like the content it replaces                                                                                                                                             |                                                                                                                                        |

Game primitives (`app/frontend/src/game`): `ChampionIcon` (rounded square, hairline ring; initials
while the client is not connected), `ProfileIcon` (circle), `AssetIcon` (items, spells, runes),
`RankBadge` (tier dot + tier name + division + LP), `ResultStrip` (last games as W/L ticks; `dense` packs the fifty-game window into about 300px: 4px ticks 2px apart),
`KdaValue`, `WinRate`, `StreakBadge`, `TeamBoard` (a team in champ select or in game), `MatchRow`
(with the pieces the list row shares: `Portrait`, `Played`, `KdaLine`, `GradeLetter`),
`MatchDetailView` (the scoreboard), the marks in `marks.tsx` (`AwardChip`, `ResultDot`, `GradeHex`,
`Crest`, `FeatPips`, `TugBar`) and `ChampionList` / `ChampionPoolEditor`.

### Game surfaces

- **Scoreboard.** One hairline table a team (radius 10); the team of the player whose history is
  open comes first. Each team's 20px head: on a map of two sides the side's dot, 蓝色方 or 红色方,
  我方 in 11px `fg-subtle` on the player's own team, 胜利 or 失败 in the result's colour, then after a
  hairline the team's kills and gold in 12px mono, and the bans greyed at the right after 禁用;
  Arena's squads lead with the result and add towers, and dragons and barons where taken. A 24px header
  row on `inset` names every column in 11px; the score header carries the formula as its tooltip,
  the healing header what it counts. Rows are 44px with a hairline between them. The player cell:
  the 28px champion and its 13px spells, the name in 13px `fg`, the tag after it in 11px mono
  `fg-subtle` only where the row has room for all of it (the tag gives way first and whole, judged
  by an upper bound of each glyph's width, and a tag cut by a font wider still ends in … so it never
  reads as a whole one; the name is cut only when it alone has no room; the Riot ID is the
  tooltip), then MVP or
  SVP, and in modes with augments the feat marks; a second line leads with the line's role in the
  game (a 16px chip, 坦克 · 法师 …, in 11px `fg-muted` on `fg/10`, 本局职责 as its tooltip) and holds
  the 14px augments and the title, or the title and the feat marks. A title is quiet text: a 10px
  `warning` flame and the name in 11px `fg-muted`, what earned it as the tooltip. K/D/A in 12px
  mono over KDA in 11px; the score
  in 13px mono beside its grade's 20px hexagon (the letter at 11px) (the grade and its name as the tooltip); damage
  (number, team share in 11px, a bar against the game's highest, `accent` on the player's own line
  and `fg-subtle` at 45% for the rest) · taken · healing (healing done as the client counts it, the
  champion's own included; under it, in 11px `fg-subtle` with a 10px hand-heart, what went to
  teammates where the server's copy says and it is above zero) · KP · gold · CS · items, seven 16px
  slots in one row at every width with the trinket after a wider gap and an empty slot a faint
  hairline square. Taken, healing and gold drop out below 780px of scoreboard width (container
  query): the fixed columns take 408px narrow and 582px wide, so the name keeps 145px in the
  1240 × 800 pane (624px) and the 1440 × 900 pane (824px) is wide. `MVP` is a solid `brand` chip
  (the mark's gold, its word in `brand-fg`), `SVP` a neutral `fg/15` chip; the MVP's score is drawn
  in `brand-text`, a score under 4.5 in
  `fg-subtle`. The row of the player whose history is open is `accent-soft` with a 3px accent rail.
  The game's best values (most damage, most taken, most healing, most gold, fewest deaths, best
  score) sit in an amber `best-soft` pill that says what it is best at as its tooltip; a stat
  everyone ties on, a remake and a game of one pick out nobody. Dragons and barons are counted only
  where someone took one.
- **History.** A list beside the selected game, as WeGame shows it. From 932px of content width the
  page is a 64px player strip, one 28px filter bar, then two panes: the game list (288px, 320px from
  1200px) and the selected game, each scrolling on its own; below 932px one column, where choosing a
  game swaps the list for it under a 返回列表 bar (Esc goes back), and each game is a `MatchRow`: 64px,
  edge to edge with hairlines, the 40px champion with its level inside, the result's dot and word,
  the award chip, the queue's full name, the time with the same tooltip, the role chip and up to
  three feat chips,
  K/D/A over KDA · score · grade; farm and damage from 760px of the row's own width, items from
  640px. The overview's 近期对局 use the same `MatchRow` in its dense form (no spells, runes or items,
  two feat chips), edge to edge in their panel. The filter bar: the mode Segmented
  (全部 · 排位 · 匹配 · 大乱斗 · 其他), 胜利 / 失败, MVP / SVP as pill toggles, an 英雄 popover listing the
  champions played with games and win rate, and 更多 (时间, 高光, 隐藏自定义对局, kept in the settings),
  whose conditions show as chips from 1100px (its 显示 and 分享图 sections are settings, which
  清除筛选 leaves alone); 清除筛选 when anything is narrowed; 对局 | 英雄 | 能力 at
  the right. 能力 puts the player's ability card in place of the list and the game and hides the
  filters, which do not narrow it; 刷新战绩 reads it again too. Each pill's count is its tooltip; a
  pill that would leave nothing is disabled unless it is on. The list's 64px head gives the range
  (第 1–10 场 · 共 N 场), 多选, export and 分享近期战绩 over one
  summary line for what the filters leave, readouts spaced 8px apart rather than chained with dots:
  N胜 M负 (numbers in 12px mono), the win rate, KDA, then MVP n and SVP n (labels 11px bold, MVP in
  `brand-text`, each with its rule as the tooltip); a readout that does not fit drops out whole,
  the last first, so no number is ever cut. A row is
  56px including its hairline; rows run edge to edge with no tint and no result edge. The 36px
  champion carries its level inside the picture's bottom-right corner on a solid `raised` plate
  (11px mono). Line 1: the result's 6px dot (a ring for a remake) and its word in the result's
  colour, MVP or SVP as an inline chip right after it (solid `brand` or `fg/15`, 11px bold), then the
  short queue name, which truncates first and keeps at least 8px from the K/D/A at the right. Line
  2: the time (age, then length), the role chip, at most two 16px feat pips (+N beyond), and the
  score with its grade's letter at the right, or KDA without a score. The time's tooltip gives the
  start to the
  minute and the full length (11-28 23:24 · 16分39秒), with the year for another year's game. The
  selected row is `accent-soft` with a 3px accent bar inset at its left and no border; it carries
  the focus ring only while the list has keyboard focus. Exactly one row is selected. The list is a
  listbox: ↑ / ↓ move across pages, PageUp / PageDown, Home / End. Under it a compact pager
  (‹‹ ‹ 3 / 16 › ››, the readout opens a page field) and 每页: 自动 (as many rows as fit), 10, 15,
  25, 50, remembered. 多选 (ListChecks, `aria-pressed`) in the list's head puts a box before every
  row, drawn only: the row says whether it is picked (`aria-checked` on an option, `aria-pressed`
  on a one-column row); in 多选 the award chip moves to line 2 before the score and the time leaves
  the length to its tooltip, so the queue name keeps its room. A click or Space picks the row, Esc
  leaves; a bar above the pager reads
  已选 N 场 · 本页全选 · 清空 · 分享所选. At most 10 games, kept across pages, dropped when the
  filters no longer show them; a remake cannot be picked. Every available page is read in the
  background, 50 a request; while the server is busy and sends short pages, reading stops once the page in view is full whatever the
  filters leave, and 战绩服务器繁忙 · 继续读取 reads one batch a click. A game from the client's own
  copy lacks score and award in the list, so MVP / SVP are disabled there; its scoreboard is
  complete. The selected game's head is 64px, the list head's height, so their hairlines meet: the
  result Badge and the queue (16px semibold), then in 11px mono `fg-subtle` when, how long, the patch
  and the game id to copy; newer / older and 分享 at the right. Under it, 16px apart: 本局表现, 双方对比
  and the scoreboard. 本局表现 reads the line as the personal card does (`matchCard`), in an `inset`
  hairline card: the hero figure (the 56px champion, name · level in 12px `fg-muted`, K/D/A at 28px
  mono with the deaths in `loss`, KDA under it) and the verdict: the crest (a 64 × 70 hexagon in the
  grade's tone, the letter at 22px over the score, S+ with its + smaller and raised as on the cards,
  MVP or SVP as the chip on its top vertex), the 称号 as a ribbon (flat `accent-soft`, a 3px accent
  edge on the left, an 8px notch on the right, 14px bold, the `warning` flame for a roast title or a
  diamond for the grade's name), what earned it in 12px `fg-muted`, the quip in 「」 and the feat chips
  (three, then +N). Six figures carry the line's place in the game: 伤害 承伤 经济 参团 补刀 视野 on
  the Rift, 治疗 and 助攻 in place of the last two elsewhere (CS stays in the scoreboard); each cell has
  its label in 11px, the place (第1 in `best` when the line holds it alone), the value at 16px mono
  with the damage share or the CS a minute, and a 3px bar against the game's highest (`accent` at
  55%, `best` for the highest). By the section's width: below 560px the hero figure and the verdict
  stack over the figures in 3 × 2; from 560px they stack over one row of six; from 600px they sit
  side by side, a hairline between them, over one row of six; from 680px they stack on the left and
  the figures take the right as a 3 × 2 grid, so the top keeps no empty corner. Where the mode has augments, a last row names them
  beside their icons. 双方对比 (maps of two sides only) has an eyebrow with the legend (我方 an accent
  swatch, 对方 a neutral one), then a column a total: 击杀, 经济, 推塔, and 小龙 and 男爵 where either
  side took one, ours left and theirs right in 13px mono (the bigger in `fg` semibold), the name
  between in 11px, over a 4px tug bar (ours from the left in `accent`, theirs from the right in
  `fg-subtle` at 35%, a 1px tick across the middle); a screen reader hears 击杀：我方 36，对方 16.
  A teammate's line opens their history with a way back to this game; the overview's recent games
  open on the game clicked. 刷新战绩 (RefreshCw) in the player strip lets the core's copies of the
  player's newest games and record go, then reads them again; it turns while it reads, a read with
  nothing new says 已是最新. A player seen a moment ago is drawn at once from what was shown, with the
  filters and the game left selected, and checked for new games behind it.
- **History cache (战绩缓存).** A player the core keeps on disk (`history_store`) is drawn from it at
  once on first sight too, then confirmed by the newest ten: while that read is out, the list head's
  pulse lamp is joined by a `本机` mark (HardDrive 11px on `fg/8`, 18px tall), whose tooltip gives the
  games and the milliseconds. The list head keeps its one-notice rule: a top that could not be
  confirmed is 没读到最新对局 · 重试 (warning), its tooltip naming 截至 and the time; with no client,
  未连接客户端，显示本机战绩 (info), or 本机只存了最近 N 场 where the list kept ends before the
  history. The player strip's right end then carries a neutral Badge before the refresh button:
  Clock 12px, 截至 (or 离线 · 截至 without a client) and the time in mono (`12-14 21:40`), the
  rule as its tooltip; it is gone once the top is confirmed. Without a client the page shows the
  account last connected, nobody else's; refresh is disabled (连接客户端后才能刷新), the ability view
  is an EmptyState 连接客户端后可用, champions keep their initials and items stay empty. The search
  then sits behind 查询 whatever the width, and its popover lists 本机保存的玩家 under the field: up
  to five 44px rows, the 28px initial, the name with its #tag in mono, where it came from (我自己 ·
  查看过 · 对局中遇到, with the time) in 11px `fg-subtle`, and the games kept with 全部 or 最近 at
  the right in 11px mono. With a client the list is not shown. A player the cache does not keep
  says 本机没有保存该玩家的战绩.
- **Share cards.** 分享这一局 and 分享近期战绩 open one Dialog (lg) whose preview is the PNG itself, with
  the card's options, the text and 复制文字 · 保存图片 · 复制图片 (primary). Three cards, drawn with
  Canvas 2D at 540 logical px and saved at twice that: 个人 (1080×1440), 全场 (1080×1920) and 近期战绩
  (1080×1440). Whatever the window's theme, a card is the Hextech palette with the user's accent, so
  a card looks the same in every chat: an opaque `canvas` ground, a 1px accent line 8px inside with a
  2px bracket at each corner, the champion's base splash across the top fading into the ground (the
  only place splash art is used), small dark plates over it for the queue, time and patch. The focal
  point is a hexagon crest: the grade's letter (S+ in the accent's gradient, then the tier tones)
  over the score, MVP as a solid `brand` tab (the mark's gold and navy, whatever the accent, and a
  1px `brand` ring 6px outside the crest) or SVP as a neutral one on its top vertex. Under the
  result a ribbon holds the 称号: a roast title with the `warning` flame and what earned it, or the
  grade's name with a diamond and what the numbers say (全场输出、击杀、经济第一); then the grade's
  quip in 「」. Every figure is mono; a game's figures carry the line's place in the game (第1 in
  `best`). Text is 12px at least. A name is drawn whole: where its room is short it shrinks, to
  12px at least (16px for the recent card's head), before it is cut, so a name within the game's
  limit (16 characters, a Chinese one counting two) never ends in …. The full-game card opens with
  the sharing player's block over the splash's fade, from the personal card's model of the same
  line: the result with K/D/A, the name (while shown, else the champion) · champion · level ·
  length, the ribbon, its reason and the quip, and the crest with the award and up to two feats; a
  line without a score lays it out without the ribbon, reason and quip, and its own row prints —
  for the score. Two parts follow under card eyebrows (a 6px accent diamond, 12px bold words, a
  hairline on): 本局表现, the personal card's six figures as tiles with their places, and 双方对比,
  the teams' band as own · label · enemy over a tug bar with the player's side in accent. Each team
  is then one card: a 26px head (side, 我方, result, bans) over five 38px rows; the player's row is
  tinted accent at 12% with a 3px mark inside the card's edge. Where a name does not fit at 12px
  beside its MVP or SVP chip, the chip leads the row's second line, before the title, and the name
  takes the whole first line. The six figures sit 8px apart, the place pill 4px inside a side, so an
  English label (Damage) prints whole beside 第1. A card never prints a #tag, a game
  id, a puuid or a note; the own name is a switch and other players' names a second one (full-game
  card only). Each time the dialog opens, both start from 战绩 › 更多 › 分享图: 显示我的名字 from
  默认显示我的名字 (on) on one's own history, and from 默认显示其他玩家名字 on someone else's, whose
  card is about another player; 显示其他玩家名字 from 默认显示其他玩家名字 (off). 分享这一局 opens on
  分享这一局默认卡片 (个人 unless set to 全场), on 个人 where a game has no full-game card (Arena); a
  switch in the dialog changes that share only. 分享所选 has a fourth card, 540 wide and 384 + 44 a
  game tall (824 for ten): the recent card's head, a summary of the picked games, then the games as
  one card of 44px rows in the full-game card's row style (a 3px mark in the result's colour, the
  28px champion, result and queue over the date and chips, K/D/A over KDA, the grade hexagon and the
  score, — without one); its 卡片 switch is 列表 · 汇总, 汇总
  being the recent card over the picked games. Where the client's own copy left awards unknown,
  no card counts or draws MVP and SVP, and an empty score is —. When WeChat or QQ runs, the footer
  offers 复制并切到微信 / 复制并切到 QQ: the image goes to the clipboard and the app's window to the
  front, to be pasted with Ctrl+V; winer never starts a program for it.
- **Post-game report (赛后战报).** A window of winer's own after a matchmade game of two teams
  (`app/src-tauri/src/postgame.rs`, its page `game/PostGameReport.tsx`, `index.html?postgame`),
  flush with the bottom right corner of the work area of the client's screen (the primary screen
  with no client window), with no margin: its right edge on the work area's, its bottom edge on the
  taskbar where that is at the bottom, sized for that screen's scale. The client's window picks the
  screen and nothing else; the report never narrows or rises for it. 372px wide, as the wide Toast,
  and as tall as its page measures itself; `surface` with a 1px `border-strong` edge, square and
  without a shadow, in the user's theme, hidden until it is drawn. Pressed and dragged by its title
  line (`data-tauri-drag-region="deep"`, with touch and pen too; ✕ stays a button), it moves, and
  stays where it is put for the rest of that report: a new height keeps its left and bottom edges
  and grows it upward. The next game's report starts at the corner again; nothing of where one was
  is kept. Top to bottom: a 28px title line (the 16px `Logo`, 赛后战报 as the 11px mono eyebrow, a
  24px ✕ IconButton at the right); a 24px result line (胜利 or 失败 at 14px semibold in `win` / `loss`, the short queue name in
  12px `fg-muted`, the length and both teams' kills, `36 : 16`, in 12px mono); the user's team
  alone, five 36px lines between hairlines: the 28px champion at radius 4, the game name in 13px
  `fg` cut to fit (the Riot ID its tooltip), the MVP or SVP chip of `marks.tsx`, K/D/A in 12px mono
  with the deaths in `loss`, and the score in 13px mono beside its 20px grade hexagon, coloured as
  on the scoreboard (the MVP's in `brand-text`, under 4.5 `fg-subtle`); the user's line is
  `accent-soft` with a 3px accent rail. Nothing of the other team shows, its award included. An 11px
  `fg-subtle` line says when the scores are the client's own copy. Then the 28px buttons: 复制图片
  (primary), 发到微信 and 发到 QQ while each runs, and 更多 (ghost) at the right, which opens
  分享这一局 on the game in the main window; under them one 11px line says how the card is made
  (个人卡片 · 显示我的名字, in `fg-subtle`, 战绩 › 更多 › 分享图 as its tooltip), and after a share what
  came of it (`ok-text`, `danger`, or `fg-muted` for an app to open by hand). The card is the share
  dialog's own (`useShareImage`), drawn as the report opens. The window never takes the focus as it
  shows and nothing in it autofocuses; a click gives it the keyboard, and Esc closes it then. It
  stays 自动收起's seconds (15 by default), held while the pointer is over it or its title row is moving it, and 5
  seconds at least once the pointer leaves. An image copied cuts what is left to 3 seconds, so it goes within 5
  seconds of the pointer leaving; it goes at once after 发到微信 or 发到 QQ when the app's window came
  to the front (otherwise it says where to paste and goes as after a copy), after 更多, and with the
  match found, champ select or a game, in which it never shows.
- **Ability card (能力评价).** A Panel of one player's newest games of one mode, the games of one
  role against winer's own sample of that role in the mode: on the Overview the signed-in player's, a
  full-width row after 近期对局 on the classic palettes, a compact radar with 模式与明细
  opening the full card on the nine new themes. On 战绩 the 能力 view shows the player being inspected. Its title says 近 N
  局 · the mode. The mode tabs are a small Segmented (匹配 · 快速模式 · 单双排 · 灵活组排 · 大乱斗 ·
  海克斯大乱斗), opening on the tab of the player's newest game; a tab reads its games when chosen.
  Under them the role chips, pill radios with the tab's count in 11px mono, the six roles in a
  neutral fill (no 全部): a tab opens on the role played most there, the chips' order between
  equals; a role without games is disabled unless it is the one drawn. The radar is an SVG of seven
  axes clockwise from the top, 击杀 生存 助攻 输出 防御 控制 金钱: rings at 25, 50, 75 and 100 in
  `border` (the outer `border-strong`), the sample's average as a dashed `fg-subtle` polygon at 10%
  under the player's `accent` one at 30% with a 2px stroke and dots; each label the axis' name in
  12px `fg-muted` over both places in 12px mono, the player's bold (`win` or `loss` five points or
  more from the average's, else `fg`; always `fg` on 防御 and 控制, which say how one plays, not
  how well) and `/ average` in `fg-subtle`, with a native tooltip of the figures behind them
  (输出 812/分 · 样本平均 784; 承伤占本方 31% · 样本平均 28%); the legend (我 or 他 · role · games,
  样本平均 · mode · role) under it, and a text alternative naming all seven. Beside it the table
  (输出, 承伤占本方 as a percentage, 控制时长（秒）, 助攻, 死亡, 金钱 under 每分钟), the player's figure
  in mono with ↑ `win` or ↓ `loss` past a twentieth of the average (never on 承伤占本方 and
  控制时长), the average in `fg-subtle`; and 伤害构成, an 8px bar of `damage-physical`,
  `damage-magic` and `damage-true` with the shares written out and the sample's under them. A
  footnote opens with 样本平均 · region · day · games, then says the sample is winer's own, never the
  whole server's, the scale, the drawing toward the average under fifty games and the five-game
  rule. One grid lays them out by the card's width: stacked below 600px; from 600px the table over
  the mix beside the radar, the footnote under a hairline across the card (`contain: inline-size`,
  so its line never widens the table's column and narrows the radar); from 880px three
  columns 48px apart (390px · the table · the rest), the third holding the mix over the footnote,
  which has no hairline there, so the card's right keeps no empty block. A tab loading shows a skeleton of
  the radar and the table, the last card faded while another role of the same tab is read; a
  failure is an ErrorNote with 重试, the tab's chips and count staying; no counted game of the mode,
  no role to read, fewer than five of the role, no sample for the mode and a region without a
  match-history server (no 重试) each say so in an EmptyState. The card waits for the catalog and
  reads again when it comes again.
- **Player header.** One 64px strip on 战绩: the profile, both ranks, then recent form under a
  label that says what it counts (近 18 场 · 所有模式, in the ranks' 11px `fg-subtle`) with a Hint
  giving the rule: the games looked at, the modes counted, the remakes and the games passed over.
  Then 近期战力: the tier Badge and title chip of champ select and the quip as a `fg-subtle` line,
  with a Hint saying how one player's tier is read. At the right end the search field from 1200px
  of content width (a 查询 button with a popover below that); on someone else's history the mark
  and 我的战绩 before it, and an arrow back to the game they were opened from at the left end. A
  summary of form anywhere (the overview's 近期状态, a team board's 近 N 场) names the same scope,
  as a label or a tooltip; ranked wins and losses say they are the queue's.
- **Team board.** Champ select and the running game show the teams in a Panel (对局分析), laid out
  as the user chooses: at the header's end, after the team switch, a small Segmented 看板布局 of
  单排 · 并排对比 (`pages/live/boardLayout.ts`). 单排, the default for everyone, upgrades
  included, shows one team at a time, the local player's first, behind a Segmented of the teams;
  并排对比 puts them side by side. The choice is a view preference kept on this PC as 战绩's 每页
  is (`localStorage` `winer.live.boardLayout`), not a setting: nothing in settings.json, nothing
  in the search. The layout is drawn only on a map of two sides with both teams known; with one
  team (no enemy seat yet, ARAM's champ select, a map without two sides such as Arena) there is
  nothing to choose. 并排对比 needs 720px of board width (`pages/live/Teams.tsx`,
  `SIDE_BY_SIDE`, measured: below it a card with the quick-phrase button wraps its champion line;
  once narrower, back to two columns only from 732px, past the main view's 10px scroll bar, which
  the taller two columns can bring and take away, so the board never flips between the two):
  narrower, it is disabled with 看板不够宽，放不下两列… as its tooltip, the board shows one team
  and 单排 reads as checked, the choice kept for when the board is wide again. Side by side the
  teams sit in two equal columns 12px apart, each under a 12px `fg-muted` heading with
  its side's dot: the user's team left, the enemy right; a spectator's blue left, red right. The
  columns share their rows (CSS subgrid), so the two seats on a row line up as a pair. The line
  after the eyebrow follows the layout (`live.boardHint` one team at a time, `live.boardPairHint`
  side by side); with no enemy seat yet, the user's team alone with its heading on the right.
  Under the scope line, in either layout, one 11.5px `fg-subtle` line says the order: 按上单、打野、中单、下路、辅助
  排列 where every seat of both teams has a lane, side by side with 同一行就是对位 after it (a row is then
  the lane matchup; one team at a time has no row to pair, `live.order.lanesSingle`), else 按客户端里的
  顺序 (champ select's cells, the game's list); after a change 按你调整后的顺序 with 恢复默认顺序 as
  a link button. Each seat leads with a 20px-wide `GripVertical` handle (14px, `fg-subtle`,
  `cursor-grab`), a button: held with the pointer, the seat follows it within its own column; from
  the keyboard Space picks it up (`aria-pressed`), ↑ ↓ move it, Space puts it down and Esc puts it
  back; Alt + ↑ ↓ moves it at once. The seat being moved is `raised` with a 2px `accent-text` ring;
  an `aria-live` line says where it went. The order is held in memory for that game id only (not
  saved): a page switch keeps it, a phase outside a game or another game id drops it. A quick
  phrase keeps the seat's place in the client's list.
  A row (one team at a time) per player: champion, name, tier and party badges, rank, recent win
  rate, KDA and streak on the left (a button that opens the player's history; a premade party's
  badge is led by its group's colour), the latest games on the right as 64px tiles: champion, K/D/A
  in mono, the mode's short name, tinted and underlined `win` / `loss` (a remake neutral), the
  queue, result and age as the tooltip. Six tiles show, eight to twelve where the row is wider
  (container queries). Side by side, each seat is a card (`SeatCard`, radius 10, 6px padding): the
  handle, a 36px champion, then the name with its badges and the tier (wrapping under the name where
  they do not fit beside it), the rank and form line and the champion's games and mastery; under
  them a 22px line of recent games as chips (an 18px champion and K/D/A in 10.5px mono on the
  result's tint and 2px underline, the mode in the tooltip), as many as fit (five at the default width with the sidebar open, three at 720px), the quip in the history button's tooltip. A hidden player (ranked champ select's
  enemies) shows the champion picked, 隐藏的玩家 and the lane as a neutral Badge where champ select
  gives one, no history and no games. The local player's row or card carries the accent's inset
  edge; the quick-phrase button stays on the user's team.
- **Lobby.** While the client shows the lobby, the live page lists the party as the team board's
  rows: profile icon, name, 你 / 房主 badges and the lanes asked for, rank and recent form, the
  form score in mono, and the latest games as tiles on the right. A row opens the member's history.
- **Friends.** The overview's 好友动态 (beside 动态, its body at most 232px and scrolling; two rows a
  line from 520px of the card, three from 960px) lists the friends in champ select or in a game, an inset row
  each: profile icon, name, mode · state, an eye where the game can be spectated and the elapsed
  time in mono, ticking by the second. Friends in one game or party carry their group's stripe and
  a neutral badge led by its colour, with the number. A row opens the friend's history. In the
  client, a friend in a game gets the same `mode · time` line under their name in Hextech gold,
  and a group the same stripe; the lobby's members get one line of form above their banner.
- **Champ select's lines in the client.** Each teammate's line under their name is a row of pills,
  14px high and 10.5px bold, at most 220px, every one a tint with its colour in the text (one
  shape, one recipe; 0.0.29's solid tier fills stood out over the splash art): the tier in its
  tone (best `rgba(227,189,102,.2)` / `#f1d58f`, good green, middle slate, weak amber, worst
  `rgba(240,115,106,.2)` / `#ff8f86`, the figures' own pairs, each text ≥ 6.5:1 over
  `#0a1017` and ≥ 5.2:1 over a lighter `#1e2328` row) with a 1px inset ring of the tone at 45%, which keeps it the tier beside the mastery's gold;
  Sakura and Jade Mist use dark text on their light strips for the same information, including the tier, side and party.
  Next come the recent win rate and KDA, or once a champion is on the seat its games and win rate
  (`本英雄 8场 63%`) and the mastery level (`熟练 32级`, gold). A win rate's pill is green or red past
  ±5 points of half. Under 5 games the pill has the count alone (`本英雄 1场`), neutral: one game
  reads 100% or 0%. The side (a tint of the map's blue or red, the colour lighter in the text) and
  the party (neutral, its group's square first) are pills of the same shape. Every chip sits 4px
  from the next with 4px padding, so the tier, `本英雄 21场 71%` and `熟练 32级` fit (217px); the
  number of chips is unchanged, since each says something the others do not. A mark (玩家标记) leads the line, before the tier; a note of text alone,
  the side and the party chips go between the first figure and the second: a full line loses its
  end to an ellipsis, never the mark, the tier or the first figure, and the card shows everything. Pointing anywhere on the teammate's row, the line included, shows the player's
  card at once (no system tooltip delay); the client's own controls in the row (its buttons, the
  trade and swap icons) keep their hover and their click, and show no card. On its way into the
  card the pointer may cross the next teammates' rows: a row crossed heading for the card shows its
  own card only once the pointer rests on it (150 ms) or turns away. The card is 300px, in
  the panels' frame beside the row, on its left where the right has no room. The pointer can enter a card to pin it without activating the player behind it. Its head is the champion's icon, the Riot ID (the tag in
  `fg-subtle`), the tier pill, title, note, side and party chips, and the rank and record with the
  form score in `fg-muted`; then up to four tiles on `inset` (label, a mono figure 18px, what it is
  of): the window's win rate, the label giving the count and the line under it the mode and the
  streak (`近44场胜率`, `大乱斗 · 2 连胜`); KDA; the champion's, which counts that window only and
  says so under it: the win rate from 5 games on (`63%`, `近44场大乱斗里 8 场 · 5胜3负`), else the
  count (`1场`, `近44场大乱斗里只玩了1场 · 0胜1负`) or `—` (`近44场大乱斗里没玩过`), the line breaking
  only between the window and the games; mastery. Then the quip and the note's text in
  `fg-muted` (a mark's line reads 你标记过： in `fg-subtle`, the mark's pill, the text); 点击查看完整战绩 at the foot when a click opens the history. The fallback panel's rows
  show the same card.
- **History in the client.** A click on a lobby member (their line or picture) or anywhere on a
  champ-select teammate's row but the client's own controls in it (a press that starts on one of
  those stays the client's; the row shows a pointer only where a click opens the history) opens a
  320px card beside them over the client page, in the plugin's panel
  frame: profile icon, Riot ID (the tag in `fg-muted`), the line's summary as chips (tier, title,
  rank, win rate, KDA, form score, streak), then the latest ten games as rows tinted `win-soft` /
  `loss-soft` with a 3px edge of the result's colour: champion, 胜 / 负 in that colour, queue, age
  and length, K / D / A, MVP and SVP as chips after the queue; 在 winer 中查看完整战绩 at the foot.
  One card at a time; it takes the focus and gives it back, and Esc, its ✕, a second click on the
  player, leaving the lobby or champ select, and the match-found dialog close it.
- **Runes panel in the client.** 264px at the client's bottom right in champ select, in the
  plugin's panel frame, top to bottom: 当前 (the page and spells on an inset strip, a tag saying
  whose they are); 我的方案 with its mode and lane in `fg-muted` and one row of the setup's keystone
  and styles (none in Hextech ARAM), spells, 出装 N 件 and 应用; 推荐 with its options; the setup's
  buttons; the status line. The first button reads 更新我的方案 once there is a setup, 保存为我的方案
  before, and turns gold while the client holds other runes or spells than the setup, once the
  champion is the player's (before lock-in the setup has not gone up yet); after a recommended page
  or pair of spells goes up, the status line asks whether to keep it, naming that button. Its title
  folds it. On 客户端增强, 每次选人自动展开 is an indented row under the panel's
  switch, disabled while that is off: on, each champ select starts unfolded; off, folded.
- **Sides.** On a map of two sides a team carries its side: the board's switch says 我方 · 红色方,
  a lone team a `side-blue` or `side-red` dot and its name. The callout's first line names the side
  (【蓝色方】) before the opening line. In the client the local player's line carries it as a pill
  tinted in the map's colours.
- **Modes.** Every automation rule is scoped to kinds of game (排位, 匹配, 极地大乱斗, 海克斯大乱斗,
  斗魂竞技场, 其他模式), and only to those it can act in at all: no picks or bans in the two ARAMs,
  a bench only there. Under each switch a row of pill toggles (`aria-pressed`, `accent-soft` when
  on) holds its modes; a section only some modes have names them in its eyebrow. 按模式查看 at the
  top of 自动化 shows the sections one mode has and says in a sentence what acts there. Ctrl K's
  正在生效 names each rule's modes beside its name.
- **Tiers.** A seat's tier is a Badge before its other badges, coloured by where the tier sits
  between best and worst (`tierTone` in `@winer/shared`): best → `accent`, good → `win`, middle →
  `neutral`, weak → `warning`, worst → `loss`; three tiers use best, middle and worst. The label is
  the user's word for the tier, led by the grade's letter in mono where the scheme grades (峡谷八档);
  the score is its tooltip. The tier's quip is a third, `fg-subtle` line of the player's cell. The
  plugin draws the tier at the start of each party row's line as a tinted pill in the same tones
  (see Champ select's lines in the client).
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
- **The Live page's settings.** Under the page's content (the board, or the idle page's empty state
  and build lookup), 16px below it, and outside the connection check, so they can be changed and
  jumped to with no client, folded under one bar, 对局页设置: a 40px button the page's width on
  `surface`, hairline, radius 10, 14px each side (the overview's summary's frame), a 14px
  ChevronRight in `fg-subtle` (turned 90° while open), 对局页设置 in 13px medium `fg`, then in 12px
  `fg-subtle` what it holds, 对局详情 · 赛后战报 · WeGame 生涯数据, cut where it does not fit;
  `aria-expanded` and `aria-controls`. Folded by default; open or folded is kept in memory for the
  run (`AppStore.liveSettingsOpen`): a page switch keeps it, a new run folds it, and nothing is
  saved. Open, the panels follow 12px apart: a 对局详情 Panel (its shortcut row, how it shows once one is
  set, and the rights note while winer is not elevated), a 赛后战报 Panel (its switch, on by default,
  and while it is on 自动收起 as a small Segmented of 10 / 15 / 30 / 60 秒) and a WeGame 生涯数据 Panel with a `warning` 实验性
  Badge (what it does; its risk as one 12px `warning` line, a 13px TriangleAlert, 风险说明 and a 12px
  ChevronDown, a button with `aria-expanded` that shows the whole risk under it, and that opens by
  itself while the switch asks to confirm; the switch that asks first, then the login's state
  as a lamp and a line with 登录 WeGame, 重新登录 or 退出登录). In champ select and the game the bar sits below
  the board, to be scrolled to; nothing of it covers the board.

### Player marks

玩家标记 (`pages/Marks.tsx`, `game/notes.tsx`; the plugin's `marks.ts`): the user's marks on other
players, a file on this PC, never in a chat line, a share card or the statistics.

- **Marks and colours.** Five, single choice, each with its glyph, plus a note of text alone:

  | Mark                    | Window                               | In the client                      | Glyph                               |
  | ----------------------- | ------------------------------------ | ---------------------------------- | ----------------------------------- |
  | 大神 Ace                | `ok` filled, `canvas` text, semibold | `#3fc58a`, text `#06150f`          | Crown                               |
  | 靠谱 Reliable           | `ok-soft`, `ok-text`                 | `rgba(127,208,127,.2)`, `#7fd07f`  | ThumbsUp                            |
  | 带不动 Can't carry      | `warning-soft`, `warning`            | `rgba(240,180,76,.22)`, `#f0b44c`  | TrendingDown                        |
  | 喷子 Toxic / 演员 Troll | `danger-soft`, `danger`              | `rgba(239,111,108,.22)`, `#ef6f6c` | MessageCircleWarning / VenetianMask |
  | 备注 (text alone)       | `inset`, `fg-muted`, hairline        | `#223142`, `#c8c1ae`               | StickyNote                          |

  The brand gold stays the MVP's and blue a side's: neither marks a player. In the window a mark is a
  20px chip (icon 11px, 11px text); in the client a 14px pill like the line's figures. A marked row
  has a 3px inset stripe in the mark's colour (the user's own row keeps the accent's); in the
  client's champ select a 3px stripe and a wash of the colour from 14% to clear (no `color-mix()`
  in Chromium 108), in winer's panels in the client 2px, as the user's gold row.

- **The editor.** A 380px popover from a 28px bookmark (BookmarkPlus while unmarked, Bookmark on
  `accent-soft` once marked; on the History strip and a scoreboard line the mark's chip itself):
  the eyebrow 标记 and the Riot ID, a Segmented of 无 and the five, a 2-line textarea, the privacy
  line in 11px `fg-subtle`, the `n/200` count, 删除 and 保存. Every place a player is shown has it:
  the History strip, each scoreboard line (after the name, shown on hover until the player is
  marked), each Live board seat (the card and the narrow row, a seat whose identity the client
  hides included) and each lobby member; never the user, never the match details panel.
- **The page.** Ctrl 8, two columns from 880px of content width (8 + 4), one below. The left a
  Panel 我标记过的玩家 · 共 N 人 with, at its right, the order (最近更新 / 名字), a 190px search,
  添加 (accent) and 更多 (导出全部（JSON）, 导入…, a hairline, 清空全部… in `danger`); a row of
  26px pills (全部, the five with their chips, 只有备注), each with its count in mono, counting what
  the search leaves; 42px rows (name and mono tag, the chip, the note in `fg-muted` cut with its
  full text on hover, the day in mono, edit and delete shown on hover or focus); the footnote and
  the Pager, 50 a page. Warnings (full, file set aside, unreadable) are `warning-soft` lines above
  the pills. 清空全部 is a Dialog with the counts, 取消, 先导出 (outline) and 清空 (danger); 添加 a
  Dialog with the Riot ID field, the player found and the editor. The right column is the
  feature's settings, its only place (0.0.28's rule): 进对局时提醒, 提醒哪些标记 (pills), 对面的玩家也
  提醒, 在客户端里高亮和提醒 and a 相关 line to 客户端增强 › 选人阶段队友面板; the two under the alert
  dim to 50% while it is off. No mark chosen is the alert's own setup: 一个标记都没选，不会提醒 under
  both rows in the muted line, counted nowhere. 客户端增强 off, or both its panels off, is in the
  way of 在客户端里高亮和提醒: the `warning` line under it.
- **The alert.** A toast away from the Live page (the count, 查看, the source 玩家标记 › 提醒); on
  the Live page a line over champ select and the game: a 3px `info` stripe, Bookmark in `info`,
  the count in 13px medium, then each player's place in mono `fg-subtle` (`2 楼`, `对面 1 楼`), name,
  chip and the note cut at 210px; 管理 › and a ✕ that hides it for the match. The match details
  panel ends its head with 你标记过：队友 2 · 对面 1 in `fg-muted`, and stripes those rows. The words
  only repeat what the user wrote: no 建议, no 小心, no leave button.
- **In the client.** Champ select only, the user's own team only (the Tencent plugin rules): the
  stripe on the party row, the mark as the line's first pill, 你标记过： in the card, and a panel at
  the top right (top 76, right 12, the team panel's place, which takes the rows in when the party
  rows are missing) headed winer · 本局有你标记过的队友 with ▾ and ✕, a row each (`2楼`, the name,
  the pill, the note cut). The lobby's line above a banner starts with the pill; its panel's rows
  carry the pill and the stripe. With 在客户端里高亮和提醒 off the client draws no mark and no note.

### Overview

- **The summary.** The overview grid's first row, after the connection banner and the welcome card and
  before 召唤师, connected or not: one 40px button the grid's width on `surface`, hairline, radius
  10, 14px each side. A 6px lamp, then in 13px N 项生效 and, after a `fg-subtle` dot, in `warning`
  with a 13px triangle M 项需处理; at the right end 查看 › in 12px `fg-subtle`, `accent-text` on
  hover. It holds no switch. N is what is on and not blocked (`working`), M what something else
  keeps from working (`needingAttention`, a refused shortcut included; a feature's own unfinished
  setup is neither), so a feature counts once at most, and the shortcuts and
  what reaches the network count in neither. The lamp is `ok`; `warn` while M is above 0; the `idle`
  ring without a client while N is above 0, whose words are N 项已打开，连上客户端后生效; `off` with nothing on, whose words
  are 没有在生效的自动化和增强功能 and whose end says 去自动化 ›. A click opens the search on 需要处理's
  first line (on 正在生效's with nothing to fix), or with nothing on goes to 自动化. The loader's state
  is read once for every reader and again when the shell has set it up on a connection.
- **The nine new themes.** When connected, the summary shares a toolbar with the game shortcut.
  The player card, form, recent games, most played and compact radar come first. Aurora places the
  player card beside them and Ember uses a top navigation bar in wide windows. Below this group,
  动态 and 好友动态 follow the same 5 to 7 split and scrolling limits as on the classic palettes.
  The full ability dialog and 战绩 share the responsive chart, table, damage mix and sample note.
  From 1240px of overview content the artwork, charts and match rows gain space according to the available height. From 1824px the player card occupies its own column. Wide match rows show the champion, damage and CS beside items from 820px, adding kill participation from 920px. Both idle feeds share a compact row. An unranked queue uses a neutral shield and its label.
- **The classic grid.** Connected: the summary, 召唤师 (5 of 12 columns) | 近期状态 (7), then on the same
  lines 动态 (5) | 好友动态 (7), then 近期对局 and the ability card the grid's width; one column below
  900px of content. 0.0.27's two columns without its switches (each feature's settings live on its
  page), so 近期对局 starts on the first screen (644px down in the demo at 1280 × 800 with the
  sidebar open and the champ-select banner, 0.0.27's 620px; 0.0.29 had it at about 1430px). Without a client: the summary, 动态 the grid's width, the searching note.
- **动态.** Beside 好友动态, its body at most 232px
  and scrolling. Each line: the 11px mono time (56px), the notice's words (12.5px, `danger` for a
  failure), and under them its source as an 11.5px `fg-subtle` path with a chevron, `accent-text`
  on hover; a failure a setting would have prevented says 去设置 / 去添加 / 去打开 / 去查看 · its path in
  `accent-text` semibold instead, or offers 以管理员身份重启. A failure of timing names its source
  only. A failed automation names itself: 自动换心愿英雄没有成功：{the core's message}. 本次运行最近 30 条 at
  the right of the header.
- **The status bar.** The connection and the phase, then at the right, from xl, Ctrl K 搜索设置 · and
  the page shortcuts, which give way with an ellipsis. It counts nothing: the summary is the
  window's one count of what is in effect and what needs attention (0.0.29's second readout here
  said the same number twice on the overview), and the title bar's search icon opens the search
  from every page.

### Onboarding

The interruptions winer allows itself, the new-features introduction, the GitHub Star invitation and
the WeChat card, share one schedule (`shell/prompts.ts`): at most one shows by itself in a run, in
that order, only while the window is in front with no other dialog open and no field being typed in,
and only while the client is idle, in a lobby or at the end of a game (the Star's dialog and the
WeChat card idle alone, a minute after the start). From the queue on
(ready check, champ select, the game, a reconnect) an open one closes and counts as shown. The
record is the core's `onboarding.json` (`crates/core/src/onboarding.rs`); nothing goes on the network.

- **新功能介绍.** A large Dialog titled `winer 0.0.29 新功能` (or 自 0.0.25 以来的新功能 over skipped
  versions, at most three, newest first), the page as `1 / 7` in 11px mono before the ✕. A 220px rail
  on the left: per version an eyebrow (the version, and 本次更新 for the running one or the release's
  date), then one 36px entry a page (30px over several versions): the highlight's Lucide glyph, its
  short name, a `warning` 实验 Badge where experimental, a `fg-subtle` ✓ on pages turned away from in
  this opening (never stored; it takes the Badge's place), and 其他改进 with its count last; 更早的版本见「完整更新说明」 at the foot where
  older versions may have features. The page: the picture (552 × 311, a 2× WebP, radius 10, hairline,
  on `inset`), the title in 16px semibold with a Badge (accent 新功能, warning 实验, neutral with the
  version for an older version's page), the sentence in 13px `fg-muted`, then 去看看 → (accent, small)
  and where it goes in 12px `fg-subtle` (`对局 › 对局详情 › 对局详情快捷键`). 其他改进 lists up to three under an
  eyebrow, each a glyph, a 14px title, a sentence and an outline 去看看 → where it has a place. The
  footer: 完整更新说明 (ghost, opens the release page) and `以后可在 设置 › 关于 › 新功能介绍 再看` on the
  left, 上一个 (outline) and 下一个 (primary, the first focus; 完成 on the last page) on the right; ← →
  turn the pages. ✕, Esc, the scrim and 完成 close it; 去看看 closes it and opens the page or the
  settings section. Content is per version in `whats-new/releases.ts`, 3–6 highlights and up to three
  improvements, both languages, pictures at most 60 KB and 300 KB a version (a test checks).
- **The jump's light.** The target (`data-spot`, or a setting's `data-setting`) scrolls to the
  centre and wears a 2px `accent-text` ring over `accent-soft`, radius 10, for 1.5 s (2.4 s for a
  setting's row, its control taking the focus), then fades in 200ms; a settings row grows 12px each
  side into its own padding so its words keep their place, and loses its hairline while lit. Reduced
  motion: no smooth scroll, no fade. A target not drawn (the overview's ability card without a client)
  leaves the page as it opens.
- **还有 N 项新功能.** Left unfinished, the automatic introduction leaves a 28px note in the title bar
  before the update badge: `accent-soft`, radius 6, a 14px Sparkles and the count in 12px
  `accent-text`, a 20px ✕. It resumes after the page left (on it when champ select cut it short), hides
  outside the quiet phases, and lasts the run.
- **Star toast.** 第一次成功使用 and 分享战报后 are a wide Toast (372px): a 32px GitHub tile (`inset`,
  hairline, radius 6, the mark at 18px in `fg`), a 13px title, the sentence in `fg-muted`, then 去 GitHub
  Star (accent, a filled 13px star) and 以后再说 (ghost); no 不再提示 (the owner's choice: the caps,
  two prompts at most in a version and fourteen days apart, end the asking). It stays 20 s, held while pointed at, and never takes the focus; ✕ is 以后再说.
- **Star dialog.** 用了一段时间 is an xs `bare` Dialog, centred, 28px padding: the 52px GitHub tile
  (radius 10), winer 用得还顺手吗？ in 16px semibold, `这 9 天里，winer 陪你打了 23 局` in 12.5px
  `fg-muted` (the counts in mono), the body in 13px, a full-width 40px pill 前往 GitHub Star in `accent`
  (14px semibold, a filled star; the accent, never the brand gold), 以后再说 (the first focus, so Enter
  opens nothing) as a 28px quiet button, and under a hairline the 11.5px `fg-subtle` foot
  naming the address, the login a Star needs, and that not starring changes nothing.
- **公众号提示.** An sm Dialog titled 关注 winer 的公众号, idle alone (no client or idle, never a lobby
  or a game's end) a minute after the start, once winer was connected to the client on 3 days; once
  a version, 14 days apart, 3 days from any Star prompt in either direction (`onboarding.json`'s
  `wechat`, recorded the moment it shows), and never again after 已关注. The body, 18px apart: the
  QR code on white whatever the theme (radius 6, hairline, 6px padding; the bundled 258px image
  drawn at 129px, 3px a module, `image-rendering: pixelated`), then what the account posts and the
  suggestion to scan the code in 13px `fg`, that its name can be searched in WeChat too (how to scan,
  while the copy names no account) in 12px `fg-muted`, and 关注与否不影响 winer 的任何功能 in 12px
  `fg-muted` after a 13px `fg-subtle` Info glyph. The footer: 以后再说 (outline, the first focus, so
  Enter records nothing) and 已关注 (accent), the user's own word, which a toast thanks with where the
  code stays. ✕, Esc and the scrim are 以后再说; there is no 不再提示. The copy names no account until
  `WECHAT_NAME` holds one, offers nothing for following and locks nothing behind it (WeChat's
  运营规范 3.3.2; a test reads both languages). The image is bundled: nothing is fetched to show it.
- **GitHub mark.** Octicons' `mark-github`, solid in `currentColor`, as GitHub's logo guidelines allow
  for a link to a project on GitHub: never reshaped, never in winer's own colours, only on the Star's
  buttons and tiles.
- **开始使用.** A new install's Panel at the top of the Overview, under the connection banner: eyebrow
  开始使用 · 三步用上 winer, at the right 完整说明 ↗ (ghost, the quick start) and a ✕. Three `inset` cards
  (radius 10, 14px padding, one column below 720px of page width): `01` in 11px mono `accent-text`
  with the step's glyph, the 14px title, a 12.5px `fg-muted` sentence, then the step's state (a lamp
  and the connection's word) or an outline button to its page. A `fg-subtle` line under them says it
  goes after the first game; it does, and with its ✕, for good.

Icons: one family, Lucide (24-unit grid, stroke 2), rendered at 14 / 16 / 20.

## Copy

zh-CN is the source language; en follows key-for-key (a compile-time check). Labels are short and
specific (自动接受对局, not 开启功能). Empty and error states say what to do next. Numbers carry their
unit in `fg-subtle` (`56 LP`, `1,240 ms`). A setting's help is one line at the window's default
width (about 70 Chinese characters, 150 English ones): what it does and its default. What else there is goes word
for word into `<key>More` behind the question mark beside the row's label (`MoreHint`, named
「{label}：详细说明」, titled by the label; at the end of the line for a panel's lead, `LeadLine`),
which the search reads as it reads the help. A safety fact stays in the line itself: that winer
types into the game with synthesized key presses and what it types, the rights a game needs.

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
  自动化 › 配装推荐; both can lag a patch, and some augment values arrive as `?`.
