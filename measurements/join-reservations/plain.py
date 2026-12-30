# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Replay the EntailKit runs of plain entailment at each recorded ceiling."""

import json
import lzma
import subprocess
import sys
import tempfile
from pathlib import Path

STUDY = Path(__file__).resolve().parents[1] / "plain-entailment"
sys.path.insert(0, str(STUDY))
import cases
import qualify
import study


def emit(key, counts):
    steps = counts["steps"]
    if steps > key["ceiling"] or sum(counts["charges"]) != steps:
        raise ValueError((key, counts))
    fields = ("complete", "steps", "charges", "calls", "proof_bytes")
    print(
        json.dumps(
            {**key, **{field: counts[field] for field in fields}}, separators=(",", ":")
        )
    )


def run(binary, path, key, snapshots, profile, digest):
    path.write_text(cases.encode(snapshots), encoding="utf-8")
    if study.digest(path) != digest:
        raise ValueError(f"input mismatch for {key}")
    command = [binary, key["layout"], profile, str(key["ceiling"]), path]
    header, rows = subprocess.check_output(command, text=True).split("\n", 1)
    counts = json.loads(header)
    if counts["complete"]:
        cases.check(rows, cases.answers(snapshots, profile))
    elif rows.strip() or key["split"] == "intersection":
        raise ValueError(f"incomplete response for {key}")
    emit(key, counts)


def replay(binary, fixtures, path):
    for name in qualify.FIXTURES:
        for row in qualify.conformance(fixtures, name, path, binary):
            emit({"split": name, "layout": row["layout"], "ceiling": study.CAP}, row)
    records = json.loads((STUDY / "qualification.json").read_bytes())
    for row in records["rows"]:
        if row.get("system") == "entailkit":
            seed, phase = row["seed"], row["phase"]
            key = {
                "split": "intersection",
                "seed": seed,
                "phase": phase,
                "layout": "plain",
                "ceiling": study.CAP,
            }
            run(
                binary,
                path,
                key,
                [cases.source("one", seed)[phase]],
                "six",
                row["source_sha256"],
            )
    for split in ("pilot", "evaluation"):
        seen = set()
        with lzma.open(STUDY / f"{split}.jsonl.xz", "rt") as stream:
            for line in stream:
                row = json.loads(line)
                item = row.get("harness", row)
                key = {k: item[k] for k in ("shape", "seed", "layout", "ceiling")}
                identity = tuple(key.values())
                if identity not in seen:
                    seen.add(identity)
                    shape = key["shape"]
                    profile = "simple" if shape == "simple" else "six"
                    run(
                        binary,
                        path,
                        dict(split=split, **key),
                        cases.source(shape, key["seed"]),
                        profile,
                        item["source_sha256"],
                    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        replay(Path(sys.argv[1]), Path(sys.argv[2]), Path(folder) / "input")
