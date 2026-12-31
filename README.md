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
optimization techniques. The design makes a bounded investigation useful
when no final proof is available. It returns checked consequences,
competing interpretations, the gap between two states and the next
permitted action, with the evidence needed to challenge each result.

**EntailKit is in early development.** The `entailkit` library admits a
native typed theory of signed rules and scoped claims, and admits a
request against it. It checks sorts, arities, variable binding, the order
of each type in use and the semantic selection. A rule head is one atom, a
conjunction of atoms or a conjunction with existential variables. A rule
set can read its own conclusions. Each admitted theory has a snapshot
identity that does not depend on the order of declaration.

The library answers a question about one atom over constants.
`Engine::investigate` reports whether the scopes that a request reads
support the atom, oppose it, do both or do neither. The report carries a
proof, a counterproof or a countermodel that an independent checker has
accepted. Rules are evaluated to their least model over relations of any
number of operands. An attempt that reaches its step ceiling or is
cancelled reports the stop and decides nothing. `Engine::resume`
continues it from the continuation its report carries and ends as an
attempt that was never interrupted. A resumed request that selects other
scopes withdraws the claims of the scopes that left, and every fact that
rested only on them goes. `Engine::explain` answers with a derivation of
least height, and the checker establishes that none is lower. An
`Investigation` runs several attempts and
branches on one question under one step ceiling and states what each spent
and what remains. `Engine::verify` checks evidence that a caller
presents. A question that depends on an atom with an applied operand, or
on a rule whose body does not bind every universal variable of the rule,
is reported as unsupported. A report carries the content identity of each
piece of evidence it holds, and an answer does not depend on the order in
which a theory is declared.

A theory with an existential rule is answered by a restricted chase of the
whole theory. The chase runs only when a checked certificate shows that it
ends, under one of five criteria, and other theories are refused before the first
pass. The checker accepts the whole closure or none of it, and only an
accepted closure says that an atom does not follow. A stopped chase is
resumed from its last whole step over the scopes it began with. No
explanation of least height covers a chase. The
[restricted chase](architecture/calculi/datalog-and-chase.md#the-restricted-chase)
states the schedule, the binding of the evidence to its theory, scopes and
question, and the bounds.

The `entailkit-rdf` package reads a borrowed RDF 1.2 graph into the same
typed theory. The caller binds each predicate to a relation and names the
predicates that reify and that annotate a scope. A triple term that is
reified and not asserted stays unasserted, and a predicate with no binding
or with two bindings is rejected with the position of its triple. A theory
read from a graph and the same theory stated natively have one snapshot
identity and answer alike. No parser and no query language exist.

`Engine::materialize` returns the RDF projection of the checked closure
of an RDF 1.2 graph under simple entailment, RDF, RDFS, D, OWL RL or the six rules
`rdfs2`, `rdfs3`, `rdfs5`, `rdfs7`, `rdfs9` and `rdfs11`. The checker
accepts a closure before it is returned, and the report states the count of
each rule and the
[boundary](architecture/calculi/datalog-and-chase.md#entailment-regimes)
of the closure. A stopped run exposes its [partial facts](architecture/calculi/datalog-and-chase.md#partial-results), and
`Engine::resume_materialization` continues it. The four rules of RDF and RDFS that conclude about a new
blank node run through the restricted chase. D checks the values of
literal objects against a [finite datatype map](architecture/calculi/datalog-and-chase.md#datatype-materialization).
It preserves the original terms and records one representative for each
value. [OWL RL](architecture/calculi/datalog-and-chase.md#owl-rl-materialization)
can report a checked clash in place of a graph. A caller can omit
built-in consequences from the output. OWL Direct remains outside these
profiles.

`Engine::materialize_rif` closes a graph under rules that the caller states
as typed input, within the definite rules of
[RIF Core](architecture/calculi/datalog-and-chase.md#rif-core-rules) over
frames. The report counts the conclusions of each rule, and
`Engine::resume_rif` continues a stopped run. No RIF document is read. OWL
Direct is not provided.

`Engine::evaluate_sentences` returns the truth value of closed first-order
sentences in a [finite structure](architecture/calculi/classical-and-higher-order.md#sentences-in-a-finite-structure)
that the caller supplies, with checked evidence. A false sentence comes
with the formula and the elements that make it false. A value in one
structure does not show that a sentence follows from a theory.

The [architecture book](architecture/README.md) specifies the intended
design. Its packages and interfaces are proposals, except the `core`,
`terms`, `contract`, `ir`, `evidence`, `kernel`, `session`, `relations`,
`datalog`, `chase`, `rdf`, `theories` and `entailment` packages that the library is built
from, and the [`shex`](crates/entailkit-shex/README.md) package, which is not published.

Read the documentation and the whole architecture book at
<https://blackcat-informatics.github.io/entailkit/>.

## Design constraints

The [project goals](GOALS.md) govern every decision. These constraints
follow from them.

- **Rust first.** The engine is a Rust library. Other hosts call the same
  Rust code.
- **Few dependencies.** The `entailkit` library takes no third-party
  package. Beside this workspace it may take first-party foundation
  packages of `thin-rust`, from crates.io, and the build admits each one
  by name. A package gains a dependency only when the pull request states
  the need, the alternatives and the cost of writing the function here.
- **Every target.** Every library compiles for `wasm32-unknown-unknown`
  and returns the same results there as on a native host. Native 64-bit
  hosts set the design point for performance and capacity.
- **Confined unsafe code.** Only an audited primitive package may contain
  unsafe code. None exists yet, so the workspace lint table forbids it.
- **Checked results.** Proof checking is independent of search. A
  separate checker confirms a decisive result on the CPU.
- **Explicit capabilities.** A library opens no file, fetches no
  dependency and starts no process unless the host grants the capability.

## Architecture

The [architecture book](architecture/README.md) describes the intended
engine. Start with these documents.

| Question | Start here |
| --- | --- |
| Which techniques work across logics at the same budget? | [Research programme](architecture/research/research-programme.md) |
| What does a complete investigation do? | [Architecture](architecture/architecture.md) |
| Which packages are planned, and which may depend on which? | [Dependency graph](architecture/dependency-graph.md) and [packages.json](architecture/packages.json) |
| What does a caller ask for and receive? | [Investigation API](architecture/contracts/investigation-api.md) and [results and alternatives](architecture/contracts/results-and-alternatives.md) |
| What bounds an investigation? | [Resource, epistemic and value envelopes](architecture/contracts/envelopes.md) |
| How is a result trusted? | [Proof and evidence](architecture/contracts/proof-and-evidence.md) |
| Which logics are planned or limited? | [Logic catalog](architecture/contracts/logic-catalog.json) and the calculi listed in the [index](architecture/README.md#calculi) |
| What does the Rust interface look like? | [Rust library contract](architecture/interfaces/rust.md) |
| How is it made fast? | [Optimization strategy](architecture/execution/optimization-strategy.md) and [audited primitives](architecture/execution/audited-primitives.md) |
| In what order is it built? | [Delivery sequence](architecture/migration/delivery-sequence.md) |
| How is it tested and certified? | [Routine verification](architecture/qualification/internal-testing.md) and [acceptance scenarios](architecture/qualification/acceptance-scenarios.md) |

### An investigation

An investigation admits a fixed snapshot of sources with a query, an
interpretation and a permission set. It elaborates RDF 1.2 or native
typed input into one shared term graph and keeps every occurrence and its
provenance. It checks the requested semantics against three independent
envelopes for resources, admissible evidence and values, and then plans
and executes under shared accounting. Decisive results are checked again
by a separate kernel. The answer is compact, and the caller can retrieve
witnesses, alternatives and next actions progressively.

### Planned packages

The [dependency graph](architecture/dependency-graph.md) proposes
41 packages under `crates/` and the allowed direction of each dependency.
They fall into these groups.

| Group | Packages |
| --- | --- |
| Foundation | `core`, `terms`, `contract`, `ir`, `evidence`, `kernel`, `session` |
| Solving | `relations`, `primitives`, `unify`, `sat`, `constraints`, `theories`, `rewrite` |
| Rules and proof search | `datalog`, `chase`, `resolution`, `prolog`, `higher-order` |
| Nonclassical reasoning | `truth`, `modal`, `nonmonotonic`, `argumentation`, `structural`, `probability`, `inference` |
| Domains | `action`, `correspondence`, `language`, `math`, `cognition` |
| Investigation | `planner`, `investigation` and the public `entailkit` library |
| RDF | `rdf`, `entailment`, `sparql`, `shacl`, `shex` |
| Scale | `distributed`, `accelerate` |

Each short name takes the `entailkit-` prefix except the public
`entailkit` library.

### Ownership

EntailKit takes over the Datalog, entailment, rule and validation
evaluators of PurRDF and the reasoning runtime of GMEOW. The
[architecture](architecture/architecture.md#ownership) states what each
project owns.

| Project | Owns |
| --- | --- |
| EntailKit | Logical compilation, calculi, inference, validation evaluation, proof checking, correspondence and investigation |
| PurRDF | RDF services, term and datatype primitives, storage, and general SPARQL parsing and evaluation |
| Isotrip | I/O, codecs, physical formats, conversion and interchange |
| GMEOW | Vocabulary, authored theories, product policy and packaging |

EntailKit takes no crate of the other three projects. Each calls it across
[the border](architecture/representation/rdf12.md#the-border).

### Limits

Fourth-order logic under standard semantics has no complete effective
proof procedure. Standard and Henkin semantics are separate planned
interpretations. A failed search does not
decide a negation. The [design limits](architecture/architecture.md#design-limits)
list the others.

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
| `make precommit` | Checks staged prose, workspace policy, release identity, formatting, dependency sources and Census with production Clippy |
| `make check` | Adds all-target Clippy and the WebAssembly compile check |
| `make test` | Runs the release tests with warnings as errors |
| `make portable` | Runs the checks that need no staged files or local prose tools |
| `make book` | Builds the documentation site into `site/book` with mdBook 0.5.3 |

The hook runs `make precommit`. Its document check needs the `prose-check`
and `text-check` commands. Hosted CI runs `make portable test` in the
[`check` job](.github/workflows/rust.yml). The job caches the two
pinned checks and compiles them only when their versions change.

The [site builder](tools/book.py) assembles the site from the tracked
documents. It fails on a document it does not list and on a link that
resolves to nothing. The [Docs workflow](.github/workflows/docs.yml)
deploys the site from `main`.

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

### Measurements

A measurement is a package under `measurements/`, outside the workspace
and named for the question it answers. No gate, hook or routine test
builds one. Its README fixes the comparison before anything is measured
and gives the command that runs it. A result that settles a design is
recorded in the document that owns the design.

## Packages

The `entailkit` names on crates.io, npm and PyPI belong to this project.
The `entailkit` crate is the library. It is published together with the
`entailkit-core`, `entailkit-terms`, `entailkit-contract`,
`entailkit-ir`, `entailkit-evidence`, `entailkit-kernel`,
`entailkit-session`, `entailkit-relations`, `entailkit-datalog`,
`entailkit-chase`, `entailkit-rdf`, `entailkit-theories` and `entailkit-entailment` crates it
depends on, at one version.
Beside this workspace they take only first-party foundation packages of
`thin-rust`, from crates.io.
The npm and Python packages in `bindings/` register the names and have no
engine behavior. The `entailkit` command in `crates/entailkit-cli` reports
its version and its usage. GitHub releases carry it for Linux, macOS and
WASI with a bill of materials and attestations. The
[release guide](docs/releases.md) says how a release is rehearsed,
published and verified.

## Glossary

| Term | Meaning |
| --- | --- |
| Census | The `cargo-raf-census` tool, which finds structurally duplicate Rust code and binds a Clippy run to the checked sources |
| Datalog | A declarative logic language of facts and rules without function symbols. Evaluation of a program terminates |
| Entailment | The relation between a set of statements and each statement that follows from it |
| Fourth-order logic | A logic that quantifies over individuals and over relations up to three levels above them. Each order adds quantification over relations of the order below |
| Prolog | A logic programming language of facts and rules over terms with function symbols, answered by resolution with backtracking |

The [architecture glossary](architecture/glossary.md) defines the terms
of the design, such as envelope, judgment, kernel, occurrence and
snapshot.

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
