<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit attempt accounting

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Most programs use the
[`entailkit`](https://crates.io/crates/entailkit) library, which exports
this crate's items.

It provides the account of one attempt. A ledger holds the step ceiling
of a request and the steps taken so far. Evaluation and checking reserve
their steps on it before they take them, and a reservation that would pass
the ceiling is refused and consumes nothing. A host stops an attempt
through a cancellation flag it may share and set from anywhere. The ledger
reads the flag before every reservation, so a cancelled attempt takes no
step after the one in progress.

The crate holds no state outside the values a caller owns. It runs no
search and no check, and it opens no file, clock or thread.

The crate is `no_std`, depends on no package outside the EntailKit
workspace and compiles for `wasm32-unknown-unknown`.

Read the [architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
