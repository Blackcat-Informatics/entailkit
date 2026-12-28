# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Registered tuning pilot. The release command is the only outside comparison."""

import base64
import hashlib
import itertools
import json
import os
import random
import resource
import sys
import tempfile
from pathlib import Path

from controls import (
    BINARY,
    POLICIES,
    TOP,
    assess,
    binding,
    command,
    expected_set,
    inputs,
    require,
)


def oracle(truth, policy):
    answers = b"".join(
        binding(*key) + expected_set(rows)
        for key, rows in truth.items()
        if key[0] == policy
    )
    return hashlib.sha256(answers).hexdigest()


def order(case, external):
    jobs = []
    for p, s in itertools.product(POLICIES, range(16)):
        if external:
            jobs.append((p, s, 0, TOP, 0))
        else:
            for mask, point in itertools.product(range(8), case["grid"]):
                limit = point["ceiling"]
                repeats = case["replications"] if limit == TOP else 1
                jobs.extend((p, s, mask, limit, i) for i in range(repeats))
    random.Random(9401).shuffle(jobs)
    return jobs


def run(case, truth, measure, output, python):
    if python:
        from outside import solve

        require(sorted(solve(python, b"1 { x; y } 1.", [])) == [["x"], ["y"]], "setup")
        require(not solve(python, b"x. :- x.", []), "empty control")
    with tempfile.TemporaryDirectory() as folder, output.open("x") as out:
        report = Path(folder) / "counters"
        for key in order(case, bool(python)):
            p, s, mask, grant, _ = key
            row = {"key": key}
            if python:
                command_line = [sys.executable, "-B", "outside.py", python, p, str(s)]
                data, stats, (proposal, raw) = measure(command_line, report)
                row.update(proposal_ns=proposal, models=raw)
                require(proposal < stats["elapsed_ns"], "proposal after delivery")
                expected = b"".join(
                    expected_set(rows) for k, rows in truth.items() if k[:2] == (p, s)
                )
                actual = b"".join(
                    data[i + 780 : i + 876] for i in range(0, len(data), 876)
                )
                require(
                    len(data) % 876 == 0
                    and actual == expected
                    and raw == int.from_bytes(actual, "little").bit_count(),
                    "outside coverage",
                )
            else:
                if grant == TOP:
                    empty, load, extras = measure(command(p, s, mask, grant, 0), report)
                    require(not extras and not empty, "invalid load")
                    row["load"] = load
                data, stats, extras = measure(
                    command(p, s, mask, grant, 16 if grant == TOP else 2), report
                )
                require(not extras, "native telemetry")
                if grant == TOP:
                    require(
                        stats["instructions"] > load["instructions"], "nonpositive work"
                    )
                assess(data, truth, p, s, mask, grant)
            row.update(stats)
            row["evidence"] = base64.b64encode(data).decode("ascii")
            print(json.dumps(row, separators=(",", ":")), file=out, flush=True)


def main():
    _, mode, root, history, path, *args = sys.argv
    require(
        (mode == "release" and len(args) == 1) or (mode == "local" and not args), "mode"
    )
    case = json.loads(Path("case.json").read_text())
    for source in case["source_files"]:
        require(
            hashlib.sha256(Path(source["path"]).read_bytes()).hexdigest()
            == source["sha256"],
            source["path"],
        )
    require(
        hashlib.sha256(Path(BINARY).read_bytes()).hexdigest()
        == case["versions"]["binary"],
        "binary",
    )
    truth, measure = inputs(root, history)
    for policy in POLICIES:
        require(oracle(truth, policy) == case["oracle_digests"][policy], "oracle")
    os.sched_setaffinity(0, {7})
    require(
        Path("/sys/devices/system/cpu/cpu7/cpufreq/scaling_governor")
        .read_text()
        .strip()
        == "performance",
        "governor",
    )
    os.environ["LC_ALL"] = "C"
    resource.setrlimit(resource.RLIMIT_AS, (536870912, 536870912))
    run(case, truth, measure, Path(path), args[0] if args else None)


if __name__ == "__main__":
    main()
