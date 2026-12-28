# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Validate the complete published log and report the registered descriptive contrasts."""

import hashlib
import itertools
import json
import lzma
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median

from measure import fixtures, order
from pilot import METHODS, MODES, TOP, frame
from qualify import POLICIES, packet, require


def audit(row, key, reference):
    policy, _, _, mode, limit, _ = key
    columns = ("policy", "shape", "method", "mode", "ceiling", "repeat")
    require(key == tuple(row[k] for k in columns), "unexpected record order")
    outside = mode == "outside"
    require(row["batch"] == (1 if outside else 64), "batch size")
    for measurement in [row] if outside else [row, row["load"]]:
        require(
            0 < measurement["elapsed_ns"] <= measurement["wall_ns"] < 15_000_000_000,
            "deadline",
        )
        require(0 < measurement["peak_bytes"] <= 536870912, "peak")
        require(min(measurement["cycles"], measurement["instructions"]) > 0, "counter")
    ledger = row["ledger"]
    require(len(ledger) == 6 and min(ledger) >= 0 and sum(ledger) == limit, "grant")
    count = row["requests"]
    require(0 <= count <= 2 * len(reference), "response count")
    require(ledger[4] == 1 + count // 2 + 24 * ((count + 1) // 2), "delivery charge")
    stream = bytearray()
    n = 0
    for i in range(count):
        rows, answers = reference[i // 2]
        n += len(rows)
        stream.extend(frame(packet(rows, policy)) + frame(answers[i % 2]))
    require(hashlib.sha256(stream).hexdigest() == row["proof"], "wrong checked prefix")
    require(
        ledger[2] >= row["raw"] >= row["checked"] >= row["verified"] == n, "row counts"
    )
    # A stop can follow the next coverage scan or its classification,
    # before delivery. Both still consume the grant.
    scans = count + int(row["checked"] > n)
    checks = 768 * scans + row["checked"] + 768 * ((count + 1) // 2) + 12 * (count // 2)
    require(ledger[3] >= checks, "missing checking charge")
    if not outside:
        require(ledger[1] >= 4 * scans, "missing mechanism search charge")
    require(
        row["certificate_bytes"] == 5 * ledger[2] + row["raw"], "certificate length"
    )
    if limit == TOP:
        require(count == 2 * len(reference) and n == row["raw"], "missing answer")
        require(
            ledger[0] == 65 + count
            and ledger[2] == count + n
            and ledger[3] == count * 1158 + n,
            "cost",
        )
        if outside:
            require(2 * row["models"] == n and ledger[1] == 0, "outside import")
            require(0 < row["proposal_ns"] < row["elapsed_ns"], "proposal time")
        else:
            require(row["instructions"] > row["load"]["instructions"], "net work")


def contrast(top):
    passed = True
    for p, size in itertools.product(POLICIES, (2, 8)):
        shapes = range(8) if size == 2 else range(8, 16)
        cost = {}
        for m, mode in itertools.product(METHODS, MODES):
            cost[m, mode] = [
                median(
                    r["instructions"] - r["load"]["instructions"]
                    for r in top[p, s, m, mode]
                )
                for s in shapes
            ]
        best = min(METHODS, key=lambda m: sum(cost[m, "separate"]))
        baseline = sum(cost[best, "separate"])
        for method in METHODS:
            separate = cost[method, "separate"]
            shared = cost[method, "shared"]
            slower = [
                s for s, a, b in zip(shapes, separate, shared, strict=True) if b > a
            ]
            equal = [
                s for s, a, b in zip(shapes, separate, shared, strict=True) if b == a
            ]
            later = [
                s
                for s in shapes
                if median(row["elapsed_ns"] for row in top[p, s, method, "shared"])
                > median(row["elapsed_ns"] for row in top[p, s, method, "separate"])
            ]
            print(
                p,
                size,
                method,
                "shared/separate",
                f"{sum(shared) / sum(separate):.6f}",
                "higher elapsed time",
                later,
                "more instructions",
                slower,
                "equal",
                equal,
                "shared/best",
                best,
                f"{sum(shared) / baseline:.6f}",
            )
            if size == 8 and method == "diagram":
                passed &= 10 * sum(shared) <= 9 * sum(separate)
    print("Diagram prediction", "met" if passed else "missed")
    print("One source. Keep the separate filter.")


def report(history):
    archive = Path("results.jsonl.xz").read_bytes()
    require(
        hashlib.sha256(archive).hexdigest()
        == "767e8bfebc583d402b4b79aa38453293c8128e7a279943964db346e09135a07c",
        "wrong published log",
    )
    case = json.loads(Path("case.json").read_text())
    truth = fixtures(case, history)
    plan = order(case, False) + order(case, True)
    top = defaultdict(list)
    grid = defaultdict(list)
    for line, key in zip(lzma.decompress(archive).splitlines(), plan, strict=True):
        row = json.loads(line)
        p, s, m, mode, limit, _ = key
        audit(row, key, truth[p, s])
        if limit == TOP:
            top[p, s, m, mode].append(row)
        if row["repeat"] == 0:
            grid[limit, m, mode].append(row)
    print("Verified records", len(plan))
    for key, group in sorted(grid.items()):
        settled = sum(r["requests"] for r in group)
        wanted = sum(8 if r["shape"] & 8 else 2 for r in group)
        print(
            *key,
            "delivered",
            settled,
            "of",
            wanted,
            "built",
            sum(r["raw"] for r in group),
            "checked",
            sum(r["checked"] for r in group),
            "delivered rows",
            sum(r["verified"] for r in group),
        )
    for method, mode in [
        *itertools.product(METHODS, MODES),
        ("sqlite", "outside"),
        ("clingo", "outside"),
    ]:
        groups = [
            top[p, s, method, mode] for p, s in itertools.product(POLICIES, range(16))
        ]
        elapsed = sum(
            median(r["elapsed_ns"] for r in group) / group[0]["batch"]
            for group in groups
        )
        peak = max(r["peak_bytes"] for group in groups for r in group)
        work = (
            sum(
                median(r["instructions"] - r["load"]["instructions"] for r in group)
                / group[0]["batch"]
                for group in groups
            )
            if mode != "outside"
            else None
        )
        print(
            method,
            mode,
            "total ns",
            elapsed,
            "peak bytes",
            peak,
            "net instructions",
            work,
            "ledger",
            [sum(g[0]["ledger"][i] for g in groups) for i in range(6)],
            "proof bytes",
            sum(g[0]["certificate_bytes"] for g in groups),
        )
    contrast(top)


if __name__ == "__main__":
    report(Path(sys.argv[1]))
