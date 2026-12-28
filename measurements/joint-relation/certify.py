# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Release-only comparator admission for the fixed worked inspection case."""

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

from qualify import POLICIES, check, import_inspection, inverse, require

ENCODING = "8d221a631d1506b00834c5f684a54a498b36b895c002bdec670b49f09c5fbc1f"
ATOM = re.compile(r"witness\((\d+),(\d+),(\d+),(\d+),(\d+),(\d+)\)")


def models(interpreter, program, clear):
    command = [
        interpreter,
        "-I",
        "-B",
        "-m",
        "clingo",
        "--outf=2",
        "--models=0",
        "--parallel-mode=1",
        "--seed=0",
        "-c",
        f"clear={clear}",
        "-",
    ]
    run = subprocess.run(
        command, input=program, capture_output=True, timeout=15, check=True
    )
    require(not run.stderr, "unexpected solver diagnostic")
    output = json.loads(run.stdout)
    require(output["Solver"].split()[-1] == "5.8.3", "unregistered release")
    require(
        output["Result"] == "SATISFIABLE" and output["Models"]["More"] == "no",
        "unfinished model inventory",
    )
    values = [v["Value"] for c in output["Call"] for v in c["Witnesses"]]
    require(len(values) == output["Models"]["Number"], "model count")
    return values


def certify(python, history):
    domain = import_inspection(history)
    program = Path("certification/inspection.lp").read_bytes()
    require(hashlib.sha256(program).hexdigest() == ENCODING, "encoding digest")
    simple = models(python, b"1 { a; b } 1.", 0)
    require(sorted(simple) == [["a"], ["b"]], "two-model control")
    for policy in POLICIES:
        raw = models(python, program, POLICIES.index(policy))
        rows = []
        for [atom] in raw:
            parsed = ATOM.fullmatch(atom)
            require(parsed, "unexpected projection")
            row = tuple(map(int, parsed.groups()))
            require(
                atom == "witness(" + ",".join(map(str, row)) + ")", "noncanonical atom"
            )
            rows.append(row)
        check(rows, policy)
        require(
            sorted(rows) == inverse(domain, policy), "independent inverse disagreement"
        )
        print(policy, "raw models", len(raw), "verified witnesses", len(rows))


if __name__ == "__main__":
    certify(sys.argv[1], Path(sys.argv[2]))
