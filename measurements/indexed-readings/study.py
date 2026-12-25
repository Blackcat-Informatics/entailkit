#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0
"""Compare the arms of the study of indexed readings with its oracle.

    study.py check MODE CEILING FILE [FILE ...]
    study.py expect FILE EXPECTED
    study.py stop CEILING FILE [FILE ...]
    study.py answers MODE FOLDER FILE [FILE ...]
    study.py pilot REPEATS CEILINGS FOLDER OUT FILE [FILE ...]
    study.py summary OUT

`check` runs every arm and every control under every policy on each file
and compares each judgment with the oracle in MODE, `exhaustive` or
`least`. It prints one JSON line for each arm and policy and exits with 1
when an arm gives a wrong judgment, rests a judgment on a claim of a
reading that no bridge of the judgment reaches, or adds a mark by a
withdrawal, and when a control is not rejected under any policy.

`expect` compares the oracle with the judgments that a file states by
hand. `stop` runs the arms under a ceiling that is too low and exits with
1 when a judgment is decided wrongly or nothing is left open.

`answers` writes the judgments of the oracle on each file, under the
policies that its mode answers, into FOLDER. `pilot` measures every arm
under the policies `least` and `k3` on each file, once at each ceiling of
the list and REPEATS times at the greatest, with a load run beside each
repeat, compares each run with the answers of FOLDER in the mode `least`,
and appends one JSON line for each run to OUT. At the greatest ceiling it
also runs each arm once with the word `split` and the arm `wide` once
under a ceiling of 2 to the power 27. It needs `perf`. `summary`
prints the tables of the README from such a file.

The program of the arms is `target/release/indexed-readings` beside this
file, or the path in the environment variable `INDEXED_READINGS`.

The README states the arms, the controls and the rules of the comparison.
"""

import json
import os
import pathlib
import statistics
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
# The program of the arms, or the path that the environment names.
BINARY = pathlib.Path(os.environ.get("INDEXED_READINGS", HERE / "target" / "release" / "indexed-readings"))
ORACLE = HERE / "oracle.py"
ARMS = ("column", "partition", "encoded", "separate")
# The column layout in which a request selects every reading. It is
# checked as an arm and measured once for each source.
WIDE = "wide"
WIDE_CEILING = 2**27
CONTROLS = ("merged", "explode", "decorrelate")
POLICIES = ("least", "least-t", "fde", "fde-t", "k3", "k3-weak", "lp", "classical")
# The policies under which the oracle in the mode least answers every theory.
DECIDED = ("least", "least-t", "fde", "fde-t", "k3", "k3-weak")
# The policies of the pilot.
PILOT = ("least", "k3")
# What a comparison counts, and the counts that are faults of an arm.
COUNTS = (
    "judgments",
    "agree",
    "open",
    "unevaluated",
    "wrong",
    "foreign",
    "added",
    "missing",
    "steps",
    "requests",
    "prepares",
    "again",
    "stopped",
)
FAULTS = ("wrong", "foreign", "added", "missing")
# The policies whose designated values have no opposition.
EXACT = ("least-t", "fde-t")
SIDES = {
    "reading": ("support", "opposition"),
    "family": (
        "universal_support",
        "universal_opposition",
        "uncontested_support",
        "uncontested_opposition",
    ),
}


class StudyError(Exception):
    """A run that cannot be compared."""


def lines(command):
    """The JSON lines that a command prints."""
    done = subprocess.run(command, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        raise StudyError(f"{' '.join(map(str, command))}: {done.stderr.strip()}")
    return [json.loads(line) for line in done.stdout.splitlines()]


def oracle(mode, path, policies):
    """The judgments of the oracle, by theory, request and policy."""
    found = lines([sys.executable, "-B", ORACLE, mode, path, *policies])
    return {key(line): line for line in found}


def answers(mode, folder, paths):
    """Write the judgments of the oracle on each file into a folder."""
    folder.mkdir(parents=True, exist_ok=True)
    policies = POLICIES if mode == "exhaustive" else DECIDED
    for path in paths:
        command = [sys.executable, "-B", ORACLE, mode, path, *policies]
        done = subprocess.run(command, capture_output=True, text=True, check=False)
        if done.returncode != 0:
            raise StudyError(f"the oracle on {path}: {done.stderr.strip()}")
        (folder / f"{path.stem}.{mode}.jsonl").write_text(done.stdout, encoding="utf-8")
    return 0


def answered(mode, folder, path):
    """The judgments that `answers` wrote for a file."""
    stored = folder / f"{path.stem}.{mode}.jsonl"
    found = [json.loads(line) for line in stored.read_text(encoding="utf-8").splitlines()]
    return {key(line): line for line in found}


def key(line):
    """What names one judgment, or one refusal."""
    return (line["theory"], line.get("id"), line.get("policy"))


def bridges(path):
    """The origin and the target of each bridge of each theory of a file."""
    found, readings, name = {}, {}, path.stem
    for line in path.read_text(encoding="utf-8").splitlines():
        words = line.split()
        if words[:1] == ["=="]:
            name, readings = words[1], {}
        elif words[:1] == ["reading"] and len(words) == 6:
            readings[tuple(words[2:6])] = words[1]
        elif words[:1] == ["bridge"] and len(words) == 14:
            origin, target = readings.get(tuple(words[2:6])), readings.get(tuple(words[7:11]))
            found.setdefault(name, {})[words[1]] = (origin, target)
    return found


def foreign(line, declared):
    """Whether a judgment rests on a claim that no bridge of it reaches."""
    reach = set(line["members"]) if line["kind"] == "family" else {line["reading"]}
    crossed = [declared.get(name) for name in line["bridges"]]
    if None in crossed:
        return True
    grew = True
    while grew:
        grew = False
        for origin, target in crossed:
            if target in reach and origin not in reach:
                reach.add(origin)
                grew = True
    return any(claim[0] not in reach for claim in line["depends"])


def verdict(expected, got):
    """How a judgment stands to the oracle: it agrees, is left open, is not
    evaluated or is wrong."""
    if expected is None or "refused" in expected or "refused" in got:
        same = expected is not None and expected.get("refused") == got.get("refused")
        return "agree" if same else "wrong"
    if got["status"] == "not-evaluated" != expected["status"]:
        return "unevaluated"
    opened = False
    for side in SIDES[got["kind"]]:
        if got.get(side) == "unknown":
            opened = True
        elif got.get(side) != expected[side]:
            return "wrong"
    if opened:
        return "open"
    return "agree" if got["status"] == expected["status"] else "wrong"


def added(before, after, supports):
    """Whether a withdrawal gives a judgment a mark that it lacked.

    The marks read are support and opposition in a reading and the two
    universal judgments of a family. An uncontested judgment can begin to
    hold when a claim goes, and so can a designation that excludes
    opposition, so neither is read.
    """
    if after["policy"] in EXACT:
        return False
    kinds = SIDES[after["kind"]][:2]
    kinds = kinds if supports else kinds[1:]
    return any(after.get(side) == "yes" and before.get(side) == "no" for side in kinds)


def compare(path, mode, arm, policy, ceiling, expected, got=None):
    """The counts of one arm under one policy on one file."""
    if got is None:
        got = lines([BINARY, path, arm, policy, str(ceiling)])
    declared = bridges(path)
    defaults = {
        name
        for name, text in theories(path).items()
        if any(" ~" in line for line in text if line.startswith("rule "))
    }
    count = {name: 0 for name in COUNTS}
    first = None
    seen = {}
    printed = set()
    for line in got:
        kind = line.get("kind")
        if kind == "process":
            continue
        if kind == "spend":
            for field in ("steps", "requests", "prepares", "again"):
                count[field] += line[field]
            count["stopped"] += line["stopped"]
            continue
        count["judgments"] += 1
        printed.add(key(line))
        want = expected.get(key(line))
        if want is None and mode == "least":
            raise StudyError(f"the oracle has no judgment {key(line)}")
        result = verdict(want, line)
        if result == "unevaluated" and line["theory"] not in defaults:
            result = "wrong"
        if "refused" not in line:
            seen[key(line)] = line
            if foreign(line, declared.get(line["theory"], {})):
                result = "foreign"
            before = seen.get((line["theory"], line["id"].removesuffix(".after"), policy))
            if line["id"].endswith(".after") and before is not None:
                if added(before, line, line["theory"] not in defaults):
                    result = "added"
        count[result] += 1
        if result in FAULTS and first is None:
            first = {"result": result, "got": line, "expected": want}
    # A judgment of the oracle that the arm does not print.
    for name in sorted(expected, key=str):
        if name[2] in (policy, None) and name not in printed:
            count["missing"] += 1
            first = first or {"result": "missing", "expected": expected[name]}
    return count, first


def theories(path):
    """The lines of each theory of a file."""
    found, name = {}, path.stem
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.startswith("== "):
            name = line[3:].strip()
        else:
            found.setdefault(name, []).append(line)
    return found


def check(mode, ceiling, paths):
    """Compare every arm and control with the oracle."""
    policies = POLICIES if mode == "exhaustive" else DECIDED
    totals, firsts = {}, {}
    for path in paths:
        expected = oracle(mode, path, policies)
        for arm in (*ARMS, WIDE, *CONTROLS):
            for policy in policies:
                count, first = compare(path, mode, arm, policy, ceiling, expected)
                total = totals.setdefault((arm, policy), {name: 0 for name in COUNTS})
                for field, value in count.items():
                    total[field] += value
                firsts.setdefault((arm, policy), first)
                firsts[arm, policy] = firsts[arm, policy] or first
    failed = False
    for (arm, policy), total in totals.items():
        print(json.dumps({"arm": arm, "policy": policy, **total}))
        if arm in CONTROLS:
            continue
        if any(total[fault] for fault in FAULTS):
            failed = True
            first = firsts[arm, policy]
            print(json.dumps({"arm": arm, "policy": policy, "first": first}), file=sys.stderr)
        if policy in DECIDED and total["open"]:
            failed = True
            print(f"the arm {arm} leaves a judgment open under {policy}", file=sys.stderr)
    for control in CONTROLS:
        rejected = sum(
            total[fault] for (arm, _), total in totals.items() if arm == control for fault in FAULTS
        )
        if not rejected:
            failed = True
            print(f"the control {control} is not rejected", file=sys.stderr)
    return int(failed)


def expect(path, stated):
    """Compare the oracle with judgments stated by hand."""
    expected = oracle("exhaustive", path, POLICIES)
    faults = checked = 0
    for number, line in enumerate(stated.read_text(encoding="utf-8").splitlines(), 1):
        words = line.split()
        if not words or words[0].startswith("#"):
            continue
        if len(words) < 3:
            raise StudyError(f"{stated}:{number}: a line states at least three words")
        theory, request, policy, *rest = words
        if request == "refused":
            got = expected.get((theory, None, None), {})
            same = got.get("refused") == policy
        else:
            status, values = rest[0] if rest else None, rest[1:]
            got = expected.get((theory, request, policy))
            if got is None:
                raise StudyError(f"{stated}:{number}: the oracle has no such judgment")
            sides = [got[side] for side in SIDES[got["kind"]] if got[side] is not None]
            same = got["status"] == status and sides == values
        checked += 1
        if not same:
            faults += 1
            print(f"{stated}:{number}: the oracle states {json.dumps(got)}", file=sys.stderr)
    print(json.dumps({"stated": checked, "faults": faults}))
    return int(faults > 0)


def stop(ceiling, paths):
    """Run the arms under a ceiling that leaves judgments open."""
    failed = False
    for arm in ARMS:
        total = {"judgments": 0, "agree": 0, "open": 0, "wrong": 0, "stopped": 0}
        for path in paths:
            expected = oracle("exhaustive", path, DECIDED)
            for policy in DECIDED:
                count, _ = compare(path, "exhaustive", arm, policy, ceiling, expected)
                for field in total:
                    total[field] += count[field]
                total["wrong"] += count["foreign"] + count["added"] + count["missing"]
        print(json.dumps({"arm": arm, "ceiling": ceiling, **total}))
        failed |= bool(total["wrong"]) or not total["open"] or not total["stopped"]
    return int(failed)


def measured(command):
    """The lines of a command and what `perf stat` counts of it."""
    with tempfile.TemporaryDirectory() as folder:
        report = pathlib.Path(folder) / "perf"
        events = "instructions:u,task-clock"
        counted = ["perf", "stat", "-x,", "-e", events, "-o", report, "--", *command]
        done = subprocess.run(counted, capture_output=True, text=True, check=False)
        if done.returncode != 0:
            raise StudyError(f"{' '.join(map(str, command))}: {done.stderr.strip()}")
        counts = {}
        for line in report.read_text(encoding="utf-8").splitlines():
            fields = line.split(",")
            if len(fields) > 2 and fields[2].startswith("instructions"):
                counts["instructions"] = int(float(fields[0]))
            elif len(fields) > 2 and fields[2].startswith("task-clock"):
                counts["cpu_ms"] = float(fields[0])
    if len(counts) != 2:
        raise StudyError("perf counted no instructions or no time")
    printed = [json.loads(line) for line in done.stdout.splitlines()]
    process = printed[-1]
    counts.update({field: process[field] for field in ("elapsed_ns", "peak_kb", "majflt")})
    return printed, counts


def pilot(repeats, ceilings, folder, out, paths):
    """Measure the arms on tuning sources and append each run to a file."""
    failed = False
    with out.open("a", encoding="utf-8") as results:

        def write(record):
            results.write(json.dumps(record) + "\n")
            results.flush()

        for path in paths:
            expected = answered("least", folder, path)
            for ceiling in ceilings:
                last = ceiling == ceilings[-1]
                for repeat in range(repeats if last else 1):
                    if last:
                        _, counts = measured([BINARY, path, ARMS[0], PILOT[0], "load"])
                        write({"source": path.stem, "kind": "load", "repeat": repeat, **counts})
                    for arm in ARMS:
                        for policy in PILOT:
                            command = [BINARY, path, arm, policy, str(ceiling)]
                            got, counts = measured(command)
                            count, _ = compare(path, "least", arm, policy, ceiling, expected, got)
                            failed |= any(count[fault] for fault in FAULTS)
                            run = {"source": path.stem, "kind": "run", "arm": arm, "policy": policy}
                            write({**run, "ceiling": ceiling, "repeat": repeat, **count, **counts})
                if last:
                    # One more run of each arm resumes each completed
                    # attempt, to split its steps.
                    for arm in ARMS:
                        got = lines([BINARY, path, arm, PILOT[0], str(ceiling), "split"])
                        count, _ = compare(path, "least", arm, PILOT[0], ceiling, expected, got)
                        failed |= any(count[fault] for fault in FAULTS)
                        run = {"source": path.stem, "kind": "split", "arm": arm, "policy": PILOT[0]}
                        write({**run, "ceiling": ceiling, **count})
                    got, counts = measured([BINARY, path, WIDE, PILOT[0], str(WIDE_CEILING)])
                    count, _ = compare(path, "least", WIDE, PILOT[0], WIDE_CEILING, expected, got)
                    failed |= any(count[fault] for fault in FAULTS)
                    run = {"source": path.stem, "kind": "wide", "arm": WIDE, "policy": PILOT[0]}
                    write({**run, "ceiling": WIDE_CEILING, **count, **counts})
    return int(failed)


def table(heading, rows):
    """A table in Markdown."""
    out = ["| " + " | ".join(str(cell) for cell in heading) + " |", "|" + "---|" * len(heading)]
    out += ["| " + " | ".join(str(cell) for cell in row) + " |" for row in rows]
    return "\n".join(out)


def middle(values):
    """The median of some values, to three places."""
    return f"{statistics.median(values):.3f}"


def summary(out):
    """Print the tables of a pilot."""
    records = [json.loads(line) for line in out.read_text(encoding="utf-8").splitlines()]
    runs = [record for record in records if record["kind"] == "run"]
    top = max(run["ceiling"] for run in runs)
    load = {}
    for record in records:
        if record["kind"] == "load":
            load.setdefault(record["source"], []).append(record["instructions"])
    load = {source: statistics.median(values) for source, values in load.items()}
    ceilings = sorted({run["ceiling"] for run in runs})
    rows = []
    for arm in ARMS:
        for policy in PILOT:
            row = [arm, policy]
            for ceiling in ceilings:
                cell = [r for r in runs if (r["arm"], r["policy"], r["ceiling"], r["repeat"]) == (arm, policy, ceiling, 0)]
                settled = sum(r["agree"] for r in cell)
                row.append(f"{settled} of {sum(r['judgments'] for r in cell)}")
            cell = [r for r in runs if (r["arm"], r["policy"]) == (arm, policy)]
            row.append(sum(r[fault] for r in cell for fault in FAULTS))
            rows.append(row)
    print("Judgments settled as the oracle states, by ceiling.\n")
    print(table(["Arm", "Policy", *ceilings, "Faults"], rows))

    def cost(source, arm, policy, field):
        cell = [r for r in runs if (r["source"], r["arm"], r["policy"], r["ceiling"]) == (source, arm, policy, top)]
        values = [r[field] for r in cell if not r["stopped"]]
        if not values:
            return None
        value = statistics.median(values)
        return value - load[source] if field == "instructions" else value

    sources = sorted({run["source"] for run in runs})
    for field, title in (("steps", "Steps"), ("instructions", "Work"), ("prepares", "Preparations")):
        rows = []
        for policy in PILOT:
            for arm in ARMS:
                row = [policy, arm]
                for readings in sorted({int(source.split("_")[1]) for source in sources}):
                    group = [s for s in sources if int(s.split("_")[1]) == readings]
                    ratios = []
                    for source in group:
                        mine, base = cost(source, arm, policy, field), cost(source, "separate", policy, field)
                        if mine is not None and base:
                            ratios.append(mine / base)
                    stopped = len(group) - len(ratios)
                    cell = f"{middle(ratios)} ({min(ratios):.3f} to {max(ratios):.3f})" if ratios else "none"
                    row.append(cell + (f", {stopped} stopped" if stopped else ""))
                rows.append(row)
        print(f"\n{title} of an arm over those of the separate arm at {top} steps, by readings.\n")
        counts = sorted({int(source.split("_")[1]) for source in sources})
        print(table(["Policy", "Arm", *counts], rows))
    rows = []
    for arm in ARMS:
        ratios = []
        for source in sources:
            richer, plain = cost(source, arm, "least", "instructions"), cost(source, arm, "k3", "instructions")
            if richer is not None and plain:
                ratios.append(plain / richer)
        rows.append([arm, middle(ratios) if ratios else "none", len(ratios)])
    print("\nWork under `k3` over work under `least`, by arm.\n")
    print(table(["Arm", "Median", "Sources"], rows))
    shares = sorted({int(source.split("_")[2]) for source in sources})
    rows = []
    for arm in ARMS:
        row = [arm]
        for share in shares:
            ratios = []
            for source in sources:
                richer, plain = cost(source, arm, "least", "instructions"), cost(source, arm, "k3", "instructions")
                if int(source.split("_")[2]) == share and richer is not None and plain:
                    ratios.append(plain / richer)
            above = sum(ratio > 1 for ratio in ratios)
            row.append(f"{middle(ratios)}, {above} of {len(ratios)} above one" if ratios else "none")
        rows.append(row)
    print("\nWork under `k3` over work under `least`, by the share of the common account.\n")
    print(table(["Arm", *shares], rows))
    rows = []
    for arm in ARMS[:-1]:
        row = [arm]
        for readings in sorted({int(source.split("_")[1]) for source in sources}):
            group = [s for s in sources if int(s.split("_")[1]) == readings]
            cells = {}
            for policy in PILOT:
                pairs = [(cost(s, arm, policy, "instructions"), cost(s, "separate", policy, "instructions")) for s in group]
                cells[policy] = [mine / base for mine, base in pairs if mine is not None and base]
            if not cells["least"] or not cells["k3"]:
                row.append("none")
                continue
            richer = statistics.median(cells["k3"])
            low, high = min(cells["least"]), max(cells["least"])
            word = "inside" if low <= richer <= high else "outside"
            row.append(f"{richer:.3f} {word} {low:.3f} to {high:.3f}")
        rows.append(row)
    print("\nMedian ratio to the separate arm under `k3` against the range under `least`, by readings.\n")
    print(table(["Arm", *sorted({int(source.split("_")[1]) for source in sources})], rows))
    orders = {}
    for field in ("steps", "instructions"):
        for policy in PILOT:
            for source in sources:
                costs = [(cost(source, arm, policy, field), arm) for arm in ARMS]
                if all(value is not None for value, _ in costs):
                    orders[field, policy, source] = [arm for _, arm in sorted(costs)]
    cells = [(policy, source) for (field, policy, source) in orders if field == "steps"]
    alike = sum(orders["steps", policy, source] == orders.get(("instructions", policy, source)) for policy, source in cells)
    print(f"\nSteps and work order the four arms alike on {alike} of {len(cells)} sources and policies.")
    shares = []
    for policy in PILOT:
        for source in sources:
            cell = [r for r in runs if (r["source"], r["arm"], r["policy"], r["ceiling"]) == (source, "separate", policy, top)]
            if cell:
                shares.append(load[source] / statistics.median(r["instructions"] for r in cell))
    print(f"The load is {min(shares):.3f} to {max(shares):.3f} of the instructions of a run of the separate arm.")
    rows = []
    counts = sorted({int(source.split("_")[1]) for source in sources})
    splits = [record for record in records if record["kind"] == "split"]
    for arm in ARMS:
        row = [arm]
        for readings in counts:
            cell = [r for r in splits if r["arm"] == arm and int(r["source"].split("_")[1]) == readings]
            shares = [r["again"] / r["steps"] for r in cell if r["steps"] and not r["stopped"]]
            row.append(middle(shares) if shares else "none")
        rows.append(row)
    print("\nShare of the steps that a resume of each completed attempt repeats, by readings.\n")
    print(table(["Arm", *counts], rows))
    rows = []
    wide = {r["source"]: r for r in records if r["kind"] == "wide" and not r["stopped"]}
    for field, title in (("steps", "Steps"), ("instructions", "Work")):
        row = [title]
        for readings in counts:
            ratios = []
            for source, record in wide.items():
                base = cost(source, "column", PILOT[0], field)
                mine = record[field] - (load[source] if field == "instructions" else 0)
                if int(source.split("_")[1]) == readings and base:
                    ratios.append(mine / base)
            row.append(f"{middle(ratios)} ({min(ratios):.3f} to {max(ratios):.3f})" if ratios else "none")
        rows.append(row)
    print("\nOne run that selects every reading over the column arm under `least`, by readings.\n")
    print(table(["Cost", *counts], rows))
    rows = []
    for policy in PILOT:
        for arm in ARMS:
            ratios = []
            for source in sources:
                kind, readings, share, bridge, seed = source.split("_")
                if bridge != "1":
                    continue
                plain = "_".join((kind, readings, share, "0", seed))
                mine, base = cost(source, arm, policy, "instructions"), cost(plain, arm, policy, "instructions")
                if mine is not None and base:
                    ratios.append(mine / base)
            cell = f"{middle(ratios)} ({min(ratios):.3f} to {max(ratios):.3f})" if ratios else "none"
            rows.append([policy, arm, cell, len(ratios)])
    print("\nWork on a source with its bridge over work on the same source without it.\n")
    print(table(["Policy", "Arm", "Ratio", "Pairs"], rows))
    return 0


def main(arguments):
    """Run the command line."""
    try:
        match arguments:
            case ["check", ("exhaustive" | "least") as mode, ceiling, *paths] if paths:
                return check(mode, int(ceiling), [pathlib.Path(path) for path in paths])
            case ["expect", path, stated]:
                return expect(pathlib.Path(path), pathlib.Path(stated))
            case ["stop", ceiling, *paths] if paths:
                return stop(int(ceiling), [pathlib.Path(path) for path in paths])
            case ["answers", ("exhaustive" | "least") as mode, folder, *paths] if paths:
                return answers(mode, pathlib.Path(folder), [pathlib.Path(path) for path in paths])
            case ["pilot", repeats, ceilings, folder, out, *paths] if paths:
                ceilings = sorted(int(ceiling) for ceiling in ceilings.split(","))
                paths = [pathlib.Path(path) for path in paths]
                return pilot(int(repeats), ceilings, pathlib.Path(folder), pathlib.Path(out), paths)
            case ["summary", out]:
                return summary(pathlib.Path(out))
    except StudyError as error:
        print(f"study: {error}", file=sys.stderr)
        return 2
    print(__doc__.strip(), file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
