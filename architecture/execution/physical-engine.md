# Physical execution engine

[Donor performance contract](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/logic/design/LOGIC-PERFORMANCE.md) · [Measurement plan](../qualification/benchmarks.md) · [Optimization strategy](optimization-strategy.md)

## Design point

Design performance and capacity for native 64-bit hosts with many cores and large memory. WebAssembly is one supported target. It compiles, passes the same tests and returns the same results. Its limits belong to that host's resource envelope and bound no other target. A primitive may have a target-specific form behind a seam when every form returns the same bytes.

## Storage and evaluation

Intern structural values at entry. Use branded dense IDs. Store a relation of any arity as immutable sorted column batches, tiered by size with a mutable tail. Use bitmaps for membership, deltas and tombstones. Global IDs and row counts are 64-bit. A column block stores its values at the narrowest width they need, with run-length and increment compression, so no block imposes a ceiling of 2^32 rows. Handles inside one arena segment are 32-bit. Carry one annotation column in a declared algebra: set, signed weight, semiring or lattice. Keep sources borrowed and append a derived overlay. Track base and derived provenance separately. Resolve full terms for an actual comparison, delivery or witness. Build indexes lazily by predicate, arity, binding pattern, graph and scope.

Specialize a relation by its declared laws. Store an equivalence as a union-find that records a reason for each union. Give a transitive relation a closure structure. Give every fact an identity usable as a term. Serve several sort orders from one cyclic index where measurement supports it. A specialized relation returns the answers and proofs of its tuple form.

Use a shared operator interface over selections, scans, joins, filtering, projection, grouping, consolidation, table completion and proof obligations. Dispatch once per batch over columns and use closures only for scalar expressions. Produce output by counting, prefix-summing and then materializing into exactly preallocated space, with a cap per step. Mark set, bag, sequence and linear occurrence semantics on every stream. Require explicit conversions. Apply demand propagation where proven to preserve the question. Compact batches by predictable thresholds, using the same governor as the evaluation.

## Primitives and seams

Write each hot inner loop as a primitive: a pure function over slices with a safe definition shaped to vectorize. Reslice every operand to one length, iterate in lockstep, work in fixed-size chunks and mask indices into power-of-two tables. Check the emitted instructions for each native microarchitecture level and for the WebAssembly vector instructions. A native form with run-time dispatch enters only as an [audited primitive](audited-primitives.md).

Use an in-house hash table with a fixed mixer per target, so hash order is never observable and no table reads entropy. Use integers only on a decisive path. Prefer sorted columns with merge and leapfrog joins, and hash only small build sides. Sort with an in-house radix sort and fall back to the standard unstable sort. Sort probe batches for locality before considering prefetch. Interpret the abstract machine with a match loop and superinstructions, and amortize dispatch over a batch.

Keep each piece of code that a later language feature would replace in one module: portable vectors, guaranteed tail calls, wide arithmetic, branch hints and per-target mixers. Each has a stable implementation today.

## Scheduling and limits

Work queues hold bounded resumable tasks. Split immutable inputs into deterministic chunks. Fix the partition count from the request and never from the worker count. Merge at defined barriers by semantic order. In a semi-naive round, charge committed derivations in sorted commit order. Separately account physical allocations and work including abandoned candidates. Preserve deterministic answers for deterministic budgets. Label host-triggered interruption separately.

Take workers from an executor the host grants. A native host runs morsels on threads over shared immutable batches with no copy. A WebAssembly host runs the same partitions as shared-nothing instances at one copy per batch. Merge in partition and morsel order, then sort and deduplicate, so the bytes match a single worker on every host.

Reserve capacity before queue expansion and before allocating results. Account retained indexes, dictionaries, table variants, proof edges, scratch, spill buffers and outstanding host transfers. Request spill only through an authorized host service. Spill is an append-only interface to immutable runs read at offsets. If spill is unavailable, choose another admitted plan or stop before exceeding a cap. Reuse typed arenas across rounds. The host binary chooses the global allocator and its build options. Large output uses paged or streamed delivery. A validation view over an empty rule must reuse the base graph.

Disallow nested blocking waits on the same worker pool. Use cooperative progress, bounded in-flight tasks, cancellation polling and rollback at safe points. Hold no engine lock across a host callback. Test one-worker execution, exhausted leases, cancellation at a barrier, a slow sink and two mutually dependent recursive queues.

## Observability

Expose scanned and retained rows, join candidates, rounds, redundant work, proof yield, peak bytes, reads, allocations, remaining frontiers and checkpoint bytes. Diagnostics must identify the limiting operator without exposing restricted terms. The engine cannot infer missing evidence from a timeout.

[Architecture index](../README.md)
