# Capability traceability

[The local issue inventory](issue-inventory.json) covers 138 open issues and 679 associated comments. Each entry retains the issue title, link, timestamp, comment count and route key. Follow the source link for the full contract and discussion. The inventory holds only the open issues that have an assigned route, so read the open lists of the source repositories before selecting work.

| Source | Evaluation work | Integration impact | Retained in source | Total |
|---|---:|---:|---:|---:|
| PurRDF | 5 | 22 | 31 | 58 |
| EntailKit | 2 | 0 | 0 | 2 |
| Isotrip | 0 | 1 | 0 | 1 |
| GMEOW | 20 | 24 | 33 | 77 |

**Evaluation** identifies an executable obligation to cover or qualify. A mixed issue can also contain vocabulary or packaging work that remains in the donor. **Integration** identifies a consumer, prerequisite, fidelity or measurement constraint. **Retained** identifies work outside the extraction. One primary route per issue prevents double counting. The new ownership boundary governs any conflicting destination or compatibility guidance.

## Using the inventory

Select an entry under `issues`. Resolve `route` in `routes` for its primary package, acceptance instruction and document relative to the architecture root. Resolve that package in [packages.json](../packages.json) for prerequisites, first delivery and exclusion. The individual source acceptance criteria apply alongside the shared scenarios below. The route component `gmeow` has no package entry: its work belongs to [GMEOW's adapter](gmeow.md#gmeows-adapter).

Before moving a component, refresh open and recently closed records, diff by repository, number and update time, and inspect newly linked obligations. Split mixed requirements into source content, adapter behavior and engine behavior in the delivery record. Compare current source and the pinned consumer. Preserve unresolved acceptance even when parts have landed. Qualify using an installed caller before retiring a released path. Record evidence and completion in the owning tracker.

## Evaluation routes

| Source and issue numbers | Destination and contract | Shared acceptance |
|---|---|---|
| PurRDF 488 | [session](../contracts/results-and-alternatives.md) | Extend retained partial evaluation through closure and joins. Resume a prefix against the original generation and reject drift. |
| PurRDF 498 | [chase](../calculi/datalog-and-chase.md) | Replay each termination criterion on the exact source, schedule and combined program. Include sparse critical instances and a changing writer. |
| PurRDF 686 | [sparql](../extraction/purrdf.md) | Compare historical DL requests with OWL Direct queries across ABox, TBox, RBox, existentials and named graphs. |
| PurRDF 1163 | [sparql](../extraction/purrdf.md) | Compare infer and goal operations on imported, stratified rule sets. Audit the September to December draft changes. |
| PurRDF 2043 | [entailment](../qualification/benchmarks.md) | Bound OWL-RL intermediates, report built-in vocabulary separately and return a governed outcome before allocation failure. |
| EntailKit 79, 80 | [shex](../extraction/purrdf.md) | Share compact imported schema plans, evaluate nested continuations and retain invocation-local proof paths. |
| GMEOW 1452, 2747 | [shacl](../extraction/gmeow.md) | Compile canonical constraints to findings, account for residue, and execute node-kind and lowered-statement counterexamples. |
| GMEOW 2643 | [math](../domains/mathematics.md) | Check declared argument modes, dimensions, the model roles of lifted structures and residuals. Reject unevaluable validation inputs. |
| GMEOW 2924 | [planner](../representation/neurosymbolic-input.md) | Track provider identity, recursive dependencies, topology-derived candidates, reranking and selected evidence through cache replay. |
| GMEOW 1774, 3017 | [correspondence](../domains/correspondence.md) | Check each law domain, composite premises, witness and projection loss on an installed consumer. Preserve source scope and declared comparisons. |
| GMEOW 2775 | [ir](../extraction/gmeow.md) | Account for the complete selected source, including blocked units. Attribute imported and fanned-out scopes and prove a nonvacuous slice judgment. |
| GMEOW 3554, 3608, 3630 | [gmeow](../qualification/internal-testing.md) | Exercise the actual consumer on a bounded fixture with data selection, exact findings and nonzero executed cases. |
| GMEOW 2885 | [entailkit](../migration/api-migration.md) | Run the installed product without a checkout, preserve selected targets, and distinguish malformed input, undecided evaluation and operational failure. |
| GMEOW 3625 | [entailkit](../migration/coordinated-cutover.md) | Remove duplicate generic mechanisms and verify the new owners in each production caller. |
| GMEOW 1858 | [language](../domains/language.md) | Check that admitted GMN and controlled language fragments keep their meaning across a round trip, including direction, ambiguity, prior editions and declared compression losses. Isotrip holds the structural round trip. |
| GMEOW 2650 | [probability](../calculi/modal-and-probabilistic.md) | Check joint mass and conditional independence, including incomplete declarations. Bind complete claims to the certified fragment and budget. |
| GMEOW 2797 | [action](../domains/actions-and-enactment.md) | Check recorded reads, typed time and digest comparisons, trace order, missed declarations and finality. |
| GMEOW 2842 | [truth](../contracts/epistemic-truth.md) | Check live scope, explicit evidence for role loss and properly attributed corrections. Silence in another graph is insufficient. |
| GMEOW 3547 | [entailment](../extraction/gmeow.md) | Check joint class and counting obligations against all related roles and individuals. Attribute every withheld graph read and datatype obstruction. |
| GMEOW 3026 | [theories](../calculi/classical-and-higher-order.md) | Check the selected BFO theory sentence by sentence, then distinguish a model, entailment, opposition, contingency and scoped validation. |
| GMEOW 3043 | [action](../domains/legal-reasoning.md) | Execute the bilingual secured-creditor case and independent RUML inputs, retaining occurrence paths, evaluation mode, interpretation and recovery evidence. |
| GMEOW 3064 | [entailment](../extraction/purrdf.md) | Check native RDF identity and six-rule competency parity without a local closure loop. |

## Source status

Treat source inspection, observed fixture behavior and completeness proofs as different evidence grades. The [PurRDF inventory](purrdf.md) and [GMEOW inventory](gmeow.md) distinguish visible implementations from remaining work. The [grounding index](grounding.md) maps the full design set to obligations.

[Architecture index](../README.md)
