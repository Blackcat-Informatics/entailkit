<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit terms

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Most programs use the
[`entailkit`](https://crates.io/crates/entailkit) library, which exports
this crate's items.

It provides a content store of simply typed terms. A term is checked against
its type when it enters the store, a bound variable is a position and not a
name, and every type is of the fourth order or below. Two terms that differ
only in the names of their bound variables are one term with one digest. The
store states its size and the memory it requests, and the most that a further
part can add, so a caller can hold both before it adds the part. The crate
reads no graph and applies no vocabulary policy.

The crate is `no_std`, depends on no package outside the EntailKit
workspace and compiles for `wasm32-unknown-unknown`.

Read the [architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
