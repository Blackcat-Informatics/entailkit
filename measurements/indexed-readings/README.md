<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Indexed readings

This study answers one question. Can the evaluation of signed rules that
serves one shared evidence scope also serve several readings that are
kept apart, so that a disagreement between two readings is never
reported as a contradiction inside one?

It is a package outside the workspace. No gate, hook or routine test
builds it. It is registered under the
[protocol](../../architecture/research/protocol.md) by the case record
[case-indexed-readings.json](../../architecture/research/case-indexed-readings.json).

## Index

A **reading** is one context of judgment. Its **index** has four
coordinates: a world, a standpoint, a time and a path. Each coordinate
is a name or the mark `?`, which states that the coordinate is
unspecified. An unspecified coordinate is a value of its own. It does
not stand for every value and it does not match any other reading.

Every claim holds in one reading and names its source. A judgment in a
reading names the reading and carries its four coordinates. A judgment
over a family names each member and carries the four coordinates of
each. Every judgment carries the claims it rests on and the bridges it
crossed.
Nothing passes from one reading to another except through a bridge.

## Theory

A theory is a text of lines. A line that begins with `#` and an empty
line are skipped. A line `== NAME` begins a theory of that name, so one
file holds many theories. A file with no such line holds one theory,
named as the file without its ending. The words of a line are separated
by spaces. A line may name a reading or a family that a later line
declares.

| Line | Meaning |
|---|---|
| `reading NAME WORLD STANDPOINT TIME PATH` | Declares a reading and its index |
| `rule each HEAD :- BODY` | A rule that holds inside every reading separately |
| `rule NAME HEAD :- BODY` | A rule that holds inside the reading `NAME` alone |
| `claim READING SOURCE LITERAL` | The source claims a ground literal in the reading |
| `bridge NAME W S T P -> W S T P SIGNS ATOM RELATION` | A bridge from the reading of the first index to the reading of the second |
| `family NAME READING ...` | A family of readings, which may be stated with no member |
| `ask READING FORMULA` | Requests a judgment of the formula in the reading |
| `every FAMILY FORMULA` | Requests the universal judgments of the formula over the family |
| `withdraw SOURCE` | Requests every judgment a second time with the claims of the source removed |

An atom is a relation name alone or a relation name with operands in
brackets, separated by commas with no space, as in `p`, `q(a)` and
`sub(a,b)`. A name is made of letters, digits and `_`. An operand that
begins with a capital letter is a variable of its rule, and any other
operand is a constant. A relation has one number of operands in a
theory. The name of a theory, a reading, a source, a bridge or a family
is a name as well. A literal is an atom with a sign before it: `+` for support,
`-` for opposition and, in the body of a rule alone, `~` for default
negation. `HEAD` is one literal with `+` or `-`. `BODY` is one or more
literals separated by `,` and a space. Every variable of a rule occurs
in a body literal with `+` or `-`. A formula takes the rest of its
line. It is built from ground atoms with `!` for negation, `&` for
conjunction, `|` for disjunction and round brackets. Negation binds
tightest and disjunction loosest. A theory has at most one `withdraw`
line.

In a bridge, `SIGNS` is `+`, `-` or `+-`, `ATOM` is a ground atom and
`RELATION` names the consequence relation under which the atom is read
at the origin. The one relation that the study defines is
`signed-rules`.

### Admission

A theory is refused whole, with one of these reasons, and then has no
judgment.

| Reason | Fault |
|---|---|
| `unbound-index` | A coordinate of an endpoint of a bridge is `?` |
| `unknown-reading` | A claim, a rule, a family or a request names a reading that is not declared, or an endpoint of a bridge is the index of no declared reading |
| `duplicate-index` | Two readings have the same four coordinates and none of them is `?` |
| `duplicate-name` | Two readings, two bridges or two families have one name |
| `unknown-family` | A request names a family that is not declared |
| `unknown-consequence` | A bridge names a consequence relation other than `signed-rules` |
| `unstratified` | A relation depends on itself through a default negation |
| `malformed` | A line does not follow the grammar above, a relation has two numbers of operands, or a theory has two `withdraw` lines |

The first fault in this order of the table decides the reason.

## Meaning

The ground atoms of a theory are its relations applied to its constants.
The relations and the constants are those of every line of the theory,
its requests and the claims of a withdrawn source included, so a
withdrawal removes no atom.
A **valuation** gives every ground atom, in every reading, two
independent marks: support and opposition. An atom with the first mark
alone is true, with the second alone false, with both it is a glut and
with neither a gap. A literal `+A` holds in a reading when `A` has the
mark of support there, and `-A` holds when `A` has the mark of
opposition there.

A valuation is **closed** when all of the following hold.

- Every claim holds in its reading.
- For every rule, every reading in which the rule holds and every
  replacement of its variables by constants: when every body literal
  holds in that reading, the head holds in that reading.
- For every bridge and each sign it carries: when the atom has the mark
  of that sign in the origin reading, it has that mark in the target
  reading.

The closed valuations of a theory without default negation have a least
member, in which an atom has a mark only when every closed valuation
gives it. A rule of this kind is the rule of the signed rules contract
of the library: an atom with both marks satisfies a body literal of
either sign.

### Policies

A policy has three parts, each chosen separately.

- **Admissible valuations** of a reading `r`. `least`: the least closed
  valuation alone. `fde`: every closed valuation. `k3`: every closed
  valuation with no glut in `r`. `lp`: every closed valuation with no
  gap in `r`. `classical`: every closed valuation with neither a glut
  nor a gap in `r`. The condition reads the atoms of `r` alone. The
  marks of another reading do not make a valuation inadmissible for `r`.
- **Algebra**, which values a formula in a reading from the marks of its
  atoms. `strong`: negation exchanges the two marks. A conjunction has
  support when both parts have it and opposition when either part has
  it. A disjunction has support when either part has it and opposition
  when both have it. `weak`: a conjunction or a disjunction with a part
  that is a gap is a gap, and is otherwise valued as under `strong`.
- **Designation**. `tb`: a value is designated when it has support.
  `t`: a value is designated when it has support and no opposition.

| Policy | Valuations | Algebra | Designation |
|---|---|---|---|
| `least` | `least` | `strong` | `tb` |
| `least-t` | `least` | `strong` | `t` |
| `fde` | `fde` | `strong` | `tb` |
| `fde-t` | `fde` | `strong` | `t` |
| `k3` | `k3` | `strong` | `tb` |
| `k3-weak` | `k3` | `weak` | `tb` |
| `lp` | `lp` | `strong` | `tb` |
| `classical` | `classical` | `strong` | `tb` |

The policy `least` is the signed rules contract of the library, read in
each reading apart.

### The judgment in a reading

A formula is **supported** in `r` when `r` has an admissible valuation
and the value of the formula in `r` is designated in every admissible
valuation of `r`. It is **opposed** in `r` when `r` has an admissible
valuation and the value of its negation in `r` is designated in every
one. The judgment states the two as `support` and `opposition`, each
`yes`, `no` or `unknown`, and a status.

| Status | Condition |
|---|---|
| `supported` | Support `yes`, opposition `no` |
| `opposed` | Support `no`, opposition `yes` |
| `both` | Both `yes` |
| `neither` | Both `no` |
| `no-valuation` | The reading has no admissible valuation |
| `undetermined` | The attempt ran and left support or opposition `unknown` |
| `not-evaluated` | The arm does not evaluate the theory or the policy |

A reading with no admissible valuation supports nothing and opposes
nothing. Its judgments have the status `no-valuation` and no value of
support or opposition.

### The judgments over a family

For a family and a formula, each member is judged apart on the whole
formula. The four universal judgments are then:

| Judgment | Holds when |
|---|---|
| `universal_support` | Every member supports the formula |
| `universal_opposition` | Every member opposes the formula |
| `uncontested_support` | Every member supports it and no member opposes it |
| `uncontested_opposition` | Every member opposes it and no member supports it |

Each is `yes`, `no` or `unknown`. A member that is `no` for a condition
makes the judgment `no` whatever is unknown of the support and the
opposition of the other members, once every member is known to have an
admissible valuation. Until then all four are `unknown`. A
family with no member has the status `empty-family` and no judgment. A
family with a member that has no admissible valuation has the status
`no-valuation` and no judgment. Every other family has the status
`judged`.

### Default negation

A body literal `~A` holds in a reading when `A` has no mark of support
there. A theory with such a literal is read by its perfect model: the
relations are put in layers so that a relation is in a later layer than
every relation it reads through `~`, and in no earlier layer than a
relation it reads through `+` or `-` or receives through a bridge, and
the least closed valuation is built layer by layer. The one policy
defined for such a theory is `least`. Under every other policy its
judgments are `not-evaluated`.

### Withdrawal

The judgments after a withdrawal are those of the theory without the
claims of the withdrawn source. A judgment after a withdrawal is
reported under the name of its request with `.after`.

## Why the least valuation decides

Every arm reads marks of the least closed valuation from the engine and
judges from them. The value of a formula gains a mark only when an atom
gains one, under both algebras, so a formula that is designated under
`tb` in the least member of a set of valuations is designated in every
member.

- `least` and `fde`. The least valuation is admissible and is the least
  admissible one. A formula is supported exactly when the least valuation
  designates it.
- `fde-t`. The valuation that gives every atom both marks is closed, and
  no value in it is designated. No formula is supported or opposed, and
  an arm asks the engine nothing.
- `k3` and `k3-weak`. Every closed valuation holds the marks of the least
  one. A glut of the least valuation in the reading is a glut of every
  closed valuation, and the reading has no valuation. Without one, the
  least valuation is admissible and decides as above.
- `lp`. A mark of the least valuation is in every admissible valuation,
  so `yes` is decided. The valuations without a gap can agree on more
  than the least valuation holds. An arm states `no` only when no ground
  atom of the reading is a gap in the least valuation, which is then
  admissible itself.
- `classical`. A glut of the least valuation leaves the reading no
  valuation. With neither a glut nor a gap in the reading, the least
  valuation is the one admissible valuation. With a gap and no glut, the
  reading may still have no valuation, and an arm leaves the judgment
  `undetermined`.

An arm learns that a reading has no glut from one more question: a rule
for each relation derives a mark of the reading from an atom with both
marks, and the checked absence of that mark is the answer. It learns that
a reading has no gap by asking for every ground atom of the reading.

## Arms

An arm is a layout of the readings in what the engine reads, with the
policy above it. A claim is stated in an engine scope that names its
source, a request reads every source, and a withdrawal reads every
source but one. An engine scope selects evidence. It gives no claim a
reading: the layout does that, and a request that leaves a scope out
only leaves out claims that no judgment of the request can rest on.

| Arm | Layout |
|---|---|
| `column` | One signed relation for all readings, with the reading as its first operand. A rule of each reading is one rule with a variable for the reading. A claim is stated in the scope of its source and its reading, and a request selects the readings that reach its own backwards through the bridges |
| `partition` | One signed relation for each reading in one theory. A rule of each reading is stated once for each reading |
| `encoded` | The column layout with two relations for each relation, one for each mark, and no literal that opposes. It is the two-predicate encoding, and the marks of an atom take two questions |
| `separate` | One theory for each reading, prepared alone. A bridge is carried by asking its origin and stating the answer as a claim in its target, and the readings are stated again until no bridge carries anything new |

In the first three arms a bridge is a rule from the atom in the origin to
the atom in the target that also reads a witness, a claim that names the
bridge. A derivation that crosses a bridge then names it. In the separate
arm the carried claim names the bridge, and the judgment rests on what
the answer at the origin rested on.

A judgment states the claims that the checked derivations of its marks
use, each with its reading, its source and its sign, and the bridges they
cross. A judgment over a family that has the status of one member
rests on what gives the member that status. A judgment of
`no-valuation` rests on the claims of a glut of its reading, whatever
its formula asks. Under every other status an atom without a mark adds
no claim, so a judgment whose atoms have no mark rests on none, and a
judgment of `neither` over several atoms can rest on the claims of the
atoms that have a mark.

The column arm has the strongest selection for a shared relation that
this study knows inside the interface of the engine. The order of its
operands is not tuned. The engine selects
the rules of a request by relation, so a shared relation keeps the rules
of every reading, and the kernel checks a rule against an interpretation
by loops over every row of each relation of its body. The selection by
reading removes the rows of the readings that cannot matter before
either happens. A guard on each rule that reads a demand for the reading
of the request cuts the same rows later and costs a join, so it adds
nothing to the selection. The arm `wide` is the column layout without
the selection: every claim is stated in the scope of its source alone.
It is checked as the arms are and measured once for each source.

The separate arm prepares only the readings that a request can rest on.
It prepares a reading again only when a bridge carries a new claim into
it, and one prepared reading serves a request before and after the
withdrawal.

A theory with default negation has no layout. The engine names negation
by failure as a choice that it does not evaluate, and every arm reports
the judgments of such a theory as `not-evaluated` with the reason the
engine gives.

## Controls

Three unsound shortcuts run as arms, and the comparison must reject each.

| Control | Shortcut |
|---|---|
| `merged` | States the claims of every reading in one evidence scope with no index, as a request of the library does when it selects several scopes |
| `explode` | Lets a reading with a glut support and oppose every formula |
| `decorrelate` | Judges a family from marks gathered atom by atom over its members and values the formula once, so two occurrences of an atom are read in two readings |

## Oracle and comparison

`oracle.py` is written from this page alone and shares no code with the
arms. In its mode `exhaustive` it enumerates every valuation of a theory
of at most sixteen marks, keeps the closed ones and reads each judgment
from the definitions above. In its mode `least` it builds the least
valuation by naive iteration and answers the policies that the least
valuation decides. It answers `lp` and `classical` there only for a
reading without a gap, and stops otherwise.

`study.py` compares an arm with the oracle judgment by judgment.

- A judgment **agrees** when its status and every value are those of the
  oracle.
- It is **open** when a value is `unknown` and every other value is that
  of the oracle.
- It is **not evaluated** when the arm reports `not-evaluated` and the
  oracle judges.
- It is **wrong** in every other case.
- It is **foreign** when it rests on a claim of a reading that is neither
  its own nor reached from it backwards through the bridges it names.
- It is **missing** when the oracle states it and the arm does not
  print it.
- A withdrawal **adds a mark** when support or opposition in a reading,
  or universal support or opposition over a family, is `no` before it
  and `yes` after it. Under `least-t` and `fde-t` this is not read,
  because a designation without opposition can begin to hold when a
  claim goes. The uncontested judgments are not read for the same
  reason. For a theory with default negation, opposition alone is read.

An arm fails on a wrong judgment, a foreign judgment, a missing judgment
or an added mark. In the exhaustive comparison it also fails on a
judgment that it leaves open under a policy that the least valuation
decides, and on a judgment that it does not evaluate in a theory without
default negation. A control passes when one of the faults rejects it
under some policy. No control adds a mark by a withdrawal, so the rule
of the added mark is held by the arms alone.

The comparison reads the status and the values of a judgment. Of its
claims it reads only whether one is foreign, and it does not read the
coordinates. No theory of the qualification carries a mark through a
chain of bridges over three readings: the tiny space has two readings
and a source of accounts has one bridge.

## Sources

`cases.txt` holds theories written by hand, and `cases.expect` the
judgments worked by hand from this page. They state a local
contradiction, two accounts that disagree, an empty family, a gap, the
excluded middle, a theory with no classical valuation, a bridge, two
bridges in a cycle, a bridge with an unbound index, an unspecified
coordinate, a withdrawal and a default negation.

`sources.py exhaustive` writes every theory of one tiny space: two
readings, two atoms without operands, each of the four claim states of
each atom in each reading, seven sets of rules and four sets of bridges.
That is 7168 theories. Each requests four judgments in a reading and
three over the family of both readings, before and after the withdrawal
of the source that supports the atoms of the first reading.

`sources.py development`, `sources.py tuning` and
`sources.py evaluation` write sources of accounts. Each reading is an account of 48 classes and 24 things: a class
above each class, a class of each thing, and six pairs of classes that
are apart. Three rules hold in each reading. A thing in a class is in the
class above it. A thing in one class of a pair that is apart is not in
the other. A thing that is not in a class is in no class under it. A
reading keeps each statement of the common account with a stated chance
and draws it anew otherwise. A source has 2, 4 or 8 readings, a share of
0, 50 or 100 hundredths, and a seed. Under an odd seed the last reading
denies what it derives. Each source exists with and without one bridge,
which carries one supported atom into a reading that cannot derive it.
The two are twins.

A seed draws the common account and the own draws of every reading. Each
seed serves one number of readings and one share, so two sources share a
seed only when they are twins. No claim and no seed of a source is drawn
from another that is not its twin, and the record reads two such sources
as independent. All sources share the generator, with its three rules and
the shape of an account. The twins of one seed never lie in one stratum
of the record.

| Split | Seeds | Seeds for each number of readings and share | Sources |
|---|---|---|---|
| Development | 1001 to 1018 | 2 | 36 |
| Tuning | 2001 to 2090 | 10 | 180 |
| Evaluation | 3001 to 3252 | 28 | 504 |

Half of the seeds of each number of readings and share are odd. The
development sources are no sources of the record. The record holds the
digest of every tuning and evaluation source.

A source of accounts requests one atom in every reading, one atom in
each of the first two readings, and two judgments over the family of all
readings: one atom, and the excluded middle of another. It requests them
before and after the withdrawal of one source of claims.

### Two statements of version 1

Version 1 of the case record states that `fde` has the judgments of
`least` on every source, which holds only on a source without a default
negation, as [Default negation](#default-negation) states. The evaluation
split of version 1 is not a set of independent sources, so the interval of
the protocol does not apply to it; [Sources](#sources) states the split
that holds.

## Costs

A run of the program judges every request of every theory of one file in
one arm under one policy. One step ceiling holds for all attempts on a
theory, before and after the withdrawal together. The program prints the
steps, the attempts and the prepared theories of each theory, and its
elapsed time, peak resident size and major page faults. `perf stat`
counts its retired instructions in user mode.

The arms ask through `Engine::investigate`, which charges an attempt for
five things under the
[resource envelope](../../architecture/contracts/envelopes.md): reading,
maintenance, search, evidence and checking. The program prints the sum of
each over the attempts of a theory, and the five are all of its steps.
It also prints the entries of the evidence that the attempts delivered.
Admission, output and the stop are charges that only an investigation of
the library makes. No arm opens one, so the program prints `null` for
them: they are not counted, and they are not zero.

The arms prepare different theories, so preparation is part of what an
arm costs. The load run of this study reads and admits the file,
prepares nothing and asks nothing. The work of a run is its instructions
less those of the load run.

A split run resumes each attempt that runs to its end once, under the
same request. The resume derives nothing new. It reads the rules and the
claims again, proposes the evidence of the answer again and has the
kernel check it again, and the program prints its steps as `again`.
They are charged to no ceiling.

## Procedure

1. **Qualification.** `study.py expect` compares the oracle with
   `cases.expect`. `study.py check exhaustive 1000000` compares every
   arm, the arm `wide` and every control with the oracle on `cases.txt`
   and on the 7168 tiny theories. `study.py stop 40` runs the arms on
   `cases.txt` under a ceiling that is too low.
2. **Answers.** `study.py answers least` writes the judgments of the
   oracle on each tuning and evaluation source, and `record.py` writes
   them into the case record with the digests of the sources.
3. **Pilot.** `study.py pilot` runs each arm under the policies `least`
   and `k3` on each tuning source: once at each ceiling that is a power
   of two from 2 to the power 12 to 2 to the power 22, and five times at
   2 to the power 23, with a load run beside each of the five. It then
   runs each arm once more at that ceiling as a split run, and the arm
   `wide` once under `least` at 2 to the power 27.
4. **Minimum of sources.** `minimum.py` simulates the coverage of the
   intervals of the record from the pilot.
5. **Evaluation.** `evaluate.py` runs the evaluation sources once the
   build is published. [The evaluation](#the-evaluation) states it.

The arms are written and changed against the development sources alone.
The oracle alone reads the evaluation sources before the evaluation.

## Rules of the pilot

- **Fault.** The pilot fails when a run gives a wrong judgment, a
  foreign judgment or an added mark, or omits a judgment of the oracle,
  at any ceiling.
- **Unit.** The program prints one line for each request before and after
  the withdrawal, and a line over a family holds four values. The
  qualification and the tables of the pilot count these lines, the printed
  judgments: 3120 for the 180 tuning sources under one policy. The record
  counts each of the four values as a judgment: 5280 for the same sources
  and policy, 1760 at each share. The harness counts as the record does.
- **Coverage.** A run settles a judgment when the judgment agrees with
  the oracle. A judgment left open at a ceiling counts against the
  coverage of the run and is no fault.
- **Measure.** The cost of an arm on a source under a policy is the
  median of its work over the five runs at the greatest ceiling. An arm
  that stops there has no cost on that source.
- **Grid.** The grid runs from the least ceiling at which any arm settles
  a judgment of a tuning source to the operating point, each ceiling
  double the one before.
- **Operating point.** The least ceiling at which every arm settles every
  judgment of every tuning source and no run stops. The record compares
  work at equal coverage, and a run that stops has not done all of its
  work.
- **Minimum of sources.** The least number at which the simulation covers
  every statistic of every stratum at 93% or more, at that number and at
  every greater one that it reads.
- **What the pilot does not decide.** A difference between the arms on
  tuning sources is no result of the record.

## Results of the pilot

The qualification passes. The oracle states each of the 72 judgments of
`cases.expect`. On `cases.txt` and the 7168 tiny theories, each of the
four arms and the arm `wide` prints 100383 judgments under each policy,
and none is wrong, foreign, missing or an added mark. Every judgment
agrees under `least-t`, `fde`, `fde-t`, `k3` and `k3-weak`. Under
`least` four are not evaluated, those of the theory with default
negation, and the rest agree. Under `lp` 42143 stay open and under
`classical` 28254, the judgments that the least valuation does not
decide. The comparison rejects each control under every policy but
`fde-t`, which no shortcut can change. Under a ceiling of 40 steps no
arm decides a judgment wrongly.

[results.jsonl.xz](results.jsonl.xz) `3fece01c0afea2bb44c0c71ef534e256462e2fb8e3d16dca7612ce73501cc1c9`
holds every run of the pilot on the 180 tuning sources, which have 90
seeds. `study.py summary` prints the tables below from it, and
`minimum.py` the table of the simulation. A cell of a ratio states the
median over the sources and the least and the greatest ratio.

Printed judgments settled as the oracle states, of 3120, and sources settled whole, of 180, by ceiling.

| Ceiling | column, `least` | partition, `least` | encoded, `least` | separate, `least` | column, `k3` | partition, `k3` | encoded, `k3` | separate, `k3` |
|---|---|---|---|---|---|---|---|---|
| 4096 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| 8192 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 64 / 0 | 120 / 0 | 64 / 0 | 60 / 0 |
| 16384 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 128 / 0 | 172 / 0 | 128 / 0 | 94 / 0 |
| 32768 | 31 / 0 | 188 / 0 | 4 / 0 | 99 / 0 | 206 / 4 | 218 / 10 | 206 / 4 | 131 / 5 |
| 65536 | 258 / 0 | 376 / 0 | 231 / 0 | 342 / 0 | 242 / 10 | 399 / 10 | 225 / 10 | 309 / 5 |
| 131072 | 503 / 0 | 899 / 0 | 394 / 0 | 901 / 0 | 569 / 10 | 758 / 12 | 535 / 10 | 750 / 13 |
| 262144 | 1127 / 2 | 1735 / 27 | 901 / 0 | 1782 / 35 | 977 / 32 | 1420 / 40 | 876 / 22 | 1451 / 41 |
| 524288 | 1948 / 40 | 2480 / 102 | 1683 / 26 | 2557 / 111 | 1622 / 52 | 2286 / 77 | 1472 / 46 | 2360 / 85 |
| 1048576 | 2720 / 106 | 3111 / 172 | 2385 / 87 | 3117 / 177 | 2436 / 92 | 2963 / 152 | 2305 / 81 | 3010 / 158 |
| 2097152 | 3117 / 177 | 3120 / 180 | 3093 / 162 | 3120 / 180 | 3053 / 164 | 3120 / 180 | 2981 / 154 | 3120 / 180 |
| 4194304 | 3120 / 180 | 3120 / 180 | 3120 / 180 | 3120 / 180 | 3120 / 180 | 3120 / 180 | 3120 / 180 | 3120 / 180 |
| 8388608 | 3120 / 180 | 3120 / 180 | 3120 / 180 | 3120 / 180 | 3120 / 180 | 3120 / 180 | 3120 / 180 | 3120 / 180 |

Wrong, foreign and missing judgments and added marks over every run: 0.

Greatest steps of an arm on a source, by readings.

| Policy | Arm | 2 | 4 | 8 |
|---|---|---|---|---|
| least | column | 1525428 | 1385381 | 2553144 |
| least | partition | 645657 | 699256 | 1394600 |
| least | encoded | 1649660 | 1853728 | 3175415 |
| least | separate | 536798 | 619084 | 1280663 |
| k3 | column | 2408594 | 2233096 | 3970316 |
| k3 | partition | 991213 | 1081310 | 2171971 |
| k3 | encoded | 2532920 | 2373520 | 4308916 |
| k3 | separate | 815522 | 993258 | 1991270 |

Work of the candidate of a technique over its baseline at 8388608 steps, by share and bridge.

| Technique | Policy | 0, without | 0, with | 50, without | 50, with | 100, without | 100, with |
|---|---|---|---|---|---|---|---|
| one-theory | least | 0.990 (0.987 to 1.021) | 1.064 (1.037 to 1.104) | 0.989 (0.988 to 1.021) | 1.064 (1.041 to 1.107) | 0.990 (0.987 to 1.023) | 1.066 (1.034 to 1.118) |
| one-theory | k3 | 0.995 (0.969 to 1.039) | 1.090 (0.876 to 1.113) | 0.998 (0.977 to 1.040) | 1.093 (0.869 to 1.148) | 1.000 (0.987 to 1.049) | 1.100 (0.903 to 1.156) |
| shared-operators | least | 1.119 (1.089 to 1.152) | 1.240 (1.202 to 1.398) | 1.118 (1.089 to 1.154) | 1.235 (1.202 to 1.317) | 1.119 (1.086 to 1.156) | 1.232 (1.203 to 1.354) |
| shared-operators | k3 | 1.113 (1.020 to 1.151) | 1.236 (1.041 to 1.457) | 1.115 (1.018 to 1.150) | 1.238 (1.041 to 1.356) | 1.129 (1.067 to 1.162) | 1.254 (1.085 to 1.410) |
| two-predicates | least | 1.355 (1.235 to 1.450) | 1.343 (1.175 to 1.435) | 1.330 (1.211 to 1.433) | 1.312 (1.197 to 1.417) | 1.270 (1.215 to 1.330) | 1.233 (1.185 to 1.306) |
| two-predicates | k3 | 1.169 (1.006 to 1.281) | 1.153 (1.006 to 1.271) | 1.197 (1.006 to 1.283) | 1.157 (1.006 to 1.275) | 1.202 (1.106 to 1.239) | 1.167 (1.105 to 1.221) |

Work of the candidate of a technique over its baseline at 8388608 steps, by readings.

| Technique | Policy | 2 | 4 | 8 |
|---|---|---|---|---|
| one-theory | least | 1.014 (0.987 to 1.118) | 1.012 (0.988 to 1.084) | 1.035 (1.016 to 1.077) |
| one-theory | k3 | 0.987 (0.869 to 1.156) | 1.002 (0.902 to 1.136) | 1.042 (0.963 to 1.113) |
| shared-operators | least | 1.160 (1.086 to 1.398) | 1.164 (1.113 to 1.313) | 1.182 (1.144 to 1.281) |
| shared-operators | k3 | 1.093 (1.018 to 1.457) | 1.134 (1.051 to 1.333) | 1.157 (1.109 to 1.292) |
| two-predicates | least | 1.256 (1.175 to 1.360) | 1.285 (1.185 to 1.416) | 1.329 (1.254 to 1.450) |
| two-predicates | k3 | 1.150 (1.006 to 1.279) | 1.189 (1.041 to 1.282) | 1.203 (1.107 to 1.283) |

Work under `k3` over work under `least`, by share, and the sources on which it is above one.

| Arm | 0 | 50 | 100 |
|---|---|---|---|
| column | 0.878 (0.405 to 1.328), 21 of 60 | 0.976 (0.423 to 1.327), 29 of 60 | 1.257 (0.659 to 1.379), 50 of 60 |
| partition | 0.892 (0.493 to 1.303), 20 of 60 | 0.986 (0.526 to 1.306), 28 of 60 | 1.240 (0.758 to 1.369), 50 of 60 |
| encoded | 0.771 (0.319 to 1.258), 16 of 60 | 0.876 (0.345 to 1.257), 23 of 60 | 1.192 (0.611 to 1.310), 50 of 60 |
| separate | 0.891 (0.546 to 1.284), 18 of 60 | 0.980 (0.612 to 1.288), 26 of 60 | 1.208 (0.864 to 1.340), 50 of 60 |

Work on a source with its bridge over work on its twin without it, by share.

| Policy | Arm | 0 | 50 | 100 |
|---|---|---|---|---|
| least | column | 1.286 (1.139 to 1.521) | 1.273 (1.149 to 1.489) | 1.277 (1.146 to 1.546) |
| least | partition | 1.147 (1.077 to 1.227) | 1.152 (1.074 to 1.252) | 1.150 (1.079 to 1.277) |
| least | encoded | 1.260 (1.120 to 1.477) | 1.237 (1.125 to 1.461) | 1.239 (1.125 to 1.462) |
| least | separate | 1.070 (1.033 to 1.132) | 1.067 (1.036 to 1.123) | 1.068 (1.036 to 1.132) |
| k3 | column | 1.222 (1.023 to 1.585) | 1.227 (1.026 to 1.628) | 1.235 (1.051 to 1.598) |
| k3 | partition | 1.115 (1.011 to 1.257) | 1.110 (1.011 to 1.289) | 1.108 (1.034 to 1.282) |
| k3 | encoded | 1.223 (1.023 to 1.537) | 1.221 (1.026 to 1.571) | 1.209 (1.050 to 1.522) |
| k3 | separate | 1.069 (1.029 to 1.170) | 1.062 (1.033 to 1.185) | 1.057 (1.029 to 1.134) |

Median steps by charge, entries of evidence and greatest peak resident size, over the sources.

| Policy | Arm | reading | maintenance | search | evidence | checking | entries | peak |
|---|---|---|---|---|---|---|---|---|
| least | column | 59488 | 0 | 74612 | 25976 | 836043 | 15126 | 7184 kB |
| least | partition | 27427 | 0 | 55448 | 16415 | 437700 | 11354 | 7172 kB |
| least | encoded | 114592 | 0 | 134891 | 28512 | 946342 | 18254 | 7188 kB |
| least | separate | 22960 | 0 | 52728 | 15200 | 399068 | 10312 | 7196 kB |
| k3 | column | 73161 | 0 | 90902 | 26698 | 794748 | 15572 | 7176 kB |
| k3 | partition | 33162 | 0 | 68038 | 17074 | 504032 | 11518 | 7200 kB |
| k3 | encoded | 115807 | 0 | 133474 | 30930 | 877732 | 18077 | 7180 kB |
| k3 | separate | 27162 | 0 | 63014 | 16594 | 471090 | 11030 | 7192 kB |

Steps and work order the four arms alike on 246 of 360 sources and policies.
The load is 0.0046 to 0.0254 of the instructions of a run.
The instructions of the repeats of a cell differ by 0.000035 at most.

Share of the steps that a resume of each completed attempt repeats, by readings.

| Arm | 2 | 4 | 8 |
|---|---|---|---|
| column | 0.878 (0.811 to 0.933) | 0.853 (0.788 to 0.895) | 0.803 (0.735 to 0.856) |
| partition | 0.847 (0.814 to 0.885) | 0.855 (0.832 to 0.872) | 0.861 (0.838 to 0.876) |
| encoded | 0.824 (0.755 to 0.897) | 0.795 (0.701 to 0.857) | 0.716 (0.621 to 0.801) |
| separate | 0.847 (0.813 to 0.883) | 0.849 (0.828 to 0.868) | 0.854 (0.830 to 0.871) |

One run that selects every reading over the column arm under `least`, by readings.

| Cost | 2 | 4 | 8 |
|---|---|---|---|
| Steps | 2.521 (1.343 to 3.592) | 9.796 (6.461 to 14.289) | 37.683 (28.501 to 46.882) |
| Work | 1.460 (1.156 to 1.851) | 3.642 (2.981 to 4.601) | 10.720 (8.981 to 13.022) |

Coverage of the 95% intervals in the simulation: the least and the greatest
over the nine statistics of a stratum, by the number of sources drawn.

| Draw | Share | Bridge | Sources | 12 | 18 | 24 | 30 | 36 | 42 | 60 | 84 | 126 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| balanced | 0 | without | 30 | 0.840 to 1.000 | 0.861 to 1.000 | 0.880 to 1.000 | 0.897 to 1.000 | 0.925 to 1.000 | 0.923 to 1.000 | 0.929 to 1.000 | 0.936 to 1.000 | 0.941 to 1.000 |
| balanced | 0 | with | 30 | 0.906 to 0.958 | 0.912 to 0.959 | 0.932 to 0.968 | 0.935 to 0.969 | 0.930 to 0.978 | 0.933 to 0.977 | 0.935 to 0.976 | 0.939 to 0.982 | 0.946 to 0.980 |
| balanced | 50 | without | 30 | 0.939 to 1.000 | 0.928 to 1.000 | 0.938 to 1.000 | 0.936 to 1.000 | 0.944 to 1.000 | 0.940 to 1.000 | 0.949 to 1.000 | 0.948 to 1.000 | 0.954 to 1.000 |
| balanced | 50 | with | 30 | 0.913 to 0.963 | 0.931 to 0.975 | 0.939 to 0.979 | 0.927 to 0.982 | 0.947 to 0.987 | 0.951 to 0.985 | 0.943 to 0.988 | 0.955 to 0.988 | 0.955 to 0.987 |
| balanced | 100 | without | 30 | 0.935 to 1.000 | 0.938 to 1.000 | 0.946 to 1.000 | 0.943 to 1.000 | 0.944 to 1.000 | 0.944 to 1.000 | 0.948 to 1.000 | 0.952 to 1.000 | 0.949 to 1.000 |
| balanced | 100 | with | 30 | 0.907 to 1.000 | 0.918 to 1.000 | 0.918 to 1.000 | 0.932 to 1.000 | 0.949 to 1.000 | 0.946 to 1.000 | 0.952 to 1.000 | 0.954 to 1.000 | 0.960 to 1.000 |
| random | 0 | without | 30 | 0.832 to 0.916 | 0.855 to 0.933 | 0.883 to 0.939 | 0.889 to 0.941 | 0.908 to 0.944 | 0.916 to 0.950 | 0.919 to 0.948 | 0.935 to 0.951 | 0.934 to 0.949 |
| random | 0 | with | 30 | 0.887 to 0.930 | 0.913 to 0.936 | 0.919 to 0.934 | 0.911 to 0.936 | 0.923 to 0.941 | 0.925 to 0.946 | 0.931 to 0.951 | 0.939 to 0.951 | 0.939 to 0.951 |
| random | 50 | without | 30 | 0.827 to 0.915 | 0.881 to 0.929 | 0.899 to 0.939 | 0.918 to 0.944 | 0.928 to 0.945 | 0.924 to 0.944 | 0.936 to 0.947 | 0.931 to 0.952 | 0.932 to 0.951 |
| random | 50 | with | 30 | 0.895 to 0.908 | 0.914 to 0.932 | 0.919 to 0.934 | 0.926 to 0.939 | 0.927 to 0.942 | 0.936 to 0.952 | 0.932 to 0.949 | 0.936 to 0.944 | 0.940 to 0.946 |
| random | 100 | without | 30 | 0.902 to 0.928 | 0.924 to 0.930 | 0.929 to 0.945 | 0.936 to 0.944 | 0.931 to 0.947 | 0.947 to 0.955 | 0.932 to 0.945 | 0.941 to 0.951 | 0.940 to 0.957 |
| random | 100 | with | 30 | 0.868 to 0.922 | 0.879 to 0.937 | 0.905 to 0.935 | 0.916 to 0.948 | 0.910 to 0.934 | 0.921 to 0.944 | 0.931 to 0.947 | 0.931 to 0.953 | 0.936 to 0.948 |

Coverage of each statistic at 84 sources, by share and bridge.

| Draw | Statistic | 0, without | 0, with | 50, without | 50, with | 100, without | 100, with |
|---|---|---|---|---|---|---|---|
| balanced | one-theory, least | 1.000 | 0.951 | 1.000 | 0.965 | 1.000 | 0.971 |
| balanced | shared-operators, least | 1.000 | 0.982 | 1.000 | 0.955 | 1.000 | 0.955 |
| balanced | two-predicates, least | 0.964 | 0.953 | 0.984 | 0.984 | 1.000 | 1.000 |
| balanced | one-theory, k3 | 0.999 | 0.958 | 0.995 | 0.959 | 1.000 | 0.959 |
| balanced | shared-operators, k3 | 0.991 | 0.939 | 0.994 | 0.962 | 1.000 | 0.954 |
| balanced | two-predicates, k3 | 0.942 | 0.945 | 0.971 | 0.955 | 0.992 | 0.999 |
| balanced | one-theory, effect | 0.936 | 0.950 | 0.948 | 0.966 | 1.000 | 0.987 |
| balanced | shared-operators, effect | 0.941 | 0.947 | 0.983 | 0.962 | 0.952 | 0.971 |
| balanced | two-predicates, effect | 0.942 | 0.948 | 0.990 | 0.988 | 0.986 | 0.999 |
| random | one-theory, least | 0.950 | 0.946 | 0.946 | 0.939 | 0.945 | 0.944 |
| random | shared-operators, least | 0.946 | 0.942 | 0.946 | 0.944 | 0.943 | 0.931 |
| random | two-predicates, least | 0.935 | 0.939 | 0.943 | 0.943 | 0.947 | 0.938 |
| random | one-theory, k3 | 0.944 | 0.946 | 0.931 | 0.942 | 0.942 | 0.953 |
| random | shared-operators, k3 | 0.951 | 0.945 | 0.952 | 0.939 | 0.941 | 0.941 |
| random | two-predicates, k3 | 0.948 | 0.946 | 0.945 | 0.939 | 0.951 | 0.943 |
| random | one-theory, effect | 0.947 | 0.942 | 0.937 | 0.939 | 0.942 | 0.949 |
| random | shared-operators, effect | 0.949 | 0.951 | 0.948 | 0.942 | 0.945 | 0.939 |
| random | two-predicates, effect | 0.943 | 0.943 | 0.951 | 0.936 | 0.946 | 0.942 |

### What the pilot shows

- **No run shows a fault.** No run at any ceiling gives a wrong
  judgment, a foreign judgment, a missing judgment or an added mark, and
  every arm settles all 3120 printed judgments under each policy at the
  two greatest ceilings. A
  disagreement between two readings is not reported as a contradiction in
  either under any layout.
- **No technique takes a tenth less work than its baseline.** The median
  ratio of every technique lies above 0.98 in each share, with and without
  the bridge, under both policies. `one-theory` has medians of 0.99 to
  1.10, `shared-operators` of 1.11 to 1.25 and `two-predicates` of 1.15 to
  1.36. On single sources the ratio goes down to 0.87, for `one-theory`
  under `k3` on a source with a bridge.
- **The selection by reading keeps the column arm close.** Over the 60
  tuning sources of eight readings, which have 30 seeds, the run that
  selects every reading takes a median of 38 times the steps of the column
  arm and 11 times its work.
- **A bridge costs each arm some work.** The medians of the three shares
  lie at 1.06 to 1.07 for the separate arm, 1.11 to 1.15 for the partition
  arm, 1.21 to 1.26 for the encoded arm and 1.22 to 1.29 for the column
  arm, over 30 pairs of twins in each share.
- **At equal answers the richer contract costs more on every source.** The
  oracle gives the same answers under both contracts on 48 of the 180
  tuning sources. There the work under `k3` is 1.16 to 1.38 times that
  under `least`, on each source in each arm. On the other sources `k3`
  finds no valuation for a reading, and the answers differ: in 1124 of
  1760 judgments of the record at a share of 0, 1052 of 1760 at 50 and 560
  of 1760 at 100. A ratio under one is no saving at equal answers.
- **Most steps check evidence.** In every arm under both policies the
  median of the checking steps is more than seven tenths of the sum of the
  medians of the five charges.
- **The memory does not tell the arms apart.** The peak resident size of a
  run is 7360 kB at most in every arm, and most of it is the process itself.

### What the pilot shows of its own method

- Steps and work order the four arms alike on 246 of 360 sources and
  policies. The record reads the time endpoint on work.
- The load is 0.005 to 0.025 of the instructions of a run, so the work is
  almost the whole run, preparation included.
- The instructions of the five repeats of a cell differ by 35 parts in a
  million at most. The variation that an interval must hold is the one
  between sources.
- 153 of the 24,120 measured processes report a major page fault. The
  pilot discards none of them. The evaluation discards such a run.
- The host carried other work during the pilot. No table reads elapsed
  time.
- An account has one bridge at most. It requests one atom in every
  reading, one more in each of the first two, and two formulas over the
  whole family. A source with many bridges between many readings
  makes the selection by reading keep more, and no source measures that.
- The sources come from one generator. They show that a case exists and
  not how often a shape occurs.

### What the pilot fixes

- **Grid.** The eleven ceilings from 8192 to 8388608. No arm settles a
  judgment at 4096. At 8192 each arm settles some under `k3`.
- **Operating point.** 8388608 steps. Every arm settles every judgment at
  4194304 as well, but the encoded arm stops there on
  `accounts_8_100_1_2083` under `k3`, on which it needs 4308916 steps. The
  other arms need 3970316 at most. An evaluation source that needs more
  than the operating point leaves its comparison at unequal coverage.
- **Minimum of sources.** 84 sources in a stratum, the number that each
  stratum of the evaluation holds. From 84 on, the simulation covers every
  statistic of every stratum at 93% or more in both draws. The least
  coverage over the statistics and the strata is:

  | Draw | 42 | 60 | 84 | 126 |
  |---|---|---|---|---|
  | Balanced | 0.923 | 0.929 | 0.936 | 0.941 |
  | Random | 0.916 | 0.919 | 0.931 | 0.932 |

  The numbers above 60 are read because the rule does not hold at 60. No
  number between 60 and 84 is read. With 2000 trials the standard error of
  a coverage is near 0.55 percentage points. At 42 the least coverage of
  the random draw is more than two standard errors below the bound and at
  60 two below it. At 84 it is above the bound by less than one, so that
  table alone does not settle 84. A second simulation of 8000 trials with
  the seed 7 has a standard error near 0.3 percentage points and gives the
  same minimum:

  | Draw | 42 | 60 | 84 | 126 |
  |---|---|---|---|---|
  | Balanced | 0.926 | 0.931 | 0.940 | 0.942 |
  | Random | 0.909 | 0.924 | 0.933 | 0.939 |
- **What the simulation rests on.** The population of a stratum is its 30
  tuning sources. In the balanced draw the coverage reaches 1.000 for some
  statistics, because the interval resamples the three numbers of readings
  together and is wider than that draw needs.

## The evaluation

`evaluate.py` makes the one evaluation of version 2 of the
[case record](../../architecture/research/case-indexed-readings.json).
The fields `run_order`, `costs` and `endpoints` of the record govern the
order, the runs that are discarded and the verdicts, and
[`tools/score.py`](../../tools/score.py) scores and compares the runs.
[Result](#result) states what it found. No field of the record is open,
and `run` and `rehearse` refuse a record that has an open one.

The six strata are the shares 0, 50 and 100, each without and with the
bridge. Each holds 84 sources, 28 of each number of readings. A run is
one arm under one policy at one ceiling, and the grid of 11 ceilings with
four repeats gives 177,408 runs, each with a load run of its own.

The margin of 0.10 that the record names for time is a margin on the
ratio of work, which is the retired user-mode instructions of a run less
those of its load run. Elapsed time is published and decides no verdict.

| Technique | Baseline | Candidate |
|---|---|---|
| `one-theory` | `separate` | `partition` |
| `shared-operators`, with the selection by reading | `partition` | `column` |
| `two-predicates` | `column` | `encoded` |

```sh
cargo build --release --locked
python3 -B sources.py evaluation SOURCES
python3 -B evaluate.py run --published --program PROGRAM --sources SOURCES RESULTS/evaluation.jsonl
python3 -B evaluate.py validate RESULTS/evaluation.jsonl
python3 -B evaluate.py report RESULTS/evaluation.jsonl
xz -9 -k RESULTS/evaluation.jsonl
```

`PROGRAM` is a copy of `target/release/indexed-readings` outside the
target folder, because another build in that folder replaces the program
while the evaluation runs. `SOURCES` is a folder outside the checkout,
because a new file beside the harness counts as an uncommitted change.
`RESULTS` is a folder outside the checkout as well. The run writes its
journal there, and the compressed journal is published as
`measurements/indexed-readings/evaluation.jsonl.xz`.

- **`run`** runs the six strata, and then once more what was set aside.
  The option `--published` states that the commit of the build is
  published, and no evaluation source is run without it. The build is the
  commit of the checkout, and `--build COMMIT` refuses any other. The
  command refuses uncommitted changes to the program or the harness, a
  host that the record does not name, and a source whose digest is not
  that of the record. It does not check that `PROGRAM` was built from the
  commit. It writes the digest of the program into the results.
- **Continuation.** The same command continues a file that a stop left
  unfinished, and repeats no run that was made. It refuses another build,
  program or host.
- **A long run.** `LOG` is a file outside the checkout. The command
  outlives its terminal, because the harness keeps ignoring a signal that
  it was started to ignore. The scope bounds its memory.

  ```sh
  nohup systemd-run --user --scope --slice=stage-builds.slice \
    -p MemoryMax=6G -p MemorySwapMax=0 \
    python3 -B evaluate.py run --published --program PROGRAM \
    --sources SOURCES RESULTS/evaluation.jsonl > LOG 2>&1 &
  ```

- **`validate`** checks every run line with the scoring tool and every
  run against the registered order. It and `report` refuse a file that was
  started with another text of the record, by the digest in its first line.
- **`report`** prints the reading of the record. It refuses a file whose
  runs are not all made.

### What the report states

- **`techniques`** holds, for each stratum, technique and policy, the
  comparison of work, the comparison of settled judgments, the verdict of
  the record and the sources that are not measured.
- **`policy_effects`** holds the difference of the two ratios of a
  technique, `k3` less `least`, with its interval and verdict.
- **`bridges`** holds the work of each arm on a stratum with a bridge over
  its work on the twins, with no verdict.
- **`richer_policy`** holds the work of each arm under `k3` over that
  under `least`, with the count of judgments of the record that the oracle
  answers differently, and the same ratio over the sources whose answers
  are all equal, with their count.
- **A ratio of few sources.** A ratio of `bridges` or `richer_policy` over
  fewer sources than `minimum_sources` states the ratio and the count of
  its sources and no interval. The strata of the shares 0, 50 and 100 hold
  7, 14 and 42 sources of equal answers, so the ratio over them has no
  interval in any stratum.
- **`least_ceilings`** holds, for each source, the least ceiling at which
  every repeat of an arm settles every judgment.
- **`costs`** holds the medians of the peak resident size, the elapsed
  time, the steps by charge and the entries of evidence at the operating
  point, and names the charges that are not counted.
- **`rejections`**, **`not_measured`**, **`missing_cells`** and **`runs`**
  hold what the evaluation rejected, lacks, never runs and counts. A
  ratio that is not read names its reason and its cells under `unread`.

### One evaluation

The record admits one evaluation, and it is the results file of its first
run. The harness cannot see another file. `run` writes
`evaluation-begun.json` beside the sources, with the path of the results
file. While that marker stands, `run` refuses every results file at
another path, new or begun before, and it refuses to begin the named file
again when it is missing. The marker guards against a mistake alone:
another copy of the sources has none.

### Load runs

With the word `load` in place of the ceiling, the program reads and
admits the source, prepares nothing, asks nothing and prints its costs.
The protocol states such a load run for a record whose arms prepare
different theories, so preparation is part of the work of every arm. The
load does not depend on the arm or the policy. A load run is still made
directly before each run, with the arm and the policy of that run. The
member `load_run` of a run holds its elapsed time, peak resident bytes,
major page faults and status.

### Results file

The file is a journal that is only appended to. A run that delivered its
lines is one line in the schema `entailkit.run.v2`, which the scoring
tool accepts, with the further member `harness`: its number, round,
repeat, attempt and position in its block, its settled and requested
judgments, its page faults, its load run, its steps by charge, its
entries of evidence, its attempts and its prepared theories. A charge
that is not counted is null. The member `techniques` names the arm of the
study by the state of each technique, and the member `arm` is `single`
for every run. Every other line is an event in the schema
`entailkit.evaluation.v1`: `started`, `continued`, `fragment`,
`discarded-run`, `uncounted-rejection`, `set-aside` and `not-measured`.
The event `discarded-run` holds the run that the harness could not use,
with what it saw. A figure that it could not read is null.

The journal of the evaluation has 829,789,993 bytes and 22,376,608
compressed. The published form is the file compressed by `xz`, as
`evaluation.jsonl.xz`, and `validate` and `report` read it as it stands.
`run` writes and continues the plain file alone.

The process layer is that of the
[harness of the withdrawal regimes](../withdrawal-regimes/evaluate.py):
the start of a process under `perf stat`, the counts of a load run, the
stop that waits for the run at hand, the marker and the first line of the
file. `evaluate.py` imports it and does not change it. Major page faults
are those that a program reads of itself and those that `perf` counts in
user mode.

### Where the record is silent

The harness fixes these readings before the first run of the evaluation.

- **Load runs.** A load run is limited to 600 seconds, as a run is.
- **What a line must hold.** A run whose lines name another source, arm,
  policy or ceiling, omit or add a judgment, state charges that do not sum
  to the steps, or state a charge that is not counted as a number has no
  result, and is discarded.
- **A checked answer.** The program states a decided status or value only
  from evidence that the kernel accepted, and the harness marks it as
  checked. The status `undetermined` and the value `unknown` are
  unfinished work, and `not-evaluated` is a refusal.
- **Lost evidence.** The harness knows it by the message with which the
  program ends. The run has no spend and no answers, and is published as
  an event with its reason.
- **A family without a judgment.** Under the status `no-valuation` or
  `empty-family`, each of the four judgments of the family has that
  status as its answer, as in the record.
- **A rejected run without a count.** The rejection stands when the load
  run of a rejected run fails, when a count cannot be read, and when the
  load is above the instructions of the run. The report then states the
  verdict without a comparison.
- **A rejected run and a source that is not measured in one stratum.**
  The report states the verdict rejected, or void for the baseline, and
  names the source.
- **A stop.** An interrupt, a quit, a termination or a hangup takes
  effect once the run at hand and its load run have ended and are written.
  A stop that no program can hold back, as of the host, can lose the run
  at hand, which is then made again. It counts as no attempt, because
  nothing of it was seen.
- **The resamples of the effect of the policy.** They are drawn by the
  generator and the seed of the scoring tool over the sources in the order
  of their names, so they are those of the tool's own intervals.
- **Ratios of a bridge and of the richer policy.** The tool computes their
  interval, and no verdict is read from it.
- **The least ceiling with a gap.** Where a lower ceiling is not measured,
  the report states the least ceiling that settles everything as `at_most`
  and names the ceilings that are not measured.
- **The name of the processor.** The harness reads the host's name with
  `w/` as the record's `with`.

### Rehearsal

```sh
python3 -B sources.py tuning TUNING
python3 -B evaluate.py rehearse --repeats 2 --program PROGRAM --sources TUNING rehearsal.jsonl accounts_2_0_0_2001 accounts_8_100_1_2083
```

A rehearsal runs tuning sources of accounts through the same code with a
stated number of repeats. It refuses every evaluation source. Each of its
lines has the member `rehearsal`, and its runs have the schema
`entailkit.rehearsal.v1`, which the scoring tool refuses. The commands
`run` and `report` refuse its file, and `validate` reads it.

### Tests

```sh
python3 -B -m unittest measurements/indexed-readings/test_evaluate.py
```

The harness starts every process of the program through one function, and
the tests put another in its place, so they start no process. They run
from the root of the repository. No gate runs them.

### Result

The evaluation is [`evaluation.jsonl.xz`](evaluation.jsonl.xz) `cad38094365d70fc5229080cc73de95dc9034671bba90046c4f6e001bd1244f1`.
It ran in a checkout at the commit
`19aac5a56a65be23608aad80efaf9cc4d9a93452`, without a change to the
sources of the program and of the harness, with the program of digest
`8943bc88f7bde2a9adf044a226649d0cef04032a128086b7ff67b3c9a370ecc3`. The
harness records that digest and does not check that the program is a
build of that commit. It ran on an
AMD Ryzen AI Max+ 395 with 98,487,696 kB of memory under Linux 7.3.8,
with rustc 1.103.0-nightly (47a8f579a 2026-12-20). It ran in one piece:
the journal holds no event of a stop or a continuation. The journal
states neither a duration nor a time of day.

```sh
python3 -B evaluate.py validate evaluation.jsonl.xz
python3 -B evaluate.py report evaluation.jsonl.xz
```

Both commands read the compressed journal directly. The report prints
the figures of the tables below, and the least ceiling of each arm on
each source, from which the table of least ceilings is counted. The
split of the discarded runs by cause, the greatest number of attempts and
the spread of the repeats are counted from the lines of the journal.

**The answer to the question of the study.** One prepared theory serves
several readings that are kept apart, at no gain, and at a cost wherever
a bridge is present. No run of any layout, at any ceiling, contradicts
the oracle or rests a judgment on a claim of a reading that no bridge of
the judgment reaches, so no disagreement between two readings is reported
as a contradiction inside one. The agreement with the oracle can be read
again from the judgments in the journal. The journal keeps no claims, so
the second statement rests on the check of the harness, whose finding is
the empty member `violations` of every run. **No technique is kept on any stratum.** The
record drops each of the three on all six strata under both policies.

- **`one-theory`.** One theory with a relation for each reading takes
  0.3% to 2.0% more work than separate theories without a bridge, and
  2.8% to 8.7% more with one. It is the cheapest of the three layouts that
  hold the readings in one theory. The interval holds one on one stratum
  and policy alone, `share-0` under `k3`.
- **`shared-operators`.** One relation for all readings, with the
  selection by reading, takes 10.9% to 14.0% more work than a relation for
  each reading without a bridge, and 21.7% to 25.9% more with one.
- **`two-predicates`.** A relation for each mark takes 17.7% to 36.2% more
  work than the signed relation without a bridge, and 16.4% to 33.5% more
  with one. The signed relation is the cheaper encoding on every stratum.
- **Against separate theories.** The products of the ratios below state
  the work of a layout over that of separate theories. The column layout
  takes 1.11 to 1.16 times that work without a bridge and 1.26 to 1.36
  with one, and the encoded layout 1.31 to 1.55 and 1.47 to 1.78. These
  products have no interval and no verdict.

**The richer policy.** The contract `k3` changes the gain of one
technique, adds an answer and no saving elsewhere, and costs more where
it answers as `least` does.

- **Where it changes the gain.** Under `k3` the ratio of `two-predicates`
  is smaller by 0.14 to 0.18 at the shares 0 and 50, which is outside the
  margin of 0.10. The technique is dropped under both policies all the
  same, and no verdict of any technique differs between the policies.
- **Where it only adds expressiveness.** On the other 14 effects the
  ratio stays inside the margin. The answers of the two policies differ on
  8,024 judgments over the six strata, and on each of them `k3` states
  `no-valuation`.
- **Where its cost dominates.** On the sources whose answers are equal
  under both policies, `k3` takes 1.21 to 1.34 times the work of `least`.
  Over all sources of the share 100 it takes 1.17 to 1.24 times that work.

#### Techniques

The ratio is the work of the candidate over that of its baseline on the 84
sources of a stratum, at the ceiling 8388608, with its 95% interval. A
technique is kept only where the whole interval lies below 0.90 and
dropped where it lies above. The verdict of the tool is `loss` where the
interval lies above 1.10. On every row the two sides settle the same
judgments, and the primary endpoint is 0 with the interval 0 to 0.

| Technique | Policy | Stratum | Low | Ratio | High | Verdict of the tool | Verdict of the record |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `one-theory` | `least` | share-0 | 1.000 | 1.004 | 1.007 | inconclusive | dropped |
| `one-theory` | `least` | share-0-bridge | 1.053 | 1.058 | 1.063 | inconclusive | dropped |
| `one-theory` | `least` | share-50 | 1.001 | 1.004 | 1.007 | inconclusive | dropped |
| `one-theory` | `least` | share-50-bridge | 1.060 | 1.063 | 1.067 | inconclusive | dropped |
| `one-theory` | `least` | share-100 | 1.001 | 1.004 | 1.008 | inconclusive | dropped |
| `one-theory` | `least` | share-100-bridge | 1.063 | 1.067 | 1.070 | inconclusive | dropped |
| `one-theory` | `k3` | share-0 | 0.998 | 1.003 | 1.007 | inconclusive | dropped |
| `one-theory` | `k3` | share-0-bridge | 1.011 | 1.028 | 1.045 | inconclusive | dropped |
| `one-theory` | `k3` | share-50 | 1.001 | 1.006 | 1.010 | inconclusive | dropped |
| `one-theory` | `k3` | share-50-bridge | 1.021 | 1.038 | 1.054 | inconclusive | dropped |
| `one-theory` | `k3` | share-100 | 1.015 | 1.020 | 1.025 | inconclusive | dropped |
| `one-theory` | `k3` | share-100-bridge | 1.079 | 1.087 | 1.095 | inconclusive | dropped |
| `shared-operators` | `least` | share-0 | 1.127 | 1.131 | 1.136 | loss | dropped |
| `shared-operators` | `least` | share-0-bridge | 1.246 | 1.259 | 1.277 | loss | dropped |
| `shared-operators` | `least` | share-50 | 1.127 | 1.132 | 1.136 | loss | dropped |
| `shared-operators` | `least` | share-50-bridge | 1.243 | 1.250 | 1.259 | loss | dropped |
| `shared-operators` | `least` | share-100 | 1.127 | 1.132 | 1.136 | loss | dropped |
| `shared-operators` | `least` | share-100-bridge | 1.237 | 1.242 | 1.247 | loss | dropped |
| `shared-operators` | `k3` | share-0 | 1.102 | 1.109 | 1.115 | loss | dropped |
| `shared-operators` | `k3` | share-0-bridge | 1.197 | 1.224 | 1.255 | loss | dropped |
| `shared-operators` | `k3` | share-50 | 1.107 | 1.114 | 1.120 | loss | dropped |
| `shared-operators` | `k3` | share-50-bridge | 1.199 | 1.217 | 1.235 | loss | dropped |
| `shared-operators` | `k3` | share-100 | 1.135 | 1.140 | 1.145 | loss | dropped |
| `shared-operators` | `k3` | share-100-bridge | 1.243 | 1.251 | 1.260 | loss | dropped |
| `two-predicates` | `least` | share-0 | 1.347 | 1.362 | 1.376 | loss | dropped |
| `two-predicates` | `least` | share-0-bridge | 1.319 | 1.335 | 1.349 | loss | dropped |
| `two-predicates` | `least` | share-50 | 1.323 | 1.336 | 1.347 | loss | dropped |
| `two-predicates` | `least` | share-50-bridge | 1.294 | 1.307 | 1.319 | loss | dropped |
| `two-predicates` | `least` | share-100 | 1.270 | 1.278 | 1.285 | loss | dropped |
| `two-predicates` | `least` | share-100-bridge | 1.236 | 1.244 | 1.252 | loss | dropped |
| `two-predicates` | `k3` | share-0 | 1.161 | 1.178 | 1.195 | loss | dropped |
| `two-predicates` | `k3` | share-0-bridge | 1.150 | 1.167 | 1.184 | loss | dropped |
| `two-predicates` | `k3` | share-50 | 1.162 | 1.177 | 1.192 | loss | dropped |
| `two-predicates` | `k3` | share-50-bridge | 1.150 | 1.164 | 1.177 | loss | dropped |
| `two-predicates` | `k3` | share-100 | 1.195 | 1.201 | 1.208 | loss | dropped |
| `two-predicates` | `k3` | share-100-bridge | 1.171 | 1.177 | 1.184 | loss | dropped |

#### The effect of the policy

The difference is the ratio of a technique under `k3` less its ratio under
`least`. The policy changes the ratio when the whole interval lies outside
0.10 on either side of zero.

| Technique | Stratum | Low | Difference | High | Verdict |
| --- | --- | --- | --- | --- | --- |
| `one-theory` | share-0 | -0.004 | -0.001 | 0.002 | unchanged |
| `one-theory` | share-0-bridge | -0.046 | -0.030 | -0.014 | unchanged |
| `one-theory` | share-50 | -0.002 | 0.001 | 0.004 | unchanged |
| `one-theory` | share-50-bridge | -0.041 | -0.025 | -0.011 | unchanged |
| `one-theory` | share-100 | 0.014 | 0.016 | 0.017 | unchanged |
| `one-theory` | share-100-bridge | 0.013 | 0.021 | 0.027 | unchanged |
| `shared-operators` | share-0 | -0.028 | -0.023 | -0.018 | unchanged |
| `shared-operators` | share-0-bridge | -0.057 | -0.035 | -0.015 | unchanged |
| `shared-operators` | share-50 | -0.023 | -0.018 | -0.012 | unchanged |
| `shared-operators` | share-50-bridge | -0.051 | -0.033 | -0.017 | unchanged |
| `shared-operators` | share-100 | 0.007 | 0.008 | 0.009 | unchanged |
| `shared-operators` | share-100-bridge | 0.003 | 0.010 | 0.015 | unchanged |
| `two-predicates` | share-0 | -0.202 | -0.184 | -0.165 | changed: smaller |
| `two-predicates` | share-0-bridge | -0.185 | -0.167 | -0.149 | changed: smaller |
| `two-predicates` | share-50 | -0.173 | -0.158 | -0.143 | changed: smaller |
| `two-predicates` | share-50-bridge | -0.158 | -0.143 | -0.129 | changed: smaller |
| `two-predicates` | share-100 | -0.079 | -0.076 | -0.074 | unchanged |
| `two-predicates` | share-100-bridge | -0.069 | -0.066 | -0.064 | unchanged |

The policy changes one technique, `two-predicates`, at the shares 0 and
50: its ratio is smaller under `k3` by 0.14 to 0.18. It stays above one
there, so the technique is dropped under both policies. On 12 of the 14
rows that are unchanged the interval leaves out zero: the policy moves the
ratio by less than the margin. The answers of the two policies differ, so
the effect joins what `k3` costs with what it leaves out.

#### Bridges

The work of an arm on a stratum with a bridge over its work on the twins
without one, on 84 pairs. No verdict is read.

| Arm | Policy | share-0-bridge | share-50-bridge | share-100-bridge |
| --- | --- | --- | --- | --- |
| `separate` | `least` | 1.063 (1.057 to 1.070) | 1.062 (1.056 to 1.068) | 1.061 (1.056 to 1.066) |
| `separate` | `k3` | 1.072 (1.064 to 1.080) | 1.067 (1.060 to 1.074) | 1.050 (1.046 to 1.056) |
| `partition` | `least` | 1.120 (1.111 to 1.132) | 1.124 (1.114 to 1.136) | 1.126 (1.116 to 1.138) |
| `partition` | `k3` | 1.099 (1.083 to 1.115) | 1.101 (1.085 to 1.118) | 1.119 (1.108 to 1.132) |
| `column` | `least` | 1.247 (1.225 to 1.272) | 1.242 (1.223 to 1.265) | 1.235 (1.219 to 1.255) |
| `column` | `k3` | 1.213 (1.175 to 1.256) | 1.203 (1.171 to 1.236) | 1.228 (1.210 to 1.250) |
| `encoded` | `least` | 1.222 (1.202 to 1.244) | 1.215 (1.197 to 1.237) | 1.203 (1.188 to 1.220) |
| `encoded` | `k3` | 1.202 (1.168 to 1.240) | 1.189 (1.160 to 1.219) | 1.204 (1.187 to 1.223) |

One bridge costs separate theories 5% to 7% more work, a relation for each
reading 10% to 13%, the column layout 20% to 25% and the encoded layout
19% to 22%.

#### The richer policy

The work of an arm under `k3` over its work under `least`, on the 84
sources of a stratum, beside the count of the judgments of the record that
the oracle answers differently. No verdict is read.

| Stratum | Judgments that differ | `separate` | `partition` | `column` | `encoded` |
| --- | --- | --- | --- | --- | --- |
| share-0 | 1694 of 2464 | 0.874 (0.835 to 0.915) | 0.873 (0.832 to 0.916) | 0.855 (0.812 to 0.902) | 0.740 (0.694 to 0.789) |
| share-0-bridge | 1694 of 2464 | 0.881 (0.844 to 0.920) | 0.856 (0.810 to 0.904) | 0.832 (0.776 to 0.890) | 0.728 (0.672 to 0.786) |
| share-50 | 1534 of 2464 | 0.924 (0.880 to 0.970) | 0.925 (0.879 to 0.974) | 0.911 (0.862 to 0.963) | 0.803 (0.753 to 0.857) |
| share-50-bridge | 1534 of 2464 | 0.928 (0.887 to 0.971) | 0.906 (0.856 to 0.958) | 0.882 (0.824 to 0.943) | 0.785 (0.727 to 0.846) |
| share-100 | 784 of 2464 | 1.216 (1.187 to 1.242) | 1.235 (1.204 to 1.263) | 1.244 (1.212 to 1.273) | 1.170 (1.139 to 1.197) |
| share-100-bridge | 784 of 2464 | 1.204 (1.176 to 1.229) | 1.227 (1.192 to 1.258) | 1.237 (1.196 to 1.272) | 1.171 (1.132 to 1.204) |

A ratio below one is no saving at equal answers. Where the answers differ,
`k3` finds no valuation for a reading and states no value. The next table reads
the sources whose answers are all equal. They are fewer than 84 in every
stratum, so the ratio has no interval.

| Stratum | Sources | `separate` | `partition` | `column` | `encoded` |
| --- | --- | --- | --- | --- | --- |
| share-0 | 7 | 1.249 | 1.260 | 1.276 | 1.210 |
| share-0-bridge | 7 | 1.231 | 1.270 | 1.307 | 1.240 |
| share-50 | 14 | 1.275 | 1.293 | 1.309 | 1.236 |
| share-50-bridge | 14 | 1.257 | 1.297 | 1.325 | 1.257 |
| share-100 | 42 | 1.294 | 1.316 | 1.330 | 1.258 |
| share-100-bridge | 42 | 1.278 | 1.316 | 1.336 | 1.271 |

At equal answers `k3` costs 1.21 to 1.34 times the work of `least`.

#### Published costs

Medians over the 84 sources of a stratum at the operating point. Nothing
judges them. The steps are the sum of the charges of a run, and the median
of a sum is not the sum of the medians. The charge for maintenance is zero
in every row, and admission, output and the stop are not counted.

| Stratum | Arm | Policy | Steps | Reading | Search | Evidence | Checking | Entries | Peak kB | Milliseconds |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| share-0 | `separate` | `least` | 468485 | 21704 | 51522 | 13612.5 | 381668 | 9665 | 6843 | 13.2 |
| share-0 | `separate` | `k3` | 386423 | 18615 | 47888 | 10509.5 | 290483 | 7041 | 6837 | 11.9 |
| share-0 | `partition` | `least` | 477114.5 | 26152 | 51522 | 13612.5 | 385849.5 | 9665 | 6834 | 12.8 |
| share-0 | `partition` | `k3` | 413937 | 22485.5 | 47888 | 10509.5 | 297934.5 | 7041 | 6833 | 11.5 |
| share-0 | `column` | `least` | 661624 | 59132 | 67932 | 19725.5 | 512801.5 | 12814 | 6829 | 13.5 |
| share-0 | `column` | `k3` | 570558.5 | 50045 | 61614 | 15406.5 | 393331 | 9293.5 | 6844 | 13.0 |
| share-0 | `encoded` | `least` | 978561 | 113881 | 116060 | 25916.5 | 719001 | 18634 | 6837 | 18.4 |
| share-0 | `encoded` | `k3` | 694008 | 71364 | 88261 | 18937.5 | 447866 | 10740.5 | 6838 | 14.4 |
| share-0-bridge | `separate` | `least` | 522601 | 24215 | 57441.5 | 15962 | 425721.5 | 10751 | 6847 | 14.1 |
| share-0-bridge | `separate` | `k3` | 454948.5 | 21102 | 52932 | 12819.5 | 335518 | 8359.5 | 6836 | 12.7 |
| share-0-bridge | `partition` | `least` | 587884.5 | 28702 | 63850.5 | 17228 | 482615 | 12532 | 6837 | 14.5 |
| share-0-bridge | `partition` | `k3` | 488068.5 | 25001.5 | 63975.5 | 13974 | 390291.5 | 9610.5 | 6834 | 13.8 |
| share-0-bridge | `column` | `least` | 1192689 | 59843 | 88526.5 | 27785 | 1014634.5 | 17048 | 6836 | 16.9 |
| share-0-bridge | `column` | `k3` | 1073333.5 | 50638 | 85673 | 23882 | 865190.5 | 13959.5 | 6845 | 16.1 |
| share-0-bridge | `encoded` | `least` | 1580246 | 115303 | 151905 | 32878 | 1279407 | 22936 | 6834 | 22.9 |
| share-0-bridge | `encoded` | `k3` | 1207955 | 72257 | 122042.5 | 26231.5 | 912354 | 14450 | 6841 | 19.0 |
| share-50 | `separate` | `least` | 460808.5 | 21704 | 51683 | 14396 | 374411.5 | 9512.5 | 6848 | 15.0 |
| share-50 | `separate` | `k3` | 395987 | 22195 | 49264 | 10706.5 | 325215 | 7543 | 6851 | 14.0 |
| share-50 | `partition` | `least` | 469434.5 | 26152 | 51683 | 14396 | 378589.5 | 9512.5 | 6850 | 14.9 |
| share-50 | `partition` | `k3` | 398371 | 26843 | 49264 | 10706.5 | 328606.5 | 7543 | 6848 | 14.0 |
| share-50 | `column` | `least` | 651150.5 | 59132 | 68709 | 21669.5 | 503126.5 | 12609 | 6854 | 16.8 |
| share-50 | `column` | `k3` | 543855 | 59917 | 65737 | 15513.5 | 436868.5 | 9974 | 6841 | 15.1 |
| share-50 | `encoded` | `least` | 921729 | 113881 | 120103 | 25934.5 | 662308 | 17037 | 6842 | 21.8 |
| share-50 | `encoded` | `k3` | 720570 | 90374 | 92054 | 19679 | 538069 | 13665 | 6846 | 17.5 |
| share-50-bridge | `separate` | `least` | 519914.5 | 24215 | 57555.5 | 16659.5 | 422144 | 10809.5 | 6831 | 13.4 |
| share-50-bridge | `separate` | `k3` | 458198.5 | 24742 | 54191 | 12974.5 | 373651.5 | 8730 | 6832 | 13.2 |
| share-50-bridge | `partition` | `least` | 587535 | 28702 | 64061 | 17990 | 477758 | 12409 | 6836 | 14.2 |
| share-50-bridge | `partition` | `k3` | 543998.5 | 30231 | 62635.5 | 15186 | 447964.5 | 10939 | 6821 | 14.2 |
| share-50-bridge | `column` | `least` | 1211856.5 | 59843 | 88749.5 | 30327.5 | 1038347.5 | 17405 | 6834 | 16.4 |
| share-50-bridge | `column` | `k3` | 1127853.5 | 60631 | 88434.5 | 24363 | 921448.5 | 14974 | 6831 | 16.2 |
| share-50-bridge | `encoded` | `least` | 1475508.5 | 115303 | 155331 | 33843.5 | 1168952 | 20868 | 6839 | 21.5 |
| share-50-bridge | `encoded` | `k3` | 1269181 | 91515 | 128393 | 27320.5 | 932069.5 | 16525 | 6825 | 18.9 |
| share-100 | `separate` | `least` | 461757 | 21704 | 49512 | 15844.5 | 377788.5 | 9881.5 | 6833 | 13.7 |
| share-100 | `separate` | `k3` | 679393 | 29473 | 68382.5 | 19112 | 557890 | 13159 | 6840 | 16.4 |
| share-100 | `partition` | `least` | 470618 | 26152 | 49512 | 15844.5 | 382208.5 | 9881.5 | 6832 | 13.7 |
| share-100 | `partition` | `k3` | 691686.5 | 35668 | 68382.5 | 19112 | 564485 | 13159 | 6838 | 15.7 |
| share-100 | `column` | `least` | 653680 | 59132 | 66048 | 24549.5 | 507851 | 13103 | 6838 | 15.1 |
| share-100 | `column` | `k3` | 957215.5 | 79643 | 91457.5 | 28607.5 | 749847 | 17461 | 6830 | 18.1 |
| share-100 | `encoded` | `least` | 830696 | 113881 | 119012 | 26385 | 572098 | 14803 | 6830 | 18.8 |
| share-100 | `encoded` | `k3` | 1140398.5 | 128372 | 136844 | 30571.5 | 830396 | 19348 | 6841 | 20.6 |
| share-100-bridge | `separate` | `least` | 515305.5 | 24215 | 54901.5 | 18034.5 | 420456 | 11002.5 | 6845 | 13.9 |
| share-100-bridge | `separate` | `k3` | 739925 | 32020 | 73595 | 21270 | 606844 | 14307 | 6838 | 16.0 |
| share-100-bridge | `partition` | `least` | 591765 | 28702 | 62737.5 | 19389 | 478475 | 12535 | 6830 | 14.9 |
| share-100-bridge | `partition` | `k3` | 882459 | 39068 | 83838.5 | 23708 | 728404 | 17152 | 6842 | 17.4 |
| share-100-bridge | `column` | `least` | 1180625 | 59843 | 84710 | 33028 | 1000184 | 17453 | 6835 | 17.5 |
| share-100-bridge | `column` | `k3` | 1703850.5 | 80591 | 116541.5 | 38706 | 1453928 | 23722 | 6845 | 21.8 |
| share-100-bridge | `encoded` | `least` | 1336740.5 | 115303 | 153540 | 33729 | 1029887 | 18047 | 6834 | 22.1 |
| share-100-bridge | `encoded` | `k3` | 1866408 | 129993 | 178777.5 | 39443 | 1484969 | 24386 | 6826 | 24.4 |

- **Checking.** Between 69% and 86% of the sum of the median charges is
  for checking evidence.
- **Memory.** The median peaks lie between 6821 and 6854 kB, and no run
  at the operating point is above 7320 kB. They do not tell the arms apart.
- **Elapsed time.** It is that of the process of a run on a host that is
  not known to be quiet, and it decides nothing.

#### Least ceilings

The number of the 504 sources whose judgments an arm settles in every
repeat at a ceiling and at none below it.

| Ceiling | `separate`, `least` | `partition`, `least` | `column`, `least` | `encoded`, `least` | `separate`, `k3` | `partition`, `k3` | `column`, `k3` | `encoded`, `k3` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 32768 | 0 | 0 | 0 | 0 | 7 | 14 | 7 | 7 |
| 65536 | 0 | 0 | 0 | 0 | 2 | 2 | 7 | 7 |
| 131072 | 0 | 0 | 0 | 0 | 11 | 5 | 3 | 2 |
| 262144 | 73 | 63 | 4 | 0 | 107 | 104 | 81 | 33 |
| 524288 | 222 | 209 | 98 | 68 | 147 | 125 | 75 | 96 |
| 1048576 | 189 | 198 | 191 | 165 | 171 | 184 | 104 | 91 |
| 2097152 | 20 | 34 | 197 | 212 | 57 | 67 | 173 | 195 |
| 4194304 | 0 | 0 | 14 | 59 | 2 | 3 | 53 | 71 |
| 8388608 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 2 |

Every arm settles every judgment of every source at the operating point,
and no run stops there. Three cells need that ceiling to settle
everything: two of the encoded arm and one of the column arm, under `k3`.

#### Runs

The journal holds 178,174 lines: its first line, 177,408 runs that stand
and 765 runs that are discarded and published. No run is rejected, no
repeat is set aside, and no run or source is not measured. Every discarded
run reports a major page fault: 286 of the run alone, 472 of its load run
alone and 7 of both. No run needs more than six attempts. The work of the
four repeats of a cell at the operating point differs by at most 54 parts
in a million, and their steps are equal.

**Missing cells.** The record names 13 cells that no run fills: the
policies `least-t`, `fde`, `fde-t`, `k3-weak`, `lp` and `classical`, the
arms `small`, `independent` and `cooperating`, the layout `wide`, and the
controls `merged`, `explode` and `decorrelate`.

#### What the result does not show

- The sources come from one generator of accounts, each of 48 classes and
  24 things in a reading, with one bridge at most. The result does not
  state how often such accounts occur, and concludes nothing about
  accounts that people hold, about many bridges, or about more than eight
  readings.
- Work is retired user-mode instructions less those of the load run. It
  shows neither memory traffic nor waiting.
- `dropped` states that a technique does not save a tenth of the work of
  its baseline. For `one-theory` the tool reads no loss either: the cost
  is measured and lies inside its margin.
- `shared-operators` is judged with the selection by reading, and the
  result does not take the two apart.
- The 54 verdicts stand each on its own interval, with no correction for
  multiplicity.
- The result is that of one build of the engine. A layout can cost less or
  more under another.

## Run it

```sh
cargo build --release --locked
python3 -B study.py expect cases.txt cases.expect
python3 -B sources.py exhaustive tiny
python3 -B study.py check exhaustive 1000000 cases.txt tiny/*.txt
python3 -B study.py stop 40 cases.txt
python3 -B sources.py tuning tuning
python3 -B sources.py evaluation evaluation
python3 -B study.py answers least answers tuning/*.txt evaluation/*.txt
python3 -B record.py check tuning evaluation answers
python3 -B study.py pilot 5 4096,8192,16384,32768,65536,131072,262144,524288,1048576,2097152,4194304,8388608 answers results.jsonl tuning/*.txt
python3 -B study.py summary results.jsonl
python3 -B minimum.py results.jsonl
python3 -B minimum.py --trials 8000 --seed 7 --numbers 42,60,84,126 results.jsonl
```

`study.py` runs `target/release/indexed-readings`, or the program that
the environment variable `INDEXED_READINGS` names. The package takes the
reading of costs from the library of the
[first pilot](../withdrawal-pilot/README.md). `study.py pilot` needs
`perf` with permission to count the user-mode instructions of its own
processes. The oracle takes half a minute to three minutes on a source,
and `study.py answers` judges one after another. `record.py write` writes
what `record.py check` compares.
