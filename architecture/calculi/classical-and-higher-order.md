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
- For a supplied finite interpretation, [evaluate closed sentences](#sentences-in-a-finite-structure) and return the strategy that shows each value. Keep finite satisfaction independent of theoremhood. Total functions over the domains are planned.
- Normalize by checked beta and eta conversion. Solve Miller patterns using transactional flex-rigid and flex-flex steps. Verify principal solutions within the fragment. Use bounded imitation and projection outside it. Retain unresolved equations and search branches.
- Use scoped hereditary Harrop goals, focused search and lambda-superposition. Preserve eigenvariables, local hypotheses and type substitutions in table keys. Every proof replays independently. Saturation without a valid completeness argument reports open search.

## Sentences in a finite structure

`Engine::read_structure` admits a structure with sentences over its signature, `Engine::evaluate_sentences` returns a checked truth value for each sentence, and `Engine::verify_sentence` checks the evidence for one again. A value concerns the supplied structure. It shows neither that the sentence follows from a theory nor that it contradicts one.

**Input.** Each sort has a finite nonempty domain, whose elements are the numbers below its size. Each name denotes one element, and two names can denote the same one. Each relation has a list of sorts for its arguments and an extension of ordered tuples, and it holds of no other tuple. An empty extension is an interpretation. A formula is an atom, an equation, a negation, a conjunction or a disjunction of any number of parts, an implication, an equivalence or a quantifier over one sort. A formula names its parts by position, so formulas can share a part, and each part stands before every formula that uses it. A quantifier binds its variable in its body, where an inner quantifier over the same variable takes precedence.

**Refusals.** Admission names the place of each fault: a name with no element, a relation with no extension, an empty domain, an element outside its domain, a wrong arity or sort, a variable that is free in a sentence, a position that names nothing and a name declared twice. A source states the function symbols and the unexpanded definitions that it uses, and each is refused by name. The size of the input and the size of its sentences as trees are bounded by the ceilings of the host grant.

**Identity.** The identity of a structure covers its sorts, names and relations, whatever their order. The identity of a sentence covers its content with each variable named by its quantifier, so renamed variables and shared parts do not change it. A value names both, with the version of the criterion.

**Strategy.** One side defends the value of a sentence and the other attacks it. The defender chooses the element of a true existential or a false universal, the part of a true disjunction or a false conjunction, the side that settles a true implication, and which case of an equivalence holds. Everywhere else the attacker can choose any part or element. A strategy lists the choices of the defender alone, in the order in which the evaluation ends them. It has one number for each choice that a play can reach, and it can be as long as the product of the domains of the quantifiers that the attacker chooses for.

**Check.** The kernel reads the choices from the last to the first and visits every part and element that the attacker can choose. It compares each atom and equation that it reaches with the structure. It refuses a choice outside its formula, a missing choice, a choice that is left and an atom with the other value. The check chooses nothing, so its steps count the plays against the strategy and not the alternatives that the evaluation tried.

**Explanation.** A value states the decisive formula: the first one from the outside that rests on more than one choice, or an atom or an equation. It also states the elements chosen for the variables around that formula. For a false sentence that says that for every `x` there is some `y`, the decisive formula is the part about `y`, with the element of `x` that has none.

**Stops.** The evaluation, the checks and the evidence of all sentences share one account. A run that reaches a ceiling or is cancelled returns the values that it checked and gives the sentence in progress neither value.

## Acceptance

Use the pinned BFO 2020 selection and check each sentence against its supplied interpretation. Require an independent argument for entailed or refuted answers. Establish contingency by witnesses on both sides. Check the signature and preservation claim independently.

Quantify over a fourth-order variable, apply it to an admitted third-order argument and verify a beta-converted instance. Read a genuine predicate variable from typed RDF, check its derivation, and export the exact theory with the obligations that remain open. Reject a fifth-order binder, variable capture, a missing axiom and an incomplete full-domain certificate. Compare tiny full domains by exhaustive enumeration. See the [research register](../research/bibliography.md).

[Architecture index](../README.md)
