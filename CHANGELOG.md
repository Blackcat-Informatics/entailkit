<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Changelog

## 0.1.1

- The `entailkit` library admits a native typed theory of signed rules and
  scoped claims. `Engine::prepare` returns an immutable prepared theory
  with a snapshot identity, or diagnostics that give the kind, source
  path, bound and cause of each fault reported. `Engine::admit` checks a request
  against a prepared theory and the host grant. A recursive rule set is
  an unsupported input, and no operation answers a question.
- The `entailkit-core`, `entailkit-terms`, `entailkit-contract` and
  `entailkit-ir` crates hold the layers of the library. A release
  publishes them with the library at one version.
- The `entailkit` command reports its version and its usage. GitHub
  releases carry it for Linux, macOS and WASI.
- Each release has an SPDX bill of materials, and GitHub attestations of
  build provenance and of the bill of materials for every file.
- The documentation and the architecture book are published at
  <https://blackcat-informatics.github.io/entailkit/>.

## 0.1.0

- The Cargo workspace contains the `entailkit` library package with no
  engine behavior. It compiles for the native target and for
  `wasm32-unknown-unknown`.
- The [build and gate targets](README.md#build-and-run-the-gates) check
  formatting, lints, dependency sources, duplicate code and tests.
- The [brand guide](docs/BRAND.md) describes the logo and the sharing card.
- The [architecture book](architecture/README.md) specifies the intended
  design, and the README summarizes it.
- The `entailkit` crate, npm package and Python package register the
  names. The [release guide](docs/releases.md) describes the workflow.
- The [project goals](GOALS.md) state what every decision serves.
