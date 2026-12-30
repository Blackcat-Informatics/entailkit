<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit relations

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Most programs use the
[`entailkit`](https://crates.io/crates/entailkit) library, which reaches
this crate through its evaluator.

It provides the rows an evaluator derives and reads. A run holds sorted,
distinct rows of any arity as dense ids, with one column for each
position of a row and one column of annotations. A column is stored in
blocks of at most 4096 values, each block at the narrowest width that
holds its greatest value: one, two, four or eight bytes a value. Counts
and positions are 64-bit, and the stored form is the same on every
target. The runs of one relation are kept by size and merged in one pass,
and a search finds the rows of a run that begin with a key.

No public name, signature or documented contract states a column, a
block or a width. The layout is a measured candidate: the [storage comparison](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/execution/physical-engine.md#storage-comparison)
of the architecture book has not promoted it over rows of full-width
ids, and the choice of store stays open.

The step of a join extends every way the earlier literals of a rule body
hold by the rows a pattern reads, for all of those ways at once. It
counts its result, reports the work and then writes columns of exactly
that size. Candidate rows are sorted by a radix sort that skips the bytes
all candidates share, and the candidates a relation does not hold become
its next run.

A relation of terms holds rows under the digests of their terms and reads
them in the order of those digests. That order follows the content of the
rows and never the order in which a theory was declared. A batch states
additions and withdrawals of rows as signed weights. The weights of one
row add up, so an addition and a withdrawal cancel. Applied to the support
counts of a relation, a batch names the rows that appeared and the rows
that vanished, and a batch that withdraws more than is held changes
nothing.

The crate knows no rule and derives nothing. An operator over runs takes
the account of its caller. A pass spends one step per line of 64 bytes
brought in. A join also reserves one step per entry of its fixed lists
before taking them. This covers the runs and pattern, the first positions
of the variables, the searches and the result column lists. Even a join
with no run pays for the lists it opens. The solutions a body starts from
pay for their width in the same way. A reader of finished solutions pays
for its width at its first read, and one that is never read pays nothing.
Each row found or tested counts
as a join. These counts agree on every target. An operator also holds the
memory of each list before the list grows, and returns a value whose memory
is held. The caller gives that back when it drops the value. An operator
that is refused changes no value of the caller, so a merge that is
interrupted leaves its runs as they were.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. Beside
the EntailKit workspace it takes only first-party foundation packages of
`thin-rust`, from crates.io. Its public errors report their codes and
fields through `StructuredError`.

Read the [architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
