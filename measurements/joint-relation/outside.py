# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Release-only independent producers. Import an entire inventory through the Rust checker."""

import hashlib
import re
import resource
import subprocess
import sys
import time
from pathlib import Path

from certify import ATOM, ENCODING, models
from pilot import command, frame, questions
from qualify import POLICIES, import_inspection, inverse, packet, require

FLAGS = "df3bfef833c2b106e485f46df8b90e875ff6c479da60401794317ce0e2e34115"


def stable(interpreter, policy, shape):
    base = Path("certification/inspection.lp").read_bytes()
    extension = Path("certification/pilot.lp").read_bytes()
    require(
        hashlib.sha256(base).hexdigest() == ENCODING
        and hashlib.sha256(extension).hexdigest() == FLAGS,
        "solver inputs",
    )
    facts = [
        (not shape & 1, b"no_dispute."),
        (shape & 2, b"coupled."),
        (not shape & 4, b"narrow."),
        (shape & 8, b"repeated."),
    ]
    program = b"\n".join(
        [base, extension, *(fact for enabled, fact in facts if enabled)]
    )
    rows = []
    for atoms in models(interpreter, program, POLICIES.index(policy)):
        selector, atom = sorted(atoms)
        choice = re.fullmatch(r"obligation\(([0124])\)", selector)
        parsed = ATOM.fullmatch(atom)
        require(choice and parsed, "bad model")
        row = tuple(map(int, parsed.groups()))
        require(
            atom == "witness(" + ",".join(map(str, row)) + ")", "noncanonical witness"
        )
        rows.append((int(choice[1]), *row))
    return rows


def external(method, policy, shape, history, interpreter):
    started = time.monotonic_ns()
    domain = import_inspection(history)
    if method == "sqlite":
        proposals = inverse(domain, policy, shape)
    elif method == "clingo":
        proposals = stable(interpreter, policy, shape)
    else:
        raise ValueError(method)
    groups = {q: [] for q in questions(shape)}
    for q, *row in proposals:
        groups[q].append(row)
    # Both operations need the full family. Compute the inverse once
    # and submit the same witnesses for each independent obligation.
    data = b"".join(frame(packet(rows, policy)) * 2 for rows in groups.values())
    proposed = time.monotonic_ns()
    done = subprocess.run(
        command(policy, "import", "separate", shape),
        input=data,
        capture_output=True,
        check=True,
        timeout=15,
    )
    require(not done.stderr, "checker diagnostic")
    sys.stdout.buffer.write(done.stdout)
    sys.stdout.buffer.flush()
    delivered = time.monotonic_ns()
    # The producer and checker children run sequentially. Summing the
    # parent and greatest child high-water marks gives an upper bound.
    peak = (
        sum(
            resource.getrusage(who).ru_maxrss
            for who in (resource.RUSAGE_SELF, resource.RUSAGE_CHILDREN)
        )
        * 1024
    )
    print(
        delivered - started, peak, proposed - started, len(proposals), file=sys.stderr
    )


if __name__ == "__main__":
    _, method, policy, shape, history, interpreter = sys.argv
    external(method, policy, int(shape), Path(history), interpreter)
