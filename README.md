<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

<p align="center">
  <a href="./docs/social-preview.png">
    <img src="./docs/entailkit-logo.svg" alt="EntailKit sharing card — a black cat holds an arrow from a card of premises to a card with a check mark" width="128" height="128">
  </a>
</p>

<h1 align="center">EntailKit</h1>

EntailKit is a Rust logic engine. Its goal is fourth-order entailment
that subsumes Datalog and Prolog, using current evaluation and
optimization techniques.

**EntailKit is in early development.** The repository contains the Cargo
workspace, its gates and one library package, `entailkit`, which exports
no items. No evaluation, parsing or query behavior exists.

## Design constraints

- **Rust first.** The engine is a Rust library. Other hosts call the same
  Rust code.
- **Few dependencies.** The `entailkit` package has no dependencies.
  Describe the need and the alternatives when proposing one.
- **WebAssembly.** Every library compiles for `wasm32-unknown-unknown`.
- **No unsafe code.** The workspace lint table forbids it.

## Build and run the gates

Install `rustup`, GNU Make and Python 3.11 or later. The
[toolchain file](rust-toolchain.toml) selects the nightly compiler, its
components and the WebAssembly target. Install the two pinned checks.

```sh
cargo install cargo-deny --locked --version '=0.20.2'
cargo install cargo-raf-census --locked --version '=0.10.1'
```

Install the tracked commit hook once per clone.

```sh
git config core.hooksPath .githooks
```

| Command | What it does |
| --- | --- |
| `make build` | Builds the release libraries |
| `make precommit` | Checks staged prose, workspace policy, formatting, dependency sources and Census with production Clippy |
| `make check` | Adds all-target Clippy and the WebAssembly compile check |
| `make test` | Runs the release tests with warnings as errors |
| `make portable` | Runs the checks that need no staged files or local prose tools |

The hook runs `make precommit`. Its document check needs the `prose-check`
and `text-check` commands. Hosted CI runs `make portable test` in the
[`check` job](.github/workflows/rust.yml). The job caches the two
pinned checks and compiles them only when their versions change.

The [workspace policy](tools/check.py) requires every package to inherit
the workspace lint table and every Rust source file to stay under
5000 lines.

### Duplicate code

`make census` runs Census detector tests, captures production Clippy
evidence and checks the workspace against the
[helper ledger](helpers-ledger.ttl). Each module path must stay inside
its package. The [debt record](census-debt.ttl) lists accepted duplicate
function bodies and forwarding wrappers. It is empty. New duplicates fail
the check. After removing recorded duplicates, run `make census-shrink`
and review the removed rows.

## Glossary

| Term | Meaning |
| --- | --- |
| Census | The `cargo-raf-census` tool, which finds structurally duplicate Rust code and binds a Clippy run to the checked sources |
| Datalog | A declarative logic language of facts and rules without function symbols. Evaluation of a program terminates |
| Entailment | The relation between a set of statements and each statement that follows from it |
| Fourth-order logic | A logic that quantifies over individuals and over relations up to three levels above them. Each order adds quantification over relations of the order below |
| Prolog | A logic programming language of facts and rules over terms with function symbols, answered by resolution with backtracking |

## Contribute

Read the [contribution guide](CONTRIBUTING.md), the
[code of conduct](CODE_OF_CONDUCT.md) and the
[security policy](SECURITY.md). The [changelog](CHANGELOG.md) lists
changes and the [citation record](CITATION.cff) says how to cite the
project.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0` and documentation uses
`CC-BY-4.0`. See the [licensing guide](LICENSING.md) and
[provenance](PROVENANCE.md).
