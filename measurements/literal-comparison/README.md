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
cargo build --release --locked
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
