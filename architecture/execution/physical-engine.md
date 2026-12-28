# Physical execution engine

[Donor performance contract](https://github.com/Blackcat-Informatics/gmeow-ontology/blob/main/slices/grounding/logic/design/LOGIC-PERFORMANCE.md) · [Measurement plan](../qualification/benchmarks.md) · [Optimization strategy](optimization-strategy.md)

## Design point

Design performance and capacity for native 64-bit hosts with many cores and large memory. WebAssembly is one supported target. It compiles, passes the same tests and returns the same results. Its limits belong to that host's resource envelope and bound no other target. A primitive may have a target-specific form behind a seam when every form returns the same bytes.

## Storage and evaluation

Intern structural values at entry. Use branded dense IDs. Store a relation of any arity as immutable sorted column batches, tiered by size with a mutable tail. Use bitmaps for membership, deltas and tombstones. Global IDs and row counts are 64-bit. A column block stores its values at the narrowest width they need, with run-length and increment compression, so no block imposes a ceiling of 2^32 rows. Handles inside one arena segment are 32-bit. Carry one annotation column in a declared algebra: set, signed weight, semiring or lattice. Keep sources borrowed and append a derived overlay. Track base and derived provenance separately. Resolve full terms for an actual comparison, delivery or witness. Build indexes lazily by predicate, arity, binding pattern, graph and scope. The [storage comparison](#storage-comparison) has not promoted the column layout.

Specialize a relation by its declared laws. Store an equivalence as a union-find that records a reason for each union. Give a transitive relation a closure structure. Give every fact an identity usable as a term. Serve several sort orders from one cyclic index where measurement supports it. A specialized relation returns the answers and proofs of its tuple form.

Use a shared operator interface over selections, scans, joins, filtering, projection, grouping, consolidation, table completion and proof obligations. Dispatch once per batch over columns and use closures only for scalar expressions. Produce output by counting, prefix-summing and then materializing into exactly preallocated space, with a cap per step. Mark set, bag, sequence and linear occurrence semantics on every stream. Require explicit conversions. Apply demand propagation where proven to preserve the question. Compact batches by predictable thresholds, using the same governor as the evaluation.

## Storage comparison

The [batch store measurement](../../measurements/batch-store-against-rows/README.md) compares sorted column batches with block-width ids, joined a batch at a time, against a row-at-a-time materializing join over rows of full-width ids. The comparison and its rule were fixed before the batch store was measured. The result is **keep the baseline**. The batch store is not promoted, and the choice of store stays open.

The rule promotes when, at every arity and on both inputs, the batch store takes fewer search and logging steps together and fewer bytes for a row, returns identical facts and derivations, and has a median native elapsed time that is not higher. The first three clauses hold on all ten inputs. The elapsed clause fails on one input: on the deep input at arity 5 the batch store's median is 0.25 percent higher.

- **Work.** The batch store takes 2.6 to 3.7 times fewer steps and 3.2 to 4.2 times fewer bytes for a row. Its logging steps are lower on every input. Facts, fact numbers, derivations, certificate bytes and checking steps are identical. The reference check refuses all 320 corrupted derivations.
- **Elapsed time.** On the bulk inputs the batch store is 27 to 41 percent lower. On the deep inputs its median is lower at arities 2, 3, 4 and 6, by 4, 0.1, 13 and 18 percent, and higher at arity 5, at 173,356 microseconds against 172,924. It is higher in 9 of 25 deep readings and in none of 25 bulk readings, so its advantage on the deep inputs does not repeat from one invocation to the next. A reading is one invocation on one input, and each input has five.
- **Counters.** Each counter is one invocation of one arm alone and counts the whole process. On the bulk inputs the batch store runs 11 to 15 percent fewer instructions and 19 to 38 percent fewer cycles, as the clock does. On the deep inputs it runs 2 to 24 percent more instructions at every arity, and its cycles are 1.12, 0.95, 1.10, 0.99 and 0.89 of the baseline's for arities 2 to 6. At arities 2 and 4 its cycles are higher where its median elapsed time is lower, and a cycle count under load does not repeat: a later invocation of each arm, under a load average of 36 to 44, gives 0.97, 0.91, 0.91, 0.93 and 0.68. The counters do not settle the deep inputs.
- **WebAssembly.** Steps, bytes and results equal the native ones. Elapsed time against native is 0.96 to 1.36 for rows and 1.25 to 1.69 for the batch store. Under WebAssembly the batch store is slower than rows on all five deep inputs and faster on all five bulk inputs.

| Arity | Input | Search steps, rows | Search steps, batch | Logging steps, rows | Logging steps, batch | Certificate bytes | Checking steps |
|---|---|---|---|---|---|---|---|
| 2 | bulk | 13,811,328 | 3,726,511 | 1,723,943 | 1,696,275 | 262 | 62 |
| 2 | deep | 7,553,273 | 2,620,288 | 855,574 | 584,940 | 15,322 | 3,576 |
| 3 | bulk | 14,893,910 | 4,462,001 | 1,720,227 | 1,700,045 | 298 | 62 |
| 3 | deep | 7,866,778 | 2,790,661 | 855,572 | 589,308 | 17,366 | 3,576 |
| 4 | bulk | 19,148,830 | 5,227,036 | 1,745,679 | 1,726,641 | 334 | 62 |
| 4 | deep | 10,678,381 | 2,907,216 | 855,582 | 589,591 | 19,410 | 3,576 |
| 5 | bulk | 20,401,661 | 5,834,861 | 1,684,900 | 1,677,804 | 370 | 62 |
| 5 | deep | 11,524,409 | 3,114,048 | 855,585 | 596,005 | 21,454 | 3,576 |
| 6 | bulk | 23,784,949 | 6,656,068 | 1,717,260 | 1,713,024 | 406 | 62 |
| 6 | deep | 13,309,007 | 3,246,568 | 855,596 | 598,334 | 23,498 | 3,576 |

The certificate and the checking steps are those of the one derivation of the question, and they are the same for both arms.

| Arity | Input | Bytes for a row, rows | Bytes for a row, batch | Elapsed microseconds, rows | Elapsed microseconds, batch | Batch against rows | WebAssembly against native, rows | WebAssembly against native, batch |
|---|---|---|---|---|---|---|---|---|
| 2 | bulk | 24 | 7.5 | 242,779 | 142,511 | 0.587 | 0.98 | 1.30 |
| 2 | deep | 24 | 7.5 | 134,545 | 128,847 | 0.958 | 0.96 | 1.34 |
| 3 | bulk | 32 | 9.5 | 251,495 | 165,822 | 0.659 | 1.16 | 1.51 |
| 3 | deep | 32 | 9.5 | 125,164 | 125,018 | 0.999 | 1.36 | 1.59 |
| 4 | bulk | 40 | 9.5 | 288,463 | 211,652 | 0.734 | 1.08 | 1.25 |
| 4 | deep | 40 | 9.5 | 162,939 | 141,769 | 0.870 | 1.16 | 1.54 |
| 5 | bulk | 48 | 12.5 | 275,757 | 193,914 | 0.703 | 1.15 | 1.49 |
| 5 | deep | 48 | 12.5 | 172,924 | 173,356 | 1.002 | 1.22 | 1.34 |
| 6 | bulk | 56 | 13.5 | 294,416 | 208,264 | 0.707 | 1.12 | 1.50 |
| 6 | deep | 56 | 13.5 | 192,628 | 157,277 | 0.816 | 1.29 | 1.69 |

Each elapsed figure is the median over five invocations of the median of five runs. The WebAssembly figure is one invocation against that native median.

The evaluator reads the batch store. It does so because the alternative is far slower, and not because the comparison promoted the store. Through the facade on the same inputs, the evaluator of revision `2839f1a`, which keeps the rows of a relation in a map and scans it for each frame, takes 115 to 457 times the steps and 16 to 59 times the elapsed time for the same proofs. Each side of that comparison is one invocation. No public name, signature, documented contract, certificate or persistent format states the column layout, so the store can be replaced. Step counts follow the bytes a store holds, so another store reports other steps, and an attempt may then need another ceiling.

The cause of the result on the deep inputs is an inference, and no measurement isolates it. The batch store runs more instructions than the baseline on every deep input and fewer on every bulk input. The deep input is about 500 small rounds that are mostly lookups, and a seek that narrows one column at a time spends more instructions on a lookup than one search over whole rows does. At 512 nodes a store is 1 to 14 megabytes and stays in cache, so a line that the batch store saves is not yet a miss that it saves.

A change to the seek is judged by the same comparison, under the same rule and on the same ten inputs, together with deep inputs that the change was not tuned on. Those inputs are fixed before the run.

The figures are from 2026-12-24 on an AMD Ryzen AI Max+ 395 with 32 hardware threads, under a load average of 30 to 39. The toolchain is `rustc 1.103.0-nightly (47a8f579a 2026-12-20)`, and the release profile uses thin link-time optimization with one code generation unit. The measured store holds blocks of at most 4096 values at one, two, four or eight bytes a value, with no run-length or increment coding.

```sh
cargo run --release --manifest-path measurements/batch-store-against-rows/Cargo.toml -- check
cargo run --release --manifest-path measurements/batch-store-against-rows/Cargo.toml -- arms
cargo run --release --manifest-path measurements/batch-store-against-rows/Cargo.toml -- engine
perf stat -e instructions:u,cycles:u measurements/batch-store-against-rows/target/release/batch-store-against-rows arms 5 deep batch
cargo build --release --target wasm32-wasip1 --manifest-path measurements/batch-store-against-rows/Cargo.toml
node measurements/batch-store-against-rows/wasi.mjs measurements/batch-store-against-rows/target/wasm32-wasip1/release/batch-store-against-rows.wasm arms
```

## Primitives and seams

Write each hot inner loop as a primitive: a pure function over slices with a safe definition shaped to vectorize. Reslice every operand to one length, iterate in lockstep, work in fixed-size chunks and mask indices into power-of-two tables. Check the emitted instructions for each native microarchitecture level and for the WebAssembly vector instructions. A native form with run-time dispatch enters only as an [audited primitive](audited-primitives.md).

Use an in-house hash table with a fixed mixer per target, so hash order is never observable and no table reads entropy. Use integers only on a decisive path. Prefer sorted columns with merge and leapfrog joins, and hash only small build sides. Sort with an in-house radix sort and fall back to the standard unstable sort. Sort probe batches for locality before considering prefetch. Interpret the abstract machine with a match loop and superinstructions, and amortize dispatch over a batch.

Keep each piece of code that a later language feature would replace in one module: portable vectors, guaranteed tail calls, wide arithmetic, branch hints and per-target mixers. Each has a stable implementation today.

## Scheduling and limits

Work queues hold bounded resumable tasks. Split immutable inputs into deterministic chunks. Fix the partition count from the request and never from the worker count. Merge at defined barriers by semantic order. In a semi-naive round, charge committed derivations in sorted commit order. Separately account physical allocations and work including abandoned candidates. Preserve deterministic answers for deterministic budgets. Label host-triggered interruption separately.

Take workers from an executor the host grants. A native host runs morsels on threads over shared immutable batches with no copy. A WebAssembly host runs the same partitions as shared-nothing instances at one copy per batch. Merge in partition and morsel order, then sort and deduplicate, so the bytes match a single worker on every host.

Reserve capacity before queue expansion and before allocating results. The implemented engine holds the memory of its setup, runs, tiers, solutions, candidates, dictionaries, records, evidence, checks and output in the account of the attempt, as the [memory ceiling](../contracts/envelopes.md#implemented-ceilings) states. A merge holds its output block by block beside the runs it reads. Account retained indexes, dictionaries, table variants, proof edges, scratch, spill buffers and outstanding host transfers. Request spill only through an authorized host service. Spill is an append-only interface to immutable runs read at offsets. If spill is unavailable, choose another admitted plan or stop before exceeding a cap. Reuse typed arenas across rounds. The host binary chooses the global allocator and its build options. Large output uses paged or streamed delivery. A validation view over an empty rule must reuse the base graph.

Disallow nested blocking waits on the same worker pool. Use cooperative progress, bounded in-flight tasks, cancellation polling and rollback at safe points. Hold no engine lock across a host callback. Test one-worker execution, exhausted leases, cancellation at a barrier, a slow sink and two mutually dependent recursive queues. At saturation, cancel a blocked worker and verify that recovery is bounded and charges no work twice.

## Observability

Expose scanned and retained rows, join candidates, rounds, redundant work, proof yield, peak bytes, reads, allocations, remaining frontiers and checkpoint bytes. Diagnostics must identify the limiting operator without exposing restricted terms. The engine cannot infer missing evidence from a timeout.

[Architecture index](../README.md)
