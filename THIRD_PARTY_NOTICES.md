# Third-party notices

winer is MIT licensed (`LICENSE`). It ships the following third-party components in its binaries,
each under its own licence.

## Pengu Loader

`vendor/pengu-loader/core.dll`, from [Pengu Loader](https://github.com/PenguLoader/PenguLoader)
v1.1.6, is embedded in winer and written to winer's data folder to load the in-client plugin
(`vendor/pengu-loader/README.md`).

```text
MIT License

Copyright (c) 2024 Pengu Loader

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## SQLite and rusqlite

The history cache (`crates/core/src/history_store.rs`) keeps its file with
[SQLite](https://sqlite.org/) 3.55.0, compiled into winer from the amalgamation that
[`libsqlite3-sys`](https://crates.io/crates/libsqlite3-sys) 0.41.0 bundles, through
[`rusqlite`](https://crates.io/crates/rusqlite) 0.44.0. SQLite is in the public domain
(<https://sqlite.org/copyright.html>). `rusqlite` and `libsqlite3-sys` are MIT licensed:

```text
Copyright (c) 2014 The rusqlite developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

## GitHub mark

The window draws GitHub's mark (`app/frontend/src/ui/GitHubMark.tsx`) from the path of Octicons'
`mark-github` ([primer/octicons](https://github.com/primer/octicons), MIT, Copyright (c) GitHub
Inc.). The mark is GitHub's trademark; winer shows it, unchanged and in one colour, only to link to
its own repository, as GitHub's logo guidelines allow.

## League of Legends cover art

The six optional Ahri covers in `app/frontend/src/assets/covers/` come from Riot Games’ [Data Dragon](https://developer.riotgames.com/docs/lol#data-dragon) splash collection (Ahri 0, 3, 27, 28, 76 and 86). League of Legends and the artwork are the property of Riot Games, Inc. winer is an independent project and is not endorsed by Riot Games.

## Libraries

The Rust crates and npm packages winer is built from are listed with their versions in
`Cargo.lock` and `pnpm-lock.yaml`, each under its own licence. For the Windows build's Rust crates
those are MIT and Apache-2.0 for almost all of them, plus BSD-3-Clause, ISC, Zlib and Unicode-3.0,
and MPL-2.0 for `cssparser`, `cssparser-macros`, `dtoa-short`, `option-ext` and `selectors`, which
are used unmodified; their source is on crates.io at the versions `Cargo.lock` names.
