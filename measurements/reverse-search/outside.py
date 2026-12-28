# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Independent finite constraint comparison for release certification only."""

import hashlib
import json
import re
import resource
import subprocess
import sys
import time
from pathlib import Path

from controls import AUDITS, BINARY, binding, expected_set, require

PROGRAM = "fef3489a15e992ecc29ff9ff7b37188f8e1b14458b9498635a38b80961faf629"


def solve(python, program, options):
    run = subprocess.run(
        [
            python,
            "-I",
            "-B",
            "-m",
            "clingo",
            "--outf=2",
            "--models=0",
            "--parallel-mode=1",
            "--seed=0",
            *options,
            "-",
        ],
        input=program,
        capture_output=True,
        timeout=15,
        check=True,
    )
    require(not run.stderr, run.stderr)
    result = json.loads(run.stdout)
    require(
        result["Solver"].split()[-1] == "5.8.3" and result["Models"]["More"] == "no",
        "wrong release or incomplete",
    )
    models = [w["Value"] for page in result["Call"] for w in page.get("Witnesses", [])]
    require(len(models) == result["Models"]["Number"], "wrong model count")
    require(
        result["Result"] == ("SATISFIABLE" if models else "UNSATISFIABLE"),
        "nonfinal result",
    )
    return models


def options(policy, shape, condition, audit):
    values = {
        "clear": int(policy == "clear"),
        "disputes": shape & 1,
        "coupled": (shape >> 1) & 1,
        "wide": (shape >> 2) & 1,
        "requirement": condition,
        "audit": audit,
    }
    return [flag for k, v in values.items() for flag in ("-c", f"{k}={v}")]


def witnesses(models):
    rows = set()
    for [atom] in models:
        match = re.fullmatch(
            r"source\(([0-3]),([0-2]),([0-9]|[12][0-9]|3[01]),([01])\)", atom
        )
        require(match, "foreign atom")
        row = tuple(map(int, match.groups()))
        require(row not in rows, "duplicate model")
        rows.add(row)
    return rows


def compare(python, policy, shape):
    start = time.monotonic_ns()
    program = Path("certification/preimages.lp").read_bytes()
    require(hashlib.sha256(program).hexdigest() == PROGRAM, "wrong encoding")
    proposed = 0
    output = bytearray()
    count = 0
    for q in [0, 1, 2, 4] if shape & 8 else [0]:
        for audit, label in enumerate(AUDITS):
            began = time.monotonic_ns()
            rows = witnesses(solve(python, program, options(policy, shape, q, audit)))
            count += len(rows)
            bits = expected_set(rows)
            status = bytes(
                43 if bits[i // 8] & (1 << (i % 8)) else 45 for i in range(768)
            )
            proof = binding(policy, shape, q, audit) + status
            proposed += time.monotonic_ns() - began
            checked = subprocess.run(
                [BINARY, policy, str(shape), str(q), label, "0"],
                input=proof,
                capture_output=True,
                check=True,
                timeout=15,
            )
            require(
                not checked.stderr and checked.stdout == bits, "unchecked preimages"
            )
            output.extend(proof + checked.stdout)
    sys.stdout.buffer.write(output)
    sys.stdout.buffer.flush()
    elapsed = time.monotonic_ns() - start
    peak = (
        sum(
            resource.getrusage(who).ru_maxrss
            for who in (resource.RUSAGE_SELF, resource.RUSAGE_CHILDREN)
        )
        * 1024
    )
    print(elapsed, peak, proposed, count, file=sys.stderr)


if __name__ == "__main__":
    _, python, policy, shape = sys.argv
    compare(python, policy, int(shape))
