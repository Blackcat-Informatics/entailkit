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
- **Delivery.** Replay the complete run under a ledger that keeps the
  most bytes held since a mark. Set a mark before the output is
  constructed and another before the certificate is named. Require the
  steps and the closure identity of the public run. The replay omits the
  engine's private containers, whose bytes `containers` gives as the
  difference between the two peaks. The public run keeps one charge for
  both parts.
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
SHA-256 `9492a27d7acc1219fca20512f8c735ee5e7766e474e115aed29371a97142f2b3`,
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

The engine is EntailKit 0.2.0 at `feee10c3d0947ff42beffb66daebcb16342328b5`.
The host runs Linux 7.3.8 on an AMD Ryzen AI Max+ 395 with 32 logical
CPUs and 98,487,696 KiB of memory. The release build uses
`rustc 1.103.0-nightly (47a8f579a 2026-12-20)` on
`x86_64-unknown-linux-gnu`. The [raw results](results.txt)
SHA-256 `bbb9d9640844a4bd58df7448eb4d496d792e31017c104a39867e58918e1ca93c`
include the work counts. Resident memory can vary between processes.

**All four comparisons reject the 1.5 times bound.** Every warm run
returns the same checked output as its cold run with zero search steps.
RDF at 32 instances first reaches the peak in `Charge::Evidence`. The
other ten probes first reach it in `Charge::Output`, after the kernel
check, while the output is constructed.

The six storage and peak columns give bytes. Rows count three dense
ids per triple and the run's row numbers, without term text. State
includes justifications.

| Profile | Instances | Output triples | Rows (ids only) | State | Search | Prefix | Cold | Warm | RSS (KiB) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| RDF | 32 | 98 | 896 | 49,661 | 317,255 | 318,624 | 331,554 | 331,554 | 5,416 |
| RDF | 256 | 546 | 4,326 | 279,788 | 1,410,236 | 1,412,316 | 1,509,489 | 1,509,489 | 6,736 |
| RDF | 2,048 | 4,130 | 33,510 | 2,122,510 | 10,592,540 | 10,594,620 | 11,480,731 | 11,480,731 | 15,784 |
| RDFS | 32 | 425 | 2,629 | 131,736 | 604,646 | 606,726 | 663,379 | 663,379 | 5,964 |
| RDFS | 256 | 1,719 | 12,537 | 562,530 | 2,096,846 | 2,098,926 | 2,452,641 | 2,452,641 | 7,748 |
| RDFS | 2,048 | 12,248 | 86,240 | 4,032,574 | 13,829,182 | 13,831,262 | 16,892,701 | 16,892,701 | 23,856 |

| Profile | Instances | Cold / rows | Cold / state | Warm / rows | Warm / state | Text (bytes) | Cold / (rows + text) | Warm / (rows + text) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| RDF | 32 | 370.04 | 6.68 | 370.04 | 6.68 | 1,627 | 131.41 | 131.41 |
| RDF | 256 | 348.93 | 5.40 | 348.93 | 5.40 | 5,143 | 159.41 | 159.41 |
| RDF | 2,048 | 342.61 | 5.41 | 342.61 | 5.41 | 34,863 | 167.91 | 167.91 |
| RDFS | 32 | 252.33 | 5.04 | 252.33 | 5.04 | 2,488 | 129.64 | 129.64 |
| RDFS | 256 | 195.63 | 4.36 | 195.63 | 4.36 | 6,004 | 132.28 | 132.28 |
| RDFS | 2,048 | 195.88 | 4.19 | 195.88 | 4.19 | 35,724 | 138.51 | 138.51 |

The table below gives the two parts of delivery in bytes. Each has the
bytes live when it begins, the most it adds to them at one time and the
bytes live when it ends. Naming the certificate adds under 3% to
what it begins with, and constructing the output adds 13% to 26%. In
every case the highest total of construction exceeds that of naming.

| Profile | Instances | Construct: entry | Added | Exit | Name: entry | Added | Exit |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| RDF | 32 | 277,710 | 37,184 | 294,430 | 294,430 | 3,424 | 294,430 |
| RDF | 256 | 1,247,793 | 259,616 | 1,379,201 | 1,379,201 | 17,760 | 1,379,201 |
| RDF | 2,048 | 9,440,923 | 2,037,728 | 10,489,835 | 10,489,835 | 132,448 | 10,489,835 |
| RDFS | 32 | 546,939 | 114,360 | 613,259 | 613,259 | 13,984 | 613,259 |
| RDFS | 256 | 2,002,761 | 447,800 | 2,265,689 | 2,265,689 | 55,392 | 2,265,689 |
| RDFS | 2,048 | 13,361,253 | 3,529,368 | 15,459,189 | 15,459,189 | 392,320 | 15,459,189 |

The ratio to the chase state falls between the two smaller sizes for
both profiles. At the largest size it is level for RDF and falls again
for RDFS. The ratio to rows alone falls for RDF, and for RDFS it falls and
is then level. Including term text gives a rising ratio in both profiles.
Three sizes do not establish a growth law. The result changes no layout or
ceiling.

For each profile and size, one byte less than the complete peak stops
the run. With a grant of 65,536 bytes, the largest RDFS graph is unqualified. The cold run stops during
reading when it requests 67,296 bytes. It returns a continuation and no
triples. Its process reaches 4,544 KiB resident.

## OWL RL on an enterprise graph

A graph has eight organizations in a binary tree, 64 departments
and four triples per employee. The fixed 148 triples give five domain
or range assertions, eight organization types, seven parent links,
64 department types and 64 links from departments to organizations.
Each employee has a type, a department, an identifier and a label.
Both literal objects are distinct strings. The [generator](src/graph.rs)
uses the same SplitMix selection from seed 42 for department parents
and then for employees' departments. It restarts for each size.

Grant the engine 1 GiB of accounted memory, and limit the process address
space to 6 GiB including the caller's typed input. Repeat 1,019,572 triples
under 16 GiB with an address space of 14 GiB. That grant asks for a
checked closure at or under 16,850 bytes per input triple. Keep the other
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
for n in 1024 16384 1019572 10000000
do
    prlimit --as=6442450944 -- "$program" owl-rl "$n" 1073741824
done
prlimit --as=15032385536 -- "$program" owl-rl 1019572 17179869184
```

The [enterprise measurements](owl.txt) have SHA-256
`4c6fb8d1412c309687da26772e0660f95db81f5814af61e6ab7c25d89665d8f3`.
The engine and measurement use commit
`a94f008b7f1be3211c4893e48453dc71808dd556` on the same host
and compiler as the RDF study.

| Input triples | Employees | Grant (GiB) | Cold outcome | Peak held (bytes) | Request at stop (bytes) | Process peak (KiB) |
| ---: | ---: | ---: | --- | ---: | ---: | ---: |
| 1,024 | 219 | 1 | Checked | 8,945,805 | — | 14,488 |
| 16,384 | 4,059 | 1 | Checked | 134,573,817 | — | 156,364 |
| 1,019,572 | 254,856 | 1 | Reading limit | 981,140,719 | 1,096,796,978 | 963,348 |
| 10,000,000 | 2,499,963 | 1 | Reading limit | 1,025,434,579 | 1,193,206,739 | 2,526,728 |
| 1,019,572 | 254,856 | 16 | Checked | 8,448,842,178 | — | 8,791,400 |

Both large cases under 1 GiB return incomplete with a continuation, zero
search facts and no triples or certificate. They remain unqualified for
the peak comparison. Every process exits normally. The process
peak includes input storage outside the engine's grant.

In each checked case the cold and warm results agree and the resumed
search takes zero steps. Each peak first occurs in checking, and the cold
and warm peaks are equal.

| Input triples | RDF triples | Peak facts | Peak per input triple (bytes) | Row store (bytes) | Peak over rows | Retained state (bytes) | Peak over state |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,024 | 1,421 | 6,244 | 8,736 | 11,872 | 753.52 | 1,831,988 | 4.88 |
| 16,384 | 20,621 | 106,820 | 8,214 | 149,331 | 901.18 | 31,491,270 | 4.27 |
| 1,019,572 | 1,274,606 | 6,636,886 | 8,287 | 16,135,822 | 523.61 | 1,997,120,996 | 4.23 |

All comparisons exceed the factor of 1.5. The largest case is within its
bound of 16,850 bytes per input triple. Its cold run takes 276 seconds in
one observation. Constructing its output begins at 6,500,790,826 bytes and
adds 707,144,957. Naming the certificate begins at 6,769,228,226 and
adds 53,096,320.
