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
checked interpretation holds its assertion, the kind of its value and
its representative, its two types and one equality. That is six rows per
term. All the doubles have one kind, whose two memberships and the 32
declarations add 34 rows. The equality count includes the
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
`a94f008b7f1be3211c4893e48453dc71808dd556` with the lockfile in this
directory, including `thin-rust-sha2` 0.1.0. The host runs Linux
7.3.8-1-cachyos on an AMD Ryzen AI Max+ 395 with 98,487,696 KiB of
memory. The release compiler is rustc 1.103.0-nightly
(47a8f579a 2026-12-20) for `x86_64-unknown-linux-gnu`.
The [observations](results.tsv)
have SHA-256 `373b16cc388023f4b47783e693068973d86c14cd34cb279707a9c0ae7014d526`.

Both families complete at every size. Peak facts equal
the number of rows in each checked closure. Every probe one byte below
the peak stops in checking and requests the original peak. The table
shows the six runs under the full grant. Search, check and total count
steps. Proof and peak count bytes. RSS is the process peak in KiB.

| Family | Literals | Peak facts | Search | Check | Total | Proof | Peak | RSS | ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| distinct | 1,000 | 6034 | 85787 | 145835 | 478329 | 329408 | 8382969 | 11556 | 44.5 |
| shared | 1,000 | 6034 | 85787 | 145835 | 478329 | 329408 | 8382969 | 11444 | 41.8 |
| distinct | 10,000 | 60034 | 850781 | 1450835 | 5022873 | 3281408 | 82301001 | 74772 | 584.8 |
| shared | 10,000 | 60034 | 850781 | 1450835 | 5022873 | 3281408 | 82301001 | 76388 | 585.8 |
| distinct | 100,000 | 600034 | 9002328 | 14500835 | 52836290 | 32801408 | 809983537 | 733420 | 8915.0 |
| shared | 100,000 | 600034 | 9006168 | 14500835 | 52842050 | 32801408 | 810106417 | 735124 | 10635.6 |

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
`dab15d275d64c049d73d38c98fc44b41f9a09a5a0af21cd40926b25628fc2a30`.
The engine and measurement use commit
`a94f008b7f1be3211c4893e48453dc71808dd556` on the same host
and compiler as the D study. The table gives the stored rows of a
checked result and the highest number of facts held during any run.

| Family | Literals | Outcome | Rows | Peak facts | Total steps | Peak accounted bytes |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| Distinct | 1,000 | Closure | 7,292 | 7,292 | 3,213,822 | 12,566,311 |
| One clash | 1,000 | Checked refusal | 7,303 | 7,303 | 3,232,466 | 12,572,234 |
| Shared | 1,000 | Join limit | — | 1,005,102 | 36,369,826 | 327,918,508 |
| Distinct | 10,000 | Closure | 71,028 | 71,028 | 32,350,706 | 110,073,171 |
| One clash | 10,000 | Checked refusal | 71,039 | 71,039 | 32,426,796 | 110,079,116 |
| Shared | 10,000 | Join limit | — | 80,098 | 7,438,351 | 80,911,316 |
| Distinct | 100,000 | Join limit | — | 704,655 | 67,279,510 | 793,254,486 |
| One clash | 100,000 | Join limit | — | 704,661 | 67,579,791 | 799,672,171 |
| Shared | 100,000 | Join limit | — | 700,046 | 60,932,481 | 673,473,148 |

With or without one clash, ten times as many distinct values take
9.7 times as many rows and 10.1 or 10.0 times as many steps. The kinds of
the values and the bits of the digits are stated once for the graph, so
they grow more slowly than the literals. The single clash adds eleven
rows at both sizes. These ratios cover only the two sizes with checked
results.

Grouping different spellings by value avoids comparing all pairs during
reading. The subsequent equality rules can still produce a square
table of `owl:sameAs` facts within a class. Every shared case
stops during search at the join ceiling of 67,108,864. The run with
10,000 spellings exhausts that grant earlier in the derivation.
No shared case delivers a checked result. At 100,000 literals all
three families exhaust the join grant in search, with at most
799,672,171 bytes held.
