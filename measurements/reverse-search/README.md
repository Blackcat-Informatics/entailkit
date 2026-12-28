<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Checking exclusions in reverse search

This [registered pilot](case.json) tests whether the cost of using
[correspondence laws](../../architecture/domains/correspondence.md#reverse-search)
is repaid by fewer forward applications at the same verified coverage.
It uses one synthetic inspection family for tuning. The shapes and
conditions reuse that origin. There is no independent evaluation split.

## What the source must explain

The source is a complete choice of mechanism, file, authorization mask
and reading from the joint relation experiment. The observation is the
positive pass sent by the clerk to the buyer in the cargo context at
message time 14, about the fact at time 10. No later disclosure enters
the report. Compare exactly the emitted pass bit. A source qualifies
when it fits the inventory, any audit and the required observation.

The file contains an original pass P, a pass with opposition PN, or a
linked copy C. The four mechanisms in order are report on P, selection
on PN, repetition on C and oversight on PN. Both readings accept an
original. The strict reading requires verification for a copy. The
support policy projects away opposition. The clear policy requires its
absence in the complete file. Neither policy invents a missing sign.

The five assumption bits in increasing order denote standing permission,
a special request, a countersignature, manual permission and verification.
Permission needs standing, manual or a countersigned request. No file
admits both standing and manual permission or a request without its
signature. The record specifies the 16 restrictions and their conditions.
This yields 320 questions across the two policies and four audit states.

## What can exclude a candidate

The checker takes a trusted request independently of the proposed
certificate. The first four bytes are `EX01`. Eight binding bytes give
the mapping edition 1, cargo context 1, message cutoff 14, policy
zero for support or one for clear, shape, condition, audit record and
file. No audit uses record zero and tag 255. Records one, two and three
identify the P, PN and C snapshots with tags zero, one and two. A stale
request, foreign context, missing required complement or changed tag
invalidates the proof. The authorized record comes from the host.
Matching an untrusted tag against itself would establish nothing.

The next 768 bytes cover the complete product in mechanism, file, mask
and reading order, with reading varying fastest. A plus sign claims a
witness and a minus sign a checked miss. Both require forward replay.
Each other admitted code establishes one sufficient reason to exclude.

| Code | Bit | Obligation |
| --- | ---: | --- |
| C | 4 | The file differs from the independently authenticated file |
| I | 2 | Compatibility, the admitted vocabulary, a requirement or integrity rules out this assignment |
| L | 1 | The observation cannot be a pass under this reading or sign policy |

For L, a strict reading cannot assert an unverified copy and clear cannot
admit a dispute. The converse that every pass requires an original fails
on an attributed copy. Under support a pass alone cannot exclude a
disputed file. The complement PN leaves both selection and oversight
possible in the unrestricted support case. A certificate with even one
unjustified exclusion fails, including a missing nonoptimal witness.
The answer has one bit per position, least significant bit first.

The projection control uses `get(x,y) = x` on two possible first fields
and three possible second fields. It checks all six sources. Each view
has three preimages. An update keeps the old second field and satisfies
GetPut, PutGet and PutPut. Recovery of the original pair requires its
authentic second field as a complement. This control exercises the
distinction in [relational lenses](https://www.cis.upenn.edu/~bcpierce/papers/dblenses-pods.pdf).
The pass experiment asks for an inverse, with no prior for an update.

## Measurement

Compare every subset of C, I and L. Disabling a shortcut leaves every
semantic constraint in force. Check C, I and L in that order when
enabled. Remaining positions incur a forward application. Every setting
visits all 768 positions and logs one reason per position. Savings count
avoided full applications. Every answer goes through a separate CPU
checker, then through the independent exhaustive oracle from the joint
relation experiment.

Each investigation covers one policy and shape. It pays for exclusion
probes, full forward applications, logging, header and replay checks,
shortcut checks, and delivery, in that order in the ledger. The seventh
field is the remaining grant. The case record states the units.
Interrupted requests consume work and supply no answer. The status
charge is reserved first. The unpruned first answer costs 6,148 steps.
A grant one step lower leaves the checked answer undelivered.

Use the ratio of median net user instruction counts summed over shapes
within each policy. A measured run at the cap repeats the investigation
16 times and returns one copy after comparing all results. Subtract the
user instructions of a load that prepares no search and divide by 16.
Use two invocations within each lower measurement and no load subtraction
there. The ledger applies per investigation. Report peak resident bytes,
elapsed time through delivery and wall time including the metering host.
The pin and order are in the record. Host load can affect timing.

### Release comparator

Use the [named comparator](../../architecture/research/comparators.md)
only in [release certification](../../architecture/qualification/release-certification.md).
The [independent program](certification/preimages.lp) expresses the
problem with choice rules and constraints. It receives the public
parameters only. It shares no code or generated relation with the native
search. The isolated clingo 5.8.3 process proposes one source per stable
model. An unsatisfiable result gives no certificate. For each request
the adapter fills all proposed positions with plus and the rest with
minus. The checker replays all positions, including all 768 for an empty
set. The exhaustive oracle separately checks the answer.

Each release run covers one policy and shape at the cap. Include solver
startup, grounding, model parsing, proof construction, checker startup,
replay and delivery. The resident bound sums the adapter high-water mark
and the largest of its sequential children. A separate process per
request makes this a cold end-to-end control.

### Commands

Use the registered host and the isolated Python environment from the
joint relation guide. Set `JOINT` to the joint relation measurement
directory and `HISTORIES` to the unmodified synthetic histories file.
The controls check both inputs against the registered digests. Run the
internal commands here before the release comparison. Use new paths for
the outputs.

```sh
cargo build --release --locked
python3 -B controls.py "$JOINT" "$HISTORIES"
python3 -B ../../tools/score.py check case.json
python3 -B study.py local "$JOINT" "$HISTORIES" local.jsonl
python3 -B study.py release "$JOINT" "$HISTORIES" outside.jsonl "$QUALIFICATION_PYTHON"
```
