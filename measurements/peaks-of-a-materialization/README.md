<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Peaks of a materialization

Does a materialization hold at most 1.5 times the bytes of its final
store at any one time? Decide separately for a cold run and a warm run,
each against two stores. At each size and profile accept a comparison
exactly when twice the peak is at most three times the store. Compare
integers before rounding. One larger peak refutes that bound for that
start and store on this family. A memory stop leaves the case unqualified,
with the requested amount and ceiling and no ratios. Neither outcome
changes the [ceiling](../../architecture/contracts/envelopes.md).

## Cases and measures

Use the RDF and RDFS profiles with 32, 256 and 2,048 instances. Each
graph has eight classes in a binary tree with seven subclass edges,
four properties with a domain and a range each, and one type and one
outgoing edge per instance. Choose the domains, ranges, types, properties
and targets by the 64-bit SplitMix generator from seed 42, restarting
for each graph. Use only IRIs as input. Grant 67,108,864 bytes to the
engine and request the same amount in the regime. Leave other ceilings
open except for the step limit that prepares the warm run. Repeat the
largest RDFS case under 65,536 bytes to exercise a refusal.

- **Cold.** Read the peak memory of a checked `Engine::materialize`
  from an empty state through delivery.
- **Warm.** Repeat up to the cold reading and search step total. Require
  a step stop in evidence with the same facts and no output. Resume on
  the same graph slice with the full grant. Read the peak of
  `Engine::resume_materialization`, including what it takes over.
  Require the same checked triples, counts, snapshot and closure identity.
- **Search.** Measure separately through the first evidence reservation.
  Read and compile the program, release its draft, certify termination,
  check the certificate and chase under a fresh ledger with the same
  step limit. Match the stop, steps and facts to the public run.
  The replay exposes the store size, which the public continuation
  keeps private. Its peak (`search`) includes setup and omits the
  engine's private containers. The interrupted public run (`prefix`)
  counts those containers too. Both peaks help locate the cost of
  search. Only the peaks of the complete cold and warm public runs
  enter the 1.5 times comparison.
- **Rows.** Give each distinct output term a dense id in order of first
  appearance, shared across positions. Keep IRIs and the blank nodes
  created by the rules distinct. Sort the three columns of ids
  into one run. Use `Run::memory()`, including its row numbers and
  excluding the dictionary and the temporary records.
- **With justifications.** Use `State::memory()` at the evidence boundary.
  This is the retained chase store, including internal facts, indexes
  and trigger state. It excludes the program, prepared theory and
  certificate. The two stores differ in more than just proof bytes.

Both store sizes exclude the inline Rust value that owns the storage.
All ledger peaks include the 4,096 bytes of control space. The Linux
resident high water mark covers a whole process for one profile, size
and ceiling, including the graph, both starts, replay and diagnostic runs.
Keep it separate from the ledger and the decision. This is a native
measurement of the [account](../../architecture/contracts/envelopes.md).
It measures neither allocator calls nor a WebAssembly ratio.

## Locating the peak

For each complete run, repeat the operation with a memory ceiling one
byte below its peak. For the warm probe, first make another continuation
under the original grant. Require a memory stop that names the exact peak
as the amount requested. Its charge identifies the first phase that
reaches the peak. The ledger reports simultaneous bytes in aggregate.
It does not break them down by component.

As an additional comparison, add the UTF-8 bytes of each distinct IRI
and blank node label once to the row store. This includes the term text
and excludes dictionary structure. The engine's term charge would also
include the theory. This ratio and the diagnostic runs do not enter the
four decisions above.

## Reproduction

Run from this directory on Linux. Each invocation runs one case.
The two ratios for each start use rows first and the chase state second.
The work fields give the steps of reading, search, evidence, checking
and output, followed by the proof bytes. The warm counts exclude steps
carried from the interrupted run. The field `cold_ns` measures the first
materialization call through return in nanoseconds. It excludes building
the input, the warm run and the probes. The resident peak covers the
whole process.

```sh
set -eu
cargo build --release --locked
for profile in rdf rdfs
do
    for size in 32 256 2048
    do
        target/release/peaks-of-a-materialization "$profile" "$size" 67108864
    done
done
target/release/peaks-of-a-materialization rdfs 2048 65536
```

To reproduce the [boundary runs](boundaries.txt)
SHA-256 `754a9fed2a0132a9cbb82dd9a5f2ef6ebab2700089de871ca5a13fb1c6d144c0`,
read the six cold peaks from the full results. Each equals the warm
peak for the same graph. The smaller grant stops the cold run before
it can prepare a warm start.

```sh
set -eu
while read -r name size input cap fields
do
    case "$name" in
        Rdf) profile=rdf ;;
        Rdfs) profile=rdfs ;;
        *) exit 1 ;;
    esac
    test "$cap" = cap=67108864 || continue
    peak=${fields#* cold=}
    peak=${peak%% *}
    for grant in "$((peak - 1))" "$peak" "$((peak + 1))"
    do
        target/release/peaks-of-a-materialization "$profile" "${size#n=}" "$grant"
    done
done < results.txt
```

## Native results

The engine is EntailKit 0.1.2 at `ddf47640c9fe94f7684dc970164d9d559fd52d5f`.
The host runs Linux 7.3.8 on an AMD Ryzen AI Max+ 395 with 32 logical
CPUs and 98,487,696 KiB of memory. The release build uses
`rustc 1.103.0-nightly (47a8f579a 2026-12-20)` on
`x86_64-unknown-linux-gnu`. The [raw results](results.txt)
SHA-256 `18a4e5dc8a5f0c0eb45dad3512a86e0df34660b9abe4069160b15b82c2c1e33b`
include the work counts. Resident memory can vary between processes.

**All four comparisons reject the 1.5 times bound.** Every warm run
returns the same checked output as its cold run with zero search steps.
All twelve probes first reach the peak in `Charge::Output`, after the
kernel check. This charge covers both constructing the output and
computing the identity of the certificate. It cannot distinguish their
individual contributions.

The six storage and peak columns give bytes. Rows count three dense
ids per triple and the run's row numbers, without term text. State
includes justifications. The two search peaks differ by 1,904 bytes in
every case.

| Profile | Instances | Output triples | Rows (ids only) | State | Search | Prefix | Cold | Warm | RSS (KiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| RDF | 32 | 98 | 896 | 49,329 | 274,432 | 276,336 | 434,462 | 434,462 | 4,560 |
| RDF | 256 | 546 | 4,326 | 279,456 | 1,400,892 | 1,402,796 | 2,132,609 | 2,132,609 | 5,948 |
| RDF | 2,048 | 4,130 | 33,510 | 2,122,178 | 10,583,196 | 10,585,100 | 15,888,107 | 15,888,107 | 14,500 |
| RDFS | 32 | 425 | 2,629 | 131,252 | 583,508 | 585,412 | 1,385,381 | 1,385,381 | 5,148 |
| RDFS | 256 | 1,719 | 12,537 | 562,046 | 2,075,708 | 2,077,612 | 5,234,435 | 5,234,435 | 6,968 |
| RDFS | 2,048 | 12,248 | 86,240 | 4,032,090 | 13,808,044 | 13,809,948 | 36,350,679 | 36,350,679 | 26,368 |

| Profile | Instances | Cold / rows | Cold / state | Warm / rows | Warm / state | Text (bytes) | Cold / (rows + text) | Warm / (rows + text) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| RDF | 32 | 484.89 | 8.81 | 484.89 | 8.81 | 1,627 | 172.20 | 172.20 |
| RDF | 256 | 492.97 | 7.63 | 492.97 | 7.63 | 5,143 | 225.22 | 225.22 |
| RDF | 2,048 | 474.13 | 7.49 | 474.13 | 7.49 | 34,863 | 232.37 | 232.37 |
| RDFS | 32 | 526.96 | 10.56 | 526.96 | 10.56 | 2,488 | 270.74 | 270.74 |
| RDFS | 256 | 417.52 | 9.31 | 417.52 | 9.31 | 6,004 | 282.32 | 282.32 |
| RDFS | 2,048 | 421.51 | 9.02 | 421.51 | 9.02 | 35,724 | 298.04 | 298.04 |

The ratio to the chase state falls for both profiles, most sharply
between the two smaller sizes. The ratio to rows alone rises then falls
for RDF and falls then rises for RDFS. Including term text gives a rising
ratio in both profiles. Three sizes do not establish a growth law.
The result changes no layout or ceiling.

For each profile and size, one byte less than the complete peak stops
delivery. With a grant of 65,536 bytes,
the largest RDFS graph is unqualified. The cold run stops during
reading when it requests 67,296 bytes. It returns a continuation and no
triples. Its process reaches 4,416 KiB resident.
