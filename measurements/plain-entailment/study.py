# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Measure one fresh release process per run and check its entire response."""

import hashlib
import json
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile
import time

import cases

CPU = 5
TUNING = 12
REPEATS = 3
ORDER = 223819
CAP = 1 << 24


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def counters(command):
    """Measure just the child. A missing or multiplexed counter invalidates a run."""
    result = subprocess.run(
        ["taskset", "-c", str(CPU), "perf", "stat", "-x,", "-e", "instructions:u,cycles:u",
         "--", "prlimit", "--as=536870912", "--", *command],
        capture_output=True, text=True, timeout=30, check=True,
    )
    values = {}
    for line in result.stderr.splitlines():
        if not line.strip():
            continue
        number, _, event, _, running, *_ = line.split(",")
        if float(running) < 99.9:
            raise ValueError(f"multiplexed counter: {line}")
        values[event] = int(number)
    return result.stdout, values["instructions:u"], values["cycles:u"]


def run(binary, layout, profile, steps, path, expected):
    command = [binary, layout, profile]
    _, load, _ = counters([*command, "0", path])
    result, instructions, cycles = counters([*command, str(steps), path])
    header, output = result.split("\n", 1)
    stats = json.loads(header)
    if instructions <= load or stats["steps"] > steps:
        raise ValueError(f"invalid load or ceiling for {layout}: {header}")
    start = time.perf_counter_ns()
    if stats["complete"]:
        cases.check(output, expected)
    elif output.strip():
        raise ValueError("a partial response escaped the shared ceiling")
    return dict(stats, instructions=instructions, cycles=cycles, load=load,
                check_ns=time.perf_counter_ns() - start)


def sources(split, size):
    start = 101 if split == "tuning" else 10001
    for index, shape in enumerate(cases.STRATA):
        for seed in range(start + index * 1000, start + index * 1000 + size):
            yield shape, seed


def jobs(split, size, grid, repeats):
    order = [(shape, seed, ceiling, repeat, layout)
             for shape, seed in sources(split, size) for ceiling in grid
             for repeat in range(repeats) for layout in cases.LAYOUTS]
    random.Random(ORDER).shuffle(order)
    return order


def freeze(binary, folder, build):
    """Keep one verified executable for the loads and measurements of a collection."""
    program = folder / "program"
    shutil.copyfile(binary, program)
    program.chmod(0o500)
    if digest(program) != build:
        raise ValueError("executable differs from the expected build")
    return program


def collect(binary, split, size, grid, repeats, *, build):
    with tempfile.TemporaryDirectory() as folder:
        program = freeze(binary, Path(folder), build)
        path = Path(folder) / "input"
        for shape, seed, ceiling, repeat, layout in jobs(split, size, grid, repeats):
            profile = "simple" if shape == "simple" else "six"
            snapshots = cases.source(shape, seed)
            path.write_text(cases.encode(snapshots), encoding="utf-8")
            expected = cases.answers(snapshots, profile)
            stats = run(program, layout, profile, ceiling, path, expected)
            yield dict(shape=shape, seed=seed, ceiling=ceiling, repeat=repeat, layout=layout,
                       build=build, source_sha256=digest(path), **stats)


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] != "pilot":
        raise SystemExit("usage: python3 -B study.py pilot BINARY")
    for record in collect(sys.argv[2], "tuning", TUNING, [CAP], 1, build=digest(sys.argv[2])):
        print(json.dumps(record), flush=True)
