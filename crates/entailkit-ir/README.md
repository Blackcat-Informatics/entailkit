<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit typed theory representation

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Most programs use the
[`entailkit`](https://crates.io/crates/entailkit) library, which exports
this crate's items.

It provides the native source of a theory and the check that admits it. A
draft records sorts, symbols, signed rules, scoped claims and queries.
Compiling a draft under a contract and resource ceilings returns an
immutable prepared theory with an occurrence table and a snapshot identity,
or the diagnostics of its faults, each with the path of the part at fault.
The ceilings bound the size of the draft, the steps of admission and the
term occurrences recorded, and each is checked before the work it bounds.
The caller's account holds the size of each name, type and term and the
memory of each list before it is stored, and a refusal of that account is reported apart from a fault.
The size of a draft counts its declarations, the entries of the lists they
hold and the bytes of its names. A diagnostic takes steps, and nothing is
lowered or reported after the step ceiling is passed. A rule set can read
its own conclusions. The crate plans no execution.

The module `finite` admits a finite structure with closed first-order
sentences. The structure borrows its input, and each part keeps its
position there. A diagnostic names each fault by the same positions.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. Beside
the EntailKit workspace it takes only first-party foundation packages of
`thin-rust`, from crates.io. Its public errors report their codes and
fields through `StructuredError`.

Read the [architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
