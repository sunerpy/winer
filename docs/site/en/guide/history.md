# Match history and feats

## Whose history

The **History** page opens on your own games. Type `name#tag` (for example `Light in the Dark#10003`)
in the search box at the right end of the profile strip to look up anyone; in a narrow window the
box is behind a **Search** button. Choosing a name in the game analysis or on a scoreboard opens
that player's history too; opened from a scoreboard, the strip gains a back arrow at its left end,
which returns to that game in the history you came from. A new lookup needs the active client's
sign-in credentials, and the login token is never written to disk. Without the client, the history
saved on this PC can still be searched, paged and opened (see [Offline](#offline) below).

A `name#tag` is unique across every region, so there is no region to choose: winer looks on the
region you are signed in to first and, when the player is not there, on every other Tencent region
at once (Ionia, Black Rose, Baron and the rest), then opens the player where it found them, without
signing out of the client. When the account plays on several regions, the one with the highest
level opens and **Also on:** beside the name lists the others, one press each; for a player found on
your own region winer asks the other regions afterwards. Pages, games and other players keep the
region shown; **My games** goes back to you. A name without its `#tag` is looked for on your region
only. Every lookup uses the client's current sign-in, so it is not a signed-out search.

Profiles and games from another region come from that region's match-history server; ranks are not
available across regions and say so rather than showing as unranked. "No summoner by that Riot ID on
any Tencent region" means checking the full `name#tag`.

## The player

The profile strip at the top of the page is the player: their icon, name and level, their solo/duo
and flex ranks, their recent form, and the tier that form earns.

- **Recent form** reads "Last 18 · all modes": the newest 50 of the recent games the client lists,
  every mode, not only ranked. Custom games and games against the computer (the tutorial included)
  are left out and take no place among the 50; remakes show as grey ticks and count toward no win,
  KDA or streak. The question mark beside it says how it went this time: how many games the client
  listed, how many of each mode were counted, how many custom and computer games were passed over.
- **Recent form's tier** is the tier, roast title and quip champ select shows. With one player
  alone there is no team to rank against, so the tier is read from fixed bands; the question mark
  shows how, and [How rating works](/en/rating#one-player-alone) has the rule.

The overview's Recent form reads the same numbers and says "Last N · all modes" as well; the wins
and losses on its rank cards are ranked games, not recent form.

### Player marks

On someone else's history, a **Mark** button sits at the right end of the profile strip: a bookmark
until you mark them, then the mark's own badge. Open it, choose a mark (Ace, Reliable, Can't carry,
Toxic, Troll, or **None**) and write a line of up to 200 characters, then **Save**. Each line of the
scoreboard marks the same way. From then on their name carries the mark in champ select, in the game
and in the lobby, with the note on hover, and the in-client teammate stats show it too. Marks stay
on this PC, follow the other player across your accounts and never go into a callout or a share
card. The sidebar's [Player marks](/en/guide/settings#player-marks) page lists, searches, exports,
imports and deletes them all, and sets the alert when they join your match.

## The list and the selected game

Under the profile strip is a row of filters, and under that the list of games on the left and the
selected game on the right, each scrolling on its own. A narrow window has one column: choosing a
game puts it in the list's place, and **Back to the list** above it, or `Esc`, returns to the list
where you left it.

<ScreenFigure src="/screens/history.webp" width="1920" height="1035" alt="The History page: the paged game list on the left, and on the right the selected Hextech ARAM game, an MVP as Caitlyn, with This game, both sides compared and the scoreboard. Player names and the game ID are covered." caption="The game list on the left, the selected game on the right." />

One game in the list is always selected, the newest when the page opens. Choosing a game under the
overview's **Recent games** opens the History page with that game selected, on the page it is on;
with one column, the game itself opens. Beside the selected game, the list works from the keyboard: `↑` / `↓` select the
newer or older game and carry on into the next page at either end of one; `PageUp` / `PageDown`
turn pages; `Home` / `End` go to the page's first and last game. `Esc` in the selected game goes
back to the list.

The top of the list gives the page's range of games and the number the filters leave in all; while
games are still being read, it gives how many have been read. When something needs saying (a failed
read, a busy server, only the client's 20 games, new games), a line about it takes that place, with
a button where one helps, such as **Retry**, **Read more** or **Show**. On the right are three icon
buttons, named on hover: **Select games**, **Export the filtered games** and **Share recent form**.
The line under them sums up every game the filters leave, not only this page's: wins and losses,
win rate, KDA, and MVP and SVP awards; where there is no room, whole figures drop from the end, so
no number is ever cut. Hovering over the line says what it counts.

## Each game

Each game in the list takes two lines. The first holds the result (in Arena, the placing), then MVP
or SVP when the player earned one, then the mode, with the kills/deaths/assists on the right. The
second holds how long ago the game was (its date after a week), its length, the role played in it
(tank, mage and so on, read from the game's items; see [How rating works](/en/rating#the-role-of-a-line))
and its feats, with the game score and the grade's letter on the right, or the KDA for a game without
a score. The
champion's level sits in the bottom right corner of its picture. Hover over the time for when the
game started and its full length. With one column, each row also shows the summoner spells and
runes (augments in Hextech ARAM and Arena), and the items, CS and damage where there is room.

- **MVP / SVP**: the MVP is the best score on the winning side, marked in the gold of winer's logo
  whatever the theme and accent; the SVP is the best on the losing side, in grey. Scores show one
  decimal: of two players shown at the same score, the award goes to the one who scored higher. In the list it
  follows the result; for the selected game it sits on top of the grade crest in **This game**, and
  after the name on the scoreboard. The list, **This game**, the scoreboard and the share cards
  score a game from the same copy of it, so its scores, grades, MVP and SVP agree everywhere: a
  game the list read from the match-history server keeps that server's copy on its scoreboard,
  asked of the server again once the copy kept in memory has expired. Only when the server cannot
  send it then does the scoreboard fall back to the client's own record, which has neither the
  healing and shields on teammates, nor the kills set up by immobilizing a champion, nor the lanes:
  the first two are left out there (a tank's, a support's and a fighter's crowd control, a support's
  healing; see [How rating works](/en/rating)), and the lane is read from the lane quest items,
  which Swiftplay does not have, so there only a player with the support item plays support. Any
  role's score, and the MVP and SVP, may then differ from the list's.
- **Feats**: in the list, a game's feats take two places at most, as small marks (a multikill shows
  its number) that name the feat and its condition on hover; more go into "+N", which names them on
  hover. With one column the feats are written out, three at most.

| Feat                               | When                                                |
| ---------------------------------- | --------------------------------------------------- |
| Double, triple, quadra, penta kill | the game's best multikill                           |
| Legendary                          | eight kills or more without dying                   |
| First blood                        | took the game's first kill                          |
| Most kills, most assists           | the most kills or assists in the game               |
| Most healing                       | healed the most in the game, own healing included   |
| Most damage, most damage taken     | the most damage to champions, or taken, in the game |
| Most gold, most CS                 | the most gold, or minions and monsters, in the game |
| Most towers                        | destroyed the most towers in the game               |
| AFK                                | the game marked the player away: left or idled      |

Multikills change colour as they climb, and a penta kill and Legendary carry a ring; the game's
leads use the scoreboard's amber; AFK is red. The full rules are in
[How rating works](/en/rating#feats).

## Filters and export

The filter bar, from left to right:

- **All**, **Ranked**, **Normal**, **ARAM**, **Other**: by mode. Ranked is solo/duo and flex, ARAM
  covers both ARAM and Hextech ARAM, and Arena and every other mode count as Other.
- **Victory**, **Defeat**: won or lost games only; a remake is neither.
- **MVP**, **SVP**: games where the player was MVP or SVP; with both on, either will do.
- **Champion**: the champions played in the games the other filters leave, the most played first,
  with games and win rate, and a search. Once one is chosen the button shows that champion, and the
  ✕ beside it clears the choice.
- **More**: **Time** (**All**, **Today**, **Last 7 days**), **Highlights · any of them** (penta,
  quadra and triple kills, Legendary and first blood; a triple kill means the game's best was a
  triple), **Hide custom games** under **Display**, and the three [share image](#names) defaults.
  The number on the button counts the time and highlights chosen; in a wide enough window they also
  show in the bar, each with a ✕ to remove it.
- **Clear filters**: shows while anything is filtered and removes it all at once, leaving
  **Hide custom games** and the share image defaults as they are.

Hover over a choice for how many games it would leave; highlights show that count beside them. A
mode, result, MVP, SVP or highlight that would leave no game cannot be chosen. The filters apply to
the games read so far, so the counts change as older games come in. When the filters leave
nothing, the list suggests which condition to remove and how many games that would bring back.

**Hide custom games** is on by default: custom games (the practice tool included) stay out of the
list and out of the overview's recent games, and the switch says how many it hid. Off, they show
like any other game; the choice is remembered. Either way they never count toward recent form.

When the history falls back to the client's own 20 games (see
[Pages and reading](#pages-and-reading)), those games have no score and no MVP or SVP record, so
**MVP** and **SVP** cannot be chosen; a selected game's scoreboard is still complete.

**Games / Champions / Abilities** at the right end of the filter bar switches the view. **Champions** waits for
the complete available history, then sums it by champion: games, win rate, KDA, average score, MVP
and SVP awards and the last game, the most played first, remakes left out. It counts by the mode
and time above only, and follows **Hide custom games**; the other filters are off meanwhile. Choose
a champion to go back to the list with that champion's games only.

**Abilities** shows the player's ability card, the same as the Overview's: each of the tabs
**Normal**, **Swiftplay**, **Solo/Duo**, **Flex**, **ARAM** and **Hextech ARAM** reads that mode's
newest 50 games from the match-history server, and the card opens on the tab of the newest game and
the role played most there. Each role chip shows that role's games, and a role is drawn from five.
The seven axes are kills, survival, assists, damage, defence, CC (seconds of crowd control on enemies) and gold: the solid line is
the player, the dashed one the sample average of winer's own sample of the same mode and role, and
hovering an axis' name shows the figures ("Damage 812/min · sample average 784"); beside the chart
are the figures and the damage mix, and under it which shard, day and games the sample is. The
filters above do not narrow it; **Refresh** reads it again. Only Tencent shards whose
match-history server can be read have it; elsewhere the card says the region has no such server. The rules are in
[How rating works](/en/rating#the-ability-card).

**Export the filtered games** offers **Export CSV** and **Export JSON**, which save every game the
filters leave into your Downloads folder and show the file in Explorer: one game a row, the
player's own line only (start time, mode, champion, result, kills/deaths/assists, score, CS,
length, game ID, MVP or SVP, and the game grade). Export waits until the whole history is read;
with a time filter, until the games read reach back before its start. The CSV opens in Excel
without garbled characters; when the name is taken, the new file gets (2), (3) and so on instead
of replacing it.

## Pages and reading

Under the list are the page buttons: **First**, **Previous page**, the page and the page count,
**Next page** and **Last**. Click the page number to type a page and go straight to it; while older
games are still being read, the count ends in "…" and **Last** waits. With one column they become
**First**, the page numbers, **Last**, and a page field with **Go**.

**Per page** offers **Auto** or 10, 15, 25 or 50 games; it starts on **Auto**, and the choice is
remembered. **Auto** fits as many whole rows as the list's height holds and works it out again when
the window or the font size changes; with one column the choice is 10, 15, 25 or 50, and a page
set to **Auto** shows 10.

The first page appears at once while winer reads every recently available record in the
background, 50 games at a time; once complete, the top of the list shows the total. The Tencent
client's own history API returns the latest 20 games only. winer asks the region's match-history
server instead, with the client's own sign-in, so it pages through the whole history; when that
server cannot be reached it falls back to the client's 20 games and says so at the top of the list.

When the server is busy (on Tencent's shards mostly from 21:00 to 23:00 Beijing time), whole pages
time out while single games mostly still come. winer then asks for the games one by one, up to ten
at once, so the list fills more slowly, and it stops once the games read (whatever the filters
leave of them) fill the page in view, so it does not compete with champ select's reads for the same
server. The top of the list then says "Match-history server busy", and **Read more** reads one more
batch; turning to later pages reads on as well, and the **Champions** view reads them all. When not
even one game comes, the page says that Tencent's match-history server is busy; press **Retry** in a
while.

**Refresh** at the right end of the profile strip reads the player's newest games, ranks and recent
form again, its icon turning meanwhile; when there is nothing new it says "Up to date: no new
games". Without the client it cannot refresh. When new games come in, the top of the list says
"New games: N", and **Show** selects the newest; a new game has a small dot before its time until
you have selected it. When a game ends and the client shows the post-game screen, an open History
page reads the newest games by itself too.

Histories seen a moment ago stay in memory for this app run: going back to a player shows their
profile and games at once, with the filters and the selected game as you left them, while winer
checks for new games in the background, and a game opened before opens without being read again.
The newest page is kept for a minute and a half at most, and after one of your games ends it is
read again when next shown.

### History cache

By default winer saves the history it reads on this PC (the **history cache**): your own, the
players you viewed, and the players whose history champ select, the game or the lobby read. A
finished game never changes, so a game saved is never read from the match-history server again;
opening a player again draws the list from this PC at once and checks only the newest 10 games with
the server, putting any new ones on top. When the server is too busy for the newest games (the
evening peak), the list's head says **Newest games not read · Retry** over the games saved here,
and **As of** at the right end of the profile strip gives the time of the last check that worked.
Scores, MVP, recent form and recent strength are not saved: they are worked out from the games each
time.

### Offline

Without the client (winer started with Windows before the client, say), the **History** page shows
the account last connected: your own history, the players viewed and those met in games can be
paged, filtered and opened to their full scoreboard, with **Offline · as of** and the time at the
right end of the profile strip. For a player saved only in part, the list's head says "Only the
newest N games are saved on this PC". The search finds only players saved here (by exact
`name#tag`), and its popover lists the most recently viewed with where they came from and how many
games are saved. Refreshing and the **Ability** view need the client; offline, champion and item
icons are not shown. Another account's history is never shown.

The history cache's limit, switch and clearing are in **Settings › About › Storage**; see
[Settings](/en/guide/settings).

## The selected game

The selected game opens with its result and mode, over a line with its start time, length, patch
and game ID; click the game ID to copy it. The up and down arrows at the top right move to the
newer or older game, and **Share** opens the [share dialog](#share-cards). Below come **This game**,
**Both sides** and the scoreboard.

### This game

**This game** is the verdict on the player whose history you are viewing, in the same words as the
personal share card:

- The champion, its level and the kills/deaths/assists (the deaths in red), with the KDA under them.
- The grade crest: the game grade's letter over the score, with MVP or SVP on its top.
- The title: with roast titles turned on in **Settings › Rating** and one earned in this game, the
  roast title (with a flame), followed by what earned it; otherwise the grade's name among the Rift
  grades (an A is "Rift Civil Servant"), followed by the figures in which the player alone is among
  the game's top three (for example "1st in damage, kills"), or, with none, the grade's score band.
- The quip: the Rift grades' line for the grade, in quotation marks; under a roast title, the
  grade's name comes before it.
- The game's feats, three at most, the rest behind "+N".
- Six figures: on Summoner's Rift **Damage**, **Taken**, **Gold**, **KP**, **CS** and **Vision**; in
  other modes **Healing** and **Assists** take the last two places. Each gives the player's place in
  the game, in amber when they alone are first; damage adds its share of the team's, CS the CS per
  minute; the bar under each compares it with the game's highest.
- In modes with augments, every augment and its name along the bottom.

A remake counts no score, MVP or feats: **This game** then shows only the champion and the
kills/deaths/assists, with that line beside them, and no figures.

### Both sides

This part shows only on a map with two sides. Each column is one total: **Kills**, **Gold** and
**Towers**, then **Dragons** and **Barons** when either side took one. The player's side (**Us**) is
on the left and the other (**Them**) on the right, the larger figure in bold; the bar under each
total splits by the two sides' shares, the player's side from the left in the accent, with a tick
in the middle marking half.

### Scoreboard

Under **Both sides** is the scoreboard, one table per team, the player's team first. Over each
table are the side, blue or red (the player's team also marked **Us**), the result and the team's
kills and gold, with its **Bans** on the right in grey. Modes without two sides, such as Arena,
name no side; each squad's head adds its towers, and dragons and barons when the game had any.

- **Player**: the champion and both summoner spells, then the name, with its `#tag` after it where
  there is room (hover for the full name and tag), and MVP or SVP after the name. The second line
  holds the role played in the game, the game's roast title (with a flame; hover for what earned it)
  and the feat marks; in modes with augments, it holds the role, the augments and the title instead,
  and the feat marks move up after the name. Choose another player's name to open their history.
- **KDA**: kills/deaths/assists, with the KDA under them.
- **Score** (0–10): the hexagon on its left is the game grade (S+ to F), with the grade's name on
  hover. The MVP's score is in winer's gold, or on the amber ground when it is also the game's best,
  and a score under 4.5 is fainter.
- **Damage**: the figure and its share of the team's, with a bar against the game's highest.
- **Taken**, **Healing**, **KP**, **Gold** and **CS**, then **Items**: the six items and the
  trinket in one row. In a narrow window, taken, healing and gold are the first columns to fold
  away.
- **Healing** is the player's healing done, the same figure the client shows, their own healing
  (life steal, healing abilities and the like) included, shields not. The small figure with a shield
  icon under it is the healing and shields they gave teammates together, so it can be larger than
  the healing above it; the pointer over it shows each part. Only the match-history server's data
  has it, so from the client's own records it does not show. The score counts it for supports only, against
  what the champion usually gives as a support: more raises the score, less lowers it.
- The game's most damage, most damage taken, most healing, most gold, fewest deaths and best score
  sit on an amber ground that says on hover what it is; when everyone has the same, nothing is
  picked out.
- The row of the player whose history you are viewing has the accent's tint and an accent bar on
  its left.

Scores, grades and titles are explained in [How rating works](/en/rating). Roast titles can be
turned off in **Settings › Rating**.

## Select games

With **Select games** at the top of the list on, each game has a box before it: click a game or
press `Space` to select it, again to deselect it, and `Esc` to stop. A bar between the list and the
page buttons shows **N selected**, **Select page**, **Clear** and **Share**. Up to 10 games can be
selected; they stay selected across pages, a filter change deselects the games it hides, and a
remake cannot be selected. Stopping deselects them all.

## Share cards

Sharing starts from three places and opens the same dialog: the image itself on the left, the
options and the card's text on the right.

- **Share** on the selected game (Share this game): the **Personal** or the **Full game** card. It
  waits until the game's scoreboard is read; Arena has the personal card only, and a remake cannot
  be shared.
- **Share recent form** at the top of the list: the games the current filters leave, on one
  **Recent games** card. Like export, it waits until the whole history is read.
- **Share** in the bar of **Select games** (Share picked games): **List** gives each selected game a
  row, **Summary** puts them on one **Recent games** card.

The [post-game report](/en/guide/live#post-game-report) shown after each game shares the same card
of the game, its card and names from the defaults under [Names](#names); its **More** opens this
dialog here, the game selected, even before the list has read the game.

### What each card shows

<ScreenFigure src="/screens/share.webp" width="1080" height="900" alt="The top half of a saved full-game card, with the mode, time and version over the champion art, the result and kills/deaths/assists, the MVP grade crest, the title and its reason, the quip, two feats, the six figures of Performance with their places, and Both sides. The two teams' scoreboard below is left out." caption="The top half of a full-game card." />

- **Personal**: the champion's art at the top, with the mode, the start time and the patch; then
  the result, the champion, its level, the game's length and both sides' kills; the grade crest
  (MVP or SVP on top), the title and what earned it, the quip; the kills/deaths/assists, KDA and
  damage share; the six figures with their places in the game; the summoner spells, runes (or
  augments) and items; and two feats at most. The title, its reason and the quip are the ones
  **This game** shows.
- **Full game**: first the sharing player's own block, as the personal card has it: the result and
  the kills/deaths/assists, the name or the champion, the level and the length, the title, its
  reason, the quip, the grade crest and two feats at most; then **Performance**, the six figures
  with their places, and **Both sides** (kills, gold and towers, and dragons and barons when
  taken); last one table per team, a row per player: champion, name, MVP or SVP, the title or the
  grade's name, kills/deaths/assists and KDA, grade and score, damage and gold, with each team's
  bans over it.
- **Recent games**: the player's icon, level and ranks (none when viewing another region), and
  recent form's grade letter and score with its tier or title and quip, as the profile strip shows
  recent form, whatever the filters; when recent form cannot be read, the average score of these
  games instead. Then the filters' scope, for example
  "Ranked · Last 7 days · 27 games (remakes left out)", and these games' win rate, wins and losses,
  KDA and average score; a strip of the latest 50 results, marking the best game when it is among them; the
  current winning or losing streak; the MVP, SVP, penta kill, quadra kill and Legendary counts; the
  three most played champions; and the best game.
- **Picked games**: the selected games from newest to oldest, a row each: result, mode, date, MVP
  or SVP and feats, kills/deaths/assists and KDA, grade and score; over them the icon, the level,
  and these games' win rate, wins and losses, KDA, average score and MVP and SVP counts.

When the history falls back to the client's own 20 games, those games carry no MVP or SVP record,
so the **Recent games** and **Picked games** cards neither count nor draw MVP and SVP, and a game
without a score shows "—". An icon that did not load is drawn as its first letter, and missing
champion art is replaced by the champion's icon; a line under the preview says so.

### Copy, save and send to a chat

- **Copy image**: copies the image to the clipboard, ready to paste into QQ or WeChat.
- **Save image**: saves it into your Downloads folder and shows it in Explorer; when the name is
  taken, the new file gets another name instead of replacing it.
- **Copy text**: copies what **Text** on the right holds, the card in words.
- **Copy and switch to WeChat**, **Copy and switch to QQ**: shown only when WeChat or QQ is running
  as the dialog opens. A click copies the image, then brings the open WeChat or QQ window to the
  front (restoring it if minimized); press `Ctrl` + `V` in the chat window to send it. winer never
  starts either app; when one sits in the tray with no window to bring forward, a hint says to open
  it from the taskbar or the tray, then press `Ctrl` + `V`.

The image is a PNG 1080 pixels wide, made on this PC. Its colours do not follow the window's theme:
always Hextech's navy, with the accent you chose. Click the preview to switch between showing the
whole card and fitting it to the width.

### Names

Sharing a game, **Names** on the right has two switches; sharing recent form or picked games, only the first:

- **Show my name**: prints your game name on the card, without the `#tag`; off, the card leaves
  your name out, and your row on the full-game card shows the champion. Sharing from someone else's
  history, this switch covers that player's name and starts from
  **Show other players' names by default**.
- **Show other players' names**: the full-game card only; prints the game names of the others in
  the game, and off, their rows show the champion.

A card and its copied text never carry a `#tag`, a game ID, the account's internal ID or a note of
yours. Each time the share dialog opens, these two switches and the card start from
**History › More › Share images**, and changes in the dialog apply to that share only:

- **Show my name by default**: on by default. Cards of your own history carry your game name,
  never the `#tag`.
- **Show other players' names by default**: off by default. It covers the other players on the
  full-game card and, when you share someone else's history, that player's name too.
- **Default card for Share this game**: **Personal** or **Full game**, **Personal** by default.
  Arena has the personal card only.

Up to 0.0.27 they were in the settings dialog's **General**. With no history yet the page has no
toolbar, so they can be changed once there are games to see.
