<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Changelog

## Unreleased

- `entailkit-core`: a match on `Domain` needs a wildcard arm. The variants
  `Schema` and `Admission` are new.
- `entailkit-chase`: `certify` takes `&mut Refusals` before the meter.
- `entailkit`: a struct literal of `Report` needs the field `refusals`. It
  holds each termination criterion that refused the rules, with the rule it
  failed at. `Refusals` and `Criterion::ALL` are new.
- `entailkit-chase`: a termination analysis of many existential rules takes
  far fewer steps. The certificates are the same. The rule that a refusal of
  restricted joint acyclicity names can be another one on a cycle.
- `entailkit-evidence`: the evidence of a chase, a closure or a
  materialization is named without a second copy of its rows. The peak of a
  materialization is lower. `Chase::naming`, `Closure::naming` and
  `Evidence::naming` give the lower number of bytes, and
  `Chase::witness_naming` is new. Every identity keeps its value.
- `entailkit-entailment`: `Profile::D`, `Profile::OwlRl` and
  `Profile::OwlRlDomain` state what is known of the value of a literal once
  for each kind of value, in place of once for each literal. The two OWL RL
  profiles state each digit of a number once. The entailed triples and the
  refusals stay the same. A run over many literals takes less memory, the step
  counts differ, and the count of conclusions can move between
  two rules that conclude the same row. `Profile::identity` gives a new value
  for these three profiles, and their snapshot and closure identities differ
  from those of 0.2.0. The other profiles keep their identities.
- `entailkit-shex`: admission refuses a negated or `EXTRA`-forced step on any
  cycle of references and nested shapes, also when the negations of the whole
  cycle are even in number, and also in the start expression. Some schemas
  that were admitted before are now refused. A step to a nested shape, on a
  cycle that crosses an inclusion, is refused as the new
  `StructureError::NegatedInclusionCycle`, which names the inclusion. A match
  on `StructureError` that lists every variant needs an arm for it. Every
  other such step is refused as `StructureError::NegatedCycle`, which names a
  declared shape. A cycle of nested shapes that is admitted gets the verdict
  that the same shapes give when declared, in place of a stop at the step
  budget.

## 0.2.0

This release breaks the 0.1.1 interface of ten library crates. The fourteen
library crates share the version 0.2.0. A caller writes `entailkit = "0.2.0"`.

Breaking changes against 0.1.1, by crate:

- `entailkit`: a struct literal of `Attempt`, `Run`, `Certificate`,
  `MaterializationReport` and others needs the new fields. `Certificate`
  loses `closure`. `Materialized` takes two lifetimes. `Continuation`,
  `Refused`, `Outcome` and `Report` no longer implement `Clone`. A match on
  `RequestError` needs the arms `OtherProfile` and `OtherGraph`. `Measure`
  has no defined discriminants.
- `entailkit-contract`: a struct literal of `ResourceEnvelope` needs the
  fields `joins`, `facts`, `term_bytes`, `proof_bytes` and `memory`.
- `entailkit-core`: a match on `Domain` needs the arms `Partial` and `Quoted`.
- `entailkit-datalog`: `spend` is removed. `Instance::pattern` takes
  `&mut self`.
- `entailkit-entailment`: a match on `Profile`, `Rule` or `GraphFault` needs
  the new arms. A struct literal of `Tally`, `Results` or `Fired` needs the new
  fields. `Program::derive` takes one more argument.
- `entailkit-evidence`: each implementation of `Meter` adds `hold` and
  `release`. A match on `Uncertain`, `Argument`, `Value` or `ChaseFault` needs
  the new arms. A struct literal of `Chase` needs `quoted`.
- `entailkit-ir`: `compile` takes a fourth argument. A match on `TheoryError`
  needs the arm `Construction`.
- `entailkit-rdf`: a match on `Term` needs the arm `Built`.
- `entailkit-relations`: `Tiers::install`, `Tiers::replace` and
  `Solutions::start` take one more argument.
- `entailkit-session`: `Ledger::new`, `Ledger::carrying` and `Budget::open`
  take one more argument. A struct literal of `Balance` needs the new fields.

`entailkit-chase`, `entailkit-kernel` and `entailkit-terms` have no change of
their public interface against 0.1.1. `entailkit-theories` is published for
the first time at this version.

- `Profile::OwlRl` materializes a graph under the 78 rules of OWL 2 Profiles and
  three RDFS rules, and `Profile::OwlRlDomain` omits the built-in
  consequences. A rule with a false head ends the run with a `Clash` that
  names the rule and gives its checked derivation as `Matched` triples. The
  report counts built-in and domain consequences apart, and each rule that
  fired by its count.
- `Engine::evaluate_sentences` returns the truth value of closed
  first-order sentences in a finite structure that the caller supplies,
  and names the formula and the elements that decide each. The checker
  accepts each value from a strategy, and `Engine::verify_sentence`
  checks one again. Function symbols and unexpanded definitions are
  refused. A value in one structure decides nothing about a theory.
- A chase also runs under super-weak acyclicity, which compares whole atoms
  in place of positions, and under model-summarizing acyclicity, which
  evaluates the rules with one constant for all witnesses of a variable.
  They are tried after the other three criteria, so a theory that those
  cover keeps its certificate and its identity. A theory that the earlier
  criteria refuse takes more steps before it is refused.
  The search for joint and restricted joint acyclicity compares each position
  once, so large rule sets take far fewer steps. A small one can take up to
  about 1.6 times the steps and slightly more memory than before.
  `Argument::SuperWeak` holds a `Trace` for each existential variable, with
  the operands of the head atoms as `HeadPlace`. `Argument::Summary` holds a
  `Summarized` for each and the rows as `SummaryTable`. `Uncertain::Row`
  names a row that does not belong there. An exhaustive match on `Argument`
  or `Uncertain` needs an arm for each.
- `Engine::materialize_rif` closes a graph under definite rules of RIF
  Core over frames, which the caller states as `RifRules`. The report
  counts the conclusions of each rule by its position, and
  `Engine::resume_rif` continues a stopped run. Constants are compared as
  RDF terms and not by value.
- `Profile::D` adds datatype materialization for literal objects of a
  graph. It keeps each RDF term and groups spellings by OWL 2 value
  identity. The report gives the finite restrictions of the 32 datatypes
  and counts the terms and their values. A malformed lexical form in
  the fragment gives a diagnostic at the object.
- Every public error of the libraries reports a stable code for its
  variant and its fields as typed values through `StructuredError` of
  `thin-rust-error`, a first-party foundation package of `thin-rust`
  from crates.io, so a host reads a failure without its message. The
  [structured error schema](architecture/contracts/structured-errors.md)
  lists each code with its fields.
- `entailkit-core` computes SHA-256 with `thin-rust-sha2`. The digest
  bytes, their display and the identities they name stay the same.
- RDF `Literal` equality ignores ASCII case in language tags. `"x"@en` and
  `"x"@EN` name one constant and join in rules. A triple stated with both
  spellings counts once. The output uses the lexicographically least tag
  spelling present for each term. For graphs with uppercase letters in a
  language tag, materialization gives different snapshot and closure
  identities from 0.1.1.
- The RDF and RDFS regimes run `rdfD1` and `rdfD1a`, and RDFS also runs
  `rdfs14` and `rdfs14a`. Each creates blank nodes through the restricted
  chase, under a termination certificate that the checker accepts. A
  literal of a recognized datatype and a triple term have one node each,
  wherever they appear in the graph, inside a triple term included. The
  label of a new node depends on the rule, the terms it was created for and
  the labels of the graph, and on no order. It differs from every label of
  the graph. The output is a `Triples` value that owns its labels, and a
  `Certificate` holds the closure or the chase as its `Grounds`.
- Under RDF and RDFS a triple that holds a triple term also holds with a new
  triple term in which a node takes the place of the term inside.
  `Term::Built` is such a triple term in the output, and `Value::Quoted`
  is one in the evidence. `rdfD2` and `rdfs4` type the terms inside a
  triple term, which states no triple.
- The head of a rule can build a triple term from constants and variables
  through a declared constructor. Admission refuses a construction that is
  recursive or not shown to end, as `TheoryError::Construction`. Weak
  acyclicity alone certifies a theory with one. The kernel checks the parts
  and the support of each built term, and `ChaseFault` names what fails.
- `Engine::resume_materialization` continues a materialization that
  stopped. A stopped `Materialized` holds a `MaterializationContinuation`,
  and the resumed run ends with the triples, the counts and the identities
  of a run that was never interrupted. A continuation of another graph or
  another profile is refused as `RequestError::OtherGraph` or
  `RequestError::OtherProfile` and returned, also for a run that stopped
  before it admitted its graph. It borrows the triples of its graph, so a
  stop reads none of them. `Run::carried` states the steps of the runs
  before.
- `Materialized::partial` and `Report::partial` expose the supported
  rows of a stopped materialization or chase. `PartialFacts` borrows
  the continuation. It distinguishes a lower bound from withheld rows.
  A stop while checking that a graph matches the continuation withholds
  all rows. A partial result establishes no absence.
- `ResourceEnvelope` has five new fields: `joins`, `facts`, `term_bytes`,
  `proof_bytes` and `memory`. A host that writes the structure out must name
  them. `ResourceEnvelope::UNBOUNDED`
  supplies the ceilings that are not to bind. A stop at one names the
  ceiling, and `Stop::quantity` gives it as a `Quantity`. `Attempt::peak`
  and `Run::peak` state the greatest amount of each that the work held, and
  `Balance::joins` states the joins of an investigation. A `Meter` that a
  caller implements also implements `hold` and `release`. `Evidence::bytes`,
  `Closure::bytes`, `Chase::bytes` and `TermStore::bytes` give the sizes
  that the ceilings on term bytes and proof bytes bound. The ceiling on
  memory also covers the admission of a theory, the checker and the
  delivery of a result, and `Engine::verify` and `Engine::verify_closure`
  stop at it.
- The ceiling on memory of an investigation holds for its attempts, its
  branches and its continuations together. `Statement::peak_memory` and
  `Statement::retained_state` are `Measure::Counted`, and `Balance` states
  `memory`, `peak_memory` and `retained`.

## 0.1.1

- A rule head is one atom, a conjunction of atoms or a conjunction with
  existential variables. `TheoryDraft::clause` states a clause, and a
  conjunction with no existential variable is admitted as one rule for
  each atom. `TheoryDraft::never_derive` declares a relation that no rule
  concludes. Admission refuses by name a disjunctive head, a head of no
  atom, negation as failure, a head variable that is neither in the body
  nor existential, an existential variable that is in the body or not in
  the head, and a head of a never-derived relation.
- `Engine::investigate` answers a question of a theory with an existential
  rule by a restricted chase of the whole theory. The chase runs only with
  a termination certificate that the checker accepted. The
  criteria are weak acyclicity, joint acyclicity and restricted joint
  acyclicity over positions refined by constants, tried in this order. The
  certificate names its criterion, and a theory that none covers is
  reported as `Unsupported::Uncertified` before the first pass. The report carries one closure for both sides of
  the question. The checker accepts it only when every row is derived,
  every rule holds and no trigger was left active or fired without need. A
  witness is a value of its own kind and no term. The certificate names
  the program, the snapshot and the selected scopes, and the evidence names
  the question. `Engine::verify` refuses them for any other, and replays
  the evidence without the chase or the certification. A chase that stops
  reports no absence. `Engine::resume` and `Investigation::extend`
  continue it from its last whole step, under the certificate that the
  checker accepts again, and end with the evidence of a chase that was
  never interrupted. A continuation of a chase over other scopes is
  refused as `RequestError::ChasedSelection`. No explanation covers a
  theory with an existential rule.
- The `entailkit` library admits a native typed theory of signed rules and
  scoped claims. `Engine::prepare` returns an immutable prepared theory
  with a snapshot identity, or diagnostics that give the kind, source
  path, bound and cause of each fault reported. `Engine::admit` checks a request
  against a prepared theory and the host grant. A rule set can read its
  own conclusions.
- `Engine::investigate` answers a question about one atom over constants.
  Its report says whether the scopes that the request reads support the
  atom, oppose it, do both or do neither. It carries a proof, a
  counterproof or a countermodel that the checker has accepted. An attempt
  that reaches its step ceiling or is cancelled reports the stop and the
  work it consumed, and decides nothing.
- The rules a question depends on are evaluated to their least model,
  over relations of any number of operands. The evaluator keeps the rows
  of a relation as sorted runs of dense ids and extends a batch of
  solutions at a time. A step of work is one term node read or built, or
  one line of 64 bytes of stored rows read or written.
- `Engine::resume` continues an attempt from the continuation its report
  carries. A resumed attempt ends with the facts, the answer and the
  evidence of an attempt that was never interrupted. A resumed request
  that selects other scopes withdraws the claims of the scopes that left,
  and every fact that rested only on them is removed.
- `Engine::explain` and `Branch::explaining` answer with derivations of
  least height. Each step names the identity of its claim or its rule. The
  checker establishes from the levels an explanation carries that no
  derivation of the question is lower, and `Judgment::height` states the
  height. A fixed rule decides between derivations of one height, so the
  explanation does not depend on earlier attempts, a withdrawal of scopes
  included. No height is stored, and each question is evaluated again by
  height when it is asked.
- An `Investigation` runs several attempts on one question under one step
  ceiling. Each attempt, branch and check takes a lease before it runs,
  and one step is held back for each typed stop. The account states what
  is spent by charge, reserved and remaining, for each attempt and in
  aggregate, and which steps repeat earlier work. Evidence checked before
  a stop is delivered with the obligation that stays open. A scope outside
  the investigation and a continuation from elsewhere are refused. The
  report of any attempt states its steps by charge.
- `Engine::verify` checks evidence that a caller presents. It returns a
  judgment, or the first obligation that the evidence fails.
- A report carries the content identity of each piece of evidence it
  holds. An answer follows the content of a theory and not the order of
  its declarations.
- The `entailkit-rdf` crate reads a borrowed RDF 1.2 graph into a native
  typed theory under a binding that the caller supplies. A theory read
  from a graph and the same theory stated natively have one snapshot
  identity and answer alike. A reified triple term stays unasserted unless
  its reifier carries a scope annotation, and a predicate with no binding
  or with two bindings is rejected with the position of its triple.
- `Engine::materialize` returns the closure of an RDF 1.2 graph under
  simple entailment, RDF or RDFS, or under exactly the six rules `rdfs2`,
  `rdfs3`, `rdfs5`, `rdfs7`, `rdfs9` and `rdfs11`. The checker accepts each
  closure, and `Engine::verify_closure` checks one again. The report states
  the count of each rule, the conclusions withheld because RDF syntax
  cannot state them, the `rdf:_n` whose axioms were asserted and the rules
  that did not run: `rdfD1`, `rdfD1a`, `rdfs14` and `rdfs14a` conclude
  about a new blank node and run under no regime. A run that reaches its
  ceiling returns no triple and names what remains.
- The `entailkit-core`, `entailkit-terms`, `entailkit-contract`,
  `entailkit-ir`, `entailkit-evidence`, `entailkit-kernel`,
  `entailkit-session`, `entailkit-relations`, `entailkit-datalog`,
  `entailkit-rdf` and `entailkit-entailment` crates hold the layers of the
  library. A release publishes them with the library at one version.
- The `entailkit` command reports its version and its usage. GitHub
  releases carry it for Linux, macOS and WASI.
- Each release has an SPDX bill of materials, and GitHub attestations of
  build provenance and of the bill of materials for every file.
- The documentation and the architecture book are published at
  <https://blackcat-informatics.github.io/entailkit/>.
- The minimum supported Rust version of every crate is 1.101.0.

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
