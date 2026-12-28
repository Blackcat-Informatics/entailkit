# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Single-origin pilot. Run normal checks first. Outside systems run in release mode only."""

import hashlib
import itertools
import json
import os
import random
import resource
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from pilot import METHODS, MODES, TOP, command, expected, frame, validate
from qualify import BINARY, POLICIES, import_inspection, packet, require


def measured(program, report):
    argv = [
        "perf",
        "stat",
        "-x,",
        "-e",
        "instructions:u,cycles:u",
        "-o",
        str(report),
        "--",
        *program,
    ]
    started = time.monotonic_ns()
    run = subprocess.run(
        argv, stdin=subprocess.DEVNULL, capture_output=True, check=True, timeout=15
    )
    wall = time.monotonic_ns() - started
    counts = {}
    for line in report.read_text().splitlines():
        if line and not line.startswith("#"):
            count, _, event, _, fraction, *_ = line.split(",")
            require(
                float(fraction) == 100 and int(count) > 0,
                "counter unavailable or multiplexed",
            )
            counts[event] = int(count)
    require(counts.keys() == {"instructions:u", "cycles:u"}, "missing counter")
    telemetry = list(map(int, run.stderr.split()))
    require(
        0 < telemetry[0] <= wall < 15_000_000_000 and 0 < telemetry[1] <= 536870912,
        "host limit",
    )
    return (
        run.stdout,
        {
            "instructions": counts["instructions:u"],
            "cycles": counts["cycles:u"],
            "elapsed_ns": telemetry[0],
            "wall_ns": wall,
            "peak_bytes": telemetry[1],
        },
        telemetry[2:],
    )


def fixtures(case, history):
    domain = import_inspection(history)
    expected_sets = {}
    for policy in POLICIES:
        stream = bytearray()
        for shape in range(16):
            requests = expected(domain, policy, shape)
            expected_sets[policy, shape] = requests
            for rows, answers in requests:
                for answer in answers:
                    stream.extend(frame(packet(rows, policy)) + frame(answer))
        require(
            hashlib.sha256(stream).hexdigest() == case["oracle_digests"][policy],
            "oracle drift",
        )
    return expected_sets


def order(case, release):
    plans = []
    for policy, shape in itertools.product(POLICIES, range(16)):
        if release:
            plans.extend(
                (policy, shape, name, "outside", TOP, 0)
                for name in ("sqlite", "clingo")
            )
            continue
        for method, mode in itertools.product(METHODS, MODES):
            for point in case["grid"]:
                limit = point["ceiling"]
                count = case["replications"] if limit == TOP else 1
                plans.extend(
                    (policy, shape, method, mode, limit, i) for i in range(count)
                )
    random.Random(9301).shuffle(plans)
    return plans


def study(case, history, interpreter, output):
    references = fixtures(case, history)
    if interpreter:
        from certify import certify

        certify(interpreter, history)
    with tempfile.TemporaryDirectory() as folder, output.open("x") as out:
        report = Path(folder) / "counters"
        for policy, shape, method, mode, limit, index in order(case, bool(interpreter)):
            row = {
                "policy": policy,
                "shape": shape,
                "method": method,
                "mode": mode,
                "ceiling": limit,
                "repeat": index,
            }
            if interpreter:
                program = [
                    sys.executable,
                    "-B",
                    "outside.py",
                    method,
                    policy,
                    str(shape),
                    str(history),
                    interpreter,
                ]
                data, metric, extra = measured(program, report)
                proposal_ns, models = extra
                row.update(proposal_ns=proposal_ns, models=models, batch=1)
            else:
                batch = 64
                empty, load, extra = measured(
                    command(policy, method, mode, shape, limit, 0), report
                )
                require(not empty and not extra, "invalid load")
                data, metric, extra = measured(
                    command(policy, method, mode, shape, limit, batch), report
                )
                require(not extra, "invalid telemetry")
                if limit == TOP:
                    require(
                        metric["instructions"] > load["instructions"],
                        "invalid net work at cap",
                    )
                row.update(load=load, batch=batch)
            result = validate(data, references[policy, shape], policy, limit)
            if interpreter:
                require(
                    result["verified"] == 2 * models
                    and proposal_ns < metric["elapsed_ns"],
                    "outside yield",
                )
            print(
                json.dumps(row | metric | result, separators=(",", ":")),
                file=out,
                flush=True,
            )


def main():
    _, mode, hist, path, *args = sys.argv
    require(
        (mode == "release" and len(args) == 1) or (mode == "local" and not args),
        "mode or inputs",
    )
    case = json.loads(Path("case.json").read_text())
    for file in case["source_files"]:
        target = Path(hist) if file["path"] == "histories.json" else Path(file["path"])
        require(
            hashlib.sha256(target.read_bytes()).hexdigest() == file["sha256"],
            file["path"],
        )
    require(
        hashlib.sha256(Path(BINARY).read_bytes()).hexdigest()
        == case["versions"]["binary"],
        "wrong binary",
    )
    os.sched_setaffinity(0, {7})
    require(
        Path("/sys/devices/system/cpu/cpu7/cpufreq/scaling_governor")
        .read_text()
        .strip()
        == "performance",
        "clock policy",
    )
    os.environ["LC_ALL"] = "C"
    resource.setrlimit(resource.RLIMIT_AS, (536870912, 536870912))
    study(case, Path(hist), args[0] if args else None, Path(path))


if __name__ == "__main__":
    main()
