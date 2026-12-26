# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Make the one evaluation of the record of indexed readings and report it.

The rules are those of `run_order`, `costs` and `endpoints` in
architecture/research/case-indexed-readings.json. README.md states the
commands.

    python3 -B evaluate.py run --published OPTIONS RESULTS.jsonl
    python3 -B evaluate.py rehearse --repeats N OPTIONS RESULTS.jsonl SOURCE ...
    python3 -B evaluate.py validate RESULTS.jsonl[.xz]
    python3 -B evaluate.py report RESULTS.jsonl[.xz]

OPTIONS are `--program FILE --sources DIR`, and `run` also takes
`--build COMMIT`.

The results file is a journal that is only appended to. A run that
delivered its line is one line in the schema of tools/score.py, with one
more member `harness`. Every other line is an event. What stands is read
from the journal alone, by the same code when an evaluation runs, when it
is continued and when it is reported.

The process layer is that of the harness of the withdrawal regimes, which
this file imports and does not change.
"""

import argparse
import collections
import fcntl
from fractions import Fraction
import hashlib
import importlib.util
import json
import lzma
import math
import os
from pathlib import Path
import signal
import statistics
import subprocess
import sys

import study

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
RECORD = ROOT / "architecture/research/case-indexed-readings.json"
REGIMES = ROOT / "measurements/withdrawal-regimes"
# What the program and the harness are built from.
BUILT_FROM = (
    "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo", "crates",
    "measurements/withdrawal-pilot", "measurements/indexed-readings",
    "measurements/withdrawal-regimes/evaluate.py",
    "measurements/withdrawal-regimes/pilot.py", "tools/score.py",
    "architecture/research/case-indexed-readings.json",
)


def _load_regimes():
    """The harness of the withdrawal regimes. It has the name of this file
    and imports its pilot from its own folder."""
    spec = importlib.util.spec_from_file_location(
        "withdrawal_evaluate", REGIMES / "evaluate.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    sys.path.insert(0, str(REGIMES))
    try:
        spec.loader.exec_module(module)
    finally:
        sys.path.remove(str(REGIMES))
    return module


regimes = _load_regimes()
score = regimes.score
EvaluationError = regimes.EvaluationError
Launch = regimes.Launch
# The one place that starts a process of the program.
launch_counted = regimes.launch_counted
# The seconds after which a process is ended.
LIMIT = regimes.LIMIT

# The order of the strata in `run_order`.
STRATA = tuple(f"share-{share}{bridge}" for share in (0, 50, 100)
               for bridge in ("", "-bridge"))
POLICIES = study.PILOT
# Each arm of the study as the state of each technique of the record, in
# the order in which each technique is added to the one before.
ARMS = {
    "separate": {"one-theory": False, "shared-operators": False,
                 "two-predicates": False},
    "partition": {"one-theory": True, "shared-operators": False,
                  "two-predicates": False},
    "column": {"one-theory": True, "shared-operators": True,
               "two-predicates": False},
    "encoded": {"one-theory": True, "shared-operators": True,
                "two-predicates": True},
}
# The order of the arms in each repeat: a Latin square in which each arm
# also follows each other arm once.
SQUARE = (("separate", "partition", "encoded", "column"),
          ("partition", "column", "separate", "encoded"),
          ("column", "encoded", "partition", "separate"),
          ("encoded", "separate", "column", "partition"))
ATTEMPTS = 10
EVENT_SCHEMA = "entailkit.evaluation.v1"
REHEARSED_SCHEMA = "entailkit.rehearsal.v1"
# What the program says when an answer comes without its evidence.
LOST = "without its evidence"

Slot = collections.namedtuple("Slot", "source ceiling repeat arm policy")


# The record.

def restricted(case, sources, policies=POLICIES):
    """The record with these sources and the judgments of these policies
    alone. It fixes the same rules for them."""
    contracts = {contract for policy in policies
                 for contract in case["policies"][policy]}
    part = regimes.restricted(case, sources)
    return dict(part, judgments=[
        judgment for judgment in part["judgments"]
        if judgment["contract"] in contracts])


def evaluation_sources(case):
    """The sources of the evaluation, in the order of `run_order`."""
    strata = case["splits"]["strata"]
    if tuple(strata) != STRATA:
        raise EvaluationError("the harness knows other strata than the record")
    return [source for name in STRATA for source in strata[name]]


def block(repeat):
    """The eight cells of one repeat, in order: each an arm and a policy.

    The two policies of an arm follow each other, and the one that runs
    first alternates from arm to arm and from repeat to repeat."""
    return [(arm, policy)
            for place, arm in enumerate(SQUARE[repeat % len(SQUARE)])
            for policy in (POLICIES if (place + repeat) % 2 == 0
                           else POLICIES[::-1])]


def registered(case, sources, repeats):
    """Every run in the order of `run_order`."""
    for source in sources:
        for point in case["grid"]:
            for repeat in range(repeats):
                for arm, policy in block(repeat):
                    yield Slot(source, point["ceiling"], repeat, arm, policy)


# The journal.

def arm_of(run):
    """The arm of the study that a run is of."""
    return next(arm for arm, states in ARMS.items()
                if states == run["techniques"])


def slot_of(run):
    """The repeat of a cell that a run is."""
    return Slot(run["source"], run["ceiling"], run["harness"]["repeat"],
                arm_of(run), run["policy"])


def as_scored(run):
    """A run line in the schema of the tool, that of a rehearsal included."""
    return dict(run, schema=score.RUN_SCHEMA)


class Journal:
    """The results file and what stands by it.

    The responses of a run are held at the operating point alone. They are
    on every line of the file."""

    def __init__(self, path, operating_point, rehearsal=False, writable=False):
        self.rehearsal = rehearsal
        self.operating_point = operating_point
        self.head = None
        # The lines read or written.
        self.lines = 0
        # The run that stands as each repeat of a cell, and why each of the
        # rejected ones is.
        self.runs = {}
        self.rejected = {}
        # The number of the next run, one that is discarded included.
        self.next = 0
        # How many attempts each repeat has had in each round.
        self.attempts = collections.Counter()
        # The repeats set aside, in order, and those not measured.
        self.aside = []
        self.unmeasured = set()
        self.discarded = 0
        self.seen = collections.Counter()
        path = Path(path)
        if path.suffix == ".xz":
            if writable:
                raise EvaluationError("a compressed file is not continued")
            self.file = lzma.open(path)
        else:
            self.file = open(path, "a+b" if writable else "rb")
        try:
            self.read(path, writable)
        except BaseException:
            self.file.close()
            raise

    def read(self, path, writable):
        """Reads the file into the state."""
        if writable:
            try:
                fcntl.flock(self.file, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError as error:
                raise EvaluationError(f"{path} is in use") from error
        self.file.seek(0)
        whole, fragment = 0, b""
        for text in self.file:
            if not text.endswith(b"\n"):
                fragment = text
                break
            whole += len(text)
            line = json.loads(text)
            if line.get("rehearsal", False) != self.rehearsal:
                raise EvaluationError(
                    f"{path} is not of this kind: a rehearsal is no part of "
                    "an evaluation")
            self.apply(line)
        if fragment and not writable:
            raise EvaluationError(f"{path} ends inside a line")
        if fragment:
            # A stop of the host can cut the last line. It is kept as text.
            self.file.truncate(whole)
            self.event("fragment", text=fragment.decode(errors="replace"))

    def close(self):
        """Closes the file and frees it for another process."""
        self.file.close()

    def write(self, line):
        """Appends one line, on the disk before anything else is run."""
        if self.rehearsal:
            line = {"rehearsal": True, **line}
        text = json.dumps(line, separators=(",", ":"))
        self.file.write(text.encode() + b"\n")
        self.file.flush()
        os.fsync(self.file.fileno())
        self.apply(line)

    def event(self, name, **fields):
        """Appends an event."""
        self.write({"schema": EVENT_SCHEMA, "event": name, **fields})

    def apply(self, line):
        """Reads one line into the state."""
        self.lines += 1
        event = line.get("event")
        if event in (None, "uncounted-rejection", "discarded-run"):
            run = line.get("run", line)
            slot, number = slot_of(run), run["harness"]["number"]
            if number != self.next or slot in self.runs:
                raise EvaluationError(
                    f"the run {number} is out of its order or replaces one "
                    "that stands")
            self.next += 1
            self.attempts[slot, run["harness"]["round"]] += 1
            if event == "discarded-run":
                if run["harness"]["rejected"]:
                    raise EvaluationError(
                        f"the rejected run {number} is discarded")
                self.discarded += 1
                self.seen.update(line["seen"])
                return
            if slot.ceiling != self.operating_point:
                run = {name: value for name, value in run.items()
                       if name != "responses"}
            self.runs[slot] = run
            if run["harness"]["rejected"]:
                # The reasons of a counted rejection are read by the tool.
                self.rejected[slot] = line.get("rejections")
        elif event == "started":
            self.head = line
        elif event == "set-aside":
            self.aside.append(Slot(*line["slot"]))
        elif event == "not-measured":
            self.unmeasured.add(Slot(*line["slot"]))


# A run.

def whole(value):
    """A count that is a whole number and not negative, or a ValueError."""
    if type(value) is not int or value < 0:
        raise ValueError(f"{value!r} is no count")
    return value


def answers_of(line, source, arm, policy):
    """The judgments that a line of the program states, each by its name in
    the record with its kind and its answer."""
    head, status = f"{source}.{line['id']}", line["status"]
    if (line["theory"], line["arm"], line["policy"]) != (source, arm, policy):
        raise ValueError("a judgment of another theory, arm or policy")
    if line["kind"] == "reading":
        found = {f"{head}.{policy}": status}
    else:
        found = {f"{head}.{side}.{policy}":
                 line[side] if status == "judged" else status
                 for side in study.SIDES["family"]}

    def kind(answer):
        if answer == "not-evaluated":
            return "refusal", None
        if answer in ("undetermined", "unknown"):
            return "unfinished", None
        return "decision", str(answer)
    return {name: kind(answer) for name, answer in found.items()}


def result_of(outcome, slot, asked):
    """What the lines of a run state, or None when it delivered no result.

    `asked` holds the names of the judgments that the run is asked."""
    source, ceiling, _, arm, policy = slot
    try:
        *judged, spend, process = [
            json.loads(line) for line in outcome.printed.splitlines()]
        named = {"arm": arm, "policy": policy}
        for line, expected in (
                (spend, {**named, "kind": "spend", "theory": source}),
                (process, {**named, "kind": "process", "ceiling": ceiling})):
            if any(line[name] != value for name, value in expected.items()):
                return None
        charges = {name: whole(spend["charges"][name])
                   for name in study.CHARGES}
        uncounted = set(spend["charges"]) - set(charges)
        if (sum(charges.values()) != whole(spend["steps"])
                or any(spend["charges"][name] is not None
                       for name in uncounted)):
            return None
        answers = {}
        for line in judged:
            found = answers_of(line, source, arm, policy)
            if not answers.keys().isdisjoint(found):
                return None
            answers.update(found)
        if sorted(answers) != sorted(asked):
            return None
        return {
            "judged": judged, "answers": answers, "steps": spend["steps"],
            "elapsed": whole(process["elapsed_ns"]) / 1e9,
            "peak": whole(process["peak_kb"]) * 1024,
            "faults": whole(process["majflt"]),
            "account": {
                "charges": spend["charges"],
                **{name: whole(spend[name])
                   for name in ("entries", "requests", "prepares")},
                "stopped": bool(spend["stopped"])},
        }
    except (ValueError, KeyError, TypeError, AttributeError):
        return None


class Harness:
    """Runs sources in the order and by the rules of the record."""

    def __init__(self, case, journal, runner, program, directory, build,
                 repeats=None, published=False):
        self.case = case
        self.journal = journal
        self.runner = runner
        self.program = str(program)
        self.directory = Path(directory)
        self.build = build
        self.repeats = case["replications"] if repeats is None else repeats
        self.published = published
        # One source, its record and its bridges.
        self.held = (None, None, None)

    def path(self, source):
        """The file of a source."""
        return self.directory / f"{source}.txt"

    def admit(self, sources):
        """Refuses sources that this harness may not run."""
        splits = self.case["splits"]
        evaluated = set(splits["evaluation"]) & set(sources)
        digests = self.case["source_files"]["sha256"]
        unknown = (set(sources) - evaluated - set(splits["tuning"])
                   | set(sources) - set(digests))
        if unknown:
            raise EvaluationError(f"unknown sources: {sorted(unknown)}")
        if evaluated and self.journal.rehearsal:
            raise EvaluationError("a rehearsal runs no evaluation source")
        if evaluated and not self.published:
            raise EvaluationError(
                "an evaluation source is run only once the build is "
                "published, which --published states")
        for source in sources:
            try:
                data = self.path(source).read_bytes()
            except OSError as error:
                raise EvaluationError(f"{source}: {error}") from error
            found = hashlib.sha256(data).hexdigest()
            if found != digests[source]:
                raise EvaluationError(
                    f"{source} has the digest {found}, which is not that of "
                    "the record")

    def prepare(self, source):
        """The restricted record of a source and its bridges."""
        if self.held[0] != source:
            self.held = (source, restricted(self.case, [source]),
                         study.bridges(self.path(source)).get(source, {}))
        return self.held[1:]

    def one(self, slot, turn, attempt):
        """Makes one run beside its load run, writes it and sorts it, and
        stops after it is written if a stop is asked."""
        with regimes.deferred_stops():
            self._one(slot, turn, attempt)

    def _one(self, slot, turn, attempt):
        source, ceiling, repeat, arm, policy = slot
        case, declared = self.prepare(source)
        command = (self.program, str(self.path(source)), arm, policy)
        load = self.runner(Launch((*command, "load"), LIMIT))
        outcome = self.runner(Launch((*command, str(ceiling)), LIMIT))
        asked = [judgment["id"] for judgment in case["judgments"]
                 if judgment["contract"] in case["policies"][policy]]
        result = result_of(outcome, slot, asked)
        lost = result is None and LOST in outcome.complaint
        faults, violations = outcome.faults, ["lost-evidence"] if lost else []
        if result is not None:
            faults = (None if faults is None
                      else max(faults, result["faults"]))
            if any(study.foreign(line, declared) for line in result["judged"]
                   if "depends" in line):
                violations = ["unsound-transfer"]
        read = result or {"steps": None, "elapsed": None, "answers": {},
                          "peak": None, "account": {}}
        load_run = regimes.costs_of_load(load)
        run = {
            "schema": score.RUN_SCHEMA, "case": case["id"],
            "version": case["version"], "system": score.ENGINE,
            "build": self.build, "arm": "single", "source": source,
            "policy": policy, "techniques": ARMS[arm], "ceiling": ceiling,
            "deadline": None, "spent": read["steps"], "time": read["elapsed"],
            "peak_bytes": read["peak"], "instructions": outcome.instructions,
            "load": load.instructions, "violations": violations,
            # The program states an answer only with evidence that the
            # kernel accepted, and ends without a line otherwise.
            "responses": [
                {"judgment": name, "kind": kind, "answer": answer,
                 "at": read["elapsed"], "checked": kind == "decision"}
                for name, (kind, answer) in read["answers"].items()],
            "harness": {
                "number": self.journal.next, "round": turn, "repeat": repeat,
                "attempt": attempt, "position": block(repeat).index(
                    (arm, policy)),
                "rejected": False, "settled": 0, "requested": len(asked),
                "faults": faults, "load_run": load_run,
                "status": outcome.status, **read["account"]},
        }
        # The rule of the load run reads no state of the other harness.
        unread = regimes.Harness.load_unread(None, load, outcome)
        # Whether a run is rejected does not depend on its counts.
        rejections = ["lost-evidence reported by the harness"] if lost else []
        if result is not None:
            scored = score.score(case, dict(
                run, peak_bytes=0, instructions=0, load=0))
            rejections = scored["rejections"]
            run["harness"]["settled"] = scored["settled"]
        if rejections:
            run["harness"]["rejected"] = True
            if lost or unread or outcome.instructions is None:
                self.journal.event("uncounted-rejection", run=run,
                                   rejections=rejections)
                return
        else:
            seen = [] if result is not None else ["no line of result"]
            seen += ["ended at the limit"] if outcome.ended else []
            seen += ["a status that is not zero"] if outcome.status else []
            seen += ["a major page fault"] if faults else []
            seen += (["no readable count"]
                     if None in (outcome.instructions, faults) else [])
            seen += unread
            seen += (["a major page fault of the load run"]
                     if load_run["faults"] else [])
            if seen:
                self.journal.event(
                    "discarded-run", seen=seen, run=run,
                    printed="" if result else outcome.printed[-2000:],
                    complaint=outcome.complaint, load_complaint=load.complaint)
                return
        score.check_run(case, run)
        if self.journal.rehearsal:
            run["schema"] = REHEARSED_SCHEMA
        self.journal.write(run)

    def attempt(self, slot, turn):
        """Makes the run of one repeat of a cell until one stands."""
        journal = self.journal
        while slot not in journal.runs:
            made = journal.attempts[slot, turn]
            if made >= ATTEMPTS:
                journal.event("set-aside" if turn == 1 else "not-measured",
                              slot=slot)
                return
            self.one(slot, turn, made)

    def phase(self, sources):
        """Runs what is not run of these sources, and then once more what
        was set aside."""
        self.admit(sources)
        aside = set(self.journal.aside)
        for slot in registered(self.case, sources, self.repeats):
            if slot not in aside:
                self.attempt(slot, 1)
        for slot in list(self.journal.aside):
            if slot not in self.journal.unmeasured:
                self.attempt(slot, 2)


# The report.

class Reading:
    """What the record says of a finished evaluation."""

    def __init__(self, case, journal):
        self.case = case
        self.journal = journal
        self.margin = score.rational(
            case["endpoints"]["time_margin"], "the margin")
        self.parts = {
            (stratum, policy): restricted(
                case, case["splits"]["strata"][stratum], (policy,))
            for stratum in STRATA for policy in POLICIES}
        self.answers = {judgment["id"]: judgment["answer"]
                        for judgment in case["judgments"]}

    def repeats(self, source, arm, policy, ceiling=None):
        """The runs that stand as the repeats of a cell, or None for one."""
        ceiling = self.case["operating_point"] if ceiling is None else ceiling
        return [self.journal.runs.get(Slot(source, ceiling, repeat, arm, policy))
                for repeat in range(self.case["replications"])]

    def work(self, source, arm, policy):
        """The median work of a cell at the operating point, exactly."""
        return score._median([run["instructions"] - run["load"] for run
                              in self.repeats(source, arm, policy)])

    def unread(self, cells):
        """Why the work of these cells is not read, by their names. The
        work is read of a cell whose repeats all stand and settle all."""
        found = {}
        for cell in cells:
            runs = self.repeats(*cell)
            if None in runs:
                reason = "not measured"
            elif any(run["harness"]["rejected"] for run in runs):
                reason = "rejected"
            elif any(run["harness"]["settled"] != run["harness"]["requested"]
                     for run in runs):
                reason = "a judgment is open"
            else:
                continue
            found.setdefault(reason, []).append(".".join(cell))
        return found

    def ratio(self, pairs):
        """A ratio of work without a verdict, and its interval where the
        sources are as many as the record asks for. Each pair is the cell
        below and the cell above."""
        unread = self.unread([cell for pair in pairs for cell in pair])
        if unread:
            return {"unread": unread}
        works = {".".join(above): (self.work(*below), self.work(*above))
                 for below, above in pairs}
        if len(works) < self.case["minimum_sources"]:
            base, richer = map(sum, zip(*works.values()))
            return {"sources": len(works), "ratio": float(richer / base)}
        low, point, high = score.interval(works, ratio=True)
        return {"sources": len(pairs), "low": float(low),
                "ratio": float(point), "high": float(high)}

    def technique(self, stratum, technique, policy):
        """What the record says of a technique on one stratum."""
        base, candidate = study.TECHNIQUES[technique]
        members = self.case["splits"]["strata"][stratum]
        sides = [{source: self.repeats(source, arm, policy)
                  for source in members} for arm in (base, candidate)]
        flat = [[run for runs in side.values() for run in runs]
                for side in sides]
        rejected = [any(run and run["harness"]["rejected"] for run in runs)
                    for runs in flat]
        lacking = sorted(source for source in members
                         if any(None in side[source] for side in sides))
        uncounted = any(
            run and (run["load"] is None or run["instructions"] is None
                     or run["spent"] is None
                     or run["load"] > run["instructions"])
            for runs in flat for run in runs)
        found = {"stratum": stratum, "technique": technique, "policy": policy,
                 "not_measured": lacking, "work": None, "primary": None}
        if not lacking and not uncounted:
            part = self.parts[stratum, policy]
            runs = [{source: [as_scored(run) for run in held]
                     for source, held in side.items()} for side in sides]
            found["work"] = score.compare_time(part, *runs, stratum)
            found["primary"] = score.compare(part, *runs, stratum)
        return dict(found, **self.judge(found, rejected))

    def judge(self, found, rejected):
        """The verdict of the record, from that of the tool."""
        def says(text, outcome=None):
            return {"verdict": text, "outcome": outcome}

        if rejected[1]:
            return says("rejected: the technique is dropped", "dropped")
        if rejected[0]:
            return says("void: not decided")
        if found["not_measured"]:
            return says("not measured: not decided")
        work = found["work"]
        if work["verdict"] == "unequal-coverage":
            if found["primary"]["verdict"] == "gain":
                return says("unequal coverage: kept on the primary endpoint",
                            "kept")
            return says("unequal coverage: dropped on the primary endpoint",
                        "dropped")
        if work["verdict"] == "no-coverage":
            return says("no coverage: not decided")
        if work["verdict"] == "gain":
            return says("kept: the verdict is a gain", "kept")
        if Fraction(work["exact"][0]) > 1 - self.margin:
            return says("dropped: the whole interval lies above one less the "
                        "margin", "dropped")
        return says("not decided: the interval contains one less the margin")

    def effect(self, stratum, technique):
        """The effect of the policy on the gain of a technique: the ratio of
        work under the richer policy less that under the plain one."""
        found = {"stratum": stratum, "technique": technique}
        members = self.case["splits"]["strata"][stratum]
        arms = study.TECHNIQUES[technique]
        unread = self.unread([(source, arm, policy) for source in members
                              for arm in arms for policy in POLICIES])
        if unread:
            return dict(found, unread=unread,
                        verdict="not measured: not decided")
        low, point, high = difference({
            source: [[self.work(source, arm, policy) for arm in arms]
                     for policy in POLICIES] for source in members})
        return dict(found, low=float(low), difference=float(point),
                    high=float(high), verdict=policy_verdict(
                        low, high, self.margin))

    def bridge(self, stratum, arm, policy):
        """The work with a bridge over the work of the twins without it."""
        pairs = [((study.twin(source), arm, policy), (source, arm, policy))
                 for source in self.case["splits"]["strata"][stratum]]
        return {"stratum": stratum, "arm": arm, "policy": policy,
                **self.ratio(pairs)}

    def richer(self, stratum, arm):
        """The work under the richer policy over that under the plain one,
        on the whole stratum and on its sources of equal answers, with the
        count of the judgments that the two answer differently."""
        plain, richer = POLICIES
        members = self.case["splits"]["strata"][stratum]
        pairs = [(judgment["source"], judgment["answer"], self.answers[
                  judgment["id"].removesuffix(plain) + richer])
                 for judgment in self.parts[stratum, plain]["judgments"]]
        differ = [source for source, first, second in pairs if first != second]
        equal = [source for source in members if source not in differ]

        def cost(sources):
            return self.ratio([((source, arm, plain), (source, arm, richer))
                               for source in sources])
        return {"stratum": stratum, "arm": arm, **cost(members),
                "judgments": len(pairs), "answers_that_differ": len(differ),
                "sources_of_equal_answers": len(equal),
                "at_equal_answers": cost(equal) if equal else None}

    def least_ceilings(self, source):
        """The least ceiling at which each cell settles every judgment in
        every repeat, with the lower ceilings that were not measured."""
        found = {}
        for arm in ARMS:
            for policy in POLICIES:
                least, lacking = None, []
                for point in self.case["grid"]:
                    runs = self.repeats(source, arm, policy, point["ceiling"])
                    if None in runs:
                        lacking.append(point["ceiling"])
                    elif all(run["harness"]["settled"]
                             == run["harness"]["requested"] for run in runs):
                        least = point["ceiling"]
                        break
                found[f"{arm}.{policy}"] = (
                    {"at_most": least, "not_measured": lacking}
                    if lacking else least)
        return found

    def costs(self, stratum, arm, policy):
        """The memory and the proof cost at the operating point: the median
        over the sources, and the greatest peak. Nothing judges them."""
        members = self.case["splits"]["strata"][stratum]
        cells = [[run for run in self.repeats(source, arm, policy)
                  if run and run["spent"] is not None] for source in members]
        cells = [runs for runs in cells if runs]
        found = {"stratum": stratum, "arm": arm, "policy": policy,
                 "sources": len(cells)}
        if not cells:
            return found

        def middle(read):
            return statistics.median(
                statistics.median(map(read, runs)) for runs in cells)
        return {
            **found,
            "peak_bytes": middle(lambda run: run["peak_bytes"]),
            "greatest_peak_bytes": max(
                run["peak_bytes"] for runs in cells for run in runs),
            "seconds": middle(lambda run: run["time"]),
            "steps": middle(lambda run: run["spent"]),
            **{name: middle(lambda run, name=name:
                            run["harness"]["charges"][name])
               for name in study.CHARGES},
            "entries": middle(lambda run: run["harness"]["entries"]),
            "not_counted": sorted(set(cells[0][0]["harness"]["charges"])
                                  - set(study.CHARGES)),
        }


def difference(works):
    """The paired 95% interval of the difference of two ratios.

    `works` maps each source to the pair of the baseline and the candidate
    under each policy. The resamples are those of the tool, and one resample
    serves both policies."""
    sources = sorted(works)
    exact = [[Fraction(value) for pair in works[source] for value in pair]
             for source in sources]
    # One scale for every work leaves each ratio as it is.
    scale = math.lcm(*(value.denominator for row in exact for value in row))
    rows = [[int(value * scale) for value in row] for row in exact]
    count, values = len(sources), score._stream(score.SEED)

    def statistic(chosen):
        plain, plain_with, richer, richer_with = (
            sum(rows[index][column] for index in chosen)
            for column in range(4))
        return Fraction(richer_with, richer) - Fraction(plain_with, plain)
    draws = sorted(
        statistic([next(values) % count for _ in range(count)])
        for _ in range(score.RESAMPLES))
    return (draws[int(0.025 * score.RESAMPLES)], statistic(range(count)),
            draws[int(0.975 * score.RESAMPLES) - 1])


def policy_verdict(low, high, margin):
    """What an interval of a difference of ratios says of the policy."""
    if high < -margin:
        return "changed: the policy makes the ratio of the technique smaller"
    if low > margin:
        return "changed: the policy makes the ratio of the technique greater"
    if -margin < low and high < margin:
        return "unchanged"
    return "not decided: the interval contains a margin"


def finished(case, journal, sources, repeats):
    """Whether each run stands or failed its second round."""
    return all(slot in journal.runs or slot in journal.unmeasured
               for slot in registered(case, sources, repeats))


def report(case, journal):
    """The published reading of a finished evaluation."""
    sources = evaluation_sources(case)
    if not finished(case, journal, sources, case["replications"]):
        raise EvaluationError("nothing is judged before every source is "
                              "measured or reported as not measured")
    reading = Reading(case, journal)
    bridged = [stratum for stratum in STRATA if stratum.endswith("-bridge")]
    techniques = [reading.technique(stratum, technique, policy)
                  for stratum in STRATA for technique in study.TECHNIQUES
                  for policy in POLICIES]
    return {
        "build": journal.head["build"],
        "techniques": techniques,
        "policy_effects": [reading.effect(stratum, technique)
                           for stratum in STRATA
                           for technique in study.TECHNIQUES],
        "verdicts": len(STRATA) * len(study.TECHNIQUES) * (
            len(POLICIES) + 1),
        "bridges": [reading.bridge(stratum, arm, policy)
                    for stratum in bridged for arm in ARMS
                    for policy in POLICIES],
        "richer_policy": [reading.richer(stratum, arm)
                          for stratum in STRATA for arm in ARMS],
        "costs": [reading.costs(stratum, arm, policy) for stratum in STRATA
                  for arm in ARMS for policy in POLICIES],
        "least_ceilings": {source: reading.least_ceilings(source)
                           for source in sources},
        "rejections": [
            {**slot._asdict(), "rejections": reasons}
            for slot, reasons in sorted(journal.rejected.items())],
        "not_measured": [slot._asdict() for slot in sorted(
            journal.unmeasured)],
        "missing_cells": case["missing_cells"],
        "runs": tally(journal),
    }


def tally(journal):
    """How many runs stand, were discarded and were rejected."""
    return {"stand": len(journal.runs), "rejected": len(journal.rejected),
            "discarded": journal.discarded, "seen": dict(journal.seen),
            "set_aside": len(journal.aside),
            "not_measured": len(journal.unmeasured)}


def validate(case, digest, path, journal):
    """Checks each run line with the tool, and the order of the runs, and
    fills in why each rejected run is. `digest` is that of the record."""
    head = journal.head
    if head is None:
        raise EvaluationError("the file does not say how it was started")
    if (head["case"], head["version"]) != (case["id"], case["version"]):
        raise EvaluationError("the file is of another version of the record")
    if head["case_sha256"] != digest:
        raise EvaluationError("the file was started with another text of the "
                              "record")
    held, order = (None, None), registered(
        case, head["sources"], head["repeats"])
    last = None
    with study.opened(path) as lines:
        for text in lines:
            line = json.loads(text)
            if line.get("event") not in (
                    None, "uncounted-rejection", "discarded-run"):
                continue
            run = line.get("run", line)
            slot, number = slot_of(run), run["harness"]["number"]
            if run["build"] != head["build"]:
                raise EvaluationError("the runs are of more than one build")
            if run["harness"]["round"] == 1 and slot != last:
                last = slot
                if next(order, None) != slot:
                    raise EvaluationError(
                        f"the run {number} is out of the registered order")
            if "event" in line:
                continue
            if held[0] != run["source"]:
                held = (run["source"], restricted(case, [run["source"]]))
            scored = score.score(held[1], as_scored(run))
            if (scored["rejected"], scored["settled"]) != (
                    run["harness"]["rejected"], run["harness"]["settled"]):
                raise EvaluationError(f"the run {number} is sorted wrongly")
            if scored["rejected"]:
                journal.rejected[slot] = scored["rejections"]
    return tally(journal)


# The command line.

def committed(results, expected):
    """The commit of the build, without a change that it does not hold."""
    paths = [*BUILT_FROM]
    try:
        inside = Path(results).resolve().relative_to(ROOT)
        paths.append(f":(exclude,top,literal){inside}")
    except ValueError:
        pass
    changed = regimes.pilot.output(
        ["git", "-C", str(ROOT), "status", "--porcelain",
         "--untracked-files=all", "--", *paths])
    if changed:
        raise EvaluationError(
            f"the program or the harness has uncommitted changes:\n{changed}")
    build = regimes.pilot.output(["git", "rev-parse", "HEAD"])
    if expected is not None and expected != build:
        raise EvaluationError(f"the checkout is at {build}, not at {expected}")
    return build


def host():
    """The facts of the host."""
    uname, field = os.uname(), regimes.pilot.field
    return {"uname": f"{uname.sysname} {uname.release} {uname.machine}",
            "cpu": field("/proc/cpuinfo", "model name"),
            "memory": field("/proc/meminfo", "MemTotal"),
            "rustc": regimes.pilot.output(["rustc", "--version"])}


def check_host(case, facts):
    """Refuses a host that the record does not name."""
    def plain(name):
        return name.casefold().replace("w/", "with")

    system, release, machine = facts["uname"].split()
    found = {"processor": plain(facts["cpu"]),
             "memory_kb": int(facts["memory"].split()[0]),
             "system": f"{system} {release.split('-')[0]} on {machine}"}
    named = dict(case["host"], processor=plain(case["host"]["processor"]))
    for name, value in found.items():
        if value != named[name]:
            raise EvaluationError(f"the record names another host: its {name} "
                                  f"is {named[name]} and not {value}")


def execute(case, digest, options):
    """Runs an evaluation or a rehearsal by the record of this digest."""
    if case["open"]:
        raise EvaluationError("nothing is run while these fields of the "
                              f"record are open: {', '.join(case['open'])}")
    rehearsal = options.command == "rehearse"
    program = Path(options.program).resolve(strict=True)
    facts = host()
    if rehearsal:
        build = regimes.pilot.output(
            ["git", "rev-parse", "HEAD"]) + "-rehearsal"
        repeats, sources = options.repeats, options.names
        if repeats < 1:
            raise EvaluationError("a rehearsal makes one repeat at least")
    else:
        build = committed(options.results, options.build)
        repeats, sources = case["replications"], evaluation_sources(case)
        check_host(case, facts)
    path = Path(options.results)
    directory = Path(options.sources).resolve(strict=True)
    new = not path.exists()
    journal = Journal(path, case["operating_point"], rehearsal, writable=True)
    try:
        harness = Harness(
            case, journal, launch_counted, program, directory, build, repeats,
            published=not rehearsal and options.published)
        harness.admit(sources)
        if not rehearsal:
            regimes.refuse_second(journal, directory, path)
        regimes.begin(journal, {
            "case": case["id"], "version": case["version"],
            "case_sha256": digest,
            "build": build, "repeats": repeats, "sources": sources,
            "program_sha256": hashlib.sha256(program.read_bytes()).hexdigest(),
            "host": facts})
        if not rehearsal:
            regimes.mark(directory, path)
        harness.phase(sources)
        return tally(journal)
    finally:
        journal.close()
        if new and path.stat().st_size == 0:
            path.unlink()


def arguments_of(arguments):
    """The parsed command line."""
    parser = argparse.ArgumentParser(prog="evaluate.py", allow_abbrev=False)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("run", "rehearse", "validate", "report"):
        command = commands.add_parser(name, allow_abbrev=False)
        if name in ("run", "rehearse"):
            for option in ("--program", "--sources"):
                command.add_argument(option, required=True)
        if name == "run":
            command.add_argument("--build", metavar="COMMIT")
            command.add_argument("--published", action="store_true")
        if name == "rehearse":
            command.add_argument("--repeats", type=int, required=True)
        command.add_argument("results")
        if name == "rehearse":
            command.add_argument("names", nargs="+")
    return parser.parse_args(arguments)


def main(arguments):
    """Runs the command line and returns its status."""
    options = arguments_of(arguments)
    # Every stop is alike: the run at hand is written, and the same command
    # continues the journal. A signal that the caller has the harness ignore,
    # as `nohup` does with a hangup, is no stop.
    for name in regimes.STOPS:
        if signal.getsignal(name) != signal.SIG_IGN:
            signal.signal(name, signal.default_int_handler)
    try:
        text = RECORD.read_bytes()
        case, digest = json.loads(text), hashlib.sha256(text).hexdigest()
        score.check_case(case)
        if options.command in ("run", "rehearse"):
            found = execute(case, digest, options)
        else:
            with study.opened(options.results) as results:
                rehearsal = json.loads(results.readline() or "{}").get(
                    "rehearsal", False)
            if rehearsal and options.command == "report":
                raise EvaluationError("a rehearsal supports no report")
            journal = Journal(
                options.results, case["operating_point"], rehearsal)
            try:
                found = validate(case, digest, options.results, journal)
                if options.command == "report":
                    found = report(case, journal)
            finally:
                journal.close()
        print(json.dumps(found, indent=2))
    except (EvaluationError, regimes.pilot.PilotError, score.RecordError,
            OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"evaluate: {error}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("evaluate: stopped. The same command continues the file",
              file=sys.stderr)
        return 130
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
