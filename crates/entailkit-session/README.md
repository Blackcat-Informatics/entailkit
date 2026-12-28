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

The ledger keeps its steps by what they paid for. A budget is the account
that several attempts share. It grants a lease before an attempt runs, so
two attempts never hold the same step, and it takes back what a settled
lease did not spend. The budget holds one step back to state a refused
lease, and each lease holds one back to state how its attempt ended.

The crate holds no state outside the values a caller owns. It runs no
search and no check, and it opens no file, clock or thread.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. Beside
the EntailKit workspace it takes only first-party foundation packages of
`thin-rust`, from crates.io.

Read the [architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
