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

- One criterion is implemented: weak acyclicity over positions refined by
  constants. A theory that it does not certify is refused before the first
  pass, and the refusal does not state that a chase diverges.
- A chase that stops returns nothing and has no continuation.
- A certificate reads the rules alone and is bound to no source.

The crate is `no_std`, depends on no package outside the EntailKit
workspace and compiles for `wasm32-unknown-unknown`.

Read the [chase](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/calculi/datalog-and-chase.md)
in the architecture book for the design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
