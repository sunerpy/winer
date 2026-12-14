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

### My notes

The [notes](/en/guide/history#my-note) you wrote on other players, newest first. Search them by
name or text; a name opens that player's history, where the note is edited, and the bin beside a
note deletes it.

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

## Settings

Open them with `Ctrl` + `,` or **Settings** at the bottom of the sidebar. The dialog holds only part
of the settings; the rest are on the **Automation**, **Tools**, **In-client**, **Quick chat** and
**History** pages. **Settings on other pages**, at the bottom of the dialog's left column, gives
each page's count; a click closes the dialog and opens that page.

### Searching the settings

`Ctrl` + `K` anywhere in the window, **Search settings** at the right of the title bar, or the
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
section; a setting on a page closes the dialog first. A row that shows only under a condition (such
as **Wait after champ select opens**, which needs **Send after a delay**) lands on the row above it,
with a word on when it shows; with no row to land on (**Hide custom games** with no client and no
history seen yet, say) only the page opens, and says so. The **Tools** page shows its settings once the client is connected;
without a client the search opens the page and says so.

With the box empty it lists **Just happened** (the last three notices, each going to the setting
behind it, or for a failure to the row that fixes it) and **Needs attention** (the same judgement as
the warning lamps in **In effect** on the overview). The search runs locally and fetches nothing; it
does not look up players, which the **History** page's search box does.

### Appearance

- **Theme**: System, Light, Dark, Graphite and Hextech, the client's own navy and gold.
- **Accent**, **Density** (comfortable or compact), **Font size** and **Reduce motion**.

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
- **Match details shortcut**: none by default. **Use Ctrl+\`** sets `Ctrl` + `` ` `` in one click, or
  **Set a shortcut** records another combination. Once set, holding it in a game shows both teams
  above the game; see [Match details](/en/guide/live#match-details). It works only while the game's
  window is in front and leaves the combination to other programs the rest of the time; it cannot
  be another shortcut's. **How match details shows** is **While held** (the default) or **Press to
  show, press again to hide**.
- **Builds**: shows the [build panel](/en/guide/live#builds) on the Live game page, from public
  statistics by the Tencent League app, OP.GG and ARAM.GG; off, it is hidden and nothing is fetched.
- **Pick suggestions**: three champions suggested in Rift champ select, see
  [Pick suggestions](/en/guide/live#pick-suggestions); shown only, nothing is picked for you.
- **Data sources**: where each mode's numbers come from, see
  [Where the numbers come from](/en/guide/live#where-the-numbers-come-from).
  - **Summoner's Rift data**: Tencent 101 (the Chinese servers) or OP.GG (the world).
  - **ARAM data**, **Arena data**: OP.GG, or off.
  - **ARAM.GG when Tencent has no Hextech numbers**: off, only Tencent's numbers are used.
  - **Augment descriptions from ARAM.GG**: fetches what Hextech ARAM's augments do from ARAM.GG;
    off, augments show their name and icon only.
- **Start with Windows**: starts in the tray when you sign in to Windows, without opening the window.
- **Share images**: each time the [share dialog](/en/guide/history#share-cards) opens, its switches
  and card start from these; a change in the dialog applies to that share only.
  - **Show my name by default**: on by default. Cards of your own history carry your game name,
    never the `#tag`.
  - **Show other players' names by default**: off by default. It covers the other players on the
    full-game card and, when you share someone else's history, that player's name too.
  - **Default card for Share this game**: **Personal** or **Full game**, **Personal** by default.
    Arena has the personal card only.

### My setups

At the top, **Apply my setup automatically** is the
[same switch](/en/guide/automation#runes-and-summoner-spells) as on the **Automation** page: on,
once a champion is locked in (in ARAM, each one handed out), the setup saved here for it in that
mode and lane goes up. Its modes and **Use the recommendation without a setup of mine** are set on
the **Automation** page.

Below it, every [setup of yours](/en/guide/automation#my-setup) you saved, by champion: the
champion's icon and name, the mode (with the lane on ranked and normal games, **Any lane** for one
saved without an assigned position), the runes (the keystone and the two styles' icons), the
summoner spells, the items (in the item set's blocks) and when it was saved. With none saved, the
section says how to save one.

- **Change spells**: pick two of the summoner spells the mode offers, then **Save**. What a mode
  offers follows the client's own spell list; the other modes list Summoner's Rift's. Once winer has
  been connected to the client since it started, it remembers that list, so spells can be changed
  after the client is closed too; before that the list is empty, so nothing can be changed.
- **Copy to…**: choose another mode, and on ranked and normal games a lane, then **Copy**. A setup
  saved there already is named first, and the copy replaces it. Copied to Hextech ARAM a setup
  leaves its runes behind; spells the mode does not offer stay behind too (Smite copied to ARAM,
  say), by the same list: before winer has been connected to the client since it started, a setup
  with spells goes only to another lane of its own mode, and another mode waits for the client.
  Copied to the other modes it leaves its items behind, since no item set is written there.
  Otherwise the items go along as they are.
- **Update from the client**: shown beside a setup only while champ select has its champion in hand
  in a game of the same mode. It updates the setup with the client's current rune page and summoner
  spells; an incomplete rune page leaves the saved runes as they were. The items come as they do
  when saving: where winer wrote an item set for the champion in this mode and lane during this
  champ select, the set as the client holds it now; otherwise the saved items stay, and a setup
  without items takes the recommended build for this mode and lane. After winer restarts, a set it
  wrote before the restart no longer counts as written in this champ select. Other modes keep no
  items. Runes are changed in the client only; this brings them back into the setup.
- **Delete**: the bin turns into **Delete it**; a second click deletes that setup alone. Left alone
  for a few seconds, it turns back.

**Manage**, on the **Automation** page's "My setups: N" row, opens this section too; **Clear my
setups** on the same row still deletes them all at once.

### Rating

The rating scheme, custom tiers, roast titles and the basis of every rating: see
[How rating works](/en/rating).

### Experimental

**WeGame career figures** (off by default): in champ select for your team, and in the game for all
ten, each player's career games and win rate with their champion as WeGame counts them, such as
`WeGame career 3000 games 45%`; on hover, WeGame's games and wins. WeGame **does not count ARAM**
there, so a champion played mostly in ARAM shows far fewer games than 掌盟's 我的英雄, which does.
In the client's champ select, WeGame's career takes the place of the champion's recent games where
there is one, and those move into the card; the match details panel gets a WeGame career column.

Turning it on first shows what it risks, and it comes on once you confirm:

> This is an experimental feature. Turned on, winer uses the WeGame account you log in with in winer
> to call WeGame's web API and read the champion games of the players in your games. The API is not
> public, and Tencent may change or limit it at any time; the Tencent Games licence and service
> agreement does not allow third-party tools to connect to Tencent's systems without authorisation,
> and any risk to your account from this feature is yours. winer does not keep your QQ or WeChat
> password; the login stays in a browser folder of its own on this PC, for 30 days from WeGame's
> last renewal of it, and goes when you log out or turn this off (when its files are in use, at
> winer's next start, and it is not used again before that).

- **Log in to WeGame** shows a window of winer's own on WeGame's home page: press 登录 at its top
  right and scan the code with QQ or WeChat on your phone. winer then takes the window to WeGame's
  战绩 page (which has no login of its own, but where the lookups' login is kept fresh) and
  confirms the login. With the feature on, that window already has the page loaded, hidden; **Log out** closes it, and
  winer does not connect to WeGame again until you press **Log in to WeGame**. Once winer has confirmed the login works, the window hides; it stays in the background
  so that WeGame's page keeps you logged in. Closing it only hides it, and keeps the login. The session
  cookies WeGame's site sends its lookups, the login's among them, would go as winer closes; winer
  looks every 30 s and gives them an expiry 30 days on, so a restart of winer keeps the login, and
  new ones from WeGame get 30 days again within 30 s. A restart within 30 s of a scan or a renewal
  may still lose them. When WeGame says the login is no longer valid, you still scan the code again.
- **Log out** stops the lookups and deletes all of that window's browser data
  (`%LOCALAPPDATA%\app.winer.desktop\wegame`). When its files are in use, the settings say so, and
  the old data goes at winer's next start, never used before then. Turning the feature off logs out.
  **Clear cache** leaves it.
- The login's status:
  - **Not logged in**: not yet, or logged out.
  - **Logged in**: lookups go on.
  - **Login expired**: WeGame says the login is no longer valid; **Log in again** to scan the code
    again. A WeGame web login lasts about a day (logged in on 2026-12-09, it had expired by the next
    noon), and winer cannot renew it for you, so expect to scan again the next day. The old login's cookie stays in the window, and only a search for your own Riot ID tells
    the new login from it, so winer can confirm it only with the client running; until then the
    window stays up.
  - **WeGame wants a check: paused until a time**: WeGame asked for a human check, which winer does
    not do; nothing goes to WeGame for 30 minutes, then it resumes by itself.
  - **WeGame's API changed: off for this run**: WeGame refused the form of the requests; nothing more
    is asked this run. Update winer; it tries again after a restart.
- Where there are no figures, the item reads `WeGame career —`, and on hover says why: loading, the
  player hides their record, WeGame has no such player, more than one has the name, this game's
  lookups have run out, not read, or not logged in, login expired, paused, API changed. The card in
  the client's champ select has the tile too, with the same reason, such as "Login expired: log in
  again in winer's Settings › Experimental".
- How much it asks: only the players of the current champ select (your team) and game; three requests
  a player at most (the full name#tag first, the name when that finds nobody, then the champions),
  30 a game, 2 at a time and 0.6 seconds apart. Each time you log in, up to 5 more searches confirm
  the login: again only as the window's cookies change, or 30 seconds after a network error. A
  WeGame account found is kept in memory for a day, its champions for half an hour; nothing is
  written to disk, nor goes into a callout, a share card or an export.

### About

The version, whether winer runs as administrator, the log folder, and **Updates**, which checks
again on demand. **Check for updates automatically** is on by default: winer checks 20 seconds after
it starts and every 6 hours while it runs, downloads a new version in the background, and once it is
ready, **Restart to update** in the title bar installs it; see [Update](/en/guide/install#update).
When it is off, winer connects to the update server only when you click **Check for updates**.

**What's new** (on the **Version** row) opens the new-features window: the highlights of each
version winer carries, each with a picture, one sentence and **Take a look**, which goes to the page
or setting the feature lives in and lights its row up for a moment. After an update to a version
with new features, winer opens it once by itself, the first time it is at rest (not in the queue,
champ select or a game, the window in front and no other window open); a version of fixes alone
does not, and neither does a new install, which gets a **Get started** card on the Overview instead
until its first game or its ✕. Closed before the end, it leaves **N more new features** in the title
bar to go on with, for this run. Its words and pictures are in winer's own files: nothing is read
from the network.

**Community**: the QQ group winer交流群 (number 1109319256), for reports and questions.
**Join the QQ group** opens its invitation link, **Copy the number** copies the number.

**Support winer**: winer is free and open source. **GitHub Star** opens winer's GitHub page in your
browser; a Star needs a GitHub login. winer only opens the page: it does not know whether you
starred it and does not check. After a while of use (7 days connected to the client and 20 games
watched), or after your first game or a share card, winer may ask once whether you would star it:
twice at most in all, at least 5 days apart, never in the queue, champ select or a game. Once you
press **Star it on GitHub** or **Don't ask again**, it never asks again.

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

**Usage statistics**, under Storage, is read-only and has no switch: winer sends usage statistics
while it runs, and this cannot be turned off (see [Data and privacy](/en/privacy)).

- **Last sent**: when, and how it went: "Delivered", or why it failed; a failed one is not sent again,
  and nothing else in winer is affected.
- **What is sent**: **Show** opens this PC's next report exactly as it goes out, as a capture on this
  PC would see it.
- **Install id**: its first 8 and last 4 characters, with a button that copies the whole id; quote it
  to have this PC's records deleted, at the address on the privacy page.
- A build without a statistics server (local, debug or fork builds) says so in one line and sends
  nothing.

**Diagnostics** checks what winer relies on: the client and its version, whether every client route
winer uses is still there, the match-history server, the data sources the settings use, the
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
