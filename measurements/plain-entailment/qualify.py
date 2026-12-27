# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Release-only checks. No external executable or public fixture enters a routine gate."""

import csv
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns as now
import xml.etree.ElementTree as ET

import cases
import study

FIXTURES = {
    "rdf01": (
        "d25234dbbda4640e5ae2a895bb2fa176f487a5f874ff8ce833a21a1e78b2e44a",
        "f550df3439ae6e4a8961ff6c50b8047603fa8ff1f803c769d6d5a51d6a54ee8e",
        "85838b51faeaad0a04bc76632ccbeaa4d35f345a30944cc50e5abc969888dbf2",
    ),
    "rdfs04": (
        "11c37c23a649d321a7bfe8bf7c9be257f00adef23a3ae203110fbeb1da358b35",
        "4272770e98bbaf7e1cd721e0e2f97bd97bf837f2ccc64c7e1b4d0987a1ce0b42",
        "3914e4103218df65c63de315b974f32e186edc455275b928c896a355a106fb7c",
    ),
}
RELATIONS = {"member": cases.TYPE, "sub": cases.SUB}
RULES = """sub(?x,?z) :- sub(?x,?y), sub(?y,?z).
member(?x,?z) :- member(?x,?y), sub(?y,?z).
"""


def conformance(directory, name, path, binary):
    files = [directory / f"{name}.{ext}" for ext in ("ttl", "rq", "srx")]
    if tuple(map(study.digest, files)) != FIXTURES[name]:
        raise ValueError(f"unregistered W3C fixture {name}")
    graph, prefixes = [], {"_": "_:"}
    for line in files[0].read_text().splitlines():
        if line.strip():
            s, p, o, dot = line.split()
            if dot != ".":
                raise ValueError(line)
            if s == "@prefix":
                prefixes[p[:-1]] = o[1:-1]
            else:
                graph.append(tuple(cases.TYPE if x == "a" else prefixes[x.split(":")[0]] + x.split(":")[1]
                                   for x in (s, p, o)))
    path.write_text(cases.encode([[graph]]))
    result = ET.parse(files[2])
    if name == "rdf01":
        if result.findtext(".//{*}boolean") != "true":
            raise ValueError("expected positive ASK")
        expected = {(prefixes["ex"] + "b", cases.TYPE, prefixes["rdf"] + "Property")}
        profile = "rdf"
    else:
        expected = {(item.text, cases.TYPE, prefixes["ex"] + "c2") for item in result.iterfind(".//{*}uri")}
        profile = "rdfs"
    for layout in cases.LAYOUTS:
        raw, instructions, cycles = study.counters([binary, layout, profile, str(study.CAP), path])
        header, output = raw.split("\n", 1)
        stats = json.loads(header)
        if not stats["complete"] or stats["steps"] > study.CAP:
            raise ValueError(f"incomplete {name} in {layout}")
        cases.check(output, [expected], projected=True)
        stats["proof_bytes"] = None  # Only ground closure payloads have a counter.
        yield dict(case=name, layout=layout, instructions=instructions, cycles=cycles,
                   raw=1, verified=1, **stats)


def nemo_rows(result, terms):
    rows = []
    for relation, predicate in RELATIONS.items():
        with (result / f"{relation}.csv").open() as stream:
            for s, o in csv.reader(stream):
                rows.append((terms[int(s)], predicate, terms[int(o)]))
    return rows


def trace_file(log):
    """Heaptrack can write either Zstandard or gzip data."""
    files = [path for path in (log.with_suffix(".zst"), log.with_suffix(".gz")) if path.is_file()]
    if len(files) != 1:
        raise ValueError(f"expected exactly one Heaptrack trace at {log}.zst or {log}.gz")
    return files[0]


def heap(command, folder):
    log = folder / "alloc"
    subprocess.run(["heaptrack", "--record-only", "-o", log, *command],
                   capture_output=True, check=True, timeout=30)
    stacks = folder / "peak"
    report = subprocess.run(
        ["heaptrack_print", "-f", trace_file(log), "-F", stacks,
         "--flamegraph-cost-type", "peak", "-p0", "-a0", "-T0"],
        text=True, capture_output=True, check=True, timeout=30)
    calls = re.search(r"calls to allocation functions: (\d+)", report.stdout)
    if not calls:
        raise ValueError(report.stdout)
    return int(calls[1]), sum(int(line.split()[-1]) for line in stacks.read_text().splitlines())


def check(rows, expected):
    if len(rows) != len(expected) or set(rows) != expected:
        raise ValueError(f"duplicate or wrong row: {set(rows) ^ expected}")


def outside(binary, donor, nemo, seed, phase, graph, folder):
    path = folder / "input"
    path.write_text(cases.encode([[graph]]))
    expected = cases.closure(graph, "six")
    key = dict(seed=seed, phase=phase, source_sha256=study.digest(path), rows=len(expected))
    native = study.run(binary, "plain", "six", study.CAP, path, [expected])
    if not native["complete"]:
        raise ValueError("incomplete native intersection")
    yield dict(system="entailkit", raw=1, verified=1, **key, **native)

    raw, instructions, cycles = study.counters([donor, path])
    header, output = raw.split("\n", 1)
    translation, elapsed, allocations, peak = map(int, header.split())
    start = now()
    check([tuple(line.split()) for line in output.strip().splitlines()], expected)
    yield dict(system="purrdf", raw=1, verified=1, **key, translation_ns=translation,
               elapsed_ns=elapsed, check_ns=now() - start, allocations=allocations,
               peak_bytes=peak, instructions=instructions, cycles=cycles)

    start = now()
    terms = sorted({term for s, _, o in graph for term in (s, o)})
    ids = {term: i for i, term in enumerate(terms)}
    kinds = {p: name for name, p in RELATIONS.items()}
    program = folder / "input.rls"
    program.write_text("".join(f"{kinds[p]}({ids[s]},{ids[o]}).\n" for s, p, o in graph) + RULES)
    translation = now() - start
    dest = folder / "results"
    start = now()
    _, instructions, cycles = study.counters([nemo, "-e", "idb", "-D", dest, program])
    elapsed = now() - start
    start = now()
    check(nemo_rows(dest, terms), expected)
    checking = now() - start
    replay = folder / "replay"
    allocations, peak = heap([nemo, "-e", "idb", "-D", replay, program], folder)
    check(nemo_rows(replay, terms), expected)
    yield dict(system="nemo", raw=1, verified=1, **key, translation_ns=translation,
               elapsed_ns=elapsed, check_ns=checking, allocations=allocations,
               peak_bytes=peak, instructions=instructions, cycles=cycles)


def qualify(binary, donor, nemo, fixtures, seeds):
    for name in FIXTURES:
        with TemporaryDirectory() as folder:
            yield from conformance(fixtures, name, Path(folder) / "input", binary)
    for seed in seeds:
        for phase, graphs in enumerate(cases.source("one", seed)):
            with TemporaryDirectory() as folder:
                yield from outside(binary, donor, nemo, seed, phase, graphs[0], Path(folder))


if __name__ == "__main__":
    if len(sys.argv) != 5:
        raise SystemExit("usage: python3 -B qualify.py BINARY DONOR NMO FIXTURES")
    for row in qualify(*map(Path, sys.argv[1:]), seeds=(11001, 11002)):
        print(json.dumps(row), flush=True)
