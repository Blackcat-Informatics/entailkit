# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Offline agreement with public reports. Emit aggregates only."""

import json
import re
from collections import Counter, defaultdict
from fractions import Fraction

GAMES = {"train": (1, 2, 3, 5, 6, 7, 8, 9, 10), "validation": (11,), "test": (4, 12)}
CATEGORIES = {
    "true_positives": (1, 1),
    "false_positives": (0, 1),
    "true_negatives": (0, 0),
    "false_negatives": (1, 0),
}
COLUMNS = {
    "messages",
    "sender_labels",
    "receiver_labels",
    "speakers",
    "receivers",
    "absolute_message_index",
    "relative_message_index",
    "seasons",
    "years",
    "game_score",
    "game_score_delta",
    "players",
    "game_id",
}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def read_games(raw):
    messages = {}
    labels = {}
    roles = defaultdict(set)
    pairs = defaultdict(set)
    for split, games in GAMES.items():
        for line in raw[split + ".jsonl"].splitlines():
            row = json.loads(line)
            require(row.keys() == COLUMNS, "unexpected corpus columns")
            game = row["game_id"]
            require(type(game) is int and game in games, "wrong game split")
            size = len(row["messages"])
            require(
                all(
                    isinstance(row[k], list) and len(row[k]) == size
                    for k in COLUMNS - {"game_id", "players"}
                ),
                "misaligned columns",
            )
            pair = frozenset(row["players"])
            require(
                len(pair) == len(row["players"]) == 2
                and pair not in pairs[game]
                and all(isinstance(p, str) for p in pair),
                "role pair",
            )
            roles[game].update(pair)
            pairs[game].add(pair)
            for i, index in enumerate(row["absolute_message_index"]):
                key = (game, index)
                require(type(index) is int and key not in messages, "message order")
                require(
                    {row["speakers"][i], row["receivers"][i]} == pair, "unknown role"
                )
                text = row["messages"][i]
                require(isinstance(text, str), "message schema")
                messages[key] = text
                sender = row["sender_labels"][i]
                receiver = row["receiver_labels"][i]
                require(
                    type(sender) is bool
                    and (type(receiver) is bool or receiver == "NOANNOTATION"),
                    "label schema",
                )
                labels[key] = (
                    int(not sender),
                    None if receiver == "NOANNOTATION" else int(not receiver),
                )
    require(set(roles) == set(range(1, 13)), "missing game")
    for game in sorted(roles):
        require(len(roles[game]) == 7 and len(pairs[game]) == 21, "missing role")
        prior = set().union(*(roles[j] for j in range(1, game)))
        print(
            "game",
            game,
            "roles",
            len(roles[game]),
            "pairs",
            len(pairs[game]),
            "roles_in_earlier_games",
            len(prior & roles[game]),
            "messages",
            sum(g == game for g, _ in messages),
        )
    return messages, labels


def baseline(text):
    words = re.findall(r"[a-z]+", text, flags=re.ASCII | re.IGNORECASE)
    if not words:
        return None
    return int(any(w.lower() in ("promise", "swear", "guarantee") for w in words))


def align(raw, messages):
    data = json.loads(raw["predictions.json"])
    require(data.keys() == CATEGORIES.keys(), "fixed categories")
    sample = []
    for category, items in data.items():
        for row in items:
            require(
                row.keys() == {"text", "features", "true_label", "predicted_label"}
                and isinstance(row["text"], str)
                and isinstance(row["features"], list)
                and (row["true_label"], row["predicted_label"]) == CATEGORIES[category],
                "fixed prediction schema or category",
            )
            sample.append(row)
    require(len(sample) == 1000, "sample size")
    by_text = defaultdict(list)
    for key, text in messages.items():
        by_text[text].append(key)
    frequency = Counter(r["text"] for r in sample)
    reasons = Counter()
    matched = {}
    for row in sample:
        text = row["text"]
        ids = by_text[text]
        if not ids:
            reasons["unmatched"] += 1
        elif len(ids) != 1 or frequency[text] != 1:
            reasons["ambiguous"] += 1
        else:
            matched[ids[0]] = row
    require(len(matched) + reasons.total() == len(sample), "unaccounted sample row")
    print(
        "alignment",
        len(sample),
        "unmatched",
        reasons["unmatched"],
        "ambiguous",
        reasons["ambiguous"],
        "unique",
        len(matched),
    )
    return matched


def fraction(a, b):
    return f"{a / b:.6f}" if b else "undefined"


def score(game, scope, keys, full, labels, method, predictions):
    for side, role in enumerate(("sender", "receiver")):
        eligible = [k for k in keys if labels[k][side] is not None]
        denominator = sum(labels[k][side] is not None for k in full)
        matrix = Counter(
            (labels[k][side], predictions[k])
            for k in eligible
            if predictions[k] is not None
        )
        n = matrix.total()
        tp, fp, fn, tn = (matrix[p] for p in ((1, 1), (0, 1), (1, 0), (0, 0)))
        f1 = sum(Fraction(hits, max(1, 2 * hits + fp + fn)) for hits in (tp, tn))
        print(
            "metric",
            game,
            scope,
            method,
            role,
            "inputs",
            len(keys),
            "missing",
            len(keys) - len(eligible),
            "eligible",
            len(eligible),
            "decisions",
            n,
            "abstain",
            len(eligible) - n,
            "coverage",
            fraction(n, len(eligible)),
            "eligible_fraction_of_full",
            fraction(len(eligible), denominator),
            "tp",
            tp,
            "fp",
            fp,
            "fn",
            fn,
            "tn",
            tn,
            "macro_f1",
            fraction(f1, 1) if n else "undefined",
        )


def evaluate(raw):
    messages, labels = read_games(raw)
    ordered = sorted(k for k in messages if k[0] in GAMES["test"])
    # Neither baseline receives a label, a message index or the history.
    local = {
        "constant": {k: 0 for k in ordered},
        "words": {k: baseline(messages[k]) for k in ordered},
    }
    matched = align(raw, messages)
    fixed = {k: int(matched[k]["predicted_label"]) for k in ordered if k in matched}
    for split, games in GAMES.items():
        overlap = [k for k in matched if k[0] in games]
        print(
            "overlap",
            split,
            "matched",
            len(overlap),
            "sender_disagreement",
            sum(labels[k][0] != matched[k]["true_label"] for k in overlap),
        )
    for game in (*GAMES["test"], "pooled"):
        full = [k for k in ordered if game == "pooled" or k[0] == game]
        common = [k for k in full if k in fixed]
        for method, predictions in local.items():
            score(game, "all", full, full, labels, method, predictions)
        for method, predictions in {**local, "fixed": fixed}.items():
            score(game, "matched", common, full, labels, method, predictions)
