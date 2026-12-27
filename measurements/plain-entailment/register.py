# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Freeze the measured host, charges, independent sources and acceptance tests."""

from collections import defaultdict
import hashlib
import json
from pathlib import Path
import sys

import cases
import minimum
import study

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
import score

FILES = ("Cargo.lock", "Cargo.toml", "src/main.rs", "cases.py", "minimum.py", "study.py",
         "qualification/donor.rs", "qualify.py", "register.py", "evaluate.py")


def minimum_size(path):
    values = defaultdict(dict)
    for line in path.read_text().splitlines():
        count, shape, *coverage = line.split()
        if len(coverage) != 6:
            raise ValueError(line)
        values[int(count)][shape] = min(map(float, coverage))
    for count in minimum.SIZES:
        if min(values[count][shape] for shape in cases.STRATA) >= .93:
            return count
    raise ValueError("no size qualifies")


def register(binary, donor, nemo, pilot, simulation):
    size = minimum_size(simulation)
    builds = {key: study.digest(path) for key, path in
              (("entailkit", binary), ("purrdf", donor), ("nemo", nemo))}
    rows = list(map(json.loads, pilot.read_text().splitlines()))
    order = study.jobs("tuning", study.TUNING, [study.CAP], 1)
    for record, job in zip(rows, order, strict=True):
        if (record["shape"], record["seed"], record["ceiling"], record["repeat"], record["layout"]) != job:
            raise ValueError("pilot order changed")
        if not record["complete"] or record["build"] != builds["entailkit"]:
            raise ValueError("incomplete pilot or changed binary")
    # Use the heaviest unshared source of the tuning split to set the grid.
    # Its layouts all do the same logical work. First success is saturation.
    heaviest = max((r for r in rows if r["shape"] in ("near", "disjoint")), key=lambda r: r["steps"])
    ceiling = 1 << (heaviest["steps"] - 1).bit_length()
    if max(r["steps"] for r in rows) > ceiling:
        raise ValueError("the first ceiling does not cover every pilot")
    splits = {"tuning": [], "evaluation": [], "strata": {shape: [] for shape in cases.STRATA}}
    judgments, files = [], {}
    for split, count in (("tuning", study.TUNING), ("evaluation", size)):
        for shape, seed in study.sources(split, count):
            name = f"{shape}-{seed}"
            splits[split].append(name)
            if split == "evaluation":
                splits["strata"][shape].append(name)
            text = cases.encode(cases.source(shape, seed))
            files[name] = hashlib.sha256(text.encode()).hexdigest()
            judgments.append(dict(id=name, source=name, contract="simple" if shape == "simple" else "six",
                                  kind="decision", question="Do all graphs, snapshots and counts match the oracle?",
                                  answer="exact"))
    case = dict(
        schema=score.CASE_SCHEMA, version=1, id="plain-entailment",
        operation="Deliver the exact selected closures and sixteen type counts, cold, after insertion and after withdrawal.",
        truth_contract={
            "simple": "Positive graph identity under RDF term equality, including opaque triple terms and folded language tags.",
            "six": "Least positive RDFS six-rule closure. Only subclass transitivity and type propagation can fire here.",
        },
        policies={"positive": ["simple", "six"]},
        evidence_grade="CPU kernel acceptance and independent equality of every row and count. No negation.",
        oracle="cases.py enumerates paths or normalizes the finite Simple domain independently.",
        transfers=[], permissions="Generated input and monotonic timing only. One process at a time.",
        splits=splits, source_files=dict(generator="cases.py", sha256=files),
        costs="One step ceiling shared by every materialization. User instructions minus input load. Also elapsed ns and peak live heap bytes.",
        stop_rules="An incomplete snapshot leaves the whole source unfinished. Wrong output, overrun or missing proof invalidates the study.",
        proposals={}, arms=list(score.ARMS),
        techniques={"uniform": "sign and graph per row", "specialized": "select once and share equal graphs",
                    "separate": "one engine per graph"},
        encodings="Baseline rebuilds each graph independently. Only one technique may replace it.",
        missing_cells=[dict(arm=arm, reason="One logic per source.") for arm in score.ARMS if arm != "single"] + [
            dict(system="rdfox", reason="Publication requires prior written approval."),
            dict(system="purrdf", reason="Separate release projection only. No matching kernel evidence."),
            dict(system="nemo", reason="Separate release projection only. No matching kernel evidence."),
        ],
        answers=["exact", "different"], judgments=judgments, open=[],
        host="Ryzen AI MAX+ 395, Linux 7.3.8-1-cachyos, performance governor, CPU 5, 512 MiB address space, shared host.",
        versions=dict(base="d8f1074d34b1cededf1c3deaab64d42bd830b5e4", builds=builds,
                      files={path: study.digest(path) for path in FILES}, accounting="Spend and Work at base",
                      tools="rustc 1.103.0-nightly 47a8f579a release, perf 7.4-1, Python 3.13.5"),
        grid=[dict(ceiling=ceiling, outside_ceiling=30, deadline=None)], operating_point=ceiling,
        endpoints=dict(primary_margin=".05", time_margin=".03", band=".03",
                       rule="Require full equal coverage. No extra contextual fields. Require work, elapsed and peak intervals strictly inside the band. Faster requires both time upper bounds below 0.97 and peak upper bound below 1.03. Keep plain on any uncertainty."),
        minimum_sources=size, replications=study.REPEATS,
        run_order=f"study.jobs shuffles all jobs with seed {study.ORDER}. Each has its own load. No discard or retry. An unmeasurable run voids comparison.",
        tolerated_regressions=0, outside_methods=[],
        notes=dict(grid_source=heaviest["seed"], pilot=study.digest(pilot), simulation=study.digest(simulation),
                   prediction="Sharing four identical graphs saves work. A uniform row fails the storage condition.",
                   qualification="Separately check the two pinned W3C projections and cold, updated and withdrawn graphs of one-11001 and one-11002 with PurRDF 5.1.3 and Nemo 0.10.1. No speed ranking.",
                   scale={str(n): dict(minimum_claim_steps=n, admission="insufficient steps" if n > ceiling else "dedicated host required",
                                      status="unqualified") for n in cases.SCALE}),
    )
    score.check_case(case)
    return case


if __name__ == "__main__":
    print(json.dumps(register(*map(Path, sys.argv[1:])), indent=1))
