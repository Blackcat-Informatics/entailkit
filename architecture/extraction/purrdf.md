# PurRDF extraction

[Crate map](https://github.com/Blackcat-Informatics/purrdf/blob/main/AGENTS.md) · [Datalog](https://github.com/Blackcat-Informatics/purrdf/blob/main/crates/datalog/src/lib.rs) · [Entailment](https://github.com/Blackcat-Informatics/purrdf/blob/main/crates/entail/src/lib.rs) · [Conformance](https://github.com/Blackcat-Informatics/purrdf/blob/main/docs/CONFORMANCE.md)

## Move by production responsibility

| Current source | Target | Preserve or complete |
|---|---|---|
| `crates/datalog` | Terms, relations, Datalog, chase, unification, resolution, session and evidence | The function moves, and EntailKit writes it from the specification, as [Datalog modules](#datalog-modules) states. On `main` the packages of this workspace hold terms, relations, Datalog evaluation, the restricted chase, sessions and evidence in code of their own. Unification and resolution are planned packages. Preserve the behavior of the columnar store, demand keys, checked proofs, maintenance and retained state. Complete general language execution and symbolic tables. |
| `crates/entail` | Entailment and theory procedures | Move regime admission, rule tables, description logic services, finite interpretations, explanation and justification. Move the method that stores a difference between two literals only where the closure equates them. |
| `crates/xsd` | Stays in PurRDF | EntailKit links no PurRDF crate. A datatype theory and a total order over data values of its own are planned, and no package holds them. The `range` module of data ranges, facets, satisfiability and cardinality serves only the data reasoning of OWL Direct. That range reasoning is planned as part of the datatype theory: the OWL Direct procedure is to call it, and the kernel is to check each decision from its evidence. |
| `crates/shapes` | SHACL and regime-aware SPARQL | Move target selection, paths, components, expressions, validation plans, recursion, rule execution, inference and findings. Leave product schema generators with their publisher. |
| `crates/shex` | ShEx | Move executable preparation, matching, shape maps, semantics and proof extraction. Keep independent grammar and exchange support reusable. |
| `crates/validate` | Adapter over typed outcomes | Replace entailment, rule and shape execution calls. Keep general validation presentation, SARIF and unrelated services in PurRDF. |
| `sparql-algebra` and `sparql-eval` | Stay in PurRDF | Keep parsing, multiset evaluation, expressions, prepared queries, dataset selection, service boundaries and governed cursors. |

The donor already exposes `EvaluationSession`, `ChaseSession`, joint and restricted-joint termination evidence, an RDFS session and `ExplanationSession`. Keep their boundaries as the contract a consumer meets, and verify them through the actual consuming path.

Code of `crates/entail` that is sound and meets the contracts of this workspace moves with a row in `PROVENANCE.md`. The rule tables carry the identity of the specification text they implement. No contract is weakened to fit donor code.

### Services of `crates/entail`

- **Entailment checking** moves. The check whether one graph entails another, with its warrants, is planned. No package holds it on `main`, and `Engine::materialize` does not decide it.
- **Proof checking** is a function of the kernel, which checks the [evidence](#the-seam) of this workspace. On `main` it covers derivations, interpretations, explanations, closures, chases and termination certificates. A consumer that keeps records in a format of PurRDF keeps its own checker for them, as [the border](../representation/rdf12.md#the-border) states.
- **Module extraction** moves with the description logic services. It is not on `main`, and no package is named for it.

### Datalog modules

The function of PurRDF's `crates/datalog` moves to this workspace, and EntailKit keeps its own evaluator. PurRDF's [rule that code with another home moves there](https://github.com/Blackcat-Informatics/purrdf/blob/main/AGENTS.md) leaves it no copy of the function.

Every part that this workspace does not yet hold is written from the specification: the [calculus documents](../calculi/datalog-and-chase.md) under `architecture/calculi/` and the published definitions they cite, with the donor's tests as cases of the part. No Datalog part is derived from the donor's source. Each module of the donor rests on PurRDF's crates for terms, allocation, hashing, stop signals or parallel rounds, which this workspace does not take, and this workspace holds its own term, evidence and checker types, so the donor's code cannot be adapted without rewriting it. A pull request that nevertheless adapts donor source states that the part is derived, and adds a row to [PROVENANCE.md](../../PROVENANCE.md).

The table covers each public module. A planned package is named by its identifier in the [package graph](../packages.json). A goal there is short, and the row assigns a job that the goal does not name. Where this workspace takes no job, the row says so and states what the caller in PurRDF does without it.

| Module | Counterpart on `main` | Not on `main` | Planned package | Caller in PurRDF | What the donor rests on, and the code here |
|---|---|---|---|---|---|
| `resolve_fol` | None | Tabled backward resolution, well-founded semantics and the checker of a backward proof | `resolution` | The backward proof path of the explanation code in `crates/entail`, and its engine | `purrdf-core`, `purrdf-hash`, `purrdf-lex`. Written from the specification in `resolution`, for the backward proof path |
| `demand` | None. `entailkit_datalog::evaluate` reads the rules a question depends on and binds no argument | Magic sets by bound arguments | `datalog`, as [demand evaluation](../execution/optimization.md). The goal of `datalog` does not name it, and this row assigns it | No caller found in another PurRDF crate | Binding patterns of `purrdf-core`, `purrdf-hash` and `purrdf-lex` in its submodules, and the crate's store. Written from the specification in `datalog` |
| `guard` | None | Caller-defined guards and computed terms | `datalog` holds the interface, which is the [typed host relation](../calculi/prolog-and-resolution.md), and executes a guard through it with generated terms [bounded](../calculi/datalog-and-chase.md#certification). `shacl` supplies the relations of SHACL rules | SHACL rule evaluation in `crates/shapes`, and the engine, explanation and RIF code of `crates/entail` | `purrdf-core`, `purrdf-lex`. Written from the specification in `datalog`, for SHACL rules through `shacl` |
| `unify` | None | Structural unification with an occurs check | `unify` | `resolve_fol`, for the explanation code of `crates/entail` | `purrdf-lex` and the crate's term arena. Written from the specification in `unify`, for resolution |
| `chase` | Partly: `entailkit_chase::certify` and `entailkit_chase::chase`. The certificate names the program, the schedule and the source, and the kernel rejects a mismatch | Specialization of the termination analysis to one input, and the interleaved schedule | `chase` | `crates/entail`, `crates/validate`, the top crate and the command | `purrdf-core`, `purrdf-hash`, `purrdf-lex`. `entailkit-chase`: written from the specification |
| `plan` | Partly: `entailkit-datalog` orders strata by dependency and reads a rule body in the order stated | Join order planning, index selection and the multiway join of a cyclic body | `datalog` for the order of a rule body. `relations` for joins and the choice of an index | The evaluator, schedule and plan cache of `crates/datalog` | `purrdf-core`, `purrdf-lex`. `entailkit-datalog`: written from the specification |
| `cursor` | Partly: `entailkit_relations::Seek` and `Solutions` | A value-ordered trie cursor | `relations` | SHACL rule evaluation in `crates/shapes` | `purrdf-lex`. `entailkit-relations`: written from the specification |
| `evidence` | Partly: `entailkit-datalog` keeps one derivation as the origin of each row, and `entailkit_evidence::Closure` states one derivation that concludes all rows. `Interpretation` proposes that a literal does not follow | Alternative witnesses, a record of absence for one row, and evidence of paths and aggregates | `evidence` | The evaluator of `crates/datalog` | `purrdf-core`, `purrdf-hash`, `purrdf-lex`. `entailkit-evidence`: written from the specification |
| `proof` | Partly: `entailkit_evidence::Derivation` and `Closure`, checked by `entailkit_kernel::check` and `check_closure` | A serialized proof, and the check of negation as failure | `evidence` and `kernel`. No serialized form is taken. Evidence is a typed value, and [the border](../representation/rdf12.md#the-border) leaves a stored format to the adapter, so PurRDF writes and checks the record it keeps | The explanation code of `crates/entail` | `purrdf-core`, `purrdf-hash`, `purrdf-lex`. `entailkit-evidence` and `entailkit-kernel`: written from the specification |
| `maintenance` | Partly: `entailkit_datalog::Materialization` under a changed scope selection, and `entailkit_relations::Batch` | A host change stream with watermarks | `datalog` | The engine of `crates/entail` | `purrdf-lex`. `entailkit-datalog`: written from the specification |
| `admission` | Partly: `TheoryDraft::never_derive`, which admission enforces and the termination certificate covers | Sourced declaration layers and a separate certificate | `ir` for a declaration with the layer that is its source. `shacl` states the declarations of SHACL rules. No separate certificate is taken, because the termination certificate covers the declarations | SHACL rules in `crates/shapes` | `purrdf-hash`. `entailkit-ir`: written from the specification |
| `cache` | Partly: `PreparedTheory::program` identifies the rules and never-derive declarations | A plan cache and a contract hash bound to the evaluation options | `contract` for an identity bound to the evaluation options. No cache is taken. The library keeps no state for the process, and a caller that keeps a prepared theory presents it again. `entailment` prepares the program of a regime for the engine of `crates/entail` | The engine and reports of `crates/entail` | `purrdf-core`, `purrdf-hash`. `entailkit-ir`: written from the specification |
| `schedule` | Partly: the strata of `entailkit-datalog` | Caller-ordered layers, groups and hooks | `shacl` for the layers, groups and order of SHACL rules, and `sparql` for the order of a SPARQL-RL rule set. `datalog` runs each group | SHACL rule evaluation in `crates/shapes` | `purrdf-core`, `purrdf-lex`. `entailkit-datalog`: written from the specification |
| `store` | Partly: `entailkit_relations::Relation` and `Run` | A quad store partitioned by predicate and graph | `relations` | SHACL rule evaluation in `crates/shapes`, and `crates/entail` | `purrdf-core`, `purrdf-hash`, `purrdf-lex`. `entailkit-relations`: written from the specification |
| `dictionary` | Partly: `entailkit_terms::TermStore` | A dictionary that a host supplies and reclaims | Not taken. `terms` owns term identity, and `rdf` binds the terms of a caller through the borrowed view of [the border](../representation/rdf12.md#the-border). The caller is the engine of `crates/entail`, whose job moves to `entailment` | The engine of `crates/entail` | `purrdf-core`, `purrdf-lex`. `entailkit-terms`: written from the specification |
| `seminaive` | Partly: `entailkit_datalog::evaluate` | Negation as failure, which admission refuses by name, and rounds in parallel | `datalog` for stratification. Parallel rounds are not taken. [The border](../representation/rdf12.md#the-border) states that the engine does no parallel work, and a serial run gives each caller the same answers | `crates/entail`, `crates/shapes`, `crates/validate`, the top crate and the command | `purrdf-core`, `purrdf-lex`, `purrdf-par`. `entailkit-datalog`: written from the specification |
| `clause` | Partly: `TheoryDraft::clause` | Disjunctive and empty heads, and a variable in the predicate position, each refused by name at admission | `ir` for the forms of a head. `theories` splits the cases of a disjunctive head for OWL Direct, which is its one caller in `crates/entail`. `datalog` reports a rule with an empty head as a clash, for the regimes of `entailment` and the constraints of `shacl`. A variable in the predicate position is not taken, because an RDF rule states a triple as a row of one relation of three operands, and its predicate is an operand | `crates/entail` and `crates/shapes` | `purrdf-lex`. `entailkit-ir`: written from the specification |
| `stop` | Partly: `entailkit_session::Cancellation`, a flag the host sets | A signal that the host implements and the evaluator polls | `session` | `crates/entail` | `purrdf-core`. `entailkit-session`: written from the specification |
| `id` | `entailkit_core::Handle` and `entailkit_terms::TermId` |  | On `main` | `crates/entail` and `crates/shapes` | `purrdf-lex`. `entailkit-core` and `entailkit-terms`: written from the specification |
| `term` | `entailkit_terms::TermStore` |  | On `main` | `resolve_fol` and `unify` | `purrdf-core`, `purrdf-hash`, `purrdf-lex`. `entailkit-terms`: written from the specification |

The caller-defined interface of `guard` is the typed host relation, and `datalog` holds it for forward evaluation. PurRDF's SHACL rule evaluator implements that interface today. Its job moves to `shacl`, which supplies the relations, so PurRDF implements no interface of the engine. Arithmetic propagation alone does not replace a guard.

For `demand`, the search covered the Rust files of PurRDF's main outside `crates/datalog/src` for its module path and for `prepare_demanded` and `evaluate_demanded`. It found them only in the tests and a benchmark of `crates/datalog`. PurRDF's top crate re-exports the whole of `crates/datalog`, so a caller outside that repository is possible.

PurRDF deletes a module only when its job runs in EntailKit for each caller of that module and passes [the removal test](../migration/coordinated-cutover.md#removal-test): for each operation through its installed caller, the output of the adapter gives the same answers, independently checked proofs, and the conformance result of each case with the counts. Equal totals alone do not pass. PurRDF removes each module with its last caller.

## PurRDF's adapter

The job of PurRDF's code for reasoning moves to EntailKit, as [Datalog modules](#datalog-modules) and the verdicts above state. The adapter lives in PurRDF and does the following:

- Keep a thin entry that calls EntailKit only for core functions of working with RDF 1.2: SHACL validation, ShEx validation, and RDF and RDFS entailment. Give Datalog no entry.
- Call EntailKit from the `reasoning` module of PurRDF's top crate for a query under Simple, RDF or RDFS entailment. PurRDF's SPARQL evaluator makes no call to EntailKit.
- Grant the [query capability](#validation) where PurRDF is the host.
- Reach EntailKit across [the border](../representation/rdf12.md#the-border).
- Switch [part by part](../migration/coordinated-cutover.md). Between two of its releases PurRDF may pin EntailKit's main, and the pin names an exact revision. A release of PurRDF depends on a published version of EntailKit, because the registry takes no crate that depends on a Git revision.

## The seam

**Types.** The engine takes and returns its own types. A caller fills `Triple` values over `Term` as a borrowed view, and PurRDF implements no trait of the engine. `Engine::materialize` returns a `Triples` value, a certificate and a report. [The border](../representation/rdf12.md#the-border) states the view.

**Limits, stop and parallel work.** The engine takes its limits as a `ResourceEnvelope` under a host grant and its stop signal as a `Cancellation`. Both are types of this workspace. On `main` no package takes a `thin-rust` package, no operation starts a thread and no operation takes a pool. PurRDF's entry maps its governor onto the envelope and the cancellation, and reads a typed stop back.

**Values.** The datatype theory of this workspace is planned, and no package holds it. Literal values in D and OWL RL and data ranges in OWL Direct are to use it.

**Proofs.** The format changes. Evidence is a typed value with content identities of this workspace, and the digest tags of PurRDF are not carried. Evidence has no serialized form on `main`. The kernel's verdict is the check of evidence that the engine produces.

**Rules of shapes.** SHACL Rules and SPARQL RL lower onto PurRDF's clause form and run on PurRDF's evaluator until the shapes part switches. After the switch they are stated as a typed theory and run on the Datalog evaluator of this workspace, behind PurRDF's SHACL entry. The `shacl` package is planned. `crates/datalog` stays in PurRDF while a PurRDF crate calls it and leaves with its last caller.

**RIF.** RIF Core input is planned as typed rules. No package takes RIF Core rules on `main`. EntailKit reads no RIF XML and does not take PurRDF's reader: the engine takes no PurRDF crate, and file codecs belong to Isotrip in the [ownership table](../architecture.md#ownership). The reader is a private module of PurRDF's `crates/entail` that imports `purrdf-core`, `purrdf-iri`, `purrdf-lex` and `purrdf-xsd`. It has live callers through the exported `parse_rif_xml`: the `--rules` option of PurRDF's command, the regime boundary of `purrdf-validate` and the conformance runner. It stays in a surviving PurRDF component, with its base IRI and import policies, until Isotrip takes it.

**Surfaces.** PurRDF decides what its command, C, WebAssembly and Python surfaces do for a regime it no longer holds. EntailKit offers each regime it holds through its library. Its command reports its version, and its npm and Python packages register their names; none of them offers a regime. PurRDF removes a part only when an installed caller passes [the removal test](../migration/coordinated-cutover.md#removal-test). A PurRDF surface that calls EntailKit through PurRDF's adapter is such a caller, and so is a surface of EntailKit.

## Regimes and query behavior

EntailKit holds no general SPARQL evaluator and calls none. Answering a pattern under an entailment regime is planned in the `sparql` package, which is not on `main`. That package answers its caller.

Separate identity materialization from simple entailment checking. Preserve RDF, RDFS, datatype entailment, OWL RL, OWL Direct and RIF Core as selected regimes. The simple, RDF and RDFS regimes run through `Engine::materialize`, with a [boundary](../calculi/datalog-and-chase.md#entailment-regimes) that their report names. The datatype, OWL RL, OWL Direct and RIF Core regimes are planned. A caller that merges an output with other graphs renames the blank nodes the output created apart, because a new label is scoped to one output. The blank nodes of the input keep their labels in the output. Record finite datatype restrictions. Implement OWL EL classification, RL materialization and DL services without asserting unrestricted OWL Full coverage. Keep clashes as witnessed inconsistencies under the selected semantics.

Check direct hierarchy, domain, range, mixed class, role and instance queries, existential patterns, blank-node scope, graph selection, and certain answers. Distinguish historical SPARQL-DL operations from W3C Direct Semantics. Expose exact selection of `rdfs2`, `rdfs3`, `rdfs5`, `rdfs7`, `rdfs9` and `rdfs11` for the GMEOW consumer. Check selection against full closure and demonstrate a rule outside the selection stays inactive.

Pin [SPARQL-RL](https://www.w3.org/TR/2026/WD-sparql12-rl-20261222/) separately from [entailment regimes](https://www.w3.org/TR/2026/WD-sparql12-entailment-20261217/). Audit changes since the September baseline. Use the same checked, imported and stratified program for inference and goal queries. Apply never-derive declarations before scheduling. Keep generated term identity, aggregates, negative dependencies, rule origins and stops observable. Compile bounded parametric paths without expanding unbounded recursion. Require a grammar, installed consumer and corpus before advertising RDFQuery.

## Validation

Pin [SHACL Core](https://www.w3.org/TR/2026/WD-shacl12-core-20261217/), [inference rules](https://www.w3.org/TR/2026/WD-shacl12-inference-rules-20261218/) and [SPARQL features](https://www.w3.org/TR/2026/WD-shacl12-sparql-20261119/) separately. Keep the base graph borrowed and derive an indexed overlay. Preserve focus selection, closed-world cardinalities, recursion policy, rule order and report provenance. A validation failure cannot assert a negative fact. Evaluate a constraint that embeds a SPARQL query through a query capability that the host grants.

For [ShEx](https://shex.io/shex-semantics/), prepare compact triple expressions once per schema, imports, external declarations and lexical policy. Use bounded explicit continuations for recursive shape checks and neighborhood allocations. Keep invocation-local proof state, exact facets, ordered reasons and semantic-action effects. Test nested negation, repeated references, cancellation and changed resolver identity.

Use the donor corpus with exact disposition counts. Carry every unresolved exclusion forward. Check the [governed memory regressions](../qualification/benchmarks.md) before removing the transferred implementations.

[Architecture index](../README.md)
