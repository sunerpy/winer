# Live game and callout

The **Live game** page lists your party in a lobby, analyses both teams in champ select and while the game runs, with the [build](#builds) of your champion, and empties once the client is back on its home screen, leaving the champion lookup.

At the bottom of this page, one bar, **Live game settings**, holds three panels:
[Match details](#match-details), [Post-game report](#post-game-report) and
[WeGame career figures](#wegame-career-figures). It is folded by default; a click opens it and another
folds it. It stays open for the rest of the run when you switch pages and back, and is folded again
after winer restarts. It can be changed with no client. A jump to one of its settings from the
search, What's new or a link elsewhere opens it first, then lights the row.

## Game analysis

One row per player:

- **Left**: champion, name, tier and title, rank, recent win rate, KDA and streak. The next line is
  the champion on the seat: how many of the recent games the player played it in and their win
  rate with it ("Ahri in 12 67%"), and their mastery level and points with it; hover for the wins
  and losses and when they last played it. Mastery 0 means the account has never earned mastery
  with the champion; under 5 games with the champion the line gives the count alone ("Ahri in 1"),
  not a win rate. Under the tier is its
  quip. Teammates whose names ranked champ select hides get the same: recent form, their
  champion's games and win rate, and their mastery; where winer can tell who they are, it shows
  their name, which the client itself hides. A seat whose player cannot be told shows as "Hidden
  player" and gets no tier.
- **Recent form counts the mode being played**: the Rift, ARAM (ARAM and Hextech ARAM together),
  Arena and each rotating mode on their own, custom games, games against the computer and remakes
  left out; the line under the board's title says which mode it is.
- **Ranked record**: in a Summoner's Rift game, the rank is followed by that ranked queue's games and
  win rate ("Diamond II 236 games 52%"). Solo/Duo and Flex games show their own queue's rank, and
  "Unranked" for a player without one there rather than their other rank; normal, Swiftplay and Clash
  games show Solo/Duo's, else Flex's where the player has no Solo/Duo games. The numbers come from
  the client's rank data; other modes (ARAM, Arena, rotating modes), Classic 5v5 ranked, games
  against the computer and custom games show none, and Classic 5v5 ranked shows the Solo/Duo rank.
- **Right**: the latest 6 to 12 games (more on a wider window), one tile each: champion,
  kills/deaths/assists and mode; a win is green, a loss red, a remake grey. Hover a tile for its
  queue, result and age. When a player's history could not be read, **Retry** here reads it again;
  in champ select and the lobby winer also reads it again by itself after half a minute. While the
  match-history server is busy (mostly in the evening), whole pages time out, so winer reads each
  player's newest 50 games one at a time, many at once, and tiers can come half a minute to a minute later (an estimate); when a
  few games do not come, the default callout says how many it rests on.

Choose a name to open that player's history.

- **One team or side by side**: at the right end of the Game analysis header you choose **One team**
  or **Side by side**; One team is the default: one team at a time, with a switch beside it for your
  team and the enemy's. On maps with a blue and a red side (Summoner's Rift, Howling Abyss), once both
  teams are known, **Side by side** puts your team on the left and the enemy on the right, the two
  players on a row set against each other; a spectator gets the blue side on the left and the red on
  the right. Side by side, each player is a card: champion, name, party and note tags, tier and
  title, rank, recent win rate, KDA and streak, then the champion's games and mastery, then a line of
  the latest games (as many as fit, 3 at least); the tier's quip moves to the tooltip. The choice is
  kept on this PC for the next time winer opens. Where the board is narrower than 720 pixels (the
  narrowest window with the sidebar open, say), **Side by side** is greyed out, its tooltip says
  why, and the board shows one team; wider again, it goes back to both. Before the enemy shows, in
  ARAM's champ select, and in Arena and other modes without sides there is one team to show, and no
  choice.
- **Default order**: when every player on both teams has a lane (as ranked champ select and the game
  usually give), each team runs top, jungle, mid, bottom, support, so side by side each row is a lane matchup; if
  anyone has none, both teams keep the client's order (the seats in champ select, the client's list in
  the game). The line under the board's title says which order it is.
- **Reordering**: drag a card by the handle at its left to move it within its team, or use the
  keyboard: Tab to the handle, Space to pick it up, the up and down arrows to move it, Space again to
  put it down, Esc to cancel; Alt with the up and down arrows moves it at once. The order holds for
  this game only: it is still there after another page; your team's order from champ select
  carries into the game while the client gives both the same game id (a custom game's champ select
  may give none, and the game then starts from the default); the next game starts from the default. Once changed, **Restore default
  order** under the board's title puts it back. A quick phrase still calls a teammate by their seat
  in the client ("2L"), however the board has them.
- **Enemies in ranked champ select**: the client hides them, so the right column shows only what is
  known: the champion picked, the lane where there is one and "Hidden player", with no history to
  open; winer does not try to tell who they are. Until any enemy shows, only your team is listed.
- **A teammate missing in the game**: once the game starts, the client's list of your team can lack
  a player; where winer was connected in champ select, it adds them to **My team** from their seat
  there, with their history and tier as usual, and adds no one to **Enemy team**.
- **Player marks**: every seat whose player can be told apart, but yours, has a bookmark at its
  end, to give that player a [mark](/en/guide/settings#player-marks); a teammate whose name ranked
  champ select hides has one too. The players the alert names get a stripe in their mark's colour,
  and a line at the top of the page lists their place, name, mark and your note; **×** hides it for
  that match. The line only repeats what you wrote.
- **Sides**: on maps with a blue and a red side (Summoner's Rift, Howling Abyss), the heading says
  which one your team is on, and the callout's first line carries `[Blue side]` or `[Red side]`.
  Arena has no sides.
- **Parties**: once the game is running, players queued together carry the same number
  ("Party 1", "Party 2") and one colour per party; the number always shows, so the colour is never
  needed to tell them apart. In champ select, the teammates who came in from your own lobby are
  marked too. Other teammates who lately played at least two games on one team together, one of
  them among either's last ten, are marked **Likely party** with a dashed swatch: that is read from
  their games and can be wrong. Only the Tencent shards' history lists all ten players of a game,
  so elsewhere nothing is inferred.
- **Tiers**: from recent form, in the scheme chosen in **Settings › Rating**; the rules are in
  [How rating works](/en/rating).

## Match details

In a game, hold the match details shortcut to show both teams above the game; let go and the panel
is gone, as WeGame's own match details worked. Its settings are in the **Match details** panel of
**Live game settings** at the bottom of this page, which can be changed with no client:

- **Match details shortcut**: none by default. **Use Ctrl+\`** sets `Ctrl` + `` ` `` in one click, or
  **Set a shortcut** records another combination; it cannot be another shortcut's.
- **How match details shows**: **While held** (the default) or **Press to show, press again to
  hide**.

The panel and its rules:

- One row per player, as in the game analysis above: name, party, tier and title, rank and ranked
  record, recent win rate and KDA, and their games and mastery on their champion; the tiles of their
  latest games and the roast are left out. Blue is on the left, red on the right; the title names
  the mode and the mode the recent form counts.
- The panel is a window of winer's own, opaque, above the game. It never takes the keyboard: the
  game stays in front while it shows, and you keep playing. It takes no mouse click either, so a
  click on the panel does not reach the game. winer draws nothing into the game and neither reads
  nor writes the game's process.
- It works only while the game's window is in front: the panel goes when the game leaves the
  foreground (you switch to another window, say) and when the game ends. The rest of the time the
  combination is not winer's, and other programs keep it.
- It tries over a game in full screen too: the fullscreen optimizations Windows 10 and 11 turn on
  by default draw most full-screen games like a borderless window, with other windows above them.
  A game in true exclusive full screen may leave full screen or minimize as the panel shows; winer
  then takes the panel down at once, shows it over full screen no more in this run, and says so
  once in **Activity**. Borderless is the way then.
- The [player marks](/en/guide/settings#player-marks) the alert names: a stripe in the mark's colour
  on their row, and "You marked: 2 on your team · 1 on theirs" beside the title; the other team counts
  only with "The enemies too" on. The panel shows marks only: marking a player is the Live page's.
- A game started from WeGame runs as administrator, and winer must too to hear keys in it. With this
  shortcut set and the client running as administrator, winer asks Windows once to restart it as
  administrator; it never raises its own rights. The **Match details** panel says so too, with
  **Restart as administrator**.

## Post-game report

<ScreenFigure src="/screens/postgame.webp" width="465" height="390" alt="The post-game report, with the result, Hextech ARAM, the length and both teams' kills; your team's five players with champion, kills/deaths/assists, grade and score, the MVP marked on your row; below, Copy image, Send to WeChat, Send to QQ and More, and the card's settings. Player names are covered." caption="The post-game report at the bottom right of the client's screen after a game." />

After each matchmade game, as the client reaches its end screen, winer shows a small window at the
bottom right of the client's screen: your team's five scores and the MVP or SVP, with the share card
a click away. Its settings are in the **Post-game report** panel of **Live game settings** near
the bottom of this page (between **Match details** and **WeGame career figures**), which can be changed with no client:

- **Show the post-game report after each game**: on by default.
- **Hide after**: **10 s**, **15 s** (the default), **30 s** or **60 s**, shown while the switch
  above is on.

When it shows:

- Only after matchmade games of two teams: ranked, normal, swiftplay, ARAM, Hextech ARAM and the
  rotating modes. Custom games, games against bots, Arena, modes of one team, spectating and
  remakes have none. Once a game at most.
- winer reads the game's scoreboard from the match-history server, again every few seconds while
  there is none. Still none after 20 seconds, it takes the client's own copy and says so in the
  window ("Scored from the client's own data; History may score it differently later"): the
  client's copy has no healing and shielding on teammates, so a support's and a tank's scores, and
  the MVP, may differ from what History shows later. Still nothing after 60 seconds, no report
  shows; the game is in History as always.
- Never in a game. The match found, champ select or the next game take a report away at once. With
  **Return to the lobby** on, it still shows in the lobby and the queue. While a program in full
  screen is in front it waits, a minute at most.

What it holds:

- A title line with winer's mark and "Post-game report", and ✕ at its right, which closes it.
  Press anywhere else on the title line and drag to move the window.
- Victory or defeat, the mode, the length and both teams' kills.
- Your team, a line a player: the champion, the name (the game name; point at it for the whole
  Riot ID), K/D/A, the score and its grade. Your own line is highlighted; the MVP or SVP is marked
  on the line of the teammate who holds it. Nobody of the other team shows, and neither does an
  MVP or SVP they hold.
- **Copy image**: the game's share card to the clipboard, and "Copied: paste it into a chat" under
  the buttons.
- **To WeChat**, **To QQ**: shown only while WeChat or QQ runs. The image is copied, then the app's
  window comes to the front; press `Ctrl` + `V` in the chat to send it. winer never starts them.
- **More**: opens History in winer's window, the game selected and **Share this game** open on it,
  for another card, the name switches, the text or saving the image.
- The last line says how the image is made, such as "Personal card · my name shown": the card and
  the names follow [History › More › Share images](/en/guide/history#names).

How the window behaves:

- In the bottom right corner of the client's screen, with no gap at the right or the bottom:
  against the taskbar on whichever of those sides it is, against the screen's edge on the other
  (both the screen's edges when the taskbar is on the left or at the top).
- Dragged elsewhere, that game's report stays where you put it, growing upward when it gets
  taller; the next game's report starts at the corner again, and winer keeps nothing of where it
  was.
- It never takes the focus: as it shows, the keyboard stays where it was (the client's chat, say).
  Once you click it, it has the focus, and `Esc` closes it too.
- It goes by itself after its time; it waits while the pointer is over it or while it is being moved, and
  stays 5 seconds at least once the pointer leaves. After **Copy image** it goes within 5 seconds of the pointer
  leaving. After **To WeChat** or **To QQ** it goes at once when the app's window came to the
  front; where it could not (the app in the tray with no window, say), it says where to paste
  ("Copied: open WeChat, then press Ctrl+V") and goes within 5 seconds of the pointer leaving too.
  After **More**, at once.

## WeGame career figures

Turned on in the **WeGame career figures** panel of **Live game settings** at the bottom of this
page (marked **Experimental**), which can be changed with no client.

Off by default. On, in champ select for your team, and in the game for all
ten, each player's career games and win rate with their champion as WeGame counts them, such as
`WeGame career 3000 games 45%`; on hover, WeGame's games and wins. WeGame **does not count ARAM**
there, so a champion played mostly in ARAM shows far fewer games than 掌盟's 我的英雄, which does.
In the client's champ select, WeGame's career takes the place of the champion's recent games where
there is one, and those move into the card; the match details panel gets a WeGame career column.

Its risks are folded into one orange **Risks** line, a click away from the whole text; turning the
switch on opens it by itself, and the feature comes on once you confirm:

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
  (`%LOCALAPPDATA%\app.winer.desktop\wegame`). When its files are in use, the panel says so, and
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
  the client's champ select has the tile too, with the same reason, such as "Login expired: see winer's Live page"; the same tile on the Live game page reads "the
  login expired; log in again at the bottom of this page".
- How much it asks: only the players of the current champ select (your team) and game; three requests
  a player at most (the full name#tag first, the name when that finds nobody, then the champions),
  30 a game, 2 at a time and 0.6 seconds apart. Each time you log in, up to 5 more searches confirm
  the login: again only as the window's cookies change, or 30 seconds after a network error. A
  WeGame account found is kept in memory for a day, its champions for half an hour; nothing is
  written to disk, nor goes into a callout, a share card or an export.

## Lobby

In a lobby (and while it queues or a match is found), the **Live game** page lists every member of
your party: name, the positions asked for, rank, win rate and KDA over the last 50 games, recent
form score and the latest games; the party's leader carries **Leader**. Choose a member to open
their history. In a custom lobby, everyone in it is listed.

## Friends

The **Friends** panel on the **Overview** page lists the friends in champ select or in a game: the
mode, the state and how long it has been going, counted by the second; a game that can be watched
carries an eye. Friends in one game or one party share a colour and a number. Choose a friend to
open their history.

## Callout

The callout is ready once every teammate's history has loaded: the first line holds the side,
"winer rating" and the opening line if you wrote one, then one line per teammate in champ-select order from P1 through P5. Each
line names the teammate's place in your team's list in champ select (P1 to P5, from the top) and
their name; in Chinese the name sits in 【】, since the client's chat filter reads across spaces and
would join a tier and a name into one word (see [How rating works](/en/rating#callout)). The
default, rich style adds the tier's emoji, the title and the quip, for example:

```text
📢 [Blue side] winer rating
👑 Rift Demigod: P1 Light in the Dark, 60% in 50 games, KDA 4.1, form 7.4 [Patch Champion], the other team is filing a boosting report
```

With **Callout style** set to compact in **Automation › Callout**, each player gets one short line,
the same fields in the same order, to compare at a glance. The whole callout goes out as one
message; should it vanish from the team chat after it shows, **Send as** in **Automation ›
Callout** sends the team a message a line instead, with a small gap between them:

```text
[Blue side] winer rating
P1 Rift Demigod | 60% | KDA 4.1 | form 7.4 | Light in the Dark
```

<ScreenFigure src="/screens/pick-tags.webp" width="1600" height="901" alt="Teammates still picking: a line of winer's pills under each name with the tier, the win rate over the last 50 games, the KDA, WeGame career or a possible premade; the callout winer sent from 1L to 5L in the chat at the bottom left (as winer writes it in Chinese); the runes panel on the right with no setup saved. Player names are covered." caption="Pills under each name, and the callout in the chat." />

- **Send to team**: posts it to the team chat of champ select, where your teammates see it.
- **Only me**: shows it in your own chat only, to look before sending.
- **Automatically**: turn on **Send in champ select automatically** in **Automation › Callout** and
  choose who gets it and whether your own line is in it. The opening line and the line template are
  edited there too, with a live preview.
- **Shortcut**: with a shortcut to send the callout set in **Automation › Callout**, pressing it in
  champ select does what **Send to team** does, without winer's window open. The panel's last line
  names the shortcut, or says where to set one.

Once the game starts, the panel has two columns: **Enemies** holds the enemy to watch and the one to
go after, chosen as [Automation](/en/guide/automation#lines-in-game) describes; **My team** holds one
line per teammate in the same team-list order as champ select. In the game the champions are settled and are how
players tell each other apart, so both columns name every player by champion (in 【】 in Chinese),
without name or seat; where the champion is not known, the name stands in. For example:

```text
[Enemy · Red side] winer rating
Watch Kha'Zix: Rift Demigod, 65% in 50 games, KDA 4.6
Go after Yasuo: Pure Workhorse, 35% in 50 games
```

The game's chat has no API, so the panel has no send button then: with **In-game sending** on,
pressing the callout's shortcut in the game types the chosen lines into the team chat. By default
that is the enemy column; **Automation › Callout** can switch it to your team's or both. The panel's
heading says whether in-game sending is on; its last line names the shortcut and what a press types.
Modes without sides, such as Arena, have no in-game lines and show no such panel. A game started
from WeGame runs as administrator, and winer has to as well to type into it; see
[Lines in game](/en/guide/automation#lines-in-game).

## Quick chat

The **Quick chat** page in the sidebar (`Ctrl` + `7`; **Comebacks** up to 0.0.24) has two tabs:
**Quick chat** keeps what its shortcuts send, and **Champ-select phrases** is described in the
[next section](#champ-select-phrases). You write it all yourself; winer ships none. An open library
can also be downloaded, as described below.

- **Quick messages**: 10 at most, each up to 200 characters, each with a shortcut of its own, none
  by default. A press sends the whole message: in champ select to its chat, which only your team
  reads; in a game, with **Type in the game** below on, typed into the team chat or the all chat as
  the message's **Team** or **Everyone** says, after `/all ` for **Everyone**. Removing a message
  removes its shortcut with it, and the messages after it move up, each with its own shortcut.
- **After the game**: 6 sentences at most, each up to 200 characters, sharing one shortcut, **Send
  the after-game sentences**, none by default. One press while a game runs (a gg as it ends, for
  example) has winer type them into the game's chat for everyone, in order: each its own message
  after `/all `, a sentence too long for one message in several. It types as the quick messages do,
  so **Type in the game** below has to be on, and it types only while the game's window is already
  in front, stopping as soon as it is not. Between every two messages (the pieces of a long sentence
  too) it waits for the last chat box to close (0.6 s), then for **Between sentences**, 0.1 s by default, 0.1 to 3 s (the game's chat may
  drop sentences sent too close together, so raise it if any go missing). Outside a game (the
  lobby, champ select, the end-of-game screen), with **Type in the game** off, or with no sentence
  written, nothing goes, and **Activity** says why. The 3-second spacing below does not apply to it.
- **Random lines**: one a row, 100 at most, each up to 200 characters. **Send a random line to the
  team** and **Send a random line to everyone** send one at random, never the same line twice in a
  row. In champ select both go to its chat; in a game, with **Type in the game** on, the first types
  into the team chat and the second types the line after `/all ` into the chat everyone sees. While
  there is no line to send (none of your own, and the online library off), a line here says so.
- None of these shortcuts can share a combination with the shortcut that brings up winer, the one
  that sends the callout, [the phrases'](#champ-select-phrases) or one another. They work while
  winer's window is hidden, and what a press did is noted in **Activity** on the overview: sent
  whole, sent in part, or not sent and why; a quick message is named by its number. In a game, a
  line too long for one message goes out as several.
- One press of a shortcut sends one line; holding it down sends nothing more. A press while the
  last line is still going out (still posted to champ select, still typed in a game, or waiting
  for the last line's chat box to close) sends nothing and is not queued, and **Activity** says
  "the last line is still going out".
- Two sends are at least 3 seconds apart, quick messages, random lines and champ-select phrases
  alike, so that a burst of them does not flood the chat and get you reported; with
  [Custom spacing](#custom-spacing) on, the interval you set instead.
- **In-game sending**: its **Type in the game** is off by default. With it on, a press in a game
  makes winer type on the keyboard's behalf at once: the `Ctrl`, `Alt`, `Shift` or `Win` still held
  is lifted for you rather than waited for, and each message's text goes in in one go, by the same
  rules as [Lines in game](/en/guide/automation#lines-in-game). While winer does not run as
  administrator, this says that a game started from WeGame drops its keys and offers **Restart as
  administrator**.

Abusing other players in a game can get you reported, muted or banned. winer only sends what you
chose to send; the consequences are yours.

### Custom spacing

**Quick chat › Custom spacing** is experimental and off by default; off, two sends are at least 3
seconds apart. With **Use a custom spacing** on:

- One press of a shortcut still sends one line.
- Two sends are at least the **Interval** apart instead, 0.1 to 3 seconds, 0.5 by default, counted
  from the end of one line to the start of the next. Quick messages, random lines, champ-select
  phrases and a trade's automatic lines all keep it: a press within that interval of the last line
  sends nothing, and "less than … s since the last line" in **Activity** names it.
- In a game two lines are at least 0.6 seconds apart anyway: the next line is typed only once the
  last one's chat box has closed. With a shorter interval, the line pressed waits until then; a
  press while it waits or is typed sends nothing, and **Activity** says "the last line is still
  going out".
- Whether champ select's chat limits or drops lines sent that close together is not measured.

Flooding the chat easily gets you reported, and the account muted or banned. You use it at your own
risk.

### Online library

**Quick chat › Online library** downloads the library of the open project
[祖安语录](https://github.com/cndiandian/zuanbot.com) (Apache-2.0): 1676 Chinese lines once cleaned
up, in two sets, **Mild** (口吐芬芳, 682 lines) and **Strong** (火力全开, 994). They are crude and offensive,
and sending them can get you reported, muted or banned; winer neither writes nor checks them.

- It downloads only after you press **Download** and then **I understand, download** in the
  confirmation. winer never downloads it by itself, and the installer does not carry it.
- The file has to be exactly the one winer knows (checked by its SHA-256), or nothing is kept. It
  comes from jsDelivr's mirrors first and from GitHub when they all fail, through the system proxy.
- After the download **Use the online library** is still off: you turn it on and choose a set, or
  both. Then a random line's shortcut picks from your own lines and these; quick messages stay as
  they are. Every new download has to be turned on again.
- **View and edit** opens the downloaded library: **Mild** and **Strong** listed apart, 50 lines a
  page, with a search. Every line can be changed or removed in place, and a field above adds one.
  Changes are saved at once and only to your copy; a line repeated within a set is kept once, and
  a line holds 200 characters at most. Once you have changed it, the panel says **edited**.
- **Remove** deletes the downloaded library and turns **Use the online library** off. An edited
  library asks first, since your changes go with it; downloading it again brings back the original
  lines.

## Champ-select phrases

The **Champ-select phrases** tab of the **Quick chat** page (a **Phrases** page of its own up to
0.0.24) keeps the phrases champ select sends one teammate and what goes out around a trade, set
apart from the quick messages and random lines.

In champ select every teammate other than you has a menu of quick phrases beside them on the Live
game page. Choosing one posts it to champ select's chat with that teammate's seat and champion
filled in, for instance to ask the player in seat 5 for their champion:

```text
P5, may I play Aurelion Sol? Thank you!
```

The phrases are edited on the **Champ-select phrases** tab: 20 at most, each up to 200 characters, with
`{seat}` (P1 to P5), `{champion}` (that teammate's champion) and `{name}` (their name; empty where
it is hidden, and the brackets around it go with it). Removing all of them brings the default back.
Before sending, winer checks that it is still the same champ select and that the player is your
teammate, so a menu left open into the next game sends nothing to the wrong player.

**Send to the teammate you asked to trade**, in the **Champion trades** panel, is the phrases' shortcut, none by
default. In champ select, click Trade in the client on the teammate whose champion you want, then
press it: winer posts the first phrase to champ select's chat with that teammate's seat and champion
filled in, without its window open. With no trade asked, one already answered, the last line still
going out, or less than 3 seconds since the last line (the interval you set, with [Custom spacing](#custom-spacing) on), it
sends nothing, and **Activity** on the overview says why. It cannot
share a combination with the shortcuts that bring up winer, send the callout or send quick chat.

Two switches in the same panel send a line around a trade by themselves, both off by default:

- **Send when you ask to trade**: in champ select, when you click Trade on a teammate in the client,
  winer posts the first phrase to champ select's chat with that teammate's seat and champion filled
  in, as the shortcut above does.
- **Thank them once the trade goes through**: once a trade you asked for has gone through and your
  champions are swapped, winer posts the **Thank-you**, by default "Thanks, P5!". It takes the
  phrases' `{seat}`, `{champion}` (the champion you got) and `{name}`; left empty, it is the default.

Each goes to a teammate once per champ select: asking again after a cancel does not post the phrase
a second time, though that trade is still thanked once it goes through. Lines in champ select's chat go out at
least 3 seconds apart (the interval you set, with [Custom spacing](#custom-spacing) on), quick chat and phrases alike: within 3 seconds of the last line a press sends
nothing, and an automatic one waits out the rest rather than being dropped, and **Activity** lists each one
sent. Only your own click on Trade sets them off: a trade a teammate asks of you, and pick-order or
position swaps, send nothing.

## ARAM bench

In ARAM and Hextech ARAM the champions on the bench are listed at the top of the page: choose one
and you swap; while it is still on its cooldown, winer keeps trying until it comes free. While rerolls remain, **Reroll** sits on the
right. Wishlist champions carry a star. With **Take wishlist champions** enabled under **Automation › Bench**, winer tries to take a better wish early by default.
With **Wait for the client**, this version only suggests the best remaining wish here. The suggestion does not mean the cooldown is over. You decide whether and when to click the portrait. Your own change of champion takes precedence for the rest of champ select.

## Pick suggestions

In Summoner's Rift ranked and normal champ select, once you have a lane and until you lock in, three
champions are suggested above the teams, each with why:

- **Beats / Loses to**: an enemy already locked in appears in the champion's lane matchups, with its
  win rate against that enemy.
- **Tier 1–5**: the source's standing for it (OP.GG gives one, Tencent 101 does not).
- **Your games in the lane**: how many games you played it in this lane lately, and won; only the
  Tencent shards' history says which lane a game was.
- **On your pick list**: it is on the list in **Automation › Auto-pick a champion**.

The candidates are your pick list for the lane (then Any lane) and the five champions you play most
there; banned and locked champions, and those a teammate picked or showed, never appear. The
suggestions are shown only: winer hovers and locks nothing for them. **Pick suggestions** in
[Automation › Builds](/en/guide/automation#builds) turns them off.

## Builds

In champ select, the build of the champion you hover or lock in sits under the analysis; while the
game runs, switch to winer to see the one you are playing. Without a game, choose a champion and a
mode at the bottom of the page. The panel has sections:

- **Items**: starting items, boots, core items (three together) and late options, each with its
  pick rate and win rate.
- **Runes**: the most played pages with their pick rate, win rate and games. **Use these runes**
  writes the page to winer's own rune page and makes it current; the rules are in
  [Automation](/en/guide/automation#runes-and-summoner-spells).
- **Spells**: the usual pairs. In champ select, **Take these spells** takes them at once; a spell
  you already hold stays on its key.
- **Skills**: the max order and the points for the first 15 levels.
- **Matchups** (Summoner's Rift): the opponents the champion beats most and loses to most; the win
  rate is the champion's own against them.
- **Augments** (Arena, Hextech ARAM): grouped as prismatic, gold and silver, best first, with a
  filter by name. Hextech ARAM shows each augment's grade (S to C); Arena shows the average place and
  the share of first places, because wins do not count there. What an augment does comes from
  ARAM.GG (it can be turned off in **Automation › Builds**). Augments are picked in the game, so this
  section opens first while the game runs.

A section without numbers is left out; Hextech ARAM, for one, has no rune page and no spell
statistics, so Apply my setup automatically and the client's runes panel handle the spells alone
there, the recommendation coming from the client's own recommended pages; putting it up at
lock-in takes **Use the recommendation without a setup of mine**. On Summoner's Rift a switch on the right changes the lane; with no lane assigned (blind pick,
a lookup), the lane the champion is played in most comes first.

In champ select, a **My setup** bar sits above the panel: **Save as my setup** keeps your current
rune page and spells as the champion's setup for this mode, which winer sets up first once the
champion is locked in while [Apply my setup automatically](/en/guide/automation#runes-and-summoner-spells)
is on for this mode; once one is saved, the button reads **Update my setup**, and **Apply my setup**
and **Back to recommended** join it. With **Builds**
off in [Automation](/en/guide/automation#builds) the panel is hidden, and the bar stays.
See [My setup](/en/guide/automation#my-setup).

### Where the numbers come from

The panel's heading names the source and the patch, for example "Data: Tencent 101 · 16.19", and
the games behind the numbers.

| Mode           | Source                                                                                   |
| -------------- | ---------------------------------------------------------------------------------------- |
| Ranked, Normal | Tencent's 101 statistics from the League app (the Chinese servers), or OP.GG (the world) |
| ARAM           | OP.GG, or off                                                                            |
| Hextech ARAM   | Tencent's League app, and ARAM.GG when that does not answer; the fallback can be off     |
| Arena          | OP.GG, or off                                                                            |
| Other modes    | no build numbers                                                                         |

All of these are switched in [Automation › Builds › Data sources](/en/guide/automation#builds). OP.GG's terms do not allow
automated collection, and ARAM.GG asks programs not to read its data files; if that matters to you,
switch the row off. With ARAM's or Arena's source off, that mode's panel only says the source is
switched off, and in ARAM the recommended runes and spells set up at lock-in come from the client's
own recommended pages; with
the Hextech fallback off, only Tencent's numbers are used.

These are public statistics from third parties and can lag a patch; in a patch's first days, when
there are none yet, the previous patch's are used. When a source does not answer, the panel says so
and offers **Retry**. Items and augments the client does not know (from another patch, say) are left
out. winer reads the numbers of the champion on screen only, keeps them for a few hours, and never
reads other champions ahead. With **Apply my setup automatically** on, or the client's runes panel showing,
champ select also reads the recommendation once for the champion you hover or lock in, and only
that one. With **Builds** off in **Automation**, the panel is hidden and nothing is fetched.

### Writing the item set

**Write the item set** in **Items** writes the items as the champion's item set, named after the
champion ("winer · Jhin"), which the in-game shop lists. One written in champ select is there in
that game; one written after the game started, from the next game. Writing it by itself, and removing it, are in
[Automation](/en/guide/automation#item-sets).
