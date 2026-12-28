# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Independent finite products and reference judgments from public inputs."""

import itertools
import json
import sqlite3
import struct
from contextlib import closing
from dataclasses import dataclass
from pathlib import Path

DOMAINS = ("pair", "pressure", "population")
OPS = ("family", "exclusions", "certainty", "inspection")
PRICE = (0, 1, 2, 2)
FIELDS = ("view", "frame", "first", "second")
HEADER = struct.Struct("<BBBII3B")
RANKS = ("normal", "preferred", "deprecated")
YEARS = range(2018, 2026)
BINARY = "target/release/record-transfer"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def projections():
    # The host projects into a set before defining any requests. A held
    # identity, ordering or multiplicity cannot reach the inverse search.
    visible = {
        row["population"] for row in json.loads(Path("berlin.json").read_bytes())
    }
    require(len(visible) == 6, "expected six distinct visible quantities")
    return {
        "pair": [(0, 0), (1, 0)],
        "pressure": list(itertools.product((120, 124), (80, 82))),
        "population": [(x, 0) for x in sorted(visible)],
    }


def mask(ids):
    return sum(1 << i for i in ids)


def arguments(domain, views):
    return [BINARY, domain, ",".join(f"{x}/{y}" for x, y in views)]


@dataclass(frozen=True)
class Query:
    domain: str
    view: tuple
    condition: int

    @property
    def dimensions(self):
        return {
            "pair": (3, 1),
            "pressure": (2, 4),
            "population": (len(RANKS), len(YEARS)),
        }[self.domain]

    @property
    def size(self):
        m, n = self.dimensions
        return 2 * m * n

    @property
    def binding(self):
        if not self.condition:
            field, value = 0, 255
        elif self.domain == "pressure" and self.condition == 3:
            field, value = 2, 3
        else:
            field, value = 1, self.condition - 1
        return HEADER.pack(
            1, 1, DOMAINS.index(self.domain), *self.view, self.condition, field, value
        )

    def reasons(self, index):
        left, right = self.dimensions
        alternate, pos = divmod(index, left * right)
        a, b = divmod(pos, right)
        reasons = set()
        if alternate:
            reasons.add(1)
        if self.domain == "pressure" and a not in ((0,), (1,), (0, 1), (0, 1))[b]:
            reasons.add(2)
        if self.condition:
            witness = b if self.domain == "pressure" and self.condition == 3 else a
            expected = (
                3
                if self.domain == "pressure" and self.condition == 3
                else self.condition - 1
            )
            if witness != expected:
                reasons.add(4)
        return reasons

    @property
    def rows(self):
        return {
            i: divmod(i, self.dimensions[1])
            for i in range(self.size)
            if not self.reasons(i)
        }

    def supports(self):
        rows = self.rows
        result = [0] * 4
        for source, values in rows.items():
            possible = []
            for key in range(4):
                selected = [j for j in (0, 1) if key & (1 << j)]
                matches = [
                    other
                    for other in rows.values()
                    if all(other[j] == values[j] for j in selected)
                ]
                if len(matches) == 1:
                    possible.append(key)
            price = min(k.bit_count() for k in possible)
            for key in possible:
                if key.bit_count() == price:
                    result[key] |= 1 << source
        return struct.pack("<4Q", *result)

    def truth(self):
        # Universal membership uses full formulas, including their negations.
        result = [255] * 8
        for i, (a, b) in self.rows.items():
            first, second = a == 0, b == 0
            formulas = (
                first,
                not first,
                second,
                not second,
                any((first, not first)),
                not all((first, not first)),
                not second or first,
                first == second,
            )
            for k, x in enumerate(formulas):
                if not x and result[k] == 255:
                    result[k] = i
        return result

    def outcomes(self):
        fields = {"pair": (0, 2), "pressure": (0, 1, 2, 3), "population": (0, 2, 3)}[
            self.domain
        ]
        rows = self.rows
        return {
            field: {i: (0, int(b >= 2), a, b)[field] for i, (a, b) in rows.items()}
            for field in fields
        }

    def identify(self, tried):
        if len(self.rows) == 1:
            return bytes([3, 0, 0, 0]), "decision", "unique"
        values = self.outcomes()
        feasible = {f for f in tried if len(set(values[f].values())) == len(self.rows)}
        price = min((PRICE[f] for f in feasible), default=255)
        winners = sorted(f for f in feasible if PRICE[f] == price)
        remaining = {f for f in values.keys() - tried if PRICE[f] <= price}
        lower = min((PRICE[f] for f in remaining), default=price)
        status = 0 if remaining else (1 if winners else 2)
        state = bytes([status, lower, price, mask(winners)])
        if status == 2:
            return state, "decision", "impossible"
        if not winners:
            return state, "unfinished", None
        return (
            state,
            "optimum" if status else "conditional-witness",
            [FIELDS[f] for f in winners],
        )

    def identity(self, topic):
        return f"{self.domain}-{self.view[0]}-{self.view[1]}-{self.condition}-{topic}"

    def requested(self, op):
        if op == 0:
            return [("decision", self.supports().hex()), ("decision", mask(self.rows))]
        if op == 1:
            return [
                ("certified-exclusion", mask(set(range(self.size)) - self.rows.keys()))
            ]
        if op == 2:
            return [("decision", "yes" if x == 255 else "no") for x in self.truth()]
        _, kind, answer = self.identify(set(self.outcomes()))
        return [(kind, answer)]


def suite(views):
    return {
        d: [Query(d, v, c) for v in vs for c in range(4)] for d, vs in views.items()
    }


def judgments(queries, op):
    result = []
    for domain, group in queries.items():
        for q in group:
            for topic, (kind, value) in enumerate(q.requested(op)):
                result.append(
                    {
                        "id": q.identity(topic),
                        "source": domain,
                        "contract": "finite",
                        "kind": kind,
                        "question": f"{OPS[op]} on {q.view}, condition {q.condition}, question {topic}",
                        "answer": value,
                    }
                )
    return result


def sql(queries):
    program = Path("inverse.sql").read_text()
    packet = bytearray()
    answer = bytearray()
    with closing(sqlite3.connect(":memory:")) as db:
        for q in queries:
            params = {
                "domain": q.domain,
                "x": q.view[0],
                "y": q.view[1],
                "condition": q.condition,
            }
            ids = [i for (i,) in db.execute(program, params)]
            require(ids == list(q.rows), ("SQL inverse", q))
            packet.extend(q.binding + bytes([len(ids), *ids]))
            answer.extend(struct.pack("<Q", mask(ids)))
    return packet, answer


def recovery(domain, views, verified):
    """Open the held fields only after a complete unconditioned comparison."""
    require(set(verified) == set(views), "incomplete recovery source")
    if domain != "population":
        held = [(view, i) for view in views for i in Query(domain, view, 0).rows]
        return (
            len(held),
            sum(bool(verified[v] & (1 << i)) for v, i in held),
            sum(verified[v] == 1 << i for v, i in held),
        )
    held = json.loads(Path("berlin.json").read_bytes())
    require(
        len(held) == len({row["statement"] for row in held}) == 7, "held identities"
    )
    contains = unique = 0
    for row in held:
        target = RANKS.index(row["rank"]) * len(YEARS) + YEARS.index(row["year"])
        group = verified[row["population"], 0]
        contains += bool(group & (1 << target))
        unique += group == 1 << target
    return len(held), contains, unique
