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

  A record that takes an evaluation slice of Wikidata must take one
  whose root is neither above nor below the root of these two. A class
  can have two parents, so it must also state every class and every
  rule that its slice has in common with them.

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
`swipy:xsb_janus`. All three passed when run again, the two of the
Python interface once the folder of Python was named, and no other test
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
  either form of the outside method on its tuning sources. A discarded
  run is not read. A family with a source that is not measured has no
  such ceiling.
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

## Results

The results are [`results.jsonl`](results.jsonl) `66f69b78102e4cc15509b250984963c38ccc1dd1c31199f35584c22cf25364c4`,
one record for each run, with the host, the versions and the digest of
every source. `python3 -B pilot.py --summary results.jsonl` prints every
table, of which the last follows. The run read 35 sources on an AMD
Ryzen AI Max+ 395 with 98,487,696 kB of memory under Linux 7.3.8, with
rustc 1.103.0-nightly (47a8f579a 2026-12-20). No answer of the engine or
of the outside method differed from the oracle, and no run of the
outside method reached its limit.

| Family | Grid | Operating point | Ceiling in seconds | Instruction ratio maintain/rebuild by source |
| --- | --- | --- | --- | --- |
| chain | 131072 to 262144 | 262144 | 2^1 = 2 | chain-4096.txt: 1.0025 |
| layered 1of16 | 262144 to 524288 | 524288 | 2^-1 = 0.5 | layered-1of16-1.txt: 0.9994; layered-1of16-2.txt: 0.9995; layered-1of16-3.txt: 0.9991; layered-1of16-4.txt: 0.9992 |
| layered 1of2 | 262144 to 524288 | 524288 | 2^3 = 8 | layered-1of2-1.txt: 1.0003; layered-1of2-2.txt: 1.0003; layered-1of2-3.txt: 1.0003; layered-1of2-4.txt: 1.0003 |
| layered 1of4 | 262144 to 524288 | 524288 | none: layered-1of4-2.txt not measured | layered-1of4-1.txt: not measured: major page faults; layered-1of4-2.txt: 0.9999; layered-1of4-3.txt: 0.9999; layered-1of4-4.txt: 0.9999 |
| layered 3of4 | 262144 to 524288 | 524288 | 2^1 = 2 | layered-3of4-1.txt: 1.0005; layered-3of4-2.txt: 1.0005; layered-3of4-3.txt: 1.0005; layered-3of4-4.txt: 1.0006 |
| layered 3of8 | 262144 to 524288 | 524288 | none: layered-3of8-4.txt not measured | layered-3of8-1.txt: 1.0000; layered-3of8-2.txt: 1.0002; layered-3of8-3.txt: 1.0001; layered-3of8-4.txt: 1.0001 |
| layered 5of16 | 262144 to 524288 | 524288 | none: layered-5of16-1.txt, layered-5of16-3.txt not measured | layered-5of16-1.txt: 1.0001; layered-5of16-2.txt: 1.0000; layered-5of16-3.txt: 1.0000; layered-5of16-4.txt: 0.9999 |
| layered 7of16 | 262144 to 524288 | 524288 | 2^-1 = 0.5 | layered-7of16-1.txt: 1.0002; layered-7of16-2.txt: 1.0002; layered-7of16-3.txt: 1.0002; layered-7of16-4.txt: 1.0003 |
| layered all | 262144 to 524288 | 524288 | 2^-1 = 0.5 | layered-all-1.txt: 1.0007; layered-all-2.txt: 1.0007; layered-all-3.txt: 1.0007; layered-all-4.txt: 1.0007 |
| subtree second | 131072 to 262144 | 262144 | 2^-3 = 0.125 | subtree-Q34379-second.txt: 1.0020 |
| subtree | 131072 to 262144 | 262144 | 2^-2 = 0.25 | subtree-Q34379.txt: 0.9451 |

### What the pilot shows

- **Ceilings.** Both arms settle the first judgment at the same ceiling
  and both judgments at the next power of two, on every source: 131,072
  and 262,144 steps on the chain and on both slices, 262,144 and 524,288
  on every layered source.
- **Steps.** On the chain and on every layered source the maintained
  arm spends more steps than the rebuild, by 4.4% to 6.6% on layered
  and by 12.2% on the chain. On the slices it spends fewer: 8.6% fewer on
  the second slice and 19.2% fewer on the first.
- **Instructions.** The ratio of a source moves by under 0.01% between
  its pairs. It lies between 0.9991 and 1.0007 on every layered source
  at every share, at 1.0025 on the chain and at 1.0020 on the second
  slice. On the first slice it is 0.9451. The layered range includes
  `layered-1of4-1.txt`, which the rule leaves as not measured, by the
  six pairs it completed. The fall of the remaining share near 0.38
  shows in the ratio and is small. The layered sources whose answer
  stays supported have a ratio of 1.0001 at most, and the 17 whose
  answer falls to neither have 1.0002 at least. The two groups differ by
  0.0016 at most, against a margin of 0.1.
- **Elapsed time.** The median ratio of elapsed time lies between 0.92
  and 1.31 over the layered sources. Between the pairs of one source it
  moves by 19% of the median at least and by more than ten times the
  median at most. It is 0.88 on the first slice
  and 1.03 on the second.
- **The first slice.** The withdrawn class of the first slice reaches
  the root by no rule that the cut kept, so the question has the answer
  neither before the withdrawal and after it. The source measures a
  withdrawal that the question does not depend on. The maintained arm
  spends 79,461 steps on its second attempt, against 128,999 for the
  rebuild.
- **Outside method.** The incremental form uses 1.2% to 1.5% fewer
  instructions than the abolished form where the answer stays supported,
  0.8% to 0.9% more where it falls to neither on layered sources, and
  92% more on the chain. On the slices the two forms differ by under
  0.5%. These counts include the start of the system and the reading of
  the program, which this pilot does not measure apart, so they are
  drawn toward one as those of the engine are. The inferences and the
  elapsed time that the program reads of itself leave that out. On the
  measured layered sources whose answer stays supported, the
  incremental form makes 0.52 to 0.63 of the inferences of the abolished
  form in 0.54 to 0.70 of its elapsed time. Where the answer falls to
  neither it makes 1.24 to 1.26 of the inferences. On the chain it makes
  twice the inferences in 3.5 times the elapsed time. On the slices it
  makes 0.995 and 0.965 of the inferences. The greatest elapsed time of
  a kept run is 0.461 seconds.

### What the pilot shows of its own method

- **The load.** A run reads its source and prepares the theory before
  the first attempt, in both arms alike. The run of each source at a
  ceiling of 2 steps shows what that costs: 55% of the instructions of a
  pair run on the chain, 60% to 65% on layered, 83% on the second slice,
  and on the first slice 69% of a rebuild and 73% of a maintained run. The ratio above is therefore drawn toward one.
  This reading was not among the rules fixed before the run. With the
  instructions of the run at a ceiling of 2 taken from each arm, the
  ratio lies between 0.998 and 1.002 on layered, at 1.006 on the chain,
  at 1.012 on the second slice and at 0.821 on the first.
- **Major page faults.** The host was short of memory during the run.
  The rule discarded 136 runs, 36 of the engine and 100 of the outside
  method. After five discarded attempts at one pair, the engine is not
  measured on `layered-1of4-1.txt`, and the outside method is not
  measured on `layered-1of4-2.txt`, `layered-3of8-4.txt`,
  `layered-5of16-1.txt` and `layered-5of16-3.txt`. The tables leave
  those sources out of the method that is not measured, and the three
  families of the last four have no ceiling in seconds. A major page fault of the outside method
  can also come from the saved state that it maps at its start, and the
  count does not tell that from a page that was swapped.
- **The steps and the instructions disagree.** On every source but the
  first slice the arms differ by 4.4% to 12.2% in steps and by 1.2% at
  most in instructions net of the load. On the first slice the two
  nearly agree: 19.2% fewer steps and 17.9% fewer instructions net of
  the load. A step is not a unit of work that the two arms share.
- **The build.** The driver records the commit of the checkout. It does
  not check that the program was built from that commit.

### What the pilot fixes for the record

- The measure of the time endpoint is retired instructions. The record
  takes the cost of the load out of it, by a rule fixed before its run.
- The grid and the operating point of each family are those of the
  table. The ceiling in seconds of a family is that of the table where
  it has one. The record takes one grid and one ceiling in seconds for
  all families and states how they follow from the table.
- The ratio differs between the sources of one layered share by 0.0004
  at most, and between the two slices by 0.057.
- The question of a source must depend on the withdrawn scope. The
  record requires that the answer before the withdrawal is supported
  and that a derivation of it uses a claim of the withdrawn scope.
- A step ceiling binds the two arms unequally where the maintained arm
  spends more steps for the same instructions.

The [protocol](../../architecture/research/protocol.md) reads work, the
retired instructions of a run less its load, and calls a loss a ratio
that lies wholly above one plus the margin. The rule of this page for
the result that drops the technique calls a loss a ratio wholly above
one, and it states the boundary as the share at which the ratio crosses
one. The protocol and the case record govern a comparison, and the
record states its own rule for both.

The pilot decides no comparison. Every source is a tuning source, and
the ratios above are no result of the protocol.

## Sources of the record

The [case record](../../architecture/research/case-signed-atom.json)
takes its tuning sources and its evaluation sources from this package.
`python3 -B sources.py --evaluation 80 DIR` writes the evaluation
sources. The pilot reads none of them. The
[evaluation](#the-evaluation) runs them.

- **Layered.** Eighty sources of each of the shares 1, 4, 6, 8 and 16
  sixteenths, with the seeds from 101 upward in order. The record takes
  the first forty of a share as its stratum and all eighty as the
  extended stratum.
- **Slice.** One slice of Wikidata below cheese (Q10943), which is
  neither above nor below musical instrument. `fetch_subtree.py` fetches
  it with that root, and cuts it to 1024 classes and 4096 instance
  statements as it cuts the tuning slice. The file is not yet in the
  package: the public services refused the requests for their rate, so
  the record registers the stratum as empty. The root was chosen for the
  small cost of its queries, after the service refused those of a
  larger subtree for its budget, and before any answer about either
  subtree was read. The first fetch that completes is the one used.
- **Admission.** A source is admitted when its question depends on the
  withdrawn scope: the answer that reads both scopes is supported, and
  one derivation of it uses a claim of `withdrawn`. A seed whose layered
  source is not admitted is passed over and printed. The slice withdraws
  the instance statements of the first class, in falling order of their
  number, that holds under a quarter of all and whose least item gives
  an admitted question.

`python3 -B minimum.py results.jsonl` simulates the least number of
sources at which the interval of the protocol covers the true ratio of
work. For each layered share, the population is its four tuning
sources with the work of both arms, net of the load. A trial draws a
number of sources with replacement and computes the 95% percentile
interval from 1000 resamples, and 2000 trials give the share of
intervals that contain the ratio of the population. The share 1of4 is
left out, because the engine is not measured on one of its sources.

| Share | Sources | 10 | 20 | 30 | 40 | 60 |
| --- | --- | --- | --- | --- | --- | --- |
| 1of16 | 4 | 0.913 | 0.935 | 0.925 | 0.942 | 0.946 |
| 1of2 | 4 | 0.910 | 0.929 | 0.942 | 0.935 | 0.942 |
| 3of4 | 4 | 0.913 | 0.930 | 0.926 | 0.932 | 0.941 |
| 3of8 | 4 | 0.889 | 0.922 | 0.940 | 0.951 | 0.942 |
| 5of16 | 4 | 0.908 | 0.928 | 0.941 | 0.938 | 0.934 |
| 7of16 | 4 | 0.899 | 0.934 | 0.942 | 0.941 | 0.948 |
| all | 4 | 0.913 | 0.929 | 0.935 | 0.941 | 0.943 |

The coverage of every share is at least 93% at forty and at sixty, and
92.5% and 92.6% for two shares at thirty. With 2000 trials the standard
error of a coverage is near 0.55 percentage points, so the simulation
does not tell thirty from forty. The record takes forty as the cautious
number of the two. The simulation draws from four sources a share, so
it shows the behaviour of the interval and not the spread of a larger
population. It uses 1000 resamples where the scoring tool uses ten
thousand.

## The evaluation

`evaluate.py` makes the one evaluation of the
[case record](../../architecture/research/case-signed-atom.json). The
fields `run_order`, `costs` and `endpoints` of the record govern the
order, the runs that are discarded and the verdict of each stratum, and
[`tools/score.py`](../../tools/score.py) scores and compares the runs.

```sh
cargo build --release --locked
python3 -B sources.py --evaluation 80 SOURCES
python3 -B evaluate.py run --published --program PROGRAM --sources SOURCES --swipl SWIPL evaluation.jsonl
python3 -B evaluate.py validate evaluation.jsonl
python3 -B evaluate.py report evaluation.jsonl
python3 -B evaluate.py extend --published --program PROGRAM --sources SOURCES --swipl SWIPL evaluation.jsonl STRATUM ...
```

`PROGRAM` is a copy of `target/release/withdrawal-regimes` outside the
target folder, because another build in that folder replaces the program
while the evaluation runs. `SOURCES` is a folder outside the checkout,
because a new file beside the harness counts as an uncommitted change.
The results file does not.

- **`run`** runs the five layered strata and the stratum `answers`, and
  then once more the sources that were set aside. The option `--published`
  states that the commit of the build is published, and no evaluation
  source is run without it. The build is the commit of the checkout, and
  `--build COMMIT` refuses any other. The command refuses uncommitted
  changes to the program or the harness, a host or a release of the
  outside method that the record does not name, and a source whose digest
  is not that of the record. It does not check that `PROGRAM` was built
  from the commit. It writes the digest of the program into the results.
- **Continuation.** The same command continues a file that a stop left
  unfinished. It refuses another build, program or host.
- **A long run.** Started as `nohup python3 -B evaluate.py run ... > LOG 2>&1 &`,
  the command outlives its terminal. `LOG` is a file outside the checkout:
  without the redirection `nohup` writes `nohup.out` beside the harness,
  which counts as an uncommitted change. The harness keeps ignoring a
  signal that it was started to ignore. Without `nohup`, a closed terminal
  stops it.
- **`validate`** checks every run line with the scoring tool.
- **`report`** prints for each stratum the comparison of settled
  judgments, the comparison of work and the verdict of the record. It
  refuses a file whose sources are not all run.
- **`extend`** runs the forty further sources of the named strata. It
  accepts exactly the strata that the rule of the record calls for, which
  the report lists.

### One evaluation

The record admits one evaluation, and it is the results file of its first
run. The harness cannot see another file. `run` writes
`evaluation-begun.json` beside the sources, with the path of the results
file. While that marker stands, `run` and `extend` refuse every results
file at another path, new or begun before, and they refuse to begin the
named file again when it is missing. They continue the file that the
marker names. The marker guards against a mistake alone: another copy of
the sources has none.

### Load runs

With the word `load` in place of the ceiling, the program reads and
prepares the source as a run does, makes no attempt and prints its costs
alone. Both arms prepare one theory in one way, so the load does not
depend on the arm. The load run of the outside method consults the same
program without a goal. A load run is made directly before each run. The
member `load_run` of a run holds its elapsed time, peak resident bytes,
major page faults and status. The engine reads the first two of itself.
For the outside method they are the time of the process under `perf` and
the greater peak of the two programs.

### Sources stated in words

The four sources of the stratum `answers` have no file.
`PROGRAM answers SOURCE CEILING` states the theory of one, asks each of
its judgments under signed rules by one investigation, and prints one
response for each. One total ceiling binds the investigations of a run.
The program also states the small tuning sources `chain` and `fanout`,
on which this form is tried.

### Results file

The file is a journal that is only appended to. A run that delivered its
line is one line in the schema `entailkit.run.v2`, with the further
member `harness`: its number, round, pair, attempt and position, and the
line of the program. Every other line is an event in the schema
`entailkit.evaluation.v1`. The event `discarded-run` holds a run that the
harness could not use, with what it saw. A figure that it could not read
is null. The member `runs` of an event
lists runs that are discarded after they were written: the partner of
such a run, or the runs of a system on a source that is set aside or was
running at a stop. A rejected run is in no such list, and the reader
refuses a file that lists one.

The seconds of a run of the outside method count from its first goal, as
the record states its costs. The program writes one line to its error
stream at that moment, before it reads its clock. Major page faults are
those that a program reads of itself and those that `perf` counts in
user mode. One of either discards the pair, unless the run is rejected.

### Where the record is silent

The harness fixes these readings before the first run of the evaluation.

- **Ceiling of the outside method.** Its seconds count from the first
  goal, as `costs` states them, and the harness ends a run that is still
  running that long after the goal. The published `time` and `spent` of
  such a run are its ceiling.
- **An outside run without a first goal.** A run that does not reach its
  first goal in 600 seconds is ended, and its pair is discarded as for
  any run without a line of result.
- **An ended run with a page fault.** An outside run that the harness
  ends and that reports a major page fault discards its pair for the
  fault.
- **Load runs.** A load run is limited to 600 seconds. A load whose count
  is above the count of its run is read as no count.
- **A rejected run without a count.** The rejection stands when the load
  run of a rejected run fails, when its count cannot be read, and when
  its count is above the count of the run. The report then states the
  verdict without a comparison for that stratum.
- **The partner of a rejected run.** It is made again alone, in the
  second round as in the first. It shares the five attempts of its pair,
  so the attempts before the rejection count.
- **A line of another run.** A line that names another source, arm, form
  or ceiling than the harness asked for counts as no line of result.
- **An ended run without a peak.** An outside run that the harness ends
  and whose peak resident size it cannot read has no readable count, so
  its pair is discarded.
- **A rejected run and a source that is not measured in one stratum.**
  The report states the verdict rejected, or void for the baseline, and
  names the source that is not measured.
- **A second round that fails at one point.** That point is not measured
  for the system, and the other points are run.
- **A stop.** An interrupt, a quit, a termination or a hangup takes effect once
  the run at hand and its load run have ended and are written, so no
  line that a program delivered is lost. That can take the limits of both
  runs. A stop that no program can hold back, as of the host, can lose
  the run at hand. A stop between the runs of two systems on a source repeats
  nothing. A stop in the second round begins that round again for the
  system.
- **The stratum `answers`.** A run of it has no partner, and the rules of
  a discarded pair read it as a pair of one run. The sources `diamond`
  and `cycle` declare the empty scope `c` for all their judgments, and
  `conflict` and `growth` have no such scope.
- **The name of the processor.** The harness reads the host's name with
  `w/` as the record's `with`.

### Rehearsal

```sh
python3 -B sources.py TUNING
python3 -B evaluate.py rehearse --pairs 2 --program PROGRAM --sources TUNING --swipl SWIPL rehearsal.jsonl layered-1of4-1 fanout
```

A rehearsal runs tuning sources through the same code with a stated
number of pairs. It refuses every evaluation source. Each of its lines
has the member `rehearsal`, and its runs have the schema
`entailkit.rehearsal.v1`, which the scoring tool refuses. The commands
`run`, `extend` and `report` refuse its file.

### Tests

```sh
python3 -B -m unittest measurements/withdrawal-regimes/test_evaluate.py
```

The harness starts every process of a system through one function, and
the tests put another in its place, so they start no process. They run
from the root of the repository. No gate runs them.

### Result

The evaluation is [`evaluation.jsonl`](evaluation.jsonl) `f67d5dc128765f55adf831f32f62e4742c4329fdf0dc6061d0c62129d821f5c9`.
It ran from the build `fc1f7aa7c437d5347e5cfecb1fa8c8b17af05528` with
the program of digest
`72e14379c11469562be6d22b4173affabc1f175e3561ae08b1e340f69a55b268`, on an
AMD Ryzen AI Max+ 395 with 98,487,696 kB of memory under Linux 7.3.8,
with rustc 1.103.0-nightly (47a8f579a 2026-12-20) and SWI-Prolog 11.0.4.
It took 18,160 seconds in one piece: the journal holds no event of a
stop or a continuation. The journal states no time of day.

**The technique `maintain` is kept on no stratum.** Four strata drop it
and one is not decided. `python3 -B evaluate.py report evaluation.jsonl`
prints the reading below. The ratio is the work of the engine with
`maintain` enabled over its work with it disabled, at the ceiling 524288,
and the technique is kept only where the whole interval lies below 0.90.

| Stratum | Sources | Low | Ratio | High | Verdict of the record |
| --- | --- | --- | --- | --- | --- |
| layered-1of16 | 40 | 0.99813 | 0.99829 | 0.99844 | dropped |
| layered-1of4 | 39 of 40 | | | | not measured, not decided |
| layered-3of8 | 40 | 1.00026 | 1.00031 | 1.00036 | dropped |
| layered-1of2 | 40 | 1.00083 | 1.00086 | 1.00090 | dropped |
| layered-all | 40 | 1.00199 | 1.00201 | 1.00202 | dropped |

- **Size of the effect.** On every decided stratum the ratio and its
  whole interval lie within 2.1 parts in a thousand of one. Maintenance
  is cheaper by 1.7 parts where the withdrawn scope holds a sixteenth of
  the claims. It is dearer by 0.3 parts at three eighths, by 0.9 at a
  half and by 2.0 where it holds all of them. No interval reaches the
  margin, so no extended stratum is called for and none is run.
- **Verdicts of the tool.** On the four decided strata the tool reports
  inconclusive for work and for the primary endpoint, whose difference
  is 0 with the interval 0 to 0. The form of the result under the record
  is "none kept".
- **Judgments.** On every decided stratum both states settle the same
  judgments, and no source regresses. Every run of the engine on a layered
  source at the ceiling 524288 that delivered its line decides both
  judgments of the source.
- **Rejections.** No run of the engine or of the outside method is
  rejected: no definitive answer contradicts the oracle and no spend is
  above its ceiling.
- **The stratum `layered-1of4`.** The engine does not measure
  `layered-1of4-128` at the ceiling 524288, because its second pair, number 1 in the journal, reports major page
  faults in each of five attempts in both rounds. The record then reads no comparison for the stratum and no
  extended stratum in its place. The shape in which the withdrawn scope
  holds a quarter of the claims is not decided by this version.
- **The stratum `answers`.** The four sources give the same answers at
  the three ceilings. `diamond`: supported with both scopes and with one
  withdrawn, neither with none left. `cycle`: supported before the
  withdrawal, neither after. `conflict`: both, then supported when the
  opposition is withdrawn and opposed when the support is. `growth`: the
  conflict survives as both. They are published and not judged.

**Runs.** The file holds 34,208 lines. 23,730 runs stand, 5,750 runs are
discarded and published, and none is rejected. Every run that
the harness could not use reports a major page fault, of itself or of its
load run: 2,544 runs in 2,041 discarded pairs. The other discarded runs
are the partners of those and the first round of a source that is set
aside.
72 times a source is set aside for a system and run again in the second
round.

**Not measured.** 21 points on 14 sources are not measured after the
second round. Three are of the engine, all in `layered-1of4`: source 128
at 524288, and source 130 at 131072 and 262144. The other 18 are of the
outside method and do not touch the comparison of the engine:

| Stratum | Source and ceiling in seconds of the outside method |
| --- | --- |
| layered-1of16 | 106 at 2, 4 and 8; 107 at 2 |
| layered-1of4 | 101, 124, 128, 129 and 130 at 8; 138 at 2 |
| layered-3of8 | 108 at 2 |
| layered-1of2 | 106 at 2; 109 at 2 and 4; 120 at 4 and 8; 131 at 8 |
| layered-all | 113 at 2 |

**The outside method.** The journal holds every run of it with its
answers, work, elapsed time and peak bytes. The report prints none of
them, because the record judges the technique on the engine alone.

**Empty stratum and missing cells.** The stratum `held` is registered
for a slice of data that people hold and is empty in this version, so
the result concludes nothing about such data. The record names these
cells as missing, and no run fills them: the policy `stored-priority`,
for the technique, for the engine and for the outside method, and the
arms `small`, `independent` and `cooperating`, which run the procedure
of the single arm.

**What the result does not show.** The comparison is of work in user-mode
instructions less the load, as the record states it. It reads one
generator of layered theories at one size, and no time under a quiet
host. The readings of
[Where the record is silent](#where-the-record-is-silent) govern every
run of it.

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
