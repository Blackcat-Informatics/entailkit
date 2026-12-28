<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Literal comparison under D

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

The clock covers one `Engine::materialize` call, including checking.
Input generation and inspecting the result fall outside the interval.
The process peak reads Linux `VmHWM` just after that call. It includes
input storage and the executable. The accounted peak covers the engine
grant. A single observation at each point measures scale on the stated
host and gives no speed ranking.

## Results

The engine and the measurement use commit
`743221d012af7b5f7106444497a45fadddf072aa` with the lockfile in this
directory, including `thin-rust-sha2` 0.1.0. The host runs Linux
7.3.8-1-cachyos on an AMD Ryzen AI Max+ 395 with 98,487,696 KiB of
memory. The release compiler is rustc 1.103.0-nightly
(47a8f579a 2026-12-20) for `x86_64-unknown-linux-gnu`.
The [observations](results.tsv)
have SHA-256 `d35639cb92cfde574783840ef50a358f62f118e1c5801410a7f6d8a4c256990a`.

Both families complete at 1,000 and 10,000 literals. Peak facts equal
the number of rows in each checked closure. Every probe one byte below
the peak stops in output and requests the original peak. The table
shows the six runs under the full grant. Search, check and total count
steps. Proof and peak count bytes. RSS is the process peak in KiB.

| Family | Literals | Peak facts | Search | Check | Total | Proof | Peak | RSS | ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| distinct | 1,000 | 7032 | 92807 | 149798 | 440391 | 329336 | 12262871 | 12856 | 60.5 |
| shared | 1,000 | 7032 | 92807 | 149798 | 440391 | 329336 | 12262871 | 12824 | 65.5 |
| distinct | 10,000 | 70032 | 922664 | 1490798 | 4406427 | 3281336 | 129969503 | 96024 | 711.9 |
| shared | 10,000 | 70032 | 922664 | 1490798 | 4406427 | 3281336 | 129969503 | 95212 | 779.1 |
| distinct | 100,000 | 700032 | 9735631 | 14900798 | 44895550 | - | 1013538035 | 867668 | 8566.2 |
| shared | 100,000 | 700032 | 9739471 | 14900798 | 44901310 | - | 1013660915 | 869364 | 7760.0 |

Both 100,000 literal runs reach 700,032 facts and stop in output.
The distinct family requests 1,220,024,527 bytes and the shared family
requests 1,220,147,407 bytes against 1,073,741,824 available. The peak
column counts the highest amount actually held. Neither run delivers
a certificate or checked triples. This size remains unqualified.
