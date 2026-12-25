# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Score a run against a registered case record and compare two arms.

The rules are those of architecture/research/protocol.md. A case record
fixes the requested judgments and the answer of the independent oracle
for each. A run record holds the responses of one arm under one total
ceiling.
"""

import json
from pathlib import Path
import sys

CASE_SCHEMA = "entailkit.case.v1"
RUN_SCHEMA = "entailkit.run.v1"
CASE_FIELDS = (
    "schema", "id", "version", "operation", "truth_contract", "evidence_grade", "oracle",
    "transfers", "permissions", "splits", "host", "versions", "costs", "stop_rules", "grid",
    "operating_point", "endpoints", "arms", "techniques", "comparators", "judgments", "open",
)
# A definitive response asserts the answer to its judgment.
DEFINITIVE = ("decision", "counterexample", "certified-exclusion", "optimum")
# The remaining kinds settle nothing. The order ranks what a judgment keeps.
PARTIAL = ("conditional-witness", "refusal", "invalid", "unfinished")
ARMS = ("single", "small", "independent", "cooperating")
RESAMPLES = 10_000
SEED = 0x9E3779B97F4A7C15
MASK = (1 << 64) - 1


class RecordError(ValueError):
    """A case record or a run record breaks its schema."""


def canonical(answer):
    """Return an answer in the form in which two answers are compared.

    A list states a tie between its members, so its order is not part of
    the answer.
    """
    if isinstance(answer, list):
        return ("tie", tuple(sorted(json.dumps(item, sort_keys=True) for item in answer)))
    return ("one", json.dumps(answer, sort_keys=True))


def check_case(case):
    """Raise a RecordError unless the case record is complete and consistent."""
    if not isinstance(case, dict) or case.get("schema") != CASE_SCHEMA:
        raise RecordError(f"a case record states the schema {CASE_SCHEMA}")
    missing = [field for field in CASE_FIELDS if field not in case]
    if missing:
        raise RecordError(f"the case record lacks {', '.join(missing)}")
    unknown = [field for field in case["open"] if field not in CASE_FIELDS]
    if unknown:
        raise RecordError(f"the open list names no field of the record: {', '.join(unknown)}")
    if sorted(case["arms"]) != sorted(ARMS):
        raise RecordError(f"the arms are {', '.join(ARMS)}")
    tuning, evaluation = set(case["splits"]["tuning"]), set(case["splits"]["evaluation"])
    if tuning & evaluation:
        raise RecordError(f"a source is in both splits: {', '.join(sorted(tuning & evaluation))}")
    seen = set()
    for judgment in case["judgments"]:
        for field in ("id", "source", "question", "answer"):
            if field not in judgment:
                raise RecordError(f"a judgment lacks {field}")
        if judgment["id"] in seen:
            raise RecordError(f"the judgment {judgment['id']} is requested twice")
        seen.add(judgment["id"])
        if judgment["source"] not in tuning | evaluation:
            raise RecordError(f"the judgment {judgment['id']} has a source in neither split")
    if not seen:
        raise RecordError("a case record requests at least one judgment")


def score(case, run):
    """Return the score of one run of one arm under one total ceiling.

    Each requested judgment counts once, and a judgment with no settling
    response stays in the denominator. A run is rejected when it spends
    more than its ceiling or gives a definitive answer that the oracle
    contradicts, whether or not that answer was checked.
    """
    check_case(case)
    if case["open"]:
        raise RecordError(f"nothing is scored while these fields are open: {', '.join(case['open'])}")
    if run.get("schema") != RUN_SCHEMA or run.get("case") != case["id"]:
        raise RecordError(f"a run record states the schema {RUN_SCHEMA} and the case {case['id']}")
    if run.get("arm") not in ARMS:
        raise RecordError(f"a run names one arm of {', '.join(ARMS)}")
    ceiling, spent = run["ceiling"], run["spent"]
    answers = {judgment["id"]: canonical(judgment["answer"]) for judgment in case["judgments"]}
    rejections = []
    if spent > ceiling:
        rejections.append(f"overrun: spent {spent} under a ceiling of {ceiling}")
    state = {identity: "unfinished" for identity in answers}
    for response in run["responses"]:
        identity, kind = response["judgment"], response["kind"]
        if identity not in answers:
            raise RecordError(f"a response answers {identity}, which the case does not request")
        if kind in PARTIAL:
            if state[identity] in PARTIAL and PARTIAL.index(kind) < PARTIAL.index(state[identity]):
                state[identity] = kind
            continue
        if kind not in DEFINITIVE:
            raise RecordError(f"a response has the unknown kind {kind}")
        if canonical(response["answer"]) != answers[identity]:
            rejections.append(f"false definitive answer to {identity}")
            continue
        if response["at"] > ceiling:
            reached = "late"
        elif response.get("checked") is True:
            reached = "verified"
        else:
            reached = "unverified"
        order = PARTIAL + ("late", "unverified", "verified")
        if order.index(reached) > order.index(state[identity]):
            state[identity] = reached
    counts = {name: 0 for name in ("verified", "unverified", "late") + PARTIAL}
    for reached in state.values():
        counts[reached] += 1
    requested = len(answers)
    rejected = bool(rejections)
    return {
        "case": case["id"],
        "arm": run["arm"],
        "ceiling": ceiling,
        "requested": requested,
        "raw": counts["verified"] + counts["unverified"],
        "verified": counts["verified"],
        "settled": 0 if rejected else counts["verified"],
        "fraction": 0.0 if rejected else counts["verified"] / requested,
        "counts": counts,
        "rejected": rejected,
        "rejections": rejections,
    }


def _stream(seed):
    """Yield the 64-bit values of the SplitMix generator."""
    state = seed
    while True:
        state = (state + 0x9E3779B97F4A7C15) & MASK
        mixed = state
        mixed = ((mixed ^ (mixed >> 30)) * 0xBF58476D1CE4E5B9) & MASK
        mixed = ((mixed ^ (mixed >> 27)) * 0x94D049BB133111EB) & MASK
        yield mixed ^ (mixed >> 31)


def interval(pairs, ratio=False):
    """Return the paired 95% interval of candidate against baseline.

    `pairs` maps each independent source to its (baseline, candidate)
    values. The statistic is the mean difference, or with `ratio` the sum
    of the candidate over the sum of the baseline. Sources are resampled
    with replacement by a fixed generator, so a record gives one interval
    on every host.
    """
    sources = sorted(pairs)
    if not sources:
        raise RecordError("an interval needs at least one source")

    def statistic(chosen):
        baseline = sum(pairs[source][0] for source in chosen)
        candidate = sum(pairs[source][1] for source in chosen)
        if ratio:
            if baseline <= 0:
                raise RecordError("a cost ratio needs a positive baseline cost")
            return candidate / baseline
        return (candidate - baseline) / len(chosen)

    values = _stream(SEED)
    draws = sorted(
        statistic([sources[next(values) % len(sources)] for _ in sources]) for _ in range(RESAMPLES)
    )
    return draws[int(0.025 * RESAMPLES)], statistic(sources), draws[int(0.975 * RESAMPLES) - 1]


def decide(low, high, margin, band=None, ratio=False):
    """Return the registered verdict for an interval.

    A gain needs the whole interval beyond the margin: above it for a
    difference in settled judgments, below one minus it for a cost ratio.
    Equivalence needs the whole interval inside the band. Every other
    interval is inconclusive and keeps the baseline.
    """
    if ratio:
        if high < 1 - margin:
            return "gain"
        if low > 1 + margin:
            return "loss"
        if band is not None and 1 - band < low and high < 1 + band:
            return "equivalent"
        return "inconclusive"
    if low > margin:
        return "gain"
    if high < -margin:
        return "loss"
    if band is not None and -band < low and high < band:
        return "equivalent"
    return "inconclusive"


def compare(case, baseline_runs, candidate_runs, margin):
    """Compare two arms on the primary endpoint over the evaluation split.

    Each argument maps a source of the evaluation split to that arm's run
    record for the source. A judgment is scored within its own source. A
    rejected candidate run forfeits the comparison.
    """
    by_source = {}
    for judgment in case["judgments"]:
        by_source.setdefault(judgment["source"], []).append(judgment)
    pairs, rejected = {}, []
    for source in case["splits"]["evaluation"]:
        part = dict(case, judgments=by_source.get(source, []))
        if not part["judgments"]:
            raise RecordError(f"the evaluation source {source} requests no judgment")
        baseline, candidate = score(part, baseline_runs[source]), score(part, candidate_runs[source])
        if candidate["rejected"]:
            rejected.append(source)
        pairs[source] = (baseline["fraction"], candidate["fraction"])
    low, point, high = interval(pairs)
    verdict = "rejected" if rejected else decide(low, high, margin)
    return {"low": low, "difference": point, "high": high, "verdict": verdict, "rejected": rejected}


def main(arguments):
    """Check a case record, or score a run record against one."""
    if len(arguments) == 2 and arguments[0] == "check":
        check_case(json.loads(Path(arguments[1]).read_text(encoding="utf-8")))
        return 0
    if len(arguments) == 3 and arguments[0] == "run":
        case, run = (json.loads(Path(path).read_text(encoding="utf-8")) for path in arguments[1:])
        print(json.dumps(score(case, run), indent=2))
        return 0
    raise SystemExit("usage: score.py check CASE.json | score.py run CASE.json RUN.json")


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except RecordError as error:
        raise SystemExit(str(error)) from error
