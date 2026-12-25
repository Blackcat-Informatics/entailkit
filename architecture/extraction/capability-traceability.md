# Capability traceability

[The local issue inventory](issue-inventory.json) covers 456 open issues and 1,508 associated comments. Both creation-order scans agreed on membership and update timestamps. Each entry retains the issue title, link, timestamp, comment count and route key. Follow the source link for the full contract and discussion. Keep tracker identifiers in this ignored working package.

| Source | Evaluation work | Integration impact | Retained in source | Total |
|---|---:|---:|---:|---:|
| PurRDF | 40 | 33 | 73 | 146 |
| EntailKit | 2 | 0 | 0 | 2 |
| Isotrip | 0 | 1 | 0 | 1 |
| GMEOW | 158 | 80 | 69 | 307 |

**Evaluation** identifies an executable obligation to cover or qualify. A mixed issue can also contain vocabulary or packaging work that remains in the donor. **Integration** identifies a consumer, prerequisite, fidelity or measurement constraint. **Retained** identifies work outside the extraction. One primary route per issue prevents double counting. The new ownership boundary governs any conflicting destination or compatibility guidance.

## Using the inventory

Select an entry under `issues`. Resolve `route` in `routes` for its primary package, acceptance instruction and document relative to the architecture root. Resolve that package in [packages.json](../packages.json) for prerequisites, first delivery and exclusion. The individual source acceptance criteria apply alongside the shared scenarios below. The route component `gmeow` has no package entry: its work belongs to [GMEOW's adapter](gmeow.md#gmeows-adapter).

Before moving a component, refresh open and recently closed records, diff by repository, number and update time, and inspect newly linked obligations. Split mixed requirements into source content, adapter behavior and engine behavior in the delivery record. Compare current source and the pinned consumer. Preserve unresolved acceptance even when parts have landed. Qualify using an installed caller before retiring a released path. Record evidence and completion in the owning tracker.

## Evaluation routes

| Source and issue numbers | Destination and contract | Shared acceptance |
|---|---|---|
| PurRDF 488 | [session](../contracts/results-and-alternatives.md) | Extend retained partial evaluation through closure and joins. Resume a prefix against the original generation and reject drift. |
| PurRDF 498, 1428, 1429 | [chase](../calculi/datalog-and-chase.md) | Replay each termination criterion on the exact source, schedule and combined program. Include sparse critical instances and a changing writer. |
| PurRDF 501 | [entailment](../contracts/proof-and-evidence.md) | Reuse an explanation index and check all alternate producers before certifying an irreducible justification. |
| PurRDF 686 | [sparql](../extraction/purrdf.md) | Compare historical DL requests with OWL Direct queries across ABox, TBox, RBox, existentials and named graphs. |
| PurRDF 1140, 1146 | [contract](../contracts/semantic-facets.md) | Give each executable discipline a distinct contract, caller and standards inventory. Reject incompatible operational features. |
| PurRDF 1147, 1148, 1150 | [resolution](../calculi/prolog-and-resolution.md) | Return aliased substitutions and delayed goals, advance one answer at a time and resume across SCC completion. |
| PurRDF 1149 | [kernel](../contracts/proof-and-evidence.md) | Independently verify symbolic substitutions, scope freshening and negative table completion. |
| PurRDF 1151, 1152 | [constraints](../calculi/prolog-and-resolution.md) | Check typed modes, rollback, wakeups and retained disequality under forward, tabled and ordered execution. |
| PurRDF 1153, 1154, 1155, 1156, 1157, 1158, 1159, 1160, 1161 | [prolog](../calculi/prolog-and-resolution.md) | Qualify the named ISO family or extension through the ordered interpreter with observable order, effects and errors. |
| PurRDF 1162 | [datalog](../calculi/datalog-and-chase.md) | Run arbitrary-arity positive, stratified and aggregate rules with source evidence and a separately selected well-founded interpretation. |
| PurRDF 1163, 1834 | [sparql](../extraction/purrdf.md) | Compare infer and goal operations on imported, stratified rule sets. Audit the September to December draft changes. |
| PurRDF 1164, 1165 | [entailkit](../migration/api-migration.md) | Exercise structured answers, proof inspection, cancellation and ownership through the installed facade and existing product bindings. |
| PurRDF 1166 | [entailkit](../interfaces/c.md) | Use retained C handles through next, cancellation and release. Reject stale generations. |
| PurRDF 1167 | [entailkit](../interfaces/javascript-and-wasm.md) | Run the same TypeScript session over browser WASM and native Node with exact IDs. |
| PurRDF 1168, 1169 | [unify](../calculi/classical-and-higher-order.md) | Check binder conversion and principal pattern solutions. Reject capture and preserve non-pattern residuals. |
| PurRDF 1170, 1172, 1173 | [higher-order](../calculi/classical-and-higher-order.md) | Run scoped goals and branching pre-unification with checked substitutions, proof search and explicit unfinished branches. |
| PurRDF 1171, 1430 | [kernel](../calculi/classical-and-higher-order.md) | Reconstruct the typed judgment or replay every selected sentence under the supplied finite interpretation and expose a failing assignment. |
| PurRDF 1427 | [entailment](../extraction/purrdf.md) | Select exactly six RDFS rules and compare scoped consequences and witnesses against the competency consumer. |
| PurRDF 2041 | [shacl](../execution/physical-engine.md) | Validate a large borrowed graph with an empty rule and show no redundant base materialization. |
| PurRDF 2043 | [entailment](../qualification/benchmarks.md) | Bound OWL-RL intermediates, report built-in vocabulary separately and return a governed outcome before allocation failure. |
| EntailKit 79, 80 | [shex](../extraction/purrdf.md) | Share compact imported schema plans, evaluate nested continuations and retain invocation-local proof paths. |
| GMEOW 1197, 1446, 1452, 1843, 2747, 2807 | [shacl](../extraction/gmeow.md) | Compile canonical constraints to findings, account for residue, and execute node-kind and lowered-statement counterexamples. |
| GMEOW 1203, 1433 | [ir](../representation/typed-ir.md) | Recover source roles through the three grounding seams and classify each generated view by its actual preservation. |
| GMEOW 1438, 2609, 2610, 2643, 2667, 2670, 2673, 3390 | [math](../domains/mathematics.md) | Check declared argument modes, dimensions, lifted model roles and residuals. Reject unevaluable validation inputs. |
| GMEOW 1647, 1648, 1797, 3063, 3155, 3376 | [chase](../calculi/datalog-and-chase.md) | Use one forward mechanism and certification ladder. Exercise a generative loop, counting residues, WFS updates and declared builtin modes. |
| GMEOW 1649, 2375, 2924 | [planner](../representation/neurosymbolic-input.md) | Track provider identity, recursive dependencies, topology-derived candidates, reranking and selected evidence through cache replay. |
| GMEOW 1704, 1733, 1734, 3040 | [modal](../calculi/modal-and-probabilistic.md) | Check nested typed contexts and temporal finality. Require an admitted inner theory before claiming a frame is decidable. |
| GMEOW 1711 | [constraints](../domains/mathematics.md) | Evaluate arbitrary integers under the numeric envelope and preserve exact comparisons beyond machine range. |
| GMEOW 1735, 1736, 1737, 1738, 2708, 2709, 2710, 2711, 2712, 2713, 2718, 3142, 3159, 3160, 3161, 3162 | [action](../domains/actions-and-enactment.md) | Exercise the named transition, planning or monitoring obligation on an authored workflow. Replay a perturbed trace and attribute the first divergence. |
| GMEOW 1741, 1742, 1744, 1745, 1774, 3017, 3024, 3025, 3035, 3211, 3506, 3609 | [correspondence](../domains/correspondence.md) | Check each law domain, composite premises, witness and projection loss on an installed consumer. Preserve source scope and declared comparisons. |
| GMEOW 1743 | [rewrite](../execution/optimization.md) | Check extraction and fusion against the original program including effects, complements and order. Retain the verified baseline on optimizer exhaustion. |
| GMEOW 1748, 1770, 2748, 2775, 2778, 2780, 2781, 2782, 2785, 2818, 2837, 3074 | [ir](../extraction/gmeow.md) | Account for the complete selected source, including blocked units. Attribute imported and fanned-out scopes and prove a nonvacuous slice judgment. |
| GMEOW 1749, 1757, 2815, 3554, 3557, 3608 | [gmeow](../qualification/internal-testing.md) | Exercise the actual consumer on a bounded fixture with data selection, exact findings and nonzero executed cases. |
| GMEOW 1750, 1762, 1768, 2603, 2604, 2612, 2885 | [entailkit](../migration/api-migration.md) | Run the installed product without a checkout, preserve selected targets, and distinguish malformed input, undecided evaluation and operational failure. |
| GMEOW 1751 | [kernel](../qualification/release-certification.md) | Keep native decisions in production. Bind FOF comparison to the exact emitted problem and validate transfer back independently. |
| GMEOW 1803 | [entailkit](../migration/coordinated-cutover.md) | Remove duplicate generic mechanisms and verify the new owners in each production caller. |
| GMEOW 1858, 1859, 1861, 2798 | [language](../domains/language.md) | Round trip the admitted GMN and controlled language fragments. Preserve direction, ambiguity, prior editions and declared compression losses. |
| GMEOW 2602, 2608, 2611 | [higher-order](../calculi/classical-and-higher-order.md) | Read a genuine predicate variable from typed RDF, check its derivation and export the exact theory and open obligations. |
| GMEOW 2605, 2606, 2607 | [resolution](../calculi/prolog-and-resolution.md) | Compile text and RDF to the same shared runtime while preserving procedural order and symbolic residuals. |
| GMEOW 2650, 2653, 3156 | [probability](../calculi/modal-and-probabilistic.md) | Check joint mass and conditional independence, including incomplete declarations. Bind complete claims to the certified fragment and budget. |
| GMEOW 2698, 2797, 3567 | [action](../domains/actions-and-enactment.md) | Check recorded reads, typed time and digest comparisons, trace order, missed declarations and finality. |
| GMEOW 2705, 2707, 2997 | [session](../execution/incremental-reasoning.md) | Replay an authorized scoped theory from compact inputs and invalidate exactly the dependencies changed by a delta. |
| GMEOW 2714, 2730, 3541 | [session](../execution/physical-engine.md) | Measure resource ceilings and progress at saturation. Cancel a blocked worker and exercise bounded recovery with no double charge. |
| GMEOW 2774, 2881, 2882 | [evidence](../migration/coordinated-cutover.md) | Verify binary receipt identity and retrieval after a cold production build. Compare peak memory, largest literal and installed bundle reads. |
| GMEOW 2842, 3036, 3037 | [truth](../contracts/epistemic-truth.md) | Check live scope, explicit evidence for role loss and properly attributed corrections. Silence in another graph is insufficient. |
| GMEOW 2854, 2856, 3166, 3167, 3168, 3172, 3173, 3174, 3201, 3547 | [entailment](../extraction/gmeow.md) | Check joint class and counting obligations against all related roles and individuals. Attribute every withheld graph read and datatype obstruction. |
| GMEOW 3026, 3029, 3030, 3033, 3034 | [theories](../calculi/classical-and-higher-order.md) | Check the selected BFO theory sentence by sentence, then distinguish a model, entailment, opposition, contingency and scoped validation. |
| GMEOW 3043, 3044, 3045, 3046, 3047, 3048, 3049, 3050, 3053, 3054 | [action](../domains/legal-reasoning.md) | Execute the bilingual secured-creditor case and independent RUML inputs, retaining occurrence paths, evaluation mode, interpretation and recovery evidence. |
| GMEOW 3064, 3066 | [entailment](../extraction/purrdf.md) | Check native RDF identity and six-rule competency parity without a local closure loop. |
| GMEOW 3125 | [gmeow](../interfaces/javascript-and-wasm.md) | Exercise full bundle admission, WASM validation and the installed machine consumer against the same snapshot. |
| GMEOW 3204, 3205, 3206, 3207, 3208, 3210, 3212, 3217, 3218 | [structural](../calculi/structural-and-linear.md) | Verify resource accounting independently. Use the named bounded extension to measure normalization, reconstructions and interpretation limits. |
| GMEOW 3209 | [action](../domains/actions-and-enactment.md) | Race two real snapshot proofs for one permit and replay the winning request idempotently. |
| GMEOW 3213, 3214 | [inference](../representation/neurosymbolic-input.md) | Validate a proposed legal choice or lemma, preserve model provenance and compare checked yield against a symbolic baseline. |
| GMEOW 3215 | [truth](../contracts/epistemic-truth.md) | Merge compatible positive and negative evidence under reordering and duplicates. Separate incompatible contexts. |
| GMEOW 3216, 3219 | [distributed](../execution/distributed.md) | Check cross-process handoff, stale attempts and measured placement against a deterministic baseline. |
| GMEOW 3333 | [evidence](../representation/identity-and-occurrences.md) | Perturb source layout and scheduling while preserving semantic witness selection and distinct engine provenance. |

## Source status

Treat source inspection, observed fixture behavior and completeness proofs as different evidence grades. The [PurRDF inventory](purrdf.md) and [GMEOW inventory](gmeow.md) distinguish visible implementations from remaining work. The [grounding index](grounding.md) maps the full design set to obligations.

[Architecture index](../README.md)
