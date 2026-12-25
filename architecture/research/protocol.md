# Registered protocol

Every study of the [research programme](research-programme.md) registers
its comparison here before a result is collected. The rules of
[experimental admission](experimental-admission.md) govern. This chapter
fixes the record of a case, the budget, the score and the decision. The
[scoring tool](../../tools/score.py) applies the rules, and its
[tests](../../tools/test_score.py) are the hand-worked cases below. The
rules stand whichever method wins.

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
| `splits` | The independent sources used for tuning and for evaluation. No source is in both |
| `costs` | What is charged, and in which units |
| `stop_rules` | When a run stops and what a stop means |
| `arms`, `techniques` | The four arms, and each technique that a run states as enabled or disabled |
| `encodings` | The faithful explicit encoding of a case that only the richer policy expresses |
| `missing_cells` | Each cell of policy and technique that cannot be run, with its reason |
| `answers` | The answers a response may assert |
| `judgments` | Each requested judgment with its source, contract, kind, question and oracle answer |
| `proposals` | Values proposed for the open fields. The tool reads none of them |
| `open` | The fields below that are not yet fixed |

A pilot measurement on the tuning split fixes the remaining fields.

| Field | Content |
|---|---|
| `host`, `versions` | The machine, its limits, the builds and the accounting edition |
| `grid` | The points at which every run is made. Each has a ceiling and may have a deadline |
| `operating_point` | The ceiling of the grid at which the endpoints are read |
| `endpoints` | The margin of the primary endpoint, the margin of the time endpoint and the equivalence band |
| `minimum_sources` | The least number of evaluation sources that a comparison needs |
| `replications` | The number of times each run is repeated |
| `run_order` | The order in which arms, sources and repeats are run |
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
withdrawal, so its cell for the technique is recorded as missing.

Every pilot field of the first record is open. The record proposes a
margin of five percentage points more settled judgments, a margin of ten
percent less time at equal verified coverage, and a minimum of thirty
sources. Its evaluation split holds four sources. They fix answers and
support no comparison, so a later version adds generated sources of each
family before a comparison is read.

## Budget

One total ceiling binds an investigation. It covers preparation,
admission, dispatch, every branch, abandoned work, evidence, checking,
replay on resume and delivery, under the
[resource envelope](../contracts/envelopes.md). The ceiling of a run of
this engine is in engine steps within one accounting edition. The
ceiling of a run of an outside system is in elapsed seconds. Every run
reports its elapsed time and its peak live bytes on the one host.

A point of the grid may also set a deadline in elapsed seconds. A
response delivered after it is late. The spend of a run is compared with
its ceiling and the delivery time of a response with the deadline, so a
late response and an overrun are separate events.

The grid runs from the first ceiling at which any arm settles a judgment
on the tuning split to the ceiling at which the best arm settles no more,
or to a hard cap. Each ceiling doubles the one before. The operating
point is one ceiling of the grid, chosen on the tuning split before the
evaluation split is run. Every point of the grid is run and reported.

## Score

A run is the output of one system on one source under one truth policy at
one point of the grid, in the schema `entailkit.run.v1`. It names the
case and its version, the system, the arm, the source, the policy, the
state of each technique, the ceiling, the deadline, the spend, the
elapsed time, the peak live bytes and the violations that the harness
observed. A run of this
engine names one of the four arms. A run of any other system names the
arm `outside` and is scored by the same rules.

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
3. A correct definitive response that no checker accepted is **raw
   output**. It is reported in its own column and settles nothing. The
   rule binds this engine as it binds an outside system.
4. A response delivered after the deadline is **late** and settles
   nothing, whatever its kind.
5. A run is **rejected** when it gives a definitive answer that the
   oracle contradicts, when it spends more than its ceiling, when it
   loses evidence that the grade requires or when it makes a transfer
   the record does not permit. A false answer rejects the run whether or
   not it was checked, whether or not it was late and whether or not
   another response to the same judgment was right. A rejected run
   settles nothing.
6. A definitive response that asserts an answer outside the record, or
   is of another kind than the judgment asks for, is invalid. A response
   whose evidence the checker refuses keeps its kind and is unchecked.
   So a wrong answer is never reclassified as invalid.
7. Conditional witnesses, refusals, invalid answers, late responses,
   wrong answers and unfinished work are counted separately and settle
   nothing. A refusal is never an error. It measures reach.

The hand-worked cases fix these rules.

| Case | Run | Result |
|---|---|---|
| Duplicate proof | Two checked proofs of the first of two judgments, and a conditional witness for the second | One of two settled |
| Missed deadline | A correct checked answer and a conditional witness, each delivered one second after the deadline, in a run within its ceiling | None settled. Two late. Not rejected |
| Correct negative | A checked answer that the atom is not entailed, where the oracle agrees | Settled |
| Wrong exclusion | A checked exclusion of an admissible rival, beside one correct answer | Rejected. None settled |
| Tie | The oracle names two cheapest tests | Naming both settles it. Naming one is a false definitive answer |
| Confident wrong answer | An arm of this engine answers `opposed` where the oracle says `supported` | Rejected, checked or not and late or not |
| Unchecked answer | A correct answer with no accepted evidence | Raw output. None settled |
| Overrun | A correct checked answer in a run that spent more than its ceiling | Rejected |
| Lost evidence | A correct checked answer in a run that lost required evidence | Rejected |
| Unreadable answer | An answer outside the record, or of the wrong kind | Invalid. Not rejected |
| Outside system | A correct answer of another system with no accepted evidence | Raw output. None settled |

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

A comparison reads one run of each arm on every evaluation source of one
truth policy, at the operating point. Where a run is repeated, the run
with the median elapsed time is the one read. The tool refuses a
comparison with a missing run, a run at another point, or fewer sources
than the minimum. The minimum is never below two, and the pilot fixes it
as the least number at which a simulation from the tuning split shows
that the interval covers the true difference within two percentage
points of its stated level.

The interval is a paired 95% percentile interval over those sources. The
sources are resampled with replacement ten thousand times by a fixed
generator in exact arithmetic, so one set of records gives one interval
on every host. The primary statistic is the mean over sources of the
candidate's settled fraction less the baseline's. The time statistic is
the candidate's total elapsed time over the baseline's.

- **Gain** on the primary endpoint: the whole interval of the difference
  lies above the margin, and the candidate settles less than the baseline
  on no more sources than the record tolerates.
- **Gain** on time: the whole interval of the ratio lies below one less
  the margin. Time is compared only where both arms settle the same
  number of judgments on every source. Otherwise the result is unequal
  coverage. The peak live bytes of each run are published beside it.
- **Loss**: the mirror image of a gain. The whole interval lies below
  the negated margin, or the whole ratio above one plus the margin.
- **Equivalence** on the primary endpoint: the whole interval of the
  difference lies inside the declared band.
- **Inconclusive**: every other interval. The baseline stays.
- **Rejected**: the candidate has a rejected run at the operating point.
  It forfeits the comparison.
- **Void**: the baseline has a rejected run and the candidate has none.
  The candidate gains nothing from it.

A bound equal to the margin decides nothing. Each result lists the
rejected runs of both arms. A rejection at another point of the grid is
published with that point and does not change the comparison.

The combination claim needs a gain of the cooperating arm over the
single, small and independent arms, and a loss when the exchange is
removed. Publish every planned comparison, with its losses, ties,
rejections and missing cells.

[Experimental admission](experimental-admission.md) · [Comparators and data](comparators.md)
