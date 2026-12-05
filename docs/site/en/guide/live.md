# Live game and callout

The **Live game** page lists your party in a lobby, analyses both teams in champ select and while the game runs, with the [build](#builds) of your champion, and empties once the client is back on its home screen, leaving the champion lookup.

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

Choose a name to open that player's history. When both teams are known, a switch at the top right
moves between them.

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
is gone, as WeGame's own match details worked. The shortcut has no combination by default: set it
in **Settings › General**, where it can also show the panel from one press to the next.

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
- A game started from WeGame runs as administrator, and winer must too to hear keys in it. With this
  shortcut set and the client running as administrator, winer asks Windows once to restart it as
  administrator; it never raises its own rights.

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
- Two sends are at least 3 seconds apart, quick messages, random lines and champ-select phrases
  alike, so that a burst of them does not flood the chat and get you reported; with
  [Hold to repeat](#hold-to-repeat) on, the interval you set instead.
- **In-game sending**: its **Type in the game** is off by default. With it on, a press in a game makes winer type on the
  keyboard's behalf, by the same rules as [Lines in game](/en/guide/automation#lines-in-game). While
  winer does not run as administrator, this says that a game started from WeGame drops its keys and
  offers **Restart as administrator**.

Abusing other players in a game can get you reported, muted or banned. winer only sends what you
chose to send; the consequences are yours.

### Hold to repeat

**Quick chat › Hold to repeat** is experimental and off by default. With **Repeat while held** on:

- One press still sends one line. Holding down the shortcut of a quick message, a random line or
  [the phrase](#champ-select-phrases) sends its line again every **Interval** after the last one
  went out, until you let go. A quick message and the phrase send the same line each time; a random
  line is picked afresh each time, never the same twice in a row. The callout's shortcut never
  repeats.
- **Interval** is 0.1 to 3 seconds, 0.5 by default, counted from the end of one line to the start
  of the next. While the switch is on it also replaces the 3-second spacing: single presses,
  repeats and a trade's automatic lines all keep it, and "less than … s since the last line" in
  **Activity** names it.
- In champ select the lines go straight to its chat, with next to no delay; before each next line
  winer checks that the shortcut is still held, and sends nothing more once it is not. In a game
  each line is typed first, then the chat box has to close (0.6 seconds at least) before the next
  one, so a line takes about a second however short the interval; two separate presses, or another
  shortcut, keep the same 0.6 seconds.
- With the client running as administrator and winer not, Windows keeps winer from reading the key
  you hold, so in champ select a hold may send one line only (not measured); restarting winer as
  administrator lets it repeat.
- While you hold the shortcut in a game, its `Ctrl`, `Alt`, `Shift` or `Win` stays down. winer does
  not wait for them (see [Lines in game](/en/guide/automation#lines-in-game)) but lifts them before
  its first `Enter`, and never presses them again: until you let go, the game reads the ones you
  still hold as up. So once it stops, let go of them before you press other keys; pressing the same
  shortcut again works as usual.
- It stops at the first of these: you let go of the shortcut; a line does not go out (not in champ
  select or a game, the game's window not in front, missing rights, nothing to send, the client
  refusing it), and **Activity** says why; champ select or the game ends; you turn the switch off or
  change that shortcut; or it has been held for 60 seconds.
- The first line is noted in **Activity** as a single press is; the ones after it are not, one by
  one, but a line that did not go out is noted with its reason.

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
filled in, without its window open. With no trade asked, one already answered, or less than 3
seconds since the last line (the interval you set, with [Hold to repeat](#hold-to-repeat) on), it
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
least 3 seconds apart (the interval you set, with [Hold to repeat](#hold-to-repeat) on), quick chat and phrases alike: within 3 seconds of the last line a press sends
nothing, and an automatic one waits out the rest rather than being dropped, and **Activity** lists each one
sent. Only your own click on Trade sets them off: a trade a teammate asks of you, and pick-order or
position swaps, send nothing.

## ARAM bench

In ARAM and Hextech ARAM the champions on the bench are listed at the top of the page: choose one
and you swap at once, without the client's cooldown. While rerolls remain, **Reroll** sits on the
right. With a wishlist set in **Automation › Bench**, a wishlist champion that ranks above the one
you hold is taken by itself; wishlist champions carry a star.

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
**Settings › General** turns them off.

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
  ARAM.GG (it can be turned off in **Settings › General**). Augments are picked in the game, so this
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
off in **Settings › General** the panel is hidden, and the bar stays.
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

All of these are switched in **Settings › General › Data sources**. OP.GG's terms do not allow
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
that one. With **Builds** off in **Settings › General**, the panel is hidden and nothing is fetched.

### Writing the item set

**Write the item set** in **Items** writes the items as the champion's item set, named after the
champion ("winer · Jhin"), which the in-game shop lists. One written in champ select is there in
that game; one written after the game started, from the next game. Writing it by itself, and removing it, are in
[Automation](/en/guide/automation#item-sets).
