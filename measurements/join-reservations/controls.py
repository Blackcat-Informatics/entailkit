# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Collect the step reports of the fixed examples and compare the WASI arms."""

import subprocess
import sys
from pathlib import Path

STUDIES = Path(__file__).resolve().parents[1]
PORTABLE = {
    "batch-store-against-rows": ("check", "arms", "engine"),
    "derivation-forms": ("check", "forms"),
    "provenance-columns": ("check", "arms"),
}


def commands():
    yield ("allocations-of-an-investigation",)
    yield ("examples/materialization",)
    yield ("append-only",)
    yield ("rule-closure",)
    for n in ("3", "8", "32"):
        for shape in ("path", "cycle"):
            yield "convergence", shape, n
            yield "convergence", "--resume", shape, n
    for study, modes in PORTABLE.items():
        for mode in modes:
            yield study, mode


def counts(program, output):
    """Drop clocks, resident sizes and allocator observations."""
    for line in output.splitlines():
        if line.startswith(("time ", "peak ", "footprint ", "bound ")):
            continue
        if program == "allocations-of-an-investigation" and " allocations=" in line:
            continue
        if program == "examples/materialization":
            if " steps=" not in line:
                continue
            line = line.split(" ledger_peak=")[0]
        if program == "append-only":
            line = line.split(" allocations=")[0]
        if program == "convergence":
            line = line.split(" native_peak=")[0]
        if program == "batch-store-against-rows" and not line.startswith("check "):
            line = line.rsplit(" ", 1)[0]
        if program == "derivation-forms" and line.split()[0] in (
            "input",
            "deep",
            "bulk",
            "doubling",
        ):
            line = line.rsplit(" ", 2)[0]
        yield line


def collect(target):
    for command in commands():
        program, *args = command
        native = subprocess.check_output(
            [target / "release" / program, *args], text=True
        )
        report = list(counts(program, native))
        if not report:
            raise ValueError(f"no counts for {command}")
        if program in PORTABLE:
            runner = STUDIES / program / "wasi.mjs"
            module = target / "wasm32-wasip1/release" / f"{program}.wasm"
            wasm = subprocess.check_output(["node", runner, module, *args], text=True)
            if report != list(counts(program, wasm)):
                raise ValueError(f"native and WASI reports differ for {command}")
        print(">", *command)
        print(*report, sep="\n")


if __name__ == "__main__":
    collect(Path(sys.argv[1]))
