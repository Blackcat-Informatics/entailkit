# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check controls, collect the registered series or audit retained evidence."""

import base64
import hashlib
import itertools
import json
import lzma
import os
import random
import resource
import statistics
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from evidence import METHODS, MODES, POLICIES, TOP, judgments, require, sources, verify

sys.path.insert(0, str(Path("../../tools").resolve()))
from score import check_case, score

BINARY = "target/release/single-test"


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def jobs(case):
    keys = []
    for policy, method, mode, point in itertools.product(
        POLICIES, METHODS, MODES, case["grid"]
    ):
        limit = point["ceiling"]
        copies = case["replications"] if limit == TOP else 1
        keys.extend((policy, method, mode, limit, i) for i in range(copies))
    random.Random(9617).shuffle(keys)
    return keys


def responses(case, suite, record, key):
    policy, method, mode, limit, _ = key
    require(tuple(record["key"]) == key, "order")
    for stats in (record, record["baseline"]):
        require(
            0 < stats["elapsed_ns"] <= stats["wall_ns"] < 15_000_000_000, "duration"
        )
        require(
            0 < stats["peak_bytes"] <= 536870912
            and min(stats["cycles"], stats["instructions"]) > 0,
            "counters",
        )
    raw = base64.b64decode(record["proof"], validate=True)
    answers, bounded, ledger = verify(raw, suite[policy][0], key)
    duration = record["elapsed_ns"] / 1e9
    run = {
        "schema": "entailkit.run.v2",
        "case": case["id"],
        "version": case["version"],
        "system": "entailkit",
        "arm": "single",
        "build": case["versions"]["binary"],
        "source": "inspection",
        "policy": policy,
        "techniques": {
            "overlap": method != "scan",
            "bound": method == "bound",
            "split": method == "split",
            "sharing": mode == "shared",
        },
        "ceiling": limit,
        "deadline": None,
        "spent": limit - ledger[-1],
        "time": duration,
        "peak_bytes": record["peak_bytes"],
        "instructions": record["instructions"],
        "load": record["baseline"]["instructions"],
        "violations": [],
        "responses": [answer | {"at": duration} for answer in answers],
    }
    result = score(case, run)
    require(not result["rejected"] and result["work"] > 0, result)
    require(result["counts"]["conditional-witness"] == bounded, "wrong partial count")
    require(result["requested"] == 99 and result["settled"] == result["raw"], "score")
    return result, bounded, ledger


def collect(case, suite, measure, path):
    require(digest(BINARY) == case["versions"]["binary"], "different build")
    os.sched_setaffinity(0, {7})
    policy_path = Path("/sys/devices/system/cpu/cpu7/cpufreq/scaling_governor")
    require(policy_path.read_text().strip() == "performance", "wrong governor")
    os.environ["LC_ALL"] = "C"
    resource.setrlimit(resource.RLIMIT_AS, (536870912, 536870912))
    with tempfile.TemporaryDirectory() as folder, path.open("x") as out:
        root = Path(folder)
        for policy, (_, payload) in suite.items():
            (root / policy).write_bytes(payload)
        for key in jobs(case):
            policy, method, mode, limit, _ = key
            args = [BINARY, policy, method, mode, str(limit), str(root / policy)]
            empty, baseline, extra = measure([*args, "0"], root / "counts")
            require(not empty and not extra, "unexpected load response")
            raw, stats, extra = measure(
                [*args, "8" if limit == TOP else "64"], root / "counts"
            )
            require(not extra, "unexpected telemetry")
            record = stats | {
                "key": key,
                "baseline": baseline,
                "proof": base64.b64encode(raw).decode(),
            }
            responses(case, suite, record, key)
            print(json.dumps(record, separators=(",", ":")), file=out, flush=True)


def report(case, suite, path):
    groups = {}
    with lzma.open(path, "rt") as results:
        for line, key in zip(results, jobs(case), strict=True):
            row = json.loads(line)
            result, bounded, ledger = responses(case, suite, row, key)
            group = groups.setdefault(key[:-1], [])
            require(not group or group[0][0]["proof"] == row["proof"], "repeat differs")
            group.append((row, result, bounded, ledger))
    print("Grid", *(point["ceiling"] for point in case["grid"]))
    print("Policy method sharing, counts at each grant as minima/impossible/bounded")
    costs = {}
    for cell in itertools.product(POLICIES, METHODS, MODES):
        counts = []
        for point in case["grid"]:
            group = groups[*cell, point["ceiling"]]
            _, result, bounded, ledger = group[0]
            counts.append(
                (
                    result["settled_by_kind"]["optimum"],
                    result["settled_by_kind"]["decision"],
                    bounded,
                )
            )
        settled = [a + b for a, b, _ in counts]
        require(settled == sorted(settled) and settled[-1] == 99, "coverage")
        print(*cell, *("/".join(map(str, x)) for x in counts))
        instructions = statistics.median(r[1]["work"] for r in group) / 8
        duration = statistics.median(r[0]["elapsed_ns"] for r in group) / 8
        peak = max(r[0]["peak_bytes"] for r in group)
        costs[cell] = instructions
        print(
            "  setup search logged checked delivered left instructions ns peak",
            *ledger,
            instructions,
            duration,
            peak,
        )
    for policy, method in itertools.product(POLICIES, METHODS):
        off, on = (costs[policy, method, mode] for mode in MODES)
        print(policy, method, "shared/separate", on / off)
    for policy, mode in itertools.product(POLICIES, MODES):
        ratios = [
            costs[policy, m, mode] / costs[policy, "scan", mode] for m in METHODS[1:]
        ]
        print(policy, mode, "overlap bound split vs scan", *ratios)
    print(len(jobs(case)), "records scored and checked")


def controls(suite):
    questions, source = suite["support"]
    # A full scan needs 79 steps. The two genuine outcome sets cannot
    # justify an optimum under 69 by understating the prediction work.
    damaged = struct.pack("<6I2B", 1, 22, 12, 30, 4, 0, 0, 1)
    damaged += bytes([16, 0, 0, 1, 2, 2, 16, 2])
    damaged += bytes([3, 1, 3, 3, 4, 0, 4, 1, 1, 2, 4, 0])
    try:
        verify(damaged, questions, ("support", "scan", "shared", 69, 0))
    except ValueError as fault:
        require(str(fault) == "unpaid search", "unexpected rejection")
    else:
        raise ValueError("accepted an unfunded minimum")
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "replay"
        path.write_bytes(source)
        for method, limit, partial in (("overlap", 69, 0), ("split", 138, 1)):
            args = [BINARY, "support", method, "shared", str(limit), str(path), "1"]
            run = subprocess.run(args, capture_output=True, timeout=15, check=True)
            key = ("support", method, "shared", limit, 0)
            answers, bounded, _ = verify(run.stdout, questions, key)
            require(len(answers) == 1 and bounded == partial, "first answer")
        for payload in (
            source[:10],
            source[:6] + bytes([1]) + source[7:],
            source[:14] + bytes([0]) + source[15:],
        ):
            path.write_bytes(payload)
            run = subprocess.run(
                [BINARY, "support", "scan", "shared", "4096", str(path), "1"],
                capture_output=True,
                timeout=15,
                check=False,
            )
            require(
                run.returncode == 1 and not run.stdout and b"Coverage" in run.stderr,
                "bad input accepted",
            )
    print("Pointwise overlap, bounded recommendation and replay damage controls passed")


def main():
    _, task, coverage, *rest = sys.argv
    case = json.loads(Path("case.json").read_bytes())
    check_case(case)
    for source in case["source_files"]:
        name = source["path"]
        path = (
            Path(coverage) / "oracle.py"
            if name == "../reading-coverage/oracle.py"
            else Path(name)
        )
        require(digest(path) == source["sha256"], name)
    suite, measure = sources(coverage)
    require(judgments(suite) == case["judgments"], "changed oracle")
    if task == "check" and not rest:
        controls(suite)
    elif task == "measure" and len(rest) == 1:
        collect(case, suite, measure, Path(rest[0]))
    elif task == "report" and len(rest) == 1:
        report(case, suite, Path(rest[0]))
    else:
        raise ValueError("expected check, measure or report and the coverage directory")


if __name__ == "__main__":
    main()
