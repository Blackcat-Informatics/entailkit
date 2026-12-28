<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# The cost of graph selection for plain entailment

Can a caller choose a context once, keep plain rows and pay for sharing
only when it helps? This standalone release experiment measures selection
around `Engine::materialize` at EntailKit revision
`d8f1074d34b1cededf1c3deaab64d42bd830b5e4`. Every layout uses the same
search, evidence builder, CPU checker and output contract. This isolates
one choice at the public boundary. It says nothing about replacing the
joins inside the engine, using a negative sign, or executing a richer
truth policy.

## Result

**Keep the plain baseline for ordinary calls.** Only the four identical
graphs show a clear gain. Sharing one checked response per snapshot
takes 32.35% of plain elapsed time and 93.57% of peak heap. Changing
one individual in each graph removes the reuse opportunity. These two
points do not locate a crossover at any intermediate overlap. For a
single graph the work and peak intervals for specialization fit the
band, but the elapsed intervals extend outside it.

The uniform row adds 16 bytes and fails the storage condition in every
stratum. Its Simple peak is about 6% higher. The separate engines give
no established advantage. Nothing in this result warrants replacing a
production solver or advertising negligible overhead.

The [evaluation journal](evaluation.jsonl.xz) has 5,760 raw answers and
5,760 verified answers across 480 sources. Every source settles in every
repeat. There are no refusals, wrong answers, incomplete runs or
rejections. The paired difference in settled fractions is zero throughout.
The runs make 45,792 checked materializations. The greatest spend is
420,233 steps in one run. The [pilot journal](pilot.jsonl.xz) has 240
runs on different seeds. Each table entry below is a ratio to plain,
with the unrounded interval used for the decision.

| Stratum | Layout | Work | Elapsed | Peak | Decision |
|---|---|---|---|---|---|
| simple | uniform | 1.0017 [1.0015, 1.0019] | 1.0213 [0.9889, 1.0551] | 1.0596 [1.0588, 1.0603] | extra fields |
| simple | specialized | 1.0000 [1.0000, 1.0000] | 1.0227 [0.9885, 1.0574] | 1.0000 [1.0000, 1.0000] | inconclusive |
| simple | separate | 0.9999 [0.9998, 1.0001] | 1.0023 [0.9678, 1.0383] | 1.0020 [1.0019, 1.0021] | inconclusive |
| one | uniform | 1.0007 [1.0006, 1.0008] | 1.0067 [0.9727, 1.0408] | 1.0167 [1.0164, 1.0170] | extra fields |
| one | specialized | 1.0000 [1.0000, 1.0000] | 1.0049 [0.9728, 1.0378] | 1.0000 [1.0000, 1.0000] | inconclusive |
| one | separate | 1.0001 [1.0000, 1.0002] | 0.9904 [0.9521, 1.0300] | 1.0016 [1.0016, 1.0017] | inconclusive |
| disjoint | uniform | 1.0008 [1.0007, 1.0009] | 1.0037 [0.9675, 1.0418] | 0.9995 [0.9978, 1.0013] | extra fields |
| disjoint | specialized | 1.0001 [1.0001, 1.0001] | 0.9993 [0.9647, 1.0356] | 1.0000 [1.0000, 1.0000] | inconclusive |
| disjoint | separate | 1.0001 [1.0000, 1.0001] | 1.0032 [0.9703, 1.0374] | 1.0010 [1.0010, 1.0011] | inconclusive |
| near | uniform | 1.0008 [1.0007, 1.0010] | 1.0135 [0.9774, 1.0498] | 0.9997 [0.9979, 1.0015] | extra fields |
| near | specialized | 1.0007 [1.0007, 1.0007] | 1.0116 [0.9779, 1.0454] | 1.0000 [1.0000, 1.0000] | inconclusive |
| near | separate | 1.0000 [0.9999, 1.0001] | 0.9946 [0.9583, 1.0313] | 1.0010 [1.0010, 1.0011] | inconclusive |
| same | uniform | 1.0008 [1.0007, 1.0009] | 1.0149 [0.9762, 1.0552] | 0.9992 [0.9975, 1.0010] | extra fields |
| same | specialized | 0.2571 [0.2569, 0.2573] | 0.3235 [0.3123, 0.3354] | 0.9357 [0.9304, 0.9414] | faster |
| same | separate | 1.0000 [0.9999, 1.0001] | 1.0130 [0.9739, 1.0543] | 1.0011 [1.0010, 1.0011] | inconclusive |

For identical graphs, plain makes twelve materializations per request
and specialization makes three. Median allocations fall from 56,658
to 14,210 and median proof bytes from 93,376 to 23,344. The medians
below are over all repetitions in this stratum. Times are microseconds.
Query scans are already included in the three snapshot times.

| Layout | Cold | After insertion | After withdrawal | Query scans |
|---|---:|---:|---:|---:|
| Plain | 2,968 | 2,437 | 1,790 | 14.2 |
| Uniform | 3,027 | 2,403 | 1,841 | 14.0 |
| Specialized | 1,048 | 733 | 520 | 4.0 |
| Separate | 2,948 | 2,415 | 1,842 | 14.5 |

## What a run buys

One request covers a cold build of each selected graph, insertion of one
type assertion, and withdrawal of the first subclass edge while the
insertion remains. Each change rebuilds the graph. Each materialization
includes sixteen scans counting type rows. A response contains the sum
of those counts and every distinct triple for each graph at each snapshot.
The kernel checks the complete closure inside the call. A separate path
enumerator checks the delivered sets, their cardinalities and the counts.
An incomplete attempt releases no prefix. Absence decides no negation.

| Layout | Row bytes | Selection and dispatch |
|---|---:|---|
| Plain | 128 | One vector of borrowed triples per graph. Rebuild in turn with the same engine. |
| Uniform | 144 | Copy each input triple into a relation with a context index and a positive sign. Scan both fields to select each graph. |
| Specialized | 128 | Choose the plain operator for one graph. For many, compare the ordered input slices and reuse a checked response only on exact equality. |
| Separate | 128 | Create an engine per graph with the same grant. Each owns its input partition and builds its own result. |

These widths are Rust sizes on the measured host. Uniform selection
still pays to project into plain engine input. The engine holds a grant
and no persistent indexes, so separate instances model neither process
isolation nor a second implementation. A reused result includes the
query count. Every copy is checked against the destination graph.
The specialization never reuses a result across a change.

The generator in [cases.py](cases.py) draws a chain of two to five
edges and seven to sixteen individuals with a common type. Odd seeds add
a diamond. The Simple stratum adds a quoted triple as an opaque object
and the same literal with language tags `en` and `EN` for each of six
to fifteen selected subjects, including classes.
The quoted subject, predicate and object are `urn:a`, `urn:p` and
`urn:b`. The two spellings join and the quoted triple stays unasserted.
The other strata use the six-rule RDFS selection. On this input only
subclass transitivity and type propagation can fire.

| Stratum | Selected graphs | Shared content |
|---|---:|---|
| simple | 1 | Identity closure, including repeated equal terms |
| one | 1 | One subclass graph |
| disjoint | 4 | Distinct local names in each graph |
| near | 4 | The last individual differs, including every use after insertion |
| same | 4 | Every ordered triple agrees |

The input is one triple per line with space-separated tokens, one blank
line between graphs and two between snapshots. An IRI is its own token.
The tokens `*`, `@en` and `@EN` denote the quoted term and the two
spellings of the literal with lexical form `x`. The release fixtures
also use scoped blank labels. No OWL equality, SPARQL algebra, general
RDF parsing, or inference inside quoted terms is admitted here.

## Registered comparison

The [case record](case.json) fixes the program, inputs, budgets and
endpoint rules under the [protocol](../../architecture/research/protocol.md).
Each source has one judgment covering all graphs, snapshots and scans.
Only the single logic arm is distinguishable. A technique replaces the
plain layout and the other techniques stay off. The prediction is that
identical graphs repay the comparison and a uniform row fails the
storage condition.

The pilot has twelve independent seeds per stratum and one run per
layout. The grid source is the most expensive nonidentical four-graph
input in the pilot. All layouts spend the same steps there. The first
power of two to settle it also settles every pilot, so the grid has one
point at 524,288 engine steps. The grant limits source units and expanded
occurrences to 4,194,304 each. All three snapshots draw down one step
balance. Preparation outside the engine ledger is included in elapsed
time and instructions. One process has a 512 MiB address space limit and
a 30 second harness timeout. A timeout or invalid run blocks comparison.
There is no price of observation, transfer or continuation.

[The simulation](minimum.py) draws 1,200 samples at each candidate
size and resamples each 400 times. The columns of [its output](minimum.txt)
are sample size, stratum and empirical coverage for work and peak in
layout order after plain. Take the first size with at least 93% coverage
in every column. Elapsed time is an additional guard with no simulation
claim. A constant ratio has coverage one. The first qualifying
size is 96. Independent evaluation seeds start at 10001 and each stratum
advances the start by 1000. Each source has three repetitions of every
layout in shuffled order.

The [report](report.py) uses the repository scorer for each source and
its paired 95% percentile interval with 10,000 draws over sources. It
takes the median over repeats and divides the sum for a candidate by
the sum for plain. Work is retired user instructions less a paired load
that reads the same file and prepares nothing. Elapsed time includes
selection, checked materialization, counting proof bytes, query scans
and assembling the response. It excludes reading the file, writing
stdout and the external oracle. Peak is the high-water mark of live
requested heap bytes above the level just after file input. The
allocation probe covers the same region as the three snapshots.
The host is shared, with CPU 5 selected and the performance governor
enabled. Scheduling and clock variation
can widen elapsed intervals.

Require equal complete verified coverage. Equivalence requires zero extra
fields and **all three** intervals strictly inside 0.97 to 1.03. Extra
fields also rule out a faster verdict. A faster result requires upper
bounds below 0.97 for work and elapsed time and below 1.03 for peak.
Otherwise a lower bound above 1.03 indicates a loss. Retain plain where
the evidence is inconclusive.

The journal preserves costs per run. The charge vector follows
`Charge::ALL` in order from admission through reading, maintenance, search,
evidence, checking, output and stop. The proof counter sums the in-memory
closure, tables, rows, derivation, substitutions and premise indices
once per actual materialization. It excludes the prepared theory and
allocator metadata. Retained bytes include the answer buffer at delivery.
The phase times include repeated queries. The query and translation
columns are subsets of those times. No phase represents maintained
incremental reasoning.

## Limits

The study did not run the cases with one million and ten million
distinct asserted triples. Its registered grant of 524,288 steps comes
from the pilot. The reader [reserves a step for each claim](../../crates/entailkit-entailment/src/program.rs).
That alone would exceed the study grant. The engine and host capacity
under a larger grant remains unmeasured. The
[scale protocol](../../architecture/qualification/benchmarks.md)
reserves those runs for dedicated capacity. No WebAssembly ratio was
measured.

## Release comparison

The release harness uses the pinned builds in the case. It checks two
small W3C questions from the PurRDF
[conformance inventory](https://github.com/Blackcat-Informatics/purrdf/blob/rust-v5.1.3/docs/CONFORMANCE.md).
Set `FIXTURES` to the `entailment` folder of the
[W3C SPARQL suite](https://github.com/w3c/rdf-tests/tree/426c7df4b5d5d292e3ba09dc22e622ea301f230a/sparql/sparql11/entailment)
under the W3C Test Suite License. The harness checks all six file digests,
reads the two graphs and compares with the XML answers. It projects
`rdf01` to the ASK for predicate typing and `rdfs04` to the subjects
of the requested class in the full RDFS closure. These are positive
projections. Neither establishes SPARQL support, negative entailment
or coverage of other fixtures. Chase proof size is unmeasured.

For the separate intersection, use the single-graph chain and diamond
from the first two evaluation seeds of `one` at all three snapshots.
The question is the set of nonreflexive subclass and type triples
between input names. The graph is acyclic, with individuals and classes
chosen so the other RDFS rules add no such pair. The closure of the
six-rule selection is exactly this projection. Each result must match
the independent path enumeration without duplicates.

- Set `DONOR` to the [standalone adapter](qualification/donor.rs)
  compiled with `rustc --edition=2024 -O -D warnings`. Supply
  `purrdf_core` and `purrdf_entail` release rlibs at 5.1.3 without
  extra features and `thin_rust_alloc_probe` at 0.1.1 via `--extern`
  and their dependency directories via `-L dependency=PATH`.
  The PurRDF crates use the MIT, Apache 2.0 or MulanPSL 2.0 license.
  Build only in a separate qualification environment. Intern IRIs in
  the default graph, freeze, run normal RDFS materialization and
  project away axioms, fresh terms and reflexive pairs.
- Set `NMO` to the x86-64 Linux GNU binary from
  [Nemo 0.10.1](https://github.com/knowsys/nemo/releases/tag/v0.10.1)
  under Apache 2.0 or MIT. Map sorted IRIs bijectively to natural
  numbers and run the two positive Datalog rules with default
  optimizations and `-e idb -D DIRECTORY`. Decode both exported CSV
  relations. Measure allocations and peak heap in a separate replay
  with Heaptrack 1.5.0. Each replay directory must contain exactly one
  trace, either `alloc.zst` or `alloc.gz`. Check the replay and all
  exported IDs before accepting any comparison. The translation admits
  no blank nodes, literals, quoted triples or other RDF constructs.
- RDFox is a [missing comparison](../../architecture/research/comparators.md).
  Publication requires prior written approval.

All four layouts match both W3C answers, with 2,719 steps under RDF and
132,450 under RDFS. The [release records](qualification.json) also
hold six raw and six independently checked projections for each system.
They agree on 59, 60 and 49 rows for the diamond and 87, 88 and 23 rows
for the chain. The checks establish the selected facts on these inputs.
They give no equivalence of proof formats or general conformance claim.

| System | Raw | Verified | Translation ns | Check ns | Allocations | Peak bytes | User instructions |
|---|---:|---:|---:|---:|---:|---:|---:|
| EntailKit | 6 | 6 | 8,290 | 81,942 | 4,673 | 112,820 | 5,098,600 |
| PurRDF | 6 | 6 | 74,862 | 78,958 | 161,269 | 396,790 | 90,967,496 |
| Nemo | 6 | 6 | 218,493 | 210,298 | 89,072 | 286,348 | 45,784,416 |

These are descriptive medians. The final column includes process startup
and file input. The check column covers decoding and comparison with the
oracle. Only EntailKit also builds kernel evidence and scans repeatedly.
PurRDF computes full RDFS before projection. For Nemo, translation
includes writing the program outside the counted process. Its heap
figures include startup, and its elapsed time includes the command
wrapper. The Rust probes start after file input. The systems have
different internal obligations and measurement boundaries. No speed
ranking follows.

## Reproduction

From this directory, use the checkout containing this experiment and
the engine sources and tools pinned in the case. The allocation probe
in the measurement binary is the only additional dependency. No shipping
package links this harness. The following commands check the release
caller and reproduce both result tables from the published journal.
Set `PROGRAM` to Cargo's executable path.

```sh
cargo build --release --locked --message-format=json > build.jsonl
PROGRAM=$(jq -r 'select(.executable != null) | .executable' build.jsonl)
python3 -B test_study.py "$PROGRAM"
python3 -B report.py
```

The published `case.json` pins the [collection sources](https://github.com/Blackcat-Informatics/entailkit/tree/3e3a43d9c3f57325ff8f9c7918fce4d8d9df20ac/measurements/plain-entailment)
used for its journals. The present `study.py` and `evaluate.py` run
all loads and measurements from one private copy verified against the
expected build digest. The present `qualify.py` accepts both trace
formats. Their digests differ from the published pins. Replaying the
journal with `report.py` requires no new collection. Running `evaluate.py`
or `certify.py` with these sources requires a new registration.

Use a disposable checkout when registering another study. The commands
below preserve the published artifacts in a separate directory and
stop on a failed step. Set a fresh version, the actual host and build
in [register.py](register.py) and use fresh evaluation seeds. Keep the
qualification seeds in `certify.py` and the case description aligned
with the new study.

```sh
set -eu
mkdir published
mv case.json minimum.txt pilot.jsonl.xz evaluation.jsonl.xz qualification.json published/
python3 -B study.py pilot "$PROGRAM" > pilot.jsonl
python3 -B minimum.py pilot.jsonl > minimum.txt
python3 -B register.py "$PROGRAM" "$DONOR" "$NMO" pilot.jsonl minimum.txt > case.json
python3 -B evaluate.py "$PROGRAM" evaluation.jsonl
xz evaluation.jsonl
python3 -B report.py
python3 -B certify.py "$PROGRAM" "$DONOR" "$NMO" "$FIXTURES" > qualification.json
```
