# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Collect a registered tuning series or read all its retained certificates."""

import base64
import hashlib
import itertools
import json
import lzma
import os
import random
import resource
import statistics
import sys
import tempfile
from pathlib import Path

from oracle import (
    BINARY,
    METHODS,
    MODES,
    POLICIES,
    TOP,
    answers,
    assess,
    load,
    require,
)


def order(case):
    jobs = []
    for p, s, method, mode, point in itertools.product(
        POLICIES, range(16), METHODS, MODES, case["grid"]
    ):
        ceiling = point["ceiling"]
        count = case["replications"] if ceiling == TOP else 1
        jobs.extend((p, s, method, mode, ceiling, i) for i in range(count))
    random.Random(9513).shuffle(jobs)
    return jobs


def judgments(families):
    return [
        {
            "id": f"{p}-{s}-{q}-{i}",
            "source": "inspection",
            "contract": p,
            "question": f"Shape {s}, condition {q}, question {i}",
            "kind": "decision",
            "answer": "yes" if answer == 65535 else "no",
        }
        for (p, s, q), rows in families.items()
        for i, answer in enumerate(answers(rows))
    ]


def run(case, families, measure, dest):
    require(
        hashlib.sha256(Path(BINARY).read_bytes()).hexdigest()
        == case["versions"]["binary"],
        "build",
    )
    os.sched_setaffinity(0, {7})
    governor = Path("/sys/devices/system/cpu/cpu7/cpufreq/scaling_governor")
    require(governor.read_text().strip() == "performance", "governor")
    os.environ["LC_ALL"] = "C"
    resource.setrlimit(resource.RLIMIT_AS, (536870912, 536870912))
    with tempfile.TemporaryDirectory() as folder, dest.open("x") as out:
        counters = Path(folder) / "counts"
        for key in order(case):
            p, s, method, mode, grant, _repeat = key
            command = [BINARY, "batch", p, str(s), method, mode, str(grant)]
            record = {"key": key}
            if grant == TOP:
                empty, load_cost, extra = measure([*command, "0"], counters)
                require(not empty and not extra, "load returned results")
                record["load"] = load_cost
            data, stats, extra = measure(
                [*command, "8" if grant == TOP else "2"], counters
            )
            require(not extra, "unexpected counters")
            assess(data, families, key)
            record.update(stats)
            record["evidence"] = base64.b64encode(data).decode("ascii")
            print(json.dumps(record, separators=(",", ":")), file=out, flush=True)


def report(case, families, path):
    totals = {}
    grid = [point["ceiling"] for point in case["grid"]]
    with lzma.open(path, "rt") as results:
        for line, key in zip(results, order(case), strict=True):
            row = json.loads(line)
            require(tuple(row["key"]) == key, "order")
            require(
                0 < row["elapsed_ns"] <= row["wall_ns"] < 15_000_000_000
                and 0 < row["peak_bytes"] <= 536870912,
                "limit",
            )
            require(min(row["instructions"], row["cycles"]) > 0, "counters")
            raw = base64.b64decode(row["evidence"], validate=True)
            metrics = assess(raw, families, key)
            group = totals.setdefault(key[:-1], [])
            if key[4] == TOP:
                net = row["instructions"] - row["load"]["instructions"]
                require(net > 0, "no measured work")
                require(not group or raw == group[0][0], "repeat differs")
                group.append((raw, *metrics, net, row["elapsed_ns"], row["peak_bytes"]))
            else:
                group.append((raw, *metrics))
    print("Grid", *grid)
    print(
        "Policy method mode, delivered at each grant, yes, bytes, check steps, instructions, ns, peak"
    )
    costs = {}
    for p, method, mode in itertools.product(POLICIES, METHODS, MODES):

        def groups(limit, p=p, method=method, mode=mode):
            return [totals[p, shape, method, mode, limit] for shape in range(16)]

        coverage = [sum(g[0][1] for g in groups(limit)) for limit in grid]
        require(coverage == sorted(coverage) and coverage[-1] == 384, "coverage")
        full = groups(TOP)
        evidence = [sum(g[0][i] for g in full) for i in (2, 3, 4)]
        work, duration = [
            sum(statistics.median(row[i] for row in g) for g in full) / 8
            for i in (5, 6)
        ]
        peak = max(row[7] for g in full for row in g)
        print(p, method, mode, *coverage, *evidence, work, duration, peak)
        costs[p, method, mode] = (coverage, work, duration)
    for p, method in itertools.product(POLICIES, METHODS):
        off, on = (costs[p, method, mode] for mode in MODES)
        print(p, method, "shared/separate", on[1] / off[1], on[2] / off[2])
    print(len(order(case)), "records verified")


def main():
    _, operation, root, history, output = sys.argv
    case = json.loads(Path("case.json").read_bytes())
    for file in case["source_files"]:
        require(
            hashlib.sha256(Path(file["path"]).read_bytes()).hexdigest()
            == file["sha256"],
            file["path"],
        )
    families, measure = load(root, history)
    require(judgments(families) == case["judgments"], "oracle drift")
    if operation == "measure":
        run(case, families, measure, Path(output))
    elif operation == "report":
        report(case, families, Path(output))
    else:
        raise ValueError("expected measure or report")


if __name__ == "__main__":
    main()
