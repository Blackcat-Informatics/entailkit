<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Joining a rule body under one reading

## Question and registration

Which physical plan uses the least work to deliver every solution with
its evidence? The [case record](case.json) SHA-256
`b2833ae864657c20ddee726192228785779adc74ef546249a3515c426a67fa61`
fixes the comparison before execution. The [protocol](../../architecture/research/protocol.md)
supplies the case schema and the [engineering comparison](../../architecture/research/engineering-comparisons.md)
supplies three hypotheses.

* On every cyclic body, delayed expansion holds at most one tenth as many
  partial tuples as batch.
* On every acyclic body, delayed expansion uses at most 110% of batch work.
* On the RIF path and every generated diagonal path and cycle, trie work
  is at most 120% of the cheaper indexed binary order.

Read each bound inclusively. One miss fails a hypothesis. For the first
two, give the same ratios against the binary order with lower work.
Use the larger partial peak across the two snapshots and total work for
the pair. Report the cheapest plan for each input in hindsight. The
selector has no access to that result. No result here changes the
[store](../../architecture/execution/physical-engine.md#storage-comparison)
or admits a plan into the engine.

## Consumer bodies

The following paths are relative to
[PurRDF](https://github.com/Blackcat-Informatics/purrdf/tree/a87fef1ca2fd3966a185527b006d527a03d31561).
The paths through the planner follow the source at this revision. The
measurement runs the bodies here with dense ids. It calls no PurRDF
code. These fixtures show reachability, with no estimate of frequency.

* **uncle** uses the RIF test in `crates/entail/src/rif/eval.rs`.
  A parent edge from x to y and a brother edge from y to z support
  one uncle relationship. The translator supplies two default graph quads to
  `compile` and `evaluate_guarded`. The planner finds a path and uses
  binary joins.
* **shacl3** and **shacl4** use the three predicates in
  `crates/shapes/tests/srl_language.rs`. The governed inference test
  sends 128 paths to both the triple and dataset entry points. A path
  starts at a distinct even key and ends at the next odd key, so none
  closes. The rule requires the last endpoint to equal the first.
  `crates/shapes/src/srl/lower.rs` lowers the three patterns to ordinary
  triple atoms or default graph quads. In `crates/shapes/src/srl/eval.rs`
  the scheduled evaluation reaches `crates/datalog/src/schedule.rs`
  with the planned join strategy. Both bodies reach a cyclic join even
  though they return no solution.
* **clash** uses the OWL RL constraint `cax-dw` in
  `crates/entail/src/calculus/cax.rs` and the disjointness fixture in
  `crates/entail/src/lib.rs`. Two disjoint classes have one common
  instance. All three atoms use default graph quads. The two type literals read one predicate in different
  positions. `crates/entail/src/calculus/mod.rs` lowers the inconsistency
  head while keeping the body. The OWL RL path through `close_graph` in
  `crates/entail/src/engine.rs` reaches `evaluate_guarded` and a cyclic
  join. The solution here witnesses a body match. PurRDF uses it to
  refuse inconsistent materialization.

In `crates/datalog/src/plan.rs`, each of the two triangles has three
distinct variable edges, constant predicates and a fixed partition.
Removing bridges leaves the whole triangle. The planned strategy in
`crates/datalog/src/seminaive.rs` and the schedule takes the hybrid path
in `crates/datalog/src/seminaive/join.rs` for these certified components.
Each has one leapfrog group and no base-only read. This establishes a
consumer for the multiway operation independently of the generated data.

## Contract and controls

A question is one application of a positive body. The rule is fixed by
the request. Return the entire sorted collection of triples of reading,
substitution and ordered source positions. A second occurrence with the
same values supplies a second derivation. It earns no second judgment.
A signed atom selects exactly its own sign. A reading names one
combination of world, standpoint, time and path. Membership in several
readings permits a fact in each one separately. No bridge is admitted.
Rebuild from the surviving claims after removing source B. This second
snapshot is an experimental intervention on every fixture.

The generated bodies have three atoms. Path and fan use xy, yz and zw.
Cycle, hub and dense close with zx. Each diagonal case uses equal keys.
Fan and hub force y to zero. Dense supplies every ordered pair at all
three positions. The four layouts keep positive data, require a negative
middle atom with a positive distractor, split signed claims into four
readings, or share them between adjacent readings with repeated source
occurrences. The case record specifies all key, source and mask rules.

The oracle tries raw source positions in order. It unifies variables
directly, without a join index. A separate replay checks every premise
against the original input, reading, sign, position, binding and withdrawal
state. Byte comparison to the oracle checks completeness and multiplicity.
The search receives no expected table. The response uses an eight-byte
length followed by a one-byte reading, four 32-bit terms and three 64-bit
source positions per proof, with unused slots zero. Each snapshot counts
once. A missing table, unchecked result or invalid proof earns nothing.
A wrong table, an overrun or a widened reading invalidates the comparison.

For each signed shape, path and triangle, run all six plans on every
subset of two small inputs before and after withdrawal.

* Three binary relations on two terms give 4,096 subsets in one reading.
  Withdraw the first possible fact.
* Six occurrences give 64 subsets in two readings. The first two atoms
  have equal pairs in separate readings. The last atom belongs to both.
  The first reading also has two occurrences of the first premise.
  Withdraw only one. With all six occurrences present the three proofs
  become two, one per reading.

Replay also rejects a proof whose first premise belongs only to one
reading and whose middle premise belongs only to the other. The terms,
signs and positions still match. Three separate mutations fail these
controls. Checking the reading of only the first premise accepts the
mixed proof. Ignoring reading membership during indexing returns an
extra proof. Keeping only one occurrence per pair loses a proof.

Other controls exercise invalid occurrence ids, a changed binding,
reversed type premises, the other sign, a withdrawn fact, missing
occurrences and substitutions, and an unknown layout.

## Plans and accounting

Each arm partitions the same raw claims and builds sorted two-column
indexes with source positions. The order of the columns follows the
first bound variable or the trie order. Predicate and graph are constants
of the partition. All plans restore authored premise order.

* **Batch** constructs annotated runs with `Records` and calls
  `Solutions::extend` in body order as in
  [the production round](../../crates/entailkit-datalog/src/rounds.rs).
  The runs retain the predicate and any graph column. Expand the
  occurrences of each distinct row through its annotation. The comparison
  includes this translation, with one run per literal and no tier merges.
* **Forward** and **reverse** materialize binary steps in opposite orders.
  Seek the range for the bound key or both keys. Stream the final step
  to the output.
* **Delayed** groups first rows by y on a path and by the full pair on a
  triangle. Probe the next range before expanding any group. Delay the
  first endpoint on a path and the product of occurrences on both shapes
  until the rest of the body matches.
* **Trie** implements generic join for binary predicates. At each variable
  in increasing order, restrict every incident relation by the prefix.
  Intersect the sorted projections by seeking lagging cursors to the
  greatest current key. Skip all copies of a value together. Enumerate
  premise occurrences only at a full binding. This is the worst-case
  optimal join up to logarithmic seek costs for the distinct rows.
* **Selector** detects the three-edge, three-variable triangle in this
  domain and uses trie there and forward elsewhere. Its measured work
  includes dispatch. **Choice** measures the decision alone twice per
  request, once per snapshot. Very small differences from load can have
  either sign.

Count partial tuples concurrently live between body steps. For batch
and binary this includes old and new partial tables during a step.
For delayed and trie it counts the retained prefix frames. Exclude the
empty seed, input indexes and final solutions. Payload counts live
column values and annotations or full native frames. Index bytes count
sorted row payload and, for batch, the current run and retained annotation
maps. These logical sizes exclude spare capacity, transient sort buffers
and headers. Process peak resident bytes include the runtime, inputs,
expected tables and all scratch. They do not isolate allocator peaks.

Use the registered Linux host with one worker pinned to CPU 8, a 1 GiB
address space limit and a 30 second process timeout. Each cold request
rebuilds its indexes. Count retired user instructions with `perf stat`.
Subtract median instructions of the input-only process from the median
for each mode and divide by the number of requests. The load reads the
same input and oracle tables. The difference includes planning, setup,
lookup, logging, sorting, checking and encoding both tables. Elapsed
nanoseconds cover the in-process loop. The raw resident high water mark
comes from `VmHWM`.

This single-logic experiment uses one address space cap. It makes no
engine step, time, population or combination claim. It measures no
external solver, update maintenance or recursive fixpoint. The shapes
share rules and have no independent tuning population. No confidence
interval or comparison between logic arms follows.

## Reproduction

Build on the registered EntailKit revision with this measurement
directory present. The measured sources are at
`7797946c0144640bc7ab537c463ac1d939eaef16`. The release build uses
`rustc 1.103.0-nightly (47a8f579a 2026-12-20)` on
`x86_64-unknown-linux-gnu`. The executable digest identifies the
measured binary. The build has no guarantee of byte identity across
checkouts. From the repository root run the following commands.

```sh
cargo build --locked --release --manifest-path measurements/join-plans/Cargo.toml
cd measurements/join-plans
python3 ../../tools/score.py check case.json
python3 study.py measure > results.csv
python3 study.py summary > summary.csv
```

The program requires Linux process counters and permission to measure
retired user instructions. A failed process stops collection. Summarizing
requires the entire schedule in order. The raw rows give the process
totals and peak sizes. The summary gives work per pair, transmitted
bytes, the selector cost divided by the cheapest plan, and the
applicable ratios. An empty ratio is outside the registered test.

## Results

The [raw runs](results.csv) SHA-256
`14d817256e732794ec616bc11f6cff54815a99a1788965385e799c57a87db09f`
contain all 1,056 process samples. The [per-case summary](summary.csv)
SHA-256 `6ad2930e150a4ea18b006ecbd59edc449b158ee7fffb843ac06d29982db5bd15`
reports all 44 workloads. The measured binary has SHA-256
`5e89e48d4e70bf027a41d212ff1637ed3855047e0015030687bff7b7948ce0ae`.
All six executions agree with the oracle on the 8,320 tiny inputs in
both snapshots. These controls run outside the measured requests.
All 88 requested tables match on every measured repeat.
Every one of the 8,658,432 emitted proofs across the loops passes replay.
There are no missing samples, stops or rejected answers.

**Only the acyclic bound against batch holds throughout.** The middle
column counts cases that meet the bound. Ratios below one favor the
candidate. The binary reference always uses the order with lower work.
Batch work includes sorting the harness index, translating it into
`Records`, sorting those records and restoring occurrences. The ratio
compares the full plans, including that setup.

The registered path bound covers acyclic bodies by variable structure.
The RIF body is a two-edge path. The eight generated paths and eight
fans have the same three-edge path body. Fans change the distribution
of the middle key. Four of the six misses against the cheaper binary
order are fans and two are diagonal paths.

| Test | Meets bound | Median ratio | Largest ratio |
| --- | ---: | ---: | ---: |
| Delayed partial peak / batch, cyclic, at most 0.10 | 24 of 27 | 0.008 | 1.000 |
| Delayed partial peak / binary, cyclic, at most 0.10 | 23 of 27 | 0.016 | 1.000 |
| Delayed work / batch, acyclic, at most 1.10 | 17 of 17 | 0.216 | 0.314 |
| Delayed work / binary, acyclic, at most 1.10 | 11 of 17 | 1.025 | 1.454 |
| Trie work / binary, favorable, at most 1.20 | 1 of 17 | 1.727 | 2.677 |

The small clash holds two partial tuples under both batch and delayed.
On the diagonal cycle of size 16 the split and shared layouts hold eight
and sixteen batch tuples respectively, against two delayed. These three
cases refute the tenfold claim. At the opposite extreme, the plain hub
of size 128 reaches 16,512 under batch and two under delayed. Delayed
still probes the many candidate pairs. Reversing the order starts with
the selective closing edge and wins on every hub.

### Work by caller

The entries are retired user instructions per pair of tables, rounded to
the nearest instruction. The RIF case alone meets the insurance bound.
On both SHACL cases, the trie can reject the rule at its first variable
because the even and odd endpoints have no common value.

| Body | Batch | Forward | Reverse | Delayed | Trie | Selector |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| RIF uncle | 20,513 | 3,955 | 4,209 | 3,563 | 4,484 | 3,958 |
| SHACL triples | 876,599 | 160,340 | 184,444 | 171,230 | 105,849 | 105,944 |
| SHACL quads | 948,414 | 160,332 | 184,453 | 171,207 | 105,881 | 105,902 |
| OWL RL clash | 31,493 | 5,129 | 6,418 | 4,536 | 5,650 | 5,697 |

### Lowest work on generated data

| Body | Keys | Plain | Signed | Split | Shared |
| --- | ---: | --- | --- | --- | --- |
| Path | 16 | delayed | delayed | delayed | delayed |
| Path | 128 | forward | forward | forward | reverse |
| Fan | 16 | forward | forward | delayed | delayed |
| Fan | 128 | forward | forward | reverse | reverse |
| Cycle | 16 | delayed | delayed | delayed | delayed |
| Cycle | 128 | forward | forward | forward | reverse |
| Hub | 16 | reverse | reverse | reverse | reverse |
| Hub | 128 | reverse | reverse | reverse | reverse |
| Dense | 8 | forward | forward | trie | delayed |
| Dense | 16 | forward | forward | forward | delayed |

Changing the sign with distractors leaves every winner unchanged.
Partitioning changes the winner on both fans and the smaller dense
triangle. Sharing changes it again on some inputs. The shared layout
also changes the number of occurrences, so it cannot isolate the cost
of a label alone. Five minima lead the next plan by less than one
percent. Treat these as observed rankings only.

Across the callers and generated cases, forward wins 15, delayed 14,
reverse 12 and trie three. The selector chooses the minimum on ten
inputs. Its median work divided by the minimum is 1.268. The largest
ratio is 2.411 on the plain dense triangle of size 16. The choice alone
has a median difference from load of 48 instructions per pair. Six
differences are negative, all with only two pairs per process. Those
samples cannot resolve the isolated cost. The full selector includes it.

### Peak sizes

These maxima are separate across all inputs. The raw runs retain the
figures for each process. Every column after tuples counts bytes.

| Plan | Partial tuples | Partial payload | Index | Resident |
| --- | ---: | ---: | ---: | ---: |
| Batch | 16,512 | 460,800 | 19,488 | 6,000,640 |
| Forward | 16,512 | 660,480 | 12,288 | 5,857,280 |
| Reverse | 4,352 | 174,080 | 12,288 | 5,447,680 |
| Delayed | 2 | 80 | 12,288 | 5,246,976 |
| Trie | 3 | 120 | 12,288 | 5,246,976 |
| Selector | 16,512 | 660,480 | 12,288 | 5,931,008 |

On these bodies delayed expansion limits intermediate growth. A cycle
alone predicts work poorly. A useful comparison for a specific caller
includes the selective binary order as well as the trie, and holds
evidence and the output projection fixed.
