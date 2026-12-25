# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Score a run against a registered case record and compare two arms.

The rules are those of architecture/research/protocol.md. A case record
fixes the requested judgments and the answer of the independent oracle
for each. A run record holds the responses of one system on one source
under one point of the grid.
"""

from fractions import Fraction
import json
from math import isfinite, lcm
from pathlib import Path
import sys

CASE_SCHEMA = "entailkit.case.v1"
RUN_SCHEMA = "entailkit.run.v1"
# A field that a pilot fixes. It is null exactly while the record lists it as open.
PILOT_FIELDS = (
    "host", "versions", "grid", "operating_point", "endpoints", "minimum_sources",
    "replications", "run_order", "tolerated_regressions", "outside_methods",
)
CASE_FIELDS = (
    "schema", "id", "version", "operation", "truth_contract", "policies", "evidence_grade",
    "oracle", "transfers", "permissions", "splits", "costs", "stop_rules", "proposals", "arms",
    "techniques", "encodings", "missing_cells", "answers", "judgments", "open",
) + PILOT_FIELDS
RUN_FIELDS = (
    "schema", "case", "version", "system", "arm", "source", "policy", "techniques", "ceiling",
    "deadline", "spent", "time", "peak_bytes", "violations", "responses",
)
RESPONSE_FIELDS = ("judgment", "kind", "answer", "at", "checked")
# A definitive response asserts the answer to its judgment.
DEFINITIVE = ("decision", "counterexample", "certified-exclusion", "optimum")
# The remaining kinds assert nothing.
PARTIAL = ("conditional-witness", "refusal", "invalid", "unfinished")
# What a judgment keeps, from best to worst. A wrong answer overrides every other state.
STATES = ("verified", "unverified", "conditional-witness", "refusal", "late", "invalid", "unfinished")
ARMS = ("single", "small", "independent", "cooperating")
ENGINE = "entailkit"
OUTSIDE = "outside"
VIOLATIONS = ("lost-evidence", "unsound-transfer")
RESAMPLES = 10_000
SEED = 0x9E3779B97F4A7C15
MASK = (1 << 64) - 1


class RecordError(ValueError):
    """A case record or a run record breaks its schema."""


def canonical(answer):
    """Return an answer in the form in which two answers are compared.

    A list states a tie between its members, so its order is not part of
    the answer, and a tie of one member is that member.
    """
    if isinstance(answer, list):
        members = sorted({json.dumps(item, sort_keys=True) for item in answer})
        if len(members) != 1:
            return tuple(members)
        return (members[0],)
    return (json.dumps(answer, sort_keys=True),)


def quantity(record, field, what):
    """Return a finite number that is not negative, or raise a RecordError."""
    value = record.get(field)
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not isfinite(value) or value < 0:
        raise RecordError(f"{what} states {field} as a finite number that is not negative")
    return value


def rational(value, what):
    """Return a margin as an exact fraction above zero and below one."""
    try:
        fraction = Fraction(str(value))
    except (ValueError, ZeroDivisionError) as error:
        raise RecordError(f"{what} is a decimal number") from error
    if not 0 < fraction < 1:
        raise RecordError(f"{what} lies above zero and below one")
    return fraction


def check_case(case):
    """Raise a RecordError unless the case record is complete and consistent."""
    if not isinstance(case, dict) or case.get("schema") != CASE_SCHEMA:
        raise RecordError(f"a case record states the schema {CASE_SCHEMA}")
    missing = [field for field in CASE_FIELDS if field not in case]
    if missing:
        raise RecordError(f"the case record lacks {', '.join(missing)}")
    if isinstance(case["version"], bool) or not isinstance(case["version"], int) or case["version"] < 1:
        raise RecordError("the version of a case record is a whole number from one")
    unknown = [field for field in case["open"] if field not in PILOT_FIELDS]
    if unknown:
        raise RecordError(f"only a field that a pilot fixes may be open: {', '.join(unknown)}")
    for field in PILOT_FIELDS:
        if (case[field] is None) != (field in case["open"]):
            raise RecordError(f"{field} is null exactly while the record lists it as open")
    for field in CASE_FIELDS:
        if field not in PILOT_FIELDS and case[field] is None:
            raise RecordError(f"the case record states {field}")
    if sorted(case["arms"]) != sorted(ARMS):
        raise RecordError(f"the arms are {', '.join(ARMS)}")
    tuning, evaluation = set(case["splits"]["tuning"]), set(case["splits"]["evaluation"])
    if tuning & evaluation:
        raise RecordError(f"a source is in both splits: {', '.join(sorted(tuning & evaluation))}")
    for policy, contracts in case["policies"].items():
        if not contracts:
            raise RecordError(f"the policy {policy} names at least one contract")
        for contract in contracts:
            if contract not in case["truth_contract"]:
                raise RecordError(f"the policy {policy} names the unknown contract {contract}")
    allowed = {canonical(answer) for answer in case["answers"]}
    seen = set()
    for judgment in case["judgments"]:
        for field in ("id", "source", "contract", "kind", "question", "answer"):
            if field not in judgment:
                raise RecordError(f"a judgment lacks {field}")
        identity = judgment["id"]
        if identity in seen:
            raise RecordError(f"the judgment {identity} is requested twice")
        seen.add(identity)
        if judgment["source"] not in tuning | evaluation:
            raise RecordError(f"the judgment {identity} has a source in neither split")
        if judgment["contract"] not in case["truth_contract"]:
            raise RecordError(f"the judgment {identity} names an unknown contract")
        if judgment["kind"] not in DEFINITIVE:
            raise RecordError(f"the judgment {identity} is settled by one of {', '.join(DEFINITIVE)}")
        if not all((member,) in allowed for member in canonical(judgment["answer"])):
            raise RecordError(f"the answer of {identity} is not among the answers of the record")
    for source in tuning | evaluation:
        if not any(judgment["source"] == source for judgment in case["judgments"]):
            raise RecordError(f"the source {source} requests no judgment")
    if case["open"]:
        return
    if isinstance(case["minimum_sources"], bool) or not isinstance(case["minimum_sources"], int):
        raise RecordError("the minimum number of sources is a whole number")
    if case["minimum_sources"] < 2:
        raise RecordError("an interval needs at least two independent sources")
    ceilings = []
    for point in case["grid"]:
        ceilings.append(quantity(point, "ceiling", "a point of the grid"))
        if point.get("deadline") is not None:
            quantity(point, "deadline", "a point of the grid")
    if not ceilings or ceilings != sorted(set(ceilings)):
        raise RecordError("the grid lists distinct ceilings in rising order")
    if case["operating_point"] not in ceilings:
        raise RecordError("the operating point is one ceiling of the grid")
    rational(case["endpoints"].get("primary_margin"), "the margin of the primary endpoint")
    rational(case["endpoints"].get("time_margin"), "the margin of the time endpoint")
    if case["endpoints"].get("band") is not None:
        rational(case["endpoints"]["band"], "the equivalence band")
    for field, least in (("replications", 1), ("tolerated_regressions", 0)):
        if isinstance(case[field], bool) or not isinstance(case[field], int) or case[field] < least:
            raise RecordError(f"{field} is a whole number from {least}")


def check_run(case, run):
    """Raise a RecordError unless the run record fits the fixed case record."""
    check_case(case)
    if case["open"]:
        raise RecordError(f"nothing is scored while these fields are open: {', '.join(case['open'])}")
    if not isinstance(run, dict) or run.get("schema") != RUN_SCHEMA:
        raise RecordError(f"a run record states the schema {RUN_SCHEMA}")
    missing = [field for field in RUN_FIELDS if field not in run]
    if missing:
        raise RecordError(f"the run record lacks {', '.join(missing)}")
    if (run["case"], run["version"]) != (case["id"], case["version"]):
        raise RecordError(f"a run names the case {case['id']} at version {case['version']}")
    if (run["system"] == ENGINE) != (run["arm"] in ARMS) or run["arm"] not in ARMS + (OUTSIDE,):
        raise RecordError(f"a run of {ENGINE} names one arm of {', '.join(ARMS)}, and any other system the arm {OUTSIDE}")
    if run["source"] not in case["splits"]["tuning"] + case["splits"]["evaluation"]:
        raise RecordError(f"the run names the unknown source {run['source']}")
    if run["policy"] not in case["policies"]:
        raise RecordError(f"the run names the unknown policy {run['policy']}")
    if sorted(run["techniques"]) != sorted(case["techniques"]) or not all(
        isinstance(state, bool) for state in run["techniques"].values()
    ):
        raise RecordError("a run states each technique of the record as enabled or disabled")
    quantity(run, "spent", "a run")
    quantity(run, "time", "a run")
    quantity(run, "peak_bytes", "a run")
    point = {"ceiling": quantity(run, "ceiling", "a run"), "deadline": run["deadline"]}
    if not any((entry["ceiling"], entry.get("deadline")) == (point["ceiling"], point["deadline"]) for entry in case["grid"]):
        raise RecordError("the ceiling and the deadline of a run are one point of the grid")
    unknown = [violation for violation in run["violations"] if violation not in VIOLATIONS]
    if unknown:
        raise RecordError(f"a violation is one of {', '.join(VIOLATIONS)}")
    for response in run["responses"]:
        lacking = [field for field in RESPONSE_FIELDS if field not in response]
        if lacking:
            raise RecordError(f"a response lacks {', '.join(lacking)}")
        quantity(response, "at", "a response")
        if response["kind"] not in DEFINITIVE + PARTIAL:
            raise RecordError(f"a response has the unknown kind {response['kind']}")
        if not isinstance(response["checked"], bool):
            raise RecordError("a response states whether independent checking accepted it")


def score(case, run):
    """Return the score of one run on the judgments of its source and policy.

    The requested judgments are those of the source whose contract
    belongs to the policy of the run. Each counts once, and a judgment
    with no settling response stays in the denominator. A run is rejected when it spends
    more than its ceiling, gives a definitive answer that the oracle
    contradicts, checked or not and late or not, loses required evidence
    or makes an unsound transfer.
    """
    check_run(case, run)
    judgments = {
        judgment["id"]: judgment
        for judgment in case["judgments"]
        if judgment["source"] == run["source"] and judgment["contract"] in case["policies"][run["policy"]]
    }
    if not judgments:
        raise RecordError(f"the source {run['source']} requests no judgment under the policy {run['policy']}")
    allowed = {canonical(answer) for answer in case["answers"]}
    rejections = [f"{violation} reported by the harness" for violation in run["violations"]]
    if run["spent"] > run["ceiling"]:
        rejections.append(f"overrun: spent {run['spent']} under a ceiling of {run['ceiling']}")
    state = {identity: "unfinished" for identity in judgments}
    wrong, kinds = set(), {}
    for response in run["responses"]:
        identity, kind = response["judgment"], response["kind"]
        if identity not in judgments:
            raise RecordError(f"a response answers {identity}, which this source and policy do not request")
        late = run["deadline"] is not None and response["at"] > run["deadline"]
        reached = kind
        if kind in DEFINITIVE:
            answer = canonical(response["answer"])
            if kind != judgments[identity]["kind"] or not all((member,) in allowed for member in answer):
                # The response asserts nothing that the record can read.
                reached = "invalid"
            elif answer != canonical(judgments[identity]["answer"]):
                wrong.add(identity)
                continue
            else:
                reached = "verified" if response["checked"] else "unverified"
        if late and reached != "unfinished":
            reached = "late"
        if STATES.index(reached) < STATES.index(state[identity]):
            state[identity] = reached
            kinds[identity] = kind
    rejections.extend(f"false definitive answer to {identity}" for identity in sorted(wrong))
    counts = {name: 0 for name in STATES + ("wrong",)}
    settled_by_kind = {kind: 0 for kind in DEFINITIVE}
    for identity, reached in state.items():
        if identity in wrong:
            counts["wrong"] += 1
            continue
        counts[reached] += 1
        if reached == "verified":
            settled_by_kind[kinds[identity]] += 1
    rejected = bool(rejections)
    settled = 0 if rejected else counts["verified"]
    return {
        "case": case["id"],
        "version": case["version"],
        "system": run["system"],
        "arm": run["arm"],
        "source": run["source"],
        "policy": run["policy"],
        "techniques": run["techniques"],
        "ceiling": run["ceiling"],
        "requested": len(judgments),
        "raw": counts["verified"] + counts["unverified"],
        "verified": counts["verified"],
        "settled": settled,
        "fraction": [settled, len(judgments)],
        "settled_by_kind": settled_by_kind,
        "counts": counts,
        "time": run["time"],
        "peak_bytes": run["peak_bytes"],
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
    """Return the paired 95% interval of candidate against baseline, exactly.

    `pairs` maps each independent source to its (baseline, candidate)
    values. The statistic is the mean difference, or with `ratio` the sum
    of the candidate over the sum of the baseline. Sources are resampled
    with replacement by a fixed generator and the arithmetic is rational,
    so one set of records gives one interval on every host.
    """
    sources = sorted(pairs)
    if len(sources) < 2:
        raise RecordError("an interval needs at least two independent sources")
    exact = {source: (Fraction(pairs[source][0]), Fraction(pairs[source][1])) for source in sources}
    scale = lcm(*(value.denominator for pair in exact.values() for value in pair))
    whole = [(int(exact[source][0] * scale), int(exact[source][1] * scale)) for source in sources]

    def statistic(chosen):
        baseline = sum(whole[index][0] for index in chosen)
        candidate = sum(whole[index][1] for index in chosen)
        if ratio:
            if baseline <= 0:
                raise RecordError("a ratio needs a positive baseline in every resample")
            return Fraction(candidate, baseline)
        return Fraction(candidate - baseline, scale * len(chosen))

    values = _stream(SEED)
    count = len(sources)
    draws = sorted(statistic([next(values) % count for _ in range(count)]) for _ in range(RESAMPLES))
    return draws[int(0.025 * RESAMPLES)], statistic(range(count)), draws[int(0.975 * RESAMPLES) - 1]


def decide(low, high, margin, band=None, ratio=False):
    """Return the registered verdict for an interval.

    A gain needs the whole interval beyond the margin: above it for a
    difference in settled judgments, below one minus it for a ratio of
    times. A loss is the mirror image. Equivalence needs the whole
    interval inside the band. Every other interval is inconclusive and
    keeps the baseline.
    """
    centre = 1 if ratio else 0
    better = high < centre - margin if ratio else low > centre + margin
    worse = low > centre + margin if ratio else high < centre - margin
    if better:
        return "gain"
    if worse:
        return "loss"
    if band is not None and centre - band < low and high < centre + band:
        return "equivalent"
    return "inconclusive"


def _paired(case, baseline_runs, candidate_runs):
    """Score both arms at the operating point on every evaluation source."""
    check_case(case)
    if case["open"]:
        raise RecordError(f"nothing is compared while these fields are open: {', '.join(case['open'])}")
    policies = {
        run.get("policy") if isinstance(run, dict) else None
        for runs in (baseline_runs, candidate_runs)
        for run in runs.values()
    }
    if len(policies) != 1 or not policies <= set(case["policies"]):
        raise RecordError("every run of a comparison is under one truth policy of the record")
    contracts = case["policies"][policies.pop()]
    sources = [
        source
        for source in case["splits"]["evaluation"]
        if any(judgment["source"] == source and judgment["contract"] in contracts for judgment in case["judgments"])
    ]
    if len(sources) < case["minimum_sources"]:
        raise RecordError(f"the policy has fewer than {case['minimum_sources']} sources in the evaluation split")
    scores = {}
    for source in sources:
        pair = []
        for runs in (baseline_runs, candidate_runs):
            if source not in runs:
                raise RecordError(f"an arm has no run on the source {source}")
            run = runs[source]
            result = score(case, run)
            if (run["source"], run["ceiling"]) != (source, case["operating_point"]):
                raise RecordError(f"the run for {source} is read on that source at the operating point")
            pair.append(result)
        scores[source] = tuple(pair)
    return scores


def _report(scores, low, point, high, verdict):
    """Return a comparison with exact and rounded bounds and both arms' rejections."""
    rejected = {
        name: sorted(source for source, pair in scores.items() if pair[index]["rejected"])
        for index, name in enumerate(("baseline", "candidate"))
    }
    if rejected["candidate"]:
        verdict = "rejected"
    elif rejected["baseline"]:
        verdict = "void"
    return {
        "low": float(low), "point": float(point), "high": float(high),
        "exact": [str(low), str(point), str(high)],
        "verdict": verdict,
        "rejected": rejected,
    }


def compare(case, baseline_runs, candidate_runs):
    """Compare two arms on the primary endpoint over the evaluation split.

    Each argument maps a source of the evaluation split to that arm's run
    at the operating point. The margin and the band are those of the
    record. A candidate with a rejected run forfeits, and a comparison
    against a rejected baseline is void. A gain stands only while the
    candidate settles fewer judgments than the baseline on no more
    sources than the record tolerates.
    """
    scores = _paired(case, baseline_runs, candidate_runs)
    pairs = {source: tuple(Fraction(*result["fraction"]) for result in pair) for source, pair in scores.items()}
    low, point, high = interval(pairs)
    margin = rational(case["endpoints"]["primary_margin"], "the margin of the primary endpoint")
    band = case["endpoints"].get("band")
    band = None if band is None else rational(band, "the equivalence band")
    verdict = decide(low, high, margin, band)
    regressions = sorted(source for source, (baseline, candidate) in pairs.items() if candidate < baseline)
    if verdict == "gain" and len(regressions) > case["tolerated_regressions"]:
        verdict = "inconclusive"
    return dict(_report(scores, low, point, high, verdict), regressions=regressions)


def compare_time(case, baseline_runs, candidate_runs):
    """Compare the total time of two arms at equal verified coverage.

    The verdict is `unequal-coverage` unless both arms settle the same
    number of judgments on every source.
    """
    scores = _paired(case, baseline_runs, candidate_runs)
    pairs = {source: tuple(Fraction(str(result["time"])) for result in pair) for source, pair in scores.items()}
    low, point, high = interval(pairs, ratio=True)
    margin = rational(case["endpoints"]["time_margin"], "the margin of the time endpoint")
    verdict = decide(low, high, margin, ratio=True)
    if any(pair[0]["settled"] != pair[1]["settled"] for pair in scores.values()):
        verdict = "unequal-coverage"
    return _report(scores, low, point, high, verdict)


def combination(over_single, over_small, over_independent, exchange_removed):
    """Return whether four verdicts support the claim that exchange helps.

    The first three compare the cooperating arm with each other arm as
    the baseline. The last compares the cooperating arm with its exchange
    removed, as the candidate, against the cooperating arm.
    """
    return (over_single, over_small, over_independent, exchange_removed) == ("gain", "gain", "gain", "loss")


def main(arguments):
    """Check a case record, score a run record or compare two arms."""
    def load(path):
        return json.loads(Path(path).read_text(encoding="utf-8"))

    if len(arguments) == 2 and arguments[0] == "check":
        check_case(load(arguments[1]))
        return 0
    if len(arguments) == 3 and arguments[0] == "run":
        print(json.dumps(score(load(arguments[1]), load(arguments[2])), indent=2))
        return 0
    if len(arguments) == 3 and arguments[0] in ("compare", "compare-time"):
        runs = load(arguments[2])
        function = compare if arguments[0] == "compare" else compare_time
        print(json.dumps(function(load(arguments[1]), runs["baseline"], runs["candidate"]), indent=2))
        return 0
    raise SystemExit(
        "usage: score.py check CASE.json | score.py run CASE.json RUN.json | "
        "score.py compare CASE.json RUNS.json | score.py compare-time CASE.json RUNS.json"
    )


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except RecordError as error:
        raise SystemExit(str(error)) from error
