<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Withdrawal regimes

This measurement answers one question. On tuning sources in which a
withdrawal removes a stated share of the claims, at which step ceilings
do the judgments settle, how does the cost of a maintained attempt
compare with a rebuild from source to source, and what does the outside
method need in seconds?

It is a package outside the workspace. No gate, hook or routine test
builds it. It is the second pilot of the
[registered protocol](../../architecture/research/protocol.md). The
[first pilot](../withdrawal-pilot/README.md) fixed the measure and showed
that its two families leave nothing to maintain. The procedure and every
rule on this page are fixed before the published run. The pilot reads
tuning sources alone and decides no comparison. Before the procedure
was committed, the rebuild arm ran once on each generated source of the
first five shares to show that the engine admits it, the outside method
ran once on one source, and the driver ran two pairs on two small
sources that are no tuning source. A run of the driver on the tuning
sources was also started before the procedure was committed. It was
stopped, and its partial output was set aside unread and is no part of
the results.

The first run of the committed procedure stopped at the outside method
on the first subtree source. The program that the driver wrote put the
clauses of one predicate apart, the system warned of it, and a warning
fails a run. The results that the run had written for the engine and for
the other sources were read. The driver now writes the clauses of each
predicate together, and a third small source that is no tuning source
has that shape. No source, rule or step of the procedure changed. The
results are those of a whole second run.

## Operation

One investigation asks what holds of a ground atom while the request
reads the scopes `kept` and `withdrawn`, and asks again after the request
withdraws `withdrawn` and reads `kept` alone. An oracle in the driver
computes both answers by naive iteration to the least model. It shares no
code with the engine. The driver stops when the engine gives another
definitive answer.

## Sources

A source is a text file of claims, rules and one question. Every atom
applies a relation to no argument or to one, and every rule has one
variable at most.

- **layered** is written for this test. It has 64 layers of 64 atoms.
  The first layer is claimed. A stated share of its atoms, chosen by the
  seed, is claimed in `withdrawn` and the rest in `kept`. Each atom of a
  later layer has two rules, and each rule has two body atoms drawn by
  the seed from the layer below. The question is an atom of the last
  layer drawn by the seed. The shares are 1, 4, 5, 6, 7, 8, 12 and 16
  sixteenths. The tuning seeds are 1 to 4, which gives 32 sources. The
  oracle counts the atoms that remain derived after the withdrawal: over
  98% of the 4096 at a quarter and below, and under 3% at a half and
  above. The shares of 5, 6 and 7 sixteenths were added on that count,
  before any run of the maintain arm and any pair, so that the sources
  cover the range in which the remaining share falls. The fall belongs
  to this family. An atom with two rules of two body atoms is derived
  from a layer of which the share s is derived with the chance
  1 − (1 − s²)², which equals s near 0.62. A first layer that keeps less
  loses its derived atoms layer by layer, and one that keeps more
  recovers them, so the remaining share falls near a withdrawn share of
  0.38. A shape that people hold may have no such fall.
- **chain** is the family of the first pilot at size 4096, with its one
  claim in `withdrawn`. It is the case in which nothing remains.
- **subtree** has the shape of data that people hold. It is a slice of
  [Wikidata](https://www.wikidata.org/wiki/Wikidata:Licensing), which is
  under CC0, read from the public mirror at `qlever.dev` because the
  query service of Wikidata refused requests on the day: the classes
  below musical instrument (Q34379) by subclass of, each subclass statement between them as a rule over one variable,
  and the instance statements of those classes as claims. The slice
  takes the 1024 classes and the 4096 statements with the least
  identifiers when there are more, which is the size of the layered
  sources. The scope `withdrawn` holds the
  instance statements of the one class that has the most of them. The
  question asks whether the item with the least identifier among those
  statements is a musical instrument. The file states its query and the
  day it was run, so that the slice can be fetched again. It is
  [`subtree-Q34379.txt`](subtree-Q34379.txt) `31766523d42a4d96b83fa041c0bc9fd76203735cca97e3ed2951fd35c10fd596`.
  The slice holds 1024 of 5952 classes, 790 of 6918 subclass statements
  and 4096 of 25456 instance statements, and its withdrawn class holds
  2284 of them.
- **subtree second** is the same slice with another class withdrawn, so
  that the shape people hold stands on both sides of the boundary.
  `sources.py` cuts it from the committed file. Its rules and claims are
  the same. The scope `withdrawn` holds the instance statements of the
  class with the second most of them, which is Q281460 with 978 of the
  4096, under a quarter. The question asks whether the item with the
  least identifier among those statements, Q4208, is a musical
  instrument. This source was fixed before any result of a subtree
  source was read.

  The evaluation slice of the record has a root that
  is neither above nor below the root of these two. A class can have two parents, so
  the record states every class and every rule that the two slices have
  in common.

A family of our own making shows that a case exists. The slice shows one
shape that people hold. Neither shows how often a shape occurs.

## Arms

- **Rebuild** is the baseline. It investigates the question while reading
  both scopes, and then investigates it again from nothing while reading
  `kept`.
- **Maintain** is the candidate. It makes the same first attempt and then
  resumes from its continuation with a request that reads `kept`.

One total ceiling binds both attempts of a run. The second attempt of
the rebuild arm receives what the first left of it.

## Outside method

SWI-Prolog 11.0.4 runs every source, built as the
[first pilot](../withdrawal-pilot/README.md#outside-method) records. The
driver writes each source as a program that it does not keep. A derived
relation is a variant table declared incremental, and a claimed relation
is a dynamic predicate declared incremental. No source has negation. The
program asserts every claim, asks the question, retracts the claims of
`withdrawn` and asks again.

- **Incremental** leaves the tables to the system, which marks the
  depending tables invalid and evaluates them again on access.
- **Abolished** abolishes all tables before it asks again.

Its answers carry no evidence that a checker accepts, so each is raw
output. Of the 100 tests of the build's `ctest` run, exactly three
failed in the first run: `http:http`, `swipy:janus` and
`swipy:xsb_janus`. All three passed when run again, and no other test
failed. The record of the build does not show which of the 100 tests
exercise tabling. One separate trial passed: a tabled incremental
predicate over a dynamic fact answered `[a]`, then `[a,b]` after an
assert, and correctly again after a retract. The installed system ships
no test files, and the driver records that. The check that this
measurement relies on is the oracle. The driver compares every answer of the outside method
with the oracle and stops at the first that differs.

## Costs

The costs are those of the first pilot: engine steps from the reports,
retired instructions in user mode and processor time from `perf stat`,
and elapsed time, peak resident bytes and major page faults read by the
process of itself. The program of the outside method reads its own
elapsed time from its first goal to its last, its inferences and its peak
resident bytes. Retired instructions do not show memory traffic or
waiting, so elapsed time is published beside them.

## Procedure

1. **Ceilings.** For each source, run both arms once at each ceiling
   that is a power of two, from 2 to 2 to the power 40, until both arms
   settle both judgments.
2. **Pairs.** For each source, run ten pairs at the least ceiling at
   which both arms settle both judgments. A pair is one run of each arm,
   one straight after the other, and the arm that runs first alternates.
   Run ten pairs of the two forms of the outside method in the same way,
   each run under a limit of 600 seconds.
3. **Swapped pairs.** A pair in which either run reports a major page
   fault is discarded and run again. After five discarded attempts at
   one pair the source is reported as not measured.

## Rules fixed before the published run

- **Measure.** The cost of a run is its retired instructions. The ratio
  of a source is the median over its pairs of the candidate over the
  baseline.
- **Grid of a family.** It runs from the least ceiling at which either
  arm settles a judgment of any of its tuning sources to the greatest
  ceiling that any of them needs for both arms to settle both.
- **Operating point of a family.** It is the greatest, over its tuning
  sources, of the least ceiling at which the rebuild arm settles both
  judgments. The baseline then settles every judgment, so the time
  endpoint is read at equal coverage.
- **Ceiling in seconds of a family.** It is the least power of two, in
  seconds, that is at least ten times the greatest elapsed time of
  either form of the outside method on its tuning sources.
- **Spread between sources.** For each family and share, the pilot
  states the ratio of every source. The record takes its minimum number
  of sources from a simulation over these ratios.
- **The result that drops the technique.** The record applies this rule
  to the evaluation sources of each shape, and the pilot applies it to
  nothing. It has three outcomes for a shape. The technique gains when
  the whole interval of the ratio lies below one less the margin. It is
  dropped when the whole interval lies above one less the margin, and
  it is rejected as a loss when the whole interval lies above one. It is
  not decided when the interval contains one less the margin. The ratio
  of one source barely moves between pairs, so more pairs do not narrow
  the interval and more sources do. A shape that is not decided
  receives new sources, up to twice the minimum number, and is then
  reported as not decided. The boundary is the withdrawn share at which
  the ratio crosses one. The record measures it on the layered family,
  with the chain as the case beyond it.
- **What the pilot does not decide.** A difference between the arms on
  tuning sources is no result.

## Run it

```sh
cargo build --release --locked
python3 -B sources.py sources
python3 -B pilot.py target/release/withdrawal-regimes sources SWIPL results.jsonl
```

`SWIPL` is the path of the outside method's program. `sources.py` writes
the layered and chain sources, checks the digest of the subtree source
and cuts the second subtree source from it. The package takes the arm,
the judgment of an attempt and the reading of costs from the library of
the [first pilot](../withdrawal-pilot/README.md), so the two measure
alike. `pilot.py` needs `perf` with permission to count the user-mode
instructions of its own processes.
