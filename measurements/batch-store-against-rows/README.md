<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Batch store against rows

This measurement answers one question. Does a store of any-arity column
batches with block-width ids, joined a batch at a time, beat a
row-at-a-time materializing join in work and in bytes for a row?

It is a package outside the workspace. No gate, hook or routine test
builds it. The comparison on this page is fixed before the candidate is
measured, under the rules of
[experimental admission](../../architecture/research/experimental-admission.md).
The outcome is recorded in the
[physical engine](../../architecture/execution/physical-engine.md).

## Operation

The operation is one semi-naive evaluation of a recursive rule set to
its fixpoint over stored relations. It covers the join, the removal of
duplicate rows and of rows already held, the commit, the merging of
tiers and the extraction of one derivation.

Both arms return the same facts with the same fact numbers, and they
keep the same derivation of every fact. Of the derivations that one
commit finds for a new row, the least is kept: by rule order, then by
the position of the literal that reads the newest facts, then by the
rows the body literals hold, in body order. The measurement stops with
an error when the arms disagree.

## Arms

- **Rows** is the baseline. It stands in for the join of the donor
  engine and copies none of its source. A relation is a list of sorted
  runs. A run stores its rows one after another, each id at 64 bits with
  one 64-bit annotation, which is `8(k + 1)` bytes for a row of arity
  `k`. The join takes one frame at a time. It searches the run for that
  frame alone, clones the frame for each row that survives, keeps the
  bindings in the frame and the sources on the heap, and builds a head
  row for each candidate.
- **Batch** is the candidate. It drives the column store and the batch
  join of `entailkit-relations` through the operators the evaluator
  calls.

Both arms use the same commit: a radix sort of the candidates, the same
choice of derivation, a hinted search that drops the rows already held,
and the same tier policy. The donor engine has a weaker commit than
this, so the stand-in favors the baseline.

The `engine` mode runs the evaluator that the checkout ships, through
the facade, on the same theory. It reports the cost of the real
operation and gates nothing.

## Unit of work

A step is one 64-byte line of memory brought in.

- An in-order pass over a region of an array costs the lines it covers.
- A probe costs one step, unless it falls on the line that the same
  reader touched last in that array.
- A radix pass adds the 32 lines of its histogram.
- A comparison sort of a tiny array costs two passes over it.
- Reading or building one node of a pointer structure costs one step.

Counts follow logical sizes and not addresses, so they are equal on
every target. Elapsed time corroborates the counts and is not a unit.

## Inputs

The arity `k` runs from 2 to 6. A relation of arity `k` has `k - 2`
leading label columns that hold one constant each, so the higher
arities measure the cost of carrying columns and not of joining on
them.

```text
path(L.., X, Y) when edge(L.., X, Y)
path(L.., X, Z) when path(L.., X, Y) and edge(L.., Y, Z)
```

Each arity has two inputs. The bulk input is a random directed graph of
512 nodes with out-degree 3 from a fixed seed. The deep input is one
chain of 512 nodes. The ids are a fixed pseudo-random permutation of the
constants, as a rank by content digest is. The question is the `path`
row from the first node to the node farthest from it, so the
certificate is one derivation.

## Ceilings

Row counts and positions are 64-bit in the stored format, and the
stored format is the same on every target. An id is a rank below
`2^32`, which the 32-bit term handle already bounds.

## Measures

- Search steps: the join, the sort, the removal of duplicate rows and of
  held rows, the building of runs and the merges.
- Logging steps: recording the origin of each new fact and extracting
  the derivation of the question.
- The certificate bytes and the checking steps of that derivation.
- The bytes for a row of the relation stores at the fixpoint.
- The median elapsed time of five runs on a native host.
- The same program built for a WebAssembly target. Its steps, bytes and
  results equal the native ones, and the ratio of its elapsed time to
  the native time is recorded.

## Verdict

- **Promote** when, at every arity and on both inputs, the candidate
  takes fewer search and logging steps together and fewer bytes for a
  row, the facts and the derivations are identical, and its median
  native elapsed time is not higher.
- **Keep the baseline** when any of these fails.
- **Refuse** when the reference check fails, when a count is narrower
  than 64 bits or when the stored format differs by target.

A logging regression inside a total win is reported.

## Running it

Run the commands from the repository root.

```sh
cargo run --release --manifest-path measurements/batch-store-against-rows/Cargo.toml -- check
cargo run --release --manifest-path measurements/batch-store-against-rows/Cargo.toml -- arms
cargo run --release --manifest-path measurements/batch-store-against-rows/Cargo.toml -- engine
```

- `check` runs every arm on graphs of 12 nodes at each arity. It
  compares the facts with a search from each node, checks the derivation
  of the question and requires that each corrupted derivation is
  refused.
- `arms` prints one line for each arm on each input: the facts, the
  search steps, the logging steps and their sum, the certificate bytes,
  the checking steps, the bytes and the rows of the stores, and the
  median elapsed time in microseconds.
- `engine` prints one line for the shipped evaluator on each input: the
  steps of the attempt, the steps of checking the proof again, the steps
  and the bytes of the proof, and the elapsed time in microseconds.

`arms` and `engine` take an arity and then `bulk` or `deep` to run one
input. After the input, `arms` takes `rows` or `batch` to run one arm,
so that a counter of the host measures that arm alone.

The WebAssembly arm is the same program built for `wasm32-wasip1`. The
runner `wasi.mjs` starts the module under Node, passes it the arguments
that follow the module and grants it no directory.

```sh
cargo build --release --target wasm32-wasip1 --manifest-path measurements/batch-store-against-rows/Cargo.toml
node measurements/batch-store-against-rows/wasi.mjs measurements/batch-store-against-rows/target/wasm32-wasip1/release/batch-store-against-rows.wasm arms
```

The program reads no file and writes none, so it needs no scratch
location. Cargo writes the build to the `target` directory of the
package unless the host sets another. The `arms` mode needs about
260 MiB of memory and 20 seconds, and about 30 seconds under Node. The
`engine` mode needs about 140 MiB and 2 seconds.
