# Third-party notices: winer-stats

winer-stats (`server/`) is MIT licensed, as winer is (`../LICENSE`). It is built from the following
third-party components, each under its own licence.

## ip2region

The IPv4 → province lookup (`src/ip2region.rs`) reads the xdb database of
[ip2region](https://github.com/lionsoul2014/ip2region), `data/ip2region_v4.xdb` at commit
`f1781b7f9b7a17c96246433d83804404f0a22120`, which `deploy/fetch-ip2region.sh` downloads on the
server; the database is not in this repository. Its reader is a small searcher written against the
xdb format of the project's own Rust binding at the same commit
(`binding/rust/ip2region/src/searcher.rs`, `maker/rust/maker/src/header.rs`), which are Apache-2.0
licensed. ip2region is dual-licensed under the Apache License 2.0 and the MIT License
(`SPDX-License-Identifier: Apache-2.0 OR MIT`, its `LICENSE.md`, read on 2026-12-15); winer-stats
uses it under the MIT License, and the Apache License 2.0 applies to the format work taken from the
binding. The Apache License 2.0's text is at <https://www.apache.org/licenses/LICENSE-2.0>.

```text
Copyright (c) 2015 Lionsoul<chenxin619315@gmail.com>

Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

## SQLite and rusqlite

The database is [SQLite](https://sqlite.org/), compiled into winer-stats from the amalgamation that
[`libsqlite3-sys`](https://crates.io/crates/libsqlite3-sys) 0.41.0 bundles, through
[`rusqlite`](https://crates.io/crates/rusqlite) 0.44.0. SQLite is in the public domain
(<https://sqlite.org/copyright.html>); `rusqlite` and `libsqlite3-sys` are MIT licensed
(Copyright (c) 2014 The rusqlite developers), as `../THIRD_PARTY_NOTICES.md` quotes in full.

## Rust crates

The crates winer-stats is built from are listed with their versions in `Cargo.lock`, each under its
own licence, their source on crates.io at those versions. By licence (2026-12-15):

- MIT: `axum`, `axum-core`, `bytes`, `generic-array`, `http-body`, `http-body-util`, `hyper`,
  `hyper-util`, `libsqlite3-sys`, `mio`, `rusqlite`, `sharded-slab`, `slab`, `tokio`, `tokio-macros`,
  `tower`, `tower-layer`, `tower-service`, `tracing`, `tracing-attributes`, `tracing-core`,
  `tracing-subscriber`, `winnow`, `zmij`.
- MIT OR Apache-2.0 (or Apache-2.0 OR MIT): `argon2`, `blake2`, `password-hash`, `base64ct`,
  `toml` and its parts, `serde`, `serde_json`, `serde_urlencoded`, `http`, `httparse`, `httpdate`,
  `digest`, `getrandom`, `libc`, `rand_core` and the rest of the build's support crates.
- Apache-2.0 AND ISC: `ring` (HMAC, SHA-256, randomness). ISC: `untrusted`.
- Others: `subtle` (BSD-3-Clause), `matchit` (MIT AND BSD-3-Clause), `ryu` (Apache-2.0 OR BSL-1.0),
  `memchr` (Unlicense OR MIT), `sync_wrapper` (Apache-2.0), `unicode-ident`
  ((MIT OR Apache-2.0) AND Unicode-3.0).
