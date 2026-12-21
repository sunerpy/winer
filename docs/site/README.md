# winer's documentation site

The pages of <https://firlab.app/winer/>: Chinese at the root, English under `en/`, each page at the
same path in both. They live here, next to the code they describe, so a change to what a user sees
updates its page in the same pull request. The site itself (VitePress configuration, theme, build
checks) lives in [sunerpy/firlab](https://github.com/sunerpy/firlab) under `winer/`, whose
`scripts/sync-winer-docs.sh` copies these files and the mark (`app/src-tauri/app-icon.svg`) over.

## Writing

- Standard written Chinese and plain English; no colloquialisms, no names of winer's code.
- A page says what a user sees and does: the window's own labels in bold, keys in `code`.
- Every page exists in both languages; a link inside the site has no extension (`/guide/install`,
  `/en/guide/install`).
- Components the site registers: `HomeIndex`, `HomeSteps`, `SplitBlock`, `HomePrivacy`,
  `ScreenFigure`, `StatusTag`, and VitePress's `Badge`. The sync refuses any other tag.

## The home page

`index.md` and `en/index.md` carry the home page's data in a `home:` frontmatter block, checked at
build time by firlab's `winer/src/.vitepress/theme/data/home-schema.ts`: `facts` (two or more),
`visual.desktop`, `index` (feature groups, each item with a `status` of `available`, `experimental`,
`building` or `planned`), `steps`, `shots` (captures a `SplitBlock` names) and `privacy`.

## Screenshots

`public/screens/*.webp`. Every capture except `live` is real: the owner's own client and winer
window on 0.0.30, in the default Moonlight theme. Every player name, Riot ID, `#tag`, friend-list name,
the name on a chat line and the game ID is covered with an opaque bar, never blurred or pixelated; champions,
winer's pills and figures stay. One file serves both site themes: a home shot names the same path for
`light` and `dark`. WebP quality 82, at most 1920 px wide; a page's `width` and `height` are the
file's own.

- `history`, `overview`: the History page with an MVP game selected, and the overview (1920 × 1035).
- `share-card`: a saved full-game card with names turned off (1080 × 1920).
- `rating`: Settings › Rating, cropped to the dialog's border (1126 × 823).
- `pick-card`, `pick-recent`, `pick-tags`: champ select with a player's card and the runes panel, the
  card's last 10 games, and the pills with the callout in the chat (1600 × 901).
- `lobby-members`: a lobby with the Lobby panel (1600 × 901).

`live-light.webp` and `live-dark.webp` are still demo captures, until a real game with both teams side
by side is captured. They were taken from the demo client (`pnpm dev`) at a 1440 × 900 viewport (DPR 1),
WebP quality 80, the light theme for light and Hextech for dark: the Live page during a game with both
teams side by side, which the demo shows with `?ingame` (dev only, every seat of both teams with its
lane), then 并排对比 chosen in the board's header, which opens on 单排, as
`app/frontend/src/whats-new/images/SHOTS.md` describes for `side-by-side`.

## Publishing

Two workflows connect this repository to the site:

- `.github/workflows/docs-site.yml` runs on pull requests that touch the pages or the mark. It syncs
  them into a checkout of firlab's `main`, builds the site and runs `check-dist.sh`, without a
  secret. It is advisory and not part of `CI Success`.
- `.github/workflows/publish-docs-site.yml` runs after a merge to `main` that touches them. It runs
  the same sync, commits the result as `docs(winer): sync from winer@<sha>` to the branch
  `winer-docs/sync` in firlab, and opens a pull request from it, or updates the one already open.
  Once firlab's checks pass, it squash-merges the pull request at the commit that was checked, and
  firlab's deploy publishes the site. A failed check leaves the pull request open; the next run
  replaces its commit.

`publish-docs-site.yml` needs the repository secret `FIRLAB_DOCS_TOKEN`: a fine-grained personal
access token for `sunerpy/firlab` only, with Contents and Pull requests read and write and nothing
else. GitHub has no API that creates one, so it is made by hand and stored with:

```sh
gh secret set FIRLAB_DOCS_TOKEN --repo sunerpy/winer
```

Without it the workflow fails at its first step and says so, and nothing reaches firlab until
someone opens a sync pull request there by hand. `gh workflow run publish-docs-site.yml --repo
sunerpy/winer` runs it again once the token is set.
