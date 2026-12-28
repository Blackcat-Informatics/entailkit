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
joint relation guide. Set `RELATION` to the joint relation measurement
directory and `HISTORIES` to the unmodified synthetic histories file.
Prepare an isolated directory with only the four registered inputs.
The input directory goes first on the module search path. Supplying a
whole checkout can resolve the release adapter to another module of
the same name. The controls check all inputs against their digests.
Run the internal commands here before the release comparison. Allow
about three minutes and 20 MiB for logs and temporary inputs, excluding
the build and interpreter. Export `TMPDIR` as a fresh directory on the
repository data volume or the overflow volume. Keep both logs there,
including any partial record of a stop. The temporary copies stay
available until the shell exits, so use that shell for the report too.
Keep the shell check for a missing or empty
interpreter path. The frozen driver selects a native run for an empty path.

```sh
set -eu
JOINT=$(mktemp -d "${TMPDIR:?Set the output directory}/joint.XXXXXX")
trap 'rm -f "$JOINT/case.json" "$JOINT/measure.py" "$JOINT/pilot.py" "$JOINT/qualify.py" && rmdir "$JOINT"' EXIT
for input in case.json measure.py pilot.py qualify.py
do
    cp "$RELATION/$input" "$JOINT/$input"
done
cargo build --release --locked
python3 -B controls.py "$JOINT" "$HISTORIES"
python3 -B ../../tools/score.py check case.json
python3 -B study.py local "$JOINT" "$HISTORIES" "$TMPDIR/local.jsonl"
python3 -B study.py release "$JOINT" "$HISTORIES" "$TMPDIR/outside.jsonl" "${QUALIFICATION_PYTHON:?Set the isolated interpreter}"
```

## Results

**The prediction holds on this input.** At complete coverage the three
shortcuts together use 75.30% of the unpruned instructions under support
and 74.42% under clear. The file complement accounts for the largest
difference. Removing it from the full set increases work by 27.90%
under support and 27.70% under clear. The other shortcuts can cost more
than they save. Keep unpruned search as the reference. This pilot
cannot establish an advantage across independent sources.

The [complete log](results.jsonl.xz) has SHA-256
`5c90c2be10473c88ab024b4c174106f43e22bd2106ca50968e28400aede51718`.
It contains the 2,304 native records and 32 outside records, including
the evidence for every delivered request. Run the following command
with the same inputs to check the evidence and reproduce the comparison
without running an outside solver.

```sh
python3 -B report.py "$JOINT" "$HISTORIES"
```

### Equal coverage

Each row covers 160 requests and 122,880 positions. Every method
returns 2,252 witnesses under support and 1,508 under clear. A completed
request costs 780 certificate bytes and 96 answer bytes. The table gives
the number of forward applications avoided, the probes and verification
units per shortcut, the sum of median net instructions relative to the
unpruned row, the sum of median elapsed times in milliseconds and the
maximum resident bytes at the cap. Probe cost includes unsuccessful
tests. The ratios include both search and verification.

| Policy | Rules | Avoided | Probes | Checks | Work ratio | ms | Peak bytes |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Support | None | 0 | — | — | 1.000000 | 1.722 | 2,736,128 |
| Support | L | 10,240 | 12.0000 | 2.0000 | 1.064106 | 1.874 | 2,748,416 |
| Support | I | 117,008 | 1.0502 | 3.0000 | 0.961127 | 1.781 | 2,736,128 |
| Support | I L | 117,592 | 1.0949 | 2.9950 | 0.963149 | 1.730 | 2,736,128 |
| Support | C | 61,440 | 1.5000 | 1.0000 | 0.787916 | 1.399 | 2,736,128 |
| Support | C L | 66,560 | 2.3077 | 1.0769 | 0.819924 | 1.463 | 2,736,128 |
| Support | C I | 119,944 | 1.2806 | 1.9755 | 0.752061 | 1.387 | 2,744,320 |
| Support | C I L | 120,236 | 1.3019 | 1.9756 | 0.753022 | 1.297 | 2,736,128 |
| Clear | None | 0 | — | — | 1.000000 | 2.032 | 2,736,128 |
| Clear | L | 51,200 | 2.4000 | 2.0000 | 0.928196 | 1.497 | 2,744,320 |
| Clear | I | 117,008 | 1.0502 | 3.0000 | 0.956099 | 1.667 | 2,748,416 |
| Clear | I L | 119,320 | 1.0790 | 2.9806 | 0.950265 | 1.692 | 2,736,128 |
| Clear | C | 61,440 | 1.5000 | 1.0000 | 0.777521 | 1.411 | 2,736,128 |
| Clear | C L | 87,040 | 1.7647 | 1.2941 | 0.741435 | 1.283 | 2,736,128 |
| Clear | C I | 119,944 | 1.2806 | 1.9755 | 0.747281 | 1.300 | 2,736,128 |
| Clear | C I L | 121,100 | 1.2926 | 1.9758 | 0.744155 | 1.302 | 2,748,416 |

Removing L from the full set changes the work ratio relative to that
set to 0.998724 under support and 1.004201 under clear. Removing I gives
1.088845 and 0.996345 respectively. With support, L alone takes 12 probes
per exclusion and increases instructions by 6.41%. Clear also permits
L to eliminate disputed files. L alone then takes 2.4 probes per
exclusion and reduces instructions by 7.18%.

### Interrupted work

At 32,768 steps, unpruned replay delivers 72 of 160 answers under each
policy. The full combination delivers 104. At 65,536 it delivers all
160, while replay delivers 112. All settings deliver every answer at
131,072 and 262,144. Small grants can reverse the order. At 4,096 steps
under support the invariant alone delivers 12 answers and the full
combination delivers ten. The report gives each row at every grant,
with witnesses and exclusions counted only for complete answers.
The ledger also includes charges for unfinished work.

### Independent constraint comparison

Under support the solver returns 2,252 models. The checker verifies
all of them and establishes the 20 empty answers by replay. Under clear
the corresponding counts are 1,508 and 40. The complete release adapter
takes 17.518 seconds across 16 support runs and 16.791 seconds across
16 clear runs. The largest resident bounds are 46,751,744 and 46,686,208
bytes. Each run meets its own 15-second limit. These costs include a
fresh solver process and a separate checker for every request. They do
not measure the performance of the solver alone.
