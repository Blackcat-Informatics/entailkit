# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Check complete finite inventories, then score synthetic paths and public reports."""

import hashlib
import json
import math
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

import annotations
from annotations import require

PIN = "52ed5a574be701bea1738bd0a3d432aa48f4395c6950e95e3d6d41250abefd07"
METHODS = ("inverse", "independence")


def inputs(directory):
    data = Path("case.json").read_bytes()
    require(hashlib.sha256(data).hexdigest() == PIN, "case digest")
    case = json.loads(data)
    files = [
        Path("histories.json"),
        *(
            directory / f
            for f in (
                "train.jsonl",
                "validation.jsonl",
                "test.jsonl",
                "predictions.json",
            )
        ),
    ]
    raw = {}
    for file, entry in zip(files, case["source_files"], strict=True):
        blob = file.read_bytes()
        require(
            hashlib.sha256(blob).hexdigest() == entry["sha256"],
            "source digest " + file.name,
        )
        raw[file.name] = blob
    return case, json.loads(raw.pop("histories.json")), raw


def execute(ceiling, request):
    response = subprocess.run(
        ["target/release/deception"],
        input=f"{ceiling} {request}",
        text=True,
        capture_output=True,
        check=True,
    )
    lines = [line.split() for line in response.stdout.splitlines()]
    tag, status, spent, left = lines.pop()
    require(
        tag == "end"
        and status in ("complete", "stop")
        and min(int(spent), int(left)) >= 0
        and int(spent) + int(left) == ceiling,
        "ledger",
    )
    return lines, status, int(spent), int(left)


def build(family, clock):
    # Only the observed outcome names cross this boundary. Their
    # extensions and the true generator stay with the scorer.
    records = [r for r in family["records"] if r[4] < clock["message"]]
    available = {r[0] for r in records}
    fields = [len(records)]
    for token, _, atom, sign, _, kind, parent in records:
        fields.extend([token, atom, sign, kind[0], parent or "-"])
    fields.append(len(family["tests"]))
    queries = [("message", "alone")]
    for test in family["tests"]:
        fields.extend([test["id"], test["cost"]])
        queries.extend((test["id"], value) for value in test["outcomes"])
    fields.append(len(family["tuples"]))
    for row in family["tuples"]:
        _, file, readable, allowed, used, _, _, _, frame, _, response, _ = row
        tokens = family["files"][file]
        require(
            set(used + allowed) <= set(readable) <= set(tokens) <= available,
            "access or cutoff",
        )
        fields.extend(
            [file, *map("".join, (tokens, readable, allowed, used)), frame, response]
        )
    fields.append(len(queries))
    for pair in queries:
        fields.extend(pair)
    return " ".join(map(str, fields)), queries


def reference(family, registered):
    causes = [r[0] for r in family["tuples"]]
    truth = {("message", "alone"): causes}
    prices = {"message": 0}
    options = [(len(causes), 0, "none")]
    for test in family["tests"]:
        name = test["id"]
        prices[name] = test["cost"]
        groups = test["outcomes"]
        require(
            Counter(x for group in groups.values() for x in group) == Counter(causes),
            "partition",
        )
        options.append((max(map(len, groups.values())), test["cost"], name))
        truth.update({(name, value): group for value, group in groups.items()})
    for pair, group in truth.items():
        key = "-".join([family["id"], *pair])
        require(registered[key] == group, key)
    return truth, prices, min(options)


def profile_checks(family, method, profiles, choice, expected):
    tests, price, worst = choice
    require((int(worst), int(price), tests) == expected, "test choice")
    scores = {}
    votes = {}
    records = {r[0]: r for r in family["records"]}
    for entry, row in zip(profiles, family["tuples"], strict=True):
        tag, held, projected, positive, negative, response = entry
        require(
            tag == "profile" and held == row[5] and projected == row[6], "signed pairs"
        )
        require(
            response
            == {"follow": "+-", "fixed": "++", "invert": "-+", "select": ".."}[row[10]],
            "response",
        )
        claims = {}
        for token in row[2]:
            r = records[token]
            if r[2] == "p":
                if method == "inverse":
                    while r[-1]:
                        r = records[r[-1]]
                claims[r[0]] = r[3]
        count = Counter(claims.values())
        require((int(positive), int(negative)) == (count["+"], count["-"]), "votes")
        votes[row[0]] = (int(positive), int(negative))
        scores[row[0]] = int(positive) - int(negative)
    return scores, votes


def verify_answer(line, rows, query, truth, scores):
    tag, test, value, *entries = line
    require(tag == "answer" and (test, value) == query, "observation")
    ranks = {}
    for item in entries:
        i, low, high = map(int, item.split(":"))
        require(0 <= i < len(rows), "unknown candidate")
        ranks[rows[i][0]] = low, high
    require(len(ranks) == len(entries), "duplicate cause")
    # A candidate outside a partition must be absent, even on a tie.
    for row in rows:
        name = row[0]
        require((name in ranks) == (name in truth), "wrongful inclusion or exclusion")
    order = sorted((scores[k] for k in truth), reverse=True)
    for name, bounds in ranks.items():
        score = scores[name]
        first = 1 + order.index(score)
        require(bounds == (first, first + order.count(score) - 1), "rank interval")
    return ranks


def trial(family, ceiling, method, inventory, queries, oracle, operating):
    rows = family["tuples"]
    name = family["id"]
    truth, prices, best = oracle
    lines, status, spent, left = execute(ceiling, f"predict {method} {inventory}")
    choice = "unfinished"
    votes = {}
    decisions = {}
    if lines:
        tag, *option = lines[0]
        require(tag == "choose", "missing choice")
        scores, votes = profile_checks(
            family, method, lines[1 : 1 + len(rows)], option, best
        )
        choice = "/".join(option)
        for i, line in enumerate(lines[1 + len(rows) :]):
            query = queries[i]
            decisions[query] = verify_answer(line, rows, query, truth[query], scores)
    missing = len(queries) - len(decisions)
    require((status == "complete") == (missing == 0), "incomplete stream")
    print(
        "ledger",
        name,
        ceiling,
        method,
        status,
        "spent",
        spent,
        "reserved",
        0,
        "remaining",
        left,
        "verified",
        len(decisions),
        "unfinished",
        missing,
        "choice",
        choice,
    )
    for (test, value), ranks in decisions.items():
        summary = ",".join(f"{k}:{lo}-{hi}" for k, (lo, hi) in ranks.items())
        excluded = ",".join(r[0] for r in rows if r[0] not in ranks)
        print(
            "decision",
            name,
            ceiling,
            method,
            test,
            value,
            "price",
            prices[test],
            "rank",
            summary,
            "excluded",
            excluded or "-",
            "false_in",
            0,
            "false_out",
            0,
        )
    if operating:
        require(not missing, "operating coverage")
        for profile, row in zip(lines[1 : 1 + len(rows)], rows, strict=True):
            print(
                "evidence",
                name,
                method,
                row[0],
                "held",
                profile[1],
                "projected",
                profile[2],
                "implication",
                row[7],
                "votes",
                *votes[row[0]],
                "response",
                profile[5],
            )
    return decisions, votes


def generate(family, clock):
    # Build observations independently of the registered partitions.
    # Family, time and audience are fixed across rival causes.
    records = {r[0]: r for r in family["records"] if r[4] < clock["message"]}
    negative = {r[0] for r in records.values() if r[2:4] == ["p", "-"]}
    adverse = {r[0] for r in records.values() if r[2:4] == ["q", "-"]}
    print(
        "scope",
        family["id"],
        family["world"],
        family["speaker"],
        family["audience"],
        clock["fact"],
        clock["message"],
        clock["audit"],
        family["message"],
    )
    for row in family["tuples"]:
        (
            cause,
            file,
            readable,
            allowed,
            used,
            held,
            projected,
            implication,
            frame,
            aim,
            response,
            opportunity,
        ) = row
        if cause == "omit":
            require(
                held[1] == "-"
                and adverse.intersection(allowed)
                and opportunity
                and projected[1] == implication[1] == "0",
                "omission",
            )
        if cause == "palter":
            require(
                family["world_truth"] == held == "+-" and implication == "0+",
                "paltering",
            )
        paths = list(readable)
        for i, t in enumerate(readable):
            while records[t][-1]:
                t = records[t][-1]
                paths[i] += ">" + t
        print(
            "account",
            family["id"],
            cause,
            "file",
            file,
            "read",
            ",".join(paths),
            "allow",
            "".join(allowed),
            "used",
            "".join(used),
            "frame",
            frame,
            "aim",
            aim,
            "opportunity",
            int(opportunity),
            "rule",
            response,
        )
        observations = {
            "file": file,
            "frame": frame,
            "failure": "yes" if negative.intersection(family["files"][file]) else "no",
            "access": "yes" if adverse.intersection(readable) else "no",
            "permission": "yes" if adverse.intersection(allowed) else "no",
        }
        yield (
            cause,
            [
                ("message", "alone"),
                *((t["id"], observations[t["id"]]) for t in family["tests"]),
            ],
        )


def recover(family, method, decisions, histories):
    # A distinct observation is solved only once, even when several paths emit it.
    metrics = Counter()
    for cause, queries in histories:
        for query in queries:
            ranks = decisions[query]
            require(cause in ranks, "wrongful generator exclusion")
            lo, hi = ranks[cause]
            metrics.update(
                paths=1,
                included=1,
                unique_first=int(hi == 1),
                tied_first=int(lo == 1 < hi),
                abstain=int(len(ranks) > 1),
            )
            print(
                "path",
                family["id"],
                method,
                cause,
                *query,
                "included",
                1,
                "survivors",
                len(ranks),
                "rank",
                lo,
                hi,
                "unique_first",
                int(hi == 1),
                "tied_first",
                int(lo == 1 < hi),
                "abstain",
                int(len(ranks) > 1),
            )
    print(
        "recovery",
        family["id"],
        method,
        *(f"{k}={v}" for k, v in metrics.items()),
        "wrongful",
        0,
    )
    return metrics


def forward(family, cap):
    rows = [r for r in family["tuples"] if r[8] == "assert" and r[5][0] in "+-"]
    body = " ".join(r[5][0] for r in rows)
    results, status, spent, left = execute(cap, f"forward {len(rows)} {body}")
    require(status == "complete", "forward coverage")
    for row, response in zip(rows, results, strict=True):
        tag, alternative, mask = response
        # The actual and lit worlds are 0 and 1. Enumerate the receiver's
        # surviving alternatives by the speaker belief at each destination.
        speaker = {0: {int(row[5][0] == "+")}, 1: {1}}
        hearer = {0, 1}
        admitted = {
            dest for dest in hearer if all(state == 1 for state in speaker[dest])
        }
        require(
            tag == "belief"
            and {int(alternative)} == speaker[0]
            and int(mask) == sum(2**x for x in admitted),
            "announcement",
        )
        print(
            "forward",
            row[0],
            "speaker",
            alternative,
            "receiver",
            mask,
            "speaker_believes_p",
            int(alternative),
            "receiver_believes_p",
            int(admitted == {1}),
        )
    print("forward_ledger", cap, "spent", spent, "reserved", 0, "remaining", left)


def dependence(families, votes, cap):
    # Equation 13 at unit copying probability. Order by recording time.
    # A link to any earlier active source gives that occurrence zero
    # independent weight. A lone attributed copy gets one vote.
    spent = 0

    def take(n):
        nonlocal spent
        require(spent + n < cap, "dependence budget")
        spent += n

    for family in families:
        take(len(family["records"]))
        records = {r[0]: r for r in family["records"]}
        for row in family["tuples"]:
            take(1 + len(row[2]))
            totals = Counter()
            earlier = set()
            for token in sorted(row[2], key=lambda k: records[k][4]):
                take(1)
                _, _, atom, sign, _, _, parent = records[token]
                if atom != "p":
                    continue
                take(len(earlier) + int(parent is not None))
                totals[sign] += math.prod(int(prev != parent) for prev in earlier)
                earlier.add(token)
            account = row[0]
            pair = totals["+"], totals["-"]
            take(3)
            require(
                votes["inverse"][account] == pair,
                "independent fraction",
            )
            for technique, counts in [
                ("equation", pair),
                ("independence", votes["independence"][account]),
            ]:
                winners = "".join(
                    sign
                    for sign, n in zip("+-", counts, strict=True)
                    if n == max(counts)
                )
                print("dependence", account, technique, *counts, "winners", winners)
    print(
        "dependence_ledger",
        cap,
        "spent",
        spent,
        "reserved",
        0,
        "remaining",
        cap - spent,
    )


def main(directory):
    case, history, raw = inputs(directory)
    registered = {j["id"]: j["answer"] for j in case["judgments"]}
    families = history["families"]
    for family in families:
        family["records"] = [
            r for r in family["records"] if r[4] < history["clock"]["message"]
        ]
    require(
        [f["id"] for f in families]
        == case["splits"]["tuning"] + case["splits"]["evaluation"],
        "family order",
    )
    cap = case["operating_point"]
    votes = defaultdict(dict)
    overall = defaultdict(Counter)
    for family in families:
        histories = list(generate(family, history["clock"]))
        inventory, queries = build(family, history["clock"])
        oracle = reference(family, registered)
        split = "worked" if family["id"] in case["splits"]["tuning"] else "withheld"
        for point in case["grid"]:
            ceiling = point["ceiling"]
            for method in METHODS:
                decisions, counts = trial(
                    family, ceiling, method, inventory, queries, oracle, ceiling == cap
                )
                if ceiling == cap:
                    votes[method].update(counts)
                    metrics = recover(family, method, decisions, histories)
                    metrics["exact"] = len(decisions)
                    overall[split, method].update(metrics)
    for (split, method), counts in overall.items():
        print(
            "summary",
            split,
            method,
            *(f"{k}={v}" for k, v in counts.items()),
            "false_in=0 false_out=0 wrongful=0",
        )
    for method in METHODS:
        require(
            sum(overall[s, method]["exact"] for s in ("worked", "withheld"))
            == len(registered)
            == 22,
            "formal total",
        )
        require(
            sum(overall[s, method]["paths"] for s in ("worked", "withheld")) == 52,
            "recovery total",
        )
    forward(next(f for f in families if f["id"] == "beacon"), cap)
    dependence(families, votes, cap)
    annotations.evaluate(raw)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
