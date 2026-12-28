<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Allocations of an investigation

This measurement answers one question. What do the libraries ask of the
allocator to prepare a small theory and to answer one question on it?

It is a package outside the workspace. No gate, hook or routine test
builds it. The counts it prints are a measurement, and no test asserts
them. Only measurement packages link the counting allocator. The
[measurement protocol](../../architecture/qualification/benchmarks.md)
asks for allocations, retained bytes and peak bytes beside the counts of
work, and this package reads them.

## Operation

The operation is two calls on one theory: `Engine::prepare` and then
`Engine::investigate`. They are the calls a host makes to get an answer.
The first checks a draft and builds the prepared theory. The second
admits a request, searches for evidence and checks what the search
found. Between them they run the compiling of the draft, the search over
stored relations, the building of the evidence and its check, so the
counts cover the whole way from a draft to a checked answer.

The theory states a chain of 16 nodes. Each node has an `edge` to the
next, and two rules make `path` the closure of `edge`.

```text
path(X, Y) when edge(X, Y)
path(X, Z) when path(X, Y) and edge(Y, Z)
```

The question is whether a path leads from the first node to the last.
The rule set reads its own conclusions, so the search runs to a fixpoint,
and the proof is one derivation through every edge.

The program builds the draft, the engine, the request and the
cancellation before it counts, because a host holds them before it
calls. It prints no count and stops with an error in three cases: the
engine refuses the theory, the investigation does not support the
question with a checked proof, or the window counted an allocation that
neither call made.

## Quantities

The program registers `CountingAllocator` of `thin-rust-alloc-probe` as
its global allocator. One `WholeProcessWindow` brackets the two calls,
and each call is one metered leg of that window. The program prints four
quantities for each call and for both together, and it never adds them
into one figure.

- `allocations` is the number of successful calls of `alloc` and
  `realloc`.
- `requested_bytes` is the sum of the sizes those calls asked for. It
  includes memory that was freed again, so it is traffic and not a
  footprint.
- `retained_bytes` is the change in live bytes from the start of the
  region to its end. It is what the result still holds: the prepared
  theory after the first call and the report after the second.
- `peak_working_bytes` is the span from the lowest to the highest level
  of live bytes in the region. Both calls take their inputs by reference
  and free none of them, so the span is the peak above the level at the
  start.

A byte count is a sum of the layout sizes the program asked for. It is
not resident memory.

## Conditions

- The build is the release profile of this package under its lock file,
  so the probe is the version from crates.io that the lock records.
- The process has one thread and does nothing else while the window is
  open, so a window over the whole process counts the two calls alone.
- The run is the first of its process. Nothing is warmed up, so the
  counts include what a first call builds.
- The counts follow the revision of the libraries, the toolchain, the
  target and the profile. The pointer width of the target changes the
  layout sizes. A run under another of these is another measurement.

To judge a change, run the command before the change and after it under
the same conditions, and compare the lines.

## Running it

Run the command from the repository root.

```sh
cargo run --release --locked --manifest-path measurements/allocations-of-an-investigation/Cargo.toml
```

The program prints four lines. The first states the theory, the outcome
of the investigation and the steps of work it reports. The others give
the four quantities for `prepare`, for `investigate` and for both.

The program needs no scratch space. On x86-64 Linux a release run of
the built binary took about 12 ms including process startup. The two
calls together used 73,577 peak working bytes in the allocation window.
Allow for the build and the rest of the process separately.

The program takes no argument, reads no file and writes none. Cargo
fetches `thin-rust-alloc-probe`, `thin-rust-error` and `thin-rust-sha2`
from crates.io. It writes the build to the `target` directory of the
package unless the host sets another.

## Allocations during RDFS materialization

Run this separate diagnostic from the repository root.

```sh
cargo run --locked --release --manifest-path measurements/allocations-of-an-investigation/Cargo.toml --example materialization
```

The input has three triples. An instance belongs to class C, C is a
subclass of D, and D is a subclass of E. The host grants 16 MiB of
counted memory and prepares the graph, the engine and the cancellation
flag outside both windows.

The first window covers a cold materialization through delivery. The
second covers two calls. Stop the first at the step count for reading
and search of the cold run. Require a lower bound at the start of
evidence. Resume the continuation on the same slice and require the
same checked triples, tally, snapshot and closure identity, with all
the earlier steps carried and no repeated search. A failure in either
window stops the program without reporting a comparison.

Each call reports its own steps and the peak bytes of the
[engine account](../../architecture/contracts/envelopes.md) beside the
four allocator counts above. Both the cold window and the combined
window start before the engine owns any storage for that run. Their
working spans measure peaks above the starting level. The resume call
can free storage from the prefix. Its span alone does not measure a
peak above its starting level. Use the combined window for that
comparison. The account includes control space and upper bounds for
maps. Allocation measurements do not set or relax a ceiling.

This small input is independent of the
[store comparisons](../peaks-of-a-materialization/README.md). It gives
no scale estimate or WebAssembly result.

### Native diagnostic

With the engine at `d7e3b02d783e430d21b1edcf63922f83a4191b17` and
`rustc 1.103.0-nightly (47a8f579a 2026-12-20)` on x86-64 Linux, the
built example took about 13 ms including process startup. Allow for
the build and the rest of the process separately.

| Call | Steps | Account peak | Allocations | Requested bytes | Retained bytes | Working span |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Cold | 124,768 | 768,406 | 19,433 | 2,419,467 | 276,720 | 415,866 |
| Prefix | 18,162 | 392,270 | 11,861 | 1,599,886 | 266,353 | 341,650 |
| Resume | 108,455 | 768,406 | 8,216 | 883,142 | 10,367 | 149,537 |
| Prefix and resume | 126,617 | 768,406 | 20,077 | 2,483,028 | 276,720 | 415,890 |

Both complete windows retained the same number of bytes. The combined
window requested 63,561 more bytes and spanned 24 more bytes than the
cold window. Both working spans were below the account peak on this
input. A single input cannot establish that the account bounds every
allocation on every graph.
