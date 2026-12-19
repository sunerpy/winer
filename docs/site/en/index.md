---
layout: home
title: "winer: a League of Legends client companion"
titleTemplate: false
description: See every teammate's recent form and tier in champ select, page through anyone's match history, and leave accepting, picking and the opening callout to winer. Windows only, tested on the Tencent client.

hero:
  name: winer
  text: A League of Legends client companion
  tagline: See every teammate's recent form and tier in champ select, page through anyone's match history by name, and leave accepting, picking and the opening callout to winer. Windows only, tested on the Tencent client.
  actions:
    - theme: brand
      text: Install
      link: /en/guide/install
    - theme: alt
      text: Quick start
      link: /en/guide/quick-start
    - theme: alt
      text: GitHub
      link: https://github.com/sunerpy/winer

home:
  facts:
    - term: Runs on
      text: 64-bit Windows 10 or 11, tested on the Tencent client; installs for the current user without administrator rights.
    - term: How it works
      text: Uses only the API the client opens on your computer; never reads the game's memory or changes game files.

  visual:
    desktop:
      light: /screens/live-light.webp
      dark: /screens/live-dark.webp
      width: 1440
      height: 900
      alt: The game analysis during a game, both teams side by side in lane order from top to support, so each row is a matchup; each player's card shows tier, title, rank, win rate, KDA and mastery of the champion, with every recent game below.

  index:
    title: What winer does
    intro: Everything at a glance. Every automation is off until you turn it on, and can be limited to the modes you choose.
    groups:
      - name: In the game
        items:
          - title: Game analysis
            body: Every player on both teams in champ select and in game, with rank (and its ranked record in Summoner's Rift games), recent win rate (in the mode being played), their games and mastery with their champion, KDA and every recent game, sides and parties; once the enemy shows, both teams side by side, lane against lane, in an order you can drag.
            status: available
            link: /en/guide/live
          - title: Tiers and roast titles
            body: By default the team of five is ranked into five Rift tiers, each with a quip; or graded S+ to F on fixed bands, or ranked by horses or names of your own.
            status: available
            link: /en/rating
          - title: Callout
            body: A chat message ranked by tier, sent to the team or to you alone in one click or every game by itself, its first line naming your side and winer.
            status: available
            link: /en/guide/live#callout
          - title: Quick chat
            body: Up to 10 messages of your own, each sent by a shortcut of its own, and a shortcut for a random line of yours; to champ select's chat or typed into a game's.
            status: experimental
            link: /en/guide/live#quick-chat
          - title: Champ-select phrases
            body: One click sends a teammate a quick phrase with their seat and champion filled in; optionally sent by itself when you ask to trade, with a thank-you once it goes through.
            status: experimental
            link: /en/guide/live#champ-select-phrases
          - title: ARAM bench
            body: Swap to a bench champion in one click, taken as its cooldown ends, or let a wishlist do it.
            status: available
            link: /en/guide/live#aram-bench
          - title: Builds
            body: A champion's items, runes, spells, skill order and matchups in champ select, in game and outside a game, and how strong each augment is in Arena and Hextech ARAM.
            status: available
            link: /en/guide/live#builds
      - name: History
        items:
          - title: The whole history
            body: Anyone's games by name, page by page to the first one; the list on the left and the selected game on the right, filtered by mode, result, MVP, champion and time.
            status: available
            link: /en/guide/history
          - title: MVP and feats
            body: Every game marks its MVP and SVP, multikills, Legendary, first blood, the game's leads and AFK players.
            status: available
            link: /en/guide/history#each-game
          - title: This game
            body: A selected game opens on its verdict, with the grade crest, the title and what earned it, the quip, where six figures such as damage, damage taken and gold place in the game, and both sides' kills, gold and towers.
            status: available
            link: /en/guide/history#this-game
          - title: Scoreboard
            body: A score and an S+ to F grade for every player, damage share, damage taken, kill participation, gold and items, the game's best values picked out.
            status: available
            link: /en/guide/history#scoreboard
          - title: Share cards
            body: Personal, full-game and recent-games cards, and one more for up to 10 games you select; copy the image, save it or copy the text, and with WeChat or QQ open, copy and switch to it in one click.
            status: available
            link: /en/guide/history#share-cards
          - title: Player marks
            body: Mark a player Ace, Can't carry or one of three more, with a line of note, kept on this PC; when they join your match again you are told once, and champ select stripes a marked teammate's row in the client.
            status: available
            link: /en/guide/settings#player-marks
      - name: Automation
        items:
          - title: Accept matches
            body: Accepts the match for you, after a wait you choose.
            status: available
            link: /en/guide/automation#match-found
          - title: Pick and ban
            body: Picks and bans by position from your own lists, skipping what is banned, taken or shown by a teammate.
            status: available
            link: /en/guide/automation#champion-pick-and-ban
          - title: Back to the lobby
            body: Returns to the lobby when the game ends, ready for the next one.
            status: available
            link: /en/guide/automation#after-the-game
          - title: Runes and summoner spells
            body: Save the runes and spells you made as your own setup, and it goes up once the champion is locked in; without one, the recommendation can go up instead. In champ select a panel at the client's bottom right switches them in one click.
            status: available
            link: /en/guide/automation#runes-and-summoner-spells
          - title: Item sets
            body: Once your champion is locked in, writes its build as an item set, changing only winer's own.
            status: experimental
            link: /en/guide/automation#item-sets
      - name: Client and tools
        items:
          - title: Client plugin
            body: winer ships Pengu Loader and sets it up by itself; teammates' form, tiers and titles appear in the client's champ select, and bench champions swap on a click.
            status: available
            link: /en/guide/client
          - title: Status and message
            body: Switch between online, away and invisible, edit your status message, restart a stuck client interface.
            status: available
            link: /en/guide/settings#tools
          - title: Five themes
            body: Light, Dark, Graphite, Hextech and System, eight accents, the tray and start with Windows.
            status: available
            link: /en/guide/settings#settings

  steps:
    title: From install to the first callout
    items:
      - title: Install
        command: irm https://github.com/sunerpy/winer/releases/latest/download/install.ps1 | iex
        body: Run it in PowerShell; the installer runs only once it matches SHA256SUMS. Or download the installer and run it.
      - title: Connect
        body: Sign in to the client, then open winer. When the Tencent client runs as administrator, winer asks to restart the same way; choose Yes. The client plugin is set up next, by itself.
      - title: Enter champ select
        body: The Live game page lists every teammate's form and tier; "Send to team" posts the callout.

  shots:
    history:
      light: /screens/history-light.webp
      dark: /screens/history-dark.webp
      width: 1440
      height: 900
      alt: The history page with the profile strip and the filter bar on top; on the left the paged game list, each game with its result, MVP or SVP, mode, time, feats, kills/deaths/assists, score and grade; on the right the selected game, where This game shows the grade crest, title, quip and six figures with their places in the game, followed by both sides compared and the scoreboard.
    share:
      light: /screens/share-light.webp
      dark: /screens/share-dark.webp
      width: 1440
      height: 900
      alt: Share this game, with the full-game card's preview on the left, opening on the player's grade crest, title and quip, then Performance, Both sides and every player of both teams; on the right the Personal and Full game cards, the Show my name and Show other players' names switches, the text to copy, and the copy and save buttons.
    rating:
      light: /screens/rating-light.webp
      dark: /screens/rating-dark.webp
      width: 1440
      height: 900
      alt: The rating settings, seven schemes, the roast titles switch and the basis of every rating.

  privacy:
    title: Where data goes
    intro: winer has no account and needs no login. It sends its author's statistics server usage statistics with no game account or game in them; these are all the places it connects to.
    sendsLabel: Sends
    modes:
      - name: The client on your PC
        sends: the local credentials the client generates
        detail: Reads your summoner, games and history, and carries out the automation you turned on.
      - name: Your region's match-history server
        sends: the access token the client got at sign-in
        detail: Pages through match history; without it, the client's latest 20 games.
      - name: The Tencent League app, OP.GG and ARAM.GG
        sends: the champion, mode, lane and patch
        detail: Public statistics for the build panel, for the champion on the Live game page only; can be turned off.
      - name: ARAM.GG and GitHub
        sends: plain web requests
        detail: What Hextech ARAM's augments do (can be turned off), and checking for and downloading updates.
      - name: jsDelivr and GitHub
        sends: a plain web request
        detail: Only when you press download, the online library quick chat can use.
      - name: winer's statistics server
        sends: a random install id, winer's and Windows' version numbers, the display languages, whether the client is connected
        detail: Counts how many PCs use winer and how many still run each version; keeps no IP, deletes a PC's records 180 days after it was last seen, and cannot be turned off.
---

<HomeIndex />

<HomeSteps />

<SplitBlock proof="screen" shot="history">

## Anyone's history, page after page

The Tencent client's own API returns the latest 20 games only. winer asks the region's match-history
server page by page instead, so it reaches the first game. The list is on the left and the selected
game on the right, filtered by mode, result, MVP, champion and time.

Every game marks its MVP, SVP and feats: double to penta kills, Legendary, first blood, the game's
leads, and players the game marked AFK. Select one and its verdict comes first: the grade, the
title, the quip and where six figures place in the game; below are both sides compared and the
full scoreboard with every player's score.

[Match history and feats](/en/guide/history) · [How rating works](/en/rating)

</SplitBlock>

<SplitBlock proof="screen" shot="share" flip>

## A good game, sent as an image

The personal card carries the grade, the title, the quip and where six figures place in the game;
the full-game card adds both sides compared and every player of both teams under the player's own
verdict; the recent-games card sums up the games the filters leave. Select up to 10 games for one
more card of their own.

Copy the image, save it or copy the text; with WeChat or QQ open, one click copies the image and
switches to it, and `Ctrl` + `V` in the chat window sends it. A card never shows a `#tag`, a game
ID or a note, and names can be left off.

[Share cards](/en/guide/history#share-cards)

</SplitBlock>

<SplitBlock proof="screen" shot="rating">

## Tiers with a sense of humour, and every rule written down

By default the team of five is ranked from Rift Demigod to Pure Workhorse, each tier with a quip,
and a teammate on three wins in a row is called the Patch Champion. Rather not compare? Rift grades
rate each player S+ to F on fixed bands.

Recent form, the game score, every title's rule and every feat's rule are written out in the
settings and in these pages; nothing is guesswork.

[How rating works](/en/rating) · [Live game and callout](/en/guide/live)

</SplitBlock>

<HomePrivacy />

## Install

::: code-group

```powershell [One command]
irm https://github.com/sunerpy/winer/releases/latest/download/install.ps1 | iex
```

```powershell [A pinned version]
$env:WINER_VERSION = "0.0.1"
irm https://github.com/sunerpy/winer/releases/download/v0.0.1/install.ps1 | iex
```

:::

The script checks the installer against the same release's `SHA256SUMS` and installs silently only
when it matches. You can also download `winer_<version>_x64-setup.exe` from
[GitHub Releases](https://github.com/sunerpy/winer/releases) and run it.
[Install](/en/guide/install) covers verifying, updating and uninstalling.

## Feedback

Report a problem or suggest something: [GitHub Issues](https://github.com/sunerpy/winer/issues), or in
the QQ group winer交流群 (number 1109319256, [invitation link](https://qm.qq.com/q/DV1thxtEWe)).
