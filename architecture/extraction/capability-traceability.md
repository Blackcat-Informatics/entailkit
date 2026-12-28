# Capability traceability

Each row links a source requirement to the contract that governs it.
The [capability inventory](capability-inventory.json) records the inspected
source revisions and the acceptance criteria for each row. A route assigns
responsibility. It makes no claim about implementation or qualification.

## Using the inventory

1. Look up the capability by name in `routes`. Read the acceptance criteria
   and the contract at `document`, relative to the architecture root.
2. Look up the component in [packages.json](../packages.json) for its
   prerequisites and exclusions. The `gmeow` component denotes
   [GMEOW's adapter](gmeow.md#gmeows-adapter). A null component leaves
   the work with its source.
3. Check the current source, its governing documents and its open and
   recently closed issues. Record the affected callers, changes since
   the inspected revision and outstanding obligations in the owning tracker.
   Keep source content, adapter behavior and evaluation distinct.
4. Test the installed caller against the pinned consumer. Apply the
   [removal test](../migration/coordinated-cutover.md#removal-test) to
   every operation before retiring a released path.

## Evaluation routes

Qualify each executable obligation through the component that owns it.

| Source | Capability | Contract |
|---|---|---|
| PurRDF | Partial results | [session](../contracts/results-and-alternatives.md) |
| PurRDF | Termination evidence | [chase](../calculi/datalog-and-chase.md) |
| PurRDF | Description logic queries | [sparql](../extraction/purrdf.md) |
| PurRDF | Imported rules | [sparql](../extraction/purrdf.md) |
| PurRDF | OWL RL memory | [entailment](../qualification/benchmarks.md) |
| EntailKit | ShEx proof paths | [shex](../extraction/purrdf.md) |
| GMEOW | Canonical constraints | [shacl](../extraction/gmeow.md) |
| GMEOW | Lifted models | [math](../domains/mathematics.md) |
| GMEOW | Evidence selection | [planner](../representation/neurosymbolic-input.md) |
| GMEOW | Correspondence laws | [correspondence](../domains/correspondence.md) |
| GMEOW | Source coverage | [ir](../extraction/gmeow.md) |
| GMEOW | Consumer fixtures | [gmeow](../qualification/internal-testing.md) |
| GMEOW | Installed commands | [entailkit](../migration/api-migration.md) |
| GMEOW | Execution ownership | [entailkit](../migration/coordinated-cutover.md) |
| GMEOW | Language round trips | [language](../domains/language.md) |
| GMEOW | Probability | [probability](../calculi/modal-and-probabilistic.md) |
| GMEOW | Trace replay | [action](../domains/actions-and-enactment.md) |
| GMEOW | Correction evidence | [truth](../contracts/epistemic-truth.md) |
| GMEOW | Counting restrictions | [entailment](../extraction/gmeow.md) |
| GMEOW | BFO models | [theories](../calculi/classical-and-higher-order.md) |
| GMEOW | Legal reasoning | [action](../domains/legal-reasoning.md) |
| GMEOW | RDFS rule selection | [entailment](../extraction/purrdf.md) |

## Integration routes

Preserve each consumer requirement across the adapter boundary.

| Source | Capability | Contract |
|---|---|---|
| PurRDF | Numeric promotion | [math](../domains/mathematics.md) |
| PurRDF | Borrowed views | [relations](../execution/physical-engine.md) |
| PurRDF | Scale limits | [session](../qualification/benchmarks.md) |
| PurRDF | Host diagnostics | [entailkit](../interfaces/rust.md) |
| PurRDF | Graph selection | [sparql](../qualification/internal-testing.md) |
| Isotrip, PurRDF | RDF interchange | [rdf](../representation/rdf12.md) |
| PurRDF | Shape arguments | [shacl](../extraction/purrdf.md) |
| GMEOW | Product diagnostics | [core](../interfaces/rust.md) |
| GMEOW | Persisted identity | [rdf](../representation/rdf12.md) |
| GMEOW | Bundle consumption | [session](../qualification/benchmarks.md) |
| GMEOW | Mathematical domains | [math](../domains/mathematics.md) |
| GMEOW | Rollback readers | [gmeow](../migration/coordinated-cutover.md) |
| GMEOW | Workflow receipts | [action](../domains/actions-and-enactment.md) |
| GMEOW | Mapping commitments | [correspondence](../domains/correspondence.md) |
| GMEOW | Tool protocols | [entailkit](../interfaces/agent-tools.md) |

## Retained routes

Keep these services with their source. Reassess a service when a caller needs new evaluation or integration behavior.

| Source | Capability | Contract |
|---|---|---|
| PurRDF | PurRDF services | [consumer](../extraction/consumers.md) |
| GMEOW | GMEOW services | [consumer](../extraction/consumers.md) |

## Qualification cases

A contract can require more than one test through the same caller.
Keep these cases in the qualification of each component, including when
its source has finished its part.

| Source | Contract | Case |
|---|---|---|
| PurRDF | [entailment](../contracts/proof-and-evidence.md) | Reuse an explanation index and check all alternate producers before certifying an irreducible justification. |
| PurRDF | [contract](../contracts/semantic-facets.md) | Give each executable discipline a distinct contract, caller and standards inventory. Reject incompatible operational features. |
| PurRDF | [resolution](../calculi/prolog-and-resolution.md) | Return aliased substitutions and delayed goals, advance one answer at a time and resume across SCC completion. |
| PurRDF | [kernel](../contracts/proof-and-evidence.md) | Independently verify symbolic substitutions, scope freshening and negative table completion. |
| PurRDF | [constraints](../calculi/prolog-and-resolution.md) | Check typed modes, rollback, wakeups and retained disequality under forward, tabled and ordered execution. |
| PurRDF | [prolog](../calculi/prolog-and-resolution.md) | Qualify the named ISO family or extension through the ordered interpreter with observable order, effects and errors. |
| PurRDF | [datalog](../calculi/datalog-and-chase.md) | Run arbitrary-arity positive, stratified and aggregate rules with source evidence and a separately selected well-founded interpretation. |
| PurRDF | [entailkit](../migration/api-migration.md) | Exercise structured answers, proof inspection, cancellation and ownership through the installed facade and existing product bindings. |
| PurRDF | [entailkit](../interfaces/c.md) | Use retained C handles through next, cancellation and release. Reject stale generations. |
| PurRDF | [entailkit](../interfaces/javascript-and-wasm.md) | Run the same TypeScript session over browser WASM and native Node with exact IDs. |
| PurRDF | [unify](../calculi/classical-and-higher-order.md) | Check binder conversion and principal pattern solutions. Reject capture and preserve non-pattern residuals. |
| PurRDF | [higher-order](../calculi/classical-and-higher-order.md) | Run scoped goals and branching pre-unification with checked substitutions, proof search and explicit unfinished branches. |
| PurRDF | [kernel](../calculi/classical-and-higher-order.md) | Reconstruct the typed judgment or replay every selected sentence under the supplied finite interpretation and expose a failing assignment. |
| PurRDF | [entailment](../extraction/purrdf.md) | Select exactly six RDFS rules and compare scoped consequences and witnesses against the competency consumer. |
| PurRDF | [shacl](../execution/physical-engine.md) | Validate a large borrowed graph with an empty rule and show no redundant base materialization. |
| GMEOW | [ir](../representation/typed-ir.md) | Recover source roles through the three grounding seams and classify each generated view by its actual preservation. |
| GMEOW | [chase](../calculi/datalog-and-chase.md) | Use one forward mechanism and certification ladder. Exercise a generative loop, counting residues, WFS updates and declared builtin modes. |
| GMEOW | [modal](../calculi/modal-and-probabilistic.md) | Check nested typed contexts and temporal finality. Require an admitted inner theory before claiming a frame is decidable. |
| GMEOW | [constraints](../domains/mathematics.md) | Evaluate arbitrary integers under the numeric envelope and preserve exact comparisons beyond machine range. |
| GMEOW | [action](../domains/actions-and-enactment.md) | Exercise the named transition, planning or monitoring obligation on an authored workflow. Replay a perturbed trace and attribute the first divergence. Race two real snapshot proofs for one permit and replay the winning request idempotently. |
| GMEOW | [rewrite](../execution/optimization.md) | Check extraction and fusion against the original program including effects, complements and order. Retain the verified baseline on optimizer exhaustion. |
| GMEOW | [kernel](../qualification/release-certification.md) | Keep native decisions in production. Bind FOF comparison to the exact emitted problem and validate transfer back independently. |
| GMEOW | [higher-order](../calculi/classical-and-higher-order.md) | Read a genuine predicate variable from typed RDF, check its derivation and export the exact theory and open obligations. |
| GMEOW | [resolution](../calculi/prolog-and-resolution.md) | Compile text and RDF to the same shared runtime while preserving procedural order and symbolic residuals. |
| GMEOW | [session](../execution/incremental-reasoning.md) | Replay an authorized scoped theory from compact inputs and invalidate exactly the dependencies changed by a delta. |
| GMEOW | [session](../execution/physical-engine.md) | Measure resource ceilings and progress at saturation. Cancel a blocked worker and exercise bounded recovery with no double charge. |
| GMEOW | [evidence](../migration/coordinated-cutover.md) | Verify binary receipt identity and retrieval after a cold production build. Compare peak memory, largest literal and installed bundle reads. |
| GMEOW | [gmeow](../interfaces/javascript-and-wasm.md) | Exercise full bundle admission, WASM validation and the installed machine consumer against the same snapshot. |
| GMEOW | [structural](../calculi/structural-and-linear.md) | Verify resource accounting independently. Use the named bounded extension to measure normalization, reconstructions and interpretation limits. |
| GMEOW | [inference](../representation/neurosymbolic-input.md) | Validate a proposed legal choice or lemma, preserve model provenance and compare checked yield against a symbolic baseline. |
| GMEOW | [truth](../contracts/epistemic-truth.md) | Merge compatible positive and negative evidence under reordering and duplicates. Separate incompatible contexts. |
| GMEOW | [distributed](../execution/distributed.md) | Check cross-process handoff, stale attempts and measured placement against a deterministic baseline. |
| GMEOW | [evidence](../representation/identity-and-occurrences.md) | Perturb source layout and scheduling while preserving semantic witness selection and distinct engine provenance. |
| GMEOW | [shacl](../extraction/gmeow.md) | Keep product schema output and result grading, verify the prepared execution boundary. |
| GMEOW | [language](../domains/language.md) | Use a pinned notation edition. Distinguish a reproducible reading from a language quality assessment. |

## Source status

Treat source inspection, observed fixture behavior and completeness proofs as different evidence grades. The [PurRDF inventory](purrdf.md) and [GMEOW inventory](gmeow.md) distinguish visible implementations from remaining work. The [grounding index](grounding.md) maps the full design set to obligations.

[Architecture index](../README.md)
