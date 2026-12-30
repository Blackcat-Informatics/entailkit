<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit chase

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Use it through
`Engine::investigate` of the [`entailkit`](https://crates.io/crates/entailkit)
library, which checks the certificate and the closure that this crate
proposes.

`certify` searches for a certificate that a chase of the rules of a theory
ends. `chase` runs the restricted chase under one. A pass closes the rows
under the rules with no existential variable, tests every trigger against
the closed rows and fires the active ones together. The result does not
depend on the order of the rules, the claims or the triggers.

The limits are part of the contract:

- Five criteria are implemented: weak acyclicity, joint acyclicity and
  restricted joint acyclicity, over positions refined by constants,
  super-weak acyclicity, over the atoms of the rules, and model-summarizing
  acyclicity, over the rows that the rules give. They are
  tried in this order, and the certificate names the first that covers the
  rules. A theory that none covers is refused before the first pass, and the
  refusal does not state that a chase diverges.
- A chase that stops proposes nothing. Its `State`, which the caller keeps,
  changes only in whole steps, and a later call over the same theory and
  scopes continues from it and ends with the proposal of an uninterrupted
  chase. A state is not maintained when the scopes change. `State::memory`
  states the bytes it requests, which the meter of the caller holds.
- A certification that stops keeps nothing, and a later call starts it
  again.
- A certificate argues from the rules alone. It names the snapshot and the
  selected scopes of its chase, and the checker refuses it for others.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. Beside
the EntailKit workspace it takes only first-party foundation packages of
`thin-rust`, from crates.io. Its public errors report their codes and
fields through `StructuredError`.

Read the [chase](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/calculi/datalog-and-chase.md)
in the architecture book for the design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
