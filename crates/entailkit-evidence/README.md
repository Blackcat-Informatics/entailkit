<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit evidence and result vocabulary

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Most programs use the
[`entailkit`](https://crates.io/crates/entailkit) library, which exports
this crate's items.

It provides the values a search proposes and a checker reads. A
derivation lists steps in topological order: a step names a claim, or a
rule with its substitution and one earlier step for each body literal. A
step states no conclusion, so a checker reconstructs it. An explanation
is a derivation with the identity of the claim or the rule of each step
and with levels, which propose that no derivation of its conclusion is
lower. An interpretation
lists the rows of some signed relations and proposes that a question does
not follow. A termination certificate argues, in the form of one
criterion, that a chase of the rules of a theory ends. A chase lists every row of
such a run with its pass, the witnesses it created and the steps that
conclude the rows. A strategy lists the choices that show the truth value of
a sentence in a finite structure. Every field is public and the crate checks nothing: holding a
piece of evidence proves nothing.

The crate also names the first obligation a checker finds unmet, the
reasons an operation stops, the meter an operation reserves its steps on
and holds its other quantities in, the size of each piece of evidence,
and the values of the independent fields of a result: information,
evaluation, completeness and preservation. It runs no search and no check.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. Beside
the EntailKit workspace it takes only first-party foundation packages of
`thin-rust`, from crates.io. Its public errors report their codes and
fields through `StructuredError`.

Read the [architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
