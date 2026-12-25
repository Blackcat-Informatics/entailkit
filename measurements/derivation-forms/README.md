<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Derivation forms

This measurement answers one question. Does a derivation whose steps
stand in topological order, where a rule step names its rule, its
substitution and the positions of its premises, check with no index
lookup and no cycle check, in under 0.2 of the steps of the search, and
in no more bytes and checking steps than a proof tree or an unordered
derivation graph of the same conclusion?

It is a package outside the workspace. No gate, hook or routine test
builds it. The comparison on this page is fixed before the forms are
measured against each other, under the rules of
[experimental admission](../../architecture/research/experimental-admission.md).
The outcome is recorded in the
[proof and evidence contract](../../architecture/contracts/proof-and-evidence.md).

## Operation

One attempt of the engine answers one question of a recursive rule set
with a proof. The kernel checks the proof through `Engine::verify`. The
operation is that check, for three forms of the same proof, against the
work of the attempt that found it.

Each form is a value of the shipped derivation type and concludes the
same literal, and the same kernel checks each. The measurement stops
with an error when a form that must pass is refused.

## Forms

- **Ordered** is the candidate: the derivation the attempt returns. Its
  steps stand in topological order. A claim step names a claim of the
  theory by position. A rule step names its rule by position, one ground
  term for each variable and one earlier step for each body literal. A
  step that several later steps use is stated once.
- **Tree** is the first baseline. It is the same derivation unfolded:
  every use of a step has its own copy of that step and of all the steps
  below it. It is written in the step form of the candidate with the
  children before their parent, so the kernel checks it as it stands.
- **Unordered** is the second baseline. It holds the steps of the
  candidate under a fixed pseudo-random permutation, and a premise names
  the new position of its step. The permutation leaves the last step,
  which is the conclusion, in place. The kernel refuses the form as it
  stands unless the permutation happens to be topological, which it is
  on no measured input. Its check is an ordering pass and then the
  kernel pass over the result. The ordering pass is written in this
  package. It walks from the last step, marks each step as untouched,
  open or done, refuses a premise outside the array and a premise that
  leads to an open step, which is a cycle, and writes each step when it
  is done.

The stand-ins favor the baselines. The bytes of the tree leave out its
premise numbers, which a nested tree does not need. The unordered graph
names a premise by position and not by its fact, so it needs no index
from facts to steps. A graph that names a premise by its fact adds one
search of such an index for each premise.

## Unit of work

A step is the unit the engine reports: one term node, one row or one
list entry read or built, or one line of 64 bytes of stored rows read or
written. The kernel reserves one step for each step of a derivation,
one for each value of a substitution, one for each port, one for each
argument of a literal it reconstructs and one for each selected scope.

The ordering pass counts one step for each step it marks, one for each
premise it reads and one for each step it writes. The unfolding counts
one step for each step it writes.

Counts follow logical sizes and not addresses, so they are equal on
every target. Elapsed time corroborates the counts and is not a unit.

## Inputs

There are two families. Their sizes are fixed here.

The closure family has the rules of a transitive closure.

```text
path(X, Y) when edge(X, Y)
path(X, Z) when path(X, Y) and edge(Y, Z)
```

Its deep input is one chain of `n` nodes. Its bulk input is a random
directed graph of `n` nodes with out-degree 3 from a fixed seed. `n` is
64, 128, 256 and 512. The question is the `path` row from the first node
to the node farthest from it. A derivation in this family uses each fact
once.

The doubling family has two rules with one body.

```text
p(Y) when p(X) and r(X) and next(X, Y)
r(Y) when p(X) and r(X) and next(X, Y)
```

Its claims are `p` and `r` of the first constant and `next` along a
chain of `d + 1` constants. The question is `p` of the last constant.
`d` is 4, 8, 12, 16, 20 and 24. Both facts of a level use both facts of
the level below, so the tree doubles at each level and the ordered form
grows by two rule steps. The search derives one fact that the proof does
not use, `r` of the last constant, so this family is the hardest for the
bound on checking.

## Ceilings

A form of more than `2^20` steps is not built. The arm then reports the
steps the form would have, which one pass over the candidate computes,
and a stop. A position in a derivation is 32-bit in the shipped form on
every target.

## Measures

For each input:

- The evaluation steps of the attempt: its steps less the steps of its
  own check. The facade reports search and logging as one total, so the
  figure holds both. A ratio against it is a lower bound of the ratio
  against search alone.
- For each form, the steps and the bytes of the certificate: one byte
  for the kind of a step and four for each number.
- For each form, the checking steps. The unordered form reports its
  ordering steps and its kernel steps apart.
- For each baseline, the steps of building it from the candidate.
- For each form, the searches of a structure and the marks that the
  check makes. The searches are the scope lookups of the kernel, one for
  each claim step that is in range and asserted, and for the unordered
  form also the searches of the ordering pass, which makes none. The
  kernel looks a scope up in the set of selected scopes, and the program
  counts those claim steps. The marks are those of the ordering pass: one
  that opens a step and one that ends it. The kernel makes none. The
  record cites the lines of the kernel.
- The median elapsed time of five checks of each form on a native host,
  and that time divided by the steps of the form.
- The same program built for a WebAssembly target. Its steps, bytes and
  results equal the native ones, and the ratio of its elapsed time to
  the native time is recorded.

## Verdict

- **Promote** when, on every input, the check of the ordered form
  searches no structure whose size grows with the theory, the facts or
  the derivation and makes no cycle check, its checking steps are under
  0.2 of the evaluation steps, and its bytes and its checking steps are
  not above those of a baseline that was built.
- **Keep the baseline** when any of these fails. The engine ships the
  ordered form. It then stays as shipped and is recorded as not
  promoted, and the record names the clause and the inputs.
- **Refuse** when the reference check fails or when a count differs by
  target.

A ratio at or above 0.2 against the evaluation steps disproves the
bound. A ratio under 0.2 shows the bound against search and logging
together. It does not show it against search alone, and a promotion
states the bound in that form.

The reference check passes when every form of every tiny instance
concludes the question, the steps of the tree equal the count that the
recurrence of its family gives, a derivation whose step names itself or
a later step is refused in every form, and every corrupted certificate
is refused in every form: one cut short, for every rule step one with a
wrong binding and one whose premise names a later step, for every claim
step one that names another claim, and for every rule step of the
doubling family one with its premises `p` and `r` swapped and one that
names the other rule. For the last step, the later step is the position
after the array.

## Run

Run the commands from the repository root. The native target:

```sh
cargo build --locked --release --manifest-path measurements/derivation-forms/Cargo.toml
measurements/derivation-forms/target/release/derivation-forms check
measurements/derivation-forms/target/release/derivation-forms forms > native.txt
```

The WebAssembly target, which the runner `wasi.mjs` starts under Node:

```sh
cargo build --locked --release --target wasm32-wasip1 --manifest-path measurements/derivation-forms/Cargo.toml
node measurements/derivation-forms/wasi.mjs measurements/derivation-forms/target/wasm32-wasip1/release/derivation-forms.wasm check
node measurements/derivation-forms/wasi.mjs measurements/derivation-forms/target/wasm32-wasip1/release/derivation-forms.wasm forms > wasm.txt
```

- `check` runs the reference check and prints the corrupted certificates
  refused, by form and by fault.
- `forms` runs the reference check, prints one line for each input and
  form, one line for each clause of the rule for promotion with the
  inputs it fails on, and the verdict. The program sees one target, so
  the verdict stands only when the counts of the two targets are equal.

The last two columns, `nanos` and `nanos_per_step`, hold elapsed time.
The 13 columns before them are equal on both targets:

```sh
cut -d ' ' -f 1-13 native.txt > native-counts.txt
cut -d ' ' -f 1-13 wasm.txt > wasm-counts.txt
cmp native-counts.txt wasm-counts.txt
```

The program reads no file and writes none. One run of each command on an
x86-64 Linux host took:

| Command | Elapsed time | Peak memory |
|---|---|---|
| `check`, native | 0.1 s | 15 MiB |
| `forms`, native | 1.8 s | 89 MiB |
| `check`, Node | 0.2 s | 87 MiB |
| `forms`, Node | 3.2 s | 130 MiB |
