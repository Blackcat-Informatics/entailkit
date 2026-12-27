# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Bind separate release evidence to the registered binaries and raw exports."""

import csv
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import cases
import qualify
from study import digest


def check_ids(path, size):
    """An export must use the finite encoder's canonical natural numbers.

    Python subscripts alone would accept a negative index as an alias.
    """
    with path.open() as stream:
        for pair in csv.reader(stream):
            if len(pair) != 2 or any(not n.isascii() or not n.isdecimal()
                                     or str(int(n)) != n or int(n) >= size for n in pair):
                raise ValueError(f"unregistered term in {path.name}: {pair}")


def certify(binary, donor, nemo, fixtures):
    versions = json.loads(Path("case.json").read_text())["versions"]
    builds = {key: digest(path) for key, path in
              (("entailkit", binary), ("purrdf", donor), ("nemo", nemo))}
    if versions["builds"] != builds or any(digest(path) != pin for path, pin in versions["files"].items()):
        raise ValueError("unregistered build or input program")
    rows = []
    for name in qualify.FIXTURES:
        with TemporaryDirectory() as folder:
            rows.extend(qualify.conformance(fixtures, name, Path(folder) / "input", binary))
    for seed in (11001, 11002):
        for phase, (graph,) in enumerate(cases.source("one", seed)):
            with TemporaryDirectory() as folder:
                root = Path(folder)
                rows.extend(qualify.outside(binary, donor, nemo, seed, phase, graph, root))
                size = len({term for s, _, o in graph for term in (s, o)})
                for dest in ("results", "replay"):
                    for name in qualify.RELATIONS:
                        check_ids(root / dest / f"{name}.csv", size)
    return dict(case=digest("case.json"), builds=builds, verifier=digest(__file__), rows=rows)


if __name__ == "__main__":
    if len(sys.argv) != 5:
        raise SystemExit("usage: python3 -B certify.py BINARY DONOR NMO FIXTURES")
    print(json.dumps(certify(*map(Path, sys.argv[1:])), indent=1))
