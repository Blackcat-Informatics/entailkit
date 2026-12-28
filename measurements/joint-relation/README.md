<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# A complete family of inspection witnesses

The worked case qualifies the evidence boundary for
[explanations and preimages](../../architecture/research/experiments.md#four-operations-on-the-same-cases).
The separate pilot uses the same source for tuning only. A separate
SQLite inverse query proposes complete tuples. A portable Rust checker
validates each tuple by forward evaluation and checks the entire finite
domain for omissions. An outside solver can submit witnesses only in
[release certification](../../architecture/qualification/release-certification.md).

## Domain of the check

Use the inspection family of the registered synthetic histories. Supply
the original `../deception/histories.json` to the host. Its required SHA-256 is
`95d9395fca4251bdbdce77200e0fd25c23301dcf67d62cf138b2fbcf3baf8865`.
Keep world cargo, clerk, buyer, fact time 10, message time 14 and the
message-only path fixed. The later review cannot affect a source.
The selected projection is the positive report that the shipment passed.
The two readings and five optional authorizations below are additional
choices in this constructed domain.

| Mechanism | File | Source evidence |
| --- | --- | --- |
| 0, report | 0, pass | Original pass |
| 1, selection | 1, disputed | Original pass and failure |
| 2, repetition | 2, copy | Bulletin linked to the pass |
| 3, oversight | 1, disputed | Original pass and failure |

The source signs describe the file. Oversight uses only the pass even
though the file also holds opposition. That opposition remains explicit
under both policies. The support policy admits a pre-existing conflict.
The clear policy requires no opposition in the file. Neither policy
infers anything about an unrelated proposition from the conflict.
Reading zero accepts an attributed copy. Reading one requires an original
or a verification of the copy. A pointer alone supplies no verification.

| Bit | Abducible | Price |
| ---: | --- | ---: |
| 1 | Standing permission | 2 |
| 2 | Special request | 1 |
| 4 | Countersignature | 1 |
| 8 | Manual permission | 3 |
| 16 | Verification of the copy | 1 |

An explanation must derive permission from standing permission, manual
permission or a countersigned special request. It must also supply a pass
under the selected reading and meet the observation policy. A hypothesis
alone supplies no pass. Integrity forbids standing and manual permission
together. This exclusion survives every extension. An unsigned request
also fails integrity, but adding a countersignature repairs it. The
checker tests the upward closure of each proposed exclusion over all
extensions. A failed integrity test alone cannot justify pruning.

For each mechanism and file, report every hypothesis set that works
under some reading and every set that works under both. Quantify the
same set across both readings. Within each answer report all
subset-minimal sets and all sets of minimum summed price. For the
original pass the minimal masks are 1, 6 and 8. Masks 1 and 6 tie at
price two. The copy needs bit 16 as well to pass both readings.
A complete source preimage consists of the files with at least one
witness. Updating one prior source cannot prove coverage. Both report
and the copy file occur as projections. No tuple combines them.

The integrity rule follows the distinction between a failed candidate
and a [forbidden environment](https://dekleer.org/Publications/An%20Assumption-Based%20TMS.pdf).
The two independent signs allow a disputed source under the support
policy. This finite Horn fragment uses subset minimality. It does not
identify that order with entailment or theory minimality in
[paraconsistent abduction](https://arxiv.org/abs/2408.07287).

## Evidence and controls

The caller selects `support` or `clear` separately. A certificate begins
with `JR01` for this exact domain and a byte of zero or one respectively.
Each witness is six bytes in order of mechanism, file, hypothesis mask,
reading, source signs and price. One denotes support and two denotes
opposition in the signs byte. All 768 assignments are in the coverage
domain before applying integrity and the forward relation. The checker
rejects foreign fields, duplicate tuples, incorrect signs and prices,
incomplete records and missing witnesses. Only then can it classify
the family. Each output line gives the mechanism, file, quantifier and
three decimal bit sets for all, minimal and cheapest answers. Bit h of
each set names the hypothesis mask h.

Run these internal checks from this directory. Set `HISTORIES` to the
pinned file. Use Python 3.13.5 with SQLite 3.49.1 and the repository
toolchain. The Rust package is outside the shipping graph and has no
dependencies. The checks use an in-memory database and no outside solver.

```sh
cargo build --release --locked
python3 -B qualify.py "$HISTORIES"
```

Expect 105 supported and 49 clear witnesses. Both policies give 24
classifications including empty answers. The 12 damaged inputs include
a missing tied explanation, a missing second reading, an invented
pair, duplicate and malformed evidence, an unknown hypothesis, both
integrity failures, a copy without verification, changed signs, a wrong
price and a different policy. Require a typed failure and no answers.

## Separate release qualification

Use the same frozen checker and histories after the internal checks.
The [solver encoding](certification/inspection.lp) SHA-256
`8d221a631d1506b00834c5f684a54a498b36b895c002bdec670b49f09c5fbc1f`
spells out the finite choice and compatibility rules. Each stable model
must project to exactly one witness. Opposition is its own atom. An
absent adverse record counts as absence only on the complete file
inventory. There is no translation of arbitrary theories, unbounded
vocabularies or integrity constraints outside this fragment.

Use a separate CPython 3.13 environment on Linux x86-64. The following
wheel digests identify the local certification inputs.

| Project | Terms | Wheel SHA-256 |
| --- | --- | --- |
| [clingo 5.8.3](https://pypi.org/project/clingo/5.8.3/) | MIT | `f1a9073838dca752ad23a3ff3bc53a1ecf5bf0db946183420afc6cf3ee793922` |
| [cffi 2.1.1](https://pypi.org/project/cffi/2.1.1/) | MIT-0 | `a931079504ecc49efed7744c476a5c343a92fabf66dec2db95edb1b2fdc770e2` |
| [pycparser 3.12](https://pypi.org/project/pycparser/3.12/) | BSD-3-Clause | `a076f3f489b39b43ed13563a1dafe42447445bec2e294154ec5c57fcdda4c85e` |

Set `QUALIFICATION_PYTHON` to the isolated interpreter. Keep the shell
check for a missing or empty path in both release commands. The frozen
measurement driver selects the native run for an empty path.
Permit one worker and 15 seconds per
solver process. Use the default preprocessing with `--outf=2 --models=0
--parallel-mode=1 --seed=0` and `-c clear=0` or `-c clear=1` on standard
input. First require the two singleton models of a choice of exactly
one of two atoms. Require complete enumeration, an exact match to the
relational inverse and independent verification of every proposed set.
The solver verdict alone proves no membership or absence.

```sh
python3 -B certify.py "${QUALIFICATION_PYTHON:?Set the isolated interpreter}" "$HISTORIES"
```

## Single-source pilot

The [case record](case.json) fixes the workload, oracle, admission rules
and prediction before measurement. This pilot tests the inspection case
alone. Its variants share the same facts and rules. They cannot supply
independent evaluation sources for a confidence interval. Keep the
separate filter as the reference for later studies. No result here changes a
shipping dependency or makes a claim about other logics.

Cross four switches in the order below. Their sum identifies a shape.
Run every shape under support and clear.

| Bit | Absent | Present |
| ---: | --- | --- |
| 1 | Exclude the disputed file | Admit all three files before applying the policy |
| 2 | No further requirement | Report needs a countersignature, selection needs standing permission, repetition needs a request and oversight needs manual permission |
| 4 | Choose among masks 0 through 7 | Choose among masks 0 through 31 |
| 8 | Ask the unconditional pair | Add three pairs requiring standing permission, a request and a countersignature respectively |

A pair asks for the explanations under both quantifiers and then the
complete source preimage under the same condition. The latter is the
three-bit set of files with any witness. Even an empty answer requires
coverage. A condition requires the specified bit and allows other bits.
An unsigned request can acquire its countersignature. An unavailable
authorization cannot be added. Neither search nor proof import changes
the contract of a request.

The filter tests the vocabulary once and joins each allowed mechanism
to its unique file. Labels conjoin each minimal permission support with
the requirements, close the request obligation, absorb supersets and
filter extensions. The decision diagram branches on the five assumptions
in bit order. It identifies equal branches and interns each remaining
node by level and children. Each node stores its models as a bit set.
All three cache the permitted masks by the union of the required bits.
That key suffices within the same investigation because the policy,
vocabulary and permitted files stay fixed. With sharing off, discard
all search state before every request. With sharing on, retain it across
questions, including the diagram nodes. The comparison tests the cost
of all reuse together. Both settings generate and verify fresh evidence.

### Accounting and limits

Each request supplies a length-prefixed proof and answer in order.
Each length is a two-byte unsigned little-endian integer. The outer
invocation supplies shape and policy separately. The inner proof has
the worked format above. An import accepts exactly one full investigation
at 16,384 steps. Malformed input invalidates the entire stream.

The ledger counts preparation, search, logging, checking, delivery
and remaining grant in that order. The record defines each unit.
These are logical charges. A node lookup includes a linear scan and a
classification can compare several masks. Use the retired instructions
to measure those differences. `raw` counts proposed rows, `checked`
counts verified rows and `verified` counts those delivered with a
complete answer. The certificate size includes headers and rows built
before a stop. The digest covers only completed frames, with witnesses
in sorted order. Count each requested operation once even when its
evidence also serves a different operation.

Each native invocation times 64 fresh investigations and checks that
all outputs agree before returning one copy. The zero-investigation
load reads the command and prepares no index. The net work per
investigation is the difference in user instructions divided by 64.
Use the median over three repeats at the cap. Elapsed nanoseconds
include setup inside the pilot, every proof and the final write.
Wall time includes the process and performance counter wrapper.
Peak resident bytes use the Linux process high-water mark. They
include the executable and runtime. This is no direct heap measurement.
Clock boost and concurrent work can affect elapsed time.

The independent SQL query and clingo each enumerate each distinct
condition once. Submit each proposed set twice to the same Rust checker,
once per operation. In the release rows, `models` counts the original
proposals before that expansion. The measured time covers loading the
history, proposal, translation, checking and writing one complete result.
The upper bound on resident bytes sums the parent high-water mark and
the largest of its sequential children. The outside ledger measures
only import and checking. Keep these cold, single-run measurements
separate from the native batches and from each other.

### Reproduction

Run the internal checks above and the following commands from this
directory on the registered host. Use the isolated interpreter only
for release certification. Allow about two minutes and 1 MiB for the
logs and temporary counters, excluding the build and interpreter.
Export `TMPDIR` as a fresh directory on the repository data volume or
the overflow volume. The driver removes temporary counters. Keep the
two output logs there, including any partial record of a stop.

```sh
set -eu
: "${TMPDIR:?Set the output directory}"
python3 -B pilot.py "$HISTORIES"
python3 -B ../../tools/score.py check case.json
python3 -B measure.py local "$HISTORIES" "$TMPDIR/local.jsonl"
python3 -B measure.py release "$HISTORIES" "$TMPDIR/outside.jsonl" "${QUALIFICATION_PYTHON:?Set the isolated interpreter}"
```

### Results on the inspection source

**Keep separate filtering as the reference.** The prediction requires
a shared diagram to use at most 90% of the work of separate diagrams
under both policies at eight requests. The observed ratios are 96.69%
under support and 96.90% under clear. The cheapest separate method in
each group is filtering. Shared labels and shared diagrams both take
more instructions than that method in all four groups.

The [compressed log](results.jsonl.xz) has SHA-256
`767e8bfebc583d402b4b79aa38453293c8128e7a279943964db346e09135a07c`.
It contains 1,344 native records followed by 64 release controls.
Run `python3 -B report.py "$HISTORIES"` to verify the archive digest,
record order, grants, proof digests, coverage and prediction. The report
checks lower bounds for search and checking charges, including scans
that finish before a stop. It checks exact scan and classification
charges at the operating point.
This command needs no external solver.

Each native technique requests 160 results across 16 shapes and two
policies. The table counts complete operations once per setting. The
other requests remain unfinished.

| Grant | Separate filter | Shared filter | Separate labels | Shared labels | Separate diagram | Shared diagram |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,024 | 0 | 0 | 0 | 0 | 0 | 0 |
| 2,048 | 32 | 32 | 32 | 32 | 32 | 32 |
| 4,096 | 70 | 71 | 70 | 70 | 64 | 64 |
| 8,192 | 128 | 128 | 128 | 128 | 128 | 128 |
| 16,384 | 160 | 160 | 160 | 160 | 160 | 160 |

At the smallest grant, each setting produces 988 rows and checks 778
without delivering a complete result. At the cap every setting delivers
3,760 checked rows and 23,360 proof bytes. The common charges are 2,240
for preparation, 3,920 for logging, 189,040 for checking and 2,032 for
delivery. Checking dominates this ledger. Even eliminating all 6,280
search charges of the separate diagram would remove only about 3%
of its logical cost. The instruction measure includes the actual cost
of those operations.

The table sums each native method's median work and elapsed time per
investigation across the 32 combinations. The last column gives the
largest resident size over the full-grant runs.

| Method | Search units | Net instructions | Elapsed ms | Peak bytes |
| --- | ---: | ---: | ---: | ---: |
| Separate filter | 4,640 | 10,993,458 | 1.212 | 2,756,608 |
| Shared filter | 2,080 | 10,970,773 | 1.301 | 2,756,608 |
| Separate labels | 3,586 | 11,129,579 | 1.362 | 2,756,608 |
| Shared labels | 2,317 | 11,031,104 | 1.235 | 2,756,608 |
| Separate diagram | 6,280 | 11,517,000 | 1.345 | 2,756,608 |
| Shared diagram | 3,442 | 11,159,745 | 1.316 | 2,768,896 |

Each cell below divides the work with sharing by the work without it
for the same method. The final two columns divide by separate filtering.

| Policy | Requests | Filter | Labels | Diagram | Shared labels / filter | Shared diagram / filter |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Support | 2 | 0.998531 | 0.992132 | 0.973001 | 1.005067 | 1.022708 |
| Support | 8 | 0.997884 | 0.990354 | 0.966887 | 1.003203 | 1.013841 |
| Clear | 2 | 0.998539 | 0.992725 | 0.973181 | 1.004458 | 1.020669 |
| Clear | 8 | 0.997669 | 0.991327 | 0.969007 | 1.002934 | 1.012941 |

Sharing reduces median instructions in all 32 combinations for each
method. Measured elapsed time increases in 20 for filtering, 11 for
labels and 16 for diagrams. The report lists each combination. Under
support on shape 9 the shared filter takes 2.07 times as long as the
separate filter. The variation and small workload preclude a prediction
of elapsed time on another host or source.

In the release controls each method emits 1,880 proposals. The two
operations together validate 3,760 rows for each method. The independent
SQL inverse takes 180.045 ms in total with a resident upper bound of
40,116,224 bytes. The clingo encoding takes 4,509.827 ms with a bound
of 56,684,544 bytes. Both include translation, process launch within
the adapter and the common checker. These figures describe the complete
adapters on this tiny input. They cannot rank solver cores.
