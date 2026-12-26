# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Score a run against a registered case record and compare two arms.

The rules are those of architecture/research/protocol.md. A case record
fixes the requested judgments and the answer of the independent oracle
for each. A run record holds the responses of one system on one source
under one point of the grid, with its elapsed time, its peak live bytes,
its retired instructions and those of its load run. The load run is the
same program reading and preparing the same source and making no attempt.
"""

from fractions import Fraction
import json
from math import isfinite, lcm
from pathlib import Path
import sys

CASE_SCHEMA = "entailkit.case.v1"
RUN_SCHEMA = "entailkit.run.v2"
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
    "schema", "case", "version", "system", "build", "arm", "source", "policy", "techniques", "ceiling",
    "deadline", "spent", "time", "peak_bytes", "instructions", "load", "violations", "responses",
)
RESPONSE_FIELDS = ("judgment", "kind", "answer", "at", "checked")
JUDGMENT_FIELDS = ("id", "source", "contract", "kind", "question", "answer")
OUTSIDE_FIELDS = ("system", "pin", "options", "preprocessing", "losses", "setup_test")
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
# No quantity of a record reaches this bound.
LIMIT = 1 << 63
# What every run of one side of a comparison shares.
CELL = ("system", "build", "arm", "policy", "techniques")


class RecordError(ValueError):
    """A case record or a run record breaks its schema."""


def typed(record, field, kind, what):
    """Return a field of the stated type, or raise a RecordError."""
    if not isinstance(record, dict):
        raise RecordError(f"{what} is an object")
    value = record.get(field)
    if not isinstance(value, kind) or isinstance(value, bool) and kind is not bool:
        raise RecordError(f"{what} states {field} as {kind.__name__}")
    return value


def names(value, what):
    """Return a list of distinct names, or raise a RecordError."""
    if not isinstance(value, list) or not all(isinstance(item, str) and item for item in value):
        raise RecordError(f"{what} is a list of names")
    if len(set(value)) != len(value):
        raise RecordError(f"{what} names nothing twice")
    return value


def canonical(answer):
    """Return an answer in the form in which two answers are compared.

    A list always states a tie between its members, so its order is not
    part of the answer, and a tie of one member is that member.
    """
    members = answer if isinstance(answer, list) else [answer]
    return tuple(sorted({json.dumps(item, sort_keys=True) for item in members}))


def quantity(record, field, what):
    """Return a finite number that is not negative, or raise a RecordError."""
    value = record.get(field) if isinstance(record, dict) else None
    if isinstance(value, bool) or not isinstance(value, (int, float)) or value < 0:
        raise RecordError(f"{what} states {field} as a finite number that is not negative")
    if isinstance(value, float) and not isfinite(value) or value >= LIMIT:
        raise RecordError(f"{what} states {field} as a finite number that is not negative")
    return value


def whole(record, field, least, what):
    """Return a whole number from `least`, or raise a RecordError."""
    value = typed(record, field, int, what)
    if value < least:
        raise RecordError(f"{what} states {field} as a whole number from {least}")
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


def _check_fixed(case):
    """Check the fields of a case record that no pilot fixes."""
    what = "the case record"
    whole(case, "version", 1, what)
    typed(case, "id", str, what)
    if sorted(names(case["arms"], "the arms")) != sorted(ARMS):
        raise RecordError(f"the arms are {', '.join(ARMS)}")
    contracts = typed(case, "truth_contract", dict, what)
    techniques = typed(case, "techniques", dict, what)
    splits = typed(case, "splits", dict, what)
    tuning = names(splits.get("tuning"), "the tuning split")
    evaluation = names(splits.get("evaluation"), "the evaluation split")
    if set(tuning) & set(evaluation):
        raise RecordError(f"a source is in both splits: {', '.join(sorted(set(tuning) & set(evaluation)))}")
    if "strata" in splits:
        for stratum, members in typed(splits, "strata", dict, "the splits").items():
            # A stratum may be registered before its sources exist. It is then empty and supports no comparison.
            names(members, f"the stratum {stratum}")
            if not set(members) <= set(evaluation):
                raise RecordError(f"the stratum {stratum} names a source outside the evaluation split")
    for policy, answered in typed(case, "policies", dict, what).items():
        if not names(answered, f"the policy {policy}"):
            raise RecordError(f"the policy {policy} names at least one contract")
        if not set(answered) <= set(contracts):
            raise RecordError(f"the policy {policy} names an unknown contract")
    for cell in typed(case, "missing_cells", list, what):
        if not isinstance(cell, dict) or not isinstance(cell.get("reason"), str) or len(cell) < 2:
            raise RecordError("a missing cell names what is missing and states its reason")
        known = {"policy": case["policies"], "technique": techniques, "arm": ARMS, "system": None}
        for field, value in cell.items():
            if field != "reason" and (field not in known or not isinstance(value, str)):
                raise RecordError("a missing cell names a policy, a technique, an arm or a system")
            if field != "reason" and known[field] is not None and value not in known[field]:
                raise RecordError(f"a missing cell names the unknown {field} {value}")
    allowed = {canonical(answer) for answer in typed(case, "answers", list, what)}
    seen = set()
    for judgment in typed(case, "judgments", list, what):
        for field in JUDGMENT_FIELDS:
            if not isinstance(judgment, dict) or field not in judgment:
                raise RecordError(f"a judgment lacks {field}")
        identity = typed(judgment, "id", str, "a judgment")
        if identity in seen:
            raise RecordError(f"the judgment {identity} is requested twice")
        seen.add(identity)
        if judgment["source"] not in tuning + evaluation:
            raise RecordError(f"the judgment {identity} has a source in neither split")
        if typed(judgment, "contract", str, "a judgment") not in contracts:
            raise RecordError(f"the judgment {identity} names an unknown contract")
        if judgment["kind"] not in DEFINITIVE:
            raise RecordError(f"the judgment {identity} is settled by one of {', '.join(DEFINITIVE)}")
        expected = canonical(judgment["answer"])
        if not expected or not all((member,) in allowed for member in expected):
            raise RecordError(f"the answer of {identity} is not among the answers of the record")
    for source in tuning + evaluation:
        if not any(judgment["source"] == source for judgment in case["judgments"]):
            raise RecordError(f"the source {source} requests no judgment")


def _check_pilot(case):
    """Check the fields of a case record that a pilot has fixed."""
    what = "the case record"
    if whole(case, "minimum_sources", 0, what) < 2:
        raise RecordError("an interval needs at least two independent sources")
    whole(case, "replications", 1, what)
    whole(case, "tolerated_regressions", 0, what)
    systems = []
    for method in typed(case, "outside_methods", list, what):
        for field in OUTSIDE_FIELDS:
            if not typed(method, field, str, "an outside method"):
                raise RecordError(f"an outside method states its {field}")
        systems.append(method["system"])
    if ENGINE in names(systems, "the outside methods"):
        raise RecordError(f"{ENGINE} is no outside method")
    for column in ("ceiling", "outside_ceiling"):
        ceilings = []
        for point in typed(case, "grid", list, what):
            if column == "ceiling" or systems:
                ceilings.append(quantity(point, column, "a point of the grid"))
            if not isinstance(point, dict) or point.get("deadline") is not None:
                quantity(point, "deadline", "a point of the grid")
        if column == "ceiling" and not ceilings or ceilings != sorted(set(ceilings)):
            raise RecordError("the grid lists distinct ceilings in rising order")
    if case["operating_point"] not in [point["ceiling"] for point in case["grid"]]:
        raise RecordError("the operating point is one ceiling of the grid")
    endpoints = typed(case, "endpoints", dict, what)
    rational(endpoints.get("primary_margin"), "the margin of the primary endpoint")
    rational(endpoints.get("time_margin"), "the margin of the time endpoint")
    if endpoints.get("band") is not None:
        rational(endpoints["band"], "the equivalence band")


def check_case(case):
    """Raise a RecordError unless the case record is complete and consistent."""
    if not isinstance(case, dict) or case.get("schema") != CASE_SCHEMA:
        raise RecordError(f"a case record states the schema {CASE_SCHEMA}")
    missing = [field for field in CASE_FIELDS if field not in case]
    if missing:
        raise RecordError(f"the case record lacks {', '.join(missing)}")
    unknown = [field for field in names(case["open"], "the open fields") if field not in PILOT_FIELDS]
    if unknown:
        raise RecordError(f"only a field that a pilot fixes may be open: {', '.join(unknown)}")
    for field in PILOT_FIELDS:
        if (case[field] is None) != (field in case["open"]):
            raise RecordError(f"{field} is null exactly while the record lists it as open")
    for field in CASE_FIELDS:
        if field not in PILOT_FIELDS and case[field] is None:
            raise RecordError(f"the case record states {field}")
    _check_fixed(case)
    if not case["open"]:
        _check_pilot(case)


def _point(case, run):
    """Return the point of the grid at which a run was made."""
    column = "ceiling" if run["system"] == ENGINE else "outside_ceiling"
    for point in case["grid"]:
        if (point[column], point.get("deadline")) == (run["ceiling"], run["deadline"]):
            return point
    raise RecordError("the ceiling and the deadline of a run are one point of the grid, in the unit of its system")


def check_run(case, run):
    """Raise a RecordError unless the run record fits the fixed case record."""
    check_case(case)
    if case["open"]:
        raise RecordError(f"nothing is scored while these fields are open: {', '.join(case['open'])}")
    what = "a run"
    if not isinstance(run, dict) or run.get("schema") != RUN_SCHEMA:
        raise RecordError(f"a run record states the schema {RUN_SCHEMA}")
    missing = [field for field in RUN_FIELDS if field not in run]
    if missing:
        raise RecordError(f"the run record lacks {', '.join(missing)}")
    if (run["case"], run["version"]) != (case["id"], case["version"]):
        raise RecordError(f"a run names the case {case['id']} at version {case['version']}")
    system, arm = typed(run, "system", str, what), typed(run, "arm", str, what)
    if (system == ENGINE) != (arm in ARMS) or arm not in ARMS + (OUTSIDE,):
        raise RecordError(f"a run of {ENGINE} names one arm of {', '.join(ARMS)}, and any other system the arm {OUTSIDE}")
    if system != ENGINE and system not in [method["system"] for method in case["outside_methods"]]:
        raise RecordError(f"the record pins no outside method named {system}")
    if typed(run, "source", str, what) not in case["splits"]["tuning"] + case["splits"]["evaluation"]:
        raise RecordError(f"the run names the unknown source {run['source']}")
    if typed(run, "policy", str, what) not in case["policies"]:
        raise RecordError(f"the run names the unknown policy {run['policy']}")
    techniques = typed(run, "techniques", dict, what)
    if sorted(techniques) != sorted(case["techniques"]) or not all(isinstance(state, bool) for state in techniques.values()):
        raise RecordError("a run states each technique of the record as enabled or disabled")
    for cell in case["missing_cells"]:
        if all(
            techniques[value] if field == "technique" else run[field] == value
            for field, value in cell.items()
            if field != "reason"
        ):
            raise RecordError(f"the record lists this cell as missing: {cell['reason']}")
    if not typed(run, "build", str, what):
        raise RecordError("a run names the build of its system")
    quantity(run, "peak_bytes", what)
    for field in ("instructions", "load"):
        whole(run, field, 0, what)
        quantity(run, field, what)
    if run["load"] > run["instructions"]:
        raise RecordError("the load of a run is part of its instructions and does not exceed them")
    if (quantity(run, "spent", what) != quantity(run, "time", what)) and system != ENGINE:
        raise RecordError("the spend of an outside system is its elapsed time")
    quantity(run, "ceiling", what)
    if run["deadline"] is not None:
        quantity(run, "deadline", what)
    _point(case, run)
    if [violation for violation in names(run["violations"], "the violations") if violation not in VIOLATIONS]:
        raise RecordError(f"a violation is one of {', '.join(VIOLATIONS)}")
    for response in typed(run, "responses", list, what):
        lacking = [field for field in RESPONSE_FIELDS if not isinstance(response, dict) or field not in response]
        if lacking:
            raise RecordError(f"a response lacks {', '.join(lacking)}")
        typed(response, "judgment", str, "a response")
        if quantity(response, "at", "a response") > quantity(run, "time", what):
            raise RecordError("a response is delivered within the elapsed time of its run")
        if response["kind"] not in DEFINITIVE + PARTIAL:
            raise RecordError("a response has an unknown kind")
        if response["kind"] in ("refusal", "invalid", "unfinished") and response["answer"] is not None:
            raise RecordError(f"a response of the kind {response['kind']} asserts no answer")
        typed(response, "checked", bool, "a response")


def score(case, run):
    """Return the score of one run on the judgments of its source and policy.

    The requested judgments are those of the source whose contract
    belongs to the policy of the run. Each counts once, and a judgment
    with no settling response stays in the denominator. A run is rejected
    when it spends more than its ceiling, gives a definitive answer of
    any kind that the oracle contradicts, checked or not and late or not,
    loses required evidence or makes an unsound transfer. The work of a
    run is its retired instructions less those of its load run.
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
    wrong, kinds = {}, {}
    for response in run["responses"]:
        identity, kind = response["judgment"], response["kind"]
        if identity not in judgments:
            raise RecordError(f"a response answers {identity}, which this source and policy do not request")
        late = run["deadline"] is not None and response["at"] > run["deadline"]
        reached = kind
        if kind in DEFINITIVE:
            answer = canonical(response["answer"])
            if not answer or not all((member,) in allowed for member in answer):
                # The response asserts nothing that the record can read.
                reached = "invalid"
            elif answer != canonical(judgments[identity]["answer"]):
                wrong.setdefault(identity, kind)
                continue
            elif kind != judgments[identity]["kind"]:
                reached = "invalid"
            else:
                reached = "verified" if response["checked"] else "unverified"
        if late and reached != "unfinished":
            reached = "late"
        if STATES.index(reached) < STATES.index(state[identity]):
            state[identity] = reached
            kinds[identity] = kind
    rejections.extend(f"false {wrong[identity]} for {identity}" for identity in sorted(wrong))
    counts = {name: 0 for name in STATES + ("wrong",)}
    settled_by_kind = {kind: 0 for kind in DEFINITIVE}
    wrong_by_kind = {kind: 0 for kind in DEFINITIVE}
    for identity, reached in state.items():
        if identity in wrong:
            counts["wrong"] += 1
            wrong_by_kind[wrong[identity]] += 1
            continue
        counts[reached] += 1
        if reached == "verified":
            settled_by_kind[kinds[identity]] += 1
    rejected = bool(rejections)
    verified = sorted(identity for identity, reached in state.items() if reached == "verified" and identity not in wrong)
    return {
        "case": case["id"],
        "version": case["version"],
        "system": run["system"],
        "arm": run["arm"],
        "source": run["source"],
        "build": run["build"],
        "policy": run["policy"],
        "techniques": run["techniques"],
        "point": _point(case, run)["ceiling"],
        "ceiling": run["ceiling"],
        "requested": len(judgments),
        "raw": counts["verified"] + counts["unverified"],
        "verified": counts["verified"],
        "settled": 0 if rejected else len(verified),
        "fraction": [0 if rejected else len(verified), len(judgments)],
        "settled_judgments": [] if rejected else verified,
        "settled_by_kind": {kind: 0 for kind in DEFINITIVE} if rejected else settled_by_kind,
        "wrong_by_kind": wrong_by_kind,
        "counts": counts,
        "time": run["time"],
        "peak_bytes": run["peak_bytes"],
        "instructions": run["instructions"],
        "load": run["load"],
        "work": run["instructions"] - run["load"],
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
    scaled = [(int(exact[source][0] * scale), int(exact[source][1] * scale)) for source in sources]

    def statistic(chosen):
        baseline = sum(scaled[index][0] for index in chosen)
        candidate = sum(scaled[index][1] for index in chosen)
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
    work. A loss is the mirror image. Equivalence needs the whole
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


def _median(values):
    """Return the exact median of a list of numbers."""
    ordered = sorted(Fraction(str(value)) for value in values)
    middle = len(ordered) // 2
    return ordered[middle] if len(ordered) % 2 else (ordered[middle - 1] + ordered[middle]) / 2


def _side(case, runs, name):
    """Return one arm's repeats on each source, as lists of run records."""
    if not isinstance(runs, dict):
        raise RecordError(f"the {name} maps each source to the list of its repeated runs")
    for repeats in runs.values():
        if not isinstance(repeats, list) or len(repeats) != case["replications"]:
            raise RecordError(f"the {name} holds {case['replications']} runs of each source")
        if not all(isinstance(run, dict) for run in repeats):
            raise RecordError("a run record is an object")
    cells = {
        json.dumps([run.get(field) for field in CELL], sort_keys=True)
        for repeats in runs.values()
        for run in repeats
        if isinstance(run, dict)
    }
    if len(cells) != 1:
        raise RecordError(f"every run of the {name} is of one system, build, arm, policy and state of each technique")
    return runs


def _cell(runs):
    """Return the system, build, arm, policy and techniques that one side's runs share."""
    return dict(zip(CELL, json.loads(next(iter(
        json.dumps([run.get(field) for field in CELL], sort_keys=True)
        for repeats in runs.values()
        for run in repeats
    )))))


def _paired(case, baseline_runs, candidate_runs, stratum):
    """Score every repeat of both arms at the operating point on every source of a comparison.

    The sources are those of the evaluation split, or of the named stratum,
    that request a judgment under the policy of the runs.
    """
    check_case(case)
    if case["open"]:
        raise RecordError(f"nothing is compared while these fields are open: {', '.join(case['open'])}")
    members, place = case["splits"]["evaluation"], "the evaluation split"
    strata = case["splits"].get("strata", {})
    if stratum is None and strata:
        raise RecordError("a record with strata is compared within one stratum")
    if stratum is not None:
        if stratum not in strata:
            raise RecordError(f"the record names no stratum {stratum}")
        members, place = strata[stratum], f"the stratum {stratum}"
        if len(members) < case["minimum_sources"]:
            raise RecordError(f"the stratum {stratum} holds fewer than {case['minimum_sources']} sources")
    sides = (_side(case, baseline_runs, "baseline"), _side(case, candidate_runs, "candidate"))
    cells = [_cell(runs) for runs in sides if runs]
    if len(cells) == 2 and cells[0]["system"] == cells[1]["system"] and cells[0]["build"] != cells[1]["build"]:
        raise RecordError("both sides of a comparison run one build of a system")
    policies = [typed(run, "policy", str, "a run") for runs in sides for repeats in runs.values() for run in repeats]
    if len(set(policies)) != 1 or policies[0] not in case["policies"]:
        raise RecordError("every run of a comparison is under one truth policy of the record")
    contracts = case["policies"][policies[0]]
    sources = [
        source
        for source in case["splits"]["evaluation"]
        if source in members and any(judgment["source"] == source and judgment["contract"] in contracts for judgment in case["judgments"])
    ]
    if len(sources) < case["minimum_sources"]:
        raise RecordError(f"the policy has fewer than {case['minimum_sources']} sources in {place}")
    if any(sorted(runs) != sorted(sources) for runs in sides):
        held = "the evaluation sources of the policy" if stratum is None else f"the sources of {place} under the policy"
        raise RecordError(f"each arm holds runs of exactly {held}")
    scores = {}
    for source in sources:
        pair = []
        for runs in sides:
            results = [score(case, run) for run in runs[source]]
            if any((result["source"], result["point"]) != (source, case["operating_point"]) for result in results):
                raise RecordError(f"the runs for {source} are read on that source at the operating point")
            pair.append(results)
        scores[source] = tuple(pair)
    return scores


def _report(case, sides, scores, stratum, low, point, high, verdict):
    """Return a comparison with exact and rounded bounds and both arms' rejections."""
    rejected = {
        name: sorted(source for source, pair in scores.items() if any(result["rejected"] for result in pair[index]))
        for index, name in enumerate(("baseline", "candidate"))
    }
    if rejected["candidate"]:
        verdict = "rejected"
    elif rejected["baseline"]:
        verdict = "void"
    return {
        "case": case["id"],
        "version": case["version"],
        "stratum": stratum,
        "baseline": _cell(sides[0]),
        "candidate": _cell(sides[1]),
        "low": float(low), "point": float(point), "high": float(high),
        "exact": [str(low), str(point), str(high)],
        "verdict": verdict,
        "rejected": rejected,
    }


def compare(case, baseline_runs, candidate_runs, stratum=None):
    """Compare two arms on the primary endpoint over the evaluation split or one stratum.

    Each run argument maps a source of the comparison to the list of that
    arm's repeated runs at the operating point. The sources are those of
    the evaluation split, or of the named stratum, that request a judgment
    under the policy, and the minimum number of sources applies to them.
    An unknown stratum raises a RecordError. The settled fraction
    of a source is the least over its repeats. The margin and the band
    are those of the record. A candidate with a rejected run forfeits,
    and a comparison against a rejected baseline is void. A gain stands
    only while the candidate settles less than the baseline on no more
    sources than the record tolerates.
    """
    scores = _paired(case, baseline_runs, candidate_runs, stratum)
    pairs = {
        source: tuple(min(Fraction(*result["fraction"]) for result in results) for results in pair)
        for source, pair in scores.items()
    }
    low, point, high = interval(pairs)
    margin = rational(case["endpoints"]["primary_margin"], "the margin of the primary endpoint")
    band = case["endpoints"].get("band")
    band = None if band is None else rational(band, "the equivalence band")
    verdict = decide(low, high, margin, band)
    regressions = sorted(source for source, (baseline, candidate) in pairs.items() if candidate < baseline)
    if verdict == "gain" and len(regressions) > case["tolerated_regressions"]:
        verdict = "inconclusive"
    sides = (baseline_runs, candidate_runs)
    return dict(_report(case, sides, scores, stratum, low, point, high, verdict), regressions=regressions)


def compare_time(case, baseline_runs, candidate_runs, stratum=None):
    """Compare the work of two arms at equal verified coverage.

    The sources are chosen as for `compare`. The work of a source is the
    median over its repeats of retired instructions less load, and the
    statistic is the candidate's total work over the baseline's. The
    verdict is `unequal-coverage` unless every repeat of both arms settles
    the same judgments on every source. Work is read only on the sources
    where they settle at least one, and the verdict is `no-coverage` when
    those are fewer than the minimum number of sources. A ratio is read
    only when the baseline's work is positive on every covered source,
    and a RecordError is raised otherwise. `elapsed` gives the median
    elapsed times of the baseline and the candidate on each covered
    source, for publication; no verdict reads it.
    """
    scores = _paired(case, baseline_runs, candidate_runs, stratum)
    sides = (baseline_runs, candidate_runs)
    settled = {
        source: {tuple(result["settled_judgments"]) for results in pair for result in results}
        for source, pair in scores.items()
    }
    covered = sorted(source for source, sets in settled.items() if len(sets) == 1 and next(iter(sets)))
    pairs, elapsed = (
        {source: tuple(_median([result[field] for result in results]) for results in scores[source]) for source in covered}
        for field in ("work", "time")
    )
    read = {"sources": covered, "elapsed": {source: [float(value) for value in pair] for source, pair in elapsed.items()}}
    if any(len(sets) != 1 for sets in settled.values()):
        coverage = "unequal-coverage"
    elif len(covered) < case["minimum_sources"]:
        coverage = "no-coverage"
    else:
        coverage = None
    if coverage:
        return dict(_report(case, sides, scores, stratum, 1, 1, 1, coverage), **read)
    if any(work <= 0 for pair in pairs.values() for work in pair):
        raise RecordError("a ratio of work needs positive work of both arms on every covered source")
    low, point, high = interval(pairs, ratio=True)
    margin = rational(case["endpoints"]["time_margin"], "the margin of the time endpoint")
    verdict = decide(low, high, margin, ratio=True)
    return dict(_report(case, sides, scores, stratum, low, point, high, verdict), **read)


def combine(case, runs, exchange, stratum=None):
    """Test the claim that exchange between logics helps.

    `runs` maps each of the four arms, and `removed`, to that arm's runs.
    The claim needs a gain of the cooperating arm over each other arm,
    and a loss when the cooperating arm runs with the technique named
    `exchange` disabled.
    """
    check_case(case)
    if case["open"]:
        raise RecordError(f"nothing is compared while these fields are open: {', '.join(case['open'])}")
    if not isinstance(runs, dict) or sorted(runs) != sorted(ARMS + ("removed",)):
        raise RecordError(f"a combination names the runs of {', '.join(ARMS)} and removed")
    if exchange not in case["techniques"]:
        raise RecordError(f"the record names no technique {exchange}")
    for name, side in runs.items():
        for repeats in _side(case, side, name).values():
            for run in repeats:
                arm = "cooperating" if name == "removed" else name
                if not isinstance(run, dict) or run.get("arm") != arm:
                    raise RecordError(f"the runs of {name} are of the {arm} arm")
                if arm == "cooperating" and typed(run, "techniques", dict, "a run").get(exchange) is not (name != "removed"):
                    raise RecordError(f"the cooperating arm has {exchange} enabled, and its removed form disabled")
    kept, removed = _cell(runs["cooperating"])["techniques"], _cell(runs["removed"])["techniques"]
    if dict(kept, **{exchange: False}) != removed:
        raise RecordError(f"the removed form differs from the cooperating arm in {exchange} alone")
    comparisons = {arm: compare(case, runs[arm], runs["cooperating"], stratum) for arm in ARMS[:3]}
    comparisons["removed"] = compare(case, runs["cooperating"], runs["removed"], stratum)
    verdicts = {name: result["verdict"] for name, result in comparisons.items()}
    expected = {"single": "gain", "small": "gain", "independent": "gain", "removed": "loss"}
    return {"supported": verdicts == expected, "verdicts": verdicts, "comparisons": comparisons}


def main(arguments):
    """Check a case record, score a run record or compare arms."""
    def load(path):
        try:
            return json.loads(Path(path).read_text(encoding="utf-8"))
        except (OSError, ValueError) as error:
            raise RecordError(f"{path} is not a readable JSON file: {error}") from error

    def sides(path):
        runs = load(path)
        if not isinstance(runs, dict) or sorted(runs) != ["baseline", "candidate"]:
            raise RecordError("a comparison file holds the runs of baseline and candidate")
        return runs["baseline"], runs["candidate"]

    if len(arguments) == 2 and arguments[0] == "check":
        check_case(load(arguments[1]))
        return 0
    if len(arguments) == 3 and arguments[0] == "run":
        result = score(load(arguments[1]), load(arguments[2]))
    elif len(arguments) in (3, 4) and arguments[0] == "compare":
        result = compare(load(arguments[1]), *sides(arguments[2]), *arguments[3:])
    elif len(arguments) in (3, 4) and arguments[0] == "compare-time":
        result = compare_time(load(arguments[1]), *sides(arguments[2]), *arguments[3:])
    elif len(arguments) in (4, 5) and arguments[0] == "combine":
        result = combine(load(arguments[1]), load(arguments[2]), *arguments[3:])
    else:
        raise SystemExit(
            "usage: score.py check CASE.json | score.py run CASE.json RUN.json | "
            "score.py compare CASE.json RUNS.json [STRATUM] | score.py compare-time CASE.json RUNS.json [STRATUM] | "
            "score.py combine CASE.json RUNS.json TECHNIQUE [STRATUM]"
        )
    print(json.dumps(result, indent=2))
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except RecordError as error:
        raise SystemExit(str(error)) from error
