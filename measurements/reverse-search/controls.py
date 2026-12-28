# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Check every decision against the registered independent inspection oracle."""

import hashlib
import itertools
import struct
import subprocess
import sys
from pathlib import Path

BINARY = "target/release/reverse-search"
POLICIES = ("support", "clear")
AUDITS = ("none", "P", "PN", "C")
TOP = 262144
PINS = {
    "case.json": "700c7a831f2ef58ea031eaf9062a6e45139f402b72434dacc18dd2a509a910ea",
    "pilot.py": "1c3c083271250080ae5e9b61f91f90f0c4a5f7f9eec07c4882dfe9c077cf4db3",
    "qualify.py": "5c723ba9f1f75393b14ff68a9dbf42901218509af51e31c3c22210356fbfda2c",
    "measure.py": "29668138779c214779ed400c5850114a06114848776124513dd5b1d15b1dcda8",
}


def require(value, why):
    if not value:
        raise ValueError(why)


def inputs(root, history):
    root = Path(root).resolve()
    for name, digest in PINS.items():
        require(hashlib.sha256((root / name).read_bytes()).hexdigest() == digest, name)
    sys.path.insert(0, str(root))
    import measure
    import pilot
    from qualify import import_inspection

    domain = import_inspection(Path(history))
    reference = {}
    for p, s in itertools.product(POLICIES, range(16)):
        for q in pilot.questions(s):
            rows = pilot.oracle(domain, p, s, q)
            for a in range(4):
                reference[p, s, q, a] = {
                    tuple(row[:4]) for row in rows if a == 0 or row[1] + 1 == a
                }
    return reference, measure.measured


def binding(p, s, q, a):
    return b"EX01" + bytes([1, 1, 14, POLICIES.index(p), s, q, a, a - 1 if a else 255])


def offset(row):
    m, f, h, r = row
    return m * 192 + f * 64 + h * 2 + r


def expected_set(rows):
    return sum(1 << offset(row) for row in rows).to_bytes(96, "little")


def command(p, s, enabled, grant=TOP, batch=1):
    return [BINARY, "batch", p, str(s), str(enabled), str(grant), str(batch)]


def assess(data, reference, p, s, enabled, grant):
    ledger = struct.unpack_from("<7I", data)
    require(sum(ledger) == grant, "grant overrun or loss")
    n = ledger[5] - 1
    keys = [key for key in reference if key[:2] == (p, s)]
    require(0 <= n <= len(keys) and len(data) == 28 + n * 876, "unfunded output")
    if grant == TOP:
        require(n == len(keys), "incomplete at cap")
    packets = data[28:]
    masks = bytearray()
    for i, key in enumerate(keys[:n]):
        chunk = packets[i * 876 : (i + 1) * 876]
        require(chunk[:12] == binding(*key), "foreign audit or request")
        reasons = chunk[12:780]
        tags = set(b"+-")
        tags.update(c for bit, c in enumerate(b"LIC") if enabled & (1 << bit))
        require(set(reasons) <= tags, "unavailable exclusion")
        accepted = expected_set(reference[key])
        proposed = sum(1 << j for j, c in enumerate(reasons) if c == ord("+"))
        require(
            proposed.to_bytes(96, "little") == accepted == chunk[780:],
            "unsound or incomplete",
        )
        masks.extend(reasons)
    counts = [masks.count(tag) for tag in b"+-LIC"]
    if n == len(keys):
        hit, miss, law, source, audit = counts
        probes = 576 * n if enabled & 4 else 0
        if enabled & 2:
            probes += 768 * n - audit
        if enabled & 1:
            probes += 768 * n - audit - source
        require(ledger[0] == probes, "exclusion construction")
        require(ledger[1] == hit + miss and ledger[2] == 769 * n, "search or log")
        require(
            ledger[3] == n + 6 * (hit + miss)
            and ledger[4] == 2 * law + 3 * source + audit,
            "check cost",
        )
    return {
        "ledger": ledger,
        "counts": counts,
        "requests": n,
        "proof": hashlib.sha256(packets).hexdigest(),
    }


def reject(proof, what, enabled=7, audit=0):
    run = subprocess.run(
        [BINARY, "support", "5", "0", AUDITS[audit], str(enabled)],
        input=proof,
        capture_output=True,
        check=False,
        timeout=15,
    )
    require(
        run.returncode == 1
        and run.stderr.startswith(b"Error: " + what)
        and not run.stdout,
        what,
    )


def qualify(root, history):
    truth, _ = inputs(root, history)
    subprocess.run([BINARY, "projection"], check=True, timeout=15)
    for p, s, enabled in itertools.product(POLICIES, range(16), range(8)):
        run = subprocess.run(
            command(p, s, enabled), capture_output=True, check=True, timeout=15
        )
        assess(run.stdout, truth, p, s, enabled, TOP)
    raw = subprocess.run(
        command("support", 5, 0), capture_output=True, check=True, timeout=15
    ).stdout
    plain = raw[28:808]
    approved = raw[904:1684]
    rows = truth["support", 5, 0, 0]
    require(
        {(0, 0, 1, 0), (1, 1, 1, 0), (2, 2, 1, 0), (3, 1, 1, 0)} <= rows,
        "lost dispute or copy",
    )
    require(
        truth["support", 5, 0, 2] == {x for x in rows if x[1] == 1}, "audit identity"
    )
    require(not truth["clear", 5, 0, 2], "clear on disputed")
    # No complement, no authority to eliminate opposition. The linked
    # pass also refutes the attempted converse that a pass entails an original.
    for row, tag in [
        ((1, 1, 1, 0), b"C"),
        ((2, 2, 1, 0), b"L"),
        ((0, 0, 8, 0), b"-"),
        ((0, 0, 1, 0), b"I"),
        ((0, 2, 1, 0), b"+"),
        ((0, 0, 6, 1), b"?"),
    ]:
        i = 12 + offset(row)
        reject(
            plain[:i] + tag + plain[i + 1 :],
            b"Incomplete" if tag == b"?" else b"Unsupported",
        )
    reject(plain[:-1], b"Size")
    reject(plain, b"Binding", audit=1)
    for i in range(4, 12):
        reject(
            approved[:i] + bytes([approved[i] ^ 1]) + approved[i + 1 :],
            b"Binding",
            audit=1,
        )
    # Even a true exclusion cannot borrow a disabled law.
    ix = 12 + offset((2, 2, 1, 1))
    reject(plain[:ix] + b"L" + plain[ix + 1 :], b"Unsupported", enabled=6)
    for limit, wanted in [(6147, 0), (6148, 1)]:
        boundary = subprocess.run(
            command("support", 5, 0, limit), capture_output=True, check=True, timeout=15
        )
        record = assess(boundary.stdout, truth, "support", 5, 0, limit)
        require(
            record["requests"] == wanted and record["ledger"][1:4] == (768, 769, 4609),
            "delivery boundary",
        )
    for limit in (1, 1024):
        stopped = subprocess.run(
            command("support", 5, 7, limit), check=True, capture_output=True, timeout=15
        )
        require(
            assess(stopped.stdout, truth, "support", 5, 7, limit)["requests"] == 0,
            "false answer on stop",
        )
    print(
        len(truth),
        "requests across eight pruning settings agree. All corruptions rejected.",
    )


if __name__ == "__main__":
    qualify(*sys.argv[1:])
