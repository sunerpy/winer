# Platform notes

Measured facts the code depends on. Each one was observed on real hardware; where a fact only holds
for one client build or one privilege level, it says so.

## LCU credentials

| fact                                                                                                                                                                                                                                           | measured on                   |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------- |
| The Tencent client writes `LeagueClient\lockfile` but leaves it **0 bytes**. A sibling `lockfile_` is also empty.                                                                                                                              | 16.16 and 16.19, two machines |
| `Riot Client Data\User Data\Config\lockfile` parses as `name:pid:port:token:protocol` but belongs to `Riot Client`; its token gets 401 from the LCU. Check the `name` field.                                                                   | 16.16                         |
| `LeagueClientUx.exe`'s command line carries `--app-port=<n>` and `--remoting-auth-token=<22 chars>`. It is the only source that always works.                                                                                                  | 16.16, 16.19                  |
| The Tencent `LeagueClientUx` runs **elevated** (launched through WeGame). From an elevated caller, `NtQueryInformationProcess(ProcessCommandLineInformation)` with a `PROCESS_QUERY_LIMITED_INFORMATION` handle returns the full command line. | 16.19, elevated               |
| Non-elevated, WMI's `Win32_Process.CommandLine` is null for it and `MainModule` throws, while `QueryFullProcessImageNameW` under `PROCESS_QUERY_LIMITED_INFORMATION` still succeeds.                                                           | 16.16, non-elevated           |
| `--install-directory` in the command line is **GBK mojibake** (`鑻遍泟鑱旂洘` for `英雄联盟`). Derive paths from `QueryFullProcessImageNameW` instead.                                                                                         | 16.19                         |
| 16.16 wrote the launch arguments into `Game\Logs\LeagueClient Logs\<ts>_<clientPid>_<uxPid>_LeagueClientUx.log`; 16.19 writes no Ux log and its `LeagueClient.log` has no token. Do not depend on logs.                                        | 16.16, 16.19                  |
| The LCU listens on the port named by `--app-port`, which belongs to neither process's own netstat listing. Port scanning by process does not work.                                                                                             | 16.16                         |

## LCU behaviour

- TLS: the leaf chains to `riotgames.pem` (Riot Games root, SHA-1 signed root). A name-checked
  rustls handshake against `127.0.0.1` succeeded on 16.16.
- `displayName` is the empty string on Tencent shards. Identity is `gameName#tagLine`; `tagLine` can
  also be empty on some accounts.
- `/lol-chat/v1/me` → `lol` holds string values only (`"level": "30"`).
- Availability (16.19, NJ100): `PUT /lol-chat/v1/me` answers 201 to every value, but only `chat`,
  `away` and `offline` take; the client's own identity then shows 在线, 离开 and 离线. `dnd` is
  ignored (the availability reads back unchanged; the client sets it itself during a game), and
  `mobile` is kept but shown as 在线分组, a group name, not a status. Read the value back to know.
  On GZ100 (16.19.821.7343, 2026-10-06) `online` and `spectating` were kept as well and shown as
  在线 and 正在观战中: whatever the client keeps, it names through the table below.
- zh_CN `champion-summary.json`: `name` is the title the client shows (`黑暗之女`), `description` is the
  short name (`安妮`), `alias` is the English key (`Annie`).
- Ranked: `/lol-ranked/v1/ranked-stats/{puuid}` → `queueMap.RANKED_SOLO_5x5` etc. Unranked is
  `tier: ""`, `division: "NA"`. `NA` means "no division" and is never displayed.
- Match history: `/lol-match-history/v1/products/lol/{puuid}/matches?begIndex=0&endIndex=19` works for
  any public puuid and returns one participant per game. `/lol-match-history/v1/games/{id}` returns all
  ten, also for a game 150 deep. For the **logged-in** player either form can answer
  `400 Error getting match list for summoner` while the other works: on HN10 (16.19) the `{puuid}`
  form failed in the morning and `current-summoner` in the afternoon of the same day. Try both.
- **The list ignores `begIndex` and `endIndex`** (NJ100, 2026-10-05): every range from `0–9` to
  `200–249`, on both path forms, answered with the same cached window, first 5 games and minutes
  later 20. It is one page of the newest games, never more; paging is SGP's (below).
- Sides: a champ-select player's `team` is the side, **1 blue and 2 red**, not "1 own team" (alone
  on a custom lobby's red team, 16.19 NJ100: `team: 2`). `cellId` is not a side: that player's cell
  was 0. During champ select `/lol-gameflow/v1/session` has empty `teamOne` and `teamTwo`; in the
  game the red player is in `teamTwo`.
- **A game's session can list fewer of the user's team than champ select had** (an observation,
  2026-12-22, winer 0.0.30, a Hextech ARAM game, queue 2400): the Live board showed four cards for
  the user's team and five for the enemy's; a later game showed all ten. The board draws every
  entry of `teamOne` and `teamTwo` and drops none on the way, so the session listed four. The
  cause is not measured: no session of that game was captured, so which teammate was missing,
  whether the client lists them later in the game, and whether a game entry can carry
  `obfuscatedPuuid` with `nameVisibilityType` `HIDDEN` as champ select's do, are not known. winer
  adds the missing teammates from the last champ select session (`live::complete_game`), taken
  only where its `gameId` and `queueId` are the game's `gameData.gameId` and `queue.id`; that the
  two ids are equal is assumed (the board's seat order and WeGame's request budget assume it
  too), not captured. When it adds one, its log says
  `teammates missing from the game's session, added from champ select`; when the ids differ,
  `the champ select kept is not this game's`.
- `/lol-game-data/assets/v1/champion-summary.json` (16.19, zh_CN) lists 173 champions and, beside
  them, 72 copies a mode uses: alias `Jade_<Champion>`, id 60000 + the champion's id, names equal
  to the champion's except for 13 still under an older title (`Jade_Galio` is 哨兵之殇). They are
  looked up like champions (their games carry those ids) but are not offered as choices.
- Augments (16.19): a Hextech ARAM game (`KIWI`, queue 2400) carries the picks in each
  participant's `playerAugment1`–`playerAugment6` (four used, zero for an empty slot), in
  `/lol-match-history/v1/games/{id}` and on list pages alike. The client's
  `/lol-game-data/assets/v1/cherry-augments.json` names Arena's and Hextech ARAM's augments
  together (554 rows) with `nameTRA`, `augmentSmallIconPath` and `rarity` (`kSilver`, `kGold`,
  `kPrismatic`); its ids are **strings**. It has no descriptions: those come from ARAM.GG's
  `aram-mayhem-augments.{zh_cn,en_us}.json` (247 entries, tooltip markup with `%i:...%` icon
  tokens and `?` where a value was not resolved).
- Champion mastery lives at `/lol-champion-mastery/v1/{puuid}/champion-mastery`; the
  `lol-collections` path 404s. It answers for **other players** too (the owner's PC, idle client,
  2026-12-01): two players of the owner's newest game (Hextech ARAM) and two challengers, 200 in
  9–79 ms, 102–173 rows of 46–79 KB, one row per champion the player has points with (none with
  zero points); the local player's own (`local-player/champion-mastery`) had 156 rows, 71 KB. A row
  has `championId`, `championLevel`, `championPoints`, `lastPlayTime` (epoch ms), the points to and
  since the level, `championSeasonMilestone`, `milestoneGrades`, `nextSeasonMilestone`,
  `highestGrade`, `tokensEarned` and `puuid`: no games and no wins
  (`fixtures/live/mastery/champion-mastery.json`, the puuid zeroed).
- Others' ranked records (same day): `/lol-ranked/v1/ranked-stats/{puuid}` carries each queue's
  `wins` and `losses` for any player: two challengers read Solo/Duo 263–105 and 317–127, one of them
  Flex Diamond II 71–0. Their `currentSeasonWinsForRewards` (87, 97) is smaller than their wins, so
  the wins are not the split's reward count; which period they span is not measured, so winer does
  not call them this season's. Players without ranked games read `tier: ""`, 0–0 and
  `isProvisional` in every queue. The map also lists `JADE_RANKED_SOLO_5x5` and
  `RANKED_PREMADE_5x5`, and no `CHERRY`; `seasons` gives each queue's `currentSeasonId` (23) and end.
- **Scouting answers outside Clash, with small numbers** (same day, phase `None`):
  `GET /lol-clash/v1/scouting/champions?puuids=["…"]` and `POST /lol-champion-mastery/v1/scouting`
  with the puuids as a JSON array both answered 200 in 82–176 ms, five `topSeasonChampions`
  (`championId`, `gameCount`, `winCount`; the Clash route also `winRate`, `kda`,
  `kdaClassification`), five `topMasteries` and `totalMasteryScore` a player
  (`/lol-platform-config/v1/namespaces/ClashConfig` has `ScoutingEnabled: true`). The two challengers'
  five read 8, 4, 3, 2, 2 and 8, 4, 4, 3, 3 games against 368 and 444 Solo/Duo games, so they are no
  season's champion totals; players without ranked games got five rows of 0 or 1 game. winer does
  not use them.
- Endpoints that 404 on an idle client: `gameflow/v1/session`, `lobby/v2/lobby`,
  `replays/v1/metadata/{id}`. Treat 404 as "absent", not as an error.
- Custom lobby for testing: `POST /lol-lobby/v2/lobby` with `queueId` set to the shard's own Custom
  queue, `isCustom: true` and a `customGameLobby` whose `mutators.id` is the queue's
  `gameTypeConfig.id` (draft 3110/18 and ARAM all-random 3220/21 on HN10, TJ100, NJ100; read
  `/lol-game-queues/v1/queues`, `category == "Custom"`). Then
  `POST /lol-lobby/v1/lobby/custom/start-champ-select`.
- Changing team in a custom lobby: `POST /lol-lobby/v2/lobby/team/{team}` refused every value tried
  (`200`, `two`, `TWO`, `red`, `CHAOS`, `2`, `team2`: 400 `INVALID_REQUEST`) and
  `/lol-lobby/v1/lobby/custom/switch-teams` is gone (404). The lobby's own 加入 button
  (`.custom-game-team-two .member-join-other-team-button`, clicked over the client page's debug
  port) moves the player.
- **There is no reliable way back out of a custom champ select.** On ARAM all-random (3220, 16.19,
  NJ100) `POST /lol-lobby/v1/lobby/custom/cancel-champ-select` answered 204 and changed nothing,
  `DELETE /lol-lobby/v2/lobby` answered 404, and when the timer ran out the game launched; the
  game server then refused `POST /lol-gameflow/v1/early-exit` (463 `REMOVAL_NOT_ALLOWED`) and
  killing the game left the client in `Reconnect`. Use a mode that ends by itself when nobody
  locks in (draft), keep pick automation off or hover-only, and let the timer run out.
- **A hover cannot be taken back with `championId: 0`.** In a custom draft (3110, the owner's PC,
  2026-11-26) a planning intent set with `PATCH /lol-champ-select/v1/session/actions/{id}`
  `{"championId": 202}` stayed through the planning, the ban turn and the player's own pick turn
  (the pick read `championId 202`, in progress): `{"championId": 0}` answered 204 each of the
  ~250 times it was sent and changed nothing. The pick turn's timer still ended champ select back
  in the custom lobby, 96 s after the start, without locking the hover (one run).
- Custom games give **no rerolls**. An all-random custom lobby (3220) still puts the pool's extras
  on the bench for a lone player (two champions on NJ100), so bench swaps can be exercised there.
- The champ-select chat room is the conversation of type `championSelect`; a message posted with
  `type: "celebration"` is stored and shown to this client only.
- A client can lose its party registration: on machine B (2026-10-05, a new account,
  `isNewPlayer: true`) every lobby creation and `POST /lol-lobby/v2/eligibility/self` answered
  `400 CURRENT_PLAYER_PUUID_NOT_FOUND`, `/lol-lobby/v1/parties/player` had an empty registration, and
  the client's own `rcp-fe-lol-parties` logged the same 400 from 162 s after launch. No lobby, so no
  champ select, until the client is restarted; it is not something the helper caused or can fix.
- `POST /riotclient/kill-and-restart-ux` restarts only `LeagueClientUx` and its renderers: the API
  (`--app-port`, served by `LeagueClient`) and an open WAMP socket survive it, the plugin is back
  within seconds, and the window returns **un-minimized** even if it was minimized before.
- **A restart while the client is still signing in leaves the new interface hidden** (the owner's
  PC, a fresh install, 2026-10-06). winer, just restarted elevated, linked the loader and called
  `kill-and-restart-ux` at 19:42:34, 25 s after the client's process started (17 s after its log
  began). The restarted interface logged
  `chat error: Invalid issuer` and Tencent web content `您还没有登录`; the client's backend logged
  `Ux state set to HideAll.` and `Ux state set to Quit.` at the restart and no
  `Ux state set to ShowMain.` in the ten minutes after. PLAY was marked enabled within 4 s, yet no
  click on it reached its handler until 19:47:50, and the interface's working set dropped as if
  its page were in the background. Every restart in QA, the ones above included, had been followed
  by `POST /riotclient/ux-show`, and the client always worked. A restart for a new loader now
  waits, for as long as the client stays open, until chat has signed in (`/lol-chat/v1/me` carries
  `lol`) and the phase is `None`, and `ux-show` follows once the plugin is back on the bridge, or
  after half a minute without it.
- **`GET /help` lists the client's routes** (Tencent client 16.19, 2026-10-07, windows-local):
  `{events, functions, types}`, 1,468 functions, each named by its method and path in Pascal case
  with a path parameter as `By` and its name (`PatchLolChampSelectV1SessionActionsById`). Every
  route winer calls was there under the name `diagnose::function_name` gives it; the names are kept
  in `fixtures/lcu-rest/help-functions.json` (descriptions dropped), which a test checks the routes
  against. The self-check reads this one route and requests none of the others.
- **The item-set list has a size limit** (the owner's account on windows-home, 2026-10-31): the
  client's `GET /lol-item-sets/v1/item-sets/{summonerId}/sets` held 59 sets in 64,881 bytes, 58 of
  them winer's Hextech ARAM sets (1,065–1,187 bytes each), and each `PUT` that added one more set,
  about 66 KB, answered `413` `Content length is too large`. winer now keeps 20 sets of its own,
  the newest, and the list under 60,000 bytes.
- **Champ select's champion trades (交换)** (the owner's ARAM games, 2026-11-03, a read-only recorder
  of `/lol-champ-select/v1/session` every second): `trades` holds one `{id, cellId, state}` for each
  teammate's cell, never the user's own; an id changes whenever the champions do. Captured states:
  `AVAILABLE`, `INVALID` (every teammate with no champion yet, and some with one; why is not
  measured) and `BUSY`
  on two teammates' cells at once while those two trade with each other (1.3 s later their
  champions had swapped). The client's own `/help` (type `ChampSelectSwapState`) lists `ACCEPTED`,
  `AVAILABLE`, `BUSY`, `CANCELLED`, `DECLINED`, `INVALID`, `RECEIVED` and `SENT`.
  `/lol-champ-select/v1/ongoing-trade` answered `404` throughout. The quick phrase's shortcut sends
  to the cell whose trade is `SENT`.
- **A trade the user asks for** (ARAM, 2026-11-06 22:46, the same recorder every 0.4 s, winer's
  test build 005e9ab with both trade switches on): the asked teammate's cell read `SENT` and every
  other teammate's `INVALID`; 5.6 s later the two champions had swapped and all four cells were
  `AVAILABLE` again, each under a new id. winer logged the first quick phrase sent
  (`trigger=Asked`) 0.24 s before the recorder's first `SENT` sample, and the thank-you
  (`trigger=Done`) 0.02 s before its first sample with the champions swapped. `RECEIVED`,
  `ACCEPTED`, `DECLINED` and `CANCELLED` are still not captured.
- **Champ select's champion lists** (`/lol-champ-select/v1/pickable-champion-ids` and
  `bannable-champion-ids`; the owner's PC, custom draft 3110, 2026-11-19, both read every 0.3 s
  through four champ selects): the ban list answered `[-1]` while planning and in the ban turn
  until the ban was hovered, the 174 bannable champions at once after a `PATCH` to the ban, and
  `[-1]` again after the ban turn. The pick list named the same 159 champions (owned and free)
  through planning, the ban turn and the pick turn. A user's ranked bans never came (reported
  2026-11-18, and again on 0.0.23 the next day): winer took `[-1]` for the list and passed over
  every candidate; 0.0.23 took only an empty list as no answer. A list without one real champion
  is no answer now, the pick list's too, and `champion lists` (debug) logs how many real
  champions each names.
- **Completing a pick or ban** (the same runs): `PATCH /lol-champ-select/v1/session/actions/{id}`
  with the `championId`, then `POST /lol-champ-select/v1/session/actions/{id}/complete`, answered
  204 twice, three more `complete`s 1.5 s apart answered 204 as well, and the ban stayed open. One
  `PATCH` carrying `{"championId": 1, "completed": true}` completed it at once (the session showed
  it done 0.3 s later). winer locked and banned the first way, and the user reporting the missing
  bans found picks doing nothing too. It now sends the one `PATCH` and reads the session until the
  action shows completed. If it does not, winer tries champ select's `complete`, then team
  builder's (`POST /lol-lobby-team-builder/champ-select/v1/session/actions/{id}/complete`, which
  matchmade champ selects run on, not measured), logs what the session shows (debug,
  `the session shows the action open`), and reports a failure while the action stays open. A hovered ban was completed when the ban turn's timer ran out. Locking a pick with
  the one `PATCH` is not measured: a lone custom player's lock starts the game.
- **The current rune page in champ select** (one capture, `fixtures/loadout/perks-currentpage.json`
  and `perks-pages.json`): with no page of the player's in use, the current page was the client's
  temporary page `皮城女警 - 强攻` (`isTemporary: true`, `recommendationChampionId: 51`, a
  `runeRecommendationId`), holding the client's recommended runes for Caitlyn. Not measured: when
  the client makes that page over as the champion in hand changes (a hover, the lock, an ARAM swap),
  whether a temporary page the player edits stays temporary and keeps its
  `recommendationChampionId`, and whether the client changes the current page or the spells by
  itself in any other case (Quickplay's `quickPlayChampionIds` pages, say). winer takes a change
  that lands on the temporary page for the client's when another champion is in hand than at the
  read before, or when the temporary page before named another champion
  (`service::loadout::page_change`), and every other change it did not write for the player's,
  which the loadout rule then leaves. To measure next: whether the client ever makes its temporary
  page current in place of one of the player's own pages as the champion in hand changes. If it
  does, and a read of the page falls between the champion changing and the page changing (the 2 s
  poll, another `currentpage` event, a set-up's own read), the two reads around the page change hold
  the same champion and the page before is not temporary, so winer takes the client's page for the
  player's and leaves it in place of their setup or the recommendation. Telling it apart would take
  a temporary page with another id whose `recommendationChampionId` names the champion in hand.
  Not measured either whether the temporary page keeps its id when the client makes it over: capture
  `/lol-perks/v1/pages` and the `currentpage` events across an ARAM bench swap and a draft hover or
  lock, for whether the id changes and whether that comes before or after the session's update. It
  matters because a set-up writes the runes only while the current page still has the id it decided
  on (`service::loadout::page_moved`): a page made over under another id in between makes winer
  leave the runes, reported as the player's own.
- **Item sets edited in the client's editor**: not measured whether the editor keeps a set's `uid`,
  by which winer finds its own sets again (`ItemSets::ours_for`), nor its title or its associated
  champion and maps.
- **Connecting while champ select is under way**: not measured whether a client that restarts, or a
  websocket that comes back, while champ select is under way ever answers the first
  `/lol-gameflow/v1/gameflow-phase` read with another phase than `ChampSelect`. winer takes a
  champ select first seen through a connection that has not seen another phase for one under way
  before it, and leaves the champion already locked in as the client holds it
  (`Watch::joined`); any other phase first, and the champ select counts as seen from its start, so
  that champion is set up, over whatever the player had made before winer connected.

## Profile and chat presence

Read-only, NJ100, 16.19, 2026-10-06.

- `/lol-champions/v1/inventories/{summonerId}/skins-minimal` lists **2635** skins, owned or not, each
  with `championId`, `isBase`, `ownership.owned`, `disabled`, and `tilePath` / `splashPath` under
  `/lol-game-data/assets/` (so the `lcu` protocol serves them). **515** of them belong to the mode's
  copies of champions (`championId` 60000 and up, skin ids such as 60001000) and repeat the real
  champions' skins name for name. A base skin is named after the champion's title (`九尾妖狐`).
- `/lol-summoner/v1/current-summoner/summoner-profile` → `backgroundSkinId` (0 when none is chosen),
  `backgroundSkinAugments`, and `regalia` as a JSON string.
- `/lol-challenges/v1/challenges/local-player` is a map of **399** challenges by id (about 1 MB); 349
  had `currentLevel: "NONE"`. Each carries `levelToIconPath`, one token picture per level, under
  `/lol-game-data/assets/`. `summary-player-data` names the token slots in
  `selectedChallengesString` (`"101304"` with one token, `"101101,101205,2023005"` with three on
  GZ100), the same tokens in `topChallenges`, the title in `title` (`itemId`, `name`) and the banner
  in `bannerId` (below).
- `/lol-chat/v1/me` → `lol` of an unranked account has no `rankedLeagueQueue`, `rankedLeagueTier` or
  `rankedLeagueDivision` key at all, only `rankedPrevSeasonTier: ""` and
  `rankedPrevSeasonDivision: "NA"`; `challengeTokensSelected` repeats the token string.

### What friends read for a status

GZ100, 16.19.821.7343, 2026-10-06, over the API and the client page (port 9223). Every write was put
back as it was found.

- The text comes from the client's own `lol-social-status` element, the same in the friends list and
  in the player's own identity block: a game state first, else the status message as
  `“{statusMessage}”`, else `availability_<value>` from `/fe/lol-social/trans.json`, plus
  ` - productName` or ` - platformId` only for a friend in another product or on another shard.
- zh_CN's `availability_mobile` is **在线分组**, the same string as the friends list's mobile group
  (`group_label_mobile`, `dropdown_hide_mobile`: 隐藏 在线分组). None of the 53 translation files the
  page loads has 手机在线, so no availability reads as that. The identity shows
  `availability-icon mobile` and `status-message mobile`: 在线分组.
- `PUT {"statusMessage": "手机在线"}` (201) read back at once and was still there 3 s later; with
  the availability still `mobile`, the identity block showed `“手机在线”` in a
  `status-message-quoted` span inside `status-message-wrapper mobile`. The quotation marks are
  characters of the template, not CSS (`::before` and `::after` are `none`). A post-game room's
  participant list, the chat server's copy of the presence, carried the message too.
- `/lol-platform-config/v1/namespaces/LcuSocial` has `StatusesDisabled: true`; the element showed
  the message anyway. Read from the client's code, not seen: the friend hover card prints the
  message in the same marks, the client's own status input is off under that flag, and its idle
  service clears a status message when the interface starts (winer's remembered presence puts it
  back).
- `lol.gameStatus: "mobile"` beside `availability: "mobile"` did not take (read back `outOfGame`).
  `productName`, `product` and `platformId` in the body were ignored (201, unchanged).

### Banner

GZ100, 16.19.821.7343, 2026-10-06.

- `/lol-regalia/v3/inventory/REGALIA_BANNER` maps every banner id (37) to `isOwned`, `purchaseDate`
  and `items` (`assetPath`, `idSecondary`, `isSelectable`, `isTencentOnly`, `localizedName`). `1`
  is the default (`default.png`, no name), `2` the banner of last season's rank, one item per tier
  (`idSecondary` `UNRANKED` … `CHALLENGER`); the rest are events' banners, 580 × 1480 pictures.
- The client's own customizer (`rcp-fe-lol-shared-components`) offers the default (`1`, type
  `blank`), the rank banner (`2`, type `lastSeasonHighestRank`, disabled without a last-season
  rank) and every event's banner above `2`, unowned ones greyed. Saving posts
  `update-player-preferences` with `bannerAccent: "<id>"` and `PUT`s
  `/lol-regalia/v2/current-summoner/regalia` with the type. An empty `bannerId` reads as the default,
  or as the rank banner while the type is `lastSeasonHighestRank`.
- `POST update-player-preferences` with the tokens, the title and `bannerAccent: "24"` answered 204:
  the summary's `bannerId` (also through `summary-player-data/player/{puuid}`) and the chat
  presence's `lol.bannerIdSelected` became `24` at once; tokens, title, regalia and the account
  loadout's `REGALIA_BANNER_SLOT` (item 1) stayed as they were. `bannerAccent: ""` put both back to
  empty. What the profile page and the hover card then draw was not looked at.
- `PUT …/regalia` with `preferredBannerType: "lastSeasonHighestRank"` (201) changed the preference
  and the presence's `regalia` (`bannerType` 1 → 2), while `bannerType` stayed `blank` for an
  account with no last-season rank; `blank` put both back.

### Icon and border

The owner's account on windows-home (Tencent), 2026-10-31, between games, with the owner's consent.

- `PUT /lol-regalia/v2/current-summoner/regalia` takes `{preferredCrestType, preferredBannerType,
selectedPrestigeCrest}` (a `uint8`). `preferredCrestType` `"none"` and `""` answered 400
  `Invalid preferredCrestType`; `"prestige"` with border 0 or 22 was read back as 14, the highest
  unlocked at level 345; `"ranked"` was taken, but the effective
  `crestType` stayed `prestige` on an unranked account while the chat presence's `regalia` said
  `crestType: 2`. No request shows no border; border 1 (levels 1–29) is the plainest. The owner's
  setting (prestige, 7) was put back and read back.
- Every account owns icons 0–29 (`/lol-inventory/v2/inventory/SUMMONER_ICON`); 29 is 头盔老铁, the
  icon of new accounts. `PUT /lol-summoner/v1/current-summoner/icon` takes `{profileIconId,
inventoryToken}` (`LolSummonerSummonerIcon`); not yet exercised. The signed inventory is at
  `/lol-inventory/v1/signedInventory` (a map of a token per kind of item); `signed-inventory`
  answered 404 `Invalid URI format`.

## Rewards waiting for the player

The same account and day.

- `GET /lol-rewards/v1/grants` lists every grant whatever its status; `?status=PENDING_SELECTION`
  keeps the waiting ones (statuses `PENDING_FULFILLMENT`, `PENDING_SELECTION`, `FULFILLED`,
  `FAILED`). 25 were waiting, the oldest from 2023-08: 13 × 750 Blue Essence, icons, emotes, a
  champion. Each group has `selectionStrategyConfig {minSelectionsAllowed, maxSelectionsAllowed}`:
  20 were one of one and 5 two of two, none a real choice. Some group titles are the placeholder
  `Placeholder Name for Reward Group DO NOT TRANSLATE`.
- Every event-pass reward still to take (`/lol-event-hub/v1/events/{eventId}/reward-track/items`,
  an option in state `Unselected`) was also one of these grants. Grants of the 2023–2024 events the
  hub no longer lists are reachable only this way.
- `POST /lol-rewards/v1/grants/{grantId}/select` with `{grantId, rewardGroupId, selections:
[rewardId, …]}` answered 200 with the grant, `PENDING_FULFILLMENT`; 1.5 s later it read
  `FULFILLED`, and Blue Essence had gone from 280,747 to 281,497. The fulfilled grant stays in the
  unfiltered list. `POST /lol-rewards/v1/select-bulk` takes an array of the same body; not
  exercised.
- Missions are no claim surface: a completed mission's rewards are applied or become grants. The
  TFT pass had one `REWARDABLE` milestone, on the paid track and locked.
- winer's own claim, 2026-11-01: the owner pressed 一键领取 in a test build with 24 grants waiting;
  winer's log read `claimed=24 failed=0 processing=0 left=0`, `left` being its own read-back of the
  grants still waiting.

## Match history from the shard's server (SGP)

Measured on NJ100, 16.19, 2026-10-05.

- `GET https://nj100-sgp.lol.qq.com:21019/match-history-query/v1/products/lol/player/{puuid}/SUMMARY?startIndex={n}&count={n}`
  with `Authorization: Bearer <accessToken of /entitlements/v1/token>` and the client's own user
  agent (`LeagueOfLegendsClient/16.19.8217343 (rcp-be-lol-match-history)`) answers 200 over a
  publicly trusted certificate. The entitlements `issuer` names the shard
  (`http://nj100-bcs-internal.lol.qq.com:28088`).
- Pages are real: the measured account had 161 entries (`startIndex=150&count=50` returned 11, 200 and
  beyond none). Fifty games are about 6.5 MB and took 0.4–0.75 s; each game carries all ten
  players.
- `tag=q_<queue>` keeps one queue; two tags, repeated or comma-joined, return nothing. Entries are
  also tagged `normal`, `custom` or `tutorial`. Read for the role-rating sample on 2026-12-05, 254
  pages asked with a queue's tag held that queue's games only; the ability card reads each queue of
  a tab so (`crates/core/src/ability.rs`, `MODE_QUEUES`).
- The newest entry can be a game left before it was recorded: `gameId` 0, no players. Custom and
  tutorial games are marked `private: true` but complete.
- Twenty games (`count=20`) are about 2.2 MB and took 0.07–3.0 s, 0.7 s on average (41 players on
  one Tencent shard, 2026-10-06). Fifty games (`count=50`) were 4.8 MB and came in 0.57 s on NJ100
  at 22:52 Beijing time on 2026-11-14, an evening that shard was not busy; the 132 pages of fifty
  read to sample players that night all answered 200. A player record reads fifty games, then fifty
  more, 100 games at most, until it holds 50 games against players of the kind being played
  (`record_games`; 20 games, read 20 then 40 at a time, before 2026-11-14).
  The client renews its entitlements token: one read minutes earlier answered 401 where the one it
  held then worked, so the token is read again for every request.
- Each participant carries `teamPosition`: `TOP`, `JUNGLE`, `MIDDLE`, `BOTTOM` or `UTILITY` on the
  Rift, empty in ARAM. `lane` and `role` are the older guess and often wrong (ARAM games read `TOP`
  and `SUPPORT`); the client's own documents have only those.
- Each participant also carries `roleBoundItem`, the role-bound slot: the role quest, its reward
  (1200–1222 and 1201, 1206 …; boots there are the bottom lane's reward) or the support's control
  ward (2055). The client's own documents carry it too, under `stats`, so the role classifier reads
  a Rift position from it where `teamPosition` is missing (`crates/core/src/role.rs`).
- Each participant carries `challenges`, 119 figures in a Hextech ARAM game of 16.23, all but one
  (`legendaryItemUsed`, a list) written as decimals: `"immobilizeAndKillWithAlly": 15.0`. The game
  score reads that one, the kills teammates joined after the player immobilized the champion;
  `sgp.rs` reads it leniently, so an odd value costs that figure and not the game. The client's own
  documents have no `challenges`.
- Turned into the LCU's shape (`crates/core/src/sgp.rs`), a game reads as
  `/lol-match-history/v1/games/{id}` does for the analysis (the test
  `a_page_from_the_server_describes_its_game_as_the_client_does`, on both captures of one game),
  but for healing on teammates. So a scoreboard opened from a server page is drawn from that page's
  game while winer keeps the page, with no request (`HistoryCache::game`, which finds it in a kept
  page though more than 600 whole games have been kept since). A game no kept page holds any more
  (half an hour after its page was read, or its page trimmed past the cap) is read again from the
  single-game endpoint below; the client's copy stands in only where the shard has no server or
  the server cannot answer, and is not kept then, because it scores supports and tanks otherwise
  (below).
- One game alone: `GET https://gz100-sgp.lol.qq.com:21019/match-history-query/v1/products/lol/GZ100_{gameId}/SUMMARY`,
  the platform id before the game id, with the same bearer token and user agent, answered `200`
  with the game as a single entry, `{metadata, json}` where a page holds `{games: [...]}`: all ten
  players, `totalHealsOnTeammates` and `totalDamageShieldedOnTeammates` included, 113 KB for a
  Hextech ARAM game (GZ100, 16.23, 2026-12-05 about 11:20 Beijing, a quiet hour; not measured at
  the evening's peak). Another region's scoreboard reads it (`match_detail_in`), and since
  2026-12-05 so does the connected shard's for a game no kept page holds (`shard_game`): on a slot
  of its own beside the ten that pages share, so the records champ select reads at the peak do not
  queue ahead of it, and asked again while refused as too busy (502–504, `Failure::Busy` as for
  pages), three tries as a place of a history gets. In the same hour
  `player/{puuid}/SUMMARY?startIndex=600&count=1` answered one game from 2026-08-28 and
  `startIndex=1500&count=1` none (`200`, `games: []`): the owner's history held between 600 and
  1,500 games, more than winer keeps whole, which is how the newest games' copies had gone (the
  History page reads the whole history through, and the earliest kept go first).
- Only the server's copy of a game carries `totalHealsOnTeammates` and
  `totalDamageShieldedOnTeammates`. The client's has `totalHeal` and `totalUnitsHealed`, and
  `totalHeal` counts the champion's own healing too: in that Hextech ARAM game (16.17) Vladimir has
  163,277 `totalHeal` and nothing on teammates, Soraka 60,536 of which 39,348 on teammates, and
  Morgana shielded 7,941 and healed 658. Both copies carry the same `totalHeal`, the healing the
  client's own scoreboard shows, so the scoreboard's healing and its most-healing lead read it from
  either; only the game score, which reads a support's healing and shielding on teammates and every
  line's `challenges.immobilizeAndKillWithAlly`, needs the server's copy. (0.0.25's test build first showed healing on teammates in the column: most players
  read 0 against the client's figures, and the owner flagged it on 2026-11-26.)
- Under load (GZ100, 2026-10-11, 12:50–14:15Z) the server answered `503` with
  `X-Riot-Error-Type: UPSTREAM_RESPONSE_TIMEOUT` and `Service Unavailable - Connection retries
limit exceeded. Response timed out.` after 1–5 s to every page of ten games or more, for the
  signed-in player and for most others sampled (challengers included). Pages of one or two games
  often came: some places every time, others one try in four. A queue tag with no games in it
  answered `200` with none at once. Meanwhile the client's own list answered `503 RPC_ERROR`
  (`Error getting match list for summoner, begin 0, end: 20`) on both path forms, so its own
  history page had nothing either. winer then asks for fewer games a page
  (`server_history_page`).
- It is the evening (winer's own logs on the owner's PC, GZ100, 2026-10-12/13/16): from about
  21:00 to 23:00 Beijing time every record's page of twenty answered `503` busy and the client's
  list `503` after it, for party members and for strangers in the same champ selects alike, while
  History's pages of one or two games still came now and then. At 18:02 on 2026-10-16 every record
  came and the callout went out. Playing in a party only made it look tied to the party: after each
  game winer read all ten players again at once and kept each failure as a record without games
  for ten minutes, so the party's records were not even asked for in the next champ select.
- What gets through then is single games (2026-10-16, 23:14–23:20 Beijing, in a game): pages of
  five or twenty were refused 18 times in 18, over HTTP/1.1 and HTTP/2 alike and whatever the user
  agent, `Accept-Encoding` or a timeout header (`x-envoy-upstream-rq-timeout-ms`); `count=1`
  asked for ten places at once came 46 times in 60, each batch in 1.1–1.7 s. The refusals come
  after a steady ~1.05 s: the edge gives the service about a second. The service knows two
  `infoType`s, `SUMMARY` and `DETAILS` (`IDS`, `TIMELINE` and others answer 400 `No enum
constant ...InfoType`). The client's own match history failed the same way that evening: its log
  holds 94 `503`s for `SUMMARY?startIndex=0&count=30&tagsQueryType=AND`, and its own list then
  answers from what it cached. So while the server is busy winer reads every game on its own
  (`read_places`, ten slots at once, three tries a place): History pages of ten, a record's window
  of fifty (twenty before 2026-11-14). A record that still gets nothing is asked for again after 30 s, and nobody is read
  again after the game.
- The server compresses when asked (GZ100, 2026-10-07): a page of 20 games was 22,485 bytes as
  JSON and 4,067 on the wire with `Accept-Encoding: gzip` (`content-encoding: gzip`), the same
  bytes unpacked. winer's internet client asks for it; the LCU's does not.

## The role-rating sample (2026-12-05)

The role classifier's rules, the game score's typical ratios and per-minute averages, the recent
strength's models and the ability card's table were all measured on one sample: 10,494 games read
from GZ100's match-history server on 2026-12-05 with the signed-in client's token, per queue by its
tag (Solo/Duo 420, Flex 440, Normal 430, Swiftplay 480, ARAM 450, Hextech ARAM 2400), the players
found by spreading out from the owner's games, 16.23 mostly (some 16.13–16.22). Nothing that
identifies a player or a game was kept: no puuids, names, account ids, game ids or times. The
ability card calls its line 样本平均 and names the shard, the day and the games; it is never the whole
server's.

- The client's champion list that day differed from the repository's fixture
  (`fixtures/live/static/champion-summary.json`, 16.19) in two champions: Kayle (10) read
  `[marksman, mage]` against the fixture's `[mage, marksman]`, and Zaahen (904) `[fighter]` against
  the fixture's `[fighter, assassin]`. The analysis and the shipped tables follow the fixture; read with
  that day's list, 78 of the sample's lines would change role (69 of Kayle's from mage to marksman,
  9 of Zaahen's from assassin to fighter), and their champion entries in the tables were built on
  the fixture's roles. winer reads the connected client's list, so those two champions' lines may
  read otherwise there.
- Item 226668 (Hextech ARAM's ultimate Hydra, 6,000 gold) is not in the fixture's `items.json`;
  the analysis left it out of 345 lines' builds. The live client lists and prices it, so those
  lines' roles may differ there.
- Item stats are read off the zh_CN client's words (`<attention>45</attention>攻击力`); another
  language's client reads as no stat at all, which leaves the position rules and the first role. No
  en_US `items.json` was there to check against.

## Kinds of game

Read-only, GZ100, 16.19.821.7343, 2026-10-06 (`fixtures/live/ranked/queues.json`,
`fixtures/live/history/client-list-gz100.json`).

- `/lol-game-queues/v1/queues` lists 141 queues: `category` `PvP` (106), `Custom` (20, each also
  `isCustom: true`) and `VersusAi` (15). Co-op vs AI is `VersusAi`, `type` `BOT`, `ARAM_BOT` or
  `RIOTSCRIPT_BOT`; the ones open now are 870, 880 and 890 (入门级, 新手级, 一般级, on `SWIFTPLAY`).
  Doom Bots (`NIGHTMARE_BOT`, 4210–4260) and Jade's co-op (`JADE_BOT`, 4320) are filed under
  `PvP`: only their `type` says the opponent is the computer.
- A custom game in a match list carries `gameType: CUSTOM_GAME` and the custom queue's own id
  (3220 for an all-random ARAM lobby, 3270 for a Hextech ARAM one), not 0. The tutorial's games
  are `TUTORIAL_GAME` by Riot's documented types; none was seen here.
- The client's own list on GZ100 answered 30 games to `begIndex=0&endIndex=19` (NJ100 had
  answered 20): what it holds, whatever the range. Two of those 30 were custom and three remakes
  (`gameEndedInEarlySurrender`, 130–168 s).

## Public build statistics

Read off the captures in `fixtures/builds/` (Jhin, 202, patch 16.19, 2026-10-06) and probed from the
Linux build host the same day; each answers a plain GET with no key, cookie or user agent.

- Tencent 101 (`mlol.qt.qq.com/go/battle_info/odp_proxy/lol_101strategy_{build,runeinfo,skill,skill_point,confront}`):
  the payload is the one field of `data._fieldValues`, under a name that changes (`R18087`,
  `R18119`), holding a JSON document as a string. A lane or patch with no numbers answers `code: 0`
  with that string empty.
- A `rune_top_details` row's last number is the row's own games, not the lane's: games divided by the
  row's pick share gives the same total for every row of a lane (1 241 522 for Jhin bottom), which
  is the lane's sample. Rows do not name their styles; they follow from the client's
  `perkstyles.json`.
- `skill` holds the summoner spells, with the shares last and the other way round from the item rows:
  `<spell>_<spell>_<win %>_<pick %>`, the picks summing to 99.7. `confront`'s `high_op_details` are
  the opponents the champion beats (Ezreal 54.09 %, which OP.GG's counters give as 54.3 %),
  `low_op_details` those it loses to; what their last column measures is not known.
- Tencent's Hextech ARAM numbers (`fuwen_hero_rank`) come in the same envelope with no patch (a
  `dtstatdate`). Their augment ids are the client's own (`cherry-augments.json`); their items include
  mode copies (`126697`) that the client's item catalog also lists. `itemone_json`, `itemcore_json`
  and `skill_json` are JSON objects keyed by rank, with rates in hundredths of a percent
  (`4874` = 48.74 %).
- OP.GG (`lol-api-champion.op.gg/api/global/champions/<mode>/<id>[/<position>]`): the `global`
  region answers. `ranked/<id>` without a position answers 404, so a lane is always asked for; every
  answer names the champion's lanes in `summary.positions`, whichever was asked. Arena's `total_place`
  counts finishes from 0: Jhin's 417 319 over 117 603 games is 3.55, a 4.55 average finish, beside a
  48.6 % share of top-four finishes.
- ARAM.GG (`aramgg.com/data/champion-augments/<id>.json`): `[[champion, "<document>", patch, date]]`.
  The document's tiers are Tencent's (`source: "tencent"`), 1 to 4 for S to C; its win rates are
  ARAM.GG's own.
- Arena hands out its summoner spells: the client's `summoner-spells.json` lists two for `CHERRY`
  (2201 and 2202), and Arena has no rune page, so the rune and spell memory does not act there.

## WeGame's web API (the experimental WeGame source)

Step 0 of the plan for 实验功能 › WeGame 生涯数据: the owner's check in their own browser, 2026-12-08,
with a probe that only asked `www.wegame.com.cn` itself, 0.8 s apart, and printed field names,
codes and counts (no account in these notes). Nothing was captured: the tests build their answers
from these field names with made-up values.

- **The page logged in on matters.** Calls made from `https://www.wegame.com.cn/home/` all answered
  `8000120`, `error_message` `登录信息过期`, both ways of searching. After logging in on the 战绩
  page `https://www.wegame.com.cn/helper/lol/v2/index.html` they all answered. So winer's login
  window opens that page and keeps it loaded, hidden, so that its own scripts keep the login fresh;
  `8000120` counts as an expired login, as `8000102`, `8025004` and `8025009` do.
- Others can be looked up: a teammate's `GetChampion` answered 173 champions.
- `SearchPlayer` by the full Riot ID (`name#tag`) found the one account, its `tag_num` the tag. winer
  searches by the full Riot ID first and by the name only when that finds nobody, and takes a
  candidate only when it alone fits the tag and the region's areas.
- `GetChampion` with `flag: 2` answered as without it: winer sends no `flag`.
- A search's players carry `openid, area, icon_id, level, tier, queue, tag_num`; a champion's row
  `champion_id, total, wins, expire_day, used_exp, instance_id, lanes, sid_exp, sid_total, sid_wins`.
- `sid_total` and `sid_wins` were 0 for the top five champions of both players: no season figures are
  shown.
- Both players were in area 4, one of GZ100's (`4, 8, 11, 15, 24, 25`, after LeagueAkari's platform
  table).
- **`total` and `wins` do not count ARAM** (the owner's check, 2026-12-11): the owner's Lillia read
  2 games here and 73 (60%) in 掌盟's 我的英雄, whose footnote says it counts every mode but bots and
  custom games since 2013-10. WeGame's own 我的英雄 page shows the same `total` as 场次, and its
  scripts (helper v2, 100 chunks read 2026-12-09) have no other per-champion call and no mode field.
  The figures are labelled WeGame 生涯 (WeGame career), the hover saying ARAM is not counted. Whether
  other modes (URF, Arena) count is not checked.
- **A WeGame login lasts about a day** (the owner's PC): logged in on 2026-12-09 at 12:09Z and
  answered until 13:50Z; the first lookup on 2026-12-10, at 12:46Z, answered `8025004` (expired), as
  did every one on 2026-12-11. The cookies were still on disk (kept 30 days) and still named the
  login (`tgp_id`), so winer started as logged in each time. WeGame's helper v2 scripts hold no
  renewal of the login: it is made again with a code scanned. Not measured: whether winer staying up
  with the page loaded renews it.
- The code for a player who hides their record was not seen: an unknown code counts as a failure
  (读取失败, asked again after five minutes).

- **The login window on the owner's PC** (test build 0ce4af1, 2026-12-08): 登录 WeGame opened WeGame's
  home page and the owner scanned QQ's code there; the page did not change, and winer never saw a
  `tgp_id` cookie (its log has no check at all). WeGame's login script (`wegame-login.desktop.js`,
  read 2026-12-08) logs in inside frames: QQ's in a `xui.ptlogin2.qq.com` frame (`target: self`,
  then WeGame's own callback page in it), WeChat's in an `open.weixin.qq.com` frame
  (`self_redirect`); TCaptcha may load from `turing.captcha.qcloud.com`. QQ's code login keeps its
  state in a `ptlogin2.qq.com` cookie of that embedded frame, which WebView2's tracking prevention
  (Balanced by default) may hold back. From the next build the WeGame window's profile sets it to
  None, and the window logs its page, host, whether it holds a login and how many cookies (no
  names nor values) as they change, and every navigation or new window it refuses (host only).
  Not measured yet whether that was the cause.
- **The login went with a restart** (test build 0dc25bc, 2026-12-08): QQ's code logged in (the
  window's log went from 5 cookies to 14 with a `tgp_id`, 14:52:50Z); at 14:53:48Z winer restarted
  elevated, the client being elevated, and the new process found 5 cookies and no `tgp_id`, so both
  champ selects that followed ran logged out. WeGame's login cookies are session cookies (its login
  script sets `tgp_env` and `tgp_user_type` with no expiry, and the server's went too), and WebView2
  never writes a session cookie down (an `Expires` of -1). From the next build winer gives WeGame's
  session cookies the API is sent an expiry 30 days on as it finds a login (the owner's choice),
  and looks again every 30 s while the window is there, for cookies WeGame's page sets again. It
  does so through the WebView's own cookie manager: tauri's `set_cookie` cannot, as the cookie
  crate (0.18) drops the leading dot of `.wegame.com.cn`, which WebView2 takes for another domain. Chromium
  writes its cookie store about every 30 s, so a restart within that of a login may still lose it.

Not run yet on real hardware: a login kept across a restart, the
figures in champ select (own team) and in a game (all ten), a player who hides their record, the
budget's log lines, the folder gone after logging out, and that the QA build's DevTools port
(`/json`) does not list the WeGame window.

## Pengu Loader (injected surface)

- **A plugin winer updates waits for the next interface start.** The client loads the plugin as its
  interface starts, and winer writes its new bundle on connecting (`plugin installed from=0.0.23
to=0.0.24` at 13:02:12): the plugin that connected two seconds later still said 0.0.23, and 0.0.24
  came only with the next `kill-and-restart-ux` (the owner's PC, 2026-11-26). So winer restarts the
  interface after writing a new plugin, as after linking a loader: once the client has settled with
  the player idle (`plugin_host::start_loader`).
- **The runes panel's place** (custom draft 3110, the owner's PC, 2026-11-26): the client page is
  1280 × 720 CSS px (its screenshot 2000 × 1125). The bottom bar starts at y = 588 with the action
  button (x 552–730); the bug report button sits at x 1245, y 622, the chat input at y 664 and the
  bottom-right buttons (退出, chat, missions, voice) at y 666. The panel at `right: 12px;
bottom: 140px` spans x 1002–1268 and y 210–580 with three rune pages and three spell pairs, and
  no control of the client lies under it, at that height or at its tallest (top at y 76), by
  `elementsFromPoint` at each control's centre. A full lobby's enemy column was not on screen.
- `OnJsonApiEvent_lol-perks_v1_currentpage` is pushed on Tencent's shards: in the same champ select
  winer logged the current page `source="event"` three times within 0.6 s of the first poll.

- Shipped host: Pengu Loader **v1.1.6**, activated by a `version.dll` symlink in the `LeagueClient`
  directory pointing at the loader's `core.dll`; plugins live in `<loader>\plugins\<name>\index.js`.
  winer ships that `core.dll` (`vendor/pengu-loader/`, Authenticode-signed by SignPath Foundation)
  and, when no loader is linked, writes it to `%LOCALAPPDATA%\app.winer.desktop\pengu` and creates
  the link itself. A symbolic link needs an elevated process (or Developer Mode); the client loads
  `version.dll` only when its interface process starts, so a new link waits for
  `/riotclient/kill-and-restart-ux` (sent once the client has settled, see LCU behaviour) or the
  next launch. The loader writes its `config` and an encoded `datastore` beside `core.dll`.
- Without elevation the link fails with `os error 1314` (`ERROR_PRIVILEGE_NOT_HELD`), which a
  Chinese Windows words as 客户端没有所需的特权 ("a required privilege is not held by the client"):
  the client there is the calling process, winer, not League. Reported by the owner from a fresh,
  non-elevated Windows install running 0.0.2, where winer had connected to the client without
  elevation. winer now restarts elevated once for it (as for an elevated client); a link that
  exists needs no rights to be used.
- Pengu's own interface lives in `#pengu-root` (in `#lol-uikit-layer-manager`) behind an **open**
  shadow root, mounted on window load. It shows a welcome dialog while `DataStore` key
  `pengu-welcome` is not `false`, otherwise a "Pengu Loader is active!" toast (7 s) on every start,
  and an update notice when a newer Pengu is out. Its toaster's container holds a `<style>` with
  `.sldt-active`; one child per toast. The plugin sets the key at import, before window load, and
  hides that toaster's toasts that name Pengu (`plugin/src/pengu.ts`). Pengu also exposes
  `window.Toast` to plugins through the same toaster.
- Client CEF is `108.4.13+chromium-108.0.5359.125`. Build the plugin for `chrome108`. CSS nesting,
  `oklch()` and `color-mix()` are unsupported; `@layer`, `:has()`, `@container` work.
- `init(context)` receives `{ rcp, socket }` only. `window.DataStore` has synchronous
  `get/set/has/remove` and no `flush()`. `window.__native` is deleted before plugins load.
- The plugin runs in the page's main JS realm and is served from a plugin origin, so a sibling file
  is readable with `fetch(new URL("bootstrap.json", import.meta.url))`.
- `ws://127.0.0.1:<port>` and authenticated loopback HTTP both work under the client's real CSP.
- Every UI reload creates **two** JS contexts and one of them may never reach `load()`. A mount must
  tolerate a second instance of itself and never delete another context's element blindly.
- ARAM bench (16.19, NJ100): items are `.bench-container .champion-bench-item`; each shows its
  champion as `champion-icons/<id>.png` in an `<img>` or a background. A champion on the bench
  cooldown carries a class like `on-cooldown3` **on the item itself**, plus a `.cooldown-mask`
  inside it; champions already on the bench when champ select opens start on cooldown too.
- **Pengu's `#pengu-root` covers the bench** in champ select: `elementFromPoint` at a bench
  item's centre returns that empty div, so a click's target is `#pengu-root`, not the item. The
  item is still in `elementsFromPoint` at the same point; that is how the plugin finds it.
- **A champ select row clips its text** (16.19, custom draft, 2026-10-06): each
  `.summoner-wrapper.visible.left` holds a 78px `.summoner-object` row whose `.player-details`
  column (156px wide, `overflow: hidden`, 50px) stacks the status (`正在选用……`, 14px), the
  position (20px) and `.summoner-name`, one 16px line (`overflow: hidden`, ellipsis) around
  `.name-text` › `.player-name-wrapper`. A line put after the name stays inside that box and never
  shows; at the end of the column, with the column's overflow let go, it shows in the 14px the row
  leaves below it. The column's left edge moves with the row's state, 87–127px from the window's.
  The line's pills, and the card and the click that take the whole row (`card.ts`, `history.ts`),
  are not measured on the client yet: where Pengu's root lies over the rows, both find the row
  under the pointer (`elementsFromPoint`), which only the tests have shown. Nor is the rest of the
  row beyond the details column: `onRowControl` (`team.ts`) guesses the shapes of the client's own
  controls there (the trade and swap icons; `ROW_CONTROLS`, and a tag that names a button), and
  whether the client sets a cursor of its own inside the row, over winer's pointer, is not known.
- **The Home tab is the activity centre** (16.19, 2026-10-06):
  `div.screen-root[data-screen-name="rcp-fe-lol-activity-center"]` › `section#activity-center` ›
  `main.activity-center__contents` (1055×718), filled by one iframe of Tencent's news and events hub
  (`lol.qq.com/client/v3/index.html`) in `lol-uikit-section-controller` › `div.managed-iframe` ›
  `div.managed-iframe-wrapper`, the iframe its only child; `div.persistent-control-panel` beside
  `main` holds a mute button. Hiding the screen root or the section leaves the whole tab black. A
  hidden iframe under `<body>`, `lol.qq.com/client/client_lcu_bg.html`, shares the hub's host and
  the start of its path, so the hub is found by where it sits. The esports pop-up is
  `iframe#contestPop` (`lol.qq.com/plugin/esports/pop.html`), a child of `<body>` at an inline
  `display: none` until it pops (not seen popping); there is no `iframe#tv-official-pop`. The page's
  `sessionStorage` is usable.
- The page is `visibilityState: hidden` while the client window is minimized or hidden, and then
  `requestAnimationFrame` never fires: anything the plugin draws waits until the window is shown.
- **Closing the client from the post-game screen** (the owner's PC, four times, 2026-12-07 to
  12-12): the plugin's bridge dropped about 9 s after the game ended; within the next second
  `POST /lol-lobby/v2/play-again` answered `500 Game Mode not set` and
  `GET /lol-rewards/v1/grants?status=PENDING_SELECTION` answered `503 REWARDS_UNAVAILABLE`, and the
  event socket closed 1.1–2.4 s after that. winer waits up to 5 s after such a failure and, the
  connection gone by then, logs it rather than telling it.
- `POST /lol-champ-select/v1/session/bench/swap/{id}` answered OK for a champion that was on the
  client's cooldown, sent through the bridge from a page-level mouse click in the client.
- **An OK swap may move nothing** (the owner's PC, Hextech ARAM, 2026-12-11, build f5016da): twice,
  8 and 9 s into champ select, winer's automatic swap answered OK four times over 2 s and the
  session read back showed the champion still on the bench and the old one in hand; the second
  time the owner's own click on the same champion, 0.7 s after winer gave up, took it at once. It
  fits the bench's cooldown (above) holding the swap back on the server. How long the cooldown
  lasts is not measured; the owner's clicks on a champion often came several in a row
  (2026-12-09). Riot's rules (patch 14.13 notes, the League wiki): a champion that comes onto the
  bench (rerolled or swapped there) is held 3 s; with champion cards (`allowSubsetChampionPicks`) a teammate's card
  stays theirs while the cards are revealed and the whole bench is held 3 s once finalization
  begins; a player who swapped waits 3 s. `crates/core/src/bench.rs` times its requests on those
  rules, and its log lines (`bench: phase`, `bench: on`, `bench: try ok`, `bench: swap landed`,
  with the milliseconds since champ select opened and since the champion came) are there to
  measure them on the Chinese servers.
- **Pengu Loader 1.2.0-dev (`+dab9d75`) activates through IFEO**, measured on windows-local
  (elevated) on 2026-10-07: `Pengu Loader.exe --install` exits 0 and writes
  `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\LeagueClientUx.exe`
  `Debugger` = `rundll32 "<its folder>\core.dll", #6000`. It leaves an existing `version.dll` link
  alone, so with one in place both loaders would start with the client, and it creates no data
  folder at install time. `--uninstall` exits 0 and removes the value but leaves the key, empty.
  winer reads the value (`plugin_host::read_ifeo`, shown as `rundll32 core.dll`) and reports it;
  with the experimental `plugin.penguIfeo` on, it links nothing of its own while the value is there
  and keeps up only a loader the client links already (both verified on windows-local).
- For QA only, Pengu's `config` takes `RemoteDebuggingPort=<n>`: after a UI reload the client
  page is reachable over CDP (`scripts/windows/cdp.mjs` with `WINER_CDP_PORT` and
  `WINER_CDP_MATCH=/index.html`). Put it back to `0` and reload again afterwards: while it is
  open, any local process can drive the logged-in client.

## What winer keeps

Read-only, on the owner's PC (winer 0.0.2, two days after it was installed), 2026-10-06.

- `%LOCALAPPDATA%\app.winer.desktop` held `EBWebView` (78,975,184 bytes in 361 files), `logs`
  (15,204 bytes, two days at the default filter) and `pengu` (508,204 bytes: `core.dll` 455,864, the
  plugin 52,228); `%APPDATA%\app.winer.desktop\settings.json` was 1,959 bytes. There was no
  `game-settings` folder and no updater folder in `%TEMP%`.
- In `EBWebView` the page cache (`Default\Cache`) was **empty**: the window's pages and pictures come
  through winer's own protocols (WebView2's `WebResourceRequested`), which it does not store on disk,
  and scripts served that way are left out of the code cache unless `msWebView2CodeCache` is on. The
  caches Chromium rebuilds came to 9,927,920 bytes: `GrShaderCache` 5.2 MB, `Default\GPUCache`
  1.6 MB, `Default\Code Cache` 0.9 MB, and `ShaderCache`, `GraphiteDawnCache`,
  `Default\DawnGraphiteCache` and `Default\DawnWebGPUCache` at 557,424 bytes each.
- The rest is what WebView2 downloads and updates itself: `component_crx_cache` 23.3 MB,
  `WidevineCdm` 22.7 MB, `Subresource Filter` 12.5 MB, `Speech Recognition` 2.7 MB, `hyphen-data`,
  `ZxcvbnData` and a dozen smaller ones. Microsoft's list of WebView2 browser flags has none that stops
  it. `--disk-cache-size` is on that list and bounds the page cache; its effect on this folder was not
  measured, since the page cache was empty anyway.
- `tauri-plugin-updater` writes each installer to
  `%TEMP%\winer-<version>-updater-<random>\winer-<version>-installer.exe`, starts it and ends winer
  with `std::process::exit`, so the file is never removed (read from its 2.10.1 source; no update had
  run in-app on that PC).
- The pictures the window holds in memory, as the client serves them (16.19, GET only): a champion
  icon 28,251 bytes, a profile icon 4,333, a skin's tile 39,905, its centred splash 105,313 and its
  loading-screen art 58,168. The background picker lists 2,635 skins.

## Windows host behaviour

- **GitHub through the system proxy.** On the QA host (in China) a direct connection to
  `github.com` is reset (`os error 10054`); PowerShell gets through because it uses the proxy set in
  Windows (`ProxyEnable`/`ProxyServer`, a local `127.0.0.1:7897`). A GUI app never sees
  `HTTPS_PROXY`, and reqwest reads those registry settings only with its `system-proxy` feature, which
  the workspace turns on for the updater: its background check failed without it and answered
  `upToDate` with it (2026-10-05). The LCU client and the game-data client (`crates/core/src/net.rs`)
  call `no_proxy()` and stay direct.
- `PrintWindow` captures the League client's window as solid black, and `CopyFromScreen` in the idle
  console session failed with "the handle is invalid" (2026-10-05); check the client page over CDP
  instead.
- `std::fs::rename` replaces an open destination; `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` returned
  `ERROR_ACCESS_DENIED` against an open destination. Write temp + `sync_all` + `rename`.
- Processes started over SSH run in session 0, where WebView2 cannot composite and session 1's windows
  are invisible. Launch GUI runs through a scheduled task with `/RU <console user> /IT`. The same
  holds for reading windows: `EnumWindows` from the SSH session lists none of session 1's.
- WebView2's DevTools port for QA: `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`, set by the scheduled
  task's cmd wrapper, never showed up on `msedgewebview2.exe`'s command line. The `qa` cargo feature
  passes `--remote-debugging-port` through `additional_browser_args` instead. Every build passes its
  `--disk-cache-size` the same way (`window.rs`), and that **replaces** wry's own
  `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection`, so they are restated.
- `PrintWindow(PW_RENDERFULLCONTENT)` captures a WebView2 window fully, but returned an all-black
  image of the client's CEF window after its GPU process had restarted with `--use-gl=disabled`.
- `decorations: false` keeps Aero Snap, resize borders, shadow and rounded corners; it loses only the
  Windows 11 Snap Layouts flyout (see `accepted-tradeoffs.md`).

### Typing into the game's chat

- **Rights, not the keys.** `SendInput` "is subject to UIPI. Applications are permitted to inject
  input only into applications that are at an equal or lesser integrity level", and "neither
  GetLastError nor the return value will indicate the failure was caused by UIPI blocking"
  (learn.microsoft.com, `SendInput`). `RegisterHotKey`'s `WM_HOTKEY` does reach a lower-integrity
  process, so the shortcut fires while every key it types into a higher one is dropped.
- The owner's report (2026-11-02): pressing the callout's shortcut in a game started from WeGame
  showed and typed nothing, and their winer had started with `elevated=false` (its log, 2026-11-01
  12:03:12Z) and connected anyway, since the client's command line reads with
  `PROCESS_QUERY_LIMITED_INFORMATION`. WeGame starts the client elevated (above); a game it starts
  takes its token. ZuAnBot, which types into the game the same way (Enter, the text as Unicode,
  Enter; `/all ` for all chat), asks for `requireAdministrator` in its manifest.
- **Not measured at first** (the first two measured since, below): that the game itself runs
  elevated, that an elevated winer's keys arrive, and that `/all ` reaches all chat on Tencent's
  servers. From 0.0.19 winer reads the game window's token before typing (`elevation::token_of`)
  and types nothing when it is outranked (the `needsAdmin` notice), and asks once at connect to
  restart elevated when in-game typing is set up; the owner's first test in a WeGame game is the
  measurement. If an elevated winer's log shows the
  typing and the chat stays empty, another cause (anti-cheat dropping injected input) is next.
- **The shortcuts never reached winer in a game** (the owner's PC, 2026-11-03, the 0.0.19 test
  build): the client outranked winer, winer restarted elevated (`elevated=true`, 12:28:45Z) and
  registered Alt+3 and Alt+5. Every press in the lobby and in champ select is in its log (12:28 to
  13:47Z; at 13:47:35Z Alt+5 posted a line in champ select's chat), and not one in the three games
  between (13:09 to 13:42Z, 13:44 to 13:46Z, from 13:48Z), though the owner pressed Alt+5 in them.
  The logs of 2026-11-01 and 2026-11-02 hold no in-game press either. So `RegisterHotKey`'s
  `WM_HOTKEY` does not come while the game is in front, whatever winer's rights. One documented way a
  window in front does that is raw input with `RIDEV_NOHOTKEYS` ("the application-defined keyboard
  device hotkeys are not handled", learn.microsoft.com, `RAWINPUTDEVICE`); which way the game does
  it is not measured. ZuAnBot, which works in these games, listens through a `WH_KEYBOARD_LL` hook.
  From the next build, while a game runs (`GameStart`, `InProgress`, `Reconnect`) winer installs one
  too (`game_keys.rs`): an exact combination winer holds, pressed with the game's window in front,
  goes to winer and not the game; every other key passes, and none is logged. The log says
  `listening for winer's shortcuts in the game`, and `a shortcut pressed in the game` for each press.
- **Measured with the hook** (the same PC, test build 47fe510, 2026-11-03): winer, started elevated,
  logged `listening for winer's shortcuts in the game` at each game's `GameStart` and `stopped
listening` at its end; in a WeGame ARAM game, Alt+5 at 15:13:19Z and 15:17:35Z logged `a shortcut
pressed in the game`, then `typing into the game's chat messages=1 all=false elevated=true
game=Elevated` and `ComebackSent { place: Team }`, and the owner read the line in the team chat.
  So an elevated winer's synthesized keys do reach a WeGame game, and nothing dropped them. Still
  not measured: `/all ` on Tencent's servers, and the callout typed in a game.
- **A key held by something else stopped every line** (the owner's PC, test build 9d35b2c,
  2026-12-05): Ctrl+1, a quick message to all, logged `a shortcut pressed in the game` each time,
  then `a key was still down after the wait; nothing typed keys=["0x11", "0x85", "0xa2"]` 1.5 s
  later (Ctrl and left Ctrl, held between presses), and once `keys=["0x85"]` alone; six minutes
  later in the next game, 0x85 again. 0x85 is F22, which no keyboard has: some mouse's or
  keyboard's software kept it down all along (which one was not found). Typing waited for every
  key from Backspace up; from then on it waited only for the modifiers, since a key held from
  before the shortcut does not repeat (only the last key pressed does: the shortcut's own, whose
  repeats the hook takes), and from 2026-12-07 it waits for none of them (below).

### Typing a line at once (2026-12-07)

The owner's decision of 2026-12-07: one press sends one line, typed as soon as the shortcut is
pressed. What typing does since (`game_chat`), and what of it is measured:

- **Lifting rather than waiting.** Every typing, a quick message's, a random line's or the
  callout's, reads the modifiers' own keys (`VK_LSHIFT` to `VK_RWIN`) before each batch it sends and
  injects the key-up of each one down at the head of that batch (`game_chat::type_on`,
  `game_chat::lifts`; right Ctrl and Alt and both Windows keys as extended keys), and never presses
  them again: the ones held as the shortcut was pressed come up with the first `Enter`, and one
  pressed while the line is typed (Shift for the game, or a shortcut pressed again while a line of
  several messages goes out) with the next batch, so no `Enter` typed is a Shift+Enter or an
  Alt+Enter. The owner's Ctrl+1 above is why typing lifts rather than waits: Ctrl held between
  presses, so every press waited 1.5 s and typed nothing. `SendInput` "does not reset the keyboard's
  current state. Any keys that are already pressed when the function is called might interfere
  with the events that this function generates. To avoid this problem, check the keyboard's state
  with the GetAsyncKeyState function and correct as necessary" (learn.microsoft.com, `SendInput`).
  Before an Alt or Windows key-up it presses and releases virtual key 0xE8, "Unassigned" in
  Microsoft's list: the hook took the shortcut's own key from the game, so Windows saw Alt or
  Windows go down with no key after it, and would open Start when Windows comes up so, or give the
  window's menu the keyboard when Alt does (AutoHotkey's `#MenuMaskKey` masks a hotkey's Alt and
  Windows the same way, `vkE8` the usual choice). A batch that lifts any logs `lifting the modifiers
held lifted=["0xa2"]` just before it goes.
- While the user still holds a lifted modifier Windows reads it up, so the hook's
  `GetAsyncKeyState` no longer sees it. The hook keeps which modifiers the user holds from the
  events it sees, and one an injected key-up lifted still counts until the user's own key-up
  (`Matcher::injected`): Ctrl+1 pressed again with Ctrl still held is still Ctrl+1. A hook put in
  again forgets them, and the presses it had taken too. It keeps up to three presses other keys
  went down over, each still told when its key comes up (match details' release).
- **The text as one batch.** Each message's characters go out in one `SendInput` call, between
  `Pause::Open` (150 ms after the `Enter` that opens the chat) and `Pause::Send` (80 ms before the
  `Enter` that sends); the typing measured on 2026-11-03 waited 8 ms between two characters
  (`Pause::Char`, gone). `SendInput`'s events "are not interspersed with other keyboard or mouse
  input events inserted either by the user (with the keyboard or mouse) or by ... other calls to
  SendInput" (learn.microsoft.com), so a key of the user's can still land in either pause, not
  between two characters. `Pause::Open`, `Pause::Send` and `Pause::Message` stay as measured.
- **The 600 ms floor.** Typing starts no sooner than `Pause::Message` (600 ms) after the last line
  it typed, whatever sent it (`game_chat::Floor`): two shortcuts, the callout and a line, or a
  custom spacing under 0.6 s never put an `Enter` into a chat box still open. A line that typed
  nothing does not count. The pause is the measured typing's, not a measured minimum.
- **One press at a time.** The shell carries out one press of the chat shortcuts at a time
  (`hotkey::Hotkey::sending`), from the press until its line has gone out: posted to champ
  select's chat, or typed into the game, the floor's wait included. A press meanwhile is not
  queued; its notice says so (`CalloutSkip::Busy`, `PhraseSkip::Busy`: 上一句还没发完), where until
  2026-12-07 it vanished without one. With a custom spacing under 0.6 s and presses 0.4 s apart,
  about every other press is such a one.
- **The custom spacing** (`comeback.spacing`, 自定义发送间隔, experimental, off): 0.1 to 3 s instead
  of `comeback::SPACING` (3 s) between two lines of the Quick chat page and a trade's; a press within
  it sends nothing, and its notice names the spacing in force (`spacingMs`). The test build of
  2026-12-06 saved the same switch as `comeback.holdRepeat`, which is still read.
- **Not measured**: lifting before every batch (Ctrl+1 with Ctrl held between presses; a quick tap
  whose own key-ups come after winer's; a held Alt or Windows shortcut, where Start should stay
  shut and the game's chat still open on `Enter`; what the game makes of 0xE8, of the injected
  key-ups, of the user's own key-up later for a key Windows already reads up, and of a modifier the
  user still holds: Ctrl+Q right after a line may reach it as Q); the text as one batch (that the
  chat box takes up to 80 UTF-16 units arriving at once, and that 80 ms is enough for them before
  the last `Enter`); champ select's chat at a custom spacing of 0.1 s (whether the server limits or
  drops lines sent that close).
- **Hold to repeat** (长按连发, the test build of 2026-12-06, never measured) was dropped on
  2026-12-07: a held shortcut sent its line again at the interval until let go. What it read from
  the locked libraries' sources: global-hotkey 0.8.0 registers every combination with
  `MOD_NOREPEAT`, so a held one posts a single `WM_HOTKEY`, and reports `Released` from a thread
  that polls the key's `GetAsyncKeyState` every 50 ms, which reads 0 when "UI Privilege Isolation
  (UIPI) prevents the calling thread from accessing the foreground thread" (learn.microsoft.com).
  winer ignores that release again: a chat shortcut's repeats and release do nothing, and match
  details' release comes from the hook.

### A window above the game (match details)

The match details panel (`details.rs`) is a second window shown above the game while its shortcut
is held. What the locked libraries do with it, read from their sources (tauri 2.11.5, tao 0.35.3,
wry 0.55.1, 2026-12-02); **nothing here is measured on hardware yet** but the two full-screen runs
below:

- `WebviewWindowBuilder::focused(false)` makes tao show the window with `SW_SHOWNOACTIVATE` at every
  `show()` (the flag is set once at creation and kept), and wry skips `MoveFocus` as the page loads.
  `focusable(false)` is `WS_EX_NOACTIVATE`. No show path calls `SetForegroundWindow`, `SetFocus`,
  `BringWindowToTop` or `SetActiveWindow`; `set_focus()` does (`SetForegroundWindow`, then a
  synthesized Alt and again), so winer's `window::show` cannot show the panel.
- tao rewrites `GWL_STYLE` and `GWL_EXSTYLE` from its own flags whenever they change, every show and
  hide included: a style winer adds itself (`WS_EX_TOOLWINDOW`, `WS_DISABLED`) is gone after the next
  `show()`. tao gives every window without an owner `WS_EX_APPWINDOW`, and `skip_taskbar` only calls
  `ITaskbarList::DeleteTab`. So the panel is owned by a hidden window of winer's own, and disabled
  again after each show.
- An owned window follows its owner's topmost state (`SetWindowPos`: a topmost window made
  non-topmost takes its owned windows with it), which is why the panel's owner is not the main
  window: `hotkey::unpin` takes the main window off the top.
- Both WebViews must start with the same browser arguments: WebView2 refuses a second one with
  others in the same user data folder (`HRESULT_FROM_WIN32(ERROR_INVALID_STATE)`, 0x8007139F,
  learn.microsoft.com, `CreateCoreWebView2EnvironmentWithOptions`). wry's own default arguments
  also carry `--autoplay-policy=no-user-gesture-required`, which `window.rs`'s list leaves out for
  both windows alike.
- A medium-integrity process's `WH_KEYBOARD_LL` hook hears no keys meant for an elevated window in
  front (UIPI: reading input at every integrity level is UIAccess's alone, learn.microsoft.com,
  "Windows Integrity Mechanism Design"). Only an elevated winer has been measured in a game (above).
- The game's `General.WindowMode` (`/lol-game-settings/v1/game-settings`, also `game.cfg`): the
  owner's PC reads 0 (2026-12-01). That 0 is full screen is what the tools that write the setting
  agree on, and what the two games below that read 0 did (the owner's PC, 2026-12-04 and
  2026-12-05): each left the front as the panel showed, the second leaving full screen too. Which
  of 1 and 2 is borderless those tools disagree on, and Riot publishes neither. winer only tells 0
  apart: over full screen it still shows the panel, and stops for the run once the game leaves the
  front within 2 s of a showing (`details.rs`).
- **Measured over full screen** (the owner's PC, 2026-12-04, winer's log, Hextech ARAM,
  `WindowMode` 0, fullscreen optimizations not disabled: `GameConfigStore` `FSEBehaviorMode` 0, no
  `DISABLEDXMAXIMIZEDWINDOWEDMODE` layer): `match details shown over a game in full screen`, then
  157 ms later `match details hidden reason="the game left the foreground"`, then `not shown over
full screen again in this run minimized=false after_ms=150`. Which window took the front, and what
  the game did next, was not recorded.
- **Measured with the panel kept up over full screen** (the owner's PC, test build 9d35b2c,
  2026-12-05 15:49:20Z, winer's log, Hextech ARAM, `WindowMode` 0). The test builds had an
  experimental switch, `general.details_full_screen_force` (设置 › 通用, 「全屏下也弹出，不自动收起」),
  that kept the panel up over full screen with the game out of the front; it was on. The panel
  showed (`forced=true`); 154 ms later no window was in front at all (`process` and `class` logged
  as `-`, so not the panel either), and the game's window was `0,0,1,1`: the game had left full
  screen. At 306 ms the panel went, and Windows brought the game back to the front when winer asked
  (`SetForegroundWindow`); a second after the showing the game was in front at 2560×1440. So no
  window stays over a game in exclusive full screen: the game leaves full screen instead. Only
  drawing into the game would show above it, and that was declined (ban risk). The switch was
  removed for this on the owner's decision (2026-12-06), before any release. What stays is the
  path the 2026-12-04 run took: over full screen winer still shows the panel, and once the game
  leaves the front within 2 s of a showing it takes the panel down, shows it over full screen no
  more in this run, and says once to set the game's window mode to 「无边框」 (borderless), the way
  to see the panel over a game. The panel over a borderless game is not measured yet.
- The game binds `` ` `` alone to "Target champions only" (`evtChampionOnly` in the captured
  `input-settings.json`); nothing there binds `Ctrl` + `` ` ``. The hook takes the combination, so
  the game never sees it; whether the game would have read `` ` `` with `Ctrl` held is not measured.

To measure on the QA host, with the owner's consent for a game: the panel above a borderless game
and the game still in front (`GetForegroundWindow` before and after); a click on the panel; Alt+Tab
and the taskbar while it shows; `WindowMode` read after choosing full screen in the game (expected
0), then windowed and borderless (1 and 2, in some order); over a game in full screen, whether the
panel shows and the game stays in front and in full screen (winer logs `match details over a game in
full screen: what is in front` as the watch first looks and a second on, with the foreground
window's `process` and `class`, `panel`, `game`, `minimized`, `game_rect` and `monitor`, and a
warning when the game left the front as it showed); an elevated game with winer not elevated
(expected: no key heard).
