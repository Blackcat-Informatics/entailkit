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
SHA-256 `28538a96d919655029ef59ccc84ac80418b7169b3b223e18eda8d56c6e7d53c7`,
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

The engine is EntailKit 0.1.2 at `11b57a978c28decf619cb38b3d22d7f2131151ab`.
The host runs Linux 7.3.8 on an AMD Ryzen AI Max+ 395 with 32 logical
CPUs and 98,487,696 KiB of memory. The release build uses
`rustc 1.103.0-nightly (47a8f579a 2026-12-20)` on
`x86_64-unknown-linux-gnu`. The [raw results](results.txt)
SHA-256 `edc4853dda80b6b7b9bba8a7fb4d460aa8ea5d82eacbf70dcfd97df76107c32b`
include the work counts. Resident memory can vary between processes.

**All four comparisons reject the 1.5 times bound.** Every warm run
returns the same checked output as its cold run with zero search steps.
All twelve probes first reach the peak in `Charge::Output`, after the
kernel check. This charge covers both constructing the output and
computing the identity of the certificate. It cannot distinguish their
individual contributions.

The six storage and peak columns give bytes. Rows count three dense
ids per triple and the run's row numbers, without term text. State
includes justifications. The two search peaks differ by 1,944 bytes in
every case.

| Profile | Instances | Output triples | Rows (ids only) | State | Search | Prefix | Cold | Warm | RSS (KiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| RDF | 32 | 98 | 896 | 49,329 | 274,432 | 276,376 | 434,502 | 434,502 | 4,672 |
| RDF | 256 | 546 | 4,326 | 279,456 | 1,400,892 | 1,402,836 | 2,132,649 | 2,132,649 | 5,800 |
| RDF | 2,048 | 4,130 | 33,510 | 2,122,178 | 10,583,196 | 10,585,140 | 15,888,147 | 15,888,147 | 16,464 |
| RDFS | 32 | 425 | 2,629 | 131,252 | 583,508 | 585,452 | 1,385,421 | 1,385,421 | 5,236 |
| RDFS | 256 | 1,719 | 12,537 | 562,046 | 2,075,708 | 2,077,652 | 5,234,475 | 5,234,475 | 7,056 |
| RDFS | 2,048 | 12,248 | 86,240 | 4,032,090 | 13,808,044 | 13,809,988 | 36,350,719 | 36,350,719 | 26,548 |

| Profile | Instances | Cold / rows | Cold / state | Warm / rows | Warm / state | Text (bytes) | Cold / (rows + text) | Warm / (rows + text) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| RDF | 32 | 484.94 | 8.81 | 484.94 | 8.81 | 1,627 | 172.22 | 172.22 |
| RDF | 256 | 492.98 | 7.63 | 492.98 | 7.63 | 5,143 | 225.22 | 225.22 |
| RDF | 2,048 | 474.13 | 7.49 | 474.13 | 7.49 | 34,863 | 232.37 | 232.37 |
| RDFS | 32 | 526.98 | 10.56 | 526.98 | 10.56 | 2,488 | 270.75 | 270.75 |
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
triples. Its process reaches 4,256 KiB resident.

## OWL RL on an enterprise graph

A graph has eight organizations in a binary tree, 64 departments
and four triples per employee. The fixed 148 triples give five domain
or range assertions, eight organization types, seven parent links,
64 department types and 64 links from departments to organizations.
Each employee has a type, a department, an identifier and a label.
Both literal objects are distinct strings. The [generator](src/graph.rs)
uses the same SplitMix selection from seed 42 for department parents
and then for employees' departments. It restarts for each size.

Grant the engine 1 GiB of accounted memory. Limit the process address
space to 6 GiB including the caller's typed input. Keep the other
ceilings open. Use the same comparison, probes and interruption as
for RDF and RDFS. The retained store here is the Datalog materialization
at the evidence boundary. The row store gives strings their own ids
and counts each lexical form once in the separate text measure. Its
only datatype is already an IRI of the schema. On a cold memory stop,
record the phase, request, ceiling, peak held, peak facts, work and
process high water mark. There is no final store, warm start or ratio.

```sh
set -eu
RUSTFLAGS="-Dwarnings" cargo build --release --locked
program=target/release/peaks-of-a-materialization
for n in 1024 1019572 10000000
do
    prlimit --as=6442450944 -- "$program" owl-rl "$n" 1073741824
done
```

The [enterprise measurements](owl.txt) have SHA-256
`6cf0078153b102a5827a89eac9479fcb8698a1333f9be35ca765aeb15e91ba21`.
The engine and measurement use commit
`11b57a978c28decf619cb38b3d22d7f2131151ab` on the same host
and compiler as the RDF study.

| Input triples | Employees | Cold outcome | Peak held (bytes) | Request at stop (bytes) | Process peak (KiB) |
| ---: | ---: | --- | ---: | ---: | ---: |
| 1,024 | 219 | Checked | 42,475,771 | — | 40,924 |
| 1,019,572 | 254,856 | Reading limit | 980,811,671 | 1,091,980,012 | 960,776 |
| 10,000,000 | 2,499,963 | Reading limit | 1,025,434,579 | 1,193,206,739 | 2,526,704 |

Both large cases return incomplete with a continuation, zero search
facts and no triples or certificate. They remain unqualified for
the peak comparison. Both processes exit normally. The process
peak includes input storage outside the engine's grant.

The control closes to 1,421 RDF triples. The cold and warm results
agree and the resumed search takes zero steps. Each peak first occurs
in output at 42,475,771 bytes. That is 3,577.81 times the 11,872
row bytes and 4.79 times the 8,859,200 bytes of retained state. All
four comparisons exceed the factor of 1.5.
