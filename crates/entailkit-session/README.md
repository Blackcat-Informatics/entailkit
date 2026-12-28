<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit attempt accounting

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Most programs use the
[`entailkit`](https://crates.io/crates/entailkit) library, which exports
this crate's items.

It provides the account of one attempt. A ledger holds the step ceiling
of a request, the steps taken so far, and a ceiling, a level and a peak for
each other quantity. Evaluation and checking reserve their steps on it and
hold the other quantities in it before they take them. A reservation that
would pass a ceiling is refused and consumes nothing. A host stops an
attempt through a cancellation flag it may share and set from anywhere. The
ledger holds the memory that states how an attempt ended from its start. It
reads the flag before every reservation, so a cancelled attempt takes
no step after the one in progress.

The ledger keeps its steps by what they paid for. A budget is the account
that several attempts share. It grants a lease before an attempt runs, so
two attempts never hold the same step, and it takes back what a settled
lease did not spend. The leases share the ceilings on joins and on memory.
A value that outlives its lease states its memory on the budget for as long
as it exists, so a balance gives the memory held now and the most held at
one time. The budget holds one step and the memory for a stop back to state
a refused lease, and each lease holds the same back to state how its attempt
ended.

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
