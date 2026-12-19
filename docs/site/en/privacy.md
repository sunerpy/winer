# Data and privacy

winer has no account and needs no login. It sends its author's statistics server a device record
with no game account or game in it, described under Usage statistics below; besides that, these are
the only places it connects to:

| Connection                                                                                     | What it sends                                                                                                                                               | What for                                                                                                                                                                                   |
| ---------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| The League client on your PC                                                                   | the local credentials the client generates                                                                                                                  | reading your summoner, games and history; carrying out the automation                                                                                                                      |
| Your region's match-history server                                                             | the access token the client got at sign-in                                                                                                                  | paging through match history, at addresses like `nj100-sgp.lol.qq.com`                                                                                                                     |
| ARAM.GG                                                                                        | a plain web request, with the champion when reading statistics                                                                                              | what Hextech ARAM's augments do (can be turned off in **Automation › Builds**); Hextech ARAM's augment statistics when Tencent's do not answer                                             |
| The Tencent League app                                                                         | the champion, lane and patch                                                                                                                                | the build panel's statistics from the Chinese servers, at `mlol.qt.qq.com`                                                                                                                 |
| OP.GG                                                                                          | the champion, mode and lane                                                                                                                                 | the build panel's statistics from the world, at `lol-api-champion.op.gg`                                                                                                                   |
| GitHub                                                                                         | a plain web request                                                                                                                                         | checking for and downloading updates (with **Check for updates automatically** off in **Settings › About**, only when you click **Check for updates**)                                     |
| jsDelivr and GitHub                                                                            | a plain web request                                                                                                                                         | only when you press download in **Quick chat › Online library**: the open 祖安语录 library, from jsDelivr's mirrors first, then GitHub                                                     |
| winer's statistics server (its address is set when a release is built; Aliyun, mainland China) | a random install id, winer's version, Windows' version number, the display languages, whether the client is connected                                       | counting how many PCs use winer and how many still run each version, see Usage statistics below                                                                                            |
| WeGame's 战绩 page                                                                             | what a browser sends as it opens the page, with its cookies once logged in                                                                                  | the experimental WeGame career figures: once on, loaded in a hidden window so that the page keeps you logged in; closed by **Log out**, and not connected again until **Log in to WeGame** |
| `www.wegame.com.cn`'s lookups                                                                  | the cookie of the WeGame session you log in to in winer; the Riot IDs of the players in your games (search) and their WeGame account ids and areas (lookup) | the experimental WeGame career figures, once logged in: 30 requests a game at most, and up to 5 to confirm each login (the **Live game** page)                                             |

WeGame's 战绩 page (`www.wegame.com.cn/helper/lol/v2/index.html`) runs WeGame's own scripts in winer's
hidden window and, as in a browser, connects to WeGame and the QQ login and CDN addresses it loads;
**Log in to WeGame** first opens WeGame's home page (`www.wegame.com.cn/home/`) in it for you to log in.
winer itself asks `www.wegame.com.cn`'s lookups only once you are logged in.

The build panel reads the statistics of the champion on the Live game page only (yours, in champ
select and in the game); while item sets are written by themselves, Apply my setup automatically is
on (as it is by default) or the client's runes panel shows, champ select also reads them once for
the champion you hover
or lock in. A request carries the champion, mode, lane and patch and nothing about your account or
any player; with **Builds** off in **Automation › Builds**, nothing is read.

The client's credentials and access token are used in memory only; they are never written to the
settings file or a log. The WeGame login is kept by WebView2 in a folder of its own (below); winer
itself writes it to neither the settings nor a log. The session cookies WeGame's site sends its lookups,
the login's among them, would go as winer closes: winer gives them an expiry 30 days on (again
as WeGame renews them), so that WebView2 keeps them in that folder and a restart of winer keeps the
login. winer reads it from the login window for each lookup, keeping
nothing. WeGame's answers are cached in memory only, and go into no callout, share
card or export.

## Usage statistics

While it runs, winer sends usage statistics, and this cannot be turned off. The first time you open
winer, or open its window after updating to a version that sends them, it says so once.
**Settings › About › Usage statistics** shows, at any time, exactly what is sent, when the last report
went and how, and this PC's install id. Local, debug and fork builds have no statistics server built
in: they send nothing and say nothing.

### What is sent

| Item                            | Example                                | Note                                                                                                                                                         |
| ------------------------------- | -------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Install id                      | `7f3c9a2e-5b1d-4c8e-9a0f-3e6b2d1c41d8` | made at random on this PC the first time winer runs, unrelated to its hardware, QQ, WeChat or game account                                                   |
| Event                           | start, running, exit                   | 30 seconds after start, every 10 minutes while running (give or take a minute) and at exit, under 1 KB each; a failed one is dropped, never resent or queued |
| winer's version                 | `0.0.28`                               |                                                                                                                                                              |
| Windows' version number         | `10.0.26100`                           | the version number only: no patch level, device model or hardware                                                                                            |
| Display languages               | `zh-CN` (winer), `zh-CN` (Windows)     | from a short list of common languages; anything else is sent as `other`                                                                                      |
| Whether the client is connected | yes                                    | yes or no only: no region, account or game                                                                                                                   |

Not sent: your game account, summoner name and Riot ID, region, history and games, friends, player
marks and notes, settings, the computer's or user's name, file paths and hardware.

The reports go straight to the statistics server, not through the system's proxy, as match history
is read. Each is signed with this version's key, and the server takes signed requests alone. That key
ships inside winer and can be extracted from it: the signature only shows a request was signed with
this version's key, not that it came from winer; it keeps nothing secret, and the server treats every
request as untrusted all the same.

### What the server does and keeps

- The statistics server (its address is set when a release is built) runs on Aliyun in mainland
  China; the data does not leave China.
- The server sees your IP address. It works out the province from it (the country outside China)
  with an IP database on the server itself, and the statistics keep the province alone. **No IP is
  kept**: not in the statistics, the backups or a log, and there is no access log. To limit abuse,
  the address is held in memory only, for 10 minutes at most.
- Kept: the install id, the latest values of the items above, the province, when the PC was first
  and last heard from, how many "running" reports it has sent, and for each day it sent anything,
  that day's winer version, Windows version number and province (one row a day).
- 180 days after a PC last sent, all its records are deleted; what remains are totals without any
  install id (how many PCs were in use on a day, how many were online every 10 minutes). The server
  backs up once a day and keeps the latest 7, so a deleted record stays in a backup for 7 days at most.
- Only the author looks at them; they go to no third party and are used for no advertising.
- To have a PC's records deleted, send the install id from **Settings › About › Usage statistics** to
  [nkuzhangshn@gmail.com](mailto:nkuzhangshn@gmail.com) and the author deletes them by hand. The reports cannot be stopped, so the
  PC shows up again under the same install id the next time it sends; once winer is uninstalled, its
  records are deleted after 180 days.
- The server's code is in the repository's [`server/`](https://github.com/sunerpy/winer/tree/main/server)
  folder, to check what it takes and what it keeps.

## What stays on your computer

| What                                                                                 | Where                                                                                 | How long, and how large at most                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| ------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Settings                                                                             | `%APPDATA%\app.winer.desktop\settings.json`                                           | kept, a few KB                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| Your own setups (runes and spells)                                                   | `%APPDATA%\app.winer.desktop\loadout-presets.json`                                    | kept, a few hundred bytes for each one you save; cleared in **Automation**                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| Last-game setups of older versions                                                   | `%APPDATA%\app.winer.desktop\loadouts.json`                                           | written by 0.0.24 and earlier, no longer used; deleted in **Automation**                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| Player marks (marks and notes)                                                       | `%APPDATA%\app.winer.desktop\notes.json`                                              | kept, 5,000 players at most, 200 characters of note each; stays on this PC, never sent and not in the settings backup; deleted, cleared, exported and imported on the **Player marks** page                                                                                                                                                                                                                                                                                                                                                                                            |
| The client version last seen                                                         | `%APPDATA%\app.winer.desktop\diagnostics.json`                                        | kept, the version number alone, for the self-check after the client updates                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| The record of the new-features introduction, the Star invitation and the WeChat card | `%APPDATA%\app.winer.desktop\onboarding.json`                                         | kept, about 1 KB at most: the newest version introduced, whether this is a new install, whether the Get started card was closed, the days connected to the client and the games watched to their end (with the last day counted and the ids of the last 10 games, only to count each once), in which versions and when the Star invitation asked (the last 4) and whether **Star it on GitHub** was pressed, which version of the usage statistics' notice was shown, and in which versions and when the WeChat card showed (the last 5) and whether **Already following** was pressed |
| The usage statistics' install id                                                     | `%APPDATA%\app.winer.desktop\telemetry.json`                                          | made the first time a version that sends statistics runs, a few dozen bytes, kept; replaced by a new one if the file is damaged; a version that sends nothing makes none                                                                                                                                                                                                                                                                                                                                                                                                               |
| The downloaded online library                                                        | `%APPDATA%\app.winer.desktop\comeback-library.json`                                   | only once you download it, about 200 KB; **Remove** in **Quick chat › Online library** deletes it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| Game settings backups                                                                | `%LOCALAPPDATA%\app.winer.desktop\game-settings`                                      | 10 at most, a few KB each; a new one past that removes the oldest                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| The bundled Pengu Loader and plugin                                                  | `%LOCALAPPDATA%\app.winer.desktop\pengu`                                              | about 0.5 MB, updated with winer                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| Logs                                                                                 | `%LOCALAPPDATA%\app.winer.desktop\logs`                                               | the last 7 days, 50 MB in all and 10 MB a file at most; past that the oldest files go first                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| The window's WebView data                                                            | `%LOCALAPPDATA%\app.winer.desktop\EBWebView`                                          | its page cache 32 MB at most; the rest are components WebView2 downloads and updates itself                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| The WeGame login window's web data (its login cookies included)                      | `%LOCALAPPDATA%\app.winer.desktop\wegame`                                             | only once the experimental WeGame career figures are on; its login cookies kept 30 days from WeGame's last renewal; kept until you log out or turn the feature off, then deleted (when its files are in use, at winer's next start, and never used again before that); **Clear cache** leaves it                                                                                                                                                                                                                                                                                       |
| Update installers                                                                    | folders starting `winer-` and containing `-updater-` in the system's temporary folder | removed when winer next starts after the update                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| History cache                                                                        | `%LOCALAPPDATA%\app.winer.desktop\history`                                            | on by default, 256 MB at most by default (128 MB to 2 GB to choose from); past that the players met in games go first, then those viewed longest ago, your own last; change the limit, turn it off (which deletes it) or clear it in **Settings › About › Storage**; **Clear cache** leaves it                                                                                                                                                                                                                                                                                         |

Logs are kept by day (UTC dates). winer checks them when it starts and once a day while it runs, and
removes the files past those limits.

The **history cache** holds the games of yours, of the players you viewed and of the players you
met in the same game (those whose history champ select, the game or the lobby read): each game with
its ten players' Riot IDs, champions and figures, plus those players' profiles and ranks, and the
client's tables of champion, item and queue names. It lets history open without the client and
spares reading a game from the match-history server twice. It holds no sign-in credentials or
tokens and is uploaded nowhere; it is kept apart by signed-in account, and another account never
sees it. Anyone else using the PC can read those Riot IDs and games in that folder; if you would
rather not keep them, turn it off, which deletes the file at once. Uninstalling winer with "Delete
the application data" ticked removes the whole `%LOCALAPPDATA%\app.winer.desktop` with it.

While it runs, winer also caches icons, match history, players and builds in memory: pictures 32 MB
at most, everything else a number of entries at most. What goes unused for a while is let go on a
schedule. Those caches in memory all go when winer quits; the history cache above is on disk and
stays.

**Storage** in **Settings › About** lists how large each of these is and its limit. **Clear cache**
removes old logs, update installers and the caches in memory, and clears the WebView's cache the next
time winer starts; the history cache, the settings, your own setups, the game settings backups and
the WeGame login stay. The history cache has its own **Clear history cache** beside it.

The new-features introduction's words and pictures come with winer: opening it reads nothing from
the network. **GitHub Star** in **Settings › About** and **Star it on GitHub** in the Star invitation
only have your default browser open `https://github.com/sunerpy/winer`; winer sends GitHub nothing
itself, and does not know or check whether you starred it.

The QR code in **Settings › About › WeChat** and in the WeChat card is a picture that comes with
winer: showing it reads nothing from the network. winer does not know or check whether you follow
the account: **Already following** is only what you tell winer on this PC, kept in
`onboarding.json` above so the card does not come again. Following or not changes nothing in winer.

## The client plugin

The plugin runs in the client's interface pages and connects only to a port winer opens on your
computer, with a token winer hands it. It reaches no outside address.

## This site

firlab.app is a static site hosted on GitHub Pages. winer opens it in your browser and sends it
nothing itself.
