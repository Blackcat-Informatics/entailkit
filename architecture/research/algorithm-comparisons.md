# Algorithm comparisons

Compare candidates against the same question, assumptions, evidence grade, inputs and aggregate budget. Choose by measured verified yield. Report the four-part cost of the [optimization strategy](../execution/optimization-strategy.md) for every row: search work, logging work, certificate bytes and checking work. Include preprocessing and proof reconstruction in the comparison.

## Comparisons to run

Where the donor engine implements the problem, the reference is that implementation as read from its source. Elsewhere the reference is the simplest exact method.

| Problem | Reference | Candidate to test | Failure to detect |
|---|---|---|---|
| Relation storage | Arity fixed at three or four, 64-bit ids at full width, 56 to 64 bytes per row | Any-arity column batches with block-width ids and one annotation column | A format ceiling at 2^32 rows, or a batch format that differs by target |
| Selective and cyclic joins | Row-at-a-time materializing joins under a static greedy plan, with leapfrog joins only over subject and object cycles | Semijoin-first plans with backjumping and no-goods, and trie joins for cyclic cores | Index overhead, Cartesian blowup, loss of multiplicity |
| Join admission | No cardinality model | Certified bounds from norms of degree sequences | Admitted work above its bound, or a bound with no checkable dual |
| Recursive deletion | One chosen proof per row, serial maintenance and a whole-rule rerun for negation | Signed deltas, counting and selective rederivation | Self-sustaining cycles after support removal |
| Convergence | Stop at the first empty delta | Stop when internal state stops changing | An early stop that disagrees with a rebuild |
| Certificate shape | Proofs as string facts checked against the base facts and the final model | Ordered, hinted derivation graphs and closure certificates | A checker that searches, or a proof tree that grows with sharing |
| Equality | `owl:sameAs` axiomatized, up to cubic growth per class | A union-find relation that records a reason for each union | A merged class with no replayable reason |
| Existential rules | Checked restricted chase | Stronger criteria and source partitions | Changing writers or an unjustified termination claim |
| Symbolic answers | Iterated grounding and an alternating fixpoint over string-keyed tables | Tables as completed relations with subsumptive retrieval and delayed obligations | Captured variables and premature negative completion |
| Conflict-driven search | Chronological backtracking with no learning or caching | One proof-producing learning core with hinted steps | A technique whose proof steps are unsound or missing |
| Model counting | Exact finite enumeration | Exact component caching with decisions from a tree decomposition and a checked diagram | A count from a probabilistic cache, or a certificate that costs more than the search |
| Higher order | Focused reference search | Fragment routing, then lambda-superposition with bounded unification | Unsupported axioms and unjustified standard models |
| Higher-order fixpoints | Enumerated function spaces on tiny domains | Translation of definite clauses, type saturation and table-free top-down search | Disagreement with the enumerated standard model |
| Correspondence optimization | Original typed plan | Equality saturation over relations, sharing and physical fusion | Lost complements or observable order |
| Probability | Exact finite enumeration | Elimination and compiled decision diagrams | Correlated evidence counted twice |
| Ambiguity | Enumerated interpretations | Packed shared choice diagrams | Impossible combinations and invented exhaustiveness |
| Minimum gap | Exhaustive finite edits | Hitting sets and certificate-producing branch and bound | Cheapest candidate accepted without checking admissibility |
| Substructural proofs | Exhaustive switchings | Equivalent graph test and unification nets | Lost resource ports or answer witnesses |
| Algebra | Direct low-dimensional expansion | Sparse blades, checked transforms and tensor blocks | Sign, metric, basis and roundoff errors |
| Hot primitives | Safe scalar code shaped to vectorize | An audited native form with run-time dispatch | Bytes that differ from the safe definition, or a gain confined to one machine |
| Parallel evaluation | One task per rule with a serial commit | Morsels over shared immutable batches with a partition count fixed by the request | Bytes that depend on the worker count |
| Placement | Deterministic locality | Learned placement over eligible workers | Faster scheduling at the expense of verification or fairness |

Stratify by cold and warm use, skew, degree, graph density, interpretation coupling and evidence volume. Record where each candidate wins or loses. Use the simplest qualified strategy when workload data cannot discriminate. No device, solver or learned strategy becomes mandatory without a separate capability justification.

## Comparisons run

A comparison that has run stays in the table above until its result promotes or refuses the candidate.

| Problem | Result | Record |
|---|---|---|
| Relation storage | Keep the baseline. The batch store takes fewer steps and fewer bytes for a row on every input. Its median elapsed time is lower on nine inputs and 0.25 percent higher on the deep input at arity 5, and its advantage on the deep inputs does not repeat from one invocation to the next. The evaluator reads the batch store, and the choice of store stays open. | [Storage comparison](../execution/physical-engine.md#storage-comparison) |
| Certificate shape | Keep the baseline. The ordered form checks in at most 0.105 of the evaluation steps with no cycle check. The unordered graph takes more checking steps on every input, and the tree takes more wherever it is built on an input that shares a step. Two clauses fail. The kernel looks the scope of each claim up in the set of the scopes that a request selects, which can grow with the theory. On the inputs that share no step the tree takes fewer bytes, because its bytes leave out the premise numbers. | [Derivation form comparison](../contracts/proof-and-evidence.md#derivation-form-comparison) |
| Provenance for each fact | Refuse a rule and a least height stored with each fact. Every explanation built from them is of least height, but on the layered inputs an evaluation takes 1.38 to 1.51 times the steps of one without provenance and a withdrawal 3.4 to 19 times, where the bound is 1.3. Explanations are computed on request | [Provenance columns](../contracts/proof-and-evidence.md#provenance-columns) |

## Published evidence

Each row is a published measurement that motivates a strategy. It is a hypothesis about this engine until an [engineering comparison](engineering-comparisons.md) confirms it. A row marked read was read in the source's own text. A row marked lead rests on an abstract, a snippet or a secondary report, and the [source register](sources.json) records which.

| Strategy | Published result | Status |
|---|---|---|
| Certificate first | On one competition's unsatisfiable instances a solver that emits hints falls from 170 solved to 166 once its proofs are checked, and that year's winner falls from 164 to 138, so [certification reorders the field](https://kfazekas.github.io/papers/PollittFleuryFazekasFroleyksSchidlerSchreiberBiere-SAT26.pdf) | Read |
| Certificate first | Producing and checking a hinted proof costs [30% over solving](https://doi.org/10.4230/LIPIcs.SAT.2023.21), against 125% and 180% for two formats whose checker must search | Read |
| Certificate first | A checker that must search ran at a [median of 42.94 times the solving time](https://arxiv.org/abs/2511.10273) for one optimization family | Read |
| Certificate first | Ordered derivation graphs take [564 KB and 0.1 s where proof trees take 53 MB and 2.7 s](https://doi.org/10.4230/LIPIcs.ITP.2025.36) for 5,050 facts, and 12 KB against 313 MB in an exponential case | Read |
| Certificate first | A rule number and a proof height per fact cost [1.27 times the run time on average](https://arxiv.org/abs/1907.05045) | Lead |
| Certificate first | One proof stream per worker scales to thousands of cores at about [1.66 MiB of proof per second per thread](https://doi.org/10.4230/LIPIcs.SAT.2026.17), with one proof of 2 TiB for a small formula | Read |
| One relational store | A Rust engine that interprets over sorted columns [beat a compiled engine on one ontology benchmark](https://proceedings.kr.org/2024/70/kr2024-0070-ivliev-et-al.pdf), and its WebAssembly build ran 1.6 to 2.0 times slower than its native build | Read |
| Bounds first | A linear program over degree-sequence norms gives a guaranteed bound in [0.36 to 0.49 ms per sub-query](https://arxiv.org/abs/2502.05912) from 0.04 to 3.62 MB of statistics, where one system's estimate is low by 7 to 8 orders of magnitude on cyclic queries and another's is high by more than 12 | Read |
| Bounds first | Linear recursion over a stable semiring converges in a [polynomial number of naive rounds](https://arxiv.org/abs/2311.17664), where earlier bounds were exponential | Read |
| Robust plans | A nested semijoin plan evaluated a column at a time [improved 85.3% of 1,849 queries](https://arxiv.org/abs/2411.04042), by up to 62.5 times | Read |
| Robust plans | Backjumping with no-goods [never uses more probes than a hash join](https://arxiv.org/abs/2403.01631) on the same plan, and ran about 10% faster on average and at worst 20% slower | Read |
| Robust plans | On one ontology benchmark a columnar worst-case optimal join took [17.65 s where a hand-tuned binary plan took 14.73 s](https://github.com/frankmcsherry/blog/blob/master/posts/2025-11-21.md), and an arbitrary binary plan was stopped after half an hour at about 40 GB | Read |
| Robust plans | One engine that runs binary and worst-case optimal joins in hash-based and sort-based forms reports gains of [up to 3.1 and 4.8 times](https://arxiv.org/abs/2505.19918) over two worst-case optimal implementations, 1.5 and 1.4 times on average | Read |
| Robust plans | Re-planning between rounds from observed sizes is reported at [large gains on unoptimized programs](https://arxiv.org/abs/2312.04282) | Lead |
| Relations by law | Transitive closure over a union-find relation is about [10 times faster with up to 30 times less memory](https://doi.org/10.1145/3622840) than over tuples | Read |
| Higher-order routing | Positive Datalog of order k captures [(k − 1)-fold exponential time](https://arxiv.org/abs/1907.09820) on ordered databases, so the tower is a lower bound | Read |
| Higher-order routing | For higher-order constrained Horn clauses, [standard, Henkin, monotone and continuous satisfiability coincide](https://arxiv.org/abs/1902.10396), and over a compact background the first-order translation preserves satisfiability | Read |
| Higher-order routing | A [table-free top-down procedure](https://arxiv.org/abs/2606.02394) for linear stratified programs uses one exponential less memory than bottom-up evaluation | Read |
| Higher-order routing | Order reduction costs [one exponential per order](https://arxiv.org/abs/2105.01861), linear in the program when type arity and automaton size are bounded | Read |
| Higher-order routing | Eight competition solvers for quantified Boolean formulas were [disqualified for wrong answers](https://arxiv.org/abs/2611.18169) in one year | Read |
| Incremental by construction | Stopping at the first empty output delta is [unsound in naturally arising cases](https://arxiv.org/abs/2610.00530), and stopping on stable internal state is sound for every circuit and complete for Datalog | Read |
| Equality and rewriting | Named slots need [at most 214 e-nodes and 0.22 s where indices need 1,827 thousand e-nodes and 52 s](https://steuwer.info/files/publications/2025/PLDI-Slotted-E-Graphs.pdf), and cost 2.7 times the memory and 7.8 times the time where no binder occurs | Read |
| Equality and rewriting | Greedy explanations average [72.8% of a solver's proof size](https://arxiv.org/abs/2209.03398) with no asymptotic overhead, and minimal ones are NP-complete | Read |
| Equality and rewriting | A scaffold of learned facts costs [5% to 10% of run time](https://drops.dagstuhl.de/entities/document/10.4230/LIPIcs.CP.2024.11), and trimming removes 20% to 90% of it | Read |
| Equality and rewriting | Subsumptive retrieval from tables is reported to [derive no more than magic sets](http://logicprogramming.stanford.edu/readings/tekle.pdf) | Lead |
| Conflict-driven search | A safe Rust port of a leading solver reports a [geometric mean of 1.04](https://github.com/orkait/xsat/blob/main/docs/benchmarks.md) on eight instances, one run each, by its own measurement | Read |
| Conflict-driven search | Logging costs [2.6% to 9.7% at the median](https://drops.dagstuhl.de/storage/00lipics/lipics-vol340-cp2025/html/LIPIcs.CP.2025.21/LIPIcs.CP.2025.21.html), and checking runs from 0.54 to 1.43 times solving at the median and up to 338 times at worst | Read |
| Conflict-driven search | Choosing a grounding method per rule from a size estimate solves [566 and 710 of 1,000 grounding-heavy instances](https://arxiv.org/abs/2507.17493) where the two standard grounders it builds on solve 218 and 281 | Read |
| Conflict-driven search | A theory solver whose modules only add clauses is [13,612 lines against 519,367](https://arxiv.org/abs/2611.05668). With proof production it solved 73.7% of one verifier's queries where two reference solvers solved 66.5% and 69.8%, 83.0% of a second set against 91.8% and 88.4%, and 56.7% of a third against 97.7% and 54.9% | Read |
| Counting | A certified counting pipeline costs a [median of 12.5 times the compile time](https://arxiv.org/abs/2501.12906) and fully verifies 111 of 123 problems, measured with its prototype checker and not the formally verified one | Read |
| Proof search | A strategy schedule solves [2,642 of 3,914 problems where the best single strategy solves 2,094](https://easychair.org/publications/preprint/Vg63/open), and fixing clausification at its default loses 102 problems where fixing unification depth loses 20 | Read |
| Proof search | Deferring first-order unification cuts solved problems [from 430 to 238](https://arxiv.org/abs/2403.04775) | Read |
| Proof search | Recording minimal data per inference costs [0.6% on average](https://arxiv.org/abs/2503.15541), generating and writing the proof adds 28.0%, and the median proof checks in 0.01 s | Read |
| Proof search | Reconstruction by tactics validates [85% of full first-order proofs](https://arxiv.org/abs/2603.26342) | Read |
| Proof search | Greedy schedule construction is [within about 1% of optimal](https://arxiv.org/abs/2403.12869) | Read |
| Proof search | A learned clause selector spends [39% of instructions to gain 17.8%](https://arxiv.org/abs/2503.07792) | Read |
| Machine fit | Tail-call dispatch is [1.5 to 2 times faster natively and 1.2 to 4.6 times slower in WebAssembly](https://www.mattkeeter.com/blog/2026-04-05-tailcall/) than a match loop | Read |
| Machine fit | On unpacking, autovectorized scalar code is [4.3 to 7.3 times a naive loop](https://ceur-ws.org/Vol-3462/ADMS5.pdf), and hand-written AVX2 intrinsics add 1.2 to 2.4 times on x86 and hand-written NEON intrinsics 0.7 to 2.3 times on Arm | Read |
| Machine fit | Removing all explicit vector code from a production columnar engine costs [4% on a standard query suite](https://ceur-ws.org/Vol-3462/ADMS5.pdf) and 24.9% on its worst query | Read |
| Machine fit | A columnar Datalog engine reaches [38 times on 64 threads](https://arxiv.org/abs/2511.00865) for transitive closure | Read |
| Machine fit | One RDF engine with 8-byte identifiers is reported at [24 bytes per triple per order](https://docs.qlever.dev/use-cases/) | Lead |
| Machine fit | Link-time, profile-guided and post-link optimization are reported at [7.7%, 19.8% and 24.7% cumulative](https://android-developers.googleblog.com/2023/12/faster-rust-toolchains-for-android.html) on one large Rust toolchain | Lead |
| Machine fit | Interleaved probing with software prefetch is reported at [up to 2.8 times](http://www.vldb.org/pvldb/vol9/p252-kocberber.pdf) when a table exceeds the cache | Lead |

A published gain does not transfer by citation. These results come from other languages, other hardware and other workloads, and none has been reproduced here.

[Architecture index](../README.md)
