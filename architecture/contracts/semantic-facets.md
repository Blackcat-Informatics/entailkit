# Selecting a semantic contract

[Source contract](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/logic/design/LOGIC-CONTRACT.md) · [Formal semantics](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/logic/design/LOGIC-SEMANTICS.md)

An investigation names a versioned contract. Expand presets into selections. Deduplicate identical declarations, reject conflicts on single-valued fields and reject contradictory closure entries for a given key. Expose the resolved contract before planning. A declaration in the source describes an available interpretation. Execution requires a request.

| Facet | Required selection |
|---|---|
| Syntax and order | Admitted constructors, types, binder discipline, maximum quantifier order, totality and partiality |
| Models | Classical, least, well-founded, stable, constructive, typed standard or typed Henkin domains |
| Consequence | Local or global preservation, skeptical or credulous quantification, proof judgment and admissible inference modes |
| Truth | Algebra, operations, gaps, gluts, admissible valuations and designated set |
| Negation and closure | Allowed operators as a set, predicate and context closure as a map, evidence needed to establish absence |
| Equality | Structural identity, model equality, congruence, explicit distinctness, unique-name and domain closure selections |
| Context | Selected worlds, frames, agents, standpoints, times, scenarios, histories and typed access relations |
| Evolution | Static, incremental, hypothetical, transaction path or ordered procedural invocation |
| Grading | Probability and dependence model, credibility measures, fuzzy algebra, preference order and any discretization |
| Change | Revision, entrenchment, acceptability, defeat and intervention semantics |
| Structural permissions | Exchange, weakening, contraction, associativity, resource grades and ordered occurrences |
| Execution | Required certified fragment, budgets, permission boundary, output projections, assurance and evidence grade |

## Admission

Check syntax, signature, binders, source inventory, facet compatibility, implementation availability, caller permissions and budgets in that order. Return all independently identifiable incompatibilities with paths to the offending declarations. Check dynamic limits again at execution. A valid contract may request an unsupported combination.

Keep primitive capability descriptors with `id`, `edition`, `requires`, `excludes`, `domain`, `operation`, `checker`, `completenessCondition`, `projection` and `hostNeeds`. Publish available, limited, experimental and planned status separately, once for admission and once for evaluation: a selection can be admitted before any operation evaluates it. A planned entry is never executable. Use a constraint table over facets to check supported intersections. No implication of support follows from two independent positive entries.

## Distinguishing admission cases

- Explicit negation and default negation can coexist only under a selected interpretation of each. A closed predicate in one context stays open elsewhere.
- A classical proof cannot inherit Prolog cut. A distributive rewrite cannot reorder a procedure under an ordered contract.
- A probability request without a dependency model has unavailable semantics. A real-valued result without a threshold remains quantitative.
- A finite context frame does not certify an unrestricted inner theory. Check both the modal and inner decision domains.
- A required complete decision rejects a partial-only strategy. A bounded search request may accept that strategy with its limitations.
- A new cross-calculus composition requires a typed interface judgment, specified interaction laws, positive and negative fixtures, and independent reconstruction of any transfer.

[Architecture index](../README.md)
