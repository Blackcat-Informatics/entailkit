<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit

EntailKit is a Rust logic engine in early development. Its goal is
fourth-order entailment that subsumes Datalog and Prolog.

**This crate admits a theory and a request, and answers a question about
one atom over constants.**

An engine is bound to the grant its host sets. `Engine::prepare` checks a
native typed theory of signed rules and scoped claims under a semantic
selection and returns an immutable prepared theory with a snapshot identity.
`Engine::admit` checks a request against a prepared theory and the grant.
Each failure is a list of diagnostics with a kind, a source path, a bound
and a typed cause. A rule set can read its own conclusions.

`Engine::investigate` evaluates the question of a request over the claims
that the selected scopes assert. Its report says whether they support the
atom, oppose it, do both or do neither. A supported atom has a proof and an
opposed atom has a counterproof. An atom that does not follow has a
countermodel: a finite interpretation in which every premise and every rule
holds and the atom does not. The `entailkit-kernel` checker accepts each
before it is reported. The `entailkit-datalog` evaluator derives the
least model of the rules that the question depends on, over relations of
any number of operands. An attempt that reaches a ceiling of its
`ResourceEnvelope` or is cancelled reports the stop and the work it
consumed, and decides nothing.
`Engine::verify` checks evidence that a caller presents and returns a
judgment, or the first obligation that the evidence fails.

A theory with an existential rule is chased whole, by `entailkit-chase`,
once the checker accepts a certificate that the chase ends. The
criteria are weak acyclicity, joint acyclicity, restricted joint
acyclicity, super-weak acyclicity and model-summarizing acyclicity. A theory that none of them covers is reported as unsupported
before the first pass. The report carries one closure in place of the
proof, the counterproof and the countermodel. The closure is evidence for
its theory, its scopes and its question alone, and `Engine::verify` checks
it without a chase. A stopped chase reports no
absence. `Engine::resume` continues it from its last whole step and checks
its certificate again first. A resumed request that selects other scopes is
refused, because a chase is not maintained. `Engine::explain` does not
cover such a theory.

The report of an attempt that ran to its end or stopped carries a
continuation: the facts the attempt derived and the work consumed so far.
`Engine::resume` takes it with a request for the same question and with
the prepared theory whose attempt returned it. A resumed attempt ends with
the facts, the answer and the evidence of an attempt that was never
interrupted, and the work of the attempts it continues counts toward its
step ceiling. Each attempt lists every rule and every claim of the theory
again, reads the rules its question depends on and charges that reading.
A chain of attempts advances only when the ceiling exceeds the work so far
by at least that reading and the next whole step. Without an existential
rule, a resumed request that selects other scopes withdraws the claims of the scopes that left and adds
those of the scopes that joined. Every fact that rested only on a
withdrawn claim is removed, and the answer is that of a fresh attempt
under the new selection. A continuation presented with another question or
with another prepared theory is invalid input, and the report returns it
unchanged. A second preparation of the same theory is another prepared
theory.

`Engine::explain` answers as either of them does with derivations of least
height. An explanation carries the levels from which the checker
establishes that no derivation of the question is lower, and it does not
depend on earlier attempts. The library stores no height: each call
evaluates the relations that the question depends on once more, up to the
height of the question, and a further question takes an attempt of its
own.

An `Investigation` governs several attempts on one question under one
ceiling on steps, one on joins and one on memory. `Investigation::begin` leases steps to a first attempt,
`Investigation::extend` leases more to an attempt that continues an
earlier one, and `Investigation::run` runs it. Two branches from one
continuation compete for what is left, and a branch that finds too few
steps receives a typed stop. The scopes of the opening request bound every
attempt. Each attempt has a receipt of the steps reserved, spent by charge
and replayed. An attempt that stops decides nothing, and its outcome holds
the evidence that was already checked and the side that is still open.
`Investigation::statement` gives the steps, the peak memory and the memory
that the continuations and the records hold.

A report carries the content identity of each piece of evidence it holds.
An answer follows the content of a theory and not the order of its
declarations. The same declarations stated in two orders give a completed
attempt the same answer, the same work and the same evidence identities.
An attempt that stops decides nothing in either order, and the work it
reports can differ. A position or a handle in a report is one of its own
theory.

`Engine::materialize` returns the RDF projection of the checked closure
of an RDF 1.2 graph under simple entailment, RDF, RDFS, D, OWL RL or a selection of six
RDFS rules. A caller fills the triples of the `entailment` module, and the
crate has no parser. The report states the rules that ran and those that did
not, the count of each, the axioms and the conclusions that RDF syntax
cannot state, which the output leaves out. The RDF and RDFS regimes create
blank nodes through a chase. Each creates one node for a literal of
`rdf:langString`, `rdf:dirLangString` or `xsd:string` of the graph, and one
for each class that must have a member. The RDFS regime also creates one for
each triple term of the graph. Both include the terms inside a triple term,
and the output holds each triple with the node in that place as well. No
literal of another datatype gets one. The output owns the labels of the
nodes, and none is a label of the graph. The checker accepts the result only
when no row is missing and a step concludes every row, and
`Engine::verify_closure` checks the certificate again. A stopped run names
the work that remains and holds a continuation. `Materialized::partial`
borrows its supported rows from the continuation. `Report::partial` does the
same for a stopped chase. Each partial result carries its own identity and
decides no absence. `Engine::resume_materialization` takes it with the same
graph and profile and ends with the result of a run that was never
interrupted. The steps of every run of a chain count toward its step
ceiling.

The D profile reads the values of direct literal objects in its finite
datatype map. It preserves the input terms and records their memberships
and one representative per value in the checked closure. The report
states the restrictions of each datatype and counts the admitted
terms, distinct values and objects outside the fragment.

`Profile::OwlRl` uses the same map. A completed run with
`report.clash` returns a checked certificate, the rule and the
matched triples in the proof. It delivers no graph. Otherwise the
completed run separates built-in and domain consequences in its tally.
`Profile::OwlRlDomain` omits new built-in consequences from the
output and keeps every asserted triple.

`Engine::materialize_rif` closes a graph under the rules of a caller, which
are definite rules of RIF Core over frames. `RifRules::new` checks them and
names the place of each fault. The closure, its certificate and its stops
are those of the other regimes, and the report counts the conclusions of
each rule by its position. Constants are compared as RDF terms and not by
value. `Engine::resume_rif` continues a stopped run.

`Engine::read_structure` admits a finite structure with closed first-order
sentences, and `Engine::evaluate_sentences` returns the truth value of each
in that structure. The checker accepts a value only from a strategy: the
choices that show it. The value names the formula that decides the sentence
and the elements chosen for the variables around it.
`Engine::verify_sentence` checks a strategy again. The `finite` module holds
the types. Function symbols and unexpanded definitions are refused by name.
`Engine::discover` lists every operation with its status and every semantic
alternative with its admission status and its evaluation status.

Every error of the engine reports a stable code for its variant and its
fields as typed values through `StructuredError` of `thin-rust-error`.
A host reads a failure without its message, and the `Display` text of an
error is for people. The [structured error schema](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/contracts/structured-errors.md)
lists each code with its fields.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. Beside
the EntailKit workspace it takes only first-party foundation packages of
`thin-rust`, from crates.io.

Read the [project README](https://github.com/Blackcat-Informatics/entailkit#readme) for the current state and the
[architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
