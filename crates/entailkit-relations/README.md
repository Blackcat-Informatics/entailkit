<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit relations

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Most programs use the
[`entailkit`](https://crates.io/crates/entailkit) library, which reaches
this crate through its evaluator.

It provides the rows an evaluator derives and reads. A relation holds
rows of any arity with one annotation each, and reads them in the order
of the digests of their terms. That order follows the content of the rows
and never the order in which a theory was declared. `bind` is the step of
a join: it reads one row through a pattern of constants and variables and
extends a binding. A batch states additions and withdrawals of rows as
signed weights. The weights of one row add up, so an addition and a
withdrawal cancel. Applied to the support counts of a relation, a batch
names the rows that appeared and the rows that vanished, and a batch that
withdraws more than is held changes nothing.

The storage is a plain ordered map with one row for each entry. It is the
baseline that later storage is measured against.

The crate knows no rule and derives nothing. It charges no meter: a
caller that accounts for its work reserves before each row it reads.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. Beside
the EntailKit workspace it takes only first-party foundation packages of
`thin-rust`, from crates.io. Its public errors report their codes and
fields through `StructuredError`.

Read the [architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
