# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Exhaustive checks for the inspection pilot, independent of the search code."""

import hashlib
import itertools
import subprocess
import sys
from pathlib import Path

from qualify import BINARY, POLICIES, import_inspection, packet, require

METHODS = ("filter", "labels", "diagram")
MODES = ("separate", "shared")
TOP = 16384


def questions(shape):
    return [0, 1, 2, 4] if shape & 8 else [0]


def oracle(domain, policy, shape, required):
    sources, mechanisms = domain
    rows = []
    for (m, s), h, r in itertools.product(mechanisms, range(32), range(2)):
        _, direct, linked, adverse = sources[s]
        chosen = {i for i in (1, 2, 4, 8, 16) if h & i}
        if not shape & 4 and chosen.intersection({8, 16}):
            continue
        if adverse and (policy == "clear" or not shape & 1):
            continue
        if shape & 2 and (4, 1, 2, 8)[m] not in chosen:
            continue
        if required and required not in chosen:
            continue
        if {1, 8} <= chosen or (2 in chosen and 4 not in chosen):
            continue
        if not (1 in chosen or 8 in chosen or {2, 4} <= chosen):
            continue
        if not direct and not (linked and (r == 0 or 16 in chosen)):
            continue
        cost = sum({1: 2, 2: 1, 4: 1, 8: 3, 16: 1}[i] for i in chosen)
        rows.append((m, s, h, r, 3 if adverse else 1, cost))
    return sorted(rows)


def expect(rows):
    """Derive all answer bytes from an inventory, including ties and empty sets."""
    lines = []
    for m, s in itertools.product(range(4), range(3)):
        price = {h: c for a, b, h, _, _, c in rows if (a, b) == (m, s)}
        readings = [
            {h for a, b, h, r, _, _ in rows if (a, b, r) == (m, s, i)} for i in (0, 1)
        ]
        for name, fit in [
            ("some", set.union(*readings)),
            ("every", set.intersection(*readings)),
        ]:
            minimal = {h for h in fit if not any(k != h and k | h == h for k in fit)}
            least = min((price[h] for h in fit), default=None)
            cheap = {h for h in fit if price[h] == least}
            bits = [sum(1 << h for h in group) for group in (fit, minimal, cheap)]
            lines.append(" ".join(map(str, [m, s, name, *bits])) + "\n")
    files = bytes([sum(1 << s for s in {row[1] for row in rows})])
    return "".join(lines).encode(), files


def frame(part):
    return len(part).to_bytes(2, "little") + part


def expected(domain, policy, shape):
    inventories = [oracle(domain, policy, shape, q) for q in questions(shape)]
    return [(rows, expect(rows)) for rows in inventories]


def take(body):
    require(len(body) >= 2, "missing frame")
    end = int.from_bytes(body[:2], "little") + 2
    require(len(body) >= end, "short frame")
    return body[2:end], body[end:]


def validate(raw, expected, policy, ceiling):
    summary, body = raw.split(b"\n", 1)
    prepare, search, log, check, deliver, left, built, accepted = map(
        int, summary.split()
    )
    ledger = [prepare, search, log, check, deliver, left]
    require(min(ledger) >= 0 and sum(ledger) == ceiling, "broken ledger")
    proofs = bytearray()
    raw_count = verified = count = 0
    for rows, answers in expected:
        for answer in answers:
            if not body:
                continue
            proof, body = take(body)
            result, body = take(body)
            require(
                proof[:5] == packet([], policy) and (len(proof) - 5) % 6 == 0,
                "invalid packet",
            )
            got = sorted(tuple(proof[i : i + 6]) for i in range(5, len(proof), 6))
            raw_count += len(got)
            require(
                got == rows and result == answer,
                "wrong membership, coverage, minimum or preimage",
            )
            verified += len(rows)
            proofs += frame(packet(rows, policy)) + frame(result)
            count += 1
    require(
        not body and deliver == 1 + 24 * ((count + 1) // 2) + count // 2,
        "wrong deliveries",
    )
    require(
        log >= built >= accepted >= verified and raw_count == verified, "witness ledger"
    )
    if ceiling == TOP:
        require(built == accepted == verified, "missing evidence")
        require(count == 2 * len(expected), "incomplete at cap")
        require(log == raw_count + count and prepare == 65 + count, "missing charge")
        require(check == count * 768 + raw_count + count // 2 * 780, "checker charge")
    return {
        "ledger": ledger,
        "requests": count,
        "raw": built,
        "checked": accepted,
        "verified": verified,
        "certificate_bytes": 5 * (log - built) + 6 * built,
        "proof": hashlib.sha256(proofs).hexdigest(),
    }


def command(policy, method, mode, shape, ceiling=TOP, batch=1):
    return [BINARY, policy, method, mode, str(shape), str(ceiling), str(batch)]


def qualify(history):
    domain = import_inspection(history)
    for policy in POLICIES:
        for shape in range(16):
            reference = expected(domain, policy, shape)
            for method, mode in itertools.product(METHODS, MODES):
                request = command(policy, method, mode, shape)
                run = subprocess.run(
                    request, check=True, capture_output=True, timeout=15
                )
                validate(run.stdout, reference, policy, TOP)
    # Check the exact first-delivery boundary and a truncated imported proof.
    reference = expected(domain, "support", 5)
    request = command("support", "filter", "separate", 5)
    full = subprocess.run(request, capture_output=True, check=True, timeout=15)
    _, steps, *_ = map(int, full.stdout.split(b"\n", 1)[0].split())
    first = 66 + 1 + steps // 2 + 106 + 768 + 105 + 768 + 24
    for limit, completed in [(first - 1, 0), (first, 1)]:
        run = subprocess.run(
            command("support", "filter", "separate", 5, limit),
            check=True,
            capture_output=True,
            timeout=15,
        )
        row = validate(run.stdout, reference, "support", limit)
        require(
            row["requests"] == completed
            and row["checked"] == 105
            and row["certificate_bytes"] == 635,
            "boundary",
        )
    damaged = frame(packet(reference[0][0], "support")) * 2
    full_family = expected(domain, "support", 13)
    packets = [
        frame(packet(rows, "support")) for rows, _ in full_family for _ in range(2)
    ]
    oversized = b"".join(packets[:-1]) + frame(
        packet([(0, 0, 1, 0, 1, 2)] * 4500, "support")
    )
    for shape, bad in [(5, damaged[:-1]), (13, oversized)]:
        run = subprocess.run(
            command("support", "import", "separate", shape),
            input=bad,
            capture_output=True,
            check=False,
            timeout=15,
        )
        require(
            run.returncode == 1 and not run.stdout and b"Malformed" in run.stderr,
            "invalid import accepted",
        )
    print(
        "192 complete investigations agree with the finite oracle. Boundary and damaged import checks pass."
    )


if __name__ == "__main__":
    qualify(Path(sys.argv[1]))
