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
The development sources have the seeds 1 and 2, the tuning sources the
seeds 11 and 12, and the evaluation sources the seeds 101 and 102. The
arms were written and changed against the development sources, which
are no sources of the record.

A seed draws one common account and, for each reading, one stream of
draws of its own. The 18 sources of one seed take all of them from it: a
reading of one number takes the same draws in every source of the seed
that has that reading, the share selects for each statement between the
common value and the reading's own, and the bridge adds one line. Under
an odd seed the denial goes to the last reading, so the claims of a
reading can differ between the numbers of readings though its draws are
the same. The sources of one seed are variations of the draws of that
seed. At a share of 0 a reading keeps no statement of the common
account, and its own draws are still those of the seed. The sources of
one seed are not independent in the sense of the protocol. The 36 tuning sources
are variations of the draws of two seeds, 11 and 12, and the 36
evaluation sources are variations of the draws of two, 101 and 102. A
count such as 10 of 12 sources, a median and a range over sources
describe variations of the draws of two seeds. The interval of the
protocol treats each source as independent, so it does not apply to the
36 evaluation sources.

A source of accounts requests one atom in every reading, one atom in
each of the first two readings, and two judgments over the family of all
readings: one atom, and the excluded middle of another. It requests them
before and after the withdrawal of one source of claims.

## Costs

A run of the program judges every request of every theory of one file in
one arm under one policy. One step ceiling holds for all attempts on a
theory, before and after the withdrawal together. The program prints the
steps, the attempts and the prepared theories of each theory, and its
elapsed time, peak resident size and major page faults. `perf stat`
counts its retired instructions in user mode.

The arms prepare different theories, so preparation is part of what an
arm costs. The load run of this study reads and admits the file,
prepares nothing and asks nothing. The work of a run is its instructions
less those of the load run.

A split run resumes each attempt that runs to its end once, under the
same request. The resume derives nothing new. It reads the rules and the
claims again, proposes the evidence of the answer again and has the
kernel check it again, and the program prints its steps as `again`.
They are charged to no ceiling. Their share of the steps of a run bounds
from above the share that evidence and checking take.

## Procedure

1. **Qualification.** `study.py expect` compares the oracle with
   `cases.expect`. `study.py check exhaustive 1000000` compares every
   arm, the arm `wide` and every control with the oracle on `cases.txt`
   and on the 7168 tiny theories. `study.py stop 40` runs the arms on
   `cases.txt` under a ceiling that is too low.
2. **Answers.** `study.py answers least` writes the judgments of the
   oracle on each tuning source.
3. **Pilot.** `study.py pilot` runs each arm under the policies `least`
   and `k3` on each tuning source: once at each ceiling that is a power
   of two from 2 to the power 12 to 2 to the power 21, and five times at
   2 to the power 22,
   with a load run beside each of the five. It then runs each arm once
   more at that ceiling as a split run, and the arm `wide` once under
   `least` at 2 to the power 27.

The development sources chose the greatest ceiling. The arms are
written and changed against the development sources alone. The oracle
alone reads the evaluation sources before the evaluation of the record.

The published pilot is the second run of these arms on the tuning
sources. The first ran at the six ceilings from 131072 to 4194304, and
every run that the two share has the same steps and the same settled
judgments. The least ceiling of the published pilot and its rules of
the policy, the gain and the grid are stated after that first run and
with its figures known. The rules of the fault, the coverage, the
measure, the bridge and the operating point are older than it.

A first pilot ran on the development sources with the column and
encoded arms in the layout of the arm `wide`. It reported that the
column arm takes about 65 times the steps of the separate arm at eight
readings and about 11 times its work. That figure is withdrawn. It
measured a request that selects the claims of every reading, which the
interface of the engine does not require, and not a shared relation.

## Rules of the published run

- **Fault.** The pilot fails when a run gives a wrong judgment, a
  foreign judgment or an added mark, or omits a judgment of the oracle,
  at any ceiling.
- **Coverage.** A run settles a judgment when the judgment agrees with
  the oracle. A judgment left open at a ceiling counts against the
  coverage of the run and is no fault.
- **Measure.** The cost of an arm on a source under a policy is the
  median of its work over the five runs at the greatest ceiling. An arm
  that stops there has no cost on that source, and the tables count it.
  The ratio of a source is the cost of an arm over that of the separate
  arm.
- **Bridge.** The effect of a bridge on an arm is its cost on a source
  with the bridge over its cost on the same source without it.
- **Policy.** The effect of the richer contract on an arm on a source
  is its cost under `k3` over its cost under `least`. Its cost dominates
  at a share of the common account when that ratio is above one on more
  than half of the sources of the share.
- **Gain.** The gain of a layout changes with the contract at a number
  of readings when the median, over the sources of that number, of the
  ratio of its arm to the separate arm under `k3` lies outside the range
  of those ratios under `least`.
- **Grid.** The pilot proposes the ceilings from the least at which any
  arm settles a judgment of a tuning source to the least at which every
  arm settles every judgment, each double the one before.
- **Operating point.** The pilot proposes the least ceiling at which the
  separate arm settles every judgment of every tuning source.
- **What the pilot does not decide.** A difference between the arms on
  tuning sources is no result. The record names 36 evaluation sources.
  The interval of the protocol does not apply to them, so a comparison
  of its techniques needs evaluation sources from more seeds.

## Results

The qualification passes. The oracle states each of the 72 judgments of
`cases.expect`. On `cases.txt` and the 7168 tiny theories, each of the
four arms and the arm `wide` gives 100383 judgments under each policy,
and none is wrong, foreign, missing or an added mark. Every judgment
agrees under `least-t`, `fde`, `fde-t`, `k3` and `k3-weak`. Under
`least` four are not evaluated, those of the theory with default
negation, and the rest agree. Under `lp` 42143 stay open and under
`classical` 28254, the judgments that the least valuation does not
decide. The comparison rejects each control under every policy but
`fde-t`, which no shortcut can change. Under a ceiling of 40 steps no
arm decides a judgment wrongly.

[results.jsonl](results.jsonl) holds every run of the pilot on the 36
tuning sources, which are variations of the draws of two seeds.
`study.py summary` prints the tables and the two sentences below from
it. A cell of a ratio states the median over the sources and the least
and the greatest ratio.

Judgments settled as the oracle states, by ceiling.

| Arm | Policy | 4096 | 8192 | 16384 | 32768 | 65536 | 131072 | 262144 | 524288 | 1048576 | 2097152 | 4194304 | Faults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| column | least | 0 of 624 | 0 of 624 | 0 of 624 | 0 of 624 | 40 of 624 | 85 of 624 | 194 of 624 | 364 of 624 | 526 of 624 | 624 of 624 | 624 of 624 | 0 |
| column | k3 | 0 of 624 | 28 of 624 | 96 of 624 | 124 of 624 | 136 of 624 | 191 of 624 | 245 of 624 | 367 of 624 | 516 of 624 | 617 of 624 | 624 of 624 | 0 |
| partition | least | 0 of 624 | 0 of 624 | 0 of 624 | 20 of 624 | 64 of 624 | 163 of 624 | 328 of 624 | 486 of 624 | 624 of 624 | 624 of 624 | 624 of 624 | 0 |
| partition | k3 | 0 of 624 | 96 of 624 | 110 of 624 | 136 of 624 | 164 of 624 | 212 of 624 | 335 of 624 | 500 of 624 | 603 of 624 | 624 of 624 | 624 of 624 | 0 |
| encoded | least | 0 of 624 | 0 of 624 | 0 of 624 | 0 of 624 | 34 of 624 | 72 of 624 | 159 of 624 | 325 of 624 | 460 of 624 | 614 of 624 | 624 of 624 | 0 |
| encoded | k3 | 0 of 624 | 28 of 624 | 96 of 624 | 124 of 624 | 136 of 624 | 183 of 624 | 232 of 624 | 344 of 624 | 500 of 624 | 604 of 624 | 624 of 624 | 0 |
| separate | least | 0 of 624 | 0 of 624 | 0 of 624 | 14 of 624 | 53 of 624 | 161 of 624 | 338 of 624 | 499 of 624 | 624 of 624 | 624 of 624 | 624 of 624 | 0 |
| separate | k3 | 0 of 624 | 48 of 624 | 56 of 624 | 80 of 624 | 145 of 624 | 215 of 624 | 339 of 624 | 514 of 624 | 614 of 624 | 624 of 624 | 624 of 624 | 0 |

Steps of an arm over those of the separate arm at 4194304 steps, by readings.

| Policy | Arm | 2 | 4 | 8 |
|---|---|---|---|---|
| least | column | 1.873 (1.338 to 2.816) | 1.822 (1.394 to 2.574) | 1.774 (1.515 to 2.218) |
| least | partition | 1.007 (0.979 to 1.222) | 1.036 (1.014 to 1.166) | 1.053 (1.038 to 1.124) |
| least | encoded | 2.401 (1.796 to 3.748) | 2.270 (1.790 to 3.204) | 2.331 (2.007 to 2.830) |
| least | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |
| k3 | column | 1.352 (0.385 to 3.784) | 1.461 (1.019 to 3.824) | 1.563 (1.434 to 3.008) |
| k3 | partition | 1.008 (0.247 to 1.267) | 1.032 (0.692 to 1.211) | 1.051 (0.945 to 1.138) |
| k3 | encoded | 1.628 (0.385 to 3.910) | 1.728 (1.081 to 3.927) | 1.838 (1.576 to 3.144) |
| k3 | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |

Work of an arm over those of the separate arm at 4194304 steps, by readings.

| Policy | Arm | 2 | 4 | 8 |
|---|---|---|---|---|
| least | column | 1.195 (1.080 to 1.436) | 1.212 (1.102 to 1.435) | 1.236 (1.169 to 1.378) |
| least | partition | 0.992 (0.988 to 1.098) | 1.003 (0.988 to 1.072) | 1.026 (1.015 to 1.069) |
| least | encoded | 1.521 (1.334 to 1.899) | 1.565 (1.396 to 1.820) | 1.670 (1.530 to 1.860) |
| least | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |
| k3 | column | 1.060 (0.881 to 1.491) | 1.124 (0.957 to 1.556) | 1.204 (1.085 to 1.437) |
| k3 | partition | 0.986 (0.809 to 1.138) | 0.999 (0.885 to 1.113) | 1.033 (0.959 to 1.104) |
| k3 | encoded | 1.198 (0.886 to 1.702) | 1.354 (0.997 to 1.676) | 1.479 (1.203 to 1.642) |
| k3 | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |

Preparations of an arm over those of the separate arm at 4194304 steps, by readings.

| Policy | Arm | 2 | 4 | 8 |
|---|---|---|---|---|
| least | column | 0.500 (0.500 to 0.500) | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) |
| least | partition | 0.500 (0.500 to 0.500) | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) |
| least | encoded | 0.500 (0.500 to 0.500) | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) |
| least | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |
| k3 | column | 0.500 (0.500 to 0.500) | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) |
| k3 | partition | 0.500 (0.500 to 0.500) | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) |
| k3 | encoded | 0.500 (0.500 to 0.500) | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) |
| k3 | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |

Work under `k3` over work under `least`, by arm.

| Arm | Median | Sources |
|---|---|---|
| column | 0.907 | 36 |
| partition | 0.917 | 36 |
| encoded | 0.760 | 36 |
| separate | 0.917 | 36 |

Work under `k3` over work under `least`, by the share of the common account.

| Arm | 0 | 50 | 100 |
|---|---|---|---|
| column | 0.857, 0 of 12 above one | 0.806, 2 of 12 above one | 1.254, 10 of 12 above one |
| partition | 0.833, 0 of 12 above one | 0.827, 2 of 12 above one | 1.235, 10 of 12 above one |
| encoded | 0.719, 0 of 12 above one | 0.715, 1 of 12 above one | 1.178, 10 of 12 above one |
| separate | 0.834, 0 of 12 above one | 0.835, 2 of 12 above one | 1.204, 10 of 12 above one |

Median ratio to the separate arm under `k3` against the range under `least`, by readings.

| Arm | 2 | 4 | 8 |
|---|---|---|---|
| column | 1.060 outside 1.080 to 1.436 | 1.124 inside 1.102 to 1.435 | 1.204 inside 1.169 to 1.378 |
| partition | 0.986 outside 0.988 to 1.098 | 0.999 inside 0.988 to 1.072 | 1.033 inside 1.015 to 1.069 |
| encoded | 1.198 outside 1.334 to 1.899 | 1.354 outside 1.396 to 1.820 | 1.479 outside 1.530 to 1.860 |

Steps and work order the four arms alike on 48 of 72 sources and policies.
The load is 0.011 to 0.024 of the instructions of a run of the separate arm.

Share of the steps that a resume of each completed attempt repeats, by readings.

| Arm | 2 | 4 | 8 |
|---|---|---|---|
| column | 0.876 | 0.857 | 0.805 |
| partition | 0.855 | 0.862 | 0.865 |
| encoded | 0.834 | 0.795 | 0.718 |
| separate | 0.855 | 0.858 | 0.859 |

One run that selects every reading over the column arm under `least`, by readings.

| Cost | 2 | 4 | 8 |
|---|---|---|---|
| Steps | 2.478 (1.374 to 3.500) | 9.401 (5.740 to 12.470) | 36.953 (27.214 to 43.799) |
| Work | 1.464 (1.177 to 1.790) | 3.465 (2.895 to 4.119) | 10.235 (9.161 to 11.468) |

Work on a source with its bridge over work on the same source without it.

| Policy | Arm | Ratio | Pairs |
|---|---|---|---|
| least | column | 1.287 (1.150 to 1.472) | 18 |
| least | partition | 1.144 (1.080 to 1.232) | 18 |
| least | encoded | 1.256 (1.125 to 1.445) | 18 |
| least | separate | 1.072 (1.038 to 1.152) | 18 |
| k3 | column | 1.249 (1.032 to 1.654) | 18 |
| k3 | partition | 1.105 (1.015 to 1.275) | 18 |
| k3 | encoded | 1.222 (1.031 to 1.591) | 18 |
| k3 | separate | 1.086 (1.031 to 1.266) | 18 |

### What the pilot shows

- **No run shows a fault.** No run of the pilot at any ceiling gives a
  wrong judgment, a foreign judgment, a missing judgment or an added
  mark, and every arm settles every judgment at the greatest ceiling. A
  disagreement between two readings is not reported as a contradiction
  in either under any layout.
- **The partition arm takes about the work of the separate arm.** Under
  `least` it has a median of work of 0.99 to 1.03 times that of the
  separate arm, with one preparation in place of several. The column arm
  has 1.20 to 1.24 times and the encoded arm 1.52 to 1.67 times. These
  are medians over variations of the draws of two seeds.
- **The selection by reading is what keeps the column arm close.** The
  run that selects every reading takes a median of 37 times the steps of
  the column arm at eight readings and 10 times its work.
- **A bridge costs each arm some work.** The median of the work with the
  bridge over the work without it is 1.07 for the separate arm, 1.14 for
  the partition arm, 1.26 for the encoded arm and 1.29 for the column
  arm under `least`, and under `k3` it lies within 0.04 of these. The 18
  pairs are variations of the draws of two seeds.
- **The cost of the richer contract dominates at a share of 100.** There
  the work under `k3` is above the work under `least` on 10 of 12
  sources in every arm, with a median of 1.18 to 1.25. At the shares 0
  and 50 it is above on 2 of 12 sources at most, with a median of 0.72
  to 0.86. A ratio under one is not a saving at equal answers. The two
  contracts differ in a judgment only where the oracle states that `k3`
  finds no valuation, and they do so on all 12 sources of each of those
  shares, in 124 of 208 judgments at a share of 0 and 120 of 208 at a
  share of 50. At a share of 100 they differ in 40 of 208 judgments, all
  on the 6 sources of the seed 11. On the 6 sources of the seed 12 the
  answers are equal, and the work under `k3` is 1.18 to 1.36 times that
  under `least` on each source in each arm. These counts are over
  variations of the draws of two seeds.
- **Some medians under `k3` lie below the range under `least`.** The
  median of the encoded arm lies below it by 0.136 at two readings,
  0.042 at four and 0.051 at eight. At two readings the median of the
  column arm lies below it by 0.020 and that of the partition arm by
  0.002. The medians of the column arm and the partition arm lie inside
  their ranges at four and eight. The rule of the gain counts each cell
  outside its range as a change. Every median and range here is over
  variations of the draws of two seeds, so the pilot does not decide
  whether the contract changes the gain of a layout. Deciding it needs
  evaluation sources from more seeds.

### What the pilot shows of its own method

- Steps and work order the four arms alike on 48 of 72 sources and
  policies. They differ where two arms are close: the partition arm has
  more steps than the separate arm and less work at two readings. At
  eight readings under `least` the column arm has 1.77 times the steps
  of the separate arm and 1.24 times its work. The record reads the time
  endpoint on work.
- The load run is 0.011 to 0.024 of the instructions of a run of the
  separate arm, so the work is almost the whole run, preparation
  included.
- The accounts have one bridge at most and requests in two readings and
  over the whole family. A source with many bridges between many
  readings makes the selection by reading keep more, and no tuning
  source measures that.
- The ratios come from sources of one generator, with two seeds among
  the tuning sources. They show that a case exists and not how often a
  shape occurs, nor how a ratio varies from one seed to another.

### What the pilot proposes for the record

- **Grid.** The ten ceilings from 8192 to 4194304. No arm settles a
  judgment at 4096. At 8192 each arm settles some under `k3`, and at
  4194304 every arm settles every judgment.
- **Operating point.** 2097152 steps, the least ceiling at which the
  separate arm settles every judgment of every tuning source. The
  column arm leaves 7 judgments open there under `k3` and the encoded
  arm 10 under `least` and 20 under `k3`.
- **Minimum of sources.** The ratios of work of the partition arm to the
  separate arm lie between 0.81 and 1.14 over the tuning sources. The
  record takes its minimum number of sources from a simulation over the
  ratios of each source, which the harness of the protocol runs. The
  tuning sources are variations of the draws of two seeds, so a
  simulation that resamples them as independent sources does not measure
  the variation from one seed to another.

The record keeps these fields open until that harness reads them.

## Run it

```sh
cargo build --release --locked
python3 -B study.py expect cases.txt cases.expect
python3 -B sources.py exhaustive tiny
python3 -B study.py check exhaustive 1000000 cases.txt tiny/*.txt
python3 -B study.py stop 40 cases.txt
python3 -B sources.py tuning tuning
python3 -B study.py answers least answers tuning/*.txt
python3 -B study.py pilot 5 4096,8192,16384,32768,65536,131072,262144,524288,1048576,2097152,4194304 answers results.jsonl tuning/*.txt
python3 -B study.py summary results.jsonl
```

`study.py` runs `target/release/indexed-readings`, or the program that
the environment variable `INDEXED_READINGS` names. The package takes the
reading of costs from the library of the
[first pilot](../withdrawal-pilot/README.md). `study.py pilot` needs
`perf` with permission to count the user-mode instructions of its own
processes. The oracle takes minutes on a source of eight readings.
