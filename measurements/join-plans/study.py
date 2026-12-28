# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Measure one registered matrix or summarize its raw records."""

import csv
import hashlib
import json
import os
import resource
import subprocess
import sys
import tempfile
from pathlib import Path
from statistics import median

CASE = Path("case.json").read_bytes()
DIGEST = "b2833ae864657c20ddee726192228785779adc74ef546249a3515c426a67fa61"
REGISTRATION = json.loads(CASE)
BINARY = "target/release/join-plans"
PLANS = ["batch", "forward", "reverse", "delayed", "trie"]
MODES = ["load", *PLANS, "selector", "choice"]
COLUMNS = [
    "source",
    "repeat",
    "mode",
    "count",
    "instructions",
    "before",
    "after",
    "partial",
    "payload",
    "index",
    "elapsed_ns",
    "peak_bytes",
]


def schedule():
    for source in REGISTRATION["splits"]["evaluation"]:
        if source in ("uncle", "clash"):
            count = 512
        elif source.startswith("shacl") or source.split("-")[1] != "128":
            count = 16
        else:
            count = 2
        for repeat in range(REGISTRATION["replications"]):
            for mode in MODES[repeat:] + MODES[:repeat]:
                yield source, repeat, mode, count


def sample(command, report):
    subprocess_args = [
        "perf",
        "stat",
        "-x,",
        "-e",
        "instructions:u",
        "-o",
        report,
        "--",
        *command,
    ]
    done = subprocess.run(
        subprocess_args, check=True, stdout=subprocess.PIPE, timeout=30, text=True
    )
    stats = [line.split(",") for line in report.read_text().splitlines()]
    (counter,) = [int(s[0]) for s in stats if len(s) > 2 and s[2] == "instructions:u"]
    values = list(map(int, done.stdout.split()))
    if len(values) != 7 or counter <= 0 or values[-1] <= 0:
        raise ValueError(f"missing accounting for {command}")
    return [counter, *values]


def measure():
    cap = REGISTRATION["operating_point"]
    os.sched_setaffinity(0, {8})
    resource.setrlimit(resource.RLIMIT_AS, (cap, cap))
    subprocess.run([BINARY, "controls"], stdout=sys.stderr, check=True, timeout=30)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(COLUMNS)
    with tempfile.TemporaryDirectory() as directory:
        current = None
        for source, repeat, mode, count in schedule():
            if source != current:
                subprocess.run(
                    [BINARY, "oracle", source, directory], check=True, timeout=30
                )
                current = source
            command = [BINARY, mode, source, directory, str(count)]
            result = sample(command, Path(directory) / "counts")
            writer.writerow([source, repeat, mode, count, *result])
            sys.stdout.flush()


def read():
    rows = {}
    with Path("results.csv").open() as file:
        for row, sample_id in zip(csv.DictReader(file), schedule(), strict=True):
            source, _repeat, mode, _count = sample_id
            if (
                row["source"],
                int(row["repeat"]),
                row["mode"],
                int(row["count"]),
            ) != sample_id:
                raise ValueError(f"missing or out-of-order sample {sample_id}")
            data = {k: int(row[k]) for k in COLUMNS[3:]}
            if (
                min(data["instructions"], data["peak_bytes"]) <= 0
                or data["elapsed_ns"] > 30 * 10**9
            ):
                raise ValueError(f"invalid sample {sample_id}")
            rows.setdefault(source, {}).setdefault(mode, []).append(data)
    return rows


def summary():
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(
        [
            "source",
            "before",
            "after",
            "proof_bytes",
            *PLANS,
            "selector",
            "choice",
            "winner",
            "regret",
            "peak_ratio",
            "peak_vs_binary",
            "work_ratio",
            "work_vs_binary",
            "insurance",
        ]
    )
    for source, modes in read().items():

        def cost(mode, modes=modes):
            return median(r["instructions"] for r in modes[mode])

        work = {m: (cost(m) - cost("load")) / modes[m][0]["count"] for m in MODES[1:]}
        if any(work[m] <= 0 for m in [*PLANS, "selector"]):
            raise ValueError(f"load exceeds work for {source}")
        answers = {
            (r["before"], r["after"]) for m in [*PLANS, "selector"] for r in modes[m]
        }
        ((before, after),) = answers
        peaks = {}
        for m in [*PLANS, "selector"]:
            (peaks[m],) = {r["partial"] for r in modes[m]}
        winner = min(PLANS, key=work.get)
        binary = min(("forward", "reverse"), key=work.get)
        cycle = source.startswith(("shacl", "clash", "cycle", "hub", "dense"))
        favorable = source.startswith(("uncle", "path", "cycle"))
        writer.writerow(
            [
                source,
                before,
                after,
                16 + 41 * (before + after),
                *(work[mode] for mode in MODES[1:]),
                winner,
                work["selector"] / work[winner],
                peaks["delayed"] / peaks["batch"] if cycle else "",
                peaks["delayed"] / peaks[binary] if cycle else "",
                work["delayed"] / work["batch"] if not cycle else "",
                work["delayed"] / work[binary] if not cycle else "",
                work["trie"] / work[binary] if favorable else "",
            ]
        )


if __name__ == "__main__":
    if hashlib.sha256(CASE).hexdigest() != DIGEST:
        raise SystemExit("wrong join registration")
    if sys.argv[1:] == ["measure"]:
        measure()
    elif sys.argv[1:] == ["summary"]:
        summary()
    else:
        raise SystemExit("use study.py measure or study.py summary")
