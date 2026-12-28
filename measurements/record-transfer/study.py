# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Qualify, measure or verify the finite transfer comparison."""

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

from audit import audit
from oracle import (
    BINARY,
    DOMAINS,
    HEADER,
    OPS,
    arguments,
    judgments,
    projections,
    recovery,
    require,
    sql,
    suite,
)

sys.path.insert(0, str(Path("../../tools").resolve()))
from score import check_case, score

METHODS = (
    ("filter", "labels", "diagram"),
    ("none", "L", "I", "IL", "C", "CL", "CI", "CIL"),
    ("replay", "standpoint", "diagram"),
    ("scan", "overlap", "bound", "split"),
)
REPEATS = (64, 16, 8, 8)
MODES = ((0, 1, 2), (0,), (0, 1), (0, 1))


def digest(file):
    return hashlib.sha256(Path(file).read_bytes()).hexdigest()


def cases(queries):
    records = []
    for op, name in enumerate(OPS):
        case = json.loads(Path(f"case-{name}.json").read_bytes())
        check_case(case)
        require(judgments(queries, op) == case["judgments"], "oracle drift")
        for file in case["source_files"]:
            require(digest(file["path"]) == file["sha256"], file["path"])
        records.append(case)
    return records


def jobs(records):
    sequence = []
    for op, case in enumerate(records):
        for d, method, shared, point in itertools.product(
            DOMAINS,
            range(len(METHODS[op])),
            MODES[op],
            case["grid"],
        ):
            ceiling = point["ceiling"]
            count = case["replications"] if ceiling == case["operating_point"] else 1
            sequence.extend(
                (op, d, method, shared, ceiling, rep) for rep in range(count)
            )
    random.Random(9711).shuffle(sequence)
    return sequence


def switches(op, method, share):
    if op == 1:
        return {
            "law": bool(method & 1),
            "invariant": bool(method & 2),
            "complement": bool(method & 4),
        }
    if op == 3:
        return {
            "overlap": method != 0,
            "bound": method == 2,
            "split": method == 3,
            "sharing": bool(share),
        }
    return (
        {name: i == method for i, name in enumerate(METHODS[op])}
        | {"sharing": bool(share)}
        | ({"reset_per_condition": share == 2} if op == 0 else {})
    )


def settle(case, queries, record, key):
    op, domain, method, share, limit, _ = key
    require(tuple(record["key"]) == key, "run order")
    for stats in (record, record["load"]):
        require(
            0 < stats["peak_bytes"] <= 536870912
            and 0 < stats["elapsed_ns"] <= stats["wall_ns"] < 15_000_000_000,
            "limits",
        )
        require(min(stats["cycles"], stats["instructions"]) > 0, "counters")
    packet = base64.b64decode(record["packet"], validate=True)
    answers, ledger, verified = audit(packet, queries, key, case["operating_point"])
    elapsed = record["elapsed_ns"] / 1e9
    run = {
        "schema": "entailkit.run.v2",
        "case": case["id"],
        "version": case["version"],
        "source": domain,
        "policy": "finite",
        "system": "entailkit",
        "build": case["versions"]["binary"],
        "arm": "single",
        "techniques": switches(op, method, share),
        "deadline": None,
        "ceiling": limit,
        "spent": limit - ledger[-1],
        "instructions": record["instructions"],
        "load": record["load"]["instructions"],
        "peak_bytes": record["peak_bytes"],
        "time": elapsed,
        "violations": [],
        "responses": [answer | {"at": elapsed} for answer in answers],
    }
    scored = score(case, run)
    require(
        not scored["rejected"]
        and scored["work"] > 0
        and scored["settled"] == scored["raw"],
        "invalid score",
    )
    return scored, ledger, verified


def command(views, key):
    op, domain, method, shared, limit, _ = key
    return [
        *arguments(domain, views[domain]),
        str(op),
        str(method),
        str(shared),
        str(limit),
    ]


def collect(records, queries, views, dest):
    require(
        all(digest(BINARY) == c["versions"]["binary"] for c in records),
        "unregistered build",
    )
    sys.path.insert(0, str(Path("../joint-relation").resolve()))
    from measure import measured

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
    with tempfile.TemporaryDirectory() as folder, dest.open("x") as output:
        counter = Path(folder) / "counts"
        for key in jobs(records):
            op = key[0]
            case = records[op]
            argv = command(views, key)
            repeats = REPEATS[op] if key[4] == case["operating_point"] else 64
            empty, load, extra = measured([*argv, "0"], counter)
            require(not empty and not extra, "load packet")
            packet, stats, extra = measured([*argv, str(repeats)], counter)
            require(not extra, "unexpected telemetry")
            record = stats | {
                "key": key,
                "load": load,
                "packet": base64.b64encode(packet).decode(),
            }
            settle(case, queries, record, key)
            print(json.dumps(record, separators=(",", ":")), file=output, flush=True)


def comparisons(op, cost):
    if op == 1:
        ratios = {"CIL/none": cost[7, 0] / cost[0, 0]}
        for m in (1, 2, 4):
            print("remove", METHODS[op][m], cost[7 ^ m, 0] / cost[7, 0])
    else:
        ratios = {name: cost[m, 1] / cost[m, 0] for m, name in enumerate(METHODS[op])}
    if op == 0:
        endpoints = [ratios["diagram"]]
        for m, name in enumerate(METHODS[op]):
            ratios[name + " within condition"] = cost[m, 2] / cost[m, 0]
        print(
            "lowest separate",
            min((cost[m, 0], name) for m, name in enumerate(METHODS[op])),
        )
    elif op == 3:
        for mode, label in enumerate(("separate", "shared")):
            for m, name in enumerate(METHODS[op][1:], 1):
                ratios[f"{label} {name}/scan"] = cost[m, mode] / cost[0, mode]
        endpoints = [ratios["shared bound/scan"]]
    else:
        endpoints = list(ratios.values())
    print("ratios", ratios, "prediction", all(v <= 0.9 for v in endpoints))


def report(records, queries, views, path):
    groups = {}
    with lzma.open(path, "rt") as source:
        for line, key in zip(source, jobs(records), strict=True):
            row = json.loads(line)
            scored, ledger, verified = settle(records[key[0]], queries, row, key)
            group = groups.setdefault(key[:-1], [])
            require(
                not group or group[0][0]["packet"] == row["packet"], "repeat differs"
            )
            group.append((row, scored, ledger, verified))
    for op, case in enumerate(records):
        points = [point["ceiling"] for point in case["grid"]]
        for domain in DOMAINS:
            print(OPS[op], domain, "grid", *points)
            print(
                "method reuse, settled/bounded per grant, setup probes applied log check delivery left instructions ns peak"
            )
            reference = {
                j["id"]: j["answer"] for j in case["judgments"] if j["source"] == domain
            }
            cost = {}
            for m, share in itertools.product(range(len(METHODS[op])), MODES[op]):
                series = [groups[op, domain, m, share, g] for g in points]
                curve = [
                    (g[0][1]["settled"], g[0][1]["counts"]["conditional-witness"])
                    for g in series
                ]
                full = series[-1]
                denom = full[0][1]["requested"]
                require(
                    curve[-1][0] == denom
                    and [a for a, _ in curve] == sorted(a for a, _ in curve),
                    "incomplete curve",
                )
                work = statistics.median(row[1]["work"] for row in full) / REPEATS[op]
                elapsed = (
                    statistics.median(row[0]["elapsed_ns"] for row in full)
                    / REPEATS[op]
                )
                peak = max(row[0]["peak_bytes"] for row in full)
                print(
                    METHODS[op][m],
                    share,
                    *(f"{a}/{b}" for a, b in curve),
                    *full[0][2],
                    work,
                    elapsed,
                    peak,
                )
                print(
                    "  out of",
                    denom,
                    "reference ratio",
                    work / cost.get((0, 0), work),
                    "by kind",
                    full[0][1]["settled_by_kind"],
                )
                if op == 1:
                    total = sum(q.size for q in queries[domain])
                    print("  avoided applications", total - full[0][2][2], "of", total)
                elif op == 2:
                    positive = sum(a == "yes" for a in reference.values())
                    print("  universal and refuted at cap", positive, denom - positive)
                elif op == 3:
                    categories = []
                    for g in series:
                        scorecard = g[0][1]
                        verified = [
                            reference[j] for j in scorecard["settled_judgments"]
                        ]
                        categories.append(
                            (
                                scorecard["settled_by_kind"]["optimum"],
                                verified.count("impossible"),
                                verified.count("unique"),
                            )
                        )
                    print(
                        "  minima/impossible/unique",
                        *("/".join(map(str, cell)) for cell in categories),
                    )
                cost[m, share] = work
                if op == 0:
                    print(
                        "  originals contained unique",
                        *recovery(domain, views[domain], full[0][3]),
                    )
            comparisons(op, cost)
    print(len(jobs(records)), "verified paired records")


def controls(records, queries, views):
    for domain, group in queries.items():
        args = [*arguments(domain, views[domain]), "sql"]
        packet, expected = sql(group)
        valid = subprocess.run(
            args, input=packet, capture_output=True, timeout=15, check=True
        )
        require(valid.stdout == expected, "SQL check")
        end = HEADER.size + 1 + packet[HEADER.size]
        for damaged in [
            packet[:-1],
            packet[:end] + packet,
            packet[:1] + b"\x02" + packet[2:],
        ]:
            bad = subprocess.run(
                args, input=damaged, capture_output=True, timeout=15, check=False
            )
            require(
                bad.returncode == 1 and not bad.stdout and b"proposal" in bad.stderr,
                "foreign, incomplete or duplicated proof",
            )
    grant = records[0]["operating_point"]
    key = (0, "pair", 0, 0, grant, 0)
    ok = subprocess.run(
        [*command(views, key), "1"], capture_output=True, timeout=15, check=True
    )
    audit(ok.stdout, queries, key, grant)
    tampered = bytearray(ok.stdout)
    for offset, delta in ((4, -1), (24, 1)):
        struct.pack_into(
            "<I",
            tampered,
            offset,
            struct.unpack_from("<I", tampered, offset)[0] + delta,
        )
    try:
        audit(tampered, queries, key, grant)
    except ValueError as fault:
        require("wrong charges" in str(fault), "unexpected refusal")
    else:
        raise ValueError("balanced undercharge passed")
    print("All SQL proposals, malformed controls and charge checks passed")


def main():
    views = projections()
    queries = suite(views)
    records = cases(queries)
    match sys.argv[1:]:
        case ["check"]:
            controls(records, queries, views)
        case ["measure", filename]:
            collect(records, queries, views, Path(filename))
        case ["report", filename]:
            report(records, queries, views, Path(filename))
        case _:
            raise ValueError("expected check, measure FILE or report COMPRESSED_FILE")


if __name__ == "__main__":
    main()
