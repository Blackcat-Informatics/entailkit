# Registered protocol

Every study of the [research programme](research-programme.md) registers
its comparison here before a result is collected. The rules of
[experimental admission](experimental-admission.md) govern. This chapter
fixes the record of a case, the budget, the score and the decision. The
[scoring tool](../../tools/score.py) applies the rules of the score and
the decision to the records it is given, and its
[tests](../../tools/test_score.py) are the hand-worked cases below.
[The last section](#what-the-tool-checks) lists the rules that bind the
harness and the published report instead. The rules stand whichever
method wins.

## The case record

A study states its cases in one versioned record with the schema
`entailkit.case.v1`. A change to any field makes a new version, and a
result names the version it was scored against.

| Field | Content |
|---|---|
| `operation` | The question each case asks |
| `truth_contract` | The exact semantics of each named contract: algebra, admissible valuations, designation, closure and negation |
| `policies` | The truth policies under which a run is made, each with the contracts it answers |
| `evidence_grade` | The evidence that settles a judgment |
| `oracle` | The independent source of each expected answer. No system under test supplies one |
| `transfers` | The judgments one logic may import from another |
| `permissions` | The sources, clocks and transport a run may use |
| `splits` | The independent sources used for tuning and for evaluation. No source is in both. Two sources are independent when no fact, rule or generator seed of one is drawn from the other. The split may name strata, each a list of evaluation sources fixed before the run |
| `costs` | What is charged, and in which units |
| `stop_rules` | When a run stops and what a stop means |
| `arms`, `techniques` | The four arms, and each technique that a run states as enabled or disabled |
| `encodings` | The faithful explicit encoding of a case that only the richer policy expresses |
| `missing_cells` | Each cell of policy, technique, arm and system that cannot be run, with its reason. The tool refuses a run of such a cell |
| `answers` | The answers a response may assert. A list of answers always states a tie |
| `judgments` | Each requested judgment with its source, contract, kind, question and oracle answer |
| `proposals` | Values proposed for the open fields. The tool reads none of them |
| `source_files` | The SHA-256 digest of each source that is a file, and the program that writes it. The tool reads none of them |
| `notes` | How each pilot field follows from the pilots, and each departure from a rule of a pilot or of experimental admission. The tool reads none of them |
| `open` | The fields below that are not yet fixed |

A pilot measurement on the tuning split fixes the remaining fields.

| Field | Content |
|---|---|
| `host`, `versions` | The machine, its limits, the builds and the accounting edition. A run names the build of its system, and both sides of a comparison run one build of a system |
| `grid` | The points at which every run is made. Each has a ceiling in engine steps, a ceiling in elapsed seconds for outside systems, and may have a deadline |
| `endpoints` | The margin of the primary endpoint, the margin of the time endpoint, the equivalence band, and the rule by which a technique is kept or dropped |
| `operating_point` | The ceiling of the grid at which the endpoints are read |
| `minimum_sources` | The least number of evaluation sources that a comparison needs |
| `replications` | The number of times each run is repeated |
| `run_order` | The order in which arms, sources and repeats are run, which runs are discarded and run again, and how a source that cannot be measured counts |
| `tolerated_regressions` | The number of sources on which a gaining arm may settle less than its baseline |
| `outside_methods` | Each outside system with its release or commit, flags, preprocessing, translation losses, and the test that shows it is set up as its authors intend |

Such a field is null exactly while the record lists it as open. The tool
refuses any other record, and it scores and compares nothing while a
field is open.

The [first record](case-signed-atom.json) asks what holds of a signed
ground atom before and after a scope is withdrawn. Its answers are
`supported`, `opposed`, `both` and `neither`. It holds two cases on new
information. Under signed rules a scope with an opposing claim leaves the
derived support in place, and the atom has both. Under the
[four-valued rule operator](https://arxiv.org/abs/2108.02587) the stored
fact disables the rule, and the atom is opposed. That contract defines no
withdrawal, and this engine has no evaluation under it, so both cells are
recorded as missing. The record names one logic and permits no transfer.
Its small, independent and cooperating arms would run the procedure of
the single arm, so they are recorded as missing and the record supports
no comparison between arms.

No pilot field of the record is open. Two pilots on the tuning split
fixed them: the [first](../../measurements/withdrawal-pilot/README.md)
chose retired instructions as the measure, and the
[second](../../measurements/withdrawal-regimes/README.md) fixed the
grid, the operating point, the ceilings in seconds and the minimum
number of sources. The margins are five percentage points more settled
judgments and ten percent less work at equal verified coverage. The
minimum is forty sources in a stratum, the more cautious of two numbers
that the simulation does not tell apart.

The evaluation split holds the four sources of the first version, which
fix answers, and five strata of a layered family that is written for
the test. The strata differ in the share of the claims that the
withdrawal removes: a sixteenth, a quarter, three eighths, a half and
all. Each holds forty sources and has an extended stratum of eighty. A
last stratum is registered for one slice of Wikidata, which has the
shape of data that people hold. It is empty in this version, and its
source and its rule are fixed in the record, so a later version adds
the file and changes no rule. One slice supports no comparison,
and until it is added the record concludes nothing about data that
people hold. Every question of a layered stratum depends on the
withdrawn scope: its answer before the withdrawal is supported, and one
derivation of it uses a withdrawn claim.

The record states beforehand how the technique that maintains an
attempt through a withdrawal is judged. In each layered stratum it is
kept on a gain in work, dropped when the whole interval of the ratio
lies above one less the margin, and not decided when the interval
contains that bound. The record also states what each other verdict of
the tool means for the technique. A stratum that is not decided is read
once more on its extended stratum, and both intervals are published.
The record measures the boundary between the shares at which the
technique is kept and those at which it is dropped, and gives each
pattern of kept, dropped and undecided shares exactly one form of
result. The stratum in which everything is withdrawn is the case in
which a rebuild should win. The version has one evaluation, whose build
is published before its first run. The outside method enters no
comparison, and its runs are published.

A family of our own making shows that a case exists, and one slice
shows one shape that people hold. Neither shows how often a shape
occurs. A comparison between logics needs a second logic with a
transfer, which no version of this record has.

The second record is
[case-indexed-readings.json](case-indexed-readings.json). Its operation
judges a formula in a reading that is indexed by world, standpoint, time
and path, and over a family of readings, under eight truth contracts.
Its sources are theories written by hand and generated sources of
accounts that agree in part, each with and without a bridge between two
readings. Its three techniques are three layouts of the readings in what
the engine reads, and its oracle is a program written from the
definitions that shares no code with them. The
[study](../../measurements/indexed-readings/README.md) states the
meaning, the layouts and the comparison. The record is in version 2. Its
pilot fields but the minimum number of sources are fixed on the tuning
split, which has 90 seeds, and its evaluation split has 126 seeds that
share no draw with it. Its six strata
are the shares 0, 50 and 100 of the common account, each with and without
a bridge. Its grid ends at its operating point, the least ceiling at which
every arm settles every tuning judgment and no run stops. Its load run
prepares nothing. The minimum is open, because the simulation asks for 84
sources in a stratum and each holds 42. No evaluation is made.

## Budget

One total ceiling binds an investigation. It covers dispatch, every
branch, abandoned work, evidence, checking and replay on resume, under
the [resource envelope](../contracts/envelopes.md). A record states
whether the ceiling of each of its systems also binds reading,
preparation, admission and delivery. The ceiling of a run of
this engine is in engine steps within one accounting edition. The
ceiling of a run of an outside system is in elapsed seconds. A point of
the grid states both, and a run is held to the one in the unit of its
system. Every run reports its elapsed time and its peak live bytes on
the one host.

The time endpoint reads **work**. The work of a run is its retired
instructions in user mode less its **load**. The load is the retired
instructions of a load run: the same program on the same source in the
same arm, which reads and prepares the source and makes no attempt. The
work leaves reading and preparation out, because a
[pilot](../../measurements/withdrawal-regimes/README.md) found that
they are more than half of the instructions of a run and are the same
in every arm. A record whose arms prepare different theories states a
load run that prepares nothing, so that preparation is part of the work.
The engine counts the steps of preparation against the
grant of its host and not against the investigation, so its step
ceiling does not bind them. Retired instructions do not show memory
traffic or waiting, so the elapsed time of every run is published
beside its work.

A point of the grid may also set a deadline in elapsed seconds. A
response delivered after it is late. The spend of a run is compared with
its ceiling and the delivery time of a response with the deadline, so a
late response and an overrun are separate events. No response is
delivered after the elapsed time of its run, and the spend of an outside
system is its elapsed time.

The grid runs from the first ceiling at which any arm settles a judgment
on the tuning sources that the record names for the grid, to the
ceiling at which the best arm settles no more, or to a hard cap. Each
ceiling doubles the one before. The operating
point is one ceiling of the grid, chosen on the tuning split before the
evaluation split is run. Every point of the grid is run and reported.

## Score

A run is the output of one system on one source under one truth policy at
one point of the grid, in the schema `entailkit.run.v2`. It names the
case and its version, the system and its build, the arm, the source,
the policy, the
state of each technique, the ceiling, the deadline, the spend, the
elapsed time, the retired instructions, the load, the peak live bytes
and the violations that the harness observed. A run of this
engine names one of the four arms. A run of any other system names the
arm `outside`, is pinned in `outside_methods` and is scored by the same
rules.

The judgments requested of a run are those of its source whose contract
belongs to its policy. Each response names its judgment, its kind, the
answer it asserts, the elapsed time at which it was delivered and whether
independent checking accepted it.

| Kind | Meaning |
|---|---|
| `decision` | The answer to the judgment, positive or negative |
| `counterexample` | A witness that refutes a universal claim |
| `certified-exclusion` | A candidate shown to be inadmissible |
| `optimum` | A minimum or maximum with its proof. A tie names every member |
| `conditional-witness` | An answer that holds under a stated assumption |
| `refusal` | The contract or the input is outside what the system supports |
| `invalid` | Output that cannot be read as a response |
| `unfinished` | No response when the run stopped |

The first four kinds are definitive. The rules are these.

1. Each requested judgment counts once. Two proofs of one answer earn one
   answer.
2. A judgment is **settled** when a definitive response of the kind the
   judgment asks for agrees with the oracle, was delivered by the
   deadline and was accepted by independent checking. The score is the
   settled judgments over all those requested. A judgment with no
   settling response stays in the denominator. Settled decisions,
   counterexamples, exclusions and optima are counted apart.
3. **Raw output** counts every correct definitive response, checked or
   not. **Verified yield** counts those that a checker accepted. The two
   are separate columns, and a response that no checker accepted settles
   nothing. The
   rule binds this engine as it binds an outside system.
4. A response delivered after the deadline is **late** and settles
   nothing, whatever its kind.
5. A run is **rejected** when it gives a definitive answer of any kind
   that the oracle contradicts, when it spends more than its ceiling, when it
   loses evidence that the grade requires or when it makes a transfer
   the record does not permit. A false answer rejects the run whether or
   not it was checked, whether or not it was late and whether or not
   another response to the same judgment was right. A rejected run
   settles nothing. False decisions, counterexamples, exclusions and
   optima are counted apart.
6. A definitive response that asserts an answer outside the record is
   invalid. So is one that agrees with the oracle and is of another kind
   than the judgment asks for. A response whose evidence the checker
   refuses keeps its kind and is unchecked. A refusal, an invalid
   response and unfinished work assert no answer, and the tool refuses a
   run in which one does. So a wrong answer is never reclassified.
7. Conditional witnesses, refusals, invalid answers, late responses,
   wrong answers and unfinished work are counted separately and settle
   nothing. A refusal is never an error. It measures reach.

The hand-worked cases fix these rules.

| Case | Run | Result |
|---|---|---|
| Duplicate proof | Two checked proofs of the first of two judgments, and a conditional witness for the second | One of two settled |
| Missed deadline | A correct checked answer and a conditional witness, each delivered one second after the deadline, in a run within its ceiling | None settled. Two late. Not rejected |
| False answer of another kind | A checked counterexample that asserts `opposed` where the oracle says `supported`, beside one correct answer | Rejected. None settled |
| Correct negative | A checked answer that the atom is not entailed, where the oracle agrees | Settled |
| Wrong exclusion | A checked exclusion of an admissible rival, beside one correct answer | Rejected. None settled |
| Tie | The oracle names two cheapest tests | Naming both settles it. Naming one is a false definitive answer |
| Confident wrong answer | An arm of this engine answers `opposed` where the oracle says `supported` | Rejected, checked or not and late or not |
| Unchecked answer | A correct answer with no accepted evidence | Raw output, no verified yield. None settled |
| Overrun | A correct checked answer in a run that spent more than its ceiling | Rejected. None settled of any kind |
| Lost evidence | A correct checked answer in a run that lost required evidence | Rejected |
| Unreadable answer | An answer outside the record, or a right answer of the wrong kind | Invalid. Not rejected |
| Outside system | A correct answer of a pinned system with no accepted evidence. A second run spends one second more than its ceiling in seconds | Raw output, none settled. The second run is rejected |
| Missing cell | A run of a cell that the record lists as missing | Refused |

## Arms and techniques

The [four arms](experimental-admission.md#separate-choice-from-interaction)
are single, small, independent and cooperating. Each has the same total
ceiling, output contract and scheduler. The selection rule of the single
and small arms is frozen on the tuning split.

Each technique is run enabled and disabled within each truth policy on
the common domain. The effect of the policy is the difference between the
two gains. A cell that cannot be run is recorded in `missing_cells` with
its reason. On a case only the richer policy can express, compare the
faithful explicit encoding that the record states, and report the
judgments it reaches separately from the time it takes.

## Outside methods

The [comparator record](comparators.md) states which systems may enter
and what each emits. The case record pins each one in `outside_methods`:
the release or commit, every build option and flag, the normal
preprocessing, each loss in translation, and the test which shows that
the system is set up as its authors intend. A system is pinned only when
a run of it is possible. Outside systems run only inside the
[certification boundary](../qualification/release-certification.md).
Their raw output and their independently verified yield are separate
columns.

## Decision

A comparison reads every repeat of each arm on every evaluation source
of one truth policy, at the operating point. Each side is one system and
arm in one state of each technique. The settled fraction of a source is
the least over its repeats, its time is the median over them, and a
rejection of any repeat is a rejection of the arm. The tool refuses a
comparison with a missing repeat, a run of any other source, a run at
another point, a side that mixes arms, or fewer sources than the
minimum. Each result names the case, its version, and the system, arm,
policy and techniques of both sides. The minimum is never below two, and the pilot fixes it
as the least number at which a simulation from the tuning split shows
that the interval covers the true value of its statistic within two
percentage points of its stated level.

A record may divide its evaluation split into strata, each a set of
sources of one shape, fixed before the run. A comparison is then read
within one stratum, on exactly its sources, and the minimum binds
within it. The tool refuses a comparison of such a record that names no
stratum. A stratum with fewer sources than the minimum supports no
comparison, and its runs are published source by source. Every stratum
is published.

A source that cannot be measured counts by the rule that the record
states in `run_order` before the run. No comparison is read with a
source or a repeat missing.

The interval is a paired 95% percentile interval over those sources. The
sources are resampled with replacement ten thousand times by a fixed
generator in exact arithmetic, so one set of records gives one interval
on every host. The primary statistic is the mean over sources of the
candidate's settled fraction less the baseline's. The time statistic is
the candidate's total work over the baseline's, where the work of a
source is the median over its repeats.

- **Gain** on the primary endpoint: the whole interval of the difference
  lies above the margin, and the candidate settles less than the baseline
  on no more sources than the record tolerates.
- **Gain** on time: the whole interval of the ratio lies below one less
  the margin. Time is compared only where every repeat of both arms
  settles the same judgments on every source. Otherwise the result is
  unequal coverage. Time is read only on the sources where they settle
  at least one judgment, so a refusal never measures speed. Where those
  sources are fewer than the minimum, the result is no coverage. The
  elapsed time and the peak live bytes of each run are published beside
  it.
- **Loss**: the mirror image of a gain. The whole interval lies below
  the negated margin, or the whole ratio above one plus the margin.
- **Equivalence** on the primary endpoint: the whole interval of the
  difference lies inside the declared band.
- **Inconclusive**: every other interval. The baseline stays.
- **Rejected**: the candidate has a rejected repeat at the operating point.
  It forfeits the comparison.
- **Void**: the baseline has a rejected repeat and the candidate has none.
  The candidate gains nothing from it.

A bound equal to the margin decides nothing. Each result lists the
rejected runs of both arms. A rejection at another point of the grid is
published with that point and does not change the comparison.

The combination claim needs a gain of the cooperating arm over the
single, small and independent arms, and a loss when the cooperating arm
runs with the exchange technique disabled and every other technique
unchanged. The tool reads the five sets of runs and reports the four
comparisons in full.

## What the tool checks

The tool checks a case record, scores a run, compares two arms on either
endpoint and tests the combination claim. It refuses a record or a run
that breaks its schema. These rules bind the harness and the published
report, and the tool does not check them.

- A change to any field of a record makes a new version.
- The grid is built as the budget section states, and every point is
  run and reported, with the rejections at each.
- The runs follow the registered order on the registered host and
  builds.
- The harness reports lost evidence and an unsound transfer as
  violations of the run.
- The simulation on the tuning split fixes the minimum number of
  sources.
- The selection rule of the single and small arms is frozen on the
  tuning split.
- Each technique is run enabled and disabled within each policy.
- Outside systems run only inside the certification boundary.
- The load of a run is measured by a load run as the budget section
  states.
- A run is discarded and run again, and a source that cannot be
  measured counts, as the record states.
- The elapsed time and the peak live bytes of each run are published
  beside a comparison of time.
- Every stratum of a record is published.
- A technique is kept or dropped by the rule that the record states in
  `endpoints`. The tool reports the interval and its own verdict, and
  the report applies the rule of the record to them.
- An extended stratum is read only as the record states.
- One evaluation is made of a version, on the registered host with one
  build.
- The effect of a policy is published as the difference between the two
  gains of a technique.
- Every planned comparison is published, with its losses, ties,
  rejections and missing cells.

[Experimental admission](experimental-admission.md) · [Comparators and data](comparators.md)
