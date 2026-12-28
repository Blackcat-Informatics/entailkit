# Classical and fourth-order reasoning

## Type and model boundary

Use simply typed lambda calculus over nonempty base sorts and truth values. Define rank of a base type as zero and rank of `A → B` as `max(rank(A)+1, rank(B))`. Permit quantification over ranks zero through three. With individual type `i` and truth type `o`, a variable of type `((i → o) → o) → o` is a fourth-order quantified variable. Define logical binders as syntax so their implementation does not consume an extra quantifier level.

Use sort-checked application and abstraction, products, sums, rank-checked polymorphic instantiation and constrained refinements for dimensions and domains. Include active logical axioms, extensionality, choice, equality policy and any totalization of a partial operation in theory identity.

| Semantics | Model and checking obligation |
|---|---|
| Standard | Quantifiers range over the full required domains. Function spaces contain every function at each type. A finite model certificate must justify fullness, including extensional coverage. |
| Henkin | Quantify over selected admissible domains. Check logical interpretations, total application and closure under the required denotations, including lambda abstractions under admissible assignments. |

A finite table of sampled functions proves neither of those conditions on its own. Keep a bounded exploration distinct from a model of the declared theory. Transfer a Henkin-valid derivation to standard semantics only with a checked inclusion argument and aligned axioms. Reject an arbitrary Henkin countermodel as a standard refutation. For a set of higher-order constrained Horn clauses, standard and Henkin satisfiability coincide. Checked membership in that fragment is then the inclusion argument. Over a compact background theory, which includes every finite one, refutation is complete for standard semantics. A checked Henkin model establishes that a standard model exists without being that model. Outside the fragment keep the two semantics separate. Full standard validity already exceeds effective complete axiomatization at second order.

## Decision and search portfolio

- Use incremental CDCL with watched literals, scoped assumptions, learned clauses, assignment checks and independently replayed refutations. Combine congruence closure, arithmetic and finite-domain constraints through justified shared equalities. Check combination prerequisites.
- Compile first-order formulas with reversible source maps. Track equisatisfiable transformations separately from equivalence. Use ordered resolution, superposition, indexing, redundant-clause checks and model search. Reconstruct witness terms and original conclusions after Skolemization.
- For a supplied finite interpretation, type-check carriers and total functions, then evaluate closed formulas under ordered n-ary argument tuples and alternating quantifiers. Report an assignment or quantifier strategy explaining failure. Keep finite satisfaction independent of theoremhood.
- Normalize by checked beta and eta conversion. Solve Miller patterns using transactional flex-rigid and flex-flex steps. Verify principal solutions within the fragment. Use bounded imitation and projection outside it. Retain unresolved equations and search branches.
- Use scoped hereditary Harrop goals, focused search and lambda-superposition. Preserve eigenvariables, local hypotheses and type substitutions in table keys. Every proof replays independently. Saturation without a valid completeness argument reports open search.

## Acceptance

Use the pinned BFO 2020 selection and check each sentence against its supplied interpretation. Require an independent argument for entailed or refuted answers. Establish contingency by witnesses on both sides. Check the signature and preservation claim independently.

Quantify over a fourth-order variable, apply it to an admitted third-order argument and verify a beta-converted instance. Read a genuine predicate variable from typed RDF, check its derivation, and export the exact theory with the obligations that remain open. Reject a fifth-order binder, variable capture, a missing axiom and an incomplete full-domain certificate. Compare tiny full domains by exhaustive enumeration. See the [research register](../research/bibliography.md).

[Architecture index](../README.md)
