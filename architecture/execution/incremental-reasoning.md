# Incremental reasoning and restart

[Session contract](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/logic/design/LOGIC-SESSION.md) · [Optimization strategy](optimization-strategy.md)

## Identity

Preserve the seven existing axes. Bind authorized data generation, rule program, source slice, full reasoning contract including budget, engine descriptor, tuple annotation algebra and certified incremental fragment. Add versioned references for source permissions, provider results, theory dependencies, active interpretation and the host operations actually used. Keep semantic evidence keys separate from the identities needed to resume a particular physical plan.

## Updates

Represent inserts and withdrawals as batches with signed integer weights. Weights cancel when batches merge. Consolidate duplicates and update join terms with exact delta accounting. Declare each input append-only or mutable. Build retraction indexes only for mutable inputs, and reject a withdrawal from an append-only input. Retain sufficient dependencies to re-establish the least fixed point after deletion. A cycle of mutually supporting derived facts cannot survive withdrawal of its only base support. A change of the scopes a request selects is such a batch: each asserted claim of a scope that joins has weight one, and each of a scope that leaves has weight minus one. Start from the finite positive Datalog maintainer over relations of any arity, and extend to aggregates with full recomputation comparisons.

Stop a recursive computation when its internal state stops changing. An empty output delta does not establish convergence. Maintain with the signed weight and recompute a semiring or lattice annotation on rederivation, because such an algebra need not have additive inverses. Run compaction under the same governor as evaluation, and account the inputs of an in-flight merge as retained until the merge commits.

For negation, stable models and revision, invalidate dependent strata, extensions and affected evidence. Publish per-stage reuse. Incremental grounding followed by a solver rerun must say so. A selected incremental-only request rejects an unimplemented fragment. A separately authorized rebuild returns a labeled fresh result.

A delta names its old generation, prior journal head and intended transition. Reject stale, duplicated or unauthorized operations before publication. Suppression and correction follow the [epistemic lifecycle](../contracts/epistemic-truth.md). Invalidate every cached derivative affected by loss of permission.

## Checkpoints

Separate a durable logical checkpoint from an in-flight search continuation. The first preserves base identity, ordered committed deltas and journal head. Reopen the authorized base, replay deltas with ordinary validation, and compare generation, head and checked result commitments. An authorized scoped theory replays from compact inputs, and a delta invalidates exactly the dependencies that it changes. Keep the original GMEOW encoding readable. A search continuation also binds ordered frontier, tables, trails, proof prefix, remaining allowances, format, algorithm and spill references. Reject incompatible versions.

Test every identity axis, corrupt bodies, a replayed non-applied delta, rebuild failure, a previous generation and an interruption between staging and commit. Compare a fresh run with resumed execution at each published barrier. Replaying an accepted change cannot apply it twice.

[Architecture index](../README.md)
