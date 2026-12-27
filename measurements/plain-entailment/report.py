# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Reconcile the saved journal and print the registered paired intervals."""

from collections import defaultdict
from fractions import Fraction
import json
import lzma
from pathlib import Path
from statistics import median

import cases
import evaluate
from register import score
import study


def validated(case, lines):
    """Check every identity, repeat, ceiling, score and shared charge."""
    score.check_case(case)
    grid = [point["ceiling"] for point in case["grid"]]
    jobs = study.jobs("evaluation", case["minimum_sources"], grid, case["replications"])
    for line, job in zip(lines, jobs, strict=True):
        run = json.loads(line)
        row = run["harness"]
        actual = (row["shape"], row["seed"], row["ceiling"], row["repeat"], row["layout"])
        if actual != job or run != evaluate.record(case, row):
            raise ValueError(f"changed job or inconsistent response: {job}")
        if run["build"] != case["versions"]["builds"]["entailkit"]:
            raise ValueError("changed executable")
        if sum(row["charges"]) != run["spent"] or row["instructions"] <= row["load"]:
            raise ValueError(f"inconsistent charges or load: {job}")
        if row["complete"] and (len(row["snapshot_ns"]) != 3 or not row["proof_bytes"]):
            raise ValueError(f"missing snapshot or proof: {job}")
        # Scoring reads only the judgments of this source. Avoid validating
        # hundreds of unrelated sources anew for every repetition.
        local = dict(case, splits={"tuning": [], "evaluation": [run["source"]]},
                     judgments=[j for j in case["judgments"] if j["source"] == run["source"]])
        result = score.score(local, run)
        if result["rejected"] or not result["settled"]:
            raise ValueError(f"cannot claim equal full coverage: {job}, {result}")
        yield row


def costs(row):
    return (row["instructions"] - row["load"], sum(row["snapshot_ns"]), row["peak_bytes"])


def intervals(pairs):
    return [score.interval({name: (base[i], other[i]) for name, (base, other) in pairs.items()},
                           ratio=True) for i in range(3)]


def classify(triples, fields, margin):
    work, elapsed, peak = triples
    if fields:
        return "extra fields"
    if work[2] < 1 - margin and elapsed[2] < 1 - margin and peak[2] < 1 + margin:
        return "faster"
    if all(1 - margin < low and high < 1 + margin for low, _, high in triples):
        return "equivalent"
    if any(low > 1 + margin for low, _, _ in triples):
        return "loss"
    return "inconclusive"


def display(triple):
    lo, point, hi = triple
    return f"{float(point):.4f} [{float(lo):.4f}, {float(hi):.4f}]"


def phase_table(phases):
    """Print snapshot and query medians for identical graphs in microseconds."""
    print()
    print("| Layout | Cold | After insertion | After withdrawal | Query scans |")
    print("|---|---:|---:|---:|---:|")
    for layout in cases.LAYOUTS:
        columns = zip(*phases[layout], strict=True)
        cold, inserted, withdrawn, scans = (median(values) / 1000 for values in columns)
        print(f"| {layout.title()} | {cold:,.0f} | {inserted:,.0f} | {withdrawn:,.0f} | {scans:.1f} |")


def report(case, rows):
    samples = defaultdict(list)
    phases = defaultdict(list)
    for row in rows:
        if row["shape"] == "same":
            phases[row["layout"]].append((*row["snapshot_ns"], row["query_ns"]))
        samples[row["shape"], row["layout"], row["seed"]].append(costs(row))
    medians = {key: list(map(median, zip(*values, strict=True))) for key, values in samples.items()}
    margin = Fraction(case["endpoints"]["band"])
    for shape in cases.STRATA:
        for layout in cases.LAYOUTS[1:]:
            pairs = {f"{shape}-{seed}": (base, medians[shape, layout, seed])
                     for (family, arm, seed), base in medians.items() if family == shape and arm == "plain"}
            if set(pairs) != set(case["splits"]["strata"][shape]) or len(pairs) < case["minimum_sources"]:
                raise ValueError(f"incomplete stratum {shape}")
            values = intervals(pairs)
            verdict = classify(values, layout == "uniform", margin)
            print("|", shape, "|", layout, "|", " | ".join(map(display, values)), "|", verdict, "|")
    phase_table(phases)


if __name__ == "__main__":
    frozen = json.loads(Path("case.json").read_text())
    with lzma.open("evaluation.jsonl.xz", "rt") as journal:
        report(frozen, validated(frozen, journal))
