<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Provenance columns

This measurement answers one question. Does keeping two integers for
each fact, the position of a rule and a least proof height, cost at most
1.3 times the work of an evaluation that keeps no provenance, while every
explanation built from them on request is valid and of least height, also
after a withdrawal?

It is a package outside the workspace. No gate, hook or routine test
builds it. The method and the rule on this page are fixed before the
candidate is measured, under the rules of
[experimental admission](../../architecture/research/experimental-admission.md).
The outcome is stated in the
[proof and evidence contract](../../architecture/contracts/proof-and-evidence.md#provenance-columns).

## Operation

The operation is one evaluation of a rule set to its fixpoint under two
selected scopes, the explanation of a fact, one withdrawal, and the
explanation of a fact after it. An explanation is the form the engine
ships: a derivation in order, the identity of what each step uses, and
the levels that exclude a lower derivation.

The package evaluates with the operators of `entailkit-relations` that
the engine calls: sorted runs of ids, the batch join, and the sort and
the run of candidates. It follows the engine in its strata, in the runs
each literal reads and in the order of its rules. The kernel of
`entailkit-kernel` checks every explanation, and each is compared with
the one that `Engine::explain` returns for the same theory, question and
scopes: the claims, the rules, the substitutions and the rows of every
level are the same.

## Withdrawal

A withdrawal is a scope that leaves the selection. Its claims stop being
premises, and every fact that rested only on them goes. Each input puts
the claims to withdraw in the scope `audit` and every other claim in the
scope `survey`. The evaluation selects both, and the withdrawal selects
`survey` alone. After it, each arm also evaluates from nothing under
`survey`. That rebuild must hold the same rows, and its steps are the
control for a withdrawal that is no cheaper than a rebuild.

## Arms

- **None** keeps no provenance and builds no explanation. A withdrawal
  evaluates again each stratum whose stated rows change and each stratum
  that reads such a stratum.
- **Every** records every way a rule body holds: the rule, the value of
  each variable and the number of each premise. After the fixpoint one
  pass finds the fact each record concludes, and one pass over the
  records by height gives each fact its least height. A withdrawal
  repeats the pass by height from the claims that remain, removes each
  fact it does not reach and removes each record that uses such a fact.
- **Columns** is the first form of the candidate. Each fact has the
  position of a rule and a height, packed in 64 bits. A claim has height
  zero. In a stratum whose rules read none of its own relations, a row
  takes the least height of its candidates. In a recursive stratum the
  commits go by height: a candidate above the least height waits in a
  queue. A withdrawal evaluates strata again as `none` does.
- **Flat** is the second form of the candidate. It evaluates all
  relations as one stratum, as `Engine::explain` does, so the number of
  the commit that adds a fact is its least height and no candidate waits.
  A withdrawal evaluates everything again.
- **Round** is the simplest wrong implementation, and it runs only in the
  reference check. It keeps the rule and the number of the commit in the
  shipped order of strata.

Both forms of the candidate read the height of a premise only where it
can matter. A relation keeps the least and the greatest height of its
rows. A literal is not read when its rows have one height, or when none
is above a height that the application is known to reach.

An explanation from the two integers binds the head of the kept rule to
the fact, joins its body over the rows and takes, of the ways whose
highest premise is one lower, the one that the tie rule of the engine
takes. An explanation of `every` takes the same way from the records of
the fact. Both read the levels from the heights.

## Unit of work

A step is the unit the engine reports: one term node, one row or one list
entry read or built, or one line of 64 bytes of stored rows read or
written. The operators spend in that unit. Reading the theory is no part
of a phase.

- **Search** steps find the facts. They include the further commits of
  the candidate.
- **Logging** steps exist only to keep or build provenance: the records
  and the passes of `every`, the heights the candidate reads and passes
  on, and every step of an explanation.
- **Beside** steps are counted apart. The engine already uses the one
  64-bit annotation of a row for the number of the fact. The package does
  the same and holds the two integers in an array by that number. The
  search and logging steps are those of an evaluation that holds the pair
  in the annotation itself. The beside steps are the further lines of the
  array. The rule reads the lower figure, which favors the candidate.

Counts follow logical sizes and not addresses, so they are equal on every
target. Elapsed time corroborates the counts and is not a unit.

## Inputs

There are two families, each at 128 and 512 nodes. The closure family has
the rules of a transitive closure.

```text
path(X, Y) when edge(X, Y)
path(X, Z) when path(X, Y) and edge(Y, Z)
```

- **Deep** is one chain `v0` to `v(n - 1)`. The claim `edge(v0, v1)` is
  in `audit`. The question is `path(v0, v(n - 1))` before the withdrawal
  and `path(v1, v(n - 1))` after it.
- **Bulk** is a random directed graph with out-degree 3 from the fixed
  seed of the program. The edges that leave `v0` are in `audit`. The
  question is the path of greatest height from `v0` before the withdrawal
  and from `v1` after it, and of several the one to the node of least
  number.

The layered family has a second recursive stratum, which the first feeds
with facts of every height.

```text
t(X, Y) when edge(X, Y)
t(X, Z) when t(X, Y) and edge(Y, Z)
q(X, Y) when t(X, Y)
q(X, Z) when q(X, Y) and s(Y, Z)
```

- **Layered** is one chain of `edge` claims and the claims `s(v1, vj)`
  for every `j` from 3 to `n - 1`, all in `audit`. The question is
  `q(v0, v(n - 1))`. Its least height is 3 before the withdrawal and `n`
  after it.

The tiny instances of the reference check are:

- **Counterexample**: the layered input at 4, 5, 6 and 7 nodes.
- **Shortcut**: the closure rules on a chain of four nodes with
  `edge(v0, v3)` in `audit`.
- **Cycle**: `r(X) when p(X)` and `p(X) when r(X)`, with `p(v0)` in
  `audit` and `p(v1)` in `survey`. After the withdrawal `p(v0)` and
  `r(v0)` rest only on each other and go.
- **Closure**: the closure rules on every directed graph of three nodes,
  self loops included.
- **Layered**: the layered rules on every such graph, with no `s` claim
  and with each one.

In the last two each claim in turn is alone in `audit`. Every atom over
the constants of a tiny instance is a question before and after the
withdrawal.

## Reference

The reference heights of a tiny instance come from a search that tries
every assignment of constants to variables in rounds over all rules. The
round in which a fact first appears is its least height. Those of a large
input come from a semi-naive evaluation over maps of rows. Neither shares
code with the arms.

The reference check passes when, on every tiny instance before and after
its withdrawal:

- every arm holds exactly the facts of the reference
- every fact of `every`, `columns` and `flat` has the reference height,
  and its explanation is accepted by the kernel at that height and is the
  one of `Engine::explain`
- an atom that does not hold has no explanation
- `round` agrees on every closure instance and fails on each
  counterexample
- the kernel refuses every damaged explanation of `columns`: one cut
  short, one with another rule, constant, premise or claim in one step,
  one with a row taken from a level, and one that names a withdrawn
  claim.

On a large input every arm must hold the facts of the reference and every
stored height must be that of the reference, before and after the
withdrawal.

## Measures

For each input and arm the program reports the steps of the evaluation,
the first explanation, the withdrawal, the second explanation and the
rebuild, the commits, the bytes of the runs, the bytes kept for
provenance, the greatest bytes of the candidates that wait, the bytes of
each explanation and the steps of the kernel. The bytes of an explanation
are one for the kind of a step and for a sign, four for each number and
32 for each identity. Peak memory is the peak resident size of a process
that runs one arm alone, beside a process that only prepares the input.
Elapsed time is the median of five runs. The program also reports the
steps of the shipped operations by charge.

## Verdict

The representation is **kept** when one form of the candidate, `columns`
or `flat`, meets all three clauses on every input:

- the kernel accepts each of its explanations at the reference height,
  before and after the withdrawal
- its evaluation takes at most 1.3 times the steps of that of `none`
- its withdrawal takes at most 1.3 times the steps of that of `none`.

Otherwise it is **refused**. A failure of the reference check, or a count
that differs by target, refuses it too. The figures of `every` and of the
shipped engine decide nothing. The engine explains on request whatever
the verdict is.

The prediction is that both forms meet the bound on the closure family,
where the shipped order already commits by height, and that `columns`
fails it for the evaluation of the layered family, where the facts of
every height arrive at once and the commits by height take them apart.

## Run

Run the commands from the repository root.

```sh
cargo build --locked --release --manifest-path measurements/provenance-columns/Cargo.toml
measurements/provenance-columns/target/release/provenance-columns check
measurements/provenance-columns/target/release/provenance-columns arms > native.txt
measurements/provenance-columns/target/release/provenance-columns memory bulk-512 columns
```

`arms` takes an input name to run one input. `memory` takes an input and
an arm, or `load` for the process that only prepares, and reads the peak
from `/proc/self/status`. The runner `wasi.mjs` starts the WebAssembly
build under Node with the arguments that follow the module and no
directory, so `memory` does not run there.

```sh
cargo build --locked --release --target wasm32-wasip1 --manifest-path measurements/provenance-columns/Cargo.toml
node measurements/provenance-columns/wasi.mjs measurements/provenance-columns/target/wasm32-wasip1/release/provenance-columns.wasm arms > wasm.txt
```

Lines that begin with `time` hold elapsed time. Every other line is equal
on both targets.
