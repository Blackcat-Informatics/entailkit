# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Audit all evidence in the published pilot and compute every planned contrast."""

import base64
import json
import lzma
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median

from controls import POLICIES, TOP, assess, binding, expected_set, inputs, require
from study import oracle, order


def outside(data, truth, p, s, raw):
    total = 0
    empty = 0
    for key, rows in truth.items():
        if key[:2] != (p, s):
            continue
        mask = expected_set(rows)
        codes = bytes(43 if mask[i // 8] & (1 << (i % 8)) else 45 for i in range(768))
        require(
            data[:876] == binding(*key) + codes + mask, "unverified outside inventory"
        )
        data = data[876:]
        total += len(rows)
        empty += int(not rows)
    require(not data and raw == total, "extra evidence or wrong yield")
    return empty


def records(case, truth):
    batches = defaultdict(list)
    peers = []
    with lzma.open("results.jsonl.xz", "rt") as stream:
        plan = [
            (external, key)
            for external in (False, True)
            for key in order(case, external)
        ]
        for line, (external, key) in zip(stream, plan, strict=True):
            row = json.loads(line)
            p, s, mask, grant, _ = key
            require(tuple(row["key"]) == key, "order")
            for metric in (
                (row, row["load"]) if not external and grant == TOP else [row]
            ):
                require(
                    0 < metric["elapsed_ns"] <= metric["wall_ns"] < 15_000_000_000,
                    "duration",
                )
                require(
                    0 < metric["peak_bytes"] <= 536870912
                    and min(metric["instructions"], metric["cycles"]) > 0,
                    "counter",
                )
            data = base64.b64decode(row.pop("evidence"), validate=True)
            if external:
                row["empty"] = outside(data, truth, p, s, row["models"])
                require(0 < row["proposal_ns"] < row["elapsed_ns"], "proposal time")
                peers.append(row)
                continue
            if grant == TOP:
                row["work"] = row["instructions"] - row["load"]["instructions"]
                require(row["work"] > 0, "net instructions")
            checked = assess(data, truth, p, s, mask, grant)
            group = batches[p, s, mask, grant]
            if group:
                require(
                    all(group[0][k] == value for k, value in checked.items()),
                    "repeat drift",
                )
            group.append(row | checked)
    print("verified", len(plan), "records")
    return batches, peers


def summary(groups):
    work = sum(median(r["work"] for r in group) for group in groups)
    elapsed = sum(median(r["elapsed_ns"] for r in group) for group in groups)
    peak = max(r["peak_bytes"] for group in groups for r in group)
    ledgers = [sum(g[0]["ledger"][j] for g in groups) for j in range(7)]
    hits, misses, law, invariant, complement = [
        sum(g[0]["counts"][j] for g in groups) for j in range(5)
    ]
    saved = law + invariant + complement
    require(
        hits + misses + saved == 160 * 768 and ledgers[1] == hits + misses, "coverage"
    )
    return work, elapsed, peak, ledgers, hits, saved


def results(case, batches):
    passed = True
    for policy in POLICIES:
        totals = {}
        for mask in range(8):
            groups = [batches[policy, s, mask, TOP] for s in range(16)]
            work, elapsed, peak, charges, hits, saved = summary(groups)
            totals[mask] = work
            ready = [
                sum(
                    batches[policy, s, mask, point["ceiling"]][0]["requests"]
                    for s in range(16)
                )
                for point in case["grid"]
            ]
            per = [round(charges[i] / saved, 4) for i in (0, 4)] if saved else None
            print(
                policy,
                mask,
                ready,
                "witnesses",
                hits,
                "avoided",
                saved,
                "probe/check per shortcut",
                per,
                "ledger",
                charges,
                "ns",
                elapsed / 16,
                "peak",
                peak,
                "work",
                work / 16,
                "ratio",
                f"{work / totals[0]:.6f}",
            )
        for bit, reason in [(1, "law"), (2, "invariant"), (4, "complement")]:
            print(
                policy,
                "without",
                reason,
                "relative to all",
                f"{totals[7 - bit] / totals[7]:.6f}",
            )
        passed &= 10 * totals[7] <= 9 * totals[0]
    print("Prediction", "met" if passed else "missed")
    print("Retain the unpruned reference. One source.")


def main(root, history):
    case = json.loads(Path("case.json").read_text())
    truth, _ = inputs(root, history)
    require(
        all(oracle(truth, p) == case["oracle_digests"][p] for p in POLICIES), "oracle"
    )
    batches, peers = records(case, truth)
    results(case, batches)
    for p in POLICIES:
        selected = [r for r in peers if r["key"][0] == p]
        print(
            p,
            "outside",
            {
                k: sum(r[k] for r in selected)
                for k in ("models", "empty", "elapsed_ns", "proposal_ns")
            },
            "peak bound",
            max(r["peak_bytes"] for r in selected),
        )


if __name__ == "__main__":
    main(*sys.argv[1:])
