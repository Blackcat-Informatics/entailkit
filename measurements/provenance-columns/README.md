<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Provenance columns

This measurement answers one question. Does keeping two integers for
each fact, the position of a rule and a minimal proof height, cost at
most 1.3 times the work of an evaluation that keeps no provenance, while
every derivation built from them on request is valid and of minimal
height, also after a withdrawal?

It is a package outside the workspace. No gate, hook or routine test
builds it. The comparison on this page is fixed before the candidate is
measured, under the rules of
[experimental admission](../../architecture/research/experimental-admission.md).
The outcome is recorded in the
[proof and evidence contract](../../architecture/contracts/proof-and-evidence.md).

## Operation

The operation is one evaluation of a rule set to its fixpoint under two
selected scopes, the explanation of fixed facts, one withdrawal, and the
explanation of fixed facts after it. An explanation is a derivation in
the shipped ordered form. A claim step names a claim by its position in
the theory. A rule step names its rule by its position in the theory,
one value for each rule variable and one earlier step for each body
literal.

The package evaluates with the operators of `entailkit-relations` that
the shipped evaluator calls: sorted runs of ids, the batch join, and the
sort and run of candidates. It follows the shipped evaluator in its
strata, in the runs each literal reads and in the order of its rules,
and it reads the theory through the public interface of `entailkit-ir`.
The kernel of `entailkit-kernel` checks every explanation, with the
explained fact declared as a query of the theory. The measurement stops
with an error when two arms hold different facts or when the kernel
refuses an explanation of `every`. An explanation of `columns` that the
kernel refuses is reported, and the verdict rule then refuses.

## Withdrawal

A withdrawal is the one change the engine maintains today: a scope
leaves the selection, its asserted claims stop being premises, and every
fact that rested only on them goes. `Engine::resume` maintains this
change when a request selects other scopes. Each input puts the claims
to withdraw alone in the scope `audit` and every other claim in the
scope `survey`. The evaluation selects both scopes, and the withdrawal
selects `survey` alone.

The experiment therefore does not show:

- the removal of a claim from a prepared theory, which never changes;
- the withdrawal of a derived fact, or of a claim that shares its scope
  with claims that stay;
- a scope that joins, after which heights can fall;
- maintenance inside a stratum, because `columns` recomputes every
  stratum that a withdrawal changes;
- a state kept across processes or stored;
- the cost of a withdrawal on inputs other than those below.

## Arms

- **None** is the first baseline. It keeps no provenance. The
  annotation of every row is zero, and it builds no explanation. A
  withdrawal recomputes each stratum whose stated rows change and each
  stratum that reads such a stratum, directly or through another, and
  keeps the runs of every other stratum.
- **Every** is the second baseline. It records every derivation the
  evaluation finds: for each way a rule body holds, the rule, its
  substitution and the fact numbers of its premises. It annotates each
  row with its fact number. After the fixpoint, one pass over the
  records with a queue by height gives each fact its minimal height, and
  an explanation follows for each fact its least record of that height.
  A withdrawal takes the stated mark from each row whose last claim in
  force goes, repeats that pass from the stated rows that remain,
  removes every fact the pass does not reach and rebuilds the runs
  without them.
- **Columns** is the candidate. The annotation of each row holds the
  position of a rule and a height, packed as `height × 2^b + rule`,
  where `b` is the number of bits the greatest rule position needs. A
  stated row has height zero and the annotation zero. A candidate's
  height is one above the greatest height among the rows its body read,
  which the join hands over with each solution. In a stratum whose rules
  read none of its own relations, each new row keeps the least height of
  its candidates and, among the candidates of that height, the rule that
  the shipped order puts first. In a recursive stratum the commits go by
  height: a candidate above the least height among the new and waiting
  candidates waits in a queue by height, and each commit adds the rows
  of the least height that the relation does not hold. The stratum ends
  when no candidate waits and the last commit added no row. The pair is
  stored through `Sorted::run`, which takes the annotation of each new
  row from the candidate it keeps. A withdrawal recomputes as `none`
  does.
- **Round** is the simplest wrong implementation, and it runs only in
  the reference check. It commits in the order of the shipped evaluator
  and keeps for each new row the rule of the candidate that order keeps
  and the number of the commit of its stratum that adds the row, the
  seed being commit zero. A withdrawal recomputes as `none` does.

An explanation by `columns` of a fact with rule `r` and height `h` binds
the head of rule `r` to the fact, joins the body over the runs, keeps
the ways whose rows all have heights below `h` and takes the least of
them by the rows of the body in body order. Each premise is explained in
the same way, once for each fact, and a stated premise is the first
claim in force that states its row. The steps stand in the order in
which a depth-first walk finishes them, so every premise comes before
its use. `round` explains in the same way, with its commit number in
place of the height.

All arms share one evaluator, written once in the package. They differ
in what they keep and, for `columns`, in the order of the commits inside
a recursive stratum. The records of `every` are flat arrays of 32-bit
numbers, which take fewer bytes than the entries of the shipped
evaluator, so the stand-in favors the baseline in bytes.

The `engine` mode runs the shipped evaluator through the facade on the
same theory and facts. `Engine::investigate` asks for the fact explained
before the withdrawal, and `Engine::resume` continues that attempt under
the request that selects `survey` alone. Where the fact explained after
the withdrawal is another, `Engine::investigate` asks for it under that
request. The mode reports the cost of the present logging path and gates
nothing.

## Unit of work

A step is the unit the engine reports: one term node, one row or one
list entry read or built, or one line of 64 bytes of stored rows read or
written. The operators of `entailkit-relations` spend in that unit. The
package adds:

- one step for each number a record of `every` writes or reads;
- the reads of the premise annotations of a candidate through the probe
  of the join, one step for each line brought in;
- one step to write a waiting candidate and one to read it;
- one step for each record and each fact the height pass of `every`
  visits;
- for an explanation, the steps of the joins and searches it calls and
  one step for each step it writes.

The kernel reserves one step for each step of a derivation, one for each
value of a substitution, one for each port, one for each argument of a
literal it reconstructs and one for each selected scope.

Logging steps are the steps that exist only to keep or build
provenance: the records and the height pass of `every`, and the premise
reads, the queue and the explanations of `columns`. Every other step is
a search step, including the commits that `columns` adds.

Counts follow logical sizes and not addresses, so they are equal on
every target. Elapsed time corroborates the counts and is not a unit.

## Inputs

There are two families. Their sizes are fixed here.

The closure family has the rules of a transitive closure.

```text
path(X, Y) when edge(X, Y)
path(X, Z) when path(X, Y) and edge(Y, Z)
```

Its deep input is one chain `v0` to `v(n - 1)`. Its bulk input is a
random directed graph of `n` nodes with out-degree 3 from the fixed seed
of the program. `n` is 128 and 512.

- Deep: the claim `edge(v0, v1)` is in `audit`. Before the withdrawal
  the arms explain `path(v0, v(n - 1))`. After it they explain
  `path(v1, v(n - 1))`, and the explanation of `path(v0, v(n - 1))` is
  refused as absent.
- Bulk: the claims of the edges that leave `v0` are in `audit`. Before
  the withdrawal the arms explain `path(v0, u)`, where `u` is the node
  of greatest reference height from `v0`. After it they explain
  `path(v1, w)`, where `w` is the node of greatest reference height from
  `v1` after the withdrawal, and the explanation of `path(v0, u)` is
  refused as absent. Among nodes of equal height the first in the order
  of the generator is taken.

The layered family has two strata, the first of which feeds the second
facts of every height.

```text
t(X, Y) when edge(X, Y)
t(X, Z) when t(X, Y) and edge(Y, Z)
q(X, Y) when t(X, Y)
q(X, Z) when q(X, Y) and s(Y, Z)
```

Its input is one chain of `edge` claims from `v0` to `v(n - 1)` and the
claims `s(v1, vj)` for every `j` from 3 to `n - 1`, all in `audit`. `n`
is 128 and 512. The arms explain `q(v0, v(n - 1))` before and after the
withdrawal. Its minimal height is 3 before, by the last rule, and `n`
after, by the third. The shipped order first finds it by the third rule
at height `n`.

The tiny instances of the reference check:

- **Counterexample**: the layered rules on the chain `a`, `b`, `c`, `d`
  with `s(b, d)`, which is the layered input at `n = 4`, and the same
  input at `n` from 5 to 7.
- **Closure**: the closure rules on every directed graph of three nodes,
  self loops included, which is 512 graphs.
- **Layered**: the layered rules on every set of `edge` pairs of three
  nodes, each with every `s` of at most one pair, which is 5,120
  instances.
- **Shortcut**: the closure rules on the chain `a`, `b`, `c`, `d` in
  `survey`, with `edge(a, d)` in `audit`. `path(a, d)` has height 1 by
  the first rule before the withdrawal and height 3 by the second after
  it.
- **Cycle**: `r(X) when p(X)` and `p(X) when r(X)`, with `p(a)` in
  `audit` and `p(b)` in `survey`. After the withdrawal `p(a)` and `r(a)`
  rest only on each other and go.

In the closure and layered instances each claim in turn is alone in
`audit`, so each instance has one withdrawal for each claim. The other
tiny instances place the claims as stated. Every atom of every relation
over the constants of a tiny instance is declared as a query, and every
fact is explained before and after its withdrawal.

The reference height of a tiny instance comes from a search that tries
every assignment: in rounds over the whole rule set, each rule with
every constant for each variable, from the claims in force. The round in
which a fact first appears is its minimal height. The reference height
of a large input comes from a semi-naive evaluation of the whole rule
set as one stratum over maps of rows, which shares no code with the
arms. There, too, the round in which a fact first appears is its
minimal height.

## Ceilings

A rule position is below `2^32`, as in the shipped step form. A height
is at most the number of facts, and a height of `2^32` or more stops the
evaluation with an error. The packed annotation is 64-bit, which holds
any such pair. Row counts and positions are 64-bit, and the stored
format is the same on every target. The search that tries every
assignment runs only on instances of at most seven constants.

## Measures

For each input and arm:

- The facts before and after the withdrawal.
- The search steps and the logging steps of each of four phases: the
  evaluation, the explanations before the withdrawal, the withdrawal and
  the explanations after it.
- The commits of each stratum.
- The bytes for a fact at the fixpoint: the bytes of the runs and of the
  records the arm keeps outside them, over the number of facts, and the
  bytes of the annotation column alone.
- For `columns`, the greatest bytes of the waiting candidates during the
  evaluation, at four bytes for each id and eight for each annotation.
- For each explanation, its steps, its height and the reference height,
  its certificate bytes at one byte for the kind of a step and four for
  each number, and the checking steps of the kernel.
- For the `engine` mode, the steps of the attempt, the steps of checking
  the proof again, and the steps, the height and the bytes of the proof,
  before and after the withdrawal.
- The median elapsed time of five runs on a native host.
- The same program built for a WebAssembly target. Its steps, bytes and
  results equal the native ones, and the ratio of its elapsed time to
  the native time is recorded.

## Verdict

- **Promote** when, on every input, all five clauses hold:
  - every explanation of `columns` is accepted by the kernel and its
    height equals the reference height, before and after the withdrawal;
  - the search and logging steps of `columns` for the evaluation are at
    most 1.3 times the search steps of `none` for the evaluation;
  - the steps of `columns` for the withdrawal are at most 1.3 times the
    steps of `none` for the withdrawal;
  - the steps of `columns` for the four phases together are not above
    those of `every` for the four phases together;
  - the bytes for a fact of `columns` are not above those of `every`.

  The program compares ten times the steps of `columns` with thirteen
  times those of `none`, in 64-bit integers.
- **Keep the baseline** when a clause on steps or bytes fails. The
  engine ships the present logging path. It then stays as shipped, and
  the record names the clause and the inputs.
- **Refuse** when the reference check fails, when an explanation of
  `columns` on a large input is refused or is not of the reference
  height, when a count is narrower than 64 bits, or when a count differs
  by target.

A ratio above 1.3 against the steps of `none` disproves the bound. The
bound covers the work of keeping the columns. The work of building an
explanation from them is charged in the comparison with `every`, which
pays for its explanations while it evaluates.

The reference check passes when, on every tiny instance, before and
after its withdrawal:

- `none`, `every` and `columns` hold exactly the facts of the search
  that tries every assignment;
- every fact of `every` and of `columns` has an explanation that the
  kernel accepts, of the reference height, and the stored height of
  `columns` is that height;
- the explanation of a fact the model does not hold is refused as
  absent, which includes both facts of the cycle after its withdrawal;
- `round` agrees with the reference on every closure instance, and on
  the counterexample its explanation of `q(a, d)` is refused, cannot be
  built, or has a height other than 3;
- every corrupted certificate is refused: one cut short; for every rule
  step one that names each other rule, one with another constant for a
  variable and one whose premise names its own or a later step; for
  every claim step one that names a claim of other content, when the
  theory has one; and each explanation built before the withdrawal that
  names a claim of `audit`, checked under the scopes after it. For the
  last step, the later step is the position after the array.

## Run

Run the commands from the repository root. The native target:

```sh
cargo build --locked --release --manifest-path measurements/provenance-columns/Cargo.toml
measurements/provenance-columns/target/release/provenance-columns check
measurements/provenance-columns/target/release/provenance-columns arms > native.txt
measurements/provenance-columns/target/release/provenance-columns engine
```

The WebAssembly target, which the runner `wasi.mjs` starts under Node
with the arguments that follow the module and no directory:

```sh
cargo build --locked --release --target wasm32-wasip1 --manifest-path measurements/provenance-columns/Cargo.toml
node measurements/provenance-columns/wasi.mjs measurements/provenance-columns/target/wasm32-wasip1/release/provenance-columns.wasm check
node measurements/provenance-columns/wasi.mjs measurements/provenance-columns/target/wasm32-wasip1/release/provenance-columns.wasm arms > wasm.txt
```

- `check` runs the reference check and prints, by family and by fault,
  the explanations checked and the corrupted certificates refused.
- `arms` runs the reference check, prints one line for each input and
  arm, one line for each clause of the rule for promotion with the
  inputs it fails on, and the verdict. The program sees one target, so
  the verdict stands only when the counts of the two targets are equal.
- `engine` prints one line for the shipped evaluator on each input.

`arms` and `engine` take an input name to run one input. After the
input, `arms` takes an arm name to run one arm, so that a counter of the
host measures that arm alone.

Lines that begin with `time` hold elapsed time. Every other line is
equal on both targets:

```sh
grep -v '^time' native.txt > native-counts.txt
grep -v '^time' wasm.txt > wasm-counts.txt
cmp native-counts.txt wasm-counts.txt
```

The program reads no file and writes none, so it needs no scratch
location. Cargo writes the build to the `target` directory of the
package unless the host sets another. The record states the elapsed
time and the peak memory of one run of each command.
