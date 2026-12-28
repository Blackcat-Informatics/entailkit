<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Literal comparison under D and OWL RL

## D

Run one graph per Linux process. Every triple has subject `urn:s`,
predicate `urn:p` and a different 28-byte spelling of an `xsd:double`.
The two families have the same number of terms and the same input size.

- **Distinct** uses the exactly representable integers from zero up to
  the size of the graph minus one.
- **Shared** adds less than `10⁻¹⁷` to one. Each decimal spelling rounds
  to the same double because the increment is smaller than half the gap
  to the next representable double.

The host grants one GiB of accounted memory and the request uses the same ceiling. [The other ceilings](src/main.rs)
are fixed across the six cases. A stopped operation reports the phase
and reason and delivers no checked triples or certificate. A completed run must deliver
the original terms and 32 datatype declarations. For each term the
checked interpretation holds its assertion, its two memberships and
its representative, plus the conclusions of those three premises.
That is seven rows per term plus 32. The equality count includes the
representative's edge to itself.

Use the cold peak of each complete run to identify the phase that
first requests it. Pass the measured peak as the third argument. The
program lowers the ceiling by one byte in both the host grant and the
regime and verifies that the memory stop requests the original
peak. The output charge covers both constructing the output and computing
the certificate identity. It cannot distinguish the two. A stop leaves
the case unqualified and does not license a larger grant. These runs
measure the D profile separately from the RDF and RDFS peaks.

From this directory, build and run the measurement.

```sh
set -eu
RUSTFLAGS="-Dwarnings" cargo build --release --locked
program=target/release/literal-comparison
for n in 1000 10000 100000
do
    for shape in distinct shared
    do
        line=$("$program" "$shape" "$n")
        printf '%s\n' "$line"
        if [ "$(printf '%s\n' "$line" | cut -f4)" = complete ]
        then
            peak=$(printf '%s\n' "$line" | cut -f14)
            "$program" "$shape" "$n" "$peak"
        fi
    done
done
```

The tab-separated columns give family, literals, memory ceiling, outcome,
stored rows, steps for reading, search, evidence, checking and output,
total steps, peak facts, closure proof bytes, peak accounted bytes,
peak resident KiB and elapsed nanoseconds. A dash means no checked output. Proof bytes use
`Closure::bytes` and exclude the prepared theory.

Reading reserves both index moves and both reads of each spelling at
every merge level. A single scan chooses the least term of each value.
The two families have the same reading charge at each size.

The clock covers one `Engine::materialize` call, including checking.
Input generation and inspecting the result fall outside the interval.
The process peak reads Linux `VmHWM` just after that call. It includes
input storage and the executable. The accounted peak covers the engine
grant. A single observation at each point measures scale on the stated
host and gives no speed ranking.

## Results

The engine and the measurement use commit
`91acd793003930e25650f5bdba2c6ad341f7c9a6` with the lockfile in this
directory, including `thin-rust-sha2` 0.1.0. The host runs Linux
7.3.8-1-cachyos on an AMD Ryzen AI Max+ 395 with 98,487,696 KiB of
memory. The release compiler is rustc 1.103.0-nightly
(47a8f579a 2026-12-20) for `x86_64-unknown-linux-gnu`.
The [observations](results.tsv)
have SHA-256 `4d4a6b47183303543b1d58c340966c7239a47a798b34a5aeb354b18a0d880875`.

Both families complete at 1,000 and 10,000 literals. Peak facts equal
the number of rows in each checked closure. Every probe one byte below
the peak stops in output and requests the original peak. The table
shows the six runs under the full grant. Search, check and total count
steps. Proof and peak count bytes. RSS is the process peak in KiB.

| Family | Literals | Peak facts | Search | Check | Total | Proof | Peak | RSS | ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| distinct | 1,000 | 7032 | 92807 | 149798 | 506391 | 329336 | 12262871 | 13076 | 41.1 |
| shared | 1,000 | 7032 | 92807 | 149798 | 506391 | 329336 | 12262871 | 13160 | 37.8 |
| distinct | 10,000 | 70032 | 922664 | 1490798 | 5306427 | 3281336 | 129969503 | 95552 | 614.4 |
| shared | 10,000 | 70032 | 922664 | 1490798 | 5306427 | 3281336 | 129969503 | 95356 | 704.9 |
| distinct | 100,000 | 700032 | 9735631 | 14900798 | 55695550 | - | 1013538035 | 867120 | 9012.3 |
| shared | 100,000 | 700032 | 9739471 | 14900798 | 55701310 | - | 1013660915 | 866576 | 7613.2 |

Both 100,000 literal runs reach 700,032 facts and stop in output.
The distinct family requests 1,220,024,527 bytes and the shared family
requests 1,220,147,407 bytes against 1,073,741,824 available. The peak
column counts the highest amount actually held. Neither run delivers
a certificate or checked triples. This size remains unqualified.

## OWL RL

Use the same spellings, ledger ceilings, columns and timing method for
`OwlRl`. The distinct and shared families have the same input as D.
For the clash, give only the first two distinct objects the predicate
`urn:functional` and add one declaration of that property as
`owl:FunctionalProperty`. Require `eq-diff1`, a matched difference,
a certificate and no RDF output. Each invocation has a separate
6 GiB process address space limit, including the input graph.

```sh
set -eu
RUSTFLAGS="-Dwarnings" cargo build --release --locked
program=target/release/literal-comparison
for n in 1000 10000 100000
do
    for shape in owl-distinct owl-clash owl-shared
    do
        prlimit --as=6442450944 -- "$program" "$shape" "$n"
    done
done
```

The [OWL RL observations](owl.tsv) have SHA-256
`246d541ab563fabf3ac8ffb055567ac479f25ec0653051e713d4cda3b90d1f14`.
The engine and measurement use commit
`f41906ff6773c62d164aef065092f70152ac3cfe` on the same host
and compiler as the D study. The table gives the stored rows of a
checked result and the highest number of facts held during any run.

| Family | Literals | Outcome | Rows | Peak facts | Total steps | Peak accounted bytes |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| Distinct | 1,000 | Closure | 47,100 | 47,100 | 4,763,310 | 93,994,972 |
| One clash | 1,000 | Checked refusal | 47,111 | 47,111 | 4,820,433 | 93,745,675 |
| Shared | 1,000 | Join limit | — | 1,006,100 | 35,373,226 | 360,427,556 |
| Distinct | 10,000 | Closure | 510,100 | 510,100 | 49,806,537 | 917,051,460 |
| One clash | 10,000 | Checked refusal | 510,111 | 510,111 | 50,320,202 | 914,967,177 |
| Shared | 10,000 | Join limit | — | 90,096 | 10,275,240 | 590,766,829 |
| Distinct | 100,000 | Reading memory limit | — | 0 | 25,132,151 | 1,015,085,802 |
| One clash | 100,000 | Reading memory limit | — | 0 | 25,132,158 | 1,015,087,138 |
| Shared | 100,000 | Reading memory limit | — | 0 | 25,302,339 | 993,453,365 |

Ten times as many distinct values take 10.8 times as many rows and
10.5 times as many steps without a clash, and 10.8 times as many rows
and 10.4 times as many steps with one clash. The extra rows include four more bit positions per term
for distinguishing values. The single clash adds eleven rows at both
sizes. These ratios cover only the two sizes with checked results.

Grouping different spellings by value avoids comparing all pairs during
reading. The subsequent equality rules can still produce a square
table of `owl:sameAs` facts within a class. Both smaller shared cases
stop during search at the join ceiling of 67,108,864. The run with
10,000 spellings exhausts that grant earlier in the derivation.
No shared case delivers a checked result. At 100,000 literals the
three families exhaust the memory grant before search.
