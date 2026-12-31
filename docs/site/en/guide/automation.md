# Automation

The rules on the **Automation** page that act for you are off until you turn them on; **Apply my
setup automatically** is the exception, on by default. Each rule's **Modes** decide where it acts:
Ranked, Normal, ARAM, Hextech ARAM, Arena and other modes. Only the modes a rule can act in are
offered: the two ARAMs have no pick or ban phase, and only they have a bench.

The [Builds](#builds) panel is on this page too, on by default: it only shows builds on the Live
game page and picks where their numbers come from, acting for no one. It sits here because **Use the
recommendation without a setup of mine** and **Write item sets** use its numbers.

**By mode** at the top shows only what one mode can use (Builds and Callout always show) and says in
a sentence what will happen there.

## What is in effect

The overview's first line says how many features are in effect and how many need attention, such as
"6 in effect · 2 to fix", the one place in the window that counts them. A feature
counts once at most, in effect or needing attention: one that is on but blocked by another setting
only needs attention. One that is on with its own setup unfinished (an empty champion order, no mode
chosen) counts in neither and says so in grey on its row, such as auto-pick left on by someone who
only plays ARAM. With no client the line reads "6 on, in effect once the client connects"; with
nothing in effect, "No automation or enhancement is in effect", and a click opens the Automation
page. A click on
the line opens the `Ctrl` + `K`
[search](/en/guide/settings#searching-the-settings) on **Needs attention**, then **In effect** (each
with its modes or parameters, a click going to its row), and at the end **Online**, where builds,
augment descriptions and update checks connect to, not counted among those in effect. To see the
shortcuts you set, search for "shortcut". The overview holds no switches: each is on its feature's
own row.

A feature that is on but cannot act says why under its own row, in the warning colour with a
triangle: no **Modes** chosen, an empty champion order or wishlist, **Write item sets** on with
[Builds](#builds) off, in-game typing on with no callout shortcut set, in-game typing on while winer
is not an administrator (with **Restart as administrator** right there), In-client switched off, a
shortcut the system refused, the client changing the status back. When the switch that blocks it is
another row, that row says so too, and links across where the fix is in another panel. The ARAM
source switched off does not block it: ARAM then uses the client's own recommended pages.

The overview's **Activity** keeps the last 30 things winer did or could not do this run; under each,
the setting that made winer do it, a click away. A failure that a setting would have prevented
links in gold to that row instead ("Add", "Set", "Turn on", "View" and its place) or offers
**Restart as administrator**; a reason of timing (too soon, the game's window not in front) names
the source alone. The toasts carry the same links, stay while the pointer is over them, and close
when a link is clicked. The activity lives in memory only: they are gone when
winer restarts, are never written to a file and go nowhere online.

## Match found

- **Auto-accept matches**: accepts the match for you. **Wait before accepting** leaves a few
  seconds in which you can still decline yourself.

## Champion pick and ban

- **Auto-pick a champion**: on your turn, picks the first champion in the **Champion order** that
  can be picked. The order has an "Any" list and one per position; with a position assigned, its own
  list comes first, then "Any". Banned champions, locked ones, the ones a teammate picked or showed,
  and champions you do not own are skipped. A champion you hovered yourself is the one used.
- **Pick mode**: **Lock in** locks the pick; **Hover only** puts the champion up once and leaves the
  rest to you.
- **Show an intent while planning**: shows your pick to the team during the planning phase.
- **When autofilled, use only that lane's list**: on by default. Sent to a lane you did not ask for
  in the lobby, the pick comes from that lane's own list only, never from "Any"; with no list for
  that lane, nothing is picked. FILL asked for, no lane asked for, or a mode without positions never
  counts as autofilled. A champion you hovered yourself is still locked. Your seat in champ select
  says **Autofilled**.
- **Auto-ban a champion**: on your ban turn, bans the first champion on the ban list that can be
  banned; a champion a teammate picked or showed is never banned. A champion you chose to ban
  yourself is the one banned.

## Builds

This panel only shows builds on the Live game page and picks where their numbers come from; it does
nothing for you. **Use the recommendation without a setup of mine** and **Write item sets** below use
its numbers. Up to 0.0.27 it was in the settings dialog's **General**.

- **Builds** (on by default): shows the [build panel](/en/guide/live#builds) on the Live game page,
  from public statistics by the Tencent League app, OP.GG and ARAM.GG; off, it is hidden and nothing
  is fetched. While it is off, **Write item sets**, if on, writes nothing, and both rows say so.
- **Pick suggestions** (on by default): three champions suggested in Rift champ select, see
  [Pick suggestions](/en/guide/live#pick-suggestions); shown only, nothing is picked for you.
- **Data sources**: where each mode's numbers come from, see
  [Where the numbers come from](/en/guide/live#where-the-numbers-come-from).
  - **Summoner's Rift data**: Tencent 101 (the Chinese servers) or OP.GG (the world).
  - **ARAM data**, **Arena data**: OP.GG, or off.
  - **ARAM.GG when Tencent has no Hextech numbers**: off, only Tencent's numbers are used.
  - **Augment descriptions from ARAM.GG**: fetches what Hextech ARAM's augments do from ARAM.GG;
    off, augments show their name and icon only.

With Builds off, Pick suggestions and the first four data sources cannot be changed; the augment
descriptions do not depend on it.

## Runes and summoner spells

- **Apply my setup automatically** (on by default): once your champion is locked in, the
  [setup you saved](#my-setup) for it in this mode goes up: its runes and summoner spells, and the
  items saved with it as the champion's item set (see [Item sets](#item-sets)). A champion without
  a setup gets the recommendation only with **Use the recommendation without a setup of mine** on
  (below), and is left as it is otherwise. The two ARAMs have no lock-in, so it happens each time
  your champion changes (a bench swap, a reroll). A champion held throughout is set up once, so a
  change you make afterwards stands; in ARAM, one swapped away and back gets back what you changed
  for it (see the next item). Hextech ARAM has no rune page, so only the spells are set up there.
  Arena has no rune page and gives everyone the same spells, so it is not one of the modes. Up to
  0.0.27 this switch was **Set up runes and summoner spells**, off by default; the update turns it
  on for everyone, also where it was off. The recommendation stays on where both switches were on,
  and goes off everywhere else.
- **What you changed yourself is kept**: in one champ select, runes or spells you change yourself
  count for the champion in hand then (declared, hovered or locked in, before the lock as well as
  after it); a change made while no champion is in hand (in blind pick before you click a champion,
  in draft before any declaration) counts for the first champion that becomes yours, and that one
  only. A change counts for its champion only: a champion picked after it is set up as usual, and in
  ARAM the spells you took for one champion do not carry over to the next. When winer sets a
  champion up:
  - Where the client still holds your change, it stays as it is; only the other half is set up, and
    the activity feed says which half was yours.
  - Where it no longer does (in ARAM, the champion swapped away and back, another champion's setup
    up meanwhile), what you made for this champion goes back up: the rune page you used is made
    current again where it still holds those runes, else those runes go on winer's page; the spells
    go back to the two you took. The activity feed says what of yours was put back. Only a half you
    made nothing for takes your setup or the recommendation, and so does a rune page you had not
    finished, which cannot go back up.

  For the runes winer watches the current page: making another page current, or changing the runes
  on it, is your change; what winer wrote is not. Going back to what winer wrote after a change of
  yours, runes or spells alike, is your change too. The client keeps a temporary page with its
  recommended runes for the champion in hand when there is no page to use, and makes it over for
  the next champion; that is not taken for yours either. Runes and spells you put up with **Apply**,
  **Apply my setup** or **Back to recommended**, in the panel or on the Live game page, stay too once
  the champion is locked in, and what you changed of that half before is dropped: it
  does not go back up, not even after a swap away and back. Whether the client changes the rune page
  or the spells by itself in champ select, beyond its temporary page, is not measured on a live
  client yet.

- **Connected after champ select began**: when winer connects to the client with champ select
  already under way (newly started, restarted or updated), a champion already locked in is not set
  up: its runes, spells and item set stay as they are, since nothing tells whether what the client
  holds is yours. A champion not locked in yet is set up once it is; what you changed on it before
  winer connected, winer cannot know, and it goes as usual. When the connection drops and comes back
  in the same champ select, winer goes on where it was: a champion set up is not set up again, one it
  had not got to before the drop is set up once it is back, and what you changed still stays.
- **Where the recommendation comes from**:

  | Mode           | Recommended runes and spells                                                        |
  | -------------- | ----------------------------------------------------------------------------------- |
  | Ranked, Normal | Tencent 101, for your assigned position; OP.GG instead in **Builds › Data sources** |
  | ARAM           | OP.GG; the client's own recommended pages with that source off                      |
  | Hextech ARAM   | spells only, from the client's own recommended pages: the mode has no rune page     |
  | Other modes    | no recommendation: only your own setup goes up                                      |

  When the numbers cannot be read, or with [Builds](#builds) off, the client's own recommended pages
  are used.

- **Use the recommendation without a setup of mine** (off by default): on, a champion without a
  setup gets the recommended runes and spells once it is locked in, and so does the half a setup
  lacks (one that holds only spells, say). Off, only your own setups go up: a champion without one,
  and the half a setup lacks, are left as they are. It acts only with **Apply my setup
  automatically** above on: with that off, both rows say so, and this one links back to it.
- **The rune page**: winer uses one page, named after the champion ("winer · Jhin" for Jhin), and
  rewrites it each time. Without one it creates it while there is room; without room it only writes
  over the temporary page the client made for the champion in hand, never one of your own pages.
  Where neither can take it, the spells are still set and the activity feed says why the runes were
  not.
- **Spells**: a spell you already hold stays on its key: Flash on F stays on F.
- **My setups: N**, **Manage** and **Clear my setups**: how many setups you saved; **Manage** opens
  the **My setups** dialog to see, change and delete them one by one (see
  [Managing my setups](#managing-my-setups)); **Clear my setups** deletes them all.
- **Last-game setups of older versions**: up to 0.0.24, winer noted the runes and spells of every
  game as it started; they are neither noted nor used any more. While that file is on your PC, a row
  here offers **Delete**.

Each setup is noted in **Activity** on the overview, saying where the runes and the spells came
from, for example "Set up runes (recommended) and summoner spells (my setup) for Jhin"; what of
yours was put back, as "Put back the runes you changed yourself for Jhin"; a failure says why.
Nothing is posted to chat.

### My setup

When the recommendation is not how you play a champion, change its runes and spells in champ
select, then press **Save as my setup** above the build panel on the Live game page, or the same
button in the [runes panel](/en/guide/client#what-you-see-in-the-client) at the client's bottom
right. Once there is a setup, the button reads **Update my setup** and rewrites it with the runes
and spells the client holds now; where the setup shown on the Rift is the one saved with no lane,
the update is saved as this lane's own and the lane-less one stays. A setup is kept per champion
and mode, and on the Rift per lane as well; one saved with no
lane assigned serves every lane. It stays on this computer. Say Hextech ARAM recommends Flash and
Mark (the snowball), and you take Flash and Ghost instead and save: from then on that champion gets
Flash and Ghost in Hextech ARAM. In Hextech ARAM a setup keeps no runes; elsewhere, saved while the
rune page is not a full one, it keeps no runes either: at lock-in the runes are then left as they
are, and follow the recommendation only with **Use the recommendation without a setup of mine**
on.

The items are saved with the runes and spells: where winer wrote an item set for the champion in
this mode and lane during this champ select, the set as the client holds it now is saved, so if you
edited it in the client's item-set editor, the edited set is what is saved. Otherwise (the client
holding only winer's sets of another mode or lane, or of earlier games, included), the setup the
panel shows keeps its items where it has some (the one saved with no lane, which every lane falls
back to, included), and one without takes the recommended build of the moment for this mode and
lane (with **Builds** on), or none where there is no recommendation either. To take the recommended
build instead, press **Write the item set** in the Live game page's build panel (**Items**) first
(in Hextech ARAM the client's runes panel has the same button), then **Save as my setup**: the
save keeps the recommended set written a moment before. Deleting the setup and saving again may not do it:
where winer wrote an item set in this champ select, the save takes that set back from the client,
and where a setup with no lane is saved, it takes that one's items. After winer restarts, an item
set it wrote before the restart no longer counts as written in this champ select. No item set is written in
other modes, and no items are saved there. Once the champion is locked in, in a mode where **Apply
my setup automatically** is on, the saved items go up as the champion's item set, without the
experimental **Write item sets**.
Whether the client keeps the identifier winer finds its set by (its `uid`) once the set is edited
in the client's editor is not measured on a live client yet.

Saved setups can be seen, given other spells, copied to another mode or lane, updated from the
client and deleted from **Manage** on the "My setups: N" row; see
[Managing my setups](#managing-my-setups).

- **Apply my setup** (in the client's runes panel, **Apply** on the setup's row): sets up the saved
  setup at once, writing its items as the item set where it has some (not in other modes). When the client's list of item sets is full, the runes and spells
  still go up; only the items do not, and winer asks you to delete some item sets in the client.
- **Back to recommended**: deletes the setup the panel shows and sets up the recommended runes and
  spells at once. With **Builds** on, in a mode item sets are written in, the recommended build for
  this mode and lane goes up as the champion's item set too; with **Builds** off, in other modes, or
  where no recommended build came back, the item sets stay as they are and the result says why.
  When the client's list of item sets is full, the runes and spells still go up and only the items
  do not. When that was a lane's own setup in Ranked or Normal and one saved with no lane remains,
  that lane uses the lane-less one from then on; the panel shows it, and a second press deletes it
  too.
- Each button acts on what the panel showed when you pressed it: if champ select changed before
  (another champion or lane, say), winer changes nothing and asks you to press again.

### Managing my setups

**Manage**, on the "My setups: N" row, opens the **My setups** dialog, listing every
[setup of yours](#my-setup) by champion: the champion's icon and name, the mode (with the lane on ranked and normal games, **Any lane** for one
saved without an assigned position), the runes (the keystone and the two styles' icons), the
summoner spells, the items (in the item set's blocks) and when it was saved. With none saved, the
dialog says how to save one.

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

**Clear my setups**, on the same row, deletes them all at once.

## Item sets

- **Write item sets** (experimental): once your champion is locked in, writes the items of the
  [build](/en/guide/live#builds) as the champion's item set: starting items, boots, core items and
  late options, each named with the source and patch. Off by default and not recommended yet, still an
  experiment: a set written in champ select is in that game's shop, one written after the game
  started only from the next game.
- **The items of my setup**: where the champion's [own setup](#my-setup) holds items and **Apply my
  setup automatically** is on for the mode, those items go up once it is locked in, not the
  recommendation, and the switch above is not needed; the activity feed says "Wrote the items of my
  setup as Jhin's item set". A setup without items changes nothing: the recommended set goes up only
  with the switch above on, in the modes it covers. Other modes, whose map winer does not know, get
  nothing.
- When winer connects to the client after champ select began, a champion already locked in gets no
  item set, as with its runes and spells (see [Runes and summoner
  spells](#runes-and-summoner-spells)).
- A champion keeps one of winer's item sets per map, named after the champion: Ranked and Normal
  share Summoner's Rift and the two ARAMs the Howling Abyss. Your own item sets stay as they are.
- winer keeps only the 20 item sets it wrote last. The client's list holds about 64 KB of item sets,
  so as it fills up winer removes its own oldest first; when your own item sets fill it, nothing can
  be written and winer asks you to delete some in the client.
- The recommended set needs [Builds](#builds) on; the items of your setup do not.
- **Remove winer's item sets**: removes every item set winer wrote, and only those.

## Callout

- **Send in champ select automatically**: sends the callout from
  [the game analysis](/en/guide/live#callout) once every teammate's history has loaded.
- **Send after a delay** (on by default): waits **Wait after champ select opens** (1.5 s by default,
  10 s at most) after champ select opens before sending; when the history takes longer, the callout
  goes as soon as it is in. Leaving champ select, or switching the callout off, during the wait
  cancels it for that champ select.
- **Send to**: the team chat, or only you.
- **Include myself**: whether your own line is in it.
- **Callout style**: **Rich** (the default) puts the tier's emoji first (👑 for the best tier, 💀 for
  the worst) and adds the title and the quip; **Compact** gives each player one short line, seat,
  tier, win rate, KDA, form and name in the same order, to compare at a glance. Emoji show in the
  client's chat only; lines typed in a game have none.
- **Rating scheme**: the tier names come from **Settings › Rating**; **Open settings** goes there.
- **Opening line** and **Line template**: the first line is always the side and "winer rating", and
  the opening line follows them (left blank, nothing does). The template takes these placeholders:
  `{emoji}` the tier's emoji, `{standing}` the tier, `{seat}` the place in your team's list in champ
  select (P1 to P5, from the top), `{name}`, `{champion}`, `{games}`, `{winRate}`, `{kda}`, `{score}`
  the recent-form score, `{title}` and `{quip}`. Blank uses the chosen style's default, which names
  the seat and the player rather than a champion that can still change; a live preview shows the
  result. The Chinese default uses seat, tier and data columns and omits free-form names, titles and
  quips so the client filter cannot join them (see [How rating works](/en/rating#callout)).
  A custom template may still use every placeholder.
- **Shortcut to send the callout**: none by default. Once set, pressing it in champ select posts the
  callout to the team chat, as **Send to team** on the Live game page does; in a game, with
  **In-game sending** on, it types the in-game lines chosen below into the game's team chat. It
  works while winer's window is hidden, and what it did is noted in **Activity** on the overview;
  pressed while the last line, the callout's or a [Quick chat](/en/guide/live#quick-chat) line, is
  still going out, it sends nothing, and **Activity** says "the last line is still going out". It
  is set the way the shortcut that brings up winer is (see [Settings](/en/guide/settings)); it cannot
  share a combination with that one, nor can the [Quick chat](/en/guide/live#quick-chat) page's
  shortcuts ([champ-select phrases](/en/guide/live#champ-select-phrases)' one included) share one
  with either.

### Lines in game

The game's own chat has no API in the client, so the only way in is to type like a player. With
**In-game sending** on (it is off by default), pressing the callout's shortcut in a game makes winer
type on the keyboard's behalf: `Enter` opens the team chat, a line goes in, `Enter` sends it, line
by line, and a line too long for one message goes out as several.

- With the game's window in front, Windows' system shortcuts do not reach winer, so while a game
  runs winer also listens for your combinations (the shortcuts that bring up winer, send the callout,
  send quick chat and show match details) through a keyboard hook: only with the game's window in front, and only an
  exact one of those combinations, is a press winer's, and that press no longer reaches the game.
  Every other key goes to the game untouched, and winer keeps no record of it. The hook goes as the
  game ends.
- It types only while the game's window is already in front; winer never brings the game there.
  The moment the game's window leaves the foreground, typing stops, and what was typed stays in
  the game's chat box unsent.
- It starts typing as you press the shortcut, without waiting for `Ctrl`, `Alt`, `Shift` and `Win`
  to come up: before each `Enter` (the one that opens the chat and the one that sends) and before
  the text, winer lifts whichever of them is held at that moment, one you press while it types
  included, and never presses them again. `Enter` with `Shift` held opens the chat to everyone, and
  `Ctrl`, `Alt` and `Win` turn letters and `Enter` into shortcuts, so they come up first. Pressing
  a shortcut such as `Ctrl` + `1` again with `Ctrl` still held sends as usual rather than being
  skipped for the held `Ctrl`; the spacing between two lines still applies. Until you let go,
  Windows reads the ones you still hold as up: to level up with `Ctrl` + `Q` after a line, release
  `Ctrl` and press it again first, or the game may get a bare `Q`. Other keys held from before the
  shortcut (Space for the camera, Tab for the scoreboard, or one of F13–F24 that some mouse or
  keyboard software keeps down) are not lifted and do not repeat into the line.
- Close the chat box before pressing the shortcut: with it open, the first `Enter` sends whatever it
  already holds.
- Each message's text goes in in one go: from opening the chat to sending takes about a quarter of
  a second, and a line too long for one message waits for the chat box to close (0.6 s) between
  its messages. Keys you press meanwhile may still end up in the message being typed.
- When the game runs as administrator, winer has to as well to type into it: Windows does not let a
  program send key presses to a window with more rights than its own, and says nothing, the keys
  are simply lost. A client started from WeGame runs as administrator, and so does the game it
  starts. winer checks before it types, types nothing when its rights fall short and says in
  **Activity** that it needs to run as administrator. With in-game sending on and a shortcut set (the
  callout's or one of [Quick chat](/en/guide/live#quick-chat)'s), winer asks once to restart as administrator
  when it connects to a client that runs that way; once a run at most, and not again after **No**.
  While winer does not run as administrator, **In-game sending** also offers
  **Restart as administrator**.
- Key presses another program sends to the game are third-party input and may break the game's
  terms of service; you use it at your own risk.

**Whose lines to type** decides what one press types:

- **Enemies** (the default): the enemy to watch and the one to go after, three lines at most. Your
  teammates heard about themselves in champ select, and every line typed is one more you wait
  through.
- **My team**: one line per teammate in the same team-list order as champ select; **Include myself** applies
  here too.
- **Both**: the enemy lines, then your team's.

Each line typed holds your keyboard for about a second, so one press types six lines at most: your
team's first line and five teammates fit exactly; with **Both**, the teammates that do not fit (the
later seats) are left out.

The two enemies are chosen this way:

- **Enemy to watch**: the best rated of the enemies above the middle of the scheme.
- **Enemy to go after**: the worst rated of the enemies below it.

A scheme that ranks the team splits around its middle tier: in Rift five the first two tiers are
above the middle and the last two below; for Rift grades, B and C are the middle. Without such an
enemy the line is left out, and with neither the enemy lines say nothing. Players whose history is
hidden, did not load or holds no games take no part. Modes without sides, such as Arena, have no
in-game lines.

In the game the champions are settled and are how players tell each other apart, so the defaults
name the champion alone (in 【】 in Chinese), without name or seat; where the champion is not known,
the name stands in. All three lines can be rewritten (**Enemy to watch**, **Enemy to go after** and
**Each teammate**) with the template's placeholders; `{champion}` is the champion the player plays
and `{seat}` their place in their team's list. With **Both**, one press types, for example:

```text
[Enemy · Red side] winer rating
Watch Kha'Zix: Rift Demigod, 65% in 50 games, KDA 4.6
Go after Yasuo: Pure Workhorse, 35% in 50 games
[My team · Blue side] winer rating
Rift Demigod: Ahri, 60% in 50 games, KDA 4.1, form 7.4 [Patch Champion], the other team is filing a boosting report
Human Turret: Lee Sin, 55% in 50 games, KDA 3.6, form 6.8 [Reliable Teammate], absurdly steady: carries and survives
```

In the compact style a teammate's line reads "Human Turret [Lee Sin] | 55% | KDA 3.6 | form 6.8".

A live preview shows what one press types, with your own recent form.

## After the game

- **Return to the lobby**: goes back to the lobby when the game ends, ready to queue again.
- **Claim rewards automatically**: claims the rewards that need no choice when winer connects to
  the client and after each game. The switch is in [Tools › Rewards](/en/guide/settings#rewards).
  Both wait 3 s on the post-game screen first; if you close the client meanwhile, neither goes, and
  nothing is noted as failed.

## Bench

- **Take wishlist champions**: in ARAM and Hextech ARAM, winer watches the bench for champions that rank above the one you hold. The **Wishlist** holds up to 20 champions, best first. If you hold a champion that is not on it, any wishlist champion ranks higher.
  - **Swap timing › Try early** (default): as in earlier versions, winer tries to swap as soon as it spots a better wish. If someone else takes it, winer looks for the next one. Upgrading keeps your switch, modes and list.
  - **Swap timing › Wait for the client**: the current client data does not reliably tell winer whether you can take a specific champion now. In this mode winer sends no automatic swap requests. **Live › Bench** suggests your highest-ranked remaining wish that outranks the champion you hold. The suggestion changes or clears when someone takes it. It does not mean the cooldown is over. Clicking the portrait still requests a swap immediately.
  - Cooldowns in **Try early**: a champion that came onto the bench just now (rerolled or swapped there), and you after a
    swap of your own, wait 3 s; with champion cards, a teammate's card stays theirs while the cards
    are revealed, and the bench is held 3 s more after that (Riot's rules, not measured on the
    Chinese servers). Meanwhile the client answers OK and moves nothing, so winer times its
    requests: one a second before, every 0.15 s for 1.5 s as the cooldown ends, then every half
    second; a swap counts once the session shows the champion in your hand. At most 40 requests a
    champion and 100 a champ select, none in the last second of a phase.
  - In **Try early**, while the cards are revealed, a champion still not taken after 3 requests past its cooldown
    (perhaps a teammate's card) waits while the next on the wishlist is tried, and is tried again
    once finalization begins.
  - Your choice wins: nothing is taken before you are dealt a champion; once you change the one you
    hold yourself (a reroll, a bench click in winer or the client, a trade), winer takes no more
    wishlist champions for the rest of that champ select. With champion cards, picking one of your
    own cards while they are revealed does not count; your wishlist still applies.
- **Bench clicks at any time in the client** (under **Clicking the bench in the client**): in ARAM, a
  click on a bench champion in the client swaps it in; still on its cooldown, winer keeps trying
  until it comes free. It ignores the modes above and acts only where there is a bench; it needs
  [In-client](/en/guide/client) on, and while In-client is off or the loader is not active, the row
  says why and links to **In-client › Status**. This separate switch can hide the client’s cooldown overlay. Turn it off before champ select if you want to see the original indicator and use the client’s own controls. Up to 0.0.27 it was on the In-client page.
