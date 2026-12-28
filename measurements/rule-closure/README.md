<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# One round and the evidence of closure

## Registration

Can a checker establish non-entailment or exact completion in strictly
less work than one semi-naive round? Count engine steps on EntailKit
`454d34c9476afc5f1a6ea746bd1a939d2ec60c63` throughout. One step reads or
builds a term node, row or list entry, or transfers a 64-byte line of
stored rows. The [case record](case.json) fixes the signed questions
under the [protocol](../../architecture/research/protocol.md).
This is a deterministic engineering comparison within one logic.
It tests no time, policy or combination claim.

**Rules.** Use function-free signed positive Datalog over a finite set
of named nodes. Treat the signs as separate predicates. Select all of
`+edge`, `-reach` and `+reach` with these two rules and no others.

```text
+reach(y) <- -reach(x), +edge(x,y)
+reach(y) <- +reach(x), +edge(x,y)
```

Ask about `reach(0)`. Select the asserted claims of scope `graph`.
The inactive scope `audit` asserts `+reach(0)`. Use no other assumptions.
Each run prints the prepared snapshot. Replay with the same prepared
terms and selected scope. The snapshot binds the rules and claims.
The scope selection is a separate input to every check.

**Inputs.** Use 8, 32 and 128 nodes numbered from zero for each of two
shapes. In both, assert `-reach(0)` and no other reach claim in the graph.
In a chain, add an edge from each node except the last to its successor.
In a fan, add an edge from zero to each other node and a loop at each
of those other nodes. Use no random seeds or tuning cases. These shapes
exercise a narrow and a wide final delta. Every nonzero node follows
positively and only zero follows negatively. The paths from zero witness
the positive rows. No edge ends at zero and no rule derives a negative
row. These facts fix the expected answers independently of evaluation.

**Obligations.** An opposing derivation proves only the negative sign.
An interpretation closed under both rules and containing all selected
premises is a model. It refutes positive entailment only if it omits
`+reach(0)`. A model can contain extra rows. Exact completion also needs
a derivation of every row. Measure the kernel checks of the opposing
derivation, the countermodel (including model closure) and the exact
closure separately. One accepted countermodel settles one request for
non-entailment. Give no second credit for model closure.

**Round.** Start `saturate` with empty state. The positive recursive
stratum depends on both other predicates and runs last. Its last
advance applies the delta variants to the newest rows, joins, removes
duplicates and commits no new row. Subtract the penultimate cumulative
search charge at `Meter::applied` from the final one. Exclude the seed,
reading and evidence. Obtain the earlier mark by repeating from empty
state with one step less than reading plus search. Require a search stop
and read `Ledger::applied_at`, which excludes reading. Use recomputation
only for cost. Check evidence against admitted inputs without any
evaluator state.

**Decision.** For each claim require checking steps strictly below the
round on every input. Equality fails. A stopped check establishes
nothing. Reject any false decision, overrun or accepted corruption.
Keep the simple certificates if the target fails. Do not infer a bound
on all possible checkers from these inputs.

**Independent oracle.** On two nodes enumerate the 256 subsets of four
possible directed edges, two positive and two negative reach facts as
premises. For each, enumerate all 256 truth assignments to the eight
ground atoms. Intersect every model that includes the premises and
satisfies the two implications for all four ordered pairs. Compare
every exact table and both signs at both nodes with this intersection.
The oracle uses integer masks and Boolean tests only. It imports no
engine code and calls neither a join nor a checker. This exhausts the
premise sets for the two fixed rules on two nodes only.

## Accounting and controls

For each graph, give a fresh `Investigation` each power of two from
256 to 1,048,576 steps. Lease the balance after opening the question.
Charge both admissions, reading, search, building evidence, checking,
delivery and any stop. Count each side once. The raw grid reports
checked sides out of two and includes every interrupted request.
Report the charges separately at the largest grant. The registered
question uses deterministic steps only.
The pinned engine reports `Measure::NotCounted` for peak live bytes and
the record grants no clock. Elapsed time and peak live bytes are missing.
The grid therefore supplies no full `entailkit.run.v2` records and no
comparison of arms under the protocol. The host grants 1,048,576
steps, source units and expanded occurrences to preparation separately.

For the same question check each piece again under a fresh ledger to
split the checking charge. Require the sum to equal the public charge.
The public logging column includes both pieces. Compare the table of
each signed predicate with the expected rows of the shape. Report the
exact closure separately under one 1,048,576-step ledger for cold
saturation and kernel replay together. Its rebuild column is reading
plus search, which the total already includes. The procedure returns
a closure directly and has no public delivery charge. Logging in each
operation is its evidence charge. Search includes recording the first
derivations in the store.

Certificate bytes count the native inline value (`Evidence` or
`Closure`) and the sizes of all its owned slices, including the
arrays of row handles, steps, substitutions and premise indices.
They exclude allocator overhead and the shared prepared theory. The
evidence names terms of that preparation and has no wire encoding.

Repeat the public question at the precise grant for the opposing
witness and the two stop reserves, one for the investigation and one
for its lease. Require a stop at the start of the countermodel check,
one independently replayable witness and an open support obligation.
Also stop the exact check one step short. These probes and the round
replay are separate diagnostic runs.

On a three-node chain, reject a certificate from a theory missing the
recursive rule. Remove its consequence under the original snapshot and
require that very rule to fail. Remove a selected premise and a whole
body table in turn. Add the audit scope and require the missing asserted
row to fail. The extra row `-reach(1)` preserves a countermodel for
support but fails exact checking. Adding `+reach(0)` instead gives a
closed model that still refutes `-reach(1)` and refutes neither sign
at zero.

## Reproduction

Use the pinned engine and the release build on Linux x86-64. From this
directory run the following commands.

```sh
set -eu
python3 -B ../../tools/score.py check case.json
cargo build --release --locked
target/release/rule-closure
```

## Native result

**Both non-entailment and exact completion exceed one round on all six
inputs. Keep the simple certificates.** The opposing witness alone costs
four checking steps and 128 bytes in each case. It is a single asserted
claim and leaves positive entailment open. Its cost says nothing about
a longer opposing derivation.

The [raw results](results.txt)
SHA-256 `c92e7d3d053693b1566d02ab75ed81946a50b41e99eff2540f06815d0a174bae`
give each graph's snapshot, every budget point and the six stops between
the opposing proof and the countermodel. The program also asserts that
the round replay and the one-step-short exact check stop. The host runs
Linux 7.3.8 on an AMD Ryzen AI Max+ 395 with 98,487,696 KiB of memory.
The release build uses `rustc 1.103.0-nightly (47a8f579a 2026-12-20)`
on `x86_64-unknown-linux-gnu`.

The first table gives the round and checking costs in steps, and the
storage of each certificate in bytes. The countermodel check includes
checking model closure. The exact check includes closure and derivation
replay.

| Graph | Round | Countermodel steps | Exact steps | Countermodel bytes | Exact bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Chain 8 | 26 | 286 | 445 | 800 | 1,656 |
| Chain 32 | 28 | 3,382 | 4,069 | 2,720 | 6,456 |
| Chain 128 | 33 | 50,326 | 53,125 | 10,400 | 25,656 |
| Fan 8 | 36 | 510 | 732 | 1,136 | 2,272 |
| Fan 32 | 82 | 6,606 | 7,572 | 4,208 | 9,184 |
| Fan 128 | 275 | 100,110 | 104,052 | 16,496 | 36,832 |

The second table gives steps at the operating point. Both operations
spend the same search steps. The signed query delivers the opposing
witness and the countermodel. The exact operation returns the entire
closure.

| Graph | Search | Query logging | Exact logging | Rebuild | Query total | Exact total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Chain 8 | 442 | 61 | 177 | 586 | 986 | 1,208 |
| Chain 32 | 1,874 | 181 | 705 | 2,373 | 6,109 | 7,147 |
| Chain 128 | 7,755 | 666 | 2,822 | 9,866 | 61,511 | 65,813 |
| Fan 8 | 300 | 82 | 254 | 486 | 1,152 | 1,472 |
| Fan 32 | 1,058 | 274 | 1,046 | 1,743 | 8,889 | 10,361 |
| Fan 128 | 4,131 | 1,055 | 4,227 | 7,004 | 109,203 | 115,283 |

The [kernel](../../crates/entailkit-kernel/src/interpretation.rs) visits
every edge for each row of the first literal in these two rules.
Each edge visit costs three steps, even when the source fails to match.
With 128 nodes, one negative and 127 positive reach rows, this accounts
for 48,768 steps on the chain and 97,536 on the fan, excluding head
checks. That alone exceeds the cost of rebuilding each store from scratch.

All 256 exact closures and 512 signed questions agree with exhaustive
model enumeration. Every damaged certificate fails its intended check.
At the six stop boundaries the opposing witness survives and support
stays open. The first grid point that settles all twelve requested
sides is 131,072 steps. At 65,536 steps the fan of 128 nodes settles
only opposition, giving eleven of twelve overall.
