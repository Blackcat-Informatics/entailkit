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
  search and logging steps stand for an evaluation that holds the pair in
  the annotation itself, and the beside steps are the further lines of
  the array. The rule reads the lower figure. A stored run gives an
  annotation the bytes its value needs, and every arm is charged for
  those of the number of the fact.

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

## Result

The verdict is **refused**. Every explanation of both forms is accepted
at the reference height, before and after the withdrawal, and is the one
of `Engine::explain`. Both forms fail both clauses on work on the layered
family, at both sizes.

The prediction covers two results, and both occur: both forms meet the
bound on the closure family, and `columns` fails it for the evaluation of
the layered family. It does not foresee that `flat` fails there too, or
that the withdrawal of both forms fails on the layered family, by greater
factors than the evaluation.

The table gives steps. A ratio is against `none` on the same input.
The figures and the records predate the step reservations of a join, so
`arms` now prints other counts. The [current counts](../join-reservations/README.md#fixed-examples)
are in the reports of the study of those reservations.

| Input | Arm | Search | Logging | Evaluation ratio | Withdrawal | Withdrawal ratio | Rebuild |
|---|---|---:|---:|---:|---:|---:|---:|
| deep 128 | none | 68,017 | 0 | 1.00 | 67,315 | 1.00 | 67,188 |
| | every | 68,017 | 110,817 | 2.63 | 62,862 | 0.93 | 175,932 |
| | columns | 68,017 | 0 | 1.00 | 67,315 | 1.00 | 67,188 |
| | flat | 68,021 | 0 | 1.00 | 67,319 | 1.00 | 67,192 |
| deep 512 | none | 2,607,919 | 0 | 1.00 | 2,601,346 | 1.00 | 2,600,835 |
| | every | 2,607,919 | 2,642,392 | 2.01 | 1,029,225 | 0.40 | 5,241,473 |
| | columns | 2,607,919 | 0 | 1.00 | 2,601,346 | 1.00 | 2,600,835 |
| | flat | 2,607,923 | 0 | 1.00 | 2,601,350 | 1.00 | 2,600,839 |
| bulk 128 | none | 173,624 | 0 | 1.00 | 171,400 | 1.00 | 171,016 |
| | every | 173,624 | 446,993 | 3.57 | 335,879 | 1.96 | 611,012 |
| | columns | 173,624 | 0 | 1.00 | 171,400 | 1.00 | 171,016 |
| | flat | 173,628 | 0 | 1.00 | 171,404 | 1.00 | 171,020 |
| bulk 512 | none | 3,744,440 | 0 | 1.00 | 3,737,015 | 1.00 | 3,735,479 |
| | every | 3,744,440 | 9,545,284 | 3.55 | 5,206,714 | 1.39 | 13,262,097 |
| | columns | 3,744,440 | 0 | 1.00 | 3,737,015 | 1.00 | 3,735,479 |
| | flat | 3,744,444 | 0 | 1.00 | 3,737,019 | 1.00 | 3,735,483 |
| layered 128 | none | 88,377 | 0 | 1.00 | 13,093 | 1.00 | 80,858 |
| | every | 88,377 | 159,471 | 2.80 | 108,542 | 8.29 | 238,726 |
| | columns | 120,496 | 2,032 | **1.39** | 44,723 | **3.42** | 112,488 |
| | flat | 121,616 | 0 | **1.38** | 111,826 | **8.54** | 111,574 |
| layered 512 | none | 2,944,923 | 0 | 1.00 | 223,305 | 1.00 | 2,830,204 |
| | every | 2,944,923 | 3,414,435 | 2.16 | 1,762,863 | 7.89 | 6,231,499 |
| | columns | 4,409,041 | 32,704 | **1.51** | 1,653,182 | **7.40** | 4,260,081 |
| | flat | 4,412,500 | 0 | **1.50** | 4,231,854 | **18.95** | 4,230,834 |

- **Closure family.** The shipped order adds each fact at its least
  height already, so the pair costs no search and no logging step. The
  array beside the rows adds between 0.6 and 1.6 percent.
- **Layered family.** `none` takes the facts of the first stratum into
  the second in one commit. The candidate adds them one height at a time,
  and each commit merges sorted runs. `columns` keeps the strata and takes
  125 more commits than `none` at 128 nodes and 509 more at 512. `flat`
  takes four commits fewer than `none` at both sizes, because it ends
  one stratum where `none` ends four, and it still adds the second
  relation one height at a time. The heights themselves cost
  `columns` little: 32,704 logging steps of 4,441,745 at 512 nodes.
- **Withdrawal.** On the closure family every stratum with a rule
  changes, so a withdrawal costs an arm that evaluates again as much as
  its rebuild. On the layered family `none` evaluates only the second
  stratum again, in one commit, for 8 to 16 percent of its rebuild.
  `columns` evaluates the same stratum by height, and `flat` cannot leave
  the first stratum as it is.
- **Full recording** takes 2.0 to 3.6 times the steps of `none`. Its
  withdrawal is the cheapest on the deep inputs, where each derived fact
  has one record.

Bytes are those of the state before the withdrawal. The peak is the
resident size of the process in kilobytes, and the load is that of the
process that only prepares the input. Times are in milliseconds.

| Input | Arm | Runs | Provenance | Waiting | Peak | Load | Evaluation | Withdrawal | Rebuild |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| deep 512 | none | 984,850 | 0 | 0 | 6,044 | 4,340 | 107.2 | 106.1 | 107.7 |
| | every | 984,850 | 5,232,644 | 0 | 20,012 | 4,340 | 149.8 | 8.2 | 139.6 |
| | columns | 984,850 | 1,050,616 | 0 | 7,184 | 4,340 | 103.1 | 110.0 | 117.0 |
| | flat | 984,850 | 1,050,616 | 0 | 7,544 | 4,340 | 110.7 | 109.3 | 108.6 |
| bulk 512 | none | 1,853,944 | 0 | 0 | 22,616 | 5,384 | 114.1 | 102.8 | 112.0 |
| | every | 1,853,944 | 25,608,716 | 0 | 78,848 | 5,384 | 258.1 | 77.0 | 297.5 |
| | columns | 1,853,944 | 1,978,408 | 0 | 30,276 | 5,384 | 135.1 | 121.5 | 125.4 |
| | flat | 1,853,944 | 1,978,408 | 0 | 28,468 | 5,384 | 114.1 | 114.3 | 124.3 |
| layered 512 | none | 1,838,616 | 0 | 0 | 12,328 | 5,112 | 119.5 | 2.4 | 117.3 |
| | every | 1,838,616 | 9,439,116 | 0 | 34,168 | 5,112 | 142.3 | 24.0 | 143.8 |
| | columns | 1,969,688 | 2,101,216 | 2,606,100 | 13,640 | 5,112 | 183.1 | 86.7 | 164.1 |
| | flat | 1,969,688 | 2,101,216 | 0 | 9,956 | 5,112 | 158.4 | 146.7 | 156.3 |

At 128 nodes the peaks lie within 5 MB of the load and do not tell the
arms with few bytes apart.

The three arms that explain return one certificate, so its bytes and its
checking steps are equal for them. The last two columns are the steps
that find and write it: from the pair, and by the shipped engine, which
charges them to evidence.

| Input | When | Height | Steps | Bytes of steps | Bytes of identities and levels | Checking | From the pair | By the engine |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| deep 128 | before | 127 | 254 | 3,802 | 75,782 | 141,725 | 65,961 | 174,993 |
| | after | 126 | 252 | 3,772 | 74,681 | 139,538 | 65,443 | 172,880 |
| deep 512 | before | 511 | 1,022 | 15,322 | 1,089,926 | 2,238,173 | 1,007,395 | 4,261,007 |
| | after | 510 | 1,020 | 15,292 | 1,085,753 | 2,229,458 | 1,006,476 | 4,249,994 |
| bulk 128 | before | 8 | 16 | 232 | 126,827 | 513,206 | 66,989 | 403,623 |
| | after | 8 | 16 | 232 | 125,595 | 505,138 | 66,410 | 398,954 |
| bulk 512 | before | 11 | 22 | 322 | 1,974,722 | 8,111,849 | 1,027,828 | 7,382,591 |
| | after | 9 | 18 | 262 | 1,884,456 | 7,740,153 | 991,704 | 7,269,998 |
| layered 128 | before | 3 | 5 | 69 | 3,227 | 4,162 | 19,285 | 15,179 |
| | after | 128 | 255 | 3,819 | 141,968 | 223,535 | 99,026 | 309,542 |
| layered 512 | before | 3 | 5 | 69 | 12,443 | 16,450 | 300,042 | 67,235 |
| | after | 512 | 1,023 | 15,339 | 2,141,072 | 3,548,399 | 1,546,044 | 7,366,931 |

The checking steps depend on the certificate and not on the arm. On the
bulk inputs they exceed the evaluation of `none`.

The reference check covers 29,958 tiny instances. The kernel accepts
3,061,701 explanations of `every`, `columns` and `flat` at the reference
height and refuses each of the
damaged ones. `round` fails on every counterexample and agrees on every
closure instance. The WebAssembly build gives the same counts.

The output of `check`, `arms` and `memory` is in `results.txt`
(`033a21b309ca51b5181ebbbba2f253fdc717e9cb655dc06a27e82d22611bd24e`), with
the figures at 128 nodes that the second table leaves out. The `engine`
lines are from a run of `arms` of their own. All come from an AMD Ryzen
AI Max+ 395 that ran other work, with
`rustc 1.103.0-nightly (47a8f579a 2026-12-20)`. `arms` took 49 seconds
and `check` 92 seconds.

## Differences from the production caller

- The engine keeps one derivation for each fact while it evaluates: a
  rule, a substitution and the premises, with the digests of the row. No
  arm does. Its search takes 1.5 to 2.6 times the steps of `none`, which
  is more than the evaluation of either form of the candidate on every
  input. The rule compares with an evaluation without provenance and not
  with the engine.
- `Engine::resume` maintains the held facts through a withdrawal by the
  derivation each keeps. The arms other than `every` evaluate strata
  again. Its maintenance and search take 118,977 steps on layered 128 and
  2,061,415 on layered 512, which is 9.09 and 9.23 times the withdrawal of
  `none`. That is more than the withdrawal of `columns` on both and less
  than that of `flat` on layered 512. On the closure family the ratio is
  0.52 to 1.37.
- The engine compares the candidates of a row and keeps the least, by the
  order of the rules, then by the place of the literal that reads the
  newest facts, then by the rows the body reads. `none` and `every` take
  the first candidate. The candidate forms take, of those with the
  least height, the first by the order of the rules. The comparison is
  part of the engine's search and of no arm's.
- `Engine::explain` evaluates only the relations the question depends on,
  which here are all, and stops at the height of the question. The arms
  evaluate to the fixpoint. That is why the engine takes fewer steps for
  the explanation of height 3.
- `Engine::explain` applies a rule once for each body literal in each
  commit. It leaves out an application whose literal has no newest row,
  as the arms do, and pays one step to see that. The explanation of
  height 512 on layered 512, after the withdrawal, takes 7,366,931 steps.
  An evaluation of `flat` under `survey`, which is the rebuild in the
  table, and its explanation from the pair take 5,776,878 together.
- The engine charges for reading rules and claims, and reserves each step
  under a ceiling. The package counts the first in no phase and has no
  ceiling.
- The engine evaluates literals of both signs. Every literal here is
  positive.
- The steps of an explanation and the tables of a level may stand in
  another order than the engine gives them.

## What it does not show

- **A caller that asks often.** On these inputs one evaluation by
  height costs less than one shipped explanation, except where the height
  is 3. The rule bounds the work of every evaluation and does not weigh
  how many facts are explained.
- **Another way to keep least heights.** Both forms commit by height. A
  form that adds a fact at once and lowers its height later, with each
  fact that rests on it, is not measured.
- **The pair in the annotation as a stored form.** The operators number
  the rows of a run in order, so the pair lies in an array. The bytes of
  a run with the pair in it are not measured. The refusal rests on the
  withdrawal, where no width of an annotation closes a factor above 3.
- **Other changes.** A scope that joins, a claim removed from a prepared
  theory, and a withdrawal of a claim that shares its scope with claims
  that stay are not measured.
- **How often the layered shape occurs.** The two families show that a
  stratum with facts of many heights exists, and nothing about the data
  that people hold.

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
