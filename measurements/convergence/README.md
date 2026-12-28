<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# When a signed update has settled

## Registration

An empty change in the requested pair of signs is a proposed stopping
rule. Reject it on one false answer or premature absence. Compare it
with draining all positive work and then evaluating the completed lower
dependencies. Require every settled signed table and every delivered
answer to agree with a fresh traversal of the selected graph. Agreement
on a finite family establishes no equivalence.

The [case record](case.json) SHA-256
`9e2225adbfdc2cb720607a0191e8ef38be798ef314988a0643eb2212a787603f`
fixes the inputs, judgments and ceilings under the
[protocol](../../architecture/research/protocol.md). Use EntailKit
`e084d8cee21d907aabc9051085c8a34f907dabf3` for the engine. The
[update contract](../../architecture/execution/incremental-reasoning.md)
requires internal convergence. This is a deterministic engineering
test of one logic. No statistical, latency or combined logic claim follows.

## What an empty delta can establish

[Fixing the Fixpoint](https://arxiv.org/abs/2610.00530), sections 2,
5 and 7, distinguishes three observations.

* With fixed inputs, an empty addition across every relation in an
  inflationary semi-naive round closes that positive component.
* Differences of successive input versions can cancel at one depth
  and disagree at the next. Figure 3 shows this for transitive closure.
* Stability of the internal circuit state with zero output suffices
  for external convergence. The converse needs additional hypotheses.

The [native round](../../crates/entailkit-datalog/src/rounds.rs)
tests growth across the entire recursive component and continues to
the remaining strata. On a change of selection the
[maintainer](../../crates/entailkit-datalog/src/maintain.rs) retracts
unsupported facts and restarts affected strata. It does not subtract
successive streams of deltas. The experiment tests a different way
to lose information, by observing only one ground atom while another
row can still enable a rule. The circuit theorem does not by itself
prove a property of this implementation.

## Inputs and checks

Use paths of 3, 8 and 32 nodes, numbered from zero. For each path also
close a cycle from the last node to zero. Edges stay fixed. Start with
no reach claim. Add the sole positive seed at zero, add explicit
opposition at the target, add a block there, remove the block, remove
the seed and finally remove the opposition. A removal adds no denial.

The native scopes `graph`, `seed` and `deny` contain the fixed edges,
the seed and the negative claim respectively. Only the latter two
change selection. The snapshot names the prepared theory and each
edit determines which claims it admits.

The native theory uses the single positive recursive implication
`reach(y) <- reach(x), edge(x,y)`. The negative sign is a separate
predicate. The **experimental** upper stratum inside this package alone
admits `visible(last) <- reach(last), not blocked(last)`. It carries the
explicit opposition unchanged. The complete block table is one Boolean
flag. Admission compares the two fixed levels, zero for the block and
one for the output. Equal levels fail the check. This admits no negation
or new rule into EntailKit.

The diagnostic loop saves the reached set and the next frontier. Each
round reads every edge once and propagates only the previous frontier.
Compare the target just before and just after the round. Record the
first equal pair, then continue through the first empty frontier. With
one possible seed, withdrawal clears the reached set outright. Thus
deletions test native withdrawal and the settled answers. Only insertion
tests the stopping rule on a growing diagnostic frontier. A fresh
depth-first traversal rebuilds adjacency and reachability after every edit.

The native stream retains one materialization across edits. Check its
positive closure with the kernel and compare every edge and reach row
with the rebuild. In a `closure` record the signed labels combine that
positive slice with the explicit opposition input. Both public schedules
check the negative side independently. Evaluate the upper stratum only
on the completed lower table. Only `settled` records, emitted after both
public schedules agree, supply inputs to later experiments.

## Accounting boundary

The public investigation pays for admission, reading, maintenance,
search, logging, checking, delivery and typed stops. Compare one funded
attempt per edit with cancellation after leasing, two leases just large
enough for admission and a stop, and a funded continuation. Give each
schedule one 4,194,304-step budget for the full trace. Run separate
cold seeded questions at each power of two from 256 to that cap. Keep
every open side in the denominator. Charge the exact closure stream
and its kernel checks to a separate ledger with the same aggregate cap.
Preparation has a separate grant of 4,194,304 steps, source units and
expanded occurrences each. Diagnostic scans and oracle work are
separate from native engine steps.

**Memory.** Logical state bytes count the diagnostic relation masks and
pending work. Proof bytes count the inline native closure and the owned
slices of its tables and derivation for the positive slice alone.
The Linux process high water mark from `VmHWM` covers the inputs,
evaluator, checker, oracle, buffers and runtime together.
The pinned engine reports `Measure::NotCounted` for
both peak memory and retained continuation storage. These native counts
are unavailable. Neither a logical mask nor the process measurement
estimates a native continuation's allocation. The comparison makes no
claim about enforcing a memory ceiling.

## Reproduction

Use the pinned engine with this package on Linux x86-64. From this
directory run the following commands. Each graph starts a fresh process.
The resident peak can vary between runs.

```sh
set -eu
python3 -B ../../tools/score.py check case.json
cargo build --locked --release
for n in 3 8 32; do
    for shape in path cycle; do
        target/release/convergence "$shape" "$n"
    done
done
```

The release build uses `rustc 1.103.0-nightly (47a8f579a 2026-12-20)`
with `-D warnings -C target-cpu=native` on `x86_64-unknown-linux-gnu`.
The host runs Linux 7.3.8 on an AMD Ryzen AI Max+ 395 with 98,487,696
KiB of memory. The step counts, stop behavior and availability of
continuations describe the pinned engine. The record grants no clock.
Elapsed time and peak live bytes are unavailable. There are no
`entailkit.run.v2` records or comparisons of arms under the protocol.

## Results

**Reject the first unchanged projection as a stopping rule.** On all
six graphs the seed insertion leaves the target unchanged after one
round and supported after further propagation. The
[raw results](results.txt) SHA-256
`03c42bc7cf3ff81423988e3f9d0cfd76e410c36f81f7fe8065ae264a8c07f044`
include every round, closure, lease and cold request.

### Smallest counterexample

Take edges `0 → 1 → 2` and ask about node 2. Insert only `+reach(0)`.
The first round adds node 1. The target still has neither sign, but
node 1 remains to be processed. The second round adds node 2, and
the third drains the frontier. The kernel rejects a closure missing
node 2 at the recursive rule, spending 55 steps on a separate control
ledger.

Enumerating all 68 loop-free directed graphs on two or three nodes
with the seed and distinct target fixed gives this minimum by vertices
then edges. Removing either edge or the seed removes the separation.
With two nodes any path to the target already has a direct edge.
The counterexample concerns the proposed projection test. The native
evaluator completes the propagation.

### Settled answers

All 42 positive closures pass kernel replay and agree row for row
with fresh traversal. Both public schedules agree on both signs in
all 42 states. Counting the target and the experimental view once
each gives 84 correct judgments. The changes are the same at all
three sizes on both shapes.

| State | Reach at last | Visible at last |
| --- | --- | --- |
| Initial | Neither | Neither |
| Add seed | Supported | Supported |
| Add opposition | Both | Both |
| Add block | Both | Opposed |
| Remove block | Both | Both |
| Withdraw seed | Opposed | Opposed |
| Withdraw opposition | Neither | Neither |

The block changes only the upper stratum. A negative dependency on
that same stratum fails admission. Removing the last seed clears every
positive reach row even on the three cycles. Explicit opposition
survives until its own withdrawal.

### Work and storage

The diagnostic loop uses eight bytes for reached nodes and eight
for pending nodes. Reads count edge visits across all seven states.
Repeats count visits after the first scan of each state. The two
rightmost columns give the largest positive closure in bytes and the
whole process resident peak in bytes.

| Graph | Reads | Repeats | Closure steps | Logging | Checking | Proof bytes | Resident bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Path 3 | 18 | 4 | 1,468 | 349 | 605 | 616 | 4,120,576 |
| Cycle 3 | 27 | 6 | 1,742 | 426 | 754 | 704 | 3,993,600 |
| Path 8 | 98 | 49 | 4,118 | 964 | 2,110 | 1,616 | 4,132,864 |
| Cycle 8 | 112 | 56 | 4,452 | 1,041 | 2,319 | 1,704 | 4,165,632 |
| Path 32 | 1,178 | 961 | 25,250 | 3,916 | 17,686 | 6,416 | 4,255,744 |
| Cycle 32 | 1,216 | 992 | 25,872 | 3,993 | 18,183 | 6,504 | 4,272,128 |

Closure steps include logging and checking. Across the six streams
the remaining steps pay for reading (2,844), maintenance (2,758)
and search (4,954). The diagnostic loop makes 2,649 edge visits,
including 2,068 repeats. Those visits describe the full scan per
round in the diagnostic loop. The native engine uses indexed joins.

### Public attempts

The two schedules share the same inputs and each has its own budget.
The table gives steps. Replay counts the steps the
[investigation](../../crates/entailkit/src/investigation.rs) identifies
as repeated work, including rereading when continuing from facts. Each
total includes its replay. The last column gives the smallest tested
cold grant that settles the seeded question.

| Graph | Uninterrupted | Interrupted | Replay in each | First cold grant |
| --- | ---: | ---: | ---: | ---: |
| Path 3 | 1,123 | 1,231 | 405 | 512 |
| Cycle 3 | 1,228 | 1,336 | 425 | 512 |
| Path 8 | 2,498 | 2,606 | 800 | 1,024 |
| Cycle 8 | 2,603 | 2,711 | 820 | 1,024 |
| Path 32 | 9,158 | 9,266 | 2,696 | 4,096 |
| Cycle 32 | 9,263 | 9,371 | 2,716 | 4,096 |

On each graph interruption adds 108 steps for admissions and stops.
The 42 cancellations and 84 minimal leases across the traces all stop
before reading and leave both sides open. Every funded continuation
finishes. This exercises the admission boundary. It gives no estimate
of the price of resuming from midway through a join. Each investigation
holds one step in reserve for a refused lease. All balances reconcile.

An idle attempt adds no new fact progress or evidence identity under
the public accounting. Each uninterrupted trace has three idle attempts
among seven. The block edits repeat the same native request and the
final withdrawal returns to the initial selection. Each interrupted
trace has 24 idle attempts among 28. In the separate cold grid, 76
of 90 requests complete and the other 14 leave both signs open. No
stopped attempt supplies a settled record.

## Repeated stops during evaluation

The [supplemental case](resume.case.json) SHA-256
`fce470fd08066acfe2e1e518193573de87a3c626538af098ac9a5c67b4e9ed94`
fixes two further schedules on the same six graphs. Each starts its
own investigation with the same aggregate ceiling. Both use the same
independent rebuild, kernel closure and signed checks. The supplement
emits no `settled` rows. Only the original 42 records supply downstream
inputs.

At each edit, grant the starting amount up to three times. After
three stops, double it for each further attempt. Stop granting on
completion and fail if the sixteenth attempt leaves a sign open.
The next lease continues the preceding attempt, including after a
stop. Each grant is bounded by the remaining balance.

* The short schedule starts at 90, 220 or 1,000 steps by graph size.
* The boundary schedule starts one step below the cost of the
  uninterrupted opposition insertion on that graph. The receipt
  includes a final output step. Reserving that step for a stop leaves
  too little for the delivery of the second proof.

Every stopped report must be undetermined. In this fragment the
derivations precede the interpretation, so a stop may leave a checked
derivation and an open side. Reject any claim of absence at a stop.
Verify every surviving piece again under the same scope selection and
require the identical judgment. The `recheck` column includes the
additional admission and verification under the aggregate ceiling.
Its cost enters total spend separately from the interrupted lease.
The carried work of the next attempt excludes this independent check.

Use the same build as above. Run the supplement from this directory.

```sh
set -eu
python3 -B ../../tools/score.py check resume.case.json
for n in 3 8 32; do
    for shape in path cycle; do
        target/release/convergence --resume "$shape" "$n"
    done
done
```

### Cost of resuming

The [supplemental results](resume.txt) SHA-256
`d508d8050fce0f226415d9eaf0fa92810141492b58e32cde2471b1c156b4d0e0`
show that smaller grants can more than double the work. On the path
of 32 nodes, starting at 1,000 steps raises total spend from 9,158
to 18,773 steps and replay from 2,696 to 12,238. All 84 completed
attempts across both schedules agree with the fresh traversal.

For each graph the short schedule comes first. Start, recheck, spend
and replay are in steps. Spend includes both replay and rechecks.
Repeated counts stops after the first stop on the same edit with
work carried forward. Partial counts stops with a checked derivation.

| Graph | Start | Attempts | Stops | Repeated | Partial | Recheck | Spend | Replay | Idle |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Path 3 | 90 | 25 | 18 | 11 | 2 | 20 | 2,470 | 1,636 | 13 |
| Path 3 | 171 | 9 | 2 | 0 | 1 | 36 | 1,349 | 584 | 3 |
| Cycle 3 | 90 | 28 | 21 | 14 | 2 | 20 | 2,818 | 1,887 | 16 |
| Cycle 3 | 181 | 10 | 3 | 0 | 1 | 36 | 1,556 | 702 | 3 |
| Path 8 | 220 | 21 | 14 | 8 | 1 | 10 | 4,850 | 3,064 | 11 |
| Path 8 | 386 | 9 | 2 | 0 | 1 | 96 | 2,966 | 1,161 | 3 |
| Cycle 8 | 220 | 23 | 16 | 9 | 1 | 10 | 5,261 | 3,382 | 12 |
| Cycle 8 | 396 | 9 | 2 | 0 | 1 | 96 | 3,082 | 1,192 | 3 |
| Path 32 | 1,000 | 20 | 13 | 8 | 0 | 0 | 18,773 | 12,238 | 12 |
| Path 32 | 1,418 | 10 | 3 | 1 | 1 | 384 | 11,675 | 4,813 | 3 |
| Cycle 32 | 1,000 | 20 | 13 | 8 | 0 | 0 | 18,898 | 12,278 | 12 |
| Cycle 32 | 1,428 | 10 | 3 | 1 | 1 | 384 | 11,803 | 4,856 | 3 |
| Total | — | 194 | 110 | 60 | 12 | 1,092 | 85,501 | 47,793 | 94 |

All 110 stopped attempts paid for reading. Of these, 53 paid for
search, 31 for maintenance and 69 for checking. These counts overlap.
Both sides remained open at 98 stops. Six stops during seed withdrawal
on the short schedule retained only opposition. On every graph the
boundary schedule retained only support at the first stop during
opposition insertion. All 12 surviving derivations passed a second
check. No stop claimed absence or supplied a settled record.
