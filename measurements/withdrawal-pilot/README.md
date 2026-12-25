<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Withdrawal pilot

This measurement answers one question. At which step ceilings do the
judgments of the tuning split settle, and how far do repeated runs of
one arm differ, when a completed attempt is carried through a withdrawal
and when it is built again?

It is a package outside the workspace. No gate, hook or routine test
builds it. It is the pilot of the
[registered protocol](../../architecture/research/protocol.md) for the
[first case record](../../architecture/research/case-signed-atom.json).
The procedure and every rule on this page are fixed before the first
run. The pilot reads the tuning split alone and decides no comparison.

## Operation

One investigation asks what holds of a ground atom while the request
reads scope `a`, and asks again after the request withdraws `a` and reads
the empty scope `c`. The first answer is `supported` and the second is
`neither`. Both follow from the construction of the theory, and the
program stops with an error when the engine gives any other definitive
answer.

## Sources

The two families are those of the tuning split, at four sizes `n`: 8, 64,
512 and 4096. Size 8 is the theory of the case record.

- **chain**: scope `a` claims `p0`. A rule derives each `p(i+1)` from
  `p(i)`, up to `p(n)`. The question is `p(n)`.
- **fanout**: scope `a` claims `p`. A rule derives each of `q1` to `q(n)`
  from `p`, and one rule derives `r` from `q1` to `q(n)` together. The
  question is `r`.

A size that the engine refuses is reported as a refusal with the bound it
names, and is not measured.

## Arms

- **Rebuild** is the baseline. It investigates the question while reading
  `a`, and then investigates it again from nothing while reading `c`.
- **Maintain** is the candidate. It investigates the question while
  reading `a`, and then resumes from the continuation of that attempt
  with a request that reads `c`.

Both arms run in one accounting edition of one build. One total ceiling
binds both attempts of a run. The second attempt of the rebuild arm
receives what the first left of it.

## Costs

- **Steps** are the engine steps that the reports state, in evaluation
  and in checking together, over both attempts.
- **Retired instructions** in user mode and **processor time** are read
  by `perf stat` around the whole process. They cover the process alone.
- **Elapsed time**, **peak resident bytes** and **major page faults** are
  read by the process of itself, just before it prints its line. The
  elapsed time runs from the first statement of the program.

A run is one process. It prepares the theory, makes both attempts and
prints one line. Every cost but the steps covers preparation, admission,
search, evidence and checking. The steps cover what the reports of the
two attempts state, which leaves out preparation.

## Procedure

1. **Ceilings.** For each family and size, run both arms once at each
   ceiling that is a power of two, from 2 to 2 to the power 40, until
   both arms settle both judgments. Record the steps spent and the
   judgments settled at each.
2. **Spread.** For each family and size, run ten pairs at the least
   ceiling at which both arms settle both judgments. A pair is one run of
   each arm, one straight after the other. The arm that runs first
   alternates from pair to pair.
3. **Swapped pairs.** A pair in which either run reports a major page
   fault is discarded and run again. After five discarded attempts at
   one pair the cell is reported as not measured.

## Rules fixed before the first run

- **Grid.** For each family and size the grid runs from the least power
  of two at which either arm settles a judgment to the least at which
  both arms settle both.
- **Operating point.** It is the least ceiling of the grid at which
  either arm settles both judgments.
- **Spread of a measure.** For each cell, take the ratio of the candidate
  to the baseline in each pair. The spread is the greatest ratio less the
  least, over the median.
- **Measure of the time endpoint.** The endpoint is read on the first of
  elapsed time, processor time and retired instructions whose spread is
  at most 5% in every cell of the two largest sizes. The margin of 10%
  stands on that measure. When none qualifies, the margin becomes twice
  the least such spread, and the record states it before any evaluation
  source is run.
- **What the pilot does not decide.** A difference between the arms on
  the tuning split is no result. The pilot states the grid, the
  operating point, the host, the versions and the spread.

## Outside method

The candidate for tabled resolution is SWI-Prolog 11.0.4. No run of it is
part of this pilot. Its arm declares the derived predicates as
incremental tables and the claims as incremental dynamic predicates,
retracts the claims of the withdrawn scope and asks the question again.
Its manual states that such a retraction marks the depending tables
invalid and that they are evaluated again on access.

It is built from the source of that release with GCC, as its
[build page](https://www.swi-prolog.org/build/unix.html) gives:

```sh
cmake -DCMAKE_INSTALL_PREFIX=$HOME -DCMAKE_BUILD_TYPE=PGO -G Ninja ..
ninja
ctest -j $(nproc) --output-on-failure
ninja install
```

The set-up test has two parts. `swipl --version` reports 11.0.4, and
every test of that `ctest` run for the core system and for tabling
passes. A build that fails either part is not measured. A failure in an
optional package that the arm does not load is published by name with
the results and does not disqualify the build. This test was narrowed
to the core system and tabling after the test results of the build were
known and before any run of the arm. Each case states the
tabling mode it used. The two families here need no negation and use
variant incremental tables.

## Run it

```sh
cargo build --release --locked
python3 -B pilot.py target/release/withdrawal-pilot results.jsonl
```

`pilot.py` needs `perf` with permission to count the user-mode
instructions of its own processes.
