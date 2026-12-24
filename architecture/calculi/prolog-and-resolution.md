# Symbolic resolution and Prolog

## Tabled execution

Use variant-indexed calls and answers over canonical structural terms. Preserve variable sharing, sort, attributes, open tails, local hypotheses, context and delayed negation. Freshen on consumption. Schedule dependent continuations by strongly connected component. Certify negative answers only after the relevant component completes under the chosen semantics. Project substitutions onto query variables while retaining aliases, existential witnesses, constraints and residual goals.

Track a reversible binding trail, variable attributes, wakes, solver domains and suspended table entries. On failure undo the precise branch changes. Use the same typed host-relation contract for forward, tabled and ordered invocation. Record cardinality, binding modes, purity, dependencies and declared effects. Independently check returned substitutions and table evidence.

## Ordered execution

Select a separate ISO/IEC 13211-1 discipline. Inventory clauses of the standard by supported operation, declared flag, exception, unsupported capability and neighboring test. Select finite trees with occurs checking as the first explicitly named variant. Report any resulting ISO differences. Do not claim full coverage before qualifying that inventory.

- Parse terms, proper and open lists, operators, shared named variables, fresh anonymous variables, quoted atoms, directives and clauses with original order and spans. Render structurally.
- Use explicit choice points and a left-to-right interpreter. Preserve duplicates and order across backtracking. Implement conjunction, disjunction, cut, if-then-else, once, call, finite failure and exception handling with scoped restoration.
- Keep identity, unification, term order, arithmetic equality and comparison distinct. Implement inspection, construction, copying, arbitrary integers, conversions and declared floating behavior.
- Check `findall`, `bagof` and `setof` for free-variable grouping, existential qualification, fresh copies, ordering, duplicates and empty results.
- Implement generation-bound dynamic assertion and retraction. Keep the logical update view of an already open invocation. Require host-granted loading, streams, flags and term I/O. Mark nonreplayable effects before allowing suspension.
- Supply modules, scoped operators, import qualification and DCG expansion as named extensions. A canonical rule with a procedural cut fails admission.

Resume after an answer and compare with uninterrupted enumeration. Exercise rollback after throw, an attributed disequality that wakes later, repeated answers from two clauses, a changed module and an unavailable browser stream. Distinguish a trace of an operational result from a declarative proof.

[Architecture index](../README.md)
