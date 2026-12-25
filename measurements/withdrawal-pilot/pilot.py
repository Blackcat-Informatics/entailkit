# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Run the withdrawal pilot and summarise its results.

The procedure and the rules are those of README.md beside this file. Every
line of the results file is one JSON object, and the summary reads nothing
but that file.

    python3 -B pilot.py BINARY RESULTS.jsonl
    python3 -B pilot.py --summary RESULTS.jsonl
"""

import json
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import tempfile

FAMILIES = ("chain", "fanout")
SIZES = (8, 64, 512, 4096)
ARMS = ("rebuild", "maintain")
EXPECTED = {"before": "supported", "after": "neither"}
GREATEST_POWER = 40
PAIRS = 10
DISCARDS = 5
# The sizes whose spread chooses the measure of the time endpoint.
LARGEST = (512, 4096)
# The measures of the time endpoint, in the order of preference.
MEASURES = (
    ("elapsed_ms", "elapsed time"),
    ("cpu_ms", "processor time"),
    ("instructions", "retired instructions"),
)
BOUND = 0.05
EVENTS = {"instructions": "instructions", "task-clock": "cpu_ms"}
WRONG = 3


class PilotError(Exception):
    """A failure that ends the pilot."""


def settled(run, which):
    """Whether a run settles the judgment before or after the withdrawal."""
    judged = run[which]
    return (
        judged is not None
        and judged["answer"] == EXPECTED[which]
        and judged["checked"]
        and not judged["stopped"]
    )


def both(run):
    """Whether a run settles both judgments."""
    return all(settled(run, which) for which in EXPECTED)


def counters(report):
    """The counts that `perf stat -x,` wrote."""
    found = {}
    for line in report.splitlines():
        fields = line.split(",")
        if len(fields) < 3 or line.startswith("#"):
            continue
        event = fields[2]
        key = EVENTS.get(event.split(":")[0])
        if key is None:
            continue
        try:
            found[key] = float(fields[0])
        except ValueError as error:
            raise PilotError(f"perf counted no {event}: {line}") from error
    missing = sorted(set(EVENTS.values()) - set(found))
    if missing:
        raise PilotError(f"perf counted no {', '.join(missing)}:\n{report}")
    found["instructions"] = int(found["instructions"])
    return found


def execute(binary, family, size, arm, ceiling):
    """One run of the binary under `perf stat`, with its costs."""
    with tempfile.TemporaryDirectory() as directory:
        report = Path(directory) / "perf"
        command = [
            "perf", "stat", "-x,", "-e", "instructions:u,task-clock",
            "-o", str(report), "--",
            str(binary), family, str(size), arm, str(ceiling),
        ]
        with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
            process = subprocess.run(command, stdout=out, stderr=err, check=False)
            out.seek(0)
            err.seek(0)
            printed = out.read().decode()
            complaint = err.read().decode(errors="replace")
        if process.returncode not in (0, WRONG):
            raise PilotError(
                f"{' '.join(command)}: status {process.returncode}: {complaint}"
            )
        costs = counters(report.read_text())
    run = json.loads(printed)
    run.update(costs)
    # The binary reads its own elapsed time, peak resident size and major
    # page faults, so none of the three includes `perf`.
    run["elapsed_ms"] = run.pop("elapsed_ns") / 1e6
    run["max_rss_kb"] = run.pop("peak_kb")
    return run


def write(results, record):
    """Appends one line to the results."""
    results.write(json.dumps(record) + "\n")
    results.flush()


def refuse_wrong(run):
    """Ends the pilot on a wrong answer. The line is already written."""
    if "wrong" in run:
        raise PilotError(
            f"wrong answer of {run['arm']} on {run['family']} {run['size']}: "
            f"{run['wrong']}"
        )


def ceilings(binary, results, family, size):
    """Both arms at each power of two until both settle both judgments.

    Returns whether the size was refused, and the least such ceiling or
    None when there is none.
    """
    for power in range(1, GREATEST_POWER + 1):
        runs = []
        for arm in ARMS:
            run = execute(binary, family, size, arm, 1 << power)
            run["phase"] = "ceilings"
            write(results, run)
            refuse_wrong(run)
            if run["refused"] is not None:
                return True, None
            runs.append(run)
        if all(both(run) for run in runs):
            return False, 1 << power
    return False, None


def pair(binary, results, family, size, ceiling, number):
    """One pair, run again while a run of it has a major page fault."""
    order = ARMS if number % 2 == 0 else ARMS[::-1]
    for attempt in range(DISCARDS):
        runs = []
        for position, arm in enumerate(order):
            run = execute(binary, family, size, arm, ceiling)
            run.update(phase="spread", pair=number, attempt=attempt,
                       position=position)
            runs.append(run)
            if "wrong" in run:
                break
        discarded = any(run["majflt"] > 0 for run in runs)
        for run in runs:
            run["discarded"] = discarded
            write(results, run)
        for run in runs:
            refuse_wrong(run)
            if not both(run):
                raise PilotError(
                    f"{run['arm']} on {family} {size} no longer settles both "
                    f"judgments at {ceiling}"
                )
        if not discarded:
            return True
    return False


def spread(binary, results, family, size, ceiling):
    """The pairs of one cell."""
    for number in range(PAIRS):
        if ceiling is None or not pair(binary, results, family, size, ceiling,
                                       number):
            write(results, {"phase": "spread", "family": family, "size": size,
                            "not_measured": True})
            return


def output(command):
    """The first line a command prints."""
    here = Path(__file__).resolve().parent
    done = subprocess.run(command, cwd=here, check=True, capture_output=True,
                          text=True)
    return done.stdout.strip()


def field(path, name):
    """The value of the first line of a /proc file with this name."""
    for line in Path(path).read_text().splitlines():
        key, _, value = line.partition(":")
        if key.strip() == name:
            return value.strip()
    raise PilotError(f"{path} states no {name}")


def host():
    """The facts of the host and of the checkout."""
    return {
        "phase": "host",
        # The name of the host is left out: it identifies a machine and no cost.
        "uname": " ".join([platform.system(), platform.release(), platform.machine()]),
        "cpu": field("/proc/cpuinfo", "model name"),
        "memory": field("/proc/meminfo", "MemTotal"),
        "rustc": output(["rustc", "--version"]),
        "commit": output(["git", "rev-parse", "HEAD"]),
    }


def run_pilot(binary, path, families=FAMILIES, sizes=SIZES):
    """The whole procedure, into a new results file."""
    binary = Path(binary).resolve(strict=True)
    with open(path, "x", encoding="utf-8") as results:
        write(results, host())
        found = {}
        for family in families:
            for size in sizes:
                found[family, size] = ceilings(binary, results, family, size)
        for (family, size), (refused, ceiling) in found.items():
            if not refused:
                spread(binary, results, family, size, ceiling)


def records(path):
    """The lines of a results file."""
    with open(path, encoding="utf-8") as results:
        return [json.loads(line) for line in results]


def least(runs, settles):
    """The least ceiling of the runs that satisfy a test."""
    return min((run["ceiling"] for run in runs if settles(run)), default=None)


def one(run):
    """Whether a run settles a judgment."""
    return any(settled(run, which) for which in EXPECTED)


def ratios(runs, measure):
    """The median and the spread of the ratios of the kept pairs."""
    pairs = {}
    for run in runs:
        if not run["discarded"]:
            pairs.setdefault(run["pair"], {})[run["arm"]] = run[measure]
    values = [arms["maintain"] / arms["rebuild"] for arms in pairs.values()]
    median = statistics.median(values)
    return median, (max(values) - min(values)) / median


def table(heading, rows):
    """A Markdown table."""
    lines = [heading, ["---"] * len(heading), *rows]
    return "\n".join(
        "| " + " | ".join("-" if cell is None else str(cell) for cell in line)
        + " |"
        for line in lines
    )


def rule(spreads, unmeasured):
    """The measure of the time endpoint, from the greatest spread of each
    measure over the cells of the two largest sizes."""
    if unmeasured or not spreads:
        cells = ", ".join(unmeasured) or "every cell of the two largest sizes"
        return f"The rule cannot be applied: not measured: {cells}."
    greatest = {
        key: max(cell[key] for cell in spreads) for key, _ in MEASURES
    }
    for key, name in MEASURES:
        if greatest[key] <= BOUND:
            return (
                f"Measure of the time endpoint: {name}, greatest spread "
                f"{greatest[key]:.2%}. The margin is 10%."
            )
    key, name = min(MEASURES, key=lambda measure: greatest[measure[0]])
    return (
        f"No measure has a spread of at most 5%. The least is {name} at "
        f"{greatest[key]:.2%}, so the margin is {2 * greatest[key]:.2%}."
    )


def summary(path):
    """The summary of a results file as Markdown."""
    lines = records(path)
    facts = [line for line in lines if line["phase"] == "host"]
    if len(facts) != 1:
        raise PilotError(f"{path} does not hold one host line")
    cells = list(dict.fromkeys(
        (line["family"], line["size"]) for line in lines
        if line["phase"] != "host"
    ))
    arm_rows, cell_rows, ratio_rows, spreads, unmeasured = [], [], [], [], []
    for family, size in cells:
        cell = [line for line in lines
                if line.get("family") == family and line.get("size") == size]
        swept = [line for line in cell if line["phase"] == "ceilings"]
        refusal = next((line["refused"] for line in swept
                        if line["refused"] is not None), None)
        if refusal is not None:
            cell_rows.append([family, size, "refused: " + " ".join(
                refusal.split()).replace("|", "\\|"), None])
            continue
        chosen = {arm: [line for line in swept if line["arm"] == arm]
                  for arm in ARMS}
        first = {arm: (least(runs, one), least(runs, both))
                 for arm, runs in chosen.items()}
        ones = [value for value, _ in first.values() if value is not None]
        boths = [value for _, value in first.values() if value is not None]
        complete = len(boths) == len(ARMS)
        top = max(boths) if complete else None
        cell_rows.append([
            family, size,
            f"{min(ones, default='none')} to {top or 'none'}",
            min(boths, default=None),
        ])
        for arm, runs in chosen.items():
            spent = next((line["spent"] for line in runs
                          if line["ceiling"] == top), None)
            arm_rows.append([family, size, arm, *first[arm], top, spent])
        paired = [line for line in cell
                  if line["phase"] == "spread" and "arm" in line]
        if any(line.get("not_measured") for line in cell) or not paired:
            ratio_rows.append([family, size, "not measured", None, None])
            if size in LARGEST:
                unmeasured.append(f"{family} {size}")
            continue
        of_cell = {}
        for key, name in MEASURES:
            median, of_cell[key] = ratios(paired, key)
            kept = sum(not line["discarded"] for line in paired) // len(ARMS)
            ratio_rows.append([family, size, name, f"{median:.4f}",
                               f"{of_cell[key]:.2%} ({kept} pairs)"])
        if size in LARGEST:
            spreads.append(of_cell)
    host_rows = [[key, value] for key, value in facts[0].items()
                 if key != "phase"]
    return "\n\n".join([
        table(["Host fact", "Value"], host_rows),
        table(["Family", "Size", "Grid", "Operating point"], cell_rows),
        table(["Family", "Size", "Arm", "Least ceiling for one",
               "Least ceiling for both", "Spread ceiling",
               "Steps spent there"], arm_rows),
        table(["Family", "Size", "Measure",
               "Median ratio maintain/rebuild", "Spread"], ratio_rows),
        rule(spreads, unmeasured),
    ])


def main(arguments):
    """Runs the command line and returns its status."""
    if len(arguments) != 2:
        print("usage: pilot.py (BINARY | --summary) RESULTS.jsonl",
              file=sys.stderr)
        return 2
    first, path = arguments
    try:
        if first != "--summary":
            run_pilot(first, path)
        print(summary(path))
    except (PilotError, OSError, subprocess.CalledProcessError) as error:
        print(f"pilot: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
