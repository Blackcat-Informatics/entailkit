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
prints the tables of the README from such a file, or from one that is
compressed and named with the ending `.xz`.

The program of the arms is `target/release/indexed-readings` beside this
file, or the path in the environment variable `INDEXED_READINGS`.

The README states the arms, the controls and the rules of the comparison.
"""

import json
import lzma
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
# The policies of the pilot and of the evaluation.
PILOT = ("least", "k3")
# The comparisons of the record: each technique with its baseline and its
# candidate.
TECHNIQUES = {
    "one-theory": ("separate", "partition"),
    "shared-operators": ("partition", "column"),
    "two-predicates": ("column", "encoded"),
}
# The charges that an attempt outside an investigation makes.
CHARGES = ("reading", "maintenance", "search", "evidence", "checking")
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
    *CHARGES,
    "entries",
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


def opened(path):
    """A file of JSON lines, open for reading. A published one is compressed."""
    if pathlib.Path(path).suffix == ".xz":
        return lzma.open(path, "rt", encoding="utf-8")
    return open(path, encoding="utf-8")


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
            for field in ("steps", "entries", "requests", "prepares", "again"):
                count[field] += line[field]
            for field in CHARGES:
                count[field] += line["charges"][field]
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


def spread(values):
    """The median of some ratios with the least and the greatest."""
    if not values:
        return "none"
    return f"{statistics.median(values):.3f} ({min(values):.3f} to {max(values):.3f})"


def shape(source):
    """The number of readings, the share, the bridge and the seed of a source."""
    return tuple(int(part) for part in source.split("_")[1:])


def twin(source):
    """The source without the bridge that shares the seed of one with it."""
    readings, share, _, seed = shape(source)
    return f"accounts_{readings}_{share}_0_{seed}"


def costs(records):
    """The cost of each cell at the greatest ceiling of a pilot.

    A cell is a source, an arm and a policy. Its costs are the medians over
    its repeats, and `work` is its instructions less the median load of its
    source. A cell that stopped has no cost.
    """
    runs = [record for record in records if record["kind"] == "run"]
    top = max(run["ceiling"] for run in runs)
    load, cells = {}, {}
    for record in records:
        if record["kind"] == "load":
            load.setdefault(record["source"], []).append(record["instructions"])
    load = {source: statistics.median(values) for source, values in load.items()}
    for run in runs:
        if run["ceiling"] == top:
            cells.setdefault((run["source"], run["arm"], run["policy"]), []).append(run)
    fields = ("steps", *CHARGES, "entries", "prepares", "peak_kb", "instructions")
    found = {}
    for cell, repeats in cells.items():
        if not any(run["stopped"] for run in repeats):
            found[cell] = {field: statistics.median(run[field] for run in repeats) for field in fields}
            found[cell]["work"] = found[cell]["instructions"] - load[cell[0]]
    return top, load, found


def summary(out):
    """Print the tables of a pilot."""
    with opened(out) as results:
        records = [json.loads(line) for line in results]
    runs = [record for record in records if record["kind"] == "run"]
    top, load, cost = costs(records)
    sources = sorted({run["source"] for run in runs}, key=shape)
    readings = sorted({shape(source)[0] for source in sources})
    shares = sorted({shape(source)[1] for source in sources})
    ceilings = sorted({run["ceiling"] for run in runs})

    def ratio(source, arm, policy, base, under=None, beside=None):
        """The work of a cell over that of another, or none when one stopped."""
        mine = cost.get((source, arm, policy))
        other = cost.get((beside or source, base, under or policy))
        return [mine["work"] / other["work"]] if mine and other else []

    settled = {}
    for run in runs:
        if run["repeat"] == 0:
            cell = settled.setdefault((run["arm"], run["policy"], run["ceiling"]), [0, 0, 0])
            cell[0] += run["agree"]
            cell[1] += run["agree"] == run["judgments"]
            cell[2] += run["judgments"]
    faults = sum(record.get(fault, 0) for record in records for fault in FAULTS)
    judged = settled[ARMS[0], PILOT[0], top][2]
    print(f"Printed judgments settled as the oracle states, of {judged}, and sources settled whole, of {len(sources)}, by ceiling.\n")
    rows = [
        [ceiling, *("{} / {}".format(*settled[arm, policy, ceiling]) for policy in PILOT for arm in ARMS)]
        for ceiling in ceilings
    ]
    print(table(["Ceiling", *(f"{arm}, `{policy}`" for policy in PILOT for arm in ARMS)], rows))
    print(f"\nWrong, foreign and missing judgments and added marks over every run: {faults}.")

    print("\nGreatest steps of an arm on a source, by readings.\n")
    rows = [
        [policy, arm, *(max(int(cost[source, arm, policy]["steps"]) for source in sources
                            if shape(source)[0] == number and (source, arm, policy) in cost) for number in readings)]
        for policy in PILOT for arm in ARMS
    ]
    print(table(["Policy", "Arm", *readings], rows))

    for name, groups, place in (("share and bridge", [(share, bridge) for share in shares for bridge in (0, 1)], slice(1, 3)),
                                ("readings", [(number,) for number in readings], slice(0, 1))):
        print(f"\nWork of the candidate of a technique over its baseline at {top} steps, by {name}.\n")
        rows = []
        for technique, (base, arm) in TECHNIQUES.items():
            for policy in PILOT:
                rows.append([technique, policy, *(
                    spread([value for source in sources if shape(source)[place] == group
                            for value in ratio(source, arm, policy, base)])
                    for group in groups)])
        heads = [f"{group[0]}, {'with' if group[1] else 'without'}" if len(group) == 2 else group[0] for group in groups]
        print(table(["Technique", "Policy", *heads], rows))

    print("\nWork under `k3` over work under `least`, by share, and the sources on which it is above one.\n")
    rows = []
    for arm in ARMS:
        row = [arm]
        for share in shares:
            values = [value for source in sources if shape(source)[1] == share
                      for value in ratio(source, arm, "k3", arm, under="least")]
            row.append(f"{spread(values)}, {sum(value > 1 for value in values)} of {len(values)}")
        rows.append(row)
    print(table(["Arm", *shares], rows))

    print("\nWork on a source with its bridge over work on its twin without it, by share.\n")
    rows = [
        [policy, arm, *(spread([value for source in sources if shape(source)[1:3] == (share, 1)
                                for value in ratio(source, arm, policy, arm, beside=twin(source))]) for share in shares)]
        for policy in PILOT for arm in ARMS
    ]
    print(table(["Policy", "Arm", *shares], rows))

    print("\nMedian steps by charge, entries of evidence and greatest peak resident size, over the sources.\n")
    rows = []
    for policy in PILOT:
        for arm in ARMS:
            cells = [cost[source, arm, policy] for source in sources if (source, arm, policy) in cost]
            rows.append([policy, arm, *(f"{statistics.median(cell[field] for cell in cells):.0f}" for field in (*CHARGES, "entries")),
                         f"{max(cell['peak_kb'] for cell in cells):.0f} kB"])
    print(table(["Policy", "Arm", *CHARGES, "entries", "peak"], rows))

    alike = whole = 0
    for policy in PILOT:
        for source in sources:
            cells = {arm: cost.get((source, arm, policy)) for arm in ARMS}
            if all(cells.values()):
                whole += 1
                alike += sorted(ARMS, key=lambda arm: cells[arm]["steps"]) == sorted(ARMS, key=lambda arm: cells[arm]["work"])
    print(f"\nSteps and work order the four arms alike on {alike} of {whole} sources and policies.")
    parts = [load[source] / cell["instructions"] for (source, _, _), cell in cost.items()]
    print(f"The load is {min(parts):.4f} to {max(parts):.4f} of the instructions of a run.")
    cells = {}
    for run in runs:
        if run["ceiling"] == top:
            cells.setdefault((run["source"], run["arm"], run["policy"]), []).append(run["instructions"])
    print(f"The instructions of the repeats of a cell differ by {max(max(cell) / min(cell) - 1 for cell in cells.values()):.6f} at most.")

    print("\nShare of the steps that a resume of each completed attempt repeats, by readings.\n")
    rows = []
    for arm in ARMS:
        splits = [r for r in records if r["kind"] == "split" and r["arm"] == arm and not r["stopped"]]
        rows.append([arm, *(spread([r["again"] / r["steps"] for r in splits if shape(r["source"])[0] == number]) for number in readings)])
    print(table(["Arm", *readings], rows))

    print("\nOne run that selects every reading over the column arm under `least`, by readings.\n")
    wide = [r for r in records if r["kind"] == "wide" and not r["stopped"]]
    rows = []
    for field, title in (("steps", "Steps"), ("work", "Work")):
        row = [title]
        for number in readings:
            values = []
            for record in wide:
                source, base = record["source"], cost.get((record["source"], "column", PILOT[0]))
                if shape(source)[0] == number and base:
                    mine = record["steps"] if field == "steps" else record["instructions"] - load[source]
                    values.append(mine / base[field])
            row.append(spread(values))
        rows.append(row)
    print(table(["Cost", *readings], rows))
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
