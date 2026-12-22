# Tools and settings

## Tools

The actions on the **Tools** page act on the client directly:

- **Status**: online, away, mobile or invisible, the same as switching it in the client; invisible
  shows as offline to friends. Mobile shows friends a phone icon, but the Tencent client words the
  state 在线分组 ("online group"). A status the client set itself (in game, say) shows as the
  current one.
- **Say 手机在线 in my status message**: a switch that appears while mobile is chosen. With it on
  and no status message of your own, winer sets the message to 手机在线 ("on mobile"), which friends
  see in quotation marks in their friends list and on your hover card; another status takes it
  away, and a message you wrote yourself is left alone. With **Remember my status** on, it comes
  back with the status. Off by default.
- **Status message**: the line friends see under your name; the client puts it in quotation marks.
- **Remember my status**: the client sets you back to online when it starts and after each game.
  With this on, winer puts the status and message chosen here back within a minute of connecting to
  the client and of each game ending. It does so once per change; if the client undoes it three
  times in a row straight away, winer stops and says so in the activity feed. Off by default.
- **Restart the client UI**: restarts only the client's interface process; your sign-in and a
  running game are not affected. Useful when the client's interface hangs, or after a plugin update.

### Profile background

The current background is at the top. Below it are all skins of all champions, owned or not: search
by champion name, title, English name or skin name, filter by champion, or turn on **Owned only**.
Pick one and press **Set as background**. winer then reads the client's profile again. The client
may refuse a skin you do not own; if the background did not change, the page says so, and what the
client shows is what counts.

### Rewards

Lists the rewards the client holds for you: the rewards of event pass levels you reached, and
rewards of past events you never took, oldest first, each with what it gives and when it was granted.
**Claim all** takes every reward that needs no choice, then says how it went: how many were claimed,
which are still being granted, and which were not claimed and why.

- **Rewards that offer a choice**: winer never picks for you. Tick the ones you want as the hint
  beside the reward says, then press **Claim all**: they are claimed with the rest.
- **Claim automatically**: with it on, winer claims the rewards that need no choice when it connects
  to the client and after each game, and says so in the activity feed. A reward that offers a choice
  still waits for you here. Off by default.
- Nothing is claimed while queueing, in champ select or in a game: the client shows a toast for each
  reward, so winer claims only on the home screen, in the lobby and on the post-game screen.

### Icon and border

- **Use the default icon**: the icon new accounts start with, which every account owns.
- **Use the plain border**: the client cannot show your icon with no border at all, so this uses the
  plain border of levels 1 to 29.
- Each has an **Undo** that puts back the icon or border you had. It goes when you leave the Tools
  page; after that, change them back in the client itself. When the client does not take a change,
  the page says so.

### Challenge tokens, title and banner

The three challenge tokens on your profile, left to right: each can be any challenge you have
reached a level in, or empty. The title is one of those you have earned. The banner is the client's
default or one you own, and the banner of last season's rank when you had a ranked tier last
season. After **Apply** the page shows the tokens, title and banner the client actually took, and
says so when it did not take all of them.

### Rank disguise

With it on, friends see the rank you choose in the friends list and on your hover card: pick the
queue (solo/duo or flex), the tier and the division; Master and up have no divisions. Only the rank
friends see changes. Your real rank, matchmaking and your own profile in the client stay as they
are. When the client puts the rank back, winer changes it again; turning the switch off brings your
real rank back. Off by default.

### Game settings backup

**Back up** saves the client's general settings (interface, camera, sound, display and so on) and
key bindings as one backup. Ten are kept and the oldest goes first; winer never backs up on its
own. A backup restores the general settings, the key bindings or both, and the client saves them at
once. Restoring works only from the lobby or the home screen, never in champ select or a game.

To take a backup to another computer, use **Show in folder** to find its file, copy it over, and
choose it there with **Import**.

## Player marks

The last page of the sidebar's **Assistant** group (`Ctrl` `8`) keeps the marks you gave other
players. It opens without a client too: the marks stay on this PC.

### Marking a player

Wherever a player shows, you can mark them:

- History: on someone else's history, the **Mark** button at the right end of the profile strip.
- History's scoreboard: on each line a bookmark shows after the name while the pointer is on it; a
  player you marked has the mark's badge there instead, and a stripe in its colour at the line's start.
- Live: in champ select, in the game and after it, the bookmark at the end of every seat, the other
  team's included. A teammate whose name ranked champ select hides has one too.
- Live's lobby: the bookmark at the end of every member's row.

In the editor that opens, choose a mark, **Ace**, **Reliable**, **Can't carry**, **Toxic** or
**Troll**, or **None**; write a line of up to 200 characters, then **Save**. A note without a mark
is fine too: its badge reads **Note**. What earlier versions called "Weak" is now "Can't carry", the
marks you gave stay as they were. A player has one record, which follows them across your own
accounts. When a player you marked is met under a new name, the list takes the new one and never
shows the old. Colours: Ace solid green, Reliable a soft green, Can't carry amber, Toxic and Troll red.

### The list

- Search names or notes; filter by mark, each with how many players it has, following the search;
  **Note only** is the players with a note and no mark.
- Sort by **Recently updated** or by **Name**, 50 players a page.
- A name opens that player's history. With the pointer on a row, edit and delete show at its end:
  edit opens the editor in place; a delete can be undone from its toast.
- **Add**: write the whole name#tag and **Find**. With the client connected it finds players as the
  History page does, across regions too; without one, only the players this PC kept (looked up, or
  met in a game). A player you already marked opens their mark to edit.
- **More › Export all (JSON)**: writes a file to the Downloads folder and shows it in Explorer. The
  file names the players and holds their account IDs: keep it to yourself.
- **More › Import…**: pick an export, or another PC's `notes.json`. Each player's newer mark wins: a
  newer one replaces this PC's, an older one is skipped, and nothing on this PC is deleted. A file
  that is not winer's player marks is refused.
- **More › Clear all…**: asks first, with how many of each mark there are, and offers **Export
  first**. Cleared marks cannot be brought back.
- 5,000 players at most: once full, delete some to add new ones. When the marks file cannot be read,
  winer sets it aside as `notes.json.invalid`, the list starts empty, and the page says so.

### Alerts

The right column holds all of the feature's settings; the overview has no switch for it:

- **Alert me in a match**: when a player you marked joins your match, winer says so once. In champ
  select it looks at your own team, a teammate whose name ranked champ select hides included; once
  the game has loaded, at all ten. Away from the Live page, a toast at the window's bottom right
  whose **Show** opens the Live page; on the Live page, a line at its top lists their place, name,
  mark and note, and **×** hides it for that match. The activity feed records it, with a count
  only. The window is never brought to the front and never takes the focus. Each player is named
  once a match; a player you mark during the match is not. On by default.
- **Marks that alert**: all five by default. A note without a mark never alerts. With none chosen
  nothing alerts, and the row says so.
- **The enemies too**: once the game has loaded, the other team's marked players too, with their
  stripe and count in the match details panel. Only in winer's window and the match details; the
  client never shows anyone of the other team. Off by default.
- **Highlight and alert in the client**: in champ select, a stripe on a marked teammate's row with
  the mark as the first pill, and "You marked:" with your note in their card; winer's panel at
  champ select's top right lists the teammates you marked, folds or closes, and goes when champ
  select ends. In the lobby, the mark shows on the line above a member's banner and in the lobby
  panel. It needs **In-client** and its champ select team panel on (the lobby's form for the
  lobby). Off, the client shows no mark and no note at all, for a stream or a screenshot. On by
  default.

The alert only repeats the marks and notes you wrote: it gives no advice, and offers no way to leave
the lobby. Marks never go into a callout or a share card.

## Settings

Open them with `Ctrl` + `,` or **Settings** at the bottom of the sidebar. Each feature is set on its
own page (**Live game**, **History**, **Automation**, **Tools**, **In-client** and **Quick chat**);
the dialog keeps winer's own **Appearance**, **General** and **About**, and **Rating**, which sets
the tiers of several pages at once. **Settings on other pages**, at the bottom of the dialog's left
column, gives each page's count; a click closes the dialog and opens that page.

### Searching the settings

`Ctrl` + `K` anywhere in the window, the magnifier at the right of the title bar (**Search settings**), or the
search box at the top of the dialog's left column all open the same search. It covers every
setting on the pages and in the dialog, and a few one-off actions (restarting the client's
interface, clearing the cache, checking for updates, restarting as administrator and others,
tagged **Action**). Search by a setting's name, its section's name or a common word for it, such as
**tray**, **invisible**, **swap** or **spam**. Results are grouped by page, each with its full place
and its current value (on / off, a count, the shortcut or "Off"); `↑` `↓` select, and `Enter` or a
click goes to that row and highlights it for about 2.4 seconds, with the focus on its switch or
field, changing nothing. You change it in its own row, where its risk and its conditions are.

Before going there, winer closes the update dialog, the new-features introduction and the Star
invitation if one is open, then puts back what hides the row: **By mode** on the **Automation** page
goes back to **All**, the **Quick chat** page opens the right tab, and the dialog opens on the right
section; a setting on a page closes the dialog first. **Hide custom games** and the three share
image defaults in **History › More** need the popover open: winer goes back to the game list, leaves
a game opened in the single column and opens **More**; while you look at someone else's history, it
stays theirs. Match details, the post-game report and WeGame career figures, in **Live game settings** at the
bottom of the **Live game** page, can be reached with no client; a jump there opens the folded bar first. A row that shows only under a condition (such as **Wait after champ
select opens**, which needs **Send after a delay**) lands on the row above it, with a word on when
it shows; with no row to land on (no **More** with no client and no history seen yet, say) only the
page opens, and says so. The **Tools** page shows its settings once the client is connected;
without a client the search opens the page and says so. On the Live game page a link's tooltip
says it leaves the page, unless it goes to the Live game page itself or to the settings dialog.

With the box empty it lists **Needs attention** (what is on but cannot work, each with why, going to
the row that fixes it), **In effect** (what is on and not blocked, with its modes or parameters at
the right, going to its row), **Online** (where what is on connects to, such as "Tencent 101 · OP.GG
· ARAM.GG" for builds and "download.firlab.app · GitHub" or "GitHub" for update checks, not counted among those in effect), **Just
happened** (the last three notices, each going to the setting behind it, or for a failure to the
row that fixes it) and **Try**, a few words to search for. The overview's summary line
opens this search too, on the first of Needs attention or of In effect. To see every shortcut at
once, search for "shortcut": each gives its combination or "Off". The search runs locally and
fetches nothing; it does not look up players, which the **History** page's search box does.

### Appearance

Choose a preview in **Settings › Appearance** or switch themes from the navigation bar without leaving the current page.

- **Theme** starts on Moonlight. The first upgrade from an older version switches the desktop theme to Moonlight once. Your accent, cover and separate client theme stay the same. Later launches and updates keep your selection. System follows the computer's light or dark mode. Other choices include Light, Dark, Graphite, Hextech, Gilded, Neon, Sakura, Ink, Aurora, Jade Mist, Ember and Arcade.
- With enough room, **Aurora** puts the player card on the left and **Ember** moves navigation to the top. Wider match rows show the champion, damage, CS and kill participation as space allows. On ultrawide windows the nine new themes arrange the profile, games and ability chart in three columns.
- **Accent** follows the theme or uses one of seven colours. Results, team sides and MVP keep their own colours.
- **Profile cover** applies to Overview and History. With **Follow theme**, champion themes prefer the current game's champion artwork in History when the client has it. A specific cover stays selected across themes. **No cover** hides it. This setting leaves your League profile unchanged.
- **Client theme** defaults to **Follow desktop**. You can also choose Hextech or any of the nine new themes for winer's in-client panels alone. When following Light, Dark, Graphite or System, the panels use Hextech.
- You can also adjust **Density** (comfortable or compact), **Font size** and **Reduce motion**.

### General

- **Language**: 简体中文 or English.
- **Keep running in the tray when closed**: on, the close button only hides the window and winer
  keeps working in the tray; off, it quits. A left click on the tray icon opens the window; its right
  click menu toggles auto-accept and quits.
- **Shortcut to bring up winer**: `Alt` + `` ` `` (the key left of 1) unless you change it, from anywhere: with
  the window in front it hides it, otherwise it brings the window to the front, and during a game
  the window stays above the game until it is hidden again or the game ends. Choose **Change the
  shortcut** and press the new combination, which needs `Ctrl`, `Alt` or `Win`; `Esc` cancels. The
  ✕ beside it turns the shortcut off. When another program already holds the combination, the row
  says so: pick another. The game must run borderless or windowed: in exclusive fullscreen, the
  game minimizes as soon as another window takes the focus.
- **Start with Windows**: starts in the tray when you sign in to Windows, without opening the window.

At the bottom of General, a line says where the settings that moved in 0.0.29 went: builds and
their data sources to [Automation › Builds](/en/guide/automation#builds), share image defaults to
[History › More › Share images](/en/guide/history#share-cards), match details to
[Live game › Match details](/en/guide/live#match-details); a click goes there.

### Rating

The rating scheme, custom tiers, roast titles and the basis of every rating: see
[How rating works](/en/rating).

### About

The version, whether winer runs as administrator, the log folder, and **Updates**, which checks
again on demand. **Check for updates automatically** is on by default: winer checks 20 seconds after
it starts and every 6 hours while it runs, downloads a new version in the background, and once it is
ready, **Restart to update** in the title bar installs it; see [Update](/en/guide/install#update).
When it is off, winer connects to the update server only when you click **Check for updates**.

**Download source** defaults to **Auto (Cloudflare first)**: winer connects to
`download.firlab.app` (Cloudflare R2) first and tries GitHub once if the check fails, the download
is interrupted or the installer fails its signature check. With **GitHub**, checks and downloads
use GitHub only. The selection is locked during a check, download or installation.

**What's new**, the row under **Version**, opens the new-features window with **Open**: the
highlights of each version winer carries, each with a picture, one sentence and **Take a look**,
which goes to the page or setting the feature lives in and lights its row up for a moment. After an
update to a version with new features, winer opens it once by itself, the first time it is at rest
(not in the queue, champ select or a game, the window in front and no other window open); a version
of fixes alone does not, and neither does a new install, which gets a **Get started** card on the
Overview instead until its first game or its ✕. Closed before the end, it leaves **N more new
features** in the title bar to go on with, for this run. Its words and pictures are in winer's own
files: nothing is read from the network.

**Community**: the QQ group winer交流群 (number 1109319256), for reports and questions.
**Join the QQ group** opens its invitation link, **Copy the number** copies the number.

**WeChat**: winer's WeChat official account FirLab, where release news, how-to guides and
community group messages are posted too. **Show the QR code** opens the code: we suggest scanning it
with WeChat to follow the account, or you can search WeChat for FirLab. Following or not changes
nothing in winer; the code comes with winer and showing it reads nothing from the network,
and winer does not know whether you follow. Once winer was connected to the client on 3 days, it may
suggest the account once when it is at rest (not in the queue, champ select or a game, the window in
front, no other window open, a minute after it started): once a version at most, at least 14 days
apart, at least 3 days from a Star invitation, and never in a run that showed the new-features
introduction or a Star invitation. **Already following** stops it for
good; **Not now**, ✕ and `Esc` only close it.

**Support winer**: winer is free and open source. **GitHub Star** opens winer's GitHub page in your
browser; a Star needs a GitHub login. winer only opens the page: it does not know whether you
starred it and does not check. After a while of use (7 days connected to the client and 20 games
watched), or after your first game or a share card, winer may ask once whether you would star it:
twice at most in each version, each moment once a version, at least 14 days apart (across versions
too), never in the queue, champ select or a
game. **Not now** only closes that one; once you press **Star it on GitHub**, it never asks again.

**Storage** lists what winer keeps on your PC, how large each is and its limit: the history cache,
the logs, the window's WebView data, the game settings backups, the in-client components, the
settings and your setups of runes and spells, update installers, the WeGame login and the cache in
memory. Where each lives is in [Data and privacy](/en/privacy).

- **History cache**: your history and the players you viewed open without the client too, and
  opened again, only the newest games are checked with the match-history server (see
  [History](/en/guide/history#history-cache)).
  - **Save history on this PC** is on by default. Turning it off asks first, then deletes every game
    saved here, your own included.
  - The bar is split in three colours: my history, players viewed and players met in games, each
    with its size and its games or players beside it.
  - **Limit**: 128 MB, 256 MB (the default), 512 MB, 1 GB or 2 GB. Past the limit, players met in
    games go first, then the players viewed longest ago, your own games last, until it is down to
    nine tenths of the limit; a player on screen stays. A lower limit takes effect at once in that
    order, with a line saying what went; a higher one removes nothing. 256 MB holds about 46,000
    games.
  - **Clear history cache** turns into "Confirm" on the first click and deletes only on a second
    within 4 seconds, your own games included; the client then reads them again.
  - A damaged file (after winer did not exit cleanly, say) is renamed `history.db.corrupt` and made
    again, with a line here saying so; with the disk full, nothing more is saved during that run and
    history comes from the server as before.
- **Clear cache**: removes the old logs (not the one being written), the installers an update left
  behind and the caches in memory; the WebView's cache is in use while the window is open, so it goes
  the next time winer starts. The history cache, the game settings backups, the settings, your own
  setups of runes and spells and the WeGame login stay. Afterwards a line under the list says what
  went, and how large it was.
- Without a cleanup nothing grows past its limit either: the history cache stays within the limit
  you chose, logs keep the last 7 days and 50 MB in all, the caches in memory let go of what
  expires, the WebView's page cache holds 32 MB at most, and update installers go at the next start.

**Diagnostics** checks what winer relies on: the client and its version, whether every client route
winer uses is still there, the match-history server, the data sources builds use, the
in-client plugin, the shortcuts, and how the last check for updates went. **Run checks** runs them,
each for 10 seconds at most; **Copy** copies the results as text for a bug report, with no port,
path or account in it. Diagnostics only read and never change the client. The first time the client
connects after an update, winer runs them by itself and sends a notice when one fails.

## Keyboard shortcuts

| Keys             | Does                             |
| ---------------- | -------------------------------- |
| `Ctrl` + `1`…`7` | switches pages                   |
| `Ctrl` + `,`     | opens settings                   |
| `Ctrl` + `K`     | searches the settings            |
| `Ctrl` + `B`     | collapses or expands the sidebar |

`Alt` + `` ` `` (changed in **Settings › General**) works everywhere, a game included: it
shows or hides winer. The others work inside winer's window only. The shortcut to send the callout
has no combination by default; it is set in **Automation › Callout**, works everywhere as well, and
is described in [Automation](/en/guide/automation#callout). So do each quick message's shortcut,
**Send the after-game sentences**, **Send a random line to the team** and **Send a random line to everyone**, set on the **Quick chat**
page (see [Quick chat](/en/guide/live#quick-chat)),
and the phrases' **Send to the teammate you asked to trade**, set on the same page's
**Champ-select phrases** tab (see
[Champ-select phrases](/en/guide/live#champ-select-phrases)).
