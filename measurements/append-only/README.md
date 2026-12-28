<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# The cost of an append-only source

## Question

Does a declaration that the source only appends save at least 30% of
resident index bytes in a signed rule investigation? The
[case record](case.json) SHA-256
`a63be53cfc067b0511e422e94a1ced5833fca28671044c4460491f411eea18f3`
pins the comparison under the [research protocol](../../architecture/research/protocol.md).
The [engineering comparison](../../architecture/research/engineering-comparisons.md)
applies to the insert stream. Measure the source index and the actual
native continuation together at its last insertion. A single graph above
70% of the mutable total defeats the proposed reduction.

This package tests an experimental host index. The native maintainer
uses its ordinary mutable storage throughout. The two variants use the
same signed evaluator, evidence checker, input identifiers, order of
arrival and permissions. The declaration changes how the host stores
the evidence and whether it accepts a correction. It grants no access.

## Admission and updates

The host admits a fixed manifest. Each event has a sparse key
`17 + 3i` at position `i` from zero, a signed relation with arguments,
an origin, an evidence scope and a declaration. Each scope holds one
claim. The empty scope `base` names the question. The index supplies
the active scope set to a real `Investigation` at every update.
The engine host accepts any prepared scope. The manifest determines
what enters preparation and the investigation envelope bounds what a
lease can select. The second preparation omits the seed entirely.

| Origin | Claim | Scope | Mutable variant | Declared variant |
| --- | --- | --- | --- | --- |
| network | `+edge(i,j)` | `edge-i` | Mutable | Append only |
| witness | `+reach(0)` | `seed` | Mutable | Append only |
| objection | `-reach(last)` | `deny` | Mutable | Mutable |

The mutable store is a `BTreeMap` keyed by event identifier, with
individual removals by key. The append store is a vector of keys and
records in strictly increasing order. Both retain every active claim's
scope and origin. The declared variant keeps the map for objection.
The controls reject a changed origin, relation, scope or declaration,
an out-of-order append, deletion from the log and a seed supplied after
loss of permission.

Use successor paths on 8, 32 and 128 nodes from zero, each also with
an edge from the last node to zero. The only rule derives `reach(y)`
from `reach(x)` and `edge(x,y)`. Ask for both signs at the last node.

1. Activate the first half of the edges, rounding down.
2. Add the sole positive seed.
3. Activate the remaining edges.
4. Insert explicit opposition. The insertion prefix ends here.
5. Request deletion of the seed. The mutable index accepts it and the
   old proof fails against the selected scopes. The declared index
   refuses the operation, keeps the same selection and verifies the proof.
6. Revoke access to the seed in both cases. Prepare a new snapshot and
   investigation without that claim or scope. Challenge it with the old
   continuation, the old proof and a request to read the revoked scope.
7. Remove the mutable opposition.

Deletion and loss of access are separate operations. The controlled
source follows its declaration. A provider that silently loses or
changes a record lies outside this experiment. Only the permission
change authorizes the fresh admission here. The host keeps the old
proof to test rejection. The observation concerns reuse as evidence
and gives no guarantee of memory erasure.

## Evidence and resources

Apply the checks in the [convergence study](../convergence/README.md).
At every step require a completed native investigation with both signs
decided. Independently maintain a positive materialization, saturate it
and check its exact closure in the kernel. Rebuild the expected graph
from the shape and operation, without consulting either source index.
Traverse it from the active seed. Compare every edge and positive reach
row and determine opposition from the separate edit. A stop or a wrong
decision fails the run.

Each admission grants the investigation 8,388,608 steps. The two grants
cover a whole trace, including explicit rechecks and refusals. Each
exact closure stream has a separate ledger of the same size. Each
preparation has the same ceiling in steps, source units and expanded
occurrences. A `settled` row gives cumulative steps within its snapshot
and the public evidence entries for that answer. Totals add the two
snapshot balances. Host work such as building the index, preparing
the theory and independently rebuilding the answer enters the allocation
and elapsed measurements.

Use the single-thread window of `thin-rust-alloc-probe` 0.1.1, the
allocator interface used for [plain entailment](../plain-entailment/README.md).
A dedicated replay
per variant ends at the fourth insertion. Drop the continuation and
the source index separately and measure each decrease in live requested
heap bytes. Add the inline size of each value. This counts owned spare
capacity. It excludes allocator metadata, the prepared theory, receipts
and the separate diagnostic materialization. Shared allocations still
held elsewhere contribute no decrease.

Each complete run measures allocations, requested bytes and peak working
bytes from first preparation through restricted evaluation and teardown.
The live heap sample at the fourth insertion includes the prepared
theory, both evaluation states, receipts, index and saved proof. It
excludes inline values. Charged heap returns to zero after teardown.
Elapsed nanoseconds cover this whole operation, excluding formatting.
Three paired runs per graph alternate which variant starts. The
post-prefix interventions differ. The timing describes the full traces
and supports no speed or population claim.

## Reproduction

Use the engine at `b8693bc87f2bb11db3ca1e4953b75276115a2355` and this
measurement directory on Linux x86-64. Run from this directory.

```sh
set -eu
python3 -B ../../tools/score.py check case.json
cargo build --release --locked
target/release/append-only
```

The measured release build uses `rustc 1.103.0-nightly (47a8f579a 2026-12-20)`
and `-D warnings -C target-cpu=native`. The host runs Linux 7.3.8 on an
AMD Ryzen AI Max+ 395 with 98,487,696 KiB of memory.

## Results

**The 30% reduction fails on all six graphs.** The best reduction is
8.17% on the path of 128 nodes. On that path the source index alone
shrinks from 20,454 to 12,486 bytes, a reduction of 38.96%. The native
continuation still owns 77,119 bytes. The experiment supplies no reason
to replace the mutable baseline.

The [raw records](results.txt) SHA-256
`0146773cb12ca00c773ffb58aedfe443a160393d9658676bbf9975d91dcb424a`
include 12 footprint replays and 36 complete traces. The columns below
give bytes at the common last insertion. Continuation bytes match within
each pair. Savings are one minus declared total divided by mutable total.
A negative value means the declared variant uses more space.

| Graph | Mutable index | Declared index | Continuation | Mutable total | Declared total | Savings |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Path 8 | 1,046 | 1,686 | 6,271 | 7,317 | 7,957 | −8.75% |
| Cycle 8 | 1,056 | 2,336 | 7,474 | 8,530 | 9,810 | −15.01% |
| Path 32 | 5,862 | 3,846 | 21,111 | 26,973 | 24,957 | 7.47% |
| Cycle 32 | 5,872 | 6,416 | 21,802 | 27,674 | 28,218 | −1.97% |
| Path 128 | 20,454 | 12,486 | 77,119 | 97,573 | 89,605 | 8.17% |
| Cycle 128 | 20,464 | 22,736 | 77,811 | 98,275 | 100,547 | −2.31% |

The declared index retains the mutable map for one opposing claim.
The path fills its append vector with one seed and one fewer edge
than nodes. Closing the cycle adds one entry. The resident cost of that
entry includes the spare space from growing the vector. These points
say little about a different layout or a vector sized in advance.

### Checked updates

All 252 signed answers in the full traces agree with fresh traversal.
The 48 registered judgments count each common state once and distinguish
the two outcomes of the deletion request. Both insertion prefixes yield
neither, neither, supported and both. Explicit opposition leaves the
positive derivation intact.

After mutable deletion the answer is opposed. The old proof fails the
scope check. After refused deletion the answer remains both and the
old proof still verifies. The restricted admission then gives opposed
in both variants. The old proof and continuation fail the snapshot
checks, and the investigation rejects the old scope. Removing the
opposition gives neither. A cycle retains no unsupported reach row.

### Total costs

Each pair below gives the mutable then the declared value. Steps for
the common prefix and restricted investigation are equal between
variants. Restricted steps include stale input checks, the new signed
answer and retraction of opposition. Public totals include opening,
both phases, correction and rechecks. Public checking is part of that
total. The exact closure column includes its own kernel checks on the
separate ledgers.

| Graph | Prefix | Restricted | Public total | Public checking | Exact closure |
| --- | ---: | ---: | ---: | ---: | ---: |
| Path 8 | 1,743 | 653 | 2,718 / 2,852 | 624 / 732 | 3,615 / 3,928 |
| Cycle 8 | 1,881 | 711 | 2,942 / 3,062 | 700 / 799 | 4,001 / 4,336 |
| Path 32 | 7,122 | 2,280 | 10,480 / 11,154 | 2,880 / 3,384 | 19,261 / 22,862 |
| Cycle 32 | 7,349 | 2,338 | 10,793 / 11,453 | 3,028 / 3,523 | 19,880 / 23,575 |
| Path 128 | 37,666 | 8,957 | 50,730 / 53,560 | 20,544 / 22,632 | 160,175 / 211,488 |
| Cycle 128 | 38,189 | 9,015 | 51,339 / 54,155 | 20,980 / 23,059 | 161,666 / 213,361 |

The full traces include a successful deletion in one variant and a
refused deletion with a live positive derivation in the other. The
cost difference includes the extra proof and table work that follows
from those distinct answers. It cannot isolate a cost of indexing.

The allocation and time table gives medians of the three runs. Traffic
and peak working storage are in bytes. Elapsed time is in microseconds,
rounded to the nearest microsecond. Allocation counts and bytes agree
across the three repetitions within each variant.

| Graph | Allocations | Traffic | Peak | Elapsed |
| --- | ---: | ---: | ---: | ---: |
| Path 8 | 7,512 / 7,819 | 671,883 / 687,240 | 51,727 / 53,510 | 639 / 666 |
| Cycle 8 | 7,874 / 8,181 | 709,927 / 725,409 | 54,360 / 56,967 | 676 / 698 |
| Path 32 | 22,488 / 23,882 | 1,980,625 / 2,053,830 | 149,669 / 155,670 | 2,554 / 2,690 |
| Cycle 32 | 22,880 / 24,274 | 2,036,251 / 2,114,381 | 151,929 / 160,237 | 2,610 / 2,825 |
| Path 128 | 81,641 / 87,339 | 7,243,329 / 7,553,598 | 557,277 / 583,417 | 10,540 / 11,214 |
| Cycle 128 | 81,969 / 87,665 | 7,363,380 / 7,695,605 | 556,951 / 595,408 | 9,567 / 10,308 |
