<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Checking a batch against its parent

**Keep full certification.** The incremental certificate saves 13,560
bytes across eight streams and costs 9,760 more checking steps. No update
meets both tenfold bounds. All three methods give the same checked answers.
This is a deterministic engineering result for a finite experimental rule
set. It establishes no native engine capability or elapsed time bound.

The [registration](case.json) SHA-256
`d0a45275ceb687784a6c998568fd9d0f0955e1e20033f263146cfe08ca2959c1`
fixes the operations, answers, controls and acceptance rule under the
[research protocol](../../architecture/research/protocol.md). Use
EntailKit `bdaff3ce76ca63b86da4045ed5a3a34e3e1180ac`. Its core digest
code matches the registered revision. The [input](../convergence/results.txt)
SHA-256 `03c42bc7cf3ff81423988e3f9d0cfd76e410c36f81f7fe8065ae264a8c07f044`
supplies six prepared snapshots and 42 settled states. The [records](results.txt)
SHA-256 `040abc88e615cded11e586818d86ba75c59bd2405b7367ed98cd4af0be3a1748`
include the entire grid, all stops and the separate controls.

## What the checker establishes

The host checks the input digest, graph and snapshot identities, edit
order, flags and labels. Use the flags from the settled rows as evidence.
The host keeps the 84 original labels for comparison after verification.
Add a path and cycle of 512 nodes and extend each of the eight streams
with eight more batches. This gives 156 further signed decisions. Every
state requests the two signs of reach at the last node and the two signs
of its view. The low two bits of `answer` encode reach and the next two
encode the view. Each pair contributes one for support and two for denial.

The verifier runs in a separate local process. Its manifest consists of
the graph name, prepared snapshot, fixed generator, schedule, permissions,
method and branch. It receives only a lease and framed proof bytes after
setup. It constructs the required header from its own parent and the
next authorized transition. The versioned graph identity binds the
rule program, accounting, input permissions, graph and queries. The header
also binds the branch, prior receipt, generation, old and new selections,
ordered edits and target snapshot. Each entry carries a key, rule and
rank. A zero entry removes a prior proof. The receipt commits to the
header, both answers and the complete resulting table in key order.
Require exact lengths and strictly increasing, admitted keys.

For each present row, check the source or ground rule and require strictly
lower premise ranks for supplied steps. Retain an old step only if its
source and rule still apply and no premise has been replaced. Applying
that test at every edge excludes reuse across a changed ancestor.
Together with the checked parent, this proves finite support. A scan
of all enabled bodies requires their heads. These two conditions give the
least positive table even on cycles. Check denial separately and read
absence of block only from the complete authorized selection. A final
receipt comparison precedes publication. Ending a stream early fails
the terminal check. A stopped check keeps the previous parent.

Full and batch use the same maintained producer. Either original A or
B suffices at zero. The witness prefers B, so removing redundant B can
change a whole chain of proofs. The copies C and D depend on A even
when B is present. Full sends all live entries at each step. Batch opens
with that same proof, then sends changes and all entries whose proofs
depend on a replaced basis. Rebuild admits each target afresh and carries
no derived rows. Only the batch checker retains a prior table.

Outside checking, a fresh traversal rebuilds adjacency, traces copy
ancestry, and compares all memberships and signs with the table bound
by the checked receipt. The two-node control intersects every closed
positive model across 16 edge sets and 64 selections. All 1,024 cases
agree. All 20 invalid streams fail, including a sibling receipt, omitted
invalidation, missing denial and unsupported cycle. Stopping the seed
check after 226 steps leaves both judgments unverified. Repeating from
the same parent costs another 227 steps on the same control ledger.

## Accounting

The fixture import and construction of immutable manifests precede the
streams. Each side pays to admit the normalized records and bytes at
opening, and at every rebuild. Charge record reads, writes, probes,
premises and rule instances, plus each started block of 64 bytes for
encoding, decoding, copying or hashing. The checker cost includes both
copies across the pipe, reconstructing the table and checking closure.
Proof bytes count complete serializations including the header, even
when a later stop prevents transfer. Process setup, framing of leases,
the comparison oracle and printing the measurements are outside the
ledger. Each stream holds one stop step back and reserves delivery
before leasing a check. Unaffordable operations stop before execution.
The affected pair stays unverified and all later decisions stay unfinished.

Retained bytes count accepted logical state after each batch. Count the
length-prefixed snapshot, program identity, size, edge count, four bytes
per edge, 15 selected masks, receipt, branch, generation and current mask.
A retained proof adds four bytes per key, including empty slots. The
rule number supplies its dependency index. No allocator, scratch memory
or executable size is inferred. At the operating point peak and final
lengths coincide. On the largest cycle the producer and checker retain
4,212 and 2,144 bytes for full, 2,144 each for rebuild and 4,212 each for
batch.

## Results

Each cell below gives verified, unverified and unfinished decisions out
of 240. All 120 streams balance within their leases.

| Aggregate steps | Full | Rebuild | Batch |
| ---: | ---: | ---: | ---: |
| 256 | 4 / 16 / 220 | 4 / 16 / 220 | 4 / 16 / 220 |
| 4,096 | 120 / 12 / 108 | 102 / 16 / 122 | 120 / 12 / 108 |
| 65,536 | 204 / 4 / 32 | 196 / 4 / 40 | 204 / 4 / 32 |
| 1,048,576 | 240 / 0 / 0 | 240 / 0 / 0 | 240 / 0 / 0 |
| 16,777,216 | 240 / 0 / 0 | 240 / 0 / 0 | 240 / 0 / 0 |

Totals over the eight operating streams include opening and delivery.

| Method | Read | Maintain | Search | Log | Check | Deliver | Steps | Proof bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Full | 1,462 | 528 | 91,780 | 69,682 | 223,080 | 480 | 387,012 | 84,840 |
| Rebuild | 20,250 | 120 | 141,230 | 69,682 | 241,868 | 480 | 473,630 | 84,840 |
| Batch | 1,462 | 528 | 91,780 | 67,214 | 232,840 | 480 | 394,304 | 71,280 |

On each path and cycle at each size, batch wins, ties and loses on bytes
in 6, 3 and 5 of the 14 updates. The corresponding checking counts are
5, 0 and 9. Across 112 updates that gives 48, 24 and 40 on bytes and
40, 0 and 72 on checking. Ten updates meet the byte bound, all on the
512-node graphs. None meets the checking bound. Batch saves bytes on
all eight complete streams and loses on checking on all eight.

There is no observed size crossover or single churn cutoff. Churn counts
keys added, removed or changed over the union of the two proof tables,
with zero for an empty union. Full checking wins all 40 updates at
unit churn. Even at one changed key in 515 the direction depends on
the edit. On the 512-node path, blocking the view reduces checking from
7,978 to 6,845 steps. Withdrawing redundant B raises it from 7,986 to
8,530 because the root witness changes. Losing the sole origin A after
the dispute shrinks the full certificate to 153 bytes while the patch
needs 3,231 bytes to retract the dependent rows. The report groups exact
counts by churn fraction, shape, size and edit.

## Reproduction

Run from this directory. The binary reads the pinned fixture by relative
path. Compare the new output with the recorded bytes before using the
report. The report verifies order, budget balances, coverage, controls,
registered answers and equality of the three receipts at each operating
state. Allow about a minute for a release build and comparison on the
registered host, excluding build queue time. The saved stream takes
under 400 KiB. The comparison needs the same space for temporary output
in addition to the build cache. Set `TMPDIR` to a writable directory
on the repository data volume or the overflow volume.

```sh
set -eu
cargo build --release --locked
output=$(mktemp "${TMPDIR:?Set the scratch directory}/batch.XXXXXX")
trap 'rm -f "$output"' EXIT
target/release/batch-certificates > "$output"
cmp results.txt "$output"
python3 -B report.py
```
