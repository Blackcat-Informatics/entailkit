# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Run the fixed comparison. Refuse any drift in the executable, sources or order."""

import json
from pathlib import Path
import sys

import cases
from register import score
import study


def record(case, stats):
    name = f"{stats['shape']}-{stats['seed']}"
    if case["source_files"]["sha256"][name] != stats["source_sha256"]:
        raise ValueError(f"source changed: {name}")
    complete = stats["complete"]
    elapsed = sum(stats["snapshot_ns"]) / 1e9
    return dict(schema=score.RUN_SCHEMA, case=case["id"], version=case["version"],
                system=score.ENGINE, arm="single", source=name, policy="positive",
                techniques={key: key == stats["layout"] for key in case["techniques"]},
                build=stats["build"], ceiling=stats["ceiling"], spent=stats["steps"],
                deadline=None, time=elapsed, peak_bytes=stats["peak_bytes"],
                instructions=stats["instructions"], load=stats["load"], violations=[],
                responses=[dict(judgment=name, kind="decision" if complete else "unfinished",
                                answer="exact" if complete else None, checked=complete, at=elapsed)],
                harness=stats)


def run(binary, target):
    case = json.loads(Path("case.json").read_text())
    score.check_case(case)
    versions = case["versions"]
    for path, wanted in versions["files"].items():
        if study.digest(path) != wanted:
            raise ValueError(f"changed program {path}")
    build = versions["builds"]["entailkit"]
    if study.digest(binary) != build:
        raise ValueError("unregistered build")
    grid = [point["ceiling"] for point in case["grid"]]
    with target.open("x", encoding="utf-8") as stream:
        for stats in study.collect(binary, "evaluation", case["minimum_sources"], grid,
                                   case["replications"], build=build):
            print(json.dumps(record(case, stats), separators=(",", ":")), file=stream, flush=True)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: python3 -B evaluate.py PROGRAM DESTINATION")
    run(*map(Path, sys.argv[1:]))
