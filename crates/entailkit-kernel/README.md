<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit evidence checker

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Most programs use the
[`entailkit`](https://crates.io/crates/entailkit) library, which exports
this crate's items.

It provides the independent check of evidence. The check reads a
prepared theory, a question, the scopes a request selects and one piece of
evidence. It returns a judgment, or the first obligation the evidence
fails. A judgment has no other constructor.

A derivation is checked in one pass over its steps: each conclusion is
reconstructed from the theory, a premise is an earlier step, and nothing is
looked up or searched. An interpretation is checked in one pass over the
tables, the claims and the rules: every row gives each operand of its
relation a constant of the type of that operand, every selected asserted
claim of a tabled relation is a row, and a rule with a tabled head has a
head row for every way its body holds. An
explanation is checked as a derivation and then for its least height, in
one pass over its levels, the claims and the ways a rule body holds in the
levels: that pass shows that no derivation of the question is lower.

A termination certificate is checked against the positions of every rule: by
comparing the ranks it states, by looking up the positions it says a witness
can reach, and by replaying the derivations with which it excludes a firing. A chase is checked with its certificate, its
witnesses, its steps and its rows, in one pass over each and over the ways
a rule body holds in the rows. It is the one form of evidence about a
theory with an existential rule.

A strategy for a closed first-order sentence in a finite structure is
checked against every part and every element that the other side can choose.
The check reads a choice where the strategy has to make one and compares
each atom it reaches with the structure.

The check of evidence about a theory covers atoms whose arguments are constants or rule variables. It
reserves every step, every row it compares and the memory of its tables on
the meter of its caller before it takes them. It sizes its tables from the
evidence and the theory it is given, and trusts no size that a search
states. A check that stops neither accepts nor refutes the evidence.

The crate links no evaluator, planner or host service, and it calls
nothing that produced the evidence it checks.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. Beside
the EntailKit workspace it takes only first-party foundation packages of
`thin-rust`, from crates.io. Its public errors report their codes and
fields through `StructuredError`.

Read the [architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
