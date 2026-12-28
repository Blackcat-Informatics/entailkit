# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Qualify the worked finite domain only. No benchmark or external solver."""

import hashlib
import json
import sqlite3
import subprocess
import sys
from contextlib import closing
from pathlib import Path

PIN = "95d9395fca4251bdbdce77200e0fd25c23301dcf67d62cf138b2fbcf3baf8865"
FILES = ["pass", "disputed", "copy"]
CAUSES = ["report", "selection", "repetition", "oversight"]
BINARY = "target/release/joint-relation"
POLICIES = ("support", "clear")


def require(value, what):
    if not value:
        raise ValueError(what)


def import_inspection(path):
    raw = path.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == PIN, "wrong history edition")
    data = json.loads(raw)
    [family] = [f for f in data["families"] if f["id"] == "inspection"]
    records = {r[0]: r for r in family["records"] if r[4] < data["clock"]["message"]}
    sources = []
    for s, name in enumerate(FILES):
        tokens = [records[t] for t in family["files"][name]]
        direct = any(t[3] == "+" and t[5] == "assert" for t in tokens)
        linked = any(t[5] == "copy" and records[t[-1]][3] == "+" for t in tokens)
        adverse = any(t[3] == "-" for t in tokens)
        sources.append((s, direct, linked, adverse))
    pairs = [(CAUSES.index(r[0]), FILES.index(r[1])) for r in family["tuples"]]
    return sources, pairs


def inverse(domain, policy, shape=None):
    sources, pairs = domain
    with closing(sqlite3.connect(":memory:")) as db:
        db.execute("CREATE TABLE sources(s PRIMARY KEY,direct,linked,adverse)")
        db.execute("CREATE TABLE mechanisms(m PRIMARY KEY,s)")
        db.executemany("INSERT INTO sources VALUES(?,?,?,?)", sources)
        db.executemany("INSERT INTO mechanisms VALUES(?,?)", pairs)
        base = Path("inverse.sql").read_text()
        if shape is None:
            return list(db.execute(base, {"clear": policy == "clear"}))
        query = (
            """
        WITH requirements(q) AS (VALUES(0),(1),(2),(4))
        SELECT q,m,s,h,r,signs,price FROM ("""
            + base.strip().removesuffix(";")
            + """)
        CROSS JOIN requirements
        WHERE (q = 0 OR (:shape & 8) <> 0) AND (h & q) = q
          AND (s <> 1 OR (:shape & 1) <> 0)
          AND (h < 8 OR (:shape & 4) <> 0)
          AND ((:shape & 2) = 0 OR (h & CASE m WHEN 0 THEN 4 WHEN 1 THEN 1 WHEN 2 THEN 2 ELSE 8 END) <> 0)
        ORDER BY q,m,s,h,r
        """
        )
        return list(db.execute(query, {"clear": policy == "clear", "shape": shape}))


def packet(rows, policy):
    return (
        b"JR01" + bytes([POLICIES.index(policy)]) + b"".join(bytes(row) for row in rows)
    )


def run(data, policy, error=None):
    done = subprocess.run(
        [BINARY, policy], input=data, capture_output=True, check=False
    )
    if error:
        require(
            done.returncode == 1
            and not done.stdout
            and done.stderr.startswith(b"Error: " + error.encode()),
            error,
        )
        return None
    require(done.returncode == 0, done.stderr)
    return done.stdout.decode().splitlines()


def unpack(bits):
    return {i for i in range(32) if int(bits) & (1 << i)}


def check(rows, policy):
    lines = run(packet(rows, policy), policy)
    require(len(lines) == 24, "one result for every pair and quantifier")
    keys = {(m, s, q) for m in range(4) for s in range(3) for q in ("some", "every")}
    for line in lines:
        m, s, q, allowed, small, cheap = line.split()
        key = (int(m), int(s), q)
        keys.remove(key)
        views = [
            {row[2] for row in rows if row[:2] == key[:2] and row[3] == r}
            for r in range(2)
        ]
        fit = views[0] & views[1] if q == "every" else views[0] | views[1]
        require(unpack(allowed) == fit, "reading coverage")
        # The three hand-derived minimal explanations cost 2, 2 and 3.
        # For every reading of a copy each also needs verification.
        extra = 16 if key[1] == 2 and q == "every" else 0
        minima = {v + extra for v in (1, 6, 8)} if fit else set()
        cheapest = {v + extra for v in (1, 6)} if fit else set()
        require(unpack(small) == minima and unpack(cheap) == cheapest, "minimum or tie")
    require(not keys, "missing classification")
    expected = {(0, 0), (2, 2)}
    if policy == "support":
        expected.update({(1, 1), (3, 1)})
    require({row[:2] for row in rows} == expected, "projected preimages")


def damage(rows):
    def reject(proposed, reason):
        run(packet(proposed, "support"), "support", reason)

    # Each projection occurs. The sincere report cannot have the copy file.
    require(
        any(row[0] == 0 for row in rows) and any(row[1] == 2 for row in rows),
        "projections",
    )
    reject([*rows, (0, 2, 1, 0, 1, 2)], "Unsupported")
    reject([row for row in rows if row[:3] != (0, 0, 6)], "Missing")
    reject([row for row in rows if row[:4] != (2, 2, 17, 1)], "Missing")
    reject([*rows, rows[0]], "Duplicate")
    reject([*rows, (0, 0, 3, 0, 1, 3)], "Unsupported")
    reject([*rows, (0, 0, 9, 0, 1, 5)], "Unsupported")
    reject([*rows, (0, 0, 32, 0, 1, 0)], "Unsupported")
    reject([*rows, (2, 2, 1, 1, 1, 2)], "Unsupported")
    m, s, h, r, signs, price = rows[0]
    for altered in [(m, s, h, r, signs | 2, price), (m, s, h, r, signs, price + 1)]:
        reject([altered, *rows[1:]], "Unsupported")
    proof = packet(rows, "support")
    run(proof, "clear", "Header")
    run(proof[:-1], "support", "Malformed")


def main(path):
    domain = import_inspection(path)
    for policy in POLICIES:
        rows = inverse(domain, policy)
        check(rows, policy)
        if policy == "support":
            damage(rows)
        print(policy, "verified witnesses", len(rows), "classifications", 24)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
