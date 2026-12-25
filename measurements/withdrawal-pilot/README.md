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
The procedure and every rule on this page are fixed before the
published run. The pilot reads the tuning split alone and decides no comparison.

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

## Rules fixed before the published run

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

The installed build differs from those commands in four options: its
own prefix, the system GCC 16.2.1 named by path, `SWIPL_PACKAGES_GUI=OFF`
and `SWIPL_PACKAGES_JAVA=OFF`. It uses GMP. Its source archive has the
SHA-256 digest
`d25db049f58846c5c3faed19501c0c004d13c568ac5b6e1798357efac6690bb6`. Of
the 100 tests of its `ctest` run, 97 passed at first. One test of an HTTP
connection passed when repeated, and two tests of the Python interface
passed once the folder of Python was named. All three are in optional
packages that the arm does not load.

The set-up test has two parts. `swipl --version` reports 11.0.4, and
every test of that `ctest` run for the core system and for tabling
passes. A build that fails either part is not measured. A failure in an
optional package that the arm does not load is published by name with
the results and does not disqualify the build. This test was narrowed
to the core system and tabling after the test results of the build were
known and before any run of the arm. Each case states the
tabling mode it used. The two families here need no negation and use
variant incremental tables.

## Results

The run is [`results.jsonl`](results.jsonl) `739b1f65ebba38bd7327da40c2b1d4e33ad115af8ade185a4e288da303dc25d3`,
one line for each run. The program ran at the commit the table names.
The name of the host and the build string of its kernel stood in the
first line of the file and were removed from it after the run, and the
driver no longer records them. Nothing else
in the file was changed. `python3 -B pilot.py --summary results.jsonl`
prints every table below.

| Host fact | Value |
| --- | --- |
| uname | Linux 7.3.8-1-cachyos x86_64 |
| cpu | AMD RYZEN AI MAX+ 395 w/ Radeon 8060S |
| memory | 98487696 kB |
| rustc | rustc 1.103.0-nightly (47a8f579a 2026-12-20) |
| commit | 23a5bccb8dac3b88308e391e3953846757236772 |

The accounting edition is that of the commit. Every size was admitted.
No run gave a wrong answer, no run reported a major page fault and no
pair was discarded. The greatest peak resident size of a run was 15996
kB.

### Grid and operating point

| Family | Size | Grid | Operating point |
| --- | --- | --- | --- |
| chain | 8 | 256 to 512 | 512 |
| chain | 64 | 2048 to 4096 | 4096 |
| chain | 512 | 16384 to 32768 | 32768 |
| chain | 4096 | 131072 to 262144 | 262144 |
| fanout | 8 | 512 to 1024 | 1024 |
| fanout | 64 | 8192 to 8192 | 8192 |
| fanout | 512 | 524288 to 524288 | 524288 |
| fanout | 4096 | 33554432 to 33554432 | 33554432 |

| Family | Size | Arm | Least ceiling for one | Least ceiling for both | Spread ceiling | Steps spent there |
| --- | --- | --- | --- | --- | --- | --- |
| chain | 8 | rebuild | 256 | 512 | 512 | 369 |
| chain | 8 | maintain | 256 | 512 | 512 | 416 |
| chain | 64 | rebuild | 2048 | 4096 | 4096 | 2665 |
| chain | 64 | maintain | 2048 | 4096 | 4096 | 2992 |
| chain | 512 | rebuild | 16384 | 32768 | 32768 | 21033 |
| chain | 512 | maintain | 16384 | 32768 | 32768 | 23600 |
| chain | 4096 | rebuild | 131072 | 262144 | 262144 | 167977 |
| chain | 4096 | maintain | 131072 | 262144 | 262144 | 188464 |
| fanout | 8 | rebuild | 512 | 1024 | 1024 | 571 |
| fanout | 8 | maintain | 512 | 1024 | 1024 | 630 |
| fanout | 64 | rebuild | 8192 | 8192 | 8192 | 7683 |
| fanout | 64 | maintain | 8192 | 8192 | 8192 | 8078 |
| fanout | 512 | rebuild | 524288 | 524288 | 524288 | 290371 |
| fanout | 512 | maintain | 524288 | 524288 | 524288 | 293454 |
| fanout | 4096 | rebuild | 33554432 | 33554432 | 33554432 | 17002563 |
| fanout | 4096 | maintain | 33554432 | 33554432 | 33554432 | 17027150 |

Both arms settle the first judgment at the same ceiling and the second
at the same ceiling in every cell, so on a grid of doubling ceilings the
arms settle the same judgments at every point. In every cell the
maintain arm spends more steps than the rebuild arm.

**Both families are the wrong case for the technique.** After the scope
is withdrawn nothing that the first attempt derived remains, so the
maintain arm has no fact to keep. The second attempt of the rebuild arm
is not free. It spends 46% to 48% of the steps of the first attempt on
the chain at every size, and 39%, 17%, 3% and 0.4% on the fanout as the
size grows. The second attempt of the maintain arm spends more than that
in every cell. The technique is for a withdrawal that leaves most of the
derived facts in place, and no source here has one.

### Spread

| Family | Size | Measure | Median ratio maintain/rebuild | Spread |
| --- | --- | --- | --- | --- |
| chain | 8 | elapsed time | 0.9677 | 156.40% (10 pairs) |
| chain | 8 | processor time | 0.9227 | 144.33% (10 pairs) |
| chain | 8 | retired instructions | 1.0055 | 0.15% (10 pairs) |
| chain | 64 | elapsed time | 0.9720 | 105.17% (10 pairs) |
| chain | 64 | processor time | 0.9450 | 69.29% (10 pairs) |
| chain | 64 | retired instructions | 1.0029 | 0.04% (10 pairs) |
| chain | 512 | elapsed time | 1.0069 | 136.91% (10 pairs) |
| chain | 512 | processor time | 1.0085 | 106.00% (10 pairs) |
| chain | 512 | retired instructions | 1.0018 | 0.01% (10 pairs) |
| chain | 4096 | elapsed time | 1.0562 | 53.53% (10 pairs) |
| chain | 4096 | processor time | 1.0529 | 51.86% (10 pairs) |
| chain | 4096 | retired instructions | 1.0002 | 0.00% (10 pairs) |
| fanout | 8 | elapsed time | 1.0712 | 167.46% (10 pairs) |
| fanout | 8 | processor time | 1.1085 | 199.20% (10 pairs) |
| fanout | 8 | retired instructions | 1.0038 | 0.11% (10 pairs) |
| fanout | 64 | elapsed time | 0.9444 | 31.41% (10 pairs) |
| fanout | 64 | processor time | 0.9636 | 39.94% (10 pairs) |
| fanout | 64 | retired instructions | 1.0020 | 0.02% (10 pairs) |
| fanout | 512 | elapsed time | 0.9682 | 41.25% (10 pairs) |
| fanout | 512 | processor time | 0.9760 | 32.35% (10 pairs) |
| fanout | 512 | retired instructions | 1.0011 | 0.00% (10 pairs) |
| fanout | 4096 | elapsed time | 0.9239 | 67.59% (10 pairs) |
| fanout | 4096 | processor time | 0.9283 | 67.60% (10 pairs) |
| fanout | 4096 | retired instructions | 1.0002 | 0.00% (10 pairs) |

Measure of the time endpoint: retired instructions, greatest spread 0.01%. The margin is 10%.

The ratio of the two arms in elapsed time and in processor time varies
between pairs by 31% to 199% of its median on this host, over the cells
of every size. Neither measure can carry a margin of 10%. The ratio in
retired instructions varies by at most 0.15%, and by at most 0.01% at
the two largest sizes.

Retired instructions do not show memory traffic or waiting. A change
that trades instructions for cache misses, page faults or blocked time
is invisible to them. Elapsed time is therefore published beside them
for every run, with its spread, and is read as context.

### What the pilot fixes

- **Host and versions:** the table above.
- **Grid:** powers of two, from the least ceiling at which either arm
  settles a judgment of a source to the least at which both arms settle
  all of its judgments. The tables give both for each family and size.
- **Operating point:** the least ceiling of the grid at which either arm
  settles every judgment of the source.
- **Measure of the time endpoint:** retired instructions in user mode,
  with the margin of 10%.
- **Repeats:** ten pairs in alternating order, with the rule for swapped
  pairs above.

### Limits

- The published run is one run on one host. A trial of the driver ran
  before the procedure was committed, on sizes 8 and 64 with two pairs
  for each cell. It showed the same order of spread: under 0.1% for
  retired instructions and 10% to 67% for the two times. The way the
  program reads elapsed time, peak size and page faults changed after
  that trial. The rule for the measure reads sizes 512 and 4096, which
  the trial did not run.
- Instructions are counted over the whole process. On the fanout at
  size 4096 the second attempt is 0.4% of the steps, so no saving in it
  could reach the margin there.
- The registered protocol defines the time statistic on elapsed time.
  Reading it on retired instructions needs a change to the protocol and
  to the scoring tool, which this measurement does not make.
- The driver records the commit of the checkout. It does not check that
  the program was built from that commit.
- A run at the largest size lasts under a second. The spread of a longer
  run is not measured.
- The grid and the operating point depend on the size of the source.
  One ceiling for a whole split is not fixed here.
- No outside method was run.

## Run it

```sh
cargo build --release --locked
python3 -B pilot.py target/release/withdrawal-pilot results.jsonl
```

`pilot.py` needs `perf` with permission to count the user-mode
instructions of its own processes.

The package also provides a library with the arm, the judgment of an
attempt and the reading of costs. The
[second pilot](../withdrawal-regimes/README.md) takes them from it, so
the two measure alike.
