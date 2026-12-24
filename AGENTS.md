# Repository Guidelines

## Purpose and Structure

EntailKit is a Rust logic engine whose goal is fourth-order entailment
that subsumes Datalog and Prolog. The [README](README.md) states the
current state and defines the project's terms.

Rust packages live in `crates/`. The `entailkit` package is the library.
Repository checks live in `tools/` with their tests. The root holds the
workspace manifest, the lint table, the toolchain file and the Census
records.

## Build and Run Checks

Run commands from the repository root.

- `make precommit` runs the commit hook's checks: staged prose, workspace
  policy, formatting, dependency sources and Census with production Clippy.
- `make check` adds all-target Clippy and the WebAssembly compile check.
- `make test` runs the release tests with warnings as errors.

While developing, run the narrowest test that proves the change, such as
`cargo test --locked -p entailkit <name>`. Commit through the hook.

## Coding Conventions

- Keep the dependency profile low. A package gains a dependency only when
  the pull request explains the need and the alternatives. State each
  version once in `[workspace.dependencies]`.
- Every library compiles for `wasm32-unknown-unknown`. Keep operating
  system access out of library code.
- The workspace forbids unsafe code. Every package inherits the workspace
  lint table. Suppress a lint with `#[expect(lint, reason = "...")]` on
  the smallest item.
- Keep items private unless another package needs them. Return typed
  errors. Do not print from library code.
- Test behaviors, boundaries and failure paths. Do not mirror the
  implementation.

## Commits and Pull Requests

Use short, descriptive commit subjects like `add the term arena`. In each
pull request, identify the affected behavior, explain any new dependency
or Census record change, and list the checks run. Keep issue links in the
pull request and out of committed files.

## Copyright and Licensing

First-party material is © 2026 Blackcat Informatics® Inc. Use
`MIT OR Apache-2.0 OR MulanPSL-2.0` for code and `CC-BY-4.0` for
documentation. Preserve third-party notices and license terms.
