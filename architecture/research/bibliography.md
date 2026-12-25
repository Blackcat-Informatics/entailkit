# Research and standards register

Use these sources to identify semantics, candidate algorithms and comparison limits. An algorithm paper supplies a hypothesis to test. The release record must supply independent evidence about the implementation.

## Truth and composition

The [source register](sources.json) records which passages support the
[assessment](foundations.md). The survey `truth-and-composition` covers the
logic and `guidance-and-evidence` covers proposals, disagreement and
benchmarks. A reading establishes neither implementation quality nor
priority. Treat unverified originals as leads.

| Question | Starting points | Boundary to test |
|---|---|---|
| What does combining logics buy? | [LogiKEy](https://arxiv.org/abs/1903.10187), [reactive multi-context systems](https://arxiv.org/abs/1609.03438) | Compare an embedding, an explicit bridge and independent execution under the same budget. |
| Can conflict survive quantification? | [Standpoint EL](https://www.ijcai.org/proceedings/2023/0363.pdf), [Belnapian modalities](https://arxiv.org/abs/1608.06084), [supervaluational truth](https://arxiv.org/abs/2503.15007) | Distinguish universal opposition from opposition to a universal. The supervaluational truth paper treats a truth predicate over arithmetic and no conflicting readings. The [historical supervaluation paper](https://doi.org/10.1007/BF00485047) remains a lead. |
| Which explanations survive? | [Paraconsistent abduction](https://arxiv.org/abs/2408.07287), [repair semantics](https://arxiv.org/abs/2605.01341), [inconsistent databases](https://arxiv.org/abs/2303.05264) | Retaining a contradiction and quantifying over consistent repairs can answer different questions. The database source compares query answers and gives no explanations. |
| Which sources are possible? | [Tree lenses](https://www.cis.upenn.edu/~bcpierce/papers/lenses-toplas-final.pdf), [relational lenses](https://www.cis.upenn.edu/~bcpierce/papers/dblenses-pods.pdf), [query causes](https://arxiv.org/abs/1611.01711) | Separate an update with a prior source from all preimages of a view. Query causes name the responsible tuples of one given instance. |
| Which observation helps? | [Sequential diagnosis](https://arxiv.org/abs/1711.05508), [lying announcements](https://arxiv.org/abs/1108.2115), [copying](https://arxiv.org/abs/1503.00310) | Compare a useful question with a guaranteed separator. Check source dependence before counting support. |

## What a model can contribute

Use these systems to identify comparison methods for [live guidance](experiments.md#live-guidance).
Only fixed models and existing outputs enter the study. For every proposal
record the model, input, interpretation, dependence on earlier proposals
and the scope of verification.

| Method | Model contribution and treatment of disagreement | Limit of the evidence |
|---|---|---|
| [LINC](https://arxiv.org/abs/2310.15164), [Logic-LM](https://arxiv.org/abs/2305.12295), [SatLM](https://arxiv.org/abs/2305.09656) | A model supplies a formalization. LINC votes over the prover's labels for several sampled translations. Logic-LM returns solver errors to the model and answers without the solver when the encoding still fails. SatLM abstains on an unsatisfiable or ambiguous encoding. Compare each with retaining rival readings. | A solver answers the encoded question, and an encoding that runs can still be wrong. Evaluate [entailment preservation](https://aclanthology.org/2025.acl-long.286/) or [equivalence to a reference](https://aclanthology.org/2025.emnlp-main.907/) separately. |
| [Scallop](https://arxiv.org/abs/2304.04812) | Scores and provenance guide which proofs survive a top-k bound. | A discarded proof may contain the only opposing reason. Bounded selection gives no coverage certificate. |
| [DeepProbLog](https://arxiv.org/abs/1805.10872), [NeurASP](https://www.ijcai.org/proceedings/2020/0243.pdf) | Neural outputs enter probabilistic choices. NeurASP divides mass equally among the stable models that agree on the neural atoms. | A distribution depends on those choices, and the equal division is a stipulation. It does not preserve two independent signs by itself. |
| [Logic Tensor Networks](https://arxiv.org/abs/2012.13635), [Logical Neural Networks](https://arxiv.org/abs/2006.13155), [PyReason](https://arxiv.org/abs/2302.13482) | Contrast graded satisfaction, penalizing contradiction and resetting conflicting bounds to uncertainty. PyReason then holds the reset atom fixed. | Compare retained support and opposition after an update. An aggregate score or relaxed interval can conceal their origins. PyReason keeps the cause in its trace. The soundness result for Logical Neural Networks assumes consistent initial bounds. |
| [ProofWriter](https://arxiv.org/abs/2012.13048), [LeanDojo](https://arxiv.org/abs/2306.15626) | Proposed missing statements or proof steps may compete. Keep failed attempts and assumptions. | An accepted formal step applies in its proof state. A generated explanation still needs independent checking. |
| [Process supervision](https://arxiv.org/abs/2305.20050), [PICARD](https://arxiv.org/abs/2109.05093) | A step score ranks alternatives. A parser constrains output as it is produced. | Neither a high score nor a valid parse establishes entailment. Count valid ideas blocked before evaluation. |
| [Loka](https://arxiv.org/abs/2612.31408), [LongMemEval](https://arxiv.org/abs/2410.10813), [LoCoMo](https://arxiv.org/abs/2402.17753), [ConflictBank](https://arxiv.org/abs/2408.12076) | Loka removes a source with the generated statements that cite it. Compare memory updates, reference answers and responses to conflict. | A reference answer alone cannot certify the inventory of conflicting accounts or their dependencies. |

## Standards and representation

| Source | Design use |
|---|---|
| [RDF 1.2 Concepts](https://www.w3.org/TR/2026/CRD-rdf12-concepts-20261116/) and [Semantics](https://www.w3.org/TR/2026/CRD-rdf12-semantics-20261217/) | Preserve triple terms, quotation, graph identity and interpretation. Pin each candidate draft separately. |
| [SPARQL entailment](https://www.w3.org/TR/2026/WD-sparql12-entailment-20261217/) and [RL](https://www.w3.org/TR/2026/WD-sparql12-rl-20261222/) | Regime-specific query admission, imports, stratification and evaluation |
| [SHACL Core](https://www.w3.org/TR/2026/WD-shacl12-core-20261217/), [rules](https://www.w3.org/TR/2026/WD-shacl12-inference-rules-20261218/), [SPARQL features](https://www.w3.org/TR/2026/WD-shacl12-sparql-20261119/) and [ShEx](https://shex.io/shex-semantics/) | Separate validation, inference, syntax and behavior by edition |
| [OWL Direct](https://www.w3.org/TR/owl2-direct-semantics/), [profiles](https://www.w3.org/TR/owl2-profiles/) and [RIF Core](https://www.w3.org/TR/rif-core/) | Check what each selected fragment preserves |
| [Profunctor optics](https://arxiv.org/abs/1703.10857) | Distinguish access patterns and composition. Require additional evidence for reconstruction. |

## Semantics and proof

| Source | Research question or boundary |
|---|---|
| [Higher-order logic](https://plato.stanford.edu/entries/logic-higher-order/) and [type theory](https://plato.stanford.edu/entries/type-theory-church/) | What do full and general models establish? |
| [Lambda-free superposition](https://arxiv.org/abs/2005.02094), [superposition with lambdas](https://doi.org/10.1007/s10817-021-09595-y) and [lambda-superposition](https://doi.org/10.1145/3636362.3636367) | Compare admitted syntax, extensionality, completeness assumptions and proof reconstruction cost. |
| [Existential-rule acyclicity](https://arxiv.org/abs/1406.4110) | Check exact dependencies, equality assumptions and sufficient criteria before broadening admission. |
| [Many-valued logic](https://plato.stanford.edu/entries/logic-manyvalued/), [fuzzy logic](https://plato.stanford.edu/entries/logic-fuzzy/) and [paraconsistency](https://plato.stanford.edu/entries/logic-paraconsistent/) | Keep algebras, valuation restrictions and designation independent. |
| [Vagueness](https://plato.stanford.edu/entries/vagueness/), [subvaluationism](https://doi.org/10.1111/phc3.12030) and [Standpoint EL](https://doi.org/10.24963/ijcai.2023/363) | Evaluate families of precisifications. Tractability for a lightweight fragment cannot transfer to all modal theories. |
| [Intuitionistic logic](https://plato.stanford.edu/entries/logic-intuitionistic/), [linear logic](https://plato.stanford.edu/entries/logic-linear/) and [substructural logics](https://plato.stanford.edu/entries/logic-substructural/) | Compare constructive evidence, structural rules and occurrence accounting. |
| [Nonmonotonic logic](https://plato.stanford.edu/entries/logic-nonmonotonic/), [belief revision](https://plato.stanford.edu/entries/logic-belief-revision/) and [partial meet revision](https://doi.org/10.2307/2274239) | Check model selection, expansions and the exact revision postulates. |
| [Logic and probability](https://plato.stanford.edu/entries/logic-probability/), [deontic logic](https://plato.stanford.edu/entries/logic-deontic/) and [PRISM property specification](https://www.prismmodelchecker.org/manual/PropertySpecification/AllOnOnePage) | Separate probability operators, norm semantics and path measures. |
| [Transcendental arguments](https://plato.stanford.edu/entries/transcendental-arguments/) and [Kantian arguments](https://plato.stanford.edu/entries/kant-transcendental/) | Scope necessity to specified enabling conditions. The proposed executable calculus is a design choice. |

## Execution and investigation

| Source | Design use |
|---|---|
| [Leapfrog Triejoin](https://arxiv.org/abs/1210.0481) and [Free Join](https://arxiv.org/abs/2301.10841) | Compare binary and multiway joins including lazy index costs. |
| [Differential dataflow](https://www.microsoft.com/en-us/research/publication/differential-dataflow/) and [DBSP](https://arxiv.org/abs/2203.16684) | Maintain recursive queries under insertions and deletions. Require full rebuild parity. |
| [Datalog and equality saturation](https://arxiv.org/abs/2304.04332) | Evaluate integration of shared congruence and relational work. Preserve context and ordered effects. |
| [Abduction](https://plato.stanford.edu/entries/abduction/), [implicit hitting sets](https://doi.org/10.3233/978-1-61499-672-9-1327) and [planning certificates](https://doi.org/10.1609/icaps.v35i1.36101) | Separate plausible explanation, feasible repair and proven optimum. |
| [Metareasoning](https://doi.org/10.1016/0004-3702(91)90015-c) and [transductive inference](https://doi.org/10.7551/mitpress/6173.003.0032) | Study the value of another computation and predictions restricted to a target batch. |
| [DeepProbLog](https://arxiv.org/abs/1805.10872) and [learned theorem search](https://arxiv.org/abs/1905.10501) | Assess neural observations and guided choice while measuring symbolic verification independently. |
| [Discourse representation](https://plato.stanford.edu/entries/discourse-representation-theory/) and [legal precedent](https://plato.stanford.edu/entries/legal-reas-prec/) | Preserve reference accessibility, attributed readings and distinguishing precedents. |
| [LegalRuleML](https://docs.oasis-open.org/legalruleml/legalruleml-core-spec/v1.0/os/legalruleml-core-spec-v1.0-os.html) and [ELI](https://eur-lex.europa.eu/eli-register/about.html) | Exchange authority, norm, jurisdiction and source identity without assuming legal equivalence. |
| [Clifford algebra foundations](https://leanprover-community.github.io/mathlib4_docs/Mathlib/LinearAlgebra/CliffordAlgebra/Basic.html) and [symplectic integration](https://doi.org/10.1007/3-540-30666-8_6) | Verify defining algebraic relations and distinguish geometric preservation from numerical accuracy. |

## Optimization strategy

These sources motivate the [optimization strategy](../execution/optimization-strategy.md). A source marked read was read in its own text. A source marked lead is known from an abstract, a snippet or a secondary report. The [source register](sources.json) holds every surveyed source, the passages read and the leads not yet followed.

| Source | Design use | Status |
|---|---|---|
| [Verifying Datalog Reasoning with Lean](https://doi.org/10.4230/LIPIcs.ITP.2025.36) | Ordered derivation graphs checked in one pass, and a model check for completeness | Read |
| [Faster LRAT Checking Than Solving with CaDiCaL](https://doi.org/10.4230/LIPIcs.SAT.2023.21) and [Certifying Incremental SAT Solving](https://kfazekas.github.io/papers/FazekasPollittFleuryBiere-LPAR24.pdf) | Hinted steps so the checker never searches, and proof streams for incremental sessions | Read |
| [CaDiCaL 3.0](https://kfazekas.github.io/papers/PollittFleuryFazekasFroleyksSchidlerSchreiberBiere-SAT26.pdf) | Checked definitions for extension variables, and a deterministic work unit | Read |
| [A Natively Parallel Proof Framework for Clause-Sharing SAT Solving](https://doi.org/10.4230/LIPIcs.SAT.2026.17) | One proof stream per worker, and proof volume as a budget | Read |
| [Certified Branch-and-Bound MaxSAT Solving](https://arxiv.org/abs/2511.10273) and [Practically feasible proof logging for pseudo-Boolean optimization](https://drops.dagstuhl.de/storage/00lipics/lipics-vol340-cp2025/html/LIPIcs.CP.2025.21/LIPIcs.CP.2025.21.html) | Checking cost as the dominant risk of a certificate family | Read |
| [Debugging Large-scale Datalog](https://doi.org/10.1145/3379446) | A rule number and a proof height per fact | Lead |
| [Nemo](https://proceedings.kr.org/2024/70/kr2024-0070-ivliev-et-al.pdf) | Interpretation over sorted compressed columns, natively and in WebAssembly | Read |
| [LpBound](https://arxiv.org/abs/2502.05912) | Guaranteed cardinality bounds from norms of degree sequences | Read |
| [Instance-Optimal Acyclic Join Processing Without Regret](https://arxiv.org/abs/2411.04042), [TreeTracker Join](https://arxiv.org/abs/2403.01631) and [Robust Join Processing with Diamond Hardened Joins](https://doi.org/10.14778/3681954.3681995) | Semijoin-first plans, backjumping with no-goods, and a join split into lookup and expansion | Read |
| [A Unified Architecture for Efficient Binary and Worst-Case Optimal Join Processing](https://arxiv.org/abs/2505.19918) | One engine for binary and worst-case optimal joins in hash-based and sort-based forms | Read |
| [Columnar Worst-Case Optimal Joins](https://github.com/frankmcsherry/blog/blob/master/posts/2025-11-21.md) | The cost of a worst-case optimal join against a tuned binary plan | Read |
| [Bring Your Own Data Structures to Datalog](https://doi.org/10.1145/3622840) and [Datalog with First-Class Facts](https://doi.org/10.14778/3712221.3712232) | Relations specialized by their laws, and facts with identities | Read |
| [On the Convergence Rate of Linear Datalog° over Stable Semirings](https://arxiv.org/abs/2311.17664) | Round budgets for recursive strata | Read |
| [Adaptive Recursive Query Optimization](https://arxiv.org/abs/2312.04282), [The Ring](https://doi.org/10.1145/3644824) and [Optimizing Recursive Queries with Program Synthesis](https://arxiv.org/abs/2202.10390) | Re-planning between rounds, one cyclic index for several sort orders, and checked rewriting of recursion | Lead |
| [Fixing the Fixpoint](https://arxiv.org/abs/2610.00530) | Sound convergence detection for incremental recursion | Read |
| [FlowLog](https://arxiv.org/abs/2511.00865) | Parallel scaling of a columnar engine, and inputs declared append-only or mutable | Read |
| [HoCHC](https://arxiv.org/abs/1902.10396) | Agreement of standard and Henkin satisfiability on higher-order Horn clauses, and their first-order translation | Read |
| [The Expressive Power of Higher-Order Datalog](https://arxiv.org/abs/1907.09820) and [From Time to Space](https://arxiv.org/abs/2606.02394) | The complexity tower by order, and table-free evaluation of linear programs | Read |
| [Higher-Order Model Checking Step by Step](https://arxiv.org/abs/2105.01861) and [Defunctionalization of Higher-Order Constrained Horn Clauses](https://arxiv.org/abs/1810.03598) | Order reduction and defunctionalization as compilation | Read |
| [A Type-Based HFL Model Checking Algorithm](https://arxiv.org/abs/1908.10416) | Backward saturation of small type environments | Read |
| [The Power of Negation in Higher-Order Datalog](https://arxiv.org/abs/2507.20251) and [The Stable Model Semantics for Higher-Order Logic Programming](https://arxiv.org/abs/2408.10563) | Three-valued bounds for negation | Lead |
| [Alloy*](https://groups.csail.mit.edu/sdg/pubs/2015/icse15-alloystar.pdf) and [The QBF Gallery 2026](https://arxiv.org/abs/2611.18169) | Counterexample-guided search over relation quantifiers, and the rate of wrong answers among solvers | Read |
| [10^(10^6) Worlds and Beyond](https://arxiv.org/abs/cs/0606075) | Packed readings as a product of independent components | Read |
| [Relational E-Matching](https://arxiv.org/abs/2108.02290) | E-graphs as relations and matching as a join | Lead |
| [Slotted E-Graphs](https://steuwer.info/files/publications/2025/PLDI-Slotted-E-Graphs.pdf) | Binders as named slots | Read |
| [Small Proofs from Congruence Closure](https://arxiv.org/abs/2209.03398) and [A Multi-Stage Proof Logging Framework to Certify the Correctness of CP Solvers](https://drops.dagstuhl.de/entities/document/10.4230/LIPIcs.CP.2024.11) | A reason per union, greedy explanations and scaffold logging | Read |
| [Incremental Equality Saturation](https://rupanshusoi.github.io/pdfs/egraphs-25.pdf) | Version-scoped saturation and its incompleteness | Read |
| [More Efficient Datalog Queries: Subsumptive Tabling Beats Magic Sets](http://logicprogramming.stanford.edu/readings/tekle.pdf) | Tables as completed relations with subsumptive retrieval | Lead |
| [Techniques for First-Order Term Indexing](https://www21.in.tum.de/students/past/techniques_first_order_term_indexing/assets/first_order_term_indexing.pdf) | An index chosen by query kind | Read |
| [Automated hybrid grounding](https://arxiv.org/abs/2507.17493) | A grounding method chosen per rule from a size estimate | Read |
| [Certified knowledge compilation](https://arxiv.org/abs/2501.12906) | The cost of a checked model count | Read |
| [Sundance](https://arxiv.org/abs/2611.05668) | Theory modules that only add clauses and explain conflicts | Read |
| [A Higher-Order Vampire](https://easychair.org/publications/preprint/Vg63/open), [Extending a High-Performance Prover to Higher-Order Logic](https://matryoshka-project.github.io/pubs/lambdae.pdf) and [Superposition with Delayed Unification](https://arxiv.org/abs/2403.04775) | Bounded unification with deferred constraints, a first-order fast path and strategy schedules | Read |
| [Regularization in Spider-Style Strategy Discovery and Schedule Construction](https://arxiv.org/abs/2403.12869) | Greedy schedule construction | Read |
| [Verified Vampire Proofs in the λΠ-calculus Modulo](https://arxiv.org/abs/2503.15541) and [Lean on Vampire Proofs](https://arxiv.org/abs/2603.26342) | Explicit proof steps against reconstruction by tactics | Read |
| [Evaluating SIMD Compiler-Intrinsics for Database Systems](https://ceur-ws.org/Vol-3462/ADMS5.pdf) | The gain of explicit vector code over autovectorized code, by machine and end to end | Read |
| [Rust Reference, code generation attributes](https://doc.rust-lang.org/reference/attributes/codegen.html) | The unsafe surface of run-time CPU dispatch | Read |
| [Verifying the Rust Standard Library](https://arxiv.org/abs/2606.17374) | What model checking and differential testing establish for unsafe vector code | Read |
| [Saving Private Hash Join](https://www.vldb.org/pvldb/vol18/p2748-kuiper.pdf) | Spill as immutable partitions with graceful degradation | Read |
| [Wasm 3.0 Completed](https://webassembly.org/news/2025-09-17-wasm-3.0/) | The feature set of the WebAssembly target | Read |

## Implementations to study

Study these for technique. None is a dependency, and code under a copyleft licence is read and never copied.

| Implementation | Language and terms | Study for |
|---|---|---|
| [Nemo](https://github.com/knowsys/nemo) | Rust, Apache-2.0 or MIT | Columnar tables, trie iterators and a WebAssembly build |
| [FlowLog](https://github.com/flowlog-rs/flowlog) | Rust, Apache-2.0 or MIT | Declared input kinds, planning without statistics and parallel scaling |
| [CertifyingDatalog](https://github.com/knowsys/CertifyingDatalog) | Lean 4, Apache-2.0 or MIT | Ordered proof graphs and their checker |
| [Carcara](https://github.com/ufmg-smite/carcara) | Rust, Apache-2.0 | A proof checker in Rust with a WebAssembly build |
| [egglog](https://github.com/egraphs-good/egglog) | Rust, MIT | Relational e-matching, rebuilding and merge functions |
| [Pumpkin](https://github.com/ConSol-Lab/Pumpkin) | Rust, Apache-2.0 or MIT | Scaffold proof logging in a learning solver |
| [crabsat](https://github.com/0xtaruhi/crabsat) and [xsat](https://github.com/orkait/xsat) | Rust, MIT and Apache-2.0 | The standard clause-learning layout in Rust |
| [Kissat](https://github.com/arminbiere/kissat) | C, MIT | Inprocessing and scheduling by work units |
| [CoAR](https://github.com/hiroshi-unno/coar) | OCaml, Apache-2.0 | Fixpoint-logic solving and higher-order satisfiability |
| [Mata](https://github.com/VeriFIT/mata) | C++, MIT | Automata operations for decidable fast paths |
| [Vampire](https://github.com/vprover/vampire) and [Zipperposition](https://github.com/sneeuwballen/zipperposition) | C++ and OCaml, BSD | Higher-order superposition, schedules and proof output |
| [HorSat2](https://github.com/hopv/horsat2) and [Kontroli](https://github.com/01mf02/kontroli-rs) | OCaml and Rust, GPL-3.0 | Type saturation and a small proof kernel. Read only |

Record the edition, section and reproducible fixture with each future conformance claim. Some references supply bibliographic or abstract-level leads. These references do not constitute replicated benchmarks or a claim of literature completeness.

[Architecture index](../README.md)
