# EntailKit architecture and extraction plan

**Design goal** — Make an explicitly bounded investigation useful even when no final proof is available. Provide checked consequences, competing interpretations, the least known gap between states and the most valuable permitted next action. Preserve the evidence a person or another machine would need to challenge the result.

This book specifies the intended architecture. The [library](../README.md)
already supports signed recursive rules, checked answers and continuation.
Use the [research programme](research/research-programme.md) to assess
extensions and the qualification chapters to establish executable support.

## Start here

1. Read the [architecture](architecture.md), [glossary](glossary.md) and [dependency graph](dependency-graph.md). The graph names 41 proposed packages and their boundaries.
2. Follow an [investigation](contracts/investigation-api.md) from [epistemic truth](contracts/epistemic-truth.md) through [resource, epistemic and value envelopes](contracts/envelopes.md) to [results and alternatives](contracts/results-and-alternatives.md).
3. Review the [extraction crosswalk](extraction/capability-traceability.md) and [grounding coverage](extraction/grounding.md). Find the original obligations and the distinguishing cases that must survive migration.
4. Use the [delivery sequence](migration/delivery-sequence.md) and [acceptance scenarios](qualification/acceptance-scenarios.md) to select a complete first implementation unit.

## Decisions that cut across the design

- Support standard and Henkin fourth-order semantics separately. Keep proof checking independent of search.
- Preserve GMEOW's underdetermination, contradictory evidence, provenance, interpretation choices, attitudes and time. No global perspective wins by default.
- Use RDF 1.2 as the reference inspectable representation. Accept typed native input without requiring graph construction. Preserve equivalent judgments through registered bindings.
- Move Datalog, entailment, rule and validation evaluation into EntailKit. Keep general query execution and RDF services in PurRDF. Isotrip supplies I/O and consumes the independent correspondence libraries. GMEOW supplies vocabulary, theory and policy. Each consumer reaches EntailKit across [the border](representation/rdf12.md#the-border).
- Keep production reasoning in portable Rust. Verify decisive distributed and accelerated results on CPU. External reasoning tools run only for independent release verification.
- Design each procedure's certificate before its search. Judge every strategy by search, logging, certificate bytes and checking together. Native 64-bit hosts set the design point, and every target returns the same results.
- Use one common investigation API for humans and agents with explicit authorization and distinct receipts for alternate envelopes.
- Switch consumers part by part and release them in one coordinated breaking cutover with verified data compatibility, existing host capabilities and a tested rollback path.

## Machine-readable inputs

- [packages.json](packages.json) records package IDs, target names, dependencies, goals, exclusions, first deliveries and acceptance examples.
- [logic-catalog.json](contracts/logic-catalog.json) indexes logic profiles and inference operations. Each entry identifies a scope, verification obligation, distinguishing case, component and contract. The engine evaluates `datalog.positive`, `chase.restricted`, `entailment.d`, `entailment.simple`, `entailment.rdf`, `entailment.rdfs`, `entailment.rdfs-six`, `entailment.rif`, `entailment.owl-rl` and `classical.finite-interpretation` within the bounds of their contracts. The kernel checks each completed result. A stopped run can expose partial facts that have yet to pass checking. Every other entry is marked planned, which says that no procedure is qualified under that entry. `Engine::discover` reports what the engine admits and evaluates.
- [sources.json](research/sources.json) records every surveyed source with its verification status, the implementations and benchmark suites worth studying, and the leads not yet followed.
- [capability-inventory.json](extraction/capability-inventory.json) records the inspected source revisions. Each route names the sources, the responsible component, the governing document and the acceptance criteria.

## Extraction and governance

- [Capability traceability](extraction/capability-traceability.md)
- [Consumer impact](extraction/consumers.md)
- [GMEOW evaluation extraction](extraction/gmeow.md)
- [Grounding document coverage](extraction/grounding.md)
- [Isotrip integration](extraction/isotrip.md)
- [PurRDF extraction](extraction/purrdf.md)

## Contracts

- [Governing an investigation](contracts/envelopes.md)
- [Truth, knowledge and disagreement](contracts/epistemic-truth.md)
- [Investigation API](contracts/investigation-api.md)
- [Proof and evidence architecture](contracts/proof-and-evidence.md)
- [Reasoning results and alternatives](contracts/results-and-alternatives.md)
- [Selecting a semantic contract](contracts/semantic-facets.md)
- [Structured errors](contracts/structured-errors.md)

## Representation

- [Identity, occurrences and provenance](representation/identity-and-occurrences.md)
- [Native and neurosymbolic inputs](representation/neurosymbolic-input.md)
- [RDF 1.2 reference representation](representation/rdf12.md)
- [Typed intermediate representation](representation/typed-ir.md)

## Calculi

- [Classical and fourth-order reasoning](calculi/classical-and-higher-order.md)
- [Datalog and existential rules](calculi/datalog-and-chase.md)
- [Inference modes and warrants](calculi/inference-modes.md)
- [Context, modality and probability](calculi/modal-and-probabilistic.md)
- [Truth algebras, vagueness and plural readings](calculi/nonclassical.md)
- [Defaults, belief change and argumentation](calculi/nonmonotonic.md)
- [Symbolic resolution and Prolog](calculi/prolog-and-resolution.md)
- [Constructive and resource-sensitive proof](calculi/structural-and-linear.md)
- [Transcendental arguments and cognition](calculi/transcendental.md)

## Evaluation domains

- [Actions, plans and enactment](domains/actions-and-enactment.md)
- [Correspondence, preservation and recovery](domains/correspondence.md)
- [Linguistic interpretation](domains/language.md)
- [Law, authority and interpretation](domains/legal-reasoning.md)
- [Mathematical evaluation](domains/mathematics.md)

## Execution

- [Optimization strategy](execution/optimization-strategy.md)
- [Accelerator contracts](execution/acceleration.md)
- [Audited primitives](execution/audited-primitives.md)
- [Distributed Rust workers](execution/distributed.md)
- [Incremental reasoning and restart](execution/incremental-reasoning.md)
- [Semantics-preserving planning](execution/optimization.md)
- [Physical execution engine](execution/physical-engine.md)

## Public interfaces

- [Investigation tools for people and autonomous consumers](interfaces/agent-tools.md)
- [C interface](interfaces/c.md)
- [JavaScript, TypeScript and browser WASM](interfaces/javascript-and-wasm.md)
- [Rust library contract](interfaces/rust.md)

## Qualification

- [End-to-end acceptance scenarios](qualification/acceptance-scenarios.md)
- [Workloads and measurement](qualification/benchmarks.md)
- [Routine engineering verification](qualification/internal-testing.md)
- [Independent release certification](qualification/release-certification.md)

## Research

- [Research programme](research/research-programme.md)
- [What can the logics share?](research/foundations.md)
- [Experiments across logics](research/experiments.md)
- [Research by logic family](research/logic-families.md)
- [Admitting experimental techniques](research/experimental-admission.md)
- [Registered protocol](research/protocol.md)
- [Comparators and data](research/comparators.md)
- [Engineering comparisons by consumer](research/engineering-comparisons.md)
- [Algorithm comparisons](research/algorithm-comparisons.md)
- [Research and standards register](research/bibliography.md)

## Migration

- [API migration guide](migration/api-migration.md)
- [Coordinated cutover and rollback](migration/coordinated-cutover.md)
- [Delivery sequence and exit conditions](migration/delivery-sequence.md)

## Maintenance

The inventory pins the inspected source snapshots. Refresh the current governing documents and open issues at each extraction boundary. Keep changing delivery state and tracker references outside maintained capability documents. Promote a contract only with its evidence, explicit limitations and current ownership. Retain source provenance and third-party terms for imported material.
