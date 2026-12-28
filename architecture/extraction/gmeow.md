# GMEOW evaluation extraction

[Constitution](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/CONSTITUTION.md) · [Grounding](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/README.md) · [Evidence boundaries](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/logic/docs.md) · [Document crosswalk](grounding.md)

## Transfer map

| Donor | Engine responsibility | Retained product responsibility |
|---|---|---|
| `term-arena`, `lang-form` | Typed interning, syntax trees, structural keys, role and occurrence identity | Published terms and grounding registry |
| `logic-compile` | Source selection, module composition, IR, legalization, constraints, projections, correspondence lowering and result shape | Source catalog and which views ship |
| `logic` | All rules, proof services, solver dispatch, modalities, verification, sessions, numeric operations, argumentation, actions and physical execution | Policy choices and deployment |
| `lang-bridge` | Structural interpretation, composition, reading evaluation, GMN semantics and executable preservation | Dictionaries, vocabularies, authored mappings and product presentation |
| `math` and `math-lift` | Evaluation, callable adapters, proofs, exact arithmetic composition, constraint domains and mathematical interpretation | Published mathematical theories, examples and profiles |
| Pipeline, validation, competency tests, CLI, WASM, MCP | Shared evaluator entry points, typed diagnostics, trace and evidence APIs | Packaging, I/O choreography, generated products, user experience and policy |

GMEOW’s [`lang-bridge`](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/crates/lang-bridge/src/lib.rs) handles GMN and [`math-lift`](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/crates/math-lift/src/lib.rs) reads R, ONNX and proof artifacts. The [planned split](isotrip.md#structural-exchange-and-evaluation) assigns structural exchange to Isotrip and evaluation and semantic preservation checks to EntailKit.

Retain GMEOW's graph roles for instance, class, relation, context and configuration. Keep declarations, example graphs, mappings and admission metadata outside selected object closure unless expressly admitted. Check the registered directions, terms and artifact roles of grounding seams before interpreting a cross-slice declaration.

## Closing the native proving gaps

1. Build a complete inventory of selected documents, owners, imports, module versions, formula roots, rule occurrences and integrity constraints. Account for exact, translated, inert, blocked and invalid units separately. Require a justification that an inert unit cannot change the requested judgment.
2. Resolve actual scope coordinates. Keep confidence and provenance as evidence. Translate semantic time, modality and standpoint into indexed formulas. Preserve each rule occurrence and all diagnostics under fan-out.
3. Lower set membership into definitions scoped to its set. Preserve canonical domain and range declarations, typed dates and digests, literal direction, positive denials and explicit non-identity. Check RDF position legality before emitting a derived head. Retain a typed unsupported or invalid disposition for illegal output.
4. Run constraints as integrity checks or declared denials. Include lowered statement edges. Preserve node-kind and complete-group checks. Never report consistency from a vacuous projection.
5. Couple classification, restriction reasoning, counting, equality and role closure. Index all relevant individual occurrences, including ordinary assertions and inherited properties. For universal fillers plus qualified maxima, consider unknown membership and identity merges jointly. An absent asserted type cannot prove exclusion.
6. Qualify whole-graph reads, datatype definitions and remaining constructs by obstruction kind. Report blocked reads before expensive execution. Recheck selected real modules with both satisfiable and inconsistent controls. Keep obstruction counts stable or explain changes through measured newly supported cases.
7. Derive a structured coherence result with contract, inspected fragment, authorized bundle, resource use, violations and disclosed conflicts. Check real premise use by perturbation and leave-one-out tests.

## Existing boundaries to preserve

Source inspection shows bounded atomic-lens operations, finite presentation merge, modality, enactment guards, checkpoint replay and exact arithmetic. Do not generalize these results to every correspondence, frame or mathematical input. Extend disclosed fragments with new capability versions and paired evidence. Read the [fifteen acceptance cases](../qualification/acceptance-scenarios.md) as a minimum delivery surface.

Move canonical compile and evaluate entry points together.

## GMEOW's adapter

The adapter lives in GMEOW and reaches EntailKit across [the border](../representation/rdf12.md#the-border). It does the following:

- Bind canonical declarations, authored contexts and receipts to native operations over the RDF views, entailment, SHACL, ShEx, correspondence and investigation packages.
- Translate vocabulary into registered engine operators and emit compatible result records.
- Own no product policy. GMEOW chooses which theories and policies an installed product exposes.
- Produce an installed proof that works without a source tree. This accepts the adapter.

[Architecture index](../README.md)
