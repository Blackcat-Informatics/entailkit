# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Write the four registration records from the public schema before collection."""

import json
from pathlib import Path

from oracle import BINARY, DOMAINS, OPS, judgments, projections, suite
from study import REPEATS, check_case, digest

GRIDS = ((1024, 5), (4096, 7), (4096, 11), (69, 13))
QUESTIONS = (
    "List every inclusion-minimal and least-price identifying assignment for each source and the whole inverse family.",
    "Which candidates can be excluded? Require a checked disposition for every position.",
    "Which of the eight classical formulas hold over the entire nonempty source family?",
    "Which cheapest single field identifies any surviving record? Include every tie, unique survivors and certified impossibility.",
)
METHODS = (
    {
        "filter": "Filter the complete product.",
        "labels": "Join sets of positive field supports with the audit.",
        "diagram": "Reduce the Boolean membership relation by equal branches and common nodes.",
        "sharing": "Retain the index across eight requests per view. Key the family by condition. Never reuse checks.",
        "reset_per_condition": "When sharing, restrict the index to two requests at a time as a separate control.",
    },
    {
        "law": "Exclude a wrong visible magnitude by directional preservation.",
        "invariant": "Check correlated layout and device choices.",
        "complement": "Exclude assignments contradicted by an independent audit.",
    },
    {
        "replay": "List source positions and their classical values.",
        "standpoint": "Encode a finite standpoint and two unary extensions.",
        "diagram": "Compile three columns into a reduced ordered Boolean graph.",
        "sharing": "Check the family once for all eight formulas.",
    },
    {
        "overlap": "Use observed collisions to reject a proposed field.",
        "bound": "Check the declared outcome count before computing values.",
        "split": "Order by the best split in half over binary partitions of field outcomes.",
        "sharing": "Reuse predictions for a source position within one visible view.",
    },
)
RULES = (
    "Compare diagrams shared across eight requests to separate diagrams. Report the two-request control and the lowest separate cost. Retain separate filtering.",
    "Compare all three shortcuts together with unpruned replay. Keep unpruned replay.",
    "Compare sharing to separate verification for each layout. Require all three ratios to pass. Keep separate replay.",
    "Compare alphabet pruning to cost scan with sharing enabled in both. Report each method against its matching scan and every sharing ratio. Retain cost scan.",
)
CHARGES = (
    "Charge each index lookup, product or diagram position, support row and diagram call. Check each position and classify each listed row when explaining.",
    "Charge each enabled probe and each remaining full application. Check a complement with one step, an invariant with three, a preservation law with two and a full replay with six.",
    "Charge each generated position and compilation call. Verify both outgoing edges per node and all 64 positions per proof. Check each position through the first refutation or the whole family.",
    "Charge each field slot, proposal, prediction visit, computed observation, binary split examined and ordering comparison. Check all source positions, each surviving row, each receipt byte and each predicted row or overlap endpoint. Deliver each accepted receipt. Field prices never spend computation steps.",
)


def record(op, queries):
    start, count = GRIDS[op]
    requested = judgments(queries, op)
    allowed = set()
    for q in requested:
        value = q["answer"]
        allowed.update(value if isinstance(value, list) else [value])
    files = [
        "Cargo.toml",
        "Cargo.lock",
        "berlin.json",
        "extract.py",
        "inverse.sql",
        "oracle.py",
        "audit.py",
        "study.py",
        "register.py",
        "../../tools/score.py",
        "../joint-relation/measure.py",
        "../joint-relation/pilot.py",
        "../joint-relation/qualify.py",
        *map(str, sorted(Path("src").glob("*.rs"))),
    ]
    return {
        "schema": "entailkit.case.v1",
        "id": "record-transfer-" + OPS[op],
        "version": 1,
        "operation": QUESTIONS[op],
        "truth_contract": {
            "finite": "Classical finite records with exact forward projection. Use one unconditioned request and three hypothetical complement requests per distinct view. A loss alone imposes no field condition."
        },
        "policies": {"finite": ["finite"]},
        "evidence_grade": "Require an independently checked CPU answer and an exhaustive audit of the retained evidence. Reject an incorrect disposition, changed binding, failed check, undercharge or missing evidence. Score unresolved optima as conditional witnesses only.",
        "oracle": "Independent products over the public views, cross-checked by an in-memory SQLite inverse. Source identifiers, ranks and years of held statements enter recovery alone.",
        "transfers": [],
        "permissions": "Local public view inputs and synthetic audit conditions. One CPU worker, monotonic telemetry, resident memory and hardware counters. No network, external solver or action.",
        "splits": {"tuning": list(DOMAINS), "evaluation": []},
        "costs": "Reserve one status step. Charge setup and delivery per question. Log and check the fourteen binding bytes and proof bytes, counting inspection length bytes only in logging. "
        + CHARGES[op],
        "stop_rules": "Stop before an unaffordable charge. Keep earlier receipts and all spending. Count each unfinished question in the denominator. Reject any invalid result, missing run, changed plan or unmeasurable comparison.",
        "proposals": {
            "prediction": "The registered comparison uses at most ninety percent of the reference net instructions in each domain at complete coverage."
        },
        "arms": ["single", "small", "independent", "cooperating"],
        "techniques": METHODS[op],
        "encodings": {
            "pair": "One visible coordinate and three possible second values.",
            "pressure": "Two editable magnitudes, two orders and four synthetic device identities with two layout constraints.",
            "population": "Six public quantities. Every quantity admits three ranks and eight years. The seven distinct statement identities are held for recovery.",
        },
        "missing_cells": [
            {
                "arm": arm,
                "reason": "One classical record semantics. There is no second logic or transfer.",
            }
            for arm in ("small", "independent", "cooperating")
        ],
        "answers": sorted(allowed, key=str),
        "judgments": requested,
        "source_files": [{"path": path, "sha256": digest(path)} for path in files],
        "source_revision": {
            "item": "Q64",
            "revision": 2588324191,
            "scope": "Structured P1082 values, rank and Gregorian P585 year under CC0. No labels or references.",
            "sha256": "90bea8d6afdd27fd5a232b93338b60e10571f5f8ec7db4fb2b5e61b8674b5c23",
        },
        "open": [],
        "host": "Linux 7.3.8-1-cachyos x86_64, AMD Ryzen AI Max+ 395, CPU 7 performance governor. Limit each process to 512 MiB and each invocation to 15 seconds.",
        "versions": {
            "accounting": "record-transfer-v1",
            "binary": digest(BINARY),
            "rustc": "1.103.0-nightly (47a8f579a 2026-12-20), release, locked, warnings denied",
            "python": "3.13.5",
            "sqlite": "3.49.1",
            "perf": "7.4-1",
        },
        "grid": [
            {"ceiling": start << i, "outside_ceiling": 15 / 2 ** (count - 1 - i)}
            for i in range(count)
        ],
        "operating_point": start << (count - 1),
        "endpoints": {
            "primary_margin": "0.05",
            "time_margin": "0.10",
            "band": "0.05",
            "rule": RULES[op]
            + " Require ratios at most 0.90 at equal complete coverage. Report every paired result, loss, interrupted delivery, cap cost and conditional witness for each domain. The prediction fails to transfer wherever a ratio misses. No change of baseline or policy.",
        },
        "minimum_sources": 2,
        "replications": 3,
        "tolerated_regressions": 0,
        "run_order": "Shuffle all operation, domain, method, reuse mode in numeric order, increasing grant and repeat combinations with CPython Random seed 9711. Pair each run with a zero-batch load. Use one invocation of 64 identical batches per lower point and three repeats of "
        + str(REPEATS[op])
        + " batches at the cap. Compare median net instructions and elapsed time per batch. Publish maximum resident peak. No tuning, rerun or discard.",
        "outside_methods": [],
        "notes": "Descriptive transfer only. Inherit the four grids without fitting them to the new inputs. The first point can already settle small domains. The host projects and reads the commands outside the logical limit. SQLite supplies an independent qualification query only. No measurement of outside systems. The synthetic cases and the statements of one item cannot support population intervals. The repeated population quantity is one view in coverage and two identities in recovery.",
    }


if __name__ == "__main__":
    groups = suite(projections())
    for index, name in enumerate(OPS):
        case = record(index, groups)
        check_case(case)
        with Path(f"case-{name}.json").open("x") as dest:
            print(json.dumps(case, indent=2), file=dest)
