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

Every claim holds in one reading and names its source. Every judgment
names the reading it is made in and carries the four coordinates of
that reading, the claims it rests on and the bridges it crossed.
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
policy above it. A claim is stated in the engine scope of its source, a
request reads every source, and a withdrawal reads every source but one.
An engine scope therefore selects evidence, and it never stands for a
reading.

| Arm | Layout |
|---|---|
| `column` | One signed relation for all readings, with the reading as its first operand. A rule of each reading is one rule with a variable for the reading |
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
cross. A judgment of absence rests on no claim.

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
- A withdrawal **adds a mark** when support or opposition in a reading,
  or universal support or opposition over a family, is `no` before it
  and `yes` after it. Under `least-t` and `fde-t` this is not read,
  because a designation without opposition can begin to hold when a
  claim goes. The uncontested judgments are not read for the same
  reason. For a theory with default negation, opposition alone is read.

An arm fails on a wrong judgment, a foreign judgment or an added mark. A
control passes when one of the three rejects it under some policy.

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

`sources.py tuning` and `sources.py evaluation` write sources of
accounts. Each reading is an account of 48 classes and 24 things: a class
above each class, a class of each thing, and six pairs of classes that
are apart. Three rules hold in each reading. A thing in a class is in the
class above it. A thing in one class of a pair that is apart is not in
the other. A thing that is not in a class is in no class under it. A
reading keeps each statement of the common account with a stated chance
and draws it anew otherwise. A source has 2, 4 or 8 readings, a share of
0, 50 or 100 hundredths, and a seed. Under an odd seed the last reading
denies what it derives. Each source exists with and without one bridge,
which carries one supported atom into a reading that cannot derive it.
The tuning sources have the seeds 1 and 2, and the evaluation sources
the seeds 101 and 102.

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
same request. The resume derives nothing new. It proposes the evidence
of the answer again and has the kernel check it again, and the program
prints its steps as `again`. They are charged to no ceiling. Their share
of the steps of a run is the share that evidence and checking take, and
the rest is search.

## Procedure

1. **Qualification.** `study.py expect` compares the oracle with
   `cases.expect`. `study.py check exhaustive 1000000` compares every arm
   and every control with the oracle on `cases.txt` and on the 7168 tiny
   theories. `study.py stop 40` runs the arms on `cases.txt` under a
   ceiling that is too low.
2. **Answers.** `study.py answers least` writes the judgments of the
   oracle on each tuning source.
3. **Pilot.** `study.py pilot` runs each arm under the policies `least`
   and `k3` on each tuning source: once at each of the ceilings 2 to the
   power 20, 22 and 24, and five times at 2 to the power 27, with a load
   run beside each of the five. It then runs each arm once more at that
   ceiling as a split run.

The tuning sources were run while the arms were written, and those runs
chose the four ceilings. The oracle alone reads the evaluation sources.
No arm runs on one before the evaluation of the record.

## Rules fixed before the published run

- **Fault.** The pilot fails when a run gives a wrong judgment, a
  foreign judgment or an added mark at any ceiling.
- **Coverage.** A run settles a judgment when the judgment agrees with
  the oracle. A judgment left open at a ceiling counts against the
  coverage of the run and is no fault.
- **Measure.** The cost of an arm on a source under a policy is the
  median of its work over the five runs at the greatest ceiling. An arm
  that stops there has no cost on that source, and the tables count it.
  The ratio of a source is the cost of an arm over that of the separate
  arm.
- **Grid.** The pilot proposes the four ceilings as the grid of the
  record when the coverage of some arm differs between the least and the
  greatest of them.
- **Operating point.** The pilot proposes the least of the four ceilings
  at which the separate arm settles every judgment of every tuning
  source.
- **What the pilot does not decide.** A difference between the arms on
  tuning sources is no result. The record compares its techniques on the
  evaluation sources with the harness of the protocol.

## Results

The qualification passes. The oracle states each of the 72 judgments of
`cases.expect`. On `cases.txt` and the 7168 tiny theories, each of the
four arms gives 100383 judgments under each policy, and none is wrong,
foreign or an added mark. Every judgment agrees under `least-t`, `fde`,
`fde-t`, `k3` and `k3-weak`. Under `least` four are not evaluated, those
of the theory with default negation, and the rest agree. Under `lp`
42143 stay open and under `classical` 28254, the judgments that the
least valuation does not decide. The comparison rejects each control
under every policy but `fde-t`, which no shortcut can change. Under a
ceiling of 40 steps no arm decides a judgment wrongly.

[results.jsonl](results.jsonl) holds every run of the pilot on the 36
tuning sources. `study.py summary` prints the tables below from it. A
cell of a ratio states the median over the sources and the least and the
greatest ratio.

Judgments settled as the oracle states, by ceiling.

| Arm | Policy | 1048576 | 4194304 | 16777216 | 134217728 | Faults |
|---|---|---|---|---|---|---|
| column | least | 132 of 624 | 263 of 624 | 446 of 624 | 624 of 624 | 0 |
| column | k3 | 134 of 624 | 240 of 624 | 402 of 624 | 624 of 624 | 0 |
| partition | least | 619 of 624 | 624 of 624 | 624 of 624 | 624 of 624 | 0 |
| partition | k3 | 592 of 624 | 624 of 624 | 624 of 624 | 624 of 624 | 0 |
| encoded | least | 111 of 624 | 252 of 624 | 444 of 624 | 624 of 624 | 0 |
| encoded | k3 | 119 of 624 | 240 of 624 | 401 of 624 | 624 of 624 | 0 |
| separate | least | 622 of 624 | 624 of 624 | 624 of 624 | 624 of 624 | 0 |
| separate | k3 | 602 of 624 | 624 of 624 | 624 of 624 | 624 of 624 | 0 |

Steps of an arm over those of the separate arm at 134217728 steps, by readings.

| Policy | Arm | 2 | 4 | 8 |
|---|---|---|---|---|
| least | column | 4.105 (3.710 to 4.635) | 16.566 (15.302 to 18.904) | 64.579 (61.307 to 68.018) |
| least | partition | 1.049 (1.003 to 1.226) | 1.047 (1.011 to 1.148) | 1.061 (1.031 to 1.117) |
| least | encoded | 5.478 (4.264 to 7.162) | 20.566 (16.788 to 26.516) | 81.391 (64.656 to 97.708) |
| least | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |
| k3 | column | 4.623 (0.700 to 14.262) | 19.186 (15.453 to 38.192) | 70.697 (64.735 to 111.160) |
| k3 | partition | 1.006 (0.405 to 1.252) | 1.025 (0.909 to 1.298) | 1.052 (0.985 to 1.146) |
| k3 | encoded | 5.291 (0.700 to 16.334) | 21.307 (15.704 to 42.338) | 75.656 (67.660 to 117.872) |
| k3 | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |

Work of an arm over those of the separate arm at 134217728 steps, by readings.

| Policy | Arm | 2 | 4 | 8 |
|---|---|---|---|---|
| least | column | 1.560 (1.406 to 1.792) | 3.787 (3.335 to 4.159) | 11.187 (9.767 to 12.245) |
| least | partition | 0.929 (0.871 to 1.006) | 0.896 (0.838 to 0.942) | 0.878 (0.840 to 0.910) |
| least | encoded | 2.061 (1.730 to 2.290) | 5.132 (4.037 to 5.634) | 15.062 (11.301 to 16.146) |
| least | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |
| k3 | column | 1.509 (0.851 to 2.353) | 4.259 (2.350 to 4.820) | 12.322 (9.171 to 14.283) |
| k3 | partition | 0.836 (0.763 to 1.060) | 0.859 (0.779 to 0.991) | 0.860 (0.799 to 0.965) |
| k3 | encoded | 1.695 (0.857 to 2.696) | 4.929 (2.529 to 5.971) | 13.841 (9.731 to 15.963) |
| k3 | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |

Preparations of an arm over those of the separate arm at 134217728 steps, by readings.

| Policy | Arm | 2 | 4 | 8 |
|---|---|---|---|---|
| least | column | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) | 0.062 (0.062 to 0.062) |
| least | partition | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) | 0.062 (0.062 to 0.062) |
| least | encoded | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) | 0.062 (0.062 to 0.062) |
| least | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |
| k3 | column | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) | 0.062 (0.062 to 0.062) |
| k3 | partition | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) | 0.062 (0.062 to 0.062) |
| k3 | encoded | 0.250 (0.250 to 0.250) | 0.125 (0.125 to 0.125) | 0.062 (0.062 to 0.062) |
| k3 | separate | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) | 1.000 (1.000 to 1.000) |

Work under `k3` over work under `least`, by arm.

| Arm | Median | Sources |
|---|---|---|
| column | 0.889 | 36 |
| partition | 0.863 | 36 |
| encoded | 0.763 | 36 |
| separate | 0.899 | 36 |

Share of the steps that a resume of each completed attempt repeats, by readings.

| Arm | 2 | 4 | 8 |
|---|---|---|---|
| column | 0.927 | 0.966 | 0.983 |
| partition | 0.851 | 0.861 | 0.867 |
| encoded | 0.901 | 0.953 | 0.976 |
| separate | 0.853 | 0.856 | 0.860 |

### What the pilot shows

- **No arm is unsound.** No run at any ceiling gives a wrong judgment, a
  foreign judgment or an added mark, and every arm settles every
  judgment at the greatest ceiling. A disagreement between two readings
  is not reported as a contradiction in either under any layout.
- **The layout sets the cost.** The partition arm has a median of work
  below that of the separate arm at every number of readings, with one
  preparation in place of several. The
  column arm takes about as many times the steps of the separate arm as
  the square of the number of readings, and about 11 times its work at
  eight readings. The encoded arm costs more again.
- **The truth contract moves the cost less than the layout does.** The
  median of the work under `k3` over the work under `least` lies between
  0.763 and 0.899 by arm. Over single sources it runs from 0.313 to
  1.557.

### What the pilot shows of its own method

The cost of the column arm is a fact about this engine and not about
the layout. Two parts of the engine produce it, and an index led by the
reading removes neither.

- The engine selects the rules of a request by relation. In the column
  layout every reading shares one relation, so a request about one
  reading keeps the rules and the rows of all of them. In the partition
  layout it keeps those of one reading and of the readings that a bridge
  reaches.
- A judgment of absence rests on an interpretation, and the kernel
  checks a rule against an interpretation by loops over every row of
  each relation of its body. It does not seek by a bound operand. The
  reading is the first operand of the column layout, where the join of
  the search does seek by it, so the search is not the cost. The split
  runs state this: evidence and checking take 0.983 of the steps of the
  column arm at eight readings and 0.860 of those of the separate arm.

A kernel that seeks by the bound operands of a body atom, or a selection
by the reading of the request, would change the ratio of the column arm.
The pilot measures neither. The steps of an arm therefore rank layouts
on this engine alone, and the record does not present them as the cost
of a shared relation in general.

The ratio of steps of the column arm is about six times its ratio of
work at eight readings. Steps and work therefore rank the arms alike
and size the difference differently. The record reads the time endpoint
on work.

### What the pilot proposes for the record

- **Grid.** The four ceilings. The coverage of the column arm under
  `least` runs from 132 of 624 judgments at the least of them to 624 at
  the greatest.
- **Operating point.** 4194304 steps, the least of the four at which the
  separate arm settles every judgment of every tuning source.
- **Minimum of sources.** The ratios of work of the partition arm lie
  between 0.763 and 1.060 over the tuning sources. The record takes its
  minimum number of sources from a simulation over the ratios of each
  source, which the harness of the protocol runs.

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
python3 -B study.py pilot 5 1048576,4194304,16777216,134217728 answers results.jsonl tuning/*.txt
python3 -B study.py summary results.jsonl
```

The package takes the reading of costs from the library of the
[first pilot](../withdrawal-pilot/README.md). `study.py pilot` needs
`perf` with permission to count the user-mode instructions of its own
processes. The oracle takes minutes on a source of eight readings.
