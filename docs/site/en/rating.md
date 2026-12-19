# How rating works

winer rates players in three places:

- **Game analysis**: in champ select and in game, each player gets a tier from recent form, with a
  title and a quip.
- **Callout**: the same tiers, titles and quips, written into the chat.
- **Scoreboard**: every player of every game gets a score and a grade, and the game's MVP, SVP and
  roast titles are marked.

The formulas are winer's own, written in
[`rating.rs`](https://github.com/sunerpy/winer/blob/main/crates/core/src/rating.rs) and
[`tiers.ts`](https://github.com/sunerpy/winer/blob/main/app/frontend/src/lib/tiers.ts); they do not
reproduce the client's, WeGame's or another tool's ratings. The scheme and the titles switch are in
**Settings › Rating**.

## Recent form (0–10)

Recent form reads how each game was played, not only wins and KDA: the score of every one of the last
50 games (see one game's score, below), averaged with weights, then read as a place among players. 5.0 is the average player, 9.0 better than nine in ten.

### Which games

- The newest 50 games played against other players. Custom games (the practice tool included) and
  games against the computer are left out and take no place among the 50. Which games are against
  the computer is the client's own queue catalog's word: queues in its co-op vs AI category, and
  queues whose type names the computer as the opponent (Doom Bots, for one); the tutorial counts as
  well.
- Remakes among the 50 are shown, and count toward no win, KDA, streak or form.
- In champ select, in game and in a lobby only the mode being played counts, never mixed with
  another: Summoner's Rift (ranked, normal, quickplay) apart from ARAM (classic and Hextech), Arena
  and the rotating modes each on their own. With fewer than 50 games of it, the games there are
  count, and the fewer they are the harder they are pulled toward the average; with none, the
  player gets no tier there. The History page reads every mode.
- The games come from the shard's match-history server first, with all ten players of each: the
  newest 50, then 50 further back, until there are 50 games that count as above, 100 games at most:
  older games are not read. Where the server cannot be read (a shard other than
  Tencent's, or the server failing), they come from the client's own list, which holds the
  player's own row of each game only. A Tencent client's list holds 5 games right after signing
  in, 20 a few minutes later, so a form read from it holds fewer than 50.

### Each game's score

- With all ten players known, it is the score the scoreboard shows (healing and shields on
  teammates included), with no offset by position or role: the game score already sets each line
  against what its role usually does, and every position's and every role's average line was
  measured within 0.05 of the whole family's.
- With the player's own row only, the line is set against the average line of the same mode over
  the same minutes, with the same typical ratios and weights, without crowd control and healing
  (the client's records carry neither). That average was measured on the full games of the sample
  below, each game mode apart. It cannot tell a bloody game from a quiet one, so games read that way
  are pulled toward the average harder. In Arena and other modes without an average, such a game
  counts its result only.

### Putting it together

1. **Weighted average**: the newest game weighs 1 and each older one 0.97 times the next, so about
   twenty-three games halve a game's weight. A game in which someone else left or idled (on either side; the
   player's own leaving does not count) weighs 0.4 times as much again.
2. **Pulled toward the average**: `performance = c × weighted average + (1 − c) × average line`,
   with `c = n / (n + k)`. `n` is how many whole games the weights add up to, `(Σw)² / Σw²`, about 42
   for fifty games; `k` is 12 on the Rift and 14 in ARAM, 1.22 times that with the player's own rows
   only. `k` is the square of how far one player's games scatter against how far players' levels
   differ: one player's game scores scatter by about 1.66 (ARAM 1.12) and players' levels by about
   0.49 (ARAM 0.30). The average line is the score of a game's average line: 5.98 on the Rift, 5.99
   in ARAM.
3. **The win rate counts a twentieth**: `raw form = 0.95 × performance + 0.05 × 10 × (wins + 5) /
(games + 10)`. A game's score already holds what wins games (gold, kills, staying alive), so the
   result itself only corrects it, and only after five wins and five losses are added: two wins of
   two count as 58%.
4. **Read as a place among players**: the raw form is set on a normal curve centred on a player with
   an average line in every game and half of them won, as wide as the measured players' raw forms
   spread: 0.390 on the Rift and 0.250 in ARAM, 0.379 and 0.230 with the player's own rows only. The
   share of players below, times ten, is the form: 5.0 the average player, 7.0 better than seven in
   ten, 9.5 better than 95%.
5. **Recent trend**: with ten or more scored games, a tenth of how far the newest five average above
   or below the fifteen before them is added, at most ±0.2.

For reference: on the Rift, fifty games of 5.98 each with half of them won is 5.0; 7.0 in every game
is 9.7, and 5.0 in every game is 0.3.

Every number above was measured. On 5 December 2026, 10,494 games were sampled from the
match-history server of one Tencent shard (Alliance 4, GZ100): Solo/Duo, Flex, Normal, Swiftplay,
ARAM and Hextech ARAM. Each sampled player's newest counted games of one queue, fifty at most and
ten at least, make one history: 151 on Summoner's Rift and 79 in the ARAMs. Only each game's shown
scores, results and AFK marks were kept, no names, ids, champions or times
(`fixtures/sgp/histories-2026-12.json`), and the tests check every constant above against them. The
first version, in November 2026, was fitted on 70 players (30 on the Rift, 40 in Hextech ARAM) and
the score of that time.

## Schemes

| Scheme              | Tiers, best first                                                                                                              | How                  |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------ | -------------------- |
| Rift five (default) | Rift Demigod · Human Turret · Rift Civil Servant · Walking Ward · Pure Workhorse                                               | ranked in the team   |
| Rift grades         | Rift Demigod · Human Turret · Rift Civil Servant · Useful Person · Walking Ward · Rift ATM · Fountain Watcher · Pure Workhorse | fixed bands, S+ to F |
| Horse universe      | Unicorn · Thousand-li Steed · Blood-sweating Horse · Rift Mule · Lame Horse · Pure Workhorse · Cyber Workhorse                 | ranked in the team   |
| Five horses         | Unicorn · Top horse · Middle horse · Bottom horse · Pack mule                                                                  | ranked in the team   |
| Three horses        | Top horse · Middle horse · Bottom horse                                                                                        | ranked in the team   |
| Rift food chain     | King of the Rift · Carry · Holding up · Passenger · Walking ATM                                                                | ranked in the team   |
| Custom              | two to five names of your own                                                                                                  | ranked in the team   |

With fewer than two custom names, the three horses are used.

**Ranked in the team**: players are sorted by recent form, best first, and the k-th (counting
from 0) lands in the tier that `(k + ½) / players × tiers` falls in. Five players in five tiers get
one each, five in three tiers split 2 / 1 / 2, four in five leave the middle tier empty. A player
whose history is hidden or failed to load gets no tier.

**Rift grades** compares nobody: each player's own recent form decides. The form is already a place
among players, so each grade holds a fixed share of them:

| Grade            | S+    | S     | A     | B     | C     | D     | E     | F     |
| ---------------- | ----- | ----- | ----- | ----- | ----- | ----- | ----- | ----- |
| Form             | ≥ 9.5 | ≥ 8.5 | ≥ 7.0 | ≥ 5.0 | ≥ 3.0 | ≥ 1.5 | ≥ 0.5 | < 0.5 |
| Share of players | 5%    | 10%   | 15%   | 20%   | 20%   | 15%   | 10%   | 5%    |

### One player alone

The History page shows a player's tier, title and quip too, worked out as in champ select. Ranking
in the team needs a team, though: one player ranked against themselves always lands in the middle
tier. So with one player alone, the player first takes Rift grades' fixed band, and the eight
grades are then spread in order over the scheme's tiers the way a team is: grade g (S+ is 0) lands
in the tier that `(g + ½) / 8 × tiers` falls in. For the default Rift five:

| Rift grades | S+, S        | A            | B, C               | D            | E, F           |
| ----------- | ------------ | ------------ | ------------------ | ------------ | -------------- |
| Rift five   | Rift Demigod | Human Turret | Rift Civil Servant | Walking Ward | Pure Workhorse |

Under Rift grades the tier is the grade, as in champ select. Under the other schemes the same
player's tier in champ select also depends on the teammates, and can differ from the History
page's.

## Callout

One line per teammate, kept in champ-select order from P1 through P5; an unrated teammate is skipped, and a tier never rearranges the lines. **Callout style** in **Automation › Callout** picks the
default line:

- **Rich** (the default): an emoji before the tier, the title and the tier's quip as well.

  ```text
  {emoji}{standing}: {seat} {name}, {winRate} in {games} games, KDA {kda}, form {score}{title}{quip}
  ```

  ```text
  📢 [Blue side] winer rating
  👑 Rift Demigod: P1 Light in the Dark, 60% in 50 games, KDA 4.1, form 7.4 [Patch Champion], the other team is filing a boosting report
  👌 Rift Civil Servant: P2 Rift Sweeper, 50% in 50 games, KDA 2.9, form 5.2 [Business as Usual], not flashy, but every job got done
  ```

- **Compact**: one short line a player, the same fields in the same order and the name last, so
  the lines compare at a glance.

  ```text
  {seat} {standing} | {winRate} | KDA {kda} | form {score} | {name}
  ```

  ```text
  [Blue side] winer rating
  P1 Rift Demigod | 60% | KDA 4.1 | form 7.4 | Light in the Dark
  P2 Rift Civil Servant | 50% | KDA 2.9 | form 5.2 | Rift Sweeper
  ```

`{emoji}` is the tier's emoji: 👑 for the best tier, 🔥 for the others above the middle, 👌 for the
middle, 😅 below it and 💀 for the worst; in Rift grades S+ is 👑, S and A 🔥, B and C 👌, D and E 😅
and F 💀. Emoji show in the client's chat only; lines typed in a game have none.

- The first line names your side and "winer rating", followed by the opening line if you wrote one;
  the rich style puts 📢 before it.
- The Chinese default uses the `seat: tier|win rate|KDA|strength` format and omits player
  names, titles and quips. Champ-select seats already identify the players, and removing free-form
  text prevents the client filter from joining 上等马 with a name such as 会跑路的防御塔. The window
  and in-client panel still show those details; a custom template may still include them.
- `{seat}` is the teammate's place in your team's list in champ select, counted from the top: P1 to
  P5 (1L to 5L in Chinese). A line names the seat and the player, not the champion: champions can
  still change during champ select, seats do not.
- `{title}` is the recent-form title in brackets, empty without one; `{quip}` is the tier's quip.
  Every tier of the built-in schemes has one (Rift five has three per tier in Chinese), picked per
  player and per game: the same throughout one champ select, likely another the next game. Custom
  names have none.
- The line template and the opening line are edited in **Automation › Callout**, with these
  placeholders: `{emoji}` `{standing}` `{seat}` `{name}` `{champion}` `{games}` `{winRate}` `{kda}`
  `{score}` `{title}` `{quip}`. A template of your own is used in either style. It can still use
  `{champion}`: the champion the teammate has picked or shown when the callout is sent. A
  placeholder in 【】, 「」, () or [] that has no value takes its brackets with it.

### Lines in game

In a game, the callout's shortcut (with **In-game sending** on) talks about two enemies by default,
rated as teammates are:

- **Enemy to watch**: the best rated of the enemies above the middle of the scheme; within a tier,
  the higher recent-form score.
- **Enemy to go after**: the worst rated of the enemies below the middle; within a tier, the lower
  score.

A scheme that ranks the team splits around its middle tier: of five tiers the first two are above
the middle and the last two below; of three, only the first and the last count. In Rift grades,
S+, S and A are above the middle, D, E and F below, and B and C are ordinary form. Without such an
enemy the line is left out. **Automation › Callout** can make it talk about your team or both
instead: one line per teammate, in the tier champ select gives them. The defaults:

```text
Watch {champion}: {standing}, {winRate} in {games} games, KDA {kda}{title}
Go after {champion}: {standing}, {winRate} in {games} games
{standing}: {champion}, {winRate} in {games} games, KDA {kda}, form {score}{title}{quip}
```

The first two are about the enemies, the third is the line for each teammate; in the compact
style a teammate's line is `{standing} [{champion}] | {winRate} | KDA {kda} | form {score}`. The enemy lines open
with the enemy's side and "winer rating", for example "[Enemy · Red side] winer rating"; your
team's with "[My team · Blue side] winer rating". In a game the champions are settled and are how
players are told apart, so the defaults name the champion alone, or the name where the champion is
not known; `{name}` and `{seat}` are still there, `{seat}` being the player's place in their team's
list.

## Roast titles

Turning off **Settings › Rating › Roast titles** hides both kinds below, and leaves `{title}` empty
in the callout.

### Recent-form titles (game analysis and callout)

Five games at least. A title leans the way the tier beside it does: a tier above the middle only
ever gets praise, only one below it a roast, and the middle tier one about how the player plays. The
middle is the one the in-game callout uses, above.

Kills, deaths and assists a game are set against the same mode's average player: an ARAM game holds
about twice the Rift's kills and deaths and over three times its assists, so ten deaths are a lot on
the Rift and ordinary in ARAM. The averages come from the games WeGame scored: 5.1 / 5.2 / 7.5 a player a game on Summoner's Rift, 11.1 / 11.1 / 25.6 in both ARAMs.
"×1.3" below means 1.3 times that average. Modes without an average (Arena and others) take no part
in these, and they are read only from five such games or more.

The first rule of the tier's own that holds; failing those, the rules for any tier, then how steady
the games were; failing those too, the last row. "Swing" is how far the game scores scatter around
the player's own average, against an ordinary player's (the measured players' median), from 8 scored
games.

| Tier             | Rule                                              | Title                                                      |
| ---------------- | ------------------------------------------------- | ---------------------------------------------------------- |
| above the middle | three wins in a row or more                       | Patch Champion                                             |
| above the middle | deaths ×0.65 or fewer                             | Rift Immortal                                              |
| above the middle | kills ×1.35 or more                               | Kill Collector                                             |
| above the middle | assists ×1.3 or more                              | Teamfight Engine                                           |
| above the middle | two games in three won, over 8 or more            | Serial Winner                                              |
| the middle       | three wins in a row or more                       | Patch Champion                                             |
| the middle       | three losses in a row or more                     | Ranked Philanthropist                                      |
| below the middle | three losses in a row or more                     | Ranked Philanthropist                                      |
| below the middle | kills ×0.55 or fewer, deaths ×1.1 or more         | Esports Bodhisattva                                        |
| below the middle | deaths ×1.3 or more                               | Grey-screen Regular                                        |
| below the middle | kills and assists both ×0.65 or fewer             | Teamfight Spectator                                        |
| below the middle | a third of the games won or fewer, over 8 or more | Rift Tourist                                               |
| any tier         | kills and deaths both ×1.2 or more                | One-for-one Trader                                         |
| any tier         | assists ×1.2 or more, kills ×0.85 or fewer        | Rift Philanthropist                                        |
| above the middle | swing 0.87 times an ordinary player's or less     | Rock Solid                                                 |
| at or below it   | swing 1.11 times an ordinary player's or more     | Slot Machine                                               |
| none of those    | above / at / below the middle                     | Reliable Teammate / Business as Usual / Along for the Ride |

### Game titles (scoreboard)

Damage share, damage taken and gold are counted within the team. Kills, deaths and assists have bars
per mode, the ARAMs' in brackets, set where as few players reach them: ten deaths or more are one
Rift player in twelve but two ARAM players in three, and only eighteen are as rare there. The first
rule that holds:

| Rule                                                                                      | Title               |
| ----------------------------------------------------------------------------------------- | ------------------- |
| at most 1 kill (ARAM 4), at least 8 deaths (15)                                           | Esports Bodhisattva |
| no deaths (at most 3), at least 10 kills plus assists (35)                                | Rift Immortal       |
| bottom carry (bottom lane, damage share 18% or more), at most 2 deaths, 25% of the damage | Alive Means Damage  |
| bottom carry, at least 9 deaths                                                           | De-carry            |
| lost, with 30% of the damage or more                                                      | The Dean            |
| won, with under 12% of the damage                                                         | Missing Piece       |
| at least 10 kills and 10 deaths (18 and 18)                                               | One-for-one Trader  |
| at least 10 deaths (18)                                                                   | Grey-screen Regular |
| KDA 5 or more, under 15% of the damage                                                    | KDA Keeper          |
| 30% of the team's damage taken or more                                                    | Human Turret        |
| 24% of the team's gold or more, under 17% of the damage                                   | Rift Banker         |
| 17% of the team's gold or less, 25% of the damage or more                                 | Self-made Carry     |
| at least 10 assists (31), three times the kills                                           | Rift Philanthropist |
| kill participation under 35%                                                              | Solo Player         |

Remakes and teams of one earn no title.

## Game score (0–10) and grade

The game score first reads what role each player played in this game, then sets each part of their
line against the game's average, and that against what the role, and the champion played as it,
usually reach. The same numbers mean one thing from a tank and another from a marksman, and the
same champion built another way is read as another role.

### The role of a line

The roles are the client's six: tank, support, mage, assassin, marksman, fighter. The roles the
client lists for the champion are the prior; this game's items and damage are the evidence:

1. **On Summoner's Rift the position comes first**: the one the match-history server records; else
   the role-bound slot (each lane's quest and its reward; boots there are the bottom lane's); else a
   support item makes it the support position. A support's position is a support whatever the
   champion and the build.
2. **Too little bought**: every item is priced by its stats, in seven groups (ability power, attack
   damage, critical strike, attack speed, lethality, defence, support stats); under 3,000 gold in all
   (less than one finished item), the line plays its champion's first role.
3. **A build entirely of one kind**: 5,000 gold or more all of one kind (all defence, all ability
   power, all critical strike…) that none of the champion's listed roles plays makes the line that
   kind, so a champion built all defence is a tank. A champion whose first role is support is not
   read this way.
4. **The second role**: where the champion lists a second role and the build clearly leans to it,
   the line plays it: Galio built for ability power is a mage, built to soak a tank. Otherwise the
   first role.

The stats are read in the zh_CN client's words; a client in another language shows none, which
leaves the position rules and the first role. The rules were checked line by line on the sampled
games by the person who wrote them: 98.1% of 359 lines of the 18 champions they were tuned on, and
178 of 180 lines set aside beforehand (179 for the final rules). Of all 104,940 lines, 19.1% play
another role than the champion's first (9,528 at the support position, 9,748 their second role, 738
a build of one kind). The role tags of the history list, the scoreboard and the ability card are
read this way.

### Nine parts

| Part           | A line's value                                                                                                            | Set against                                                         |
| -------------- | ------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- |
| kills, assists | kills, assists                                                                                                            | the game's average                                                  |
| damage         | damage to champions                                                                                                       | the game's average                                                  |
| taken          | damage taken plus damage mitigated                                                                                        | the game's average                                                  |
| gold           | gold earned                                                                                                               | the game's average                                                  |
| crowd control  | kills teammates joined after the player immobilized the champion (the match-history server's `immobilizeAndKillWithAlly`) | the game's average; a game in which any line lacks it leaves it out |
| survival       | `(the game's average deaths + 1) / (deaths + 1)`                                                                          | —                                                                   |
| healing        | healing and shields on teammates (`totalHealsOnTeammates` plus `totalDamageShieldedOnTeammates`)                          | the game's average damage to champions                              |
| vision         | vision score, on Summoner's Rift only                                                                                     | the game's average                                                  |

Crowd control here counts the kills that followed, not how long; the ability card's CC axis is
another figure (see the ability card, below). A part whose game average is under 1 (vision in ARAM,
crowd control in a game where nobody set up a kill) is left out, its weight too.

Each part's ratio r (the line over the game's average) is set against the ratio t the role usually
reaches: `n = min((r + f) / (t + f), 3)`. t is the champion's as that role (on the Rift at its
position); a champion with few such lines leans on the role's, and a role on its mode's. The tables
are kept per game mode: Summoner's Rift's ranked and normal games, Swiftplay, ARAM, Hextech ARAM. f
is half the role's t for crowd control and healing, which many champions barely do, so that a
little less of them does not pull a line down far; it is 0 elsewhere. On the Rift's middle lane,
Galio built as a mage usually reaches 1.07, 1.10 and 1.11 in kills, damage and damage taken, built
as a tank 0.60, 0.87 and 1.40. The typical ratios come from the full games of the sample below
(10,494 games, AFK lines left out).

### Weights

The start is the weights fitted earlier on WeGame's MVPs and SVPs (minions folded into gold); each
role then gives part of them to its own job: a tank 0.10 to crowd control and 0.06 more to damage
taken, a support 0.10 to crowd control, 0.08 to healing and on the Rift 0.06 more to vision, a
fighter 0.0333 to crowd control; a tank and a support count kills less and assists more. These were
set, not fitted. Mages, assassins, marksmen and a line without a role keep the start.

| Summoner's Rift | Mage, assassin, marksman | Fighter | Tank   | Support |
| --------------- | ------------------------ | ------- | ------ | ------- |
| kills           | 0.12                     | 0.116   | 0.042  | 0.038   |
| assists         | 0.09                     | 0.087   | 0.1344 | 0.1216  |
| damage          | 0.09                     | 0.087   | 0.0756 | 0.0684  |
| taken           | 0.05                     | 0.0483  | 0.102  | 0.038   |
| gold            | 0.42                     | 0.406   | 0.3528 | 0.3192  |
| crowd control   | —                        | 0.0333  | 0.10   | 0.10    |
| survival        | 0.19                     | 0.1837  | 0.1596 | 0.1444  |
| healing         | —                        | —       | —      | 0.08    |
| vision          | 0.04                     | 0.0387  | 0.0336 | 0.0904  |

| ARAM and Hextech ARAM | Mage, assassin, marksman | Fighter | Tank   | Support |
| --------------------- | ------------------------ | ------- | ------ | ------- |
| kills                 | 0.0968                   | 0.0935  | 0.0361 | 0.0353  |
| assists               | 0.0968                   | 0.0935  | 0.1265 | 0.1234  |
| damage                | 0.1075                   | 0.1039  | 0.0903 | 0.0882  |
| taken                 | 0.0968                   | 0.0935  | 0.1413 | 0.0794  |
| gold                  | 0.3656                   | 0.3534  | 0.3071 | 0.2998  |
| crowd control         | —                        | 0.0333  | 0.10   | 0.10    |
| survival              | 0.2366                   | 0.2287  | 0.1987 | 0.194   |
| healing               | —                        | —       | —      | 0.08    |

Healing counts for supports only: a support who heals and shields teammates more than usual scores
higher, one who heals less scores lower; nobody else's healing moves their score, nor anyone else's
(healing is set against the game's average damage). The client's own records of a whole game carry
neither crowd control nor healing; there both are left out with their weights, which leaves a tank
and a support two parts fewer. Arena, URF and the other modes without tables read Summoner's Rift's
position-free tables with the Rift's weights, unmeasured.

### The score

`x = Σ w·n / Σ w` is how many typical lines of its own the line was worth. Each role's x is spread
as wide as its family's by `x' = 1 + gain × (x − 1)` (the Rift: tank 1.047, support 1.177, mage
0.998, assassin 0.961, marksman 0.955, fighter 0.937; ARAM: 0.997, 0.966, 1.034, 1.028, 0.987,
0.961) and goes into `10 / (1 + e^(−4 × (x' − c)))` with `c = 1 − ln(1.5) / 4 + the mode's shift`
(the Rift's ranked and normal −0.028, Swiftplay −0.0231, ARAM −0.0091, Hextech ARAM −0.0098). A line
typical in every part (x = 1) scores 6.27 on the Rift, 6.22 in Swiftplay and 6.09 in ARAM; most
lines fall a little short of typical somewhere, so each mode's lines average 6.0. The most is 10.

- **MVP**: the best score on the winning side; **SVP**: the best on the losing side. It needs one
  winning and one losing side. It is decided on the scores as scored, so of two players shown at the
  same tenth the one who scored higher gets it; an exact tie goes to the earlier line. The MVP is marked in the gold of
  winer's logo and the SVP in grey: after the result in the history list, on top of the grade crest
  in **This game**, and after the name on the scoreboard.
- **Game grade**:

  | Grade | S+    | S     | A     | B     | C     | D     | E     | F     |
  | ----- | ----- | ----- | ----- | ----- | ----- | ----- | ----- | ----- |
  | Score | ≥ 9.0 | ≥ 8.0 | ≥ 7.0 | ≥ 6.0 | ≥ 5.0 | ≥ 4.0 | ≥ 3.0 | < 3.0 |

  The game's average player is a B.

- A remake gets no scores and no MVP or SVP.

### Against the previous score

On 10,494 games sampled on one Tencent shard in December 2026, each line's role read from that
game's items. A role's MVP share is its part of all MVPs; close to its share of the lines means the
award favours no role:

| Summoner's Rift | Lines | Mean, before → now | MVP share, before → now | SVP share, before → now |
| --------------- | ----- | ------------------ | ----------------------- | ----------------------- |
| Mage            | 16.8% | 6.12 → 5.98        | 15% → 17%               | 17% → 18%               |
| Fighter         | 27.2% | 6.10 → 5.99        | 30% → 31%               | 29% → 31%               |
| Tank            | 5.3%  | 5.91 → 5.98        | 4% → 5%                 | 4% → 6%                 |
| Marksman        | 20.7% | 6.48 → 5.99        | 32% → 22%               | 29% → 19%               |
| Assassin        | 9.9%  | 6.50 → 5.99        | 13% → 10%               | 12% → 9%                |
| Support         | 20.1% | 5.47 → 5.96        | 6% → 15%                | 8% → 17%                |

| ARAM (both kinds) | Lines | Mean, before → now | MVP share, before → now | SVP share, before → now |
| ----------------- | ----- | ------------------ | ----------------------- | ----------------------- |
| Mage              | 30.5% | 6.01 → 5.99        | 31% → 27%               | 32% → 28%               |
| Fighter           | 22.3% | 5.68 → 6.00        | 20% → 26%               | 19% → 25%               |
| Tank              | 12.0% | 5.77 → 5.99        | 12% → 12%               | 12% → 13%               |
| Marksman          | 22.2% | 5.99 → 6.00        | 25% → 23%               | 24% → 21%               |
| Assassin          | 10.8% | 5.75 → 5.99        | 9% → 10%                | 10% → 13%               |
| Support           | 2.3%  | 6.49 → 5.96        | 3% → 1%                 | 2% → 1%                 |

- Each role's mean in each queue: 5.15–6.62 before, 5.86–6.12 now.
- How far the MVPs stray from who plays (total variation distance): the Rift 0.170 → 0.053 (SVP
  0.128 → 0.053), ARAM 0.039 → 0.051 (SVP 0.038 → 0.048). ARAM supports are 2.3% of the lines, and
  much of what they do shows in their teammates' numbers.
- Telling winners from losers (the chance a winner's line outscores a loser's): the Rift 0.815 →
  0.830, within a game 0.793 → 0.807; ARAM 0.728 → 0.740, within a game 0.706 → 0.719.
- Agreement with WeGame:

  | Games WeGame scored                            | Before: same MVP / SVP | Now: same MVP / SVP   |
  | ---------------------------------------------- | ---------------------- | --------------------- |
  | Summoner's Rift, 126 games                     | 108 (86%) / 105 (83%)  | 97 (77%) / 96 (76%)   |
  | Hextech ARAM, 139 games                        | 110 (79%) / 103 (74%)  | 107 (77%) / 93 (67%)  |
  | Hextech ARAM, 155 games with teammate healing  | 119 (77%) / 110 (71%)  | 105 (68%) / 100 (65%) |
  | Rank correlation of each game's ten, 155 games | 0.853                  | 0.794                 |

  Those games carry no items, mitigation or challenges: they are read with each champion's first
  role and without crowd control. The new score sets each role against its own typical line, so it
  agrees with WeGame less often than before.

## The ability card

The ability card, on the **Overview** page and in the **Abilities** view of the **History** page,
draws a player's newest games of one mode as a radar of seven axes, against winer's own sample of
the same mode and role.

- **Tabs**: Normal (blind pick, queue 430), Swiftplay (480), Solo/Duo (420), Flex (440), ARAM (450)
  and Hextech ARAM (2400), each reading that queue's newest 50 games from the match-history server;
  the client's own list keeps no queue apart, so only Tencent shards have the card, and elsewhere it says the region has no match-history server. It opens on the
  tab of the newest game.
- **Which games**: remakes, games the player was away in and games without a length are left out,
  and no older game takes their place.
- **Role chips**: each game's role is read as in "the role of a line" above, and each chip shows the
  tab's games of its role. The card opens on the role played most there, the chips' order deciding
  between equals. A role is drawn from five games.
- **Seven axes**:

  | Axis                 | What it reads                                                  | Over several games         |
  | -------------------- | -------------------------------------------------------------- | -------------------------- |
  | kills, assists, gold | kills, assists, gold earned                                    | total over total minutes   |
  | survival             | deaths, the fewer the higher                                   | total over total minutes   |
  | damage               | damage to champions                                            | total over total minutes   |
  | defence              | damage taken plus mitigated, as a share of the player's team's | the games' shares averaged |
  | CC                   | seconds of crowd control on enemies (`timeCCingOthers`)        | total over total minutes   |

  Crowd control here is how long one held enemies, another figure than the game score's (kills that
  followed an immobilization). In the sample, kills, survival, assists, damage and gold go with
  winning by 0.12 to 0.47, defence and CC by about nothing: those two say how one plays, not how
  well, and the table marks neither better or worse. The bar under it is the damage mix: physical,
  magic and true.

- **The scale**: a point is a percentile among the tab's reference players: fifty-game averages put
  together from the sample's games of each role, with the measured spread of players' levels, the
  six roles a sixth each; 0 and 100 are the 0.1st and 99.9th percentiles. Under 50 games the games
  played count as they are, and the games not played as the role's sample average leaning a little
  toward the player; the fewer the games, the nearer the average, at a pace each axis' figures were
  measured to need (1.4 to 60.5 games).
- **Sample average**: the dashed line is the role's average in the sample; hovering an axis' name
  shows the figures, as "Damage 812/min · sample average 784", defence as "share of the team's damage
  taken 31%". The sample is the 10,494 games sampled on 5 December 2026 on Alliance 4 (GZ100), 40
  sampled players a tab: winer's own figures, not the whole server's.

  | Tab          | Games | Lines  |
  | ------------ | ----- | ------ |
  | Normal       | 1,546 | 15,247 |
  | Swiftplay    | 1,307 | 12,890 |
  | Solo/Duo     | 1,829 | 18,211 |
  | Flex         | 1,676 | 16,688 |
  | ARAM         | 1,815 | 18,025 |
  | Hextech ARAM | 1,890 | 18,813 |

  A minute of Swiftplay holds 1.7 to 2.2 times blind pick's gold, so it has a tab and a scale of its
  own. Champion changes age the sample, which is to be taken again from time to time.

## Feats

The history list and the scoreboard also mark each player's feats in a game:

| Feat                                                                 | Rule                                                                                                       |
| -------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| Double, triple, quadra, penta kill                                   | the game's best multikill, the highest one only                                                            |
| Legendary                                                            | eight kills or more without dying                                                                          |
| First blood                                                          | took the game's first kill                                                                                 |
| Most kills, assists, healing, gold, CS, damage, damage taken, towers | the most in the game; a tie leads together, and when everyone has the same (none at all, say), nobody does |
| AFK                                                                  | the game marked the player away: left or idled                                                             |

A remake keeps AFK only. The AFK mark comes from the match-history server and the client's own 20
games do not carry it. The game's leads need all ten players, so they are marked only where the
whole game was read; Most healing counts healing done (`totalHeal`, the figure the client shows,
the champion's own healing included), not the healing and shields on teammates a support's score
counts.
