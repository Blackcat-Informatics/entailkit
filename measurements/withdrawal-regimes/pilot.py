# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Run the withdrawal regimes pilot and summarise its results.

The procedure and the rules are those of README.md beside this file. Every
line of the results file is one JSON object, and the summary reads nothing
but that file.

    python3 -B pilot.py BINARY SOURCES_DIR SWIPL RESULTS.jsonl
    python3 -B pilot.py --summary RESULTS.jsonl
"""

import hashlib
import json
import math
import os
from pathlib import Path
import platform
import signal
import statistics
import subprocess
import sys
import tempfile

ARMS = ("rebuild", "maintain")
FORMS = ("abolished", "incremental")
SCOPES = ("kept", "withdrawn")
JUDGMENTS = ("before", "after")
GREATEST_POWER = 40
PAIRS = 10
DISCARDS = 5
# The seconds one run of the outside method may take.
LIMIT = 600
MEASURES = (
    ("instructions", "retired instructions"),
    ("cpu_ms", "processor time"),
    ("elapsed_ms", "elapsed time"),
)
EVENTS = {"instructions": "instructions", "task-clock": "cpu_ms"}


class PilotError(Exception):
    """A failure that ends the pilot."""


# The oracle. It reads the source itself and shares no code with the engine.

def parse(text):
    """The claims, rules and question of a source."""
    claims, rules, asked = [], [], None
    for line in text.splitlines():
        words = line.split()
        if not words or line.startswith("#"):
            continue
        if words[0] == "claim" and words[1] in SCOPES and len(words) in (3, 4):
            claims.append((words[1], words[2], (words + [None])[3]))
        elif words[0] == "rule" and len(words) >= 3:
            rules.append((words[1], words[2:]))
        elif words[0] == "ask" and len(words) in (2, 3) and asked is None:
            asked = (words[1], (words + [None])[2])
        else:
            raise PilotError(f"no statement: {line}")
    if asked is None:
        raise PilotError("a source without a question")
    return claims, rules, asked


def answer(source, scopes):
    """The answer while reading these scopes, by naive iteration to the
    least model. A relation without an argument holds of None."""
    claims, rules, (relation, constant) = source
    model = {}
    for scope, claimed, argument in claims:
        if scope in scopes:
            model.setdefault(claimed, set()).add(argument)
    changed = True
    while changed:
        changed = False
        for head, body in rules:
            found = set.intersection(*(model.get(atom, set()) for atom in body))
            held = model.setdefault(head, set())
            if not found <= held:
                held |= found
                changed = True
    return "supported" if constant in model.get(relation, ()) else "neither"


def oracle(source):
    """The answers before and after the withdrawal."""
    return {"before": answer(source, SCOPES), "after": answer(source, ("kept",))}


# The outside method.

def term(relation, argument):
    """A Prolog goal of a relation."""
    head = f"'r_{relation}'"
    return head if argument is None else f"{head}({argument})"


def program(name, form, source):
    """A Prolog program that runs one source in one form."""
    claims, rules, (relation, constant) = source
    heads = {head for head, _ in rules}
    claimed = {atom for _, atom, _ in claims}
    arity = {atom: int(argument is not None) for _, atom, argument in claims}
    arity[relation] = int(constant is not None)
    # A rule states one arity for all its relations.
    changed = True
    while changed:
        changed = False
        for head, body in rules:
            atoms = [head, *body]
            known = next((arity[atom] for atom in atoms if atom in arity), None)
            if known is None:
                continue
            for atom in atoms:
                if atom not in arity:
                    arity[atom] = known
                    changed = True
                elif arity[atom] != known:
                    raise PilotError(f"{name}: {atom} has two arities")
    used = dict.fromkeys(
        [atom for head, body in rules for atom in (head, *body)]
        + [atom for _, atom, _ in claims] + [relation])
    # A relation that no rule joins to a claim or to the question takes one
    # argument, as the program under test reads it.
    for atom in used:
        arity.setdefault(atom, 1)

    def quoted(argument):
        return None if argument is None else f"'{argument}'"

    # The clauses of one predicate stand together: the system warns of a
    # predicate whose clauses are apart, and a warning fails the run.
    clauses = {}
    for head, body in rules:
        variable = "X" if arity[head] else None
        goals = ", ".join(term(atom, variable) for atom in body)
        clauses.setdefault(head, []).append(
            f"{term(head, variable)} :- {goals}.")
    lines = []
    for atom in used:
        takes = arity[atom]
        if atom in heads:
            lines.append(f":- table 'r_{atom}'/{takes} as incremental.")
            if atom in claimed:
                variable = "X" if takes else None
                clause = term(atom, variable)
                behind = clause.replace("'r_", "'claim_", 1)
                lines.append(
                    f":- dynamic(['claim_{atom}'/{takes}], "
                    "[incremental(true)]).")
                lines.append(f"{clause} :- {behind}.")
            lines += clauses[atom]
        else:
            lines.append(
                f":- dynamic(['r_{atom}'/{takes}], [incremental(true)]).")
    for scope in SCOPES:
        lines.append(f":- dynamic({scope}/1).")
    for scope, atom, argument in sorted(claims, key=lambda claim: claim[0]):
        clause = term(atom, quoted(argument))
        if atom in heads:
            clause = clause.replace("'r_", "'claim_", 1)
        lines.append(f"{scope}({clause}).")
    goal = term(relation, quoted(constant))
    abolish = "abolish_all_tables," if form == "abolished" else ""
    lines.append(f"""
asked(Answer) :- ( {goal} -> Answer = supported ; Answer = neither ).

run :-
    get_time(Start),
    statistics(inferences, First),
    forall(kept(Claim), assertz(Claim)),
    forall(withdrawn(Claim), assertz(Claim)),
    asked(Before),
    forall(withdrawn(Claim), retract(Claim)),
    {abolish}
    asked(After),
    statistics(inferences, Last),
    get_time(End),
    Elapsed is round((End - Start) * 1.0e9),
    Inferences is Last - First,
    peak(Peak),
    faults(Faults),
    format('{{"source":"{name}","form":"{form}","before":"~w",\\
"after":"~w","elapsed_ns":~d,"inferences":~d,"peak_kb":~d,"majflt":~d}}~n',
           [Before, After, Elapsed, Inferences, Peak, Faults]).

contents(Path, Text) :-
    setup_call_cleanup(open(Path, read, Stream),
                       read_string(Stream, _, Text),
                       close(Stream)).

peak(Peak) :-
    contents('/proc/self/status', Text),
    split_string(Text, "\\n", "", Lines),
    member(Line, Lines),
    split_string(Line, ":", " \\t", ["VmHWM", Value]),
    !,
    split_string(Value, " ", "", [Digits|_]),
    number_string(Peak, Digits).

% Field 12 of the line, the tenth after the bracket that closes the name.
faults(Faults) :-
    contents('/proc/self/stat', Text),
    split_string(Text, ")", "", Parts),
    last(Parts, Rest),
    split_string(Rest, " ", " \\n", Fields),
    nth0(9, Fields, Field),
    number_string(Faults, Field).

main :-
    (   catch(run, Error, (print_message(error, Error), halt(2)))
    ->  true
    ;   halt(3)
    ).
""")
    return "\n".join(lines)


def swipl_command(swipl, path):
    """The command that runs a program without user or site files."""
    return [str(swipl), "-q", "-f", "none", "-F", "none", "--packs=false",
            "--on-error=status", "--on-warning=status",
            "-g", "main", "-t", "halt", str(path)]


def tabling_tests(swipl):
    """What tabling tests the installed system ships."""
    prefix = Path(swipl).parent.parent
    found = sorted(
        str(path.relative_to(prefix)) for path in prefix.rglob("*")
        if path.is_file() and (
            {"test", "tests"} & set(path.relative_to(prefix).parts[:-1])
            or (path.suffix == ".plt" and "tabl" in path.name)
            or (path.name.startswith("test") and "tabl" in path.name))
    )
    if found:
        # A failure of such a test stops the outside method, so a set of
        # tests that this driver does not run must not pass in silence.
        raise PilotError(
            f"the install ships tests that the driver does not run: {found}")
    return "none shipped"


# Runs.

def counters(report, events=None):
    """The counts of these events that `perf stat -x,` wrote."""
    events = EVENTS if events is None else events
    found = {}
    for line in report.splitlines():
        fields = line.split(",")
        if len(fields) < 3 or line.startswith("#"):
            continue
        event = fields[2]
        key = events.get(event.split(":")[0])
        if key is None:
            continue
        try:
            found[key] = float(fields[0])
        except ValueError as error:
            raise PilotError(f"perf counted no {event}: {line}") from error
    missing = sorted(set(events.values()) - set(found))
    if missing:
        raise PilotError(f"perf counted no {', '.join(missing)}:\n{report}")
    found["instructions"] = int(found["instructions"])
    return found


def measure(command, limit=None):
    """One run of a command under `perf stat`: the object it prints with its
    costs, or None when it passes the limit of seconds."""
    with tempfile.TemporaryDirectory() as directory:
        report = Path(directory) / "perf"
        counted = [
            "perf", "stat", "-x,", "-e", "instructions:u,task-clock",
            "-o", str(report), "--", *command,
        ]
        with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
            # A session of its own, so that the limit ends the program and
            # not `perf` alone.
            with subprocess.Popen(counted, stdout=out, stderr=err,
                                  start_new_session=True) as process:
                try:
                    status = process.wait(timeout=limit)
                except subprocess.TimeoutExpired:
                    os.killpg(process.pid, signal.SIGKILL)
                    return None
                except BaseException:
                    os.killpg(process.pid, signal.SIGKILL)
                    raise
            out.seek(0)
            err.seek(0)
            printed = out.read().decode()
            complaint = err.read().decode(errors="replace")
        if status != 0:
            raise PilotError(
                f"{' '.join(command)}: status {status}: {complaint}")
        costs = counters(report.read_text())
    run = json.loads(printed)
    run.update(costs)
    # The program reads its own elapsed time, peak resident size and major
    # page faults, so none of the three includes `perf`.
    run["elapsed_ms"] = run.pop("elapsed_ns") / 1e6
    run["max_rss_kb"] = run.pop("peak_kb")
    return run


def write(results, record):
    """Appends one line to the results."""
    results.write(json.dumps(record) + "\n")
    results.flush()


def judge(run, expected):
    """Marks a run whose definitive answer differs from the oracle."""
    wrong = []
    for which in JUDGMENTS:
        judged = run[which]
        found = judged["answer"] if isinstance(judged, dict) else judged
        if found is not None and found != expected[which]:
            wrong.append(f"{which}: {found}")
    if wrong:
        run["wrong"] = ", ".join(wrong)


def refuse_wrong(run):
    """Ends the pilot on a wrong answer. The line is already written."""
    if "wrong" in run:
        by = run.get("arm") or run["form"]
        raise PilotError(
            f"wrong answer of {by} on {run['source']}: {run['wrong']}")


def settled(run, which, expected):
    """Whether a run settles the judgment before or after the withdrawal."""
    judged = run[which]
    return (
        judged is not None
        and judged["answer"] == expected[which]
        and judged["checked"]
        and not judged["stopped"]
    )


def both(run, expected):
    """Whether a run settles both judgments."""
    return all(settled(run, which, expected) for which in JUDGMENTS)


def engine_run(binary, source, arm, ceiling):
    """One run of the engine."""
    return measure([str(binary), str(source), arm, str(ceiling)])


def ceilings(binary, results, source, expected):
    """Both arms at each power of two until both settle both judgments.

    Returns the least such ceiling, or None when the source is refused or
    there is none.
    """
    for power in range(1, GREATEST_POWER + 1):
        runs = []
        for arm in ARMS:
            run = engine_run(binary, source, arm, 1 << power)
            run["phase"] = "ceilings"
            judge(run, expected)
            write(results, run)
            refuse_wrong(run)
            if run["refused"] is not None:
                return None
            runs.append(run)
        if all(both(run, expected) for run in runs):
            return 1 << power
    return None


def pairs(results, method, source, variants, one, check):
    """Ten pairs of one method on one source.

    `one` runs a variant and returns None past the time limit. `check`
    refuses a run that the pairs cannot use.
    """
    key = "arm" if method == "engine" else "form"
    head = {"phase": "pairs", "method": method, "source": source}
    for number in range(PAIRS):
        order = variants if number % 2 == 0 else variants[::-1]
        for attempt in range(DISCARDS):
            runs = []
            for position, variant in enumerate(order):
                run = one(variant)
                if run is None:
                    write(results, {**head, key: variant, "pair": number,
                                    "attempt": attempt, "timeout": True})
                    return
                run.update(head, pair=number, attempt=attempt,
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
                check(run)
            if not discarded:
                break
        else:
            write(results, {**head, "not_measured": True})
            return


def engine_pairs(binary, results, source, expected, ceiling):
    """The pairs of the two arms."""
    def one(arm):
        run = engine_run(binary, source, arm, ceiling)
        judge(run, expected)
        return run

    def check(run):
        if not both(run, expected):
            raise PilotError(
                f"{run['arm']} on {source.name} no longer settles both "
                f"judgments at {ceiling}")

    pairs(results, "engine", source.name, ARMS, one, check)


def outside_pairs(swipl, results, source, expected, parsed):
    """The pairs of the two forms of the outside method."""
    with tempfile.TemporaryDirectory() as directory:
        written = {}
        for form in FORMS:
            written[form] = Path(directory) / f"{form}.pl"
            written[form].write_text(program(source.name, form, parsed),
                                     encoding="utf-8")

        def one(form):
            run = measure(swipl_command(swipl, written[form]), LIMIT)
            if run is not None:
                judge(run, expected)
            return run

        # Incremental runs first in the first pair.
        pairs(results, "outside", source.name, FORMS[::-1], one,
              lambda run: None)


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


def host(swipl):
    """The facts of the host, of the checkout and of the outside method."""
    return {
        "phase": "host",
        # The name of the host is left out: it identifies a machine and no cost.
        "uname": " ".join([platform.system(), platform.release(),
                           platform.machine()]),
        "cpu": field("/proc/cpuinfo", "model name"),
        "memory": field("/proc/meminfo", "MemTotal"),
        "rustc": output(["rustc", "--version"]),
        "commit": output(["git", "rev-parse", "HEAD"]),
        "swipl": output([str(swipl), "--version"]),
        "tabling_tests": tabling_tests(swipl),
    }


def run_pilot(binary, directory, swipl, path):
    """The whole procedure, into a new results file."""
    binary = Path(binary).resolve(strict=True)
    swipl = Path(swipl).resolve(strict=True)
    sources = sorted(Path(directory).resolve(strict=True).glob("*.txt"))
    if not sources:
        raise PilotError(f"{directory} holds no source")
    with open(path, "x", encoding="utf-8") as results:
        write(results, host(swipl))
        found = []
        for source in sources:
            data = source.read_bytes()
            parsed = parse(data.decode())
            expected = oracle(parsed)
            write(results, {
                "phase": "source", "source": source.name,
                "sha256": hashlib.sha256(data).hexdigest(),
                "expected": expected,
            })
            found.append((source, parsed, expected))
        least_of = {
            source: ceilings(binary, results, source, expected)
            for source, _, expected in found
        }
        for source, parsed, expected in found:
            ceiling = least_of[source]
            if ceiling is not None:
                engine_pairs(binary, results, source, expected, ceiling)
            outside_pairs(swipl, results, source, expected, parsed)


# The summary.

def records(path):
    """The lines of a results file."""
    with open(path, encoding="utf-8") as results:
        return [json.loads(line) for line in results]


def family(source):
    """The family of a source: by share for layered."""
    stem = source.removesuffix(".txt")
    if stem.startswith("layered-"):
        return "layered " + stem.split("-")[1]
    if stem.startswith("chain-"):
        return "chain"
    if stem.startswith("subtree-"):
        # Each slice is a family of its own: they differ in what is withdrawn.
        return "subtree second" if stem.endswith("-second") else "subtree"
    return stem


def table(heading, rows):
    """A Markdown table."""
    lines = [heading, ["---"] * len(heading), *rows]
    return "\n".join(
        "| " + " | ".join("-" if cell is None else str(cell) for cell in line)
        + " |"
        for line in lines
    )


def kept_pairs(lines, over, under):
    """The kept pairs of one method on one source, or why there are none."""
    for line in lines:
        if line.get("timeout"):
            return None, f"not measured: a run passed {LIMIT} seconds"
        if line.get("not_measured"):
            return None, "not measured: major page faults"
    found = {}
    for line in lines:
        if not line["discarded"]:
            key = line.get("arm") or line["form"]
            found.setdefault(line["pair"], {})[key] = line
    whole = [both_of for both_of in found.values()
             if over in both_of and under in both_of]
    if len(whole) != PAIRS:
        return None, f"not measured: {len(whole)} of {PAIRS} pairs"
    return [(pair[over], pair[under]) for pair in whole], None


def ratio(found, measure_of):
    """The median and the spread of the ratios of pairs."""
    values = [over[measure_of] / under[measure_of] for over, under in found]
    median = statistics.median(values)
    return median, (max(values) - min(values)) / median


def seconds(found):
    """The least power of two, in seconds, at least ten times the greatest
    elapsed time."""
    greatest = max(found) * 10 / 1e3
    mantissa, exponent = math.frexp(greatest)
    power = exponent - 1 if mantissa == 0.5 else exponent
    return f"2^{power} = {2.0 ** power:g}"


def summary(path):
    """The summary of a results file as Markdown."""
    lines = records(path)
    facts = [line for line in lines if line["phase"] == "host"]
    if len(facts) != 1:
        raise PilotError(f"{path} does not hold one host line")
    stated = {line["source"]: line for line in lines
              if line["phase"] == "source"}
    ceiling_rows, arm_rows, engine_rows, outside_rows = [], [], [], []
    families = {}
    for source, fact in stated.items():
        expected = fact["expected"]
        of_source = [line for line in lines if line.get("source") == source]
        swept = [line for line in of_source if line["phase"] == "ceilings"]
        refusal = next((line["refused"] for line in swept
                        if line["refused"] is not None), None)
        group = families.setdefault(family(source), {
            "one": [], "both": [], "rebuild": [], "ratios": [],
            "elapsed": [], "open": [], "untimed": [],
        })
        ceiling_rows.append([source, expected["before"], expected["after"],
                             fact["sha256"]])
        first = {}
        for arm in ARMS:
            runs = [line for line in swept if line["arm"] == arm]
            first[arm] = (
                min((run["ceiling"] for run in runs if any(
                    settled(run, which, expected) for which in JUDGMENTS)),
                    default=None),
                min((run["ceiling"] for run in runs if both(run, expected)),
                    default=None),
            )
        boths = [value for _, value in first.values() if value is not None]
        top = max(boths) if len(boths) == len(ARMS) else None
        for arm in ARMS:
            if refusal is not None:
                steps = "refused: " + " ".join(refusal.split()).replace(
                    "|", "\\|")
            else:
                steps = next((
                    line["spent"] for line in swept
                    if line["arm"] == arm and line["ceiling"] == top), None)
            arm_rows.append([source, arm, *first[arm], top, steps])
        group["one"] += [one for one, _ in first.values() if one is not None]
        if top is None:
            group["open"].append(source)
        else:
            group["both"].append(top)
            group["rebuild"].append(first["rebuild"][1])

        engine = [line for line in of_source
                  if line.get("method") == "engine"]
        found, why = (kept_pairs(engine, "maintain", "rebuild") if engine
                      else (None, "not measured: no ceiling"))
        if found is None:
            engine_rows.append([source, why, None, None, None])
            group["ratios"].append(f"{source}: {why}")
        else:
            for key, name in MEASURES:
                median, spread = ratio(found, key)
                engine_rows.append([source, name, f"{median:.4f}",
                                    f"{spread:.2%}", len(found)])
                if key == "instructions":
                    group["ratios"].append(f"{source}: {median:.4f}")

        outside = [line for line in of_source
                   if line.get("method") == "outside"]
        # Every run that finished within the limit states an elapsed time.
        group["elapsed"] += [
            line["elapsed_ms"] for line in outside
            if "elapsed_ms" in line and not line["discarded"]]
        found, why = (kept_pairs(outside, "incremental", "abolished")
                      if outside else (None, "not measured: no run"))
        if found is None:
            outside_rows.append([source, why, None, None, None, None, None])
            group["untimed"].append(source)
        else:
            elapsed = [
                statistics.median(pair[side]["elapsed_ms"] for pair in found)
                / 1e3 for side in (0, 1)]
            for key, name in MEASURES:
                median, spread = ratio(found, key)
                outside_rows.append([
                    source, name, f"{median:.4f}", f"{spread:.2%}",
                    len(found), f"{elapsed[0]:.6f}", f"{elapsed[1]:.6f}"])

    family_rows = []
    for name, group in families.items():
        if group["open"]:
            grid = point = "none: " + ", ".join(group["open"]) + " not settled"
        else:
            grid = f"{min(group['one'])} to {max(group['both'])}"
            point = max(group["rebuild"])
        if group["untimed"]:
            limit = "none: " + ", ".join(group["untimed"]) + " not measured"
        else:
            limit = seconds(group["elapsed"])
        family_rows.append([name, grid, point, limit,
                            "; ".join(group["ratios"])])
    host_rows = [[key, value] for key, value in facts[0].items()
                 if key != "phase"]
    return "\n\n".join([
        table(["Host fact", "Value"], host_rows),
        table(["Source", "Before", "After", "SHA-256"], ceiling_rows),
        table(["Source", "Arm", "Least ceiling for one",
               "Least ceiling for both", "Pairs ceiling",
               "Steps spent there"], arm_rows),
        table(["Source", "Measure", "Median ratio maintain/rebuild",
               "Spread", "Pairs"], engine_rows),
        table(["Source", "Measure", "Median ratio incremental/abolished",
               "Spread", "Pairs", "Median elapsed incremental (s)",
               "Median elapsed abolished (s)"], outside_rows),
        table(["Family", "Grid", "Operating point", "Ceiling in seconds",
               "Instruction ratio maintain/rebuild by source"], family_rows),
    ])


def main(arguments):
    """Runs the command line and returns its status."""
    summarise = len(arguments) == 2 and arguments[0] == "--summary"
    if not summarise and len(arguments) != 4:
        print("usage: pilot.py BINARY SOURCES_DIR SWIPL RESULTS.jsonl\n"
              "       pilot.py --summary RESULTS.jsonl", file=sys.stderr)
        return 2
    try:
        if not summarise:
            run_pilot(*arguments)
        print(summary(arguments[-1]))
    except (PilotError, OSError, subprocess.CalledProcessError) as error:
        print(f"pilot: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
