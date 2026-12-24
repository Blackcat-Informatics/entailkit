# Research and standards register

Use these sources to identify semantics, candidate algorithms and comparison limits. An algorithm paper supplies a hypothesis to test. The release record must supply independent evidence about the implementation.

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

Record the edition, section and reproducible fixture with each future conformance claim. Some references supply bibliographic or abstract-level leads. These references do not constitute replicated benchmarks or a claim of literature completeness.

[Architecture index](../README.md)
