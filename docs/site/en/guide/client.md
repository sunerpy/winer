# In-client

The client plugin brings part of winer into the League client's own interface. It is loaded by
[Pengu Loader](https://github.com/PenguLoader/PenguLoader), an open-source tool that loads plugins
into the client's interface. winer ships it; there is nothing else to install.

## Set up by itself

The first time winer connects to the client, it:

1. puts the Pengu Loader it ships in winer's own data folder and activates it with a `version.dll`
   link in the client folder, the way Pengu Loader activates itself. Windows lets only an
   administrator create such a link, so the first activation needs administrator rights once (see
   the next section);
2. installs winer's plugin, which then updates with winer. The client's interface loads the plugin
   only as it starts, so after each update of the plugin winer reloads the interface once more, as
   in the next step, once the client is idle;
3. reloads the client UI once, after the client has finished signing in and while it is idle (no
   lobby, queue, champ select or game), so the plugin starts at once, and brings the client's window
   back up afterwards. While the client is busy it waits, through a few games if need be, and reloads
   once you are back on the home screen; if the client closes before that, the plugin starts with its
   next launch. Reloading restarts only the client's interface process; your sign-in is not affected.

Pengu Loader's own welcome window and start-up notices do not appear. If Pengu Loader is already
installed, winer keeps using yours and only installs the plugin. If the client folder already has a
different `version.dll`, winer leaves it alone and the **In-client** page says so.

Pengu Loader 1.2 (still a test build) takes over the client's start through the registry's IFEO
instead. When winer finds another program launching the client that way, the **In-client** page
names it and warns that both loaders may load; by default winer still links its own. If you use
1.2, turn on **Work with Pengu Loader 1.2** (experimental, off by default): winer then links no
loader of its own, writes nothing into the configured folder and keeps up only a link the client
has already, and the in-client features may be off meanwhile.

## The first activation needs administrator rights

Activating Pengu Loader creates a link in the client folder, and Windows lets only a program running
as administrator create one. So the first time, if winer is not running as administrator, it asks
to restart as administrator by itself: choose **Yes** in the User Account Control prompt, and the
activation completes once winer has restarted and connected to the client again.

If you chose **No**, the **In-client** page says that administrator rights are needed, and
**Restart as administrator** asks again. Once the link exists, winer keeps using it when it runs
without administrator rights and does not ask again.

When the client itself runs as administrator (the Tencent client does when WeGame starts it), winer
has already asked for those rights to connect to it, so the activation asks nothing more.

## What you see in the client

<ScreenFigure src="/screens/pick-card.webp" width="1600" height="901" alt="Champ select in Hextech ARAM: in the team list on the left, a line of winer's pills under each name (tier, WeGame career games and win rate); with the pointer on one player's row, their card shows beside it: tier, title, side, rank and form score, win rate and KDA over the last 46 games, games on this champion, WeGame career and mastery, and the tier's quip; on the right winer's runes and summoner spells panel: the current setup, My setup, the client's recommended spells, the augment ratings and recommended items. Player names are covered." caption="The pointer on a player's row shows their card beside it; the runes panel sits at the bottom right." />

- **Teammate panel in champ select**: a line of coloured pills under each teammate's name in champ
  select: tier, recent win rate ("Last 48 60%") and KDA. Once a teammate picks or hovers a champion,
  the last two give way to that champion's: their games and win rate with it in the recent games
  ("This champ 8 63%") and their mastery level ("Mastery 32"). Under 5 games with the champion the
  pill gives the count alone ("This champ 1"), not a win rate: one game is 100% or 0%, which says
  nothing. A high win rate is green, a low one red. The party number, on your own line the side
  you are on, and a note of text alone come after the first two pills. A teammate you marked
  ([Player marks](/en/guide/settings#player-marks)) has a stripe in the mark's colour at the start
  of their row and the mark as the first pill, and winer's panel at champ select's top right lists
  the teammates you marked; a teammate whose name ranked champ select hides is no different. The
  client never shows anyone of the other team. With "Highlight and alert in the client" off on the
  **Player marks** page, the client shows no mark and no note at all. The line has little room:
  what does not fit is cut with "…", and the tier and the first figure always show. Point anywhere
  on the teammate's row in the team list (their name, their champion, the line or the space
  between) and their card shows beside it at once: name, mark, tier, title, side and party, rank and
  ranked record, form score, four figures, and the tier's quip; it goes when the pointer leaves,
  and has everything the line cut. The client's own buttons in the row, such as the trade icon,
  stay the client's: the pointer over one shows no card, and a click on one does what the client
  does. The pointer can move from the row into the card (it waits
  0.3 s before it goes; crossing the rows of the teammates below on the way does not swap it for
  theirs), and the pin at its top right holds it. Unpinned, the card takes the pointer
  only on its pin and its foot: a press or the wheel over the rest of it reaches the client under
  it, and the card goes. A pinned card stays, shows every text whole, and does not go on a click
  elsewhere, a scroll, or a switch to another window for a screenshot. Press the pin again to let
  it go, or ✕ to close it; it also closes as champ select ends or the teammate's row goes. One
  card is pinned at a time: pinning another replaces it, and a history card opens over it. Its
  foot, Click for their full history, does what a click on the row does. Teammates whose names ranked champ select hides get the line
  and the card too. Where the client's team list cannot be found, a compact panel shows the same,
  and pointing at a teammate in it shows the card as well. A click on the row (but on the client's own
  buttons in it; the pointer turns into a hand where a click opens the history), or on a teammate
  in the panel, shows their history: see **Recent games inside the client** below. The card's four
  figures are:
  - **Last N win rate**: its label says how many games it counts ("Last 44 win rate"), and under
    it are the mode and the streak ("ARAM · 2W streak").
  - **KDA**: the average over those games.
  - **This champion**: only the games with the champion among those, not every game the player has
    had with it. From 5 games on it shows the win rate, with the scope and the wins and losses under
    it ("Last 44 ARAM: 8 games · 5W 3L"); under 5 it shows the count ("1 game", over "Last 44
    ARAM: only 1 · 0W 1L"); with none, "Last 44 ARAM: none".
  - **Mastery**: level, points and when they last played the champion.
- **Bench clicks**: in ARAM, a click on a bench champion in the client swaps it in; while it is
  still on its cooldown, winer keeps trying until it comes free. Its switch, **Bench clicks at any
  time in the client**, is in [Automation › Bench](/en/guide/automation#bench), beside the wishlist.
- **Friends' games in the friends list**: in the client's friends list on the right, a friend in a
  game gets a line under their name with the mode and how long the game has run, counted by the
  second; friends in one game or one party carry a stripe of the same colour on the left.
- **Lobby members' form**: in a lobby, recent win rate, KDA and form score above each member's
  banner. A click on that line or on the member's picture shows their history: see **Recent games
  inside the client** below. A compact **Lobby** panel at the client's top right lists the same for
  each member: on the lobby screen, and on the client's other screens such as the store and the home
  page. Its members open their history too, and a click on its title folds it; it is hidden while
  the match-found prompt shows. A member you marked has the mark before that line and after their
  name in the panel.
- **Recent games inside the client**: a click on a player in the lobby or in champ select opens a
  card beside them in the client, with no need to switch to winer's window. At the top are their
  rank, recent win rate, KDA, form score and streak (in champ select also their tier and title);
  below are their last 10 games (without custom games while the History page hides them), each with
  the champion, the result, the mode, kills / deaths / assists and how long ago it was. When the
  games cannot be read, the card says why and offers **Retry**. **Full history in winer** at the
  bottom opens winer's window. `Esc`, the ✕ at the top right or a second click on the same player
  closes the card; it also closes when the client leaves the lobby or champ select, or shows the
  match-found prompt. With this option off, a click on a player opens their history in winer's
  window instead.
- **Runes panel in champ select**: in champ select, a panel at the client's bottom right shows, from
  the top:
  - **Now**: the runes and spells you have now, marked as your setup, the recommendation, or other.
  - **My setup**: its title names the mode and lane the setup is for ("My setup · Ranked · Jungle";
    the mode alone for the one every lane falls back to), and one row shows its runes, spells and
    how many items it holds, with **Apply** to put it up at once. Without a setup, the line says
    what lock-in does.
  - **Recommended**: the recommended runes and spells, each with **Apply**.
  - **Save as my setup** (**Update my setup** once there is one) and **Back to recommended**,
    explained in [My setup](/en/guide/automation#my-setup). Once the champion is yours (locked in,
    or handed out in ARAM), **Update my setup** lights up while the client holds other runes or
    spells than the setup; before lock-in the setup has not gone up yet and it stays unlit, unless
    Apply my setup automatically is off. After **Apply** on a recommended page or
    pair of spells, the line at the bottom asks whether to use it from now on: **Update my setup**
    (**Save as my setup** without one) keeps it.

  A save keeps the items too; back to recommended writes the recommended item set too with
  **Builds** on, and the panel says why where it does not. The panel sits above the client's bottom
  bar, clear of the lock-in, rune and spell buttons. By default every champ select opens with the
  panel unfolded; a click on its title folds it for the rest of that champ select (through champion
  changes and reloads of the client's interface), and the next champ select opens it unfolded
  again. With **Unfold at each champ select** (below) off, it is the other way round: every champ
  select opens with the panel folded, and a click on its title unfolds it for that champ select
  only. Hextech ARAM has no rune page: there the setup's row shows its spells and items, and the
  recommendation the spells, the champion's augment tiers (S to C and how often each is taken, its
  name on hover; Riot's developer policy does not allow showing augment win rates), the core items
  and boots (pick and win rates), and **Write the item set**. Arena has no rune page and shows no
  panel.

- **Unfold at each champ select** (on by default): under the runes panel's switch, and fixed while
  that is off. On, the panel starts unfolded at each champ select; off, it starts folded, and a
  click on its title unfolds it for that champ select only.
- **Hide home-page promotions**: hides the esports pop-up and puts a short note in place of the
  news and events on the client's home page. **Show for now** on the note brings them back until the
  client restarts; with the option off, the home page shows as usual.

<ScreenFigure src="/screens/pick-recent.webp" width="1600" height="901" alt="A player clicked in champ select: winer's card opens in the client with rank, win rate, KDA and form score on top and the last 10 games below, each with champion, result, mode, how long ago, length and kills/deaths/assists, and Full history in winer at the bottom; the runes panel on the right. Player names, in the list and in chat, are covered." caption="A click on a player shows their last 10 games inside the client." />

<ScreenFigure src="/screens/lobby-members.webp" width="1600" height="901" alt="A lobby: win rate, KDA and form score on the member's banner, and winer's Lobby panel at the client's top right with the same for each member. Player names and the friend list are covered." caption="A lobby: each member's form on their banner, and the Lobby panel at the top right." />

Each but the bench clicks (switched in **Automation › Bench**) has its own switch under
**In-client › In-client features** and takes effect at once.

## The plugin needs winer running

The plugin's data comes from winer: it connects only to a port winer opens on your computer, with a
token winer hands it. While winer is not running the plugin shows nothing and the client works as
usual.

## Turn it off

Choose **Turn off the in-client features** on the **In-client** page: winer removes the plugin and
the `version.dll` link it created (a Pengu Loader of your own stays as it is), from the client's
next start. **Turn on the in-client features** brings it back. While it is off, the **In-client
features** panel says at its top that the ones switched on below do nothing, with **Turn on the
in-client features** right there; the bench-click row on the Automation page says so too.
