# PurRDF extraction

[Crate map](https://github.com/Blackcat-Informatics/purrdf/blob/main/AGENTS.md) · [Datalog](https://github.com/Blackcat-Informatics/purrdf/blob/main/crates/datalog/src/lib.rs) · [Entailment](https://github.com/Blackcat-Informatics/purrdf/blob/main/crates/entail/src/lib.rs) · [Conformance](https://github.com/Blackcat-Informatics/purrdf/blob/main/docs/CONFORMANCE.md)

## Move by production responsibility

| Current source | Target | Preserve or complete |
|---|---|---|
| `crates/datalog` | Terms, relations, Datalog, chase, unification, resolution, session and evidence | No code moves. On `main` the packages of this workspace hold terms, relations, Datalog evaluation, the restricted chase, sessions and evidence. Unification and resolution are planned packages. Preserve the behavior of the columnar store, demand keys, checked proofs, maintenance and retained state. Complete general language execution and symbolic tables. |
| `crates/entail` | Entailment and theory procedures | Move regime admission, rule tables, description logic services, finite interpretations, explanation and justification. Move the method that stores a difference between two literals only where the closure equates them. |
| `crates/xsd` | Stays in PurRDF | EntailKit writes its own datatype theory and its own total order over data values, and links no PurRDF crate. The `range` module of data ranges, facets, satisfiability and cardinality serves only the data reasoning of OWL Direct. EntailKit implements that reasoning in its own datatype theory, the OWL Direct procedure calls it, and the kernel checks each decision from its evidence. |
| `crates/shapes` | SHACL and regime-aware SPARQL | Move target selection, paths, components, expressions, validation plans, recursion, rule execution, inference and findings. Leave product schema generators with their publisher. |
| `crates/shex` | ShEx | Move executable preparation, matching, shape maps, semantics and proof extraction. Keep independent grammar and exchange support reusable. |
| `crates/validate` | Adapter over typed outcomes | Replace entailment, rule and shape execution calls. Keep general validation presentation, SARIF and unrelated services in PurRDF. |
| `sparql-algebra` and `sparql-eval` | Stay in PurRDF | Keep parsing, multiset evaluation, expressions, prepared queries, dataset selection, service boundaries and governed cursors. |

The donor already exposes `EvaluationSession`, `ChaseSession`, joint and restricted-joint termination evidence, an RDFS session and `ExplanationSession`. Keep their boundaries as the contract a consumer meets, and verify them through the actual consuming path.

Code of `crates/entail` that is sound and meets the contracts of this workspace moves with a row in `PROVENANCE.md`. The rule tables carry the identity of the specification text they implement. No contract is weakened to fit donor code.

## PurRDF's adapter

PurRDF's code for reasoning moves to EntailKit. The adapter lives in PurRDF and does the following:

- Keep a thin entry that calls EntailKit only for core functions of working with RDF 1.2: SHACL validation, ShEx validation, and RDF and RDFS entailment. Give Datalog no entry.
- Call EntailKit from the SPARQL evaluator for the answers of a pattern under an entailment regime.
- Grant the [query capability](#validation) where PurRDF is the host.
- Reach EntailKit across [the border](../representation/rdf12.md#the-border).
- Switch [part by part](../migration/coordinated-cutover.md). Between two of its releases PurRDF may pin a revision of EntailKit's main. A release of PurRDF depends on a published version of EntailKit, because the registry takes no crate that depends on a Git revision.

## The seam

**Types.** The engine takes and returns its own types. A caller fills `Triple` values over `Term` as a borrowed view, and PurRDF implements no trait of the engine. `Engine::materialize` returns a `Triples` value, a certificate and a report. [The border](../representation/rdf12.md#the-border) states the view.

**Limits, stop and parallel work.** The engine takes its limits as a `ResourceEnvelope` under a host grant and its stop signal as a `Cancellation`. Both are types of this workspace. On `main` no package takes a `thin-rust` package, no operation starts a thread and no operation takes a pool. PurRDF's entry maps its governor onto the envelope and the cancellation, and reads a typed stop back.

**Values.** Literal values in D and OWL RL and data ranges in OWL Direct use the datatype theory of this workspace.

**Proofs.** The format changes. Evidence is a typed value with content identities of this workspace, and the digest tags of PurRDF are not carried. Evidence has no serialized form on `main`. The kernel's verdict is the check of evidence that the engine produces.

**Rules of shapes.** SHACL Rules and SPARQL RL lower onto PurRDF's clause form and run on PurRDF's evaluator until the shapes part switches. After the switch they are stated as a typed theory and run on the Datalog evaluator of this workspace, behind PurRDF's SHACL entry. The `shacl` package is planned. `crates/datalog` stays in PurRDF while a PurRDF crate calls it and leaves with its last caller.

**RIF.** The engine takes RIF Core rules as typed input and reads no RIF XML. The reader of RIF XML does not move to this workspace. It stays in PurRDF until Isotrip, which owns file codecs, takes it.

**Surfaces.** PurRDF decides what its command, C, WebAssembly and Python surfaces do for a regime it no longer holds. EntailKit offers each regime it holds through its library. Its command reports its version, and its npm and Python packages register their names; none of them offers a regime. PurRDF removes a part only after a caller of equal function is installed. A PurRDF surface that calls EntailKit through PurRDF's adapter is such a caller, and so is a surface of EntailKit.

## Regimes and query behavior

EntailKit holds no general SPARQL evaluator and calls none. It answers a pattern under an entailment regime for the evaluator that calls it.

Separate identity materialization from simple entailment checking. Preserve RDF, RDFS, datatype entailment, OWL RL, OWL Direct and RIF Core as selected regimes. The simple, RDF and RDFS regimes run through `Engine::materialize`, with a [boundary](../calculi/datalog-and-chase.md#entailment-regimes) that their report names. A caller that merges an output with other graphs renames its blank nodes apart, because a new label is scoped to one output. Record finite datatype restrictions. Implement OWL EL classification, RL materialization and DL services without asserting unrestricted OWL Full coverage. Keep clashes as witnessed inconsistencies under the selected semantics.

Check direct hierarchy, domain, range, mixed class, role and instance queries, existential patterns, blank-node scope, graph selection, and certain answers. Distinguish historical SPARQL-DL operations from W3C Direct Semantics. Expose exact selection of `rdfs2`, `rdfs3`, `rdfs5`, `rdfs7`, `rdfs9` and `rdfs11` for the GMEOW consumer. Check selection against full closure and demonstrate a rule outside the selection stays inactive.

Pin [SPARQL-RL](https://www.w3.org/TR/2026/WD-sparql12-rl-20261222/) separately from [entailment regimes](https://www.w3.org/TR/2026/WD-sparql12-entailment-20261217/). Audit changes since the September baseline. Use the same checked, imported and stratified program for inference and goal queries. Apply never-derive declarations before scheduling. Keep generated term identity, aggregates, negative dependencies, rule origins and stops observable. Compile bounded parametric paths without expanding unbounded recursion. Require a grammar, installed consumer and corpus before advertising RDFQuery.

## Validation

Pin [SHACL Core](https://www.w3.org/TR/2026/WD-shacl12-core-20261217/), [inference rules](https://www.w3.org/TR/2026/WD-shacl12-inference-rules-20261218/) and [SPARQL features](https://www.w3.org/TR/2026/WD-shacl12-sparql-20261119/) separately. Keep the base graph borrowed and derive an indexed overlay. Preserve focus selection, closed-world cardinalities, recursion policy, rule order and report provenance. A validation failure cannot assert a negative fact. Evaluate a constraint that embeds a SPARQL query through a query capability that the host grants.

For [ShEx](https://shex.io/shex-semantics/), prepare compact triple expressions once per schema, imports, external declarations and lexical policy. Use bounded explicit continuations for recursive shape checks and neighborhood allocations. Keep invocation-local proof state, exact facets, ordered reasons and semantic-action effects. Test nested negation, repeated references, cancellation and changed resolver identity.

Use the donor corpus with exact disposition counts. Carry every unresolved exclusion forward. Check the [governed memory regressions](../qualification/benchmarks.md) before removing the transferred implementations.

[Architecture index](../README.md)
