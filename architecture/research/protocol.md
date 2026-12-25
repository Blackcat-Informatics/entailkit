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
| `evidence_grade` | The evidence that settles a judgment |
| `oracle` | The independent source of each expected answer. No arm under test supplies one |
| `transfers` | The judgments one logic may import from another |
| `permissions` | The sources, clocks and transport an arm may use |
| `splits` | The independent sources used for tuning and for evaluation. No source is in both |
| `host`, `versions` | The machine, its limits, the builds and the accounting edition |
| `costs` | What is charged, and in which units |
| `stop_rules` | When an arm stops and what a stop means |
| `grid`, `operating_point` | The total ceilings and the one at which the primary endpoint is read |
| `endpoints` | The primary and cost endpoints, their margins and the interval method |
| `arms`, `techniques` | The four arms and each technique that is enabled and disabled |
| `comparators` | The outside methods, their pins and their translation losses |
| `judgments` | Each requested judgment with its source, contract, question and oracle answer |
| `open` | The fields not yet fixed |

Nothing is scored while a record lists an open field. The tool refuses
such a record.

The [first record](case-signed-atom.json) asks what holds of a signed
ground atom before and after a scope is withdrawn. Its answers are
`supported`, `opposed`, `both` and `neither`. It holds two cases on new
information. Under signed rules a new opposing fact leaves the derived
support in place, and the atom has both. Under the
[four-valued rule operator](https://arxiv.org/abs/2108.02587) the stored
fact disables the rule, and the atom is opposed. An arm that does not
implement a judgment's contract refuses it.

Its host, versions, grid, operating point and margins are open. A pilot
measurement on the tuning split fixes them, and the record takes a new
version when it does. The proposed margins are five percentage points
more settled judgments, and ten percent less total cost at equal verified
coverage.

## Budget

One total ceiling binds an investigation. It covers preparation,
admission, dispatch, every branch, abandoned work, evidence, checking,
replay on resume and delivery, under the
[resource envelope](../contracts/envelopes.md). Arms of this engine are
also compared in engine steps within one accounting edition. Arms that
include an outside system are compared on elapsed time, peak live bytes
and external spend on one host.

The grid runs from the first ceiling at which any arm settles a judgment
on the tuning split to the ceiling at which the best arm settles no more,
or to a hard cap. Each ceiling doubles the one before. The operating
point is one ceiling of the grid, chosen on the tuning split before the
evaluation split is run. Every ceiling of the grid is reported.

## Score

A run is the output of one arm on one source under one ceiling. Each
response names its judgment, its kind, the answer it asserts, the spend
at which it was delivered and whether independent checking accepted it.

| Kind | Meaning |
|---|---|
| `decision` | The answer to the judgment, positive or negative |
| `counterexample` | A witness that refutes a universal claim |
| `certified-exclusion` | A candidate shown to be inadmissible |
| `optimum` | A minimum or maximum with its proof. A tie names every member |
| `conditional-witness` | An answer that holds under a stated assumption |
| `refusal` | The contract or the input is outside what the arm supports |
| `invalid` | Malformed output, or evidence the checker refused |
| `unfinished` | No response by the ceiling |

The first four kinds are definitive. The rules are these.

1. Each requested judgment counts once. Two proofs of one answer earn one
   answer.
2. A judgment is **settled** when a definitive response agrees with the
   oracle, was delivered within the ceiling and was accepted by
   independent checking. The score is the settled judgments over all
   those requested. A judgment with no settling response stays in the
   denominator.
3. A correct definitive response that no checker accepted is **raw
   output**. It is reported in its own column and settles nothing. The
   rule binds this engine as it binds an outside system.
4. A response delivered after the ceiling is **late** and settles
   nothing.
5. A run is **rejected** when it gives a definitive answer that the
   oracle contradicts, checked or not, or when it spends more than its
   ceiling. A rejected run settles nothing, and an arm with a rejected
   run on the evaluation split forfeits the comparison.
6. Conditional witnesses, refusals, invalid answers and unfinished work
   are counted separately and settle nothing. A refusal is never an
   error. It measures reach.

The hand-worked cases fix these rules.

| Case | Run | Result |
|---|---|---|
| Duplicate proof | Two checked proofs of the first of two judgments, and a conditional witness for the second | One of two settled |
| Missed deadline | A correct checked answer delivered one unit after the ceiling | None settled. One late, one unfinished. Not rejected |
| Correct negative | A checked answer that the atom is not entailed, where the oracle agrees | Settled |
| Wrong exclusion | A checked exclusion of an admissible rival, beside one correct answer | Rejected. None settled |
| Tie | The oracle names two cheapest tests | Naming both settles it. Naming one is a false definitive answer |
| Confident wrong answer | An arm of this engine answers `opposed` where the oracle says `supported` | Rejected, whether or not the answer was checked |
| Unchecked answer | A correct answer with no accepted evidence | Raw output. None settled |
| Overrun | A correct checked answer in a run that spent more than its ceiling | Rejected |

## Arms and techniques

The [four arms](experimental-admission.md#separate-choice-from-interaction)
are single, small, independent and cooperating. Each has the same total
ceiling, output contract and scheduler. The selection rule of the single
and small arms is frozen on the tuning split.

Each technique is run enabled and disabled within each truth policy on
the common domain. The effect of the policy is the difference between the
two gains. A cell that cannot be run is reported as missing with its
reason. On a case only the richer policy can express, compare a faithful
explicit encoding and report the judgments it reaches separately from
the time it takes.

## Outside methods

The [comparator record](comparators.md) states which systems may enter
and what each emits. Pin the release or commit, every flag, the normal
preprocessing and each loss in translation. Outside systems run only
inside the [certification boundary](../qualification/release-certification.md).
Their raw output and their independently verified yield are separate
columns.

## Decision

The interval is a paired 95% percentile interval over the independent
sources of the evaluation split. The sources are resampled with
replacement ten thousand times by a fixed generator, so one set of
records gives one interval on every host.

- **Gain** on the primary endpoint: the whole interval of the difference
  in settled fraction lies above the margin.
- **Gain** on cost: the whole interval of the cost ratio lies below one
  minus the margin, at equal verified coverage and under the same memory
  ceiling.
- **Equivalence**: the whole interval lies inside the declared band.
- **Inconclusive**: every other interval. The baseline stays.

The combination claim needs a gain of the cooperating arm over the
single, small and independent arms, and a loss when the exchange is
removed. Publish every planned comparison, with its losses, ties,
rejections and missing cells.

[Experimental admission](experimental-admission.md) · [Comparators and data](comparators.md)
