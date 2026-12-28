# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Inspect certificates independently of the producer and the forward checker."""

import hashlib
import itertools
import struct
import subprocess
import sys
from pathlib import Path

BINARY = "target/release/reading-coverage"
POLICIES = ("support", "clear")
METHODS = ("replay", "standpoint", "diagram")
MODES = ("separate", "shared")
TOP = 4194304
TRUE, UNKNOWN, EMPTY, ASSERTED, TRUNCATED = 65535, 65534, 65533, 65532, 65531
PINS = {
    "qualify.py": "5c723ba9f1f75393b14ff68a9dbf42901218509af51e31c3c22210356fbfda2c",
    "pilot.py": "1c3c083271250080ae5e9b61f91f90f0c4a5f7f9eec07c4882dfe9c077cf4db3",
    "measure.py": "29668138779c214779ed400c5850114a06114848776124513dd5b1d15b1dcda8",
}


def require(ok, why):
    if not ok:
        raise ValueError(why)


def load(root, history):
    root = Path(root).resolve()
    for name, digest in PINS.items():
        require(hashlib.sha256((root / name).read_bytes()).hexdigest() == digest, name)
    sys.path.insert(0, str(root))
    import measure
    import pilot
    from qualify import import_inspection

    data = import_inspection(Path(history))
    families = {}
    for policy, shape in itertools.product(POLICIES, range(16)):
        choices = {
            q: set(pilot.oracle(data, policy, shape, q)) for q in pilot.questions(shape)
        }
        if 1 in choices:
            choices[3] = choices[1] | choices[2]
        for q, members in choices.items():
            rows = {}
            for cause, file, mask, strict, signs, _price in sorted(members):
                index = ((cause * 4 + file) * 32 + mask) * 2 + strict
                rows[index] = 1 + signs * 2 + strict * 8 + 16
            require(rows and len(rows) == len(members), "empty family or collision")
            families[policy, shape, q] = rows
    return families, measure.measured


def binding(policy, shape, condition, method):
    return bytes(
        [1, 1, 14, 0, POLICIES.index(policy), shape, condition, METHODS.index(method)]
    )


def answers(rows, default=TRUE):
    # Each answer is either a universal judgment or its first countermodel.
    result = [default] * 8
    for index, flags in sorted(rows.items()):
        x = bool(flags & 8)
        pos, neg = bool(flags & 2), bool(flags & 4)
        holds = (
            x,
            not x,
            any((x, not x)),
            not all((x, not x)),
            pos,
            neg,
            pos and not neg,
            neg and not pos,
        )
        for q, value in enumerate(holds):
            if not value and result[q] == default:
                result[q] = index
    return result


def diagram(body):
    roots = struct.unpack_from("<6H", body)
    columns = [0, (1 << 1024) - 1]
    levels = [-1, -1]
    branches = set()
    for bit, low, high in struct.iter_unpack("<BHH", body[12:]):
        require(max(levels[low], levels[high]) < bit < 10 and low != high, "decision")
        branches.update([low, high])
        mask = sum(1 << index for index in range(1024) if index & (1 << bit))
        columns.append((columns[high] & mask) | (columns[low] & ~mask))
        levels.append(bit)
    require(set(range(2, len(columns))) <= branches.union(roots), "unused node")
    return [columns[root] for root in roots]


def verify(proof, method, rows):
    (witness,) = struct.unpack_from("<H", proof, 8)
    require(witness == min(rows), "first member")
    body = proof[10:]
    if method == "replay":
        require(list(struct.iter_unpack("<HB", body)) == sorted(rows.items()), "replay")
    else:
        if method == "standpoint":
            require(len(body) == 768, "extensions")
            columns = [
                int.from_bytes(body[i : i + 128], "little") for i in range(0, 768, 128)
            ]
        else:
            columns = diagram(body)
        for bit, actual in enumerate(columns):
            expected = sum(1 << i for i, value in rows.items() if value & (1 << bit))
            require(actual == expected, "missing, extra or mislabelled assignment")


def assess(data, families, key):
    policy, shape, method, mode, grant, _repeat = key
    prepare, search, logged, checking, delivered, left = struct.unpack_from("<6I", data)
    require(prepare + search + logged + checking + delivered + left == grant, "ledger")
    size = 8 if mode == "shared" else 1
    expected = [
        (q, rows) for (p, s, q), rows in families.items() if (p, s) == (policy, shape)
    ]
    count = delivered - 1
    require(0 <= count <= len(expected) * 8, "delivery")
    offset = 24
    certificates = positives = 0
    for i in range(0, count, size):
        condition, rows = expected[i // 8]
        (length,) = struct.unpack_from("<H", data, offset)
        proof = data[offset + 2 : offset + 2 + length]
        require(proof[:8] == binding(policy, shape, condition, method), "scope")
        verify(proof, method, rows)
        offset += 2 + length
        width = min(size, count - i)
        actual = list(struct.unpack_from(f"<{width}H", data, offset))
        require(actual == answers(rows)[i % 8 : i % 8 + width], "incorrect decision")
        positives += actual.count(TRUE)
        offset += width * 2
        certificates += length
    require(offset == len(data) and logged >= certificates, "proof delivery")
    if grant == TOP:
        require(count == len(expected) * 8 and logged == certificates, "cap")
    return count, positives, certificates, checking


def controls(families):
    p, s, q = "support", 15, 3
    rows = families[p, s, q]
    head = binding(p, s, q, "replay")
    full = head + struct.pack("<H", min(rows))
    proof = full + b"".join(struct.pack("<HB", *pair) for pair in sorted(rows.items()))

    def check(data, expected, status="full", condition=q, shape=s, method="replay"):
        args = [BINARY, status, p, str(shape), str(condition), method]
        run = subprocess.run(
            args, input=data, capture_output=True, check=False, timeout=15
        )
        if isinstance(expected, str):
            require(
                run.returncode == 1
                and not run.stdout
                and run.stderr.strip() == f"Error: {expected}".encode(),
                (expected, run),
            )
        else:
            require(
                run.returncode == 0 and run.stdout == struct.pack("<8H", *expected), run
            )

    check(proof, answers(rows))
    check(proof[:-3], "Missing")
    check(proof + struct.pack("<HB", 1023, 19), "Extra")
    check(proof[:12] + bytes([proof[12] ^ 6]) + proof[13:], "Local")
    check(proof[:-1], "Format")
    check(proof[:3] + b"\x01" + proof[4:], "Binding")
    check(proof[:8] + b"\xff\xff" + proof[10:], "Witness")
    check(
        head
        + proof[8:10]
        + b"".join(
            struct.pack("<HB", *row) for row in sorted(families[p, s, 1].items())
        ),
        "Missing",
    )
    check(
        binding(p, s, q, "diagram")
        + proof[8:10]
        + struct.pack("<6HBHH", 2, 0, 0, 0, 0, 0, 1, 0, 2),
        "Dependency",
        method="diagram",
    )
    for status, reason in [
        ("page", UNKNOWN),
        ("assertion", ASSERTED),
        ("truncated", TRUNCATED),
    ]:
        check(proof[:13], answers({min(rows): rows[min(rows)]}, reason), status)
    check(proof, answers(rows, ASSERTED), "assertion")
    check(binding(p, 8, 16, "replay") + b"\xff\xff", [EMPTY] * 8, shape=8, condition=16)
    check(proof, "Request", condition=32)
    # Each mode owes the first refutation as soon as it fits.
    for mode in MODES:
        args = [BINARY, "batch", p, "0", "replay", mode, "4096", "1"]
        raw = subprocess.check_output(args, timeout=15)
        key = (p, 0, "replay", mode, 4096, 0)
        count, _, _, _ = assess(raw, families, key)
        require(count > 0, "lost funded countermodel")


if __name__ == "__main__":
    truth, _measure = load(*sys.argv[1:])
    controls(truth)
    print(
        f"{len(truth)} families, union, countermodel, coverage and refusal controls passed"
    )
