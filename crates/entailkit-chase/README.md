<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit chase

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Use it through
`Engine::investigate` of the [`entailkit`](https://crates.io/crates/entailkit)
library, which checks the certificate that this crate proposes.

It searches for a certificate that a chase of the rules of a theory ends. One
criterion is implemented: weak acyclicity over positions refined by
constants. A theory that it does not certify is refused, and the refusal does
not state that a chase diverges.

The crate is `no_std`, depends on no package outside the EntailKit
workspace and compiles for `wasm32-unknown-unknown`.

Read the [chase](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/calculi/datalog-and-chase.md)
in the architecture book for the design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
