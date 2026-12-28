# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Derive outcomes directly from the source and check every reported receipt."""

import itertools
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

POLICIES = ("support", "clear")
METHODS = ("scan", "overlap", "bound", "split")
MODES = ("separate", "shared")
NAMES = ("identity", "failure", "copy", "swap", "audit", "duplicate", "challenge")
PRICE = (0, 1, 1, 1, 2, 2, 3)
NONE = 255
TOP = 69 << 12


def require(ok, why):
    if not ok:
        raise ValueError(why)


def outcomes(row):
    rival, file, strict = row
    color = ((0, 1, 2), (1, 0, 2))[strict][file]
    return (
        rival,
        int(file == 1),
        int(file == 2),
        color,
        file,
        file,
        (0, 1, 2, 3)[rival],
    )


def cheapest(candidates):
    least = min((PRICE[t] for t in candidates), default=NONE)
    return least, sorted(t for t in candidates if PRICE[t] == least)


@dataclass
class Question:
    key: tuple
    menu: set
    rows: list
    images: dict
    valid: set
    admission: int

    @classmethod
    def create(cls, key, menu, rows, admission=0):
        rivals = {row[0] for row in rows}
        images = {}
        valid = set()
        for test in menu:
            groups = {r: set() for r in rivals}
            for row in rows:
                groups[row[0]].add(outcomes(row)[test])
            images[test] = groups
            if all(groups.values()) and all(
                a.isdisjoint(b) for a, b in itertools.combinations(groups.values(), 2)
            ):
                valid.add(test)
        return cls(key, menu, rows, images, valid, admission)

    def name(self, policy):
        return "-".join(map(str, [policy, *self.key]))

    def receipt(self, proof, method):
        test, tag = proof[:2]
        require(test in self.menu, "forbidden observation")
        sets = self.images[test]
        if tag == 1:
            expected = [sum(1 << x for x in sets.get(r, ())) for r in range(4)]
            require(list(proof[2:]) == expected, "wrong prediction or missing rival")
            require(method == "scan" or test in self.valid, "missing short exclusion")
            return len(self.rows)
        require(method != "scan" and test not in self.valid, "false exclusion")
        if tag == 2:
            i, j = struct.unpack_from("<HH", proof, 2)
            a, b = self.rows[i], self.rows[j]
            require(
                a[0] != b[0] and outcomes(a)[test] == outcomes(b)[test], "no overlap"
            )
            return 2
        require(method == "bound" and tag == 3, "unregistered exclusion")
        size = (4, 2, 2, 3, 3, 3, 4)[test]
        require(
            proof[2:] == bytes([size, 0, 0, 0]) and size < len(sets), "wrong alphabet"
        )
        require(len(set.union(*sets.values())) <= size, "alphabet too small")
        return 0


def sources(coverage):
    sys.path.insert(0, str(Path(coverage).resolve()))
    from oracle import binding, load

    families, measure = load("../joint-relation", "../deception/histories.json")
    suite = {}
    for policy in POLICIES:
        payload = bytearray()
        colors = [(r, r, strict) for r in range(3) for strict in range(2)]
        questions = [
            Question.create((16, 0, i), menu, colors)
            for i, menu in enumerate([{3, 4}, {3, 4, 5}, {3}])
        ]
        for (p, shape, condition), members in families.items():
            if p != policy:
                continue
            proof = binding(p, shape, condition, "replay") + struct.pack(
                "<H", min(members)
            )
            proof += b"".join(
                struct.pack("<HB", *row) for row in sorted(members.items())
            )
            payload.extend(struct.pack("<H", len(proof)) + proof)
            rows = [(i // 256, i // 64 % 4, i % 2) for i in sorted(members)]
            for menu in (0, 1):
                questions.append(
                    Question.create(
                        (shape, condition, menu),
                        set(range(1, 6 + menu)),
                        rows,
                        0 if menu else len(proof) + 1024,
                    )
                )
        require(len(questions) == 99, "wrong family count")
        suite[policy] = (questions, payload)
    return suite, measure


def judgments(suite):
    entries = []
    for policy, (questions, _) in suite.items():
        for q in questions:
            _, winners = cheapest(q.valid)
            shape, condition, menu = q.key
            entries.append(
                {
                    "id": q.name(policy),
                    "source": "inspection",
                    "contract": policy,
                    "question": f"Shape {shape}, condition {condition}, menu {menu}",
                    "kind": "optimum" if winners else "decision",
                    "answer": [NAMES[t] for t in winners] if winners else "impossible",
                }
            )
    return entries


def search_floor(question, method, mode, cache, receipts):
    """Count the work required by the evidence, excluding abandoned search."""
    if not receipts:
        return 0

    def visits(test, size):
        if mode == "separate":
            return 2 * size
        previous = cache.get(test, 0)
        cache[test] = max(previous, size)
        return size + max(0, size - previous)

    # One slot per candidate instrument, including those outside this menu.
    cost = 6 + len(receipts)
    if method == "split":
        # Seven binary partitions over four rivals, then at least one
        # ordering comparison per insertion after the first.
        cost += 28 * len(question.menu) + len(question.menu) - 1
        for test in question.menu:
            cost += visits(test, len(question.rows))
    for proof in receipts:
        test, kind = proof[:2]
        if kind == 1:
            cost += visits(test, len(question.rows))
        elif kind == 2:
            endpoints = struct.unpack_from("<HH", proof, 2)
            cost += visits(test, 1 + max(endpoints))
    return cost


def verify(raw, questions, key):
    policy, method, mode, limit, _ = key
    prepare, search, logged, checked, delivered, left, contract, stop = (
        struct.unpack_from("<6I2B", raw)
    )
    require(
        sum((prepare, search, logged, checked, delivered, left)) == limit, "overspend"
    )
    require(contract == POLICIES.index(policy) and stop in (0, 1), "policy or stop")
    response = []
    pos = 26
    receipts = check_cost = setup = bounded = required = 0
    cache = {}
    for q in questions:
        if pos == len(raw):
            break
        shape, condition, menu, status, lower, upper, mask, count = struct.unpack_from(
            "<8B", raw, pos
        )
        require((shape, condition, menu) == q.key, "different request")
        pos += 8
        setup += 1 + bool(q.admission)
        check_cost += q.admission + len(q.rows)
        if q.admission:
            cache.clear()
        proofs = []
        seen = set()
        for _ in range(count):
            proof = raw[pos : pos + 6]
            require(
                len(proof) == 6 and proof[0] not in seen,
                "missing or duplicate evidence",
            )
            check_cost += 6 + q.receipt(proof, method)
            proofs.append(proof)
            seen.add(proof[0])
            receipts += 1
            pos += 6
        required += search_floor(q, method, mode, cache, proofs)
        price, winners = cheapest(q.valid & seen)
        remaining = {t for t in q.menu - seen if PRICE[t] <= price}
        require(
            upper == price and mask == sum(1 << t for t in winners), "false incumbent"
        )
        require(
            lower == min((PRICE[t] for t in remaining), default=price),
            "false lower bound",
        )
        answer = [NAMES[t] for t in winners] if winners else None
        if remaining:
            require(
                status == 0 and stop and pos == len(raw),
                "missing tie or cheaper exclusion",
            )
            kind = "conditional-witness" if winners else "unfinished"
            bounded += bool(winners)
        elif winners:
            require(status == 1, "missing optimum")
            kind = "optimum"
        else:
            require(status == 2, "missing impossibility")
            kind, answer = "decision", "impossible"
        response.append(
            {
                "judgment": q.name(policy),
                "answer": answer,
                "kind": kind,
                "checked": bool(status or winners),
            }
        )
    require(search >= required, "unpaid search")
    require(pos == len(raw) and delivered == 1 + len(response) + receipts, "delivery")
    require(
        prepare >= setup and logged >= receipts * 6 and checked >= check_cost,
        "unpaid evidence",
    )
    if stop:
        require(
            limit < TOP and (len(response) < len(questions) or not status),
            "unexpected stop",
        )
    else:
        require(len(response) == len(questions), "unanswered")
        require(
            (prepare, logged, checked) == (setup, receipts * 6, check_cost), "charges"
        )
    return response, bounded, [prepare, search, logged, checked, delivered, left]
