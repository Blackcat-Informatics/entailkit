<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Changelog

## 0.1.1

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
