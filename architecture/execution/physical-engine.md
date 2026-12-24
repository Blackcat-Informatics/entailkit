# Physical execution engine

[Donor performance contract](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/logic/design/LOGIC-PERFORMANCE.md) · [Measurement plan](../qualification/benchmarks.md)

## Storage and evaluation

Intern structural values at entry. Use branded dense IDs, immutable column batches, sorted arrangements and bitmaps for membership and deltas. Keep sources borrowed and append a derived overlay. Track base and derived provenance separately. Resolve full terms for an actual comparison, delivery or witness. Build indexes lazily by predicate, arity, binding pattern, graph and scope.

Use a shared operator interface over selections, scans, joins, filtering, projection, grouping, consolidation, table completion and proof obligations. Mark set, bag, sequence and linear occurrence semantics on every stream. Require explicit conversions. Apply demand propagation where proven to preserve the question. Compact batches by predictable thresholds, using the same governor as the evaluation.

## Scheduling and limits

Work queues hold bounded resumable tasks. Split immutable inputs into deterministic chunks. Merge at defined barriers by semantic order. In a semi-naive round, charge committed derivations in sorted commit order. Separately account physical allocations and work including abandoned candidates. Preserve deterministic answers for deterministic budgets. Label host-triggered interruption separately.

Reserve capacity before queue expansion and before allocating results. Account retained indexes, dictionaries, table variants, proof edges, scratch, spill buffers and outstanding host transfers. Request spill only through an authorized host service. If spill is unavailable, choose another admitted plan or stop before exceeding a cap. Large output uses paged or streamed delivery. A validation view over an empty rule must reuse the base graph.

Disallow nested blocking waits on the same worker pool. Use cooperative progress, bounded in-flight tasks, cancellation polling and rollback at safe points. Hold no engine lock across a host callback. Test one-worker execution, exhausted leases, cancellation at a barrier, a slow sink and two mutually dependent recursive queues.

## Observability

Expose scanned and retained rows, join candidates, rounds, redundant work, proof yield, peak bytes, reads, allocations, remaining frontiers and checkpoint bytes. Diagnostics must identify the limiting operator without exposing restricted terms. The engine cannot infer missing evidence from a timeout.

[Architecture index](../README.md)
