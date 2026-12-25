<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit Datalog

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Most programs use the
[`entailkit`](https://crates.io/crates/entailkit) library, which calls
this crate to search for evidence.

`evaluate` reads the rules one question depends on and the asserted
claims of the selected scopes, and derives every literal of those
relations that follows. A relation read with a sign is one predicate, so
signed rules are positive Datalog of any arity, and a rule set that reads
its own conclusions is evaluated to its least model. The function
proposes a derivation for each sign the question follows with, and one
interpretation for the signs it does not follow with. It decides nothing:
the caller reports only what the proof checker accepts.

The derived facts live in a `Materialization` that the caller keeps.

- **Resumption** – The state changes only in whole steps whose work is
  reserved before they are applied. An evaluation that stops at a step
  ceiling or on cancellation leaves a state that a later call continues,
  and the later call ends with the facts and the proposals of an
  uninterrupted one.
- **Maintenance** – An asserted claim is in force while its scope is
  selected. A call under another selection withdraws the claims of each
  scope that left and adds those of each scope that joined, as signed
  batches over support counts. A fact stays only while its justification
  does, so a cycle of facts that rest on each other does not survive the
  loss of its only stated support. The facts then equal those of an
  evaluation from nothing.

The evaluator is a plain one. It works by stratum and reads only the
newest facts in each round, one row at a time, with nested-loop joins. It
is the baseline that other evaluators are measured against. Rules and
claims are read in the order of their identities and rows in the order of
the digests of their terms, so the proposals do not depend on the order
in which a theory was declared.

The crate checks no proof, and it covers no negation as failure, no
aggregate and no existential rule.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. Beside
the EntailKit workspace it takes only first-party foundation packages of
`thin-rust`, from crates.io. Its public errors report their codes and
fields through `StructuredError`.

Read the [architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
