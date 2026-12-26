# Repository Guidelines

## Purpose and Structure

EntailKit is a Rust logic engine whose goal is fourth-order entailment
that subsumes Datalog and Prolog. The [README](README.md) states the
current state and defines the project's terms.

Read the [project goals](GOALS.md) before planning any change. They bind
every decision in this repository. `.goals` is a symbolic link to that
document.

Rust packages live in `crates/`. The `entailkit` package is the library
and `entailkit-cli` builds the `entailkit` command.
Repository checks live in `tools/` with their tests. The root holds the
workspace manifest, the lint table, the toolchain file and the Census
records. The intended design lives in `architecture/`, and the artwork
and its guide live in `docs/`. The npm and Python packages that register
the names live in `bindings/`, and `docs/releases.md` governs releases.
Measurements live in `measurements/`. Each is a package outside the
workspace, named for the question it answers, and no gate builds it.

## Architecture

Read the [architecture book](architecture/README.md) before planning
engine work. Its packages and interfaces are proposals. Read the
[architecture](architecture/architecture.md), the
[glossary](architecture/glossary.md) and the
[dependency graph](architecture/dependency-graph.md) first, and then the
contract and calculus documents for the component being changed.

- **Packages** – Take a new package's name, goal, exclusion and internal
  dependencies from the dependency graph and
  [packages.json](architecture/packages.json). Prefix short names with
  `entailkit-`. Change the graph in the same pull request as any
  dependency it does not allow.
- **No placeholders** – Do not create an empty package or a placeholder
  solver. Add a package with its first real caller, following the
  [delivery sequence](architecture/migration/delivery-sequence.md).
- **Performance** – Read the
  [optimization strategy](architecture/execution/optimization-strategy.md)
  before performance work. Design a procedure's certificate before its
  search, and judge a change by search, logging, certificate bytes and
  checking together.
- **Checking** – Keep proof checking independent of search. A check never
  calls the solver that produced its input. A decisive result is checked
  on the CPU from the admitted inputs.
- **Honest results** – A failed search does not decide a negation. Label
  partial, provisional and heuristic results. Advertise a capability as
  executable only after a real caller and a checker qualify it.
- **Capabilities** – A library opens no path, fetches no dependency,
  starts no process and performs no live action by ambient permission.
  The host grants source, clock, spill, entropy, transport and
  transaction capabilities explicitly.
- **Representation** – RDF 1.2 is the reference inspectable
  representation. Native typed input has the same semantics without a
  graph round trip. No package takes a PurRDF, Isotrip or GMEOW crate;
  [the border](architecture/representation/rdf12.md#the-border) governs.
- **Ownership** – Keep general SPARQL evaluation and RDF services in
  PurRDF, file codecs in Isotrip, and vocabulary and product policy in
  GMEOW. The [ownership table](architecture/architecture.md#ownership)
  governs.
- **Tests** – Follow
  [routine verification](architecture/qualification/internal-testing.md).
  Keep routine tests hermetic, bounded and independent of external
  solvers. For a decision procedure, include a counterexample that defeats
  the simplest incorrect implementation, and reject a corrupted
  certificate.
- **Documents** – When a design decision changes, rewrite the owning
  architecture document. List a new document in `tools/book.py` so the
  documentation site includes it. Keep delivery state and tracker references out
  of capability documents.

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
  the pull request states the need, the alternatives and the cost of
  writing the function here. State each version once in
  `[workspace.dependencies]`.
- Every library compiles for `wasm32-unknown-unknown`. Keep operating
  system access out of library code. Native 64-bit hosts set the design
  point for performance and capacity.
- Unsafe code is confined to audited primitive packages under the
  [audited primitive contract](architecture/execution/audited-primitives.md).
  No such package exists yet, so the workspace forbids unsafe code. Every
  package inherits the workspace lint table. Suppress a lint with
  `#[expect(lint, reason = "...")]` on the smallest item.
- Use stable Rust and add no `#![feature]` attribute. Where a later
  language feature would replace code, keep that code in one module.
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
