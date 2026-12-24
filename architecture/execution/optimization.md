# Semantics-preserving planning

A planner chooses the least expensive eligible execution path for the declared goal. Its cost model has no authority to change what counts as an answer. The [optimization strategy](optimization-strategy.md) governs the choices in this chapter.

## Routing

Annotate each typed unit with constructor coverage, binding modes, cardinality ranges, effects, closure requirements, evidence grade and supported fragment. Build producer and consumer dependencies including negative reads, equality, defeaters, context, providers and potential new witnesses. Partition at checked interfaces. Feed cross-fragment consequences back to the appropriate stratum until the required fixed point or a typed stop. Never finalize negation before all relevant writers complete.

Send each unit to the cheapest sound procedure for its fragment. The routing table binds fragment, procedure, certificate family and work bound. Version the table and check it as an artifact. Run sound bounds, three-valued approximations and finite countermodel search before proof search. A failed cheaper strategy leaves its residual obligations visible.

## Admission against bounds

Compute a guaranteed upper bound on the size of each join before running it. Derive the bound from norms of the degree sequences of the inputs, and keep the dual solution as its certificate. Keep the norms per immutable batch. The sum of the batch norms bounds the norm of their union, so a merge needs no rescan. Admit the plan, choose another or stop with a typed reason before allocating. Admitted work never exceeds its certified bound. Give a recursive stratum a round budget from its annotation algebra where one exists. An estimate without a certificate can order alternatives and decides nothing else.

## Plan shapes

Evaluate an acyclic body semijoin-first. Split each join into a lookup that shrinks its input and an expansion that grows it, and order the two independently. On a failed probe return to the binding that caused it, remove that tuple through a tombstone bitmap and record a no-good on the root relation. Use trie-based worst-case optimal joins only for cyclic cores, where they insure against blowup. Factor independent parts. Delay Cartesian enumeration until demanded by the answer contract. Use filter passes as pure pre-filters with fixed hashing that never carry payload. Include index construction, warm reuse, provenance and reconstruction costs in the decision.

Between semi-naive rounds re-plan from exact delta sizes. The decision reads exact counts, so the plan is a deterministic function of the request and the data. Apply demand transformation only within acyclic components and never through recursion.

Use admissible monotone lower bounds for pruning. Reserve work for fair exploration in search portfolios. Interleave the strategies of a portfolio in slices of work counts on a schedule fixed by the request, so one worker and many return the same answer. Choose the next slice by expected verified yield per unit of work, computed from work counts alone. Give a granted worker count a proof-byte budget in the resource envelope. Expensive higher-order search can consume a checked first-order result through a declared embedding.

## Higher-order routing

Never enumerate a function space. Route by fragment and label the semantics under which each answer holds.

| Fragment | Route |
|---|---|
| Definite clauses of any order over a finite or compact background | Translate to first-order Horn clauses and evaluate on the relational store. Standard and Henkin satisfiability coincide here |
| Positive programs whose predicate arguments in rule heads are distinct variables | Evaluate by demand and by saturating types |
| Linear stratified programs | Search top-down, overwrite the current goal at the one recursive literal and store no model |
| Negation under well-founded semantics | Compute three-valued lower and upper bounds that are sound at any time |
| A relation quantifier in another position over a finite domain | Search by counterexample-guided refinement and check the witness in the kernel |
| Anything else | Search for a proof under Henkin semantics. A standard claim needs a finite model certificate |

## Rewriting

Run bounded equality saturation over typed pure subterms with explicit context, resource, effect and preservation annotations. Store e-nodes as relations and match patterns by join. Consider identity elimination, reassociation, common-subexpression sharing, projection and predicate pushdown and correspondence composition. Retain proof edges for every equality: record the reason for each union in a graph that path compression never rewrites. Represent binders with named slots where a term has binders. Rewrite a recursive program only under an identity the kernel can check. Restrict fusion when it could alter bag multiplicity, blank allocation, exception precedence, suppression, ordered effects or complement availability.

Bound e-classes, nodes, iterations and extraction work, and schedule rules against a memory budget. Label a result of version-scoped saturation as incomplete against a fresh run. Extract greedily by default and exactly where the structure of the e-graph allows. Independently replay the selected rewrite chain and physical legality checks. If optimization alone stops, use the original admitted plan within the remaining budget. An invalid certificate is an explicit fault. Record strategy, estimates, actual work and reason for selection.

Qualify optimizations with [paired experiments](../research/experimental-admission.md). Require identical observable results for a performance-only change under equivalent deterministic conditions, including proof selection and loss reporting.

[Architecture index](../README.md)
