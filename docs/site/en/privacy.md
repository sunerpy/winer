# Data and privacy

winer has no account, collects no usage data and runs no server of its own. These are the only
places it connects to:

| Connection                         | What it sends                                                                                                                                               | What for                                                                                                                                                                                   |
| ---------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| The League client on your PC       | the local credentials the client generates                                                                                                                  | reading your summoner, games and history; carrying out the automation                                                                                                                      |
| Your region's match-history server | the access token the client got at sign-in                                                                                                                  | paging through match history, at addresses like `nj100-sgp.lol.qq.com`                                                                                                                     |
| ARAM.GG                            | a plain web request, with the champion when reading statistics                                                                                              | what Hextech ARAM's augments do (can be turned off in **Settings › General**); Hextech ARAM's augment statistics when Tencent's do not answer                                              |
| The Tencent League app             | the champion, lane and patch                                                                                                                                | the build panel's statistics from the Chinese servers, at `mlol.qt.qq.com`                                                                                                                 |
| OP.GG                              | the champion, mode and lane                                                                                                                                 | the build panel's statistics from the world, at `lol-api-champion.op.gg`                                                                                                                   |
| GitHub                             | a plain web request                                                                                                                                         | checking for and downloading updates (with **Check for updates automatically** off in **Settings › About**, only when you click **Check for updates**)                                     |
| jsDelivr and GitHub                | a plain web request                                                                                                                                         | only when you press download in **Quick chat › Online library**: the open 祖安语录 library, from jsDelivr's mirrors first, then GitHub                                                     |
| WeGame's 战绩 page                 | what a browser sends as it opens the page, with its cookies once logged in                                                                                  | the experimental WeGame career figures: once on, loaded in a hidden window so that the page keeps you logged in; closed by **Log out**, and not connected again until **Log in to WeGame** |
| `www.wegame.com.cn`'s lookups      | the cookie of the WeGame session you log in to in winer; the Riot IDs of the players in your games (search) and their WeGame account ids and areas (lookup) | the experimental WeGame career figures, once logged in: 30 requests a game at most, and up to 5 to confirm each login (**Settings › Experimental**)                                        |

WeGame's 战绩 page (`www.wegame.com.cn/helper/lol/v2/index.html`) runs WeGame's own scripts in winer's
hidden window and, as in a browser, connects to WeGame and the QQ login and CDN addresses it loads;
**Log in to WeGame** first opens WeGame's home page (`www.wegame.com.cn/home/`) in it for you to log in.
winer itself asks `www.wegame.com.cn`'s lookups only once you are logged in.

The build panel reads the statistics of the champion on the Live game page only (yours, in champ
select and in the game); while item sets are written by themselves, Apply my setup automatically is
on (as it is by default) or the client's runes panel shows, champ select also reads them once for
the champion you hover
or lock in. A request carries the champion, mode, lane and patch and nothing about your account or
any player; with **Builds** off in **Settings › General**, nothing is read.

The client's credentials and access token are used in memory only; they are never written to the
settings file or a log. The WeGame login is kept by WebView2 in a folder of its own (below); winer
itself writes it to neither the settings nor a log. The session cookies WeGame's site sends its lookups,
the login's among them, would go as winer closes: winer gives them an expiry 30 days on (again
as WeGame renews them), so that WebView2 keeps them in that folder and a restart of winer keeps the
login. winer reads it from the login window for each lookup, keeping
nothing. WeGame's answers are cached in memory only, and go into no callout, share
card or export.

## What stays on your computer

| What                                                                | Where                                                                                 | How long, and how large at most                                                                                                                                                                                                                                                                                                                                                                                     |
| ------------------------------------------------------------------- | ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Settings                                                            | `%APPDATA%\app.winer.desktop\settings.json`                                           | kept, a few KB                                                                                                                                                                                                                                                                                                                                                                                                      |
| Your own setups (runes and spells)                                  | `%APPDATA%\app.winer.desktop\loadout-presets.json`                                    | kept, a few hundred bytes for each one you save; cleared in **Automation**                                                                                                                                                                                                                                                                                                                                          |
| Last-game setups of older versions                                  | `%APPDATA%\app.winer.desktop\loadouts.json`                                           | written by 0.0.24 and earlier, no longer used; deleted in **Automation**                                                                                                                                                                                                                                                                                                                                            |
| Player notes                                                        | `%APPDATA%\app.winer.desktop\notes.json`                                              | kept, 5,000 notes at most, 200 characters each; deleted in **Tools › My notes**                                                                                                                                                                                                                                                                                                                                     |
| The client version last seen                                        | `%APPDATA%\app.winer.desktop\diagnostics.json`                                        | kept, the version number alone, for the self-check after the client updates                                                                                                                                                                                                                                                                                                                                         |
| The record of the new-features introduction and the Star invitation | `%APPDATA%\app.winer.desktop\onboarding.json`                                         | kept, a few hundred bytes: the newest version introduced, whether this is a new install, whether the Get started card was closed, the days connected to the client and the games watched to their end (with the last day counted and the ids of the last 10 games, only to count each once), and how often and when the Star invitation asked, and whether **Don't ask again** or **Star it on GitHub** was pressed |
| The downloaded online library                                       | `%APPDATA%\app.winer.desktop\comeback-library.json`                                   | only once you download it, about 200 KB; **Remove** in **Quick chat › Online library** deletes it                                                                                                                                                                                                                                                                                                                   |
| Game settings backups                                               | `%LOCALAPPDATA%\app.winer.desktop\game-settings`                                      | 10 at most, a few KB each; a new one past that removes the oldest                                                                                                                                                                                                                                                                                                                                                   |
| The bundled Pengu Loader and plugin                                 | `%LOCALAPPDATA%\app.winer.desktop\pengu`                                              | about 0.5 MB, updated with winer                                                                                                                                                                                                                                                                                                                                                                                    |
| Logs                                                                | `%LOCALAPPDATA%\app.winer.desktop\logs`                                               | the last 7 days, 50 MB in all and 10 MB a file at most; past that the oldest files go first                                                                                                                                                                                                                                                                                                                         |
| The window's WebView data                                           | `%LOCALAPPDATA%\app.winer.desktop\EBWebView`                                          | its page cache 32 MB at most; the rest are components WebView2 downloads and updates itself                                                                                                                                                                                                                                                                                                                         |
| The WeGame login window's web data (its login cookies included)     | `%LOCALAPPDATA%\app.winer.desktop\wegame`                                             | only once the experimental WeGame career figures are on; its login cookies kept 30 days from WeGame's last renewal; kept until you log out or turn the feature off, then deleted (when its files are in use, at winer's next start, and never used again before that); **Clear cache** leaves it                                                                                                                    |
| Update installers                                                   | folders starting `winer-` and containing `-updater-` in the system's temporary folder | removed when winer next starts after the update                                                                                                                                                                                                                                                                                                                                                                     |

Logs are kept by day (UTC dates). winer checks them when it starts and once a day while it runs, and
removes the files past those limits.

While it runs, winer also caches icons, match history, players and builds in memory: pictures 32 MB
at most, everything else a number of entries at most. What goes unused for a while is let go on a
schedule, and all of it goes when winer quits.

**Storage** in **Settings › About** lists how large each of these is and its limit. **Clear cache**
removes old logs, update installers and the caches in memory, and clears the WebView's cache the next
time winer starts; the settings, your own setups, the game settings backups and the WeGame login stay.

The new-features introduction's words and pictures come with winer: opening it reads nothing from
the network. **GitHub Star** in **Settings › About** and **Star it on GitHub** in the Star invitation
only have your default browser open `https://github.com/sunerpy/winer`; winer sends GitHub nothing
itself, and does not know or check whether you starred it.

## The client plugin

The plugin runs in the client's interface pages and connects only to a port winer opens on your
computer, with a token winer hands it. It reaches no outside address.

## This site

firlab.app is a static site hosted on GitHub Pages. winer opens it in your browser and sends it
nothing itself.
