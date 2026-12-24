<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit

EntailKit is a Rust logic engine in early development. Its goal is
fourth-order entailment that subsumes Datalog and Prolog.

**This crate admits a theory and a request. It answers no question.**

An engine is bound to the grant its host sets. `Engine::prepare` checks a
native typed theory of signed rules and scoped claims under a semantic
selection and returns an immutable prepared theory with a snapshot identity.
`Engine::admit` checks a request against a prepared theory and the grant.
Each failure is a list of diagnostics with a kind, a source path, a bound
and a typed cause. A recursive rule set is an unsupported input.
`Engine::discover` lists every operation with its status and every semantic
alternative with its admission status and its evaluation status. No
alternative is evaluated.

The crate is `no_std`, depends on no package outside the EntailKit
workspace and compiles for `wasm32-unknown-unknown`.

Read the [project README](https://github.com/Blackcat-Informatics/entailkit#readme) for the current state and the
[architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
