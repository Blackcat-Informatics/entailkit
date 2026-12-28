# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Check the complete registered stream and summarize the operating point."""

import hashlib
import itertools
import json
from collections import defaultdict
from fractions import Fraction
from pathlib import Path


def require(ok, context):
    if not ok:
        raise ValueError(context)


def records():
    for line in Path("results.txt").read_text().splitlines():
        tag, *fields = line.split()
        row = dict(f.split("=", 1) for f in fields)
        require(len(row) == len(fields), line)
        yield tag, row


def total(rows, field):
    return sum(int(r[field]) for r in rows)


def audit(rows, end, edits, expected):
    graph, method = end["graph"], end["method"]
    keys = ["read", "maintain", "search", "log", "check", "output"]
    spent = 0
    good = 0
    for i, row in enumerate(rows):
        edit = row["edit"]
        require(edit == edits[i] and good == i, row)
        require(
            all(int(row[k]) >= 0 for k in (*keys, "bytes", "producer", "checker")), row
        )
        reserve = row["answer"] != "unverified" and i + 1 < len(edits)
        require(int(row["reserved"]) == int(reserve), row)
        spent += sum(int(row[k]) for k in keys)
        require(spent == int(row["spent"]), row)
        if row["answer"] == "unverified":
            require("receipt" not in row and row["output"] == "1", row)
            continue
        pair = [expected[graph, edit, c] for c in ("reach", "visible")]
        require(int(row["answer"]) == pair[0] + 4 * pair[1], row)
        require(len(bytes.fromhex(row["receipt"])) == 32 and row["output"] == "4", row)
        require((row["churn"] == "-") == (method == "rebuild"), row)
        good += 1
    for row in [*rows, end]:
        require(
            sum(int(row[k]) for k in ("spent", "reserved", "remaining"))
            == int(end["ceiling"])
            and int(row["remaining"]) >= 0,
            row,
        )
    for k in [*keys, "bytes"]:
        require(total(rows, k) == int(end[k]), (end, k))
    for side in ("producer", "checker"):
        require(max(int(row[side]) for row in rows) == int(end["peak_" + side]), end)
        require(rows[-1][side] == end[side], end)
    require(int(end["spent"]) == spent and end["reserved"] == "0", end)
    require(
        int(end["verified"]) == 2 * good
        and int(end["unverified"]) == 2 * (len(rows) - good)
        and int(end["unfinished"]) == 2 * (len(edits) - len(rows)),
        end,
    )
    require(good == len(edits) or good < len(rows), end)


def compare(pairs):
    result = []
    for metric in ("bytes", "check"):
        ratios = [Fraction(int(b[metric]), int(f[metric])) for f, b in pairs]
        result.append(
            "/".join(
                str(sum(test(r) for r in ratios))
                for test in (
                    lambda x: x < 1,
                    lambda x: x == 1,
                    lambda x: x > 1,
                    lambda x: 10 * x <= 1,
                )
            )
        )
    both = sum(
        all(10 * int(b[m]) <= int(f[m]) for m in ("bytes", "check")) for f, b in pairs
    )
    return " ".join([*result, str(both)])


def report(case, runs):
    graphs = case["splits"]["evaluation"]
    cap = case["operating_point"]
    for method in case["techniques"]:
        for cell in case["grid"]:
            ceiling = cell["ceiling"]
            ends = [runs[g, ceiling, method][1] for g in graphs]
            counts = [total(ends, k) for k in ("verified", "unverified", "unfinished")]
            print(method, ceiling, *counts)
        keys = (
            "read",
            "maintain",
            "search",
            "log",
            "check",
            "output",
            "spent",
            "bytes",
        )
        print(method, *(f"{k}={total(ends, k)}" for k in keys))
    groups = defaultdict(list)
    for g in graphs:
        full, rebuild, batch = (runs[g, cap, m] for m in ("full", "rebuild", "batch"))
        require(all(r[1]["verified"] == "30" for r in (full, rebuild, batch)), g)
        groups["streams"].append((full[1], batch[1]))
        for i, (f, r, b) in enumerate(zip(full[0], rebuild[0], batch[0], strict=True)):
            require(f["receipt"] == r["receipt"] == b["receipt"], g)
            require(f["churn"] == b["churn"] and f["bytes"] == r["bytes"], g)
            if not i:
                require(
                    f["bytes"] == b["bytes"]
                    and f["check"] == b["check"]
                    and Fraction(f["churn"]) == 0,
                    g,
                )
                continue
            for key in ("updates", g, "churn-" + str(Fraction(f["churn"])), f["edit"]):
                groups[key].append((f, b))
    print("group bytes(W/T/L/10x) check(W/T/L/10x) both(10x)")
    for key, pairs in sorted(groups.items()):
        print(key, compare(pairs))


def main():
    raw = Path("case.json").read_bytes()
    require(
        hashlib.sha256(raw).hexdigest()
        == "d0a45275ceb687784a6c998568fd9d0f0955e1e20033f263146cfe08ca2959c1",
        "case",
    )
    case = json.loads(raw)
    edits = [x["edit"] for k in ("prefix", "suffix") for x in case["generator"][k]]
    expected = {
        (j["source"], j["id"].split("-")[-2], j["contract"]): case["answers"].index(
            j["answer"]
        )
        for j in case["judgments"]
    }
    require(len(expected) == 240, "judgments")
    data = records()
    runs = {}
    for key in itertools.product(
        case["splits"]["evaluation"],
        (x["ceiling"] for x in case["grid"]),
        ("full", "rebuild", "batch"),
    ):
        rows = []
        for tag, row in data:
            require((row["graph"], int(row["ceiling"]), row["method"]) == key, row)
            if tag == "end":
                audit(rows, row, edits, expected)
                runs[key] = rows, row
                break
            require(tag == "step", row)
            rows.append(row)
        else:
            raise ValueError(key)
    for mask in range(16):
        tag, row = next(data)
        require(
            tag == "models"
            and int(row["edges"]) == mask
            and row["selections"] == "64"
            and row["sets"] == "1024"
            and row["parity"] == "exact"
            and 0 < int(row["spent"]) < case["operating_point"],
            row,
        )
    controls = [
        ("swap", 1),
        ("omit-interior", 4),
        ("omit-terminal", len(edits) - 1),
        ("replay", 2),
        ("scope", 1),
        ("prior", 1),
        ("rule-version", 1),
        ("permission", 1),
        ("snapshot", 1),
        ("dependency", 8),
        ("support", 1),
        ("rank", 1),
        ("omit-row", 1),
        ("cycle", 5),
        ("counterproof", 2),
        ("sibling", 2),
        ("predicate", 1),
        ("copy-link", 9),
        ("duplicate", 1),
        ("trailing", 1),
        ("boundary", 1),
    ]
    for (name, generation), (tag, row) in zip(controls, data, strict=True):
        require(
            tag == "control"
            and (row["test"], int(row["at"])) == (name, generation)
            and 0 < int(row["spent"]) < case["operating_point"],
            row,
        )
        if name == "boundary":
            require(
                row["result"] == "unverified-then-verified"
                and 0 <= int(row["stopped"]) == int(row["retry"]) - 1
                and int(row["retry"]) + int(row["stopped"]) <= int(row["spent"]),
                row,
            )
        else:
            require(row["result"] == "rejected", row)
    report(case, runs)


if __name__ == "__main__":
    main()
