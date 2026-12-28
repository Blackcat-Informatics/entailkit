<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit core

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Most programs use the
[`entailkit`](https://crates.io/crates/entailkit) library, which exports
this crate's items.

It provides handles that carry the generation of their arena, diagnostics
with a kind, a source path, a bound and a typed cause, content digests,
deterministic framing for structural keys, whose digest needs no copy of
the key, and source references. It names
the quantities that ceilings bound, and an `Account` is what an operation
reserves steps on and holds quantities in before it takes them. It holds no
solver state and uses no host service.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. It
takes only first-party foundation packages of `thin-rust`, from
crates.io. Its public errors report their codes and fields through
`StructuredError`. It uses `thin-rust-sha2` without default features for
SHA-256. The build target determines which instructions are available.
Content digests have the same bytes and lowercase hexadecimal form on
every target.

Read the [architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
