# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Replay each distinct engine budget of the withdrawal journals."""

import hashlib
import json
import subprocess
import sys
import tempfile
from collections import defaultdict
from contextlib import redirect_stdout
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REGIMES = ROOT / "measurements/withdrawal-regimes"
sys.path.insert(0, str(REGIMES))
import pilot
import sources


def observe(command, expected):
    row = json.loads(subprocess.check_output(command, text=True))
    if row["refused"] is not None or row["spent"] > int(command[-1]):
        raise ValueError((command, row))
    responses = row.get("responses")
    if responses is None:
        responses = {k: row[k] for k in pilot.JUDGMENTS}
    if (
        responses.keys() != expected.keys()
        or sum(r["steps"] for r in responses.values()) != row["spent"]
    ):
        raise ValueError((command, row))
    for key, result in responses.items():
        if result["answer"] is None:
            if not result["stopped"]:
                raise ValueError((command, result))
        elif result["answer"] != expected[key] or not result["checked"]:
            raise ValueError((command, result))
    for field in ("elapsed_ns", "peak_kb", "majflt"):
        del row[field]
    print(json.dumps(row, separators=(",", ":")))


def journal(path):
    with path.open() as stream:
        for line in stream:
            yield json.loads(line)


def replay(binaries, folder):
    budgets = {
        (r["family"], r["size"], r["arm"], r["ceiling"])
        for r in journal(REGIMES.parent / "withdrawal-pilot/results.jsonl")
        if "arm" in r
    }
    for family, size, arm, ceiling in sorted(budgets):
        observe(
            [binaries / "withdrawal-pilot", family, str(size), arm, str(ceiling)],
            {"before": "supported", "after": "neither"},
        )
    case = json.loads(
        (ROOT / "architecture/research/case-signed-atom.json").read_bytes()
    )
    hashes = case["source_files"]["sha256"]
    jobs = defaultdict(set)
    for row in journal(REGIMES / "results.jsonl"):
        if "arm" in row:
            jobs[Path(row["source"]).stem].add((row["arm"], row["ceiling"]))
    for row in journal(REGIMES / "evaluation.jsonl"):
        if row.get("event") == "began" and row["system"] == "entailkit":
            name = row["source"]
            for arm in pilot.ARMS if name in hashes else ("answers",):
                jobs[name].add((arm, row["ceiling"]))
    binary = binaries / "withdrawal-regimes"
    for name in sorted(jobs.keys() - hashes.keys()):
        expected = {
            j["id"]: j["answer"]
            for j in case["judgments"]
            if j["source"] == name and j["contract"] == "signed-rules"
        }
        for arm, ceiling in sorted(jobs.pop(name)):
            observe([binary, arm, name, str(ceiling)], expected)
    with redirect_stdout(sys.stderr):
        sources.write(folder, sources.tuning())
        sources.write(folder, sources.evaluation(80))
    for name, budgets in sorted(jobs.items()):
        path = folder / f"{name}.txt"
        if hashlib.sha256(path.read_bytes()).hexdigest() != hashes[name]:
            raise ValueError(f"input mismatch for {name}")
        expected = pilot.oracle(pilot.parse(path.read_text()))
        for arm, ceiling in sorted(budgets):
            observe([binary, path, arm, str(ceiling)], expected)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        replay(Path(sys.argv[1]), Path(directory))
