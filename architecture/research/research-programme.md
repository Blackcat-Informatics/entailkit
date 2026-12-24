# Research programme

Optimize the frontier of checkable knowledge obtained under comparable resources. Establish reproducible baselines first. Keep every experiment usable through a real operation.

## Near term

Each experiment below admits one part of the [optimization strategy](../execution/optimization-strategy.md) under the [admission rules](experimental-admission.md). It states the hypothesis a result can disprove, and it is grouped by the [delivery](../migration/delivery-sequence.md) whose consumer it needs. Measure native hosts first. Record the WebAssembly ratio beside each result, where it gates correctness only. The [algorithm comparisons](algorithm-comparisons.md) hold the published figures that the hypotheses cite.

### First Datalog unit

| Experiment | Hypothesis to disprove |
|---|---|
| Ordered, hinted derivation certificates | A step with a rule identifier, premise indices and a substitution checks with no index lookup, and checking stays under 0.2 times search work |
| Two-integer provenance | A rule identifier and a height per fact cost at most 1.3 times the work and still yield a valid minimal-height graph after a withdrawal |
| Closure certificates | Non-entailment and completion are certified for less than one semi-naive round |
| Batch column store | Any-arity batches with block-width ids beat the donor's row-at-a-time join in work and in bytes per row |
| Width follows the data | Block-width ids keep a relation of 2^31 rows at or under 4 bytes per stored id, pass 2^32 rows with no format change, and hold 10^9 triples in at most 12 bytes per triple per order |
| Certified cardinality bounds | A bound for a body of up to 8 atoms costs under 1 ms, its dual checks, and admitted work never exceeds it |
| Robust plan shapes | Deferred expansion cuts peak intermediates at least 10 times on cyclic rules and costs at most 10% on acyclic ones, and worst-case optimal joins cost about 20% as insurance |
| Bounded demand | Demand restricted to acyclic components keeps the gain and avoids the regression through recursion |
| Convergence detection | A fuzzer finds a stratified program where stopping at the first empty delta disagrees with a rebuild, and the state-fixpoint rule never does |
| Declared inputs | Append-only declarations cut resident index memory at least 30% on insert-only sessions |
| Batch certificates | A certificate for one update batch is at least 10 times smaller and faster than certifying again, and is accepted exactly when a rebuild agrees |
| Check-free primitives | The inner loop of each primitive has no bounds-check branch and vectorizes at each native microarchitecture level and with WebAssembly vector instructions |
| Deterministic hashing | The in-house table is within 10% of the standard map, and results are byte-identical across targets |
| Peak memory | Peak memory during fixpoint and compaction stays within 1.5 times the final store size |
| Audited primitive admission | Native forms of block unpacking, sorted-set intersection and filtering, tried in that order, each cut the calling operator's cycles at least 1.2 times against the safe definition at identical bytes and work counts. Prefetched probing is tried only after sorted probe batches are measured in safe code |
| Audited primitive assurance | Every seeded fault in a primitive is caught by the differential corpus or the undefined-behaviour interpreter, vectors built from array elements compile to single loads, and the dependency closure of the kernel contains no audited package |

### First RDFS consumer

| Experiment | Hypothesis to disprove |
|---|---|
| Equality by union-find | A proof-producing union-find for `owl:sameAs` removes the cubic growth of the axiomatized form at equal answers and checked proofs |
| Facts as identities | Interned triple terms with a cyclic index serve RDF 1.2 joins in fewer bytes than permutation indexes |

### Rule execution

| Experiment | Hypothesis to disprove |
|---|---|
| Iteration budgets | Bounds from a stable semiring give a usable prior budget for linear strata |
| Relational e-matching | Join-based matching takes at most a third of a backtracking matcher's work on multi-atom patterns at 10^5 e-nodes, and at most 1.5 times on single-atom patterns |
| Sort-merge rebuild | Rebuilding only dirty classes stays under 30% of saturation work |
| Union justifications | Scaffold logging costs at most 10% at the median, and checking a greedy explanation costs at most half of search |
| Tables as relations | Subsumptive retrieval over completed batches derives no more tuples than magic sets, and goal-directed and bottom-up runs share one table |
| Budgeted saturation | A memory budget reaches the unscheduled extracted cost with at least 5 times fewer peak e-nodes |
| Match-loop machine | Superinstructions and batching bring the match-loop machine within 1.2 times a tail-call machine natively, measured on a nightly toolchain outside the workspace |

### RDF reasoning and validation

| Experiment | Hypothesis to disprove |
|---|---|
| Safe learning core | The core is within 1.15 times a leading C solver natively on at least 50 instances |
| Hinted proof stream | Hint emission plus the kernel adds at most 40% over solving, and a million mutated proofs yield no acceptance |
| Proof-carrying inprocessing | Each pass lowers the four-part cost on its own, and a pass that adds more checking than it saves search is refused |

### Canonical logic

| Experiment | Hypothesis to disprove |
|---|---|
| Pseudo-Boolean checking budget | Hints and trimming keep checking within 3 times solving at the median and 15 times at the 95th percentile |
| Estimated grounding | A choice per rule from the certified bound solves at least twice the standard grounder's count on grounding-heavy sets and loses at most 1% elsewhere |
| Certified exact counting | Exact cache keys and decisions from a tree decomposition solve at least 85% of the leading counter's set, and the certificate pipeline totals at most 6 times compile work against a published median of 12.5 |

### Logic expansion

| Experiment | Hypothesis to disprove |
|---|---|
| Definite-clause route | A brute-force oracle for standard semantics and the first-order translation agree on every query for random positive fourth-order programs up to domain size 3 |
| Top-down linear fragment | Goal overwriting with no stored model keeps peak memory one exponential below bottom-up materialization for domain sizes 2 to 4, and the time it costs is recorded |
| Backward type saturation | Explored type sets are orders of magnitude smaller than the monotone function spaces |
| Order reduction and defunctionalization | Output grows linearly in rule count at fixed arity and is bounded by closure sites |
| Three-valued bounds | Depth-bounded iteration settles most corpus queries before exact evaluation ends |
| Relation-quantifier search | Counterexample-guided search with kernel-checked witnesses beats enumeration on finite domains |
| Slot binders | Slots cut explanation bytes at least 40% on binder-heavy goals, and routing keeps binder-free goals at the first-order cost |
| Bounded unification | Deferral at a bound solves at least 5% more than complete enumeration at equal fuel, and three bounds cover 98% of what enumeration solves |
| First-order fast path | Higher-order mode solves within 1% of first-order mode on first-order problems |
| Proof steps and an iterative kernel | Recording the rule, the parents and minimal data adds at most 5% mean fuel, writing the proof on request adds at most 25%, the median check is at most 5% of search, and no proof overflows a call stack on any target |
| Greedy fuel schedules | A greedy cover over at least 500 strategies reaches 99% of optimal coverage and replays identically |
| Finite countermodels | Search to cardinality 4 with checked evaluation certifies at least half of the countersatisfiable set |
| Order profile | In at least 90% of proofs no variable above order two is bound outside the pattern fragment |

### Scale

| Experiment | Hypothesis to disprove |
|---|---|
| Granted parallelism | With a partition count fixed by the request, native workers over shared immutable batches return the single-worker bytes at every count from 1 to 64, with at least 0.6 N speedup to 16 workers. Instance shards return the same bytes in WebAssembly |
| Spilled runs | Spilling immutable runs through the host capability at twice the granted memory costs at most 1.5 times the in-memory cycles at identical bytes, and no partition larger than the grant fails the run |
| Host build and allocator | Link-time, profile-guided and post-link optimization of the command are each measured alone and together cut cycles per answer at least 15% at identical work counts. With reused arenas the allocator changes cycles by at most 3% |

## What the project must invent

The surveyed literature has no prior work for these. Each is an experiment, and a result worth publishing if it succeeds.

1. Certificates for tabling completion, stratified-negation closure and chase termination that a kernel checks in one pass.
2. A certificate for an incremental result, checked per batch.
3. Admission of reasoning work against a certified cardinality bound.
4. Maintenance under existential rules, and deletion from an e-graph.
5. An exact fourth-order engine that routes by fragment and labels the semantics of each answer.
6. Proof-search and binder techniques for orders above two. Every measured system stops at general higher-order logic without an order profile.
7. Exact counting whose certificate checks within a stated multiple of the counting work.

## Broader research

- Fuse incremental Datalog, scoped equality and proof provenance. Compare how much can be shared before contextual reasoning requires separation.
- Combine packed interpretations with query-driven evaluation. Measure how often a legal or linguistic consequence can be settled without enumerating all readings.
- Develop reusable proof and justification sessions for updates, leave-one-out explanations and minimum repairs. Measure the cost of invalidation, especially with defeat and negative dependencies.
- Explore typed fragment selection over a large canon. Require evidence for the irrelevance of excluded units before a consistency claim.
- Use one search over missing premises, distinguishing observations and permitted changes in interpretation. Return certified cost intervals and undominated trade-offs as more resources arrive.
- Explore compositional certificates for rewriting, correspondence, resource use and distributed proof. Evaluate proof nets and interaction-net normalization against checked derivation DAGs.
- Study finite modal frames coupled to probabilistic and nonmonotone theories. Isolate tractable intersections rather than extrapolating a fragment's complexity.
- Compare learned scheduling with symbolic fairness and expected decision value. Evaluate calibration on held-out domains and under distribution shift. Prioritize discriminating information when raw proof growth gives no decision benefit.
- Evaluate mixed symbolic and numerical proofs for Clifford operations, symplectic dynamics and differential reasoning. Seek smaller exact witnesses for otherwise expensive calculations.
- Study distributed reasoning over temporal legal dependencies and large mathematical libraries. Measure verified throughput after replay, communication, cancellation, duplicated work and evidence storage.

## Publication criteria

Publish the exact fragment, question, domain assumptions, data provenance, baseline, negative results, observed advantage and verification limits. Separate measured gains from conjectures. Use the [experimental admission rules](experimental-admission.md) to decide which approaches can become default execution paths.

[Architecture index](../README.md)
