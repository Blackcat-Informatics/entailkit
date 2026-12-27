# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""The finite inputs and an independent oracle for plain entailment."""

import random

TYPE = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type"
SUB = "http://www.w3.org/2000/01/rdf-schema#subClassOf"
LAYOUTS = ("plain", "uniform", "specialized", "separate")
STRATA = ("simple", "one", "disjoint", "near", "same")
SCALE = (1_000_000, 10_000_000)


def source(shape, seed):
    """Cold graphs, then the same graphs with an insertion, then a withdrawal."""
    rng = random.Random(seed)
    width = rng.randint(6, 15)
    depth = rng.randint(2, 5)
    names = [f"urn:{seed}:{i}" for i in range(width + depth + 3)]
    rng.shuffle(names)
    one = shape in ("simple", "one")
    snapshots = [[], [], []]
    for context in range(1 if one else 4):
        def local(index):
            name = names[index]
            if shape == "disjoint" or (shape == "near" and index == -1):
                return f"{name}:{context}"
            return name

        rows = [(local(i), SUB, local(i + 1)) for i in range(depth)]
        # The second path makes a diamond. Removing a premise on only one
        # path must preserve every answer that the other path still supports.
        if seed % 2:
            rows += [(local(0), SUB, local(depth + 1)), (local(depth + 1), SUB, local(2))]
        rows += [(local(i), TYPE, local(0)) for i in range(depth + 2, len(names) - 1)]
        rows.append((local(-1), TYPE, local(0)))
        if shape == "simple":
            rows += [(local(i), "urn:said", term) for i in range(width)
                     for term in ("@en", "@EN", "*")]
        added = [*rows, (local(-2), TYPE, local(-1))]
        for snapshot, graph in zip(snapshots, (rows, added, added[1:]), strict=True):
            snapshot.append(graph)
    return snapshots


def encode(snapshots):
    """One blank line separates graphs, two separate snapshots."""
    return "\n\n\n".join("\n\n".join("\n".join(" ".join(row) for row in graph)
                                  for graph in snapshot) for snapshot in snapshots) + "\n"


def closure(graph, profile):
    """Enumerate every path from each class without using a rule engine."""
    if profile == "simple":
        return {(s, p, "@en" if o == "@EN" else o) for s, p, o in graph}
    if profile != "six" or any(p not in (TYPE, SUB) for _, p, _ in graph):
        raise ValueError("outside the type and subclass fragment")
    edges = {}
    for s, p, o in graph:
        if p == SUB:
            edges.setdefault(s, set()).add(o)
    result = set()
    for s, p, o in graph:
        stack = [o]
        while stack:
            node = stack.pop()
            if (s, p, node) not in result:
                result.add((s, p, node))
                stack.extend(edges.get(node, ()))
    return result


def answers(snapshots, profile):
    return [closure(graph, profile) for snapshot in snapshots for graph in snapshot]


def check(output, expected, *, projected=False):
    graphs = output.strip().split("\n\n")
    if len(graphs) != len(expected):
        raise ValueError("wrong number of selected graphs")
    for index, (block, wanted) in enumerate(zip(graphs, expected, strict=True)):
        count, *lines = block.splitlines()
        actual = [tuple(line.split()) for line in lines]
        if len(actual) != len(wanted) or set(actual) != wanted:
            raise ValueError(f"wrong closure or duplicate in graph {index}: {set(actual) ^ wanted}")
        if not projected and int(count) != 16 * sum(p == TYPE for _, p, _ in wanted):
            raise ValueError(f"wrong repeated query result in graph {index}")
