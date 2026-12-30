# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Replay the distinct engine budgets of the indexed readings study."""

import hashlib
import json
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "measurements/indexed-readings"))
import sources
import study


def budgets(split, grid):
    ceilings = [2**n for n in range(12, 24)] if split == "tuning" else grid
    for ceiling in ceilings:
        for arm in study.ARMS:
            for policy in study.PILOT:
                yield "run", arm, policy, ceiling
    if split == "tuning":
        for arm in study.ARMS:
            yield "split", arm, study.PILOT[0], ceilings[-1]
        yield "wide", study.WIDE, study.PILOT[0], study.WIDE_CEILING


def recorded(judgments):
    """Group the registered oracle judgments by request for study.compare."""
    answers = {}
    for item in judgments:
        name = item["source"]
        if not name.startswith("accounts_"):
            continue
        request, policy = item["id"][len(name) + 1 :].rsplit(".", 1)
        answer = item["answer"]
        source = answers.setdefault(name, {})
        if request.startswith("ask."):
            support = "yes" if answer in ("supported", "both") else "no"
            opposition = "yes" if answer in ("opposed", "both") else "no"
            if answer == "no-valuation":
                support = opposition = None
            source[name, request, policy] = {
                "status": answer,
                "support": support,
                "opposition": opposition,
            }
        else:
            request, side = request.rsplit(".", 1)
            family = source.setdefault((name, request, policy), {})
            family["status"] = "no-valuation" if answer == "no-valuation" else "judged"
            family[side] = None if answer == "no-valuation" else answer
    return answers


def replay(job):
    split, name, shape, digest, grid, answers = job
    rows = []
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / f"{name}.txt"
        path.write_text(sources.account(name, *shape), encoding="utf-8")
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(f"input mismatch for {name}")
        for kind, arm, policy, ceiling in budgets(split, grid):
            command = [study.BINARY, path, arm, policy, str(ceiling)]
            if kind == "split":
                command.append("split")
            counts, fault = study.compare(
                path, "least", arm, policy, ceiling, answers, study.lines(command)
            )
            if fault or any(counts[key] for key in study.FAULTS):
                raise ValueError((command, fault, counts))
            if not counts["judgments"] or counts["steps"] != sum(
                counts[k] for k in study.CHARGES
            ):
                raise ValueError((command, counts))
            rows.append(
                dict(
                    split=split,
                    source=name,
                    kind=kind,
                    arm=arm,
                    policy=policy,
                    ceiling=ceiling,
                    **counts,
                )
            )
    return rows


def main():
    case = json.loads(
        (ROOT / "architecture/research/case-indexed-readings.json").read_bytes()
    )
    grid = [entry["ceiling"] for entry in case["grid"]]
    hashes = case["source_files"]["sha256"]
    answers = recorded(case["judgments"])
    jobs = [
        (split, name, shape, hashes[name], grid, answers[name])
        for split in ("tuning", "evaluation")
        for name, shape in sources.split_sources(split)
    ]
    if {job[1] for job in jobs} != set(hashes) - {"cases"}:
        raise ValueError("incomplete source set")
    with ThreadPoolExecutor(max_workers=6) as pool:
        for rows in pool.map(replay, jobs):
            for row in rows:
                print(json.dumps(row, separators=(",", ":")))
            sys.stdout.flush()


if __name__ == "__main__":
    main()
