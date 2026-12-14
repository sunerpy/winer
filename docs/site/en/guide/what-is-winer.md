# What is winer

winer is a companion for the League of Legends client, for Windows only, tested on the Tencent
client (the China servers). It reads the API the client itself opens on your computer (the LCU); it
does not change game files or read the game's memory.

It has two parts:

- **The desktop window**: overview, live game analysis, match history, automation and tools. It is
  there whenever the client runs, stays in the tray when you close it, and comes up over a game
  with a shortcut.
- **The client plugin**: loaded into the client's pages by
  [Pengu Loader](https://github.com/PenguLoader/PenguLoader), it shows teammates' form, tier and
  title right in champ select, friends' games in the friends list and the party's recent form in the
  lobby, and makes ARAM bench champions swap on a click. winer ships Pengu Loader and sets it up when
  it connects to the client; it can be turned off.

## What it does

- **Live analysis**: from champ select on, one row per player on both teams: rank, recent win rate,
  KDA and the latest games, the side of the map and premade groups, and a tier, a title and a quip
  for each player from their recent form. See [Live game and callout](/en/guide/live).
- **Friends and parties**: the overview lists the friends in champ select or in a game and for how
  long, friends playing together in one colour; in a lobby, the party's rank and recent form before
  the game starts. See [Live game and callout](/en/guide/live).
- **Match history**: anyone's history by name, page by page to the very first game, filtered by
  mode, result, MVP, champion and time; every game marks its MVP, SVP and feats, a selected game
  shows its verdict and a scoreboard with a score for each player, and games can be shared as
  images. See [Match history and feats](/en/guide/history).
- **Automation**: accept matches, pick and ban by position, post the callout when champ select
  starts, go back to the lobby after a game and take wished-for ARAM bench champions, each limited to
  the modes you choose. See [Automation](/en/guide/automation).
- **Quick chat**: up to 10 messages of your own, each sent by a shortcut of its own, and a shortcut
  that sends one of your own lines at random; to champ select's chat or, in a game, typed into the
  team or the all chat. An open online library is used only once you download it and turn it on.
  See [Quick chat](/en/guide/live#quick-chat).
- **Champ-select phrases**: a quick phrase goes to one teammate with their seat and champion filled
  in, by itself too when you ask them to trade, and a thank-you once the trade goes through, if you
  switch those on; set apart from quick chat. See
  [Champ-select phrases](/en/guide/live#champ-select-phrases).
- **Tools**: switch your status (online, away, invisible), edit your status message, restart the
  client's interface, and claim the rewards the client holds for you in one click. See
  [Tools and settings](/en/guide/settings).

Scores and tiers are winer's own formulas, all written out in [How rating works](/en/rating).

## What it does not do

- No macOS or Linux version.
- It does not read the game's memory, change game files or inject into the game itself; the plugin
  runs only in the client's interface pages.
- It needs no account. It sends usage statistics with no game account or game in them (a random
  install id, version numbers, display languages, whether the client is connected) and keeps no IP;
  where it connects, and what the statistics take and keep, is in [Data and privacy](/en/privacy).

winer is not a product of Riot Games or Tencent and is not endorsed by them.
