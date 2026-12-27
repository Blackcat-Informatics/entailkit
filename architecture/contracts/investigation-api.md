# Investigation API

## Lifetime

`discover → prepare → investigate → advance → inspect → verify → close`

Discovery lists operations, precise semantic fragments, required permissions, evidence grades, ceilings and supported transports. Preparation compiles an immutable theory and source inventory. An investigation owns attempts, a shared budget ledger, typed results and authorized continuations. A caller can branch, compare, cancel, resume or release. A snapshot remains immutable across all of its readers.

Every request carries a schema edition, operation, subject, theory and source selection, context, semantic contract, three envelopes, continuation policy and requested projections. Require explicit selection for ambiguous semantics. Deliver compact summaries by default. Deeper proof pages require separately checked access. All bindings project the same operation registry.

| Operation | Required outcome |
|---|---|
| `prove`, `disprove` | A checked derivation for the selected polarity, an open obligation or an explicitly undecided result |
| `countermodel` | A verified interpretation failing the target under admitted premises, or the bound searched |
| `explain`, `why_not` | Support graph, missing preconditions, coverage gaps, defeated explanations and unused assumptions |
| `alternatives`, `interpretations` | Typed candidates, dependencies, eligibility and coverage |
| `compare`, `challenge` | Differences under declared observables or the strongest admitted objection under an explicit order |
| `gap`, `repair` | Admissible edits, a checked endpoint, costs, bounds and optimality grade |
| `what_if`, `sensitivity` | Isolated changed world, impacted judgments and evidence that changes the conclusion |
| `discriminate`, `next` | Observations or computations ranked by expected information, regret or declared objectives |
| `resume`, `verify` | Continued work against an admitted snapshot or independent reconstruction of an evidence claim |

## Implemented operations

The library implements `prepare`, `admit`, `investigate`, `resume`, `explain` and `verify` for signed rules, and an `Investigation` that governs several attempts. All of them but `explain` also cover a theory with an existential rule, by a [restricted chase](../calculi/datalog-and-chase.md#the-restricted-chase). The rest of this document is a proposal.

| Call | Effect |
|---|---|
| `Investigation::open` | Admits a request and opens the budget. Its ceilings, its scopes and its contract bound every attempt |
| `begin` | Leases steps to a first attempt over selected scopes and returns a branch |
| `extend` | Leases further steps to an attempt that continues an earlier one, under the same scopes or others. A chase continues only under its own |
| `explaining` | Asks the attempt of a branch for derivations of least height |
| `run` | Runs a branch and returns its outcome |
| `verify` | Checks presented evidence within the budget |
| `statement`, `receipts` | The aggregate account with the peak memory and the retained state, and what each attempt was given, spent and established |

`Engine::explain` answers the question of a request as `investigate` does, or as `resume` does when it is given a continuation, and gives an explanation in place of each derivation. An explanation is a derivation of [least height](proof-and-evidence.md#least-height) with the evidence the kernel checks for it. `Branch::explaining` asks the same of an attempt of an investigation. After a scope leaves, the explanation is the one a fresh attempt gives under the scopes that stay. A side that does not follow has a countermodel, and a search that finds no derivation decides nothing by itself.

An explanation answers the question of its request and no other. The engine keeps no height, and a continuation belongs to one question. A further fact, one that the same evaluation derived included, takes a new attempt that starts from nothing. The rest of the proposed `explain` does not exist: no operation lists the support graph, missing preconditions, coverage gaps or unused assumptions.

A caller branches by making two branches from clones of one continuation, cancels through the flag it gave a branch, and releases a branch that it does not run. An outcome holds the report of the attempt, the evidence that was checked before a stop, and what is decided about each side of the question. A side that no checked evidence decides is open.

A branch that is not admitted gives a typed stop or a rejection and returns its continuation. The [step account](envelopes.md#implemented-step-account) states what each call is charged.

## Minimum gap

A request supplies endpoints A and B, the target relation, permitted edit kinds, protected facts, admissibility tests, a nonnegative cost model and any preference order. Default to entailment for a theory and proposition. Require an explicit relation for two states, theories, interpretations or data views. Missing edit permissions permit only an unchanged comparison. An unpriced edit is ineligible for a claimed numeric minimum.

Search for a permitted delta D minimizing cost subject to the selected relation holding between apply(A,D) and B. Include source eligibility and consistency conditions. Exclude edits that insert the target as a premise unless explicit hypothesis admission permits them. Keep changes to the interpretation or value envelope on their own authorized branches.

1. Check the unchanged case. A checked relation gives a zero-cost witness.
2. Enumerate candidate supports and counterexamples. For finite monotone explanation problems, generate constraints from counterexamples, solve the weighted hitting-set problem and recheck the candidate. Use a fresh refutation for every excluded cheaper cost class.
3. For nonmonotone edits, re-evaluate affected extensions and defeat relations. For ordered legal actions, search transitions with an admissible lower bound and visited-state dominance. Apply pruning only under its proved assumptions.
4. Return the best checked route and any proved lower bound. Distinguish subset minimality, minimum cardinality, minimum cost and Pareto nondominance. Claim optimality only with an exclusion proof or matching certified bounds. Exhausting an enumerator inside a cap leaves the remainder open.

A missing observation, a conditional mathematical lemma and a larger work allowance have different units. Offer separate routes. A predicted search budget is an estimate unless an actual resource bound was established.

## Deciding what to do next

Estimate the change in decision value after each admissible observation or computation, minus its cost. Use expected utility only with a justified probability model. Otherwise report guaranteed bounds, undominated options, minimax regret or an explicit heuristic. Explain which candidates an observation separates. If no action dominates, preserve ties. The [continuation policy](envelopes.md) controls execution, independently of ranking.

Test a cheap but forbidden repair, a feasible route costing five, a lower bound of three and a later proof that the three-unit route succeeds. The first answer is bounded. The second can certify a minimum. Keep both receipts.

[Architecture index](../README.md)
