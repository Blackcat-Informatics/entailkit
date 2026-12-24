# Typed intermediate representation

[Source IR](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/logic/design/LOGIC-IR.md)

Compile the graph or native input into an interned typed arena with an occurrence table and immutable theory sections. Keep references from each lowered instruction to the originating node and occurrence. A stable native signature can construct every admitted expression without a parser.

## Kinds

| Kind | Built-in distinction |
|---|---|
| Object formula | A proposition about a domain |
| Meta-formula | A proposition about expressions or judgments, subject to stratified reflection |
| Constraint | An integrity obligation producing a finding |
| Derivation rule | A productive inference with declared body and head |
| Query | A goal with an explicit answer shape, order and multiplicity |
| Transaction program | State transition, guarded choice, serial or concurrent composition |
| Action schema | Preconditions, effects, invariants, resources and observable outcomes |
| Validation shape | Closed-world focus and path checks |
| Correspondence | Typed legs, context, preservation claims and required witnesses |

Add typed application, abstraction, quantities, interpretations, hypotheses, observations, distributions, objectives and proof obligations as explicit constructors or records. Reified predicate names continue to support first-order reflection. Higher-order variables require a function type and binder. Check truth predicates by strata.

## Compilation

1. Resolve declarations and import closure, keeping physical occurrences before deduplication. Distinguish reference, quotation, statement, observation and assertion.
2. Check sort, arity, free variables, scope, domain, effect, availability and required capabilities. Budget the expanded occurrence count using a nonexpanding traversal of the DAG. Reject cycles outside explicitly recursive constructs.
3. Normalize alpha variants and approved algebraic identities. Retain original surface and application order. Commute operands only with proof that order and multiplicity are unobservable.
4. Emit a typed relational or proof problem per admitted fragment. Preserve context, annotation algebra, assertion status and definition boundaries.
5. Attach source disposition, projected losses and a checked transfer rule to each output. An under-approximation can justify only its established direction. Validation-only output cannot prove a consequence.

Check that swapping operands in an ordered expression changes the proposition, quoting the expression leaves it unasserted, a set-builder condition applies only within its set and an unsupported disjunction cannot silently select a convenient disjunct.

[Architecture index](../README.md)
