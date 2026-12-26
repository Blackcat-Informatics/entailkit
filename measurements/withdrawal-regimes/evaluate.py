# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Make the one evaluation of the case record and report it.

The rules are those of `run_order`, `costs` and `endpoints` in
architecture/research/case-signed-atom.json. README.md states the commands.

    python3 -B evaluate.py run --published OPTIONS RESULTS.jsonl
    python3 -B evaluate.py extend --published OPTIONS RESULTS.jsonl STRATUM ...
    python3 -B evaluate.py rehearse --pairs N OPTIONS RESULTS.jsonl SOURCE ...
    python3 -B evaluate.py validate RESULTS.jsonl
    python3 -B evaluate.py report RESULTS.jsonl

OPTIONS are `--program FILE --sources DIR --swipl FILE [--build COMMIT]`.

The results file is a journal that is only appended to. A run that
delivered its line is one line in the schema of tools/score.py, with one
more member `harness`. Every other line is an event. An event with the
member `runs` publishes the runs of these numbers as discarded. What stands
is read from the journal alone, by the same code when an evaluation runs,
when it is continued and when it is reported.
"""

import argparse
import contextlib
import dataclasses
import fcntl
from fractions import Fraction
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import tempfile
import time

import pilot

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
RECORD = ROOT / "architecture/research/case-signed-atom.json"
# What the program and the harness are built from.
BUILT_FROM = (
    "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo", "crates",
    "measurements/withdrawal-pilot", "measurements/withdrawal-regimes",
    "tools/score.py", "architecture/research/case-signed-atom.json",
)


def _load_score():
    """The scoring tool, which is no package."""
    spec = importlib.util.spec_from_file_location(
        "score", ROOT / "tools/score.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


score = _load_score()

# The order of the strata in `run_order`, by rising withdrawn share.
LAYERED = ("layered-1of16", "layered-1of4", "layered-3of8", "layered-1of2",
           "layered-all")
ANSWERS = "answers"
HELD = "held"
EXTENDED = "-extended"
OUTSIDE = "swi-prolog"
POLICY = "signed-rules"
# The states of the technique `maintain`, in the order of the first pair.
STATES = (False, True)
ARM_OF = {False: "rebuild", True: "maintain"}
FORM_OF = {False: "abolished", True: "incremental"}
ATTEMPTS = pilot.DISCARDS
# The seconds after which a process that is held to no ceiling is ended.
LIMIT = pilot.LIMIT
EVENT_SCHEMA = "entailkit.evaluation.v1"
REHEARSED_SCHEMA = "entailkit.rehearsal.v1"
FIRST_GOAL = "first goal"
# The file beside the sources that says which results file they began.
MARKER = "evaluation-begun.json"
STOPS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP, signal.SIGQUIT)
COUNTED = {"instructions": "instructions", "major-faults": "faults"}


class EvaluationError(Exception):
    """A reason for which the harness starts, continues or reports nothing."""


@contextlib.contextmanager
def deferred_stops():
    """Holds a stop back until the block has ended, and then stops.

    A line that a program delivered is in the journal before the harness
    stops, so no stop takes back a rejection. A signal that is ignored
    stays ignored."""
    asked = []
    before = {name: signal.signal(name, lambda *_: asked.append(True))
              for name in STOPS if signal.getsignal(name) != signal.SIG_IGN}
    try:
        yield
    finally:
        for name, handler in before.items():
            signal.signal(name, handler)
    if asked:
        raise KeyboardInterrupt


# The one place that starts a process of a system.

@dataclasses.dataclass(frozen=True)
class Launch:
    """One process: its command and the seconds after which it is ended.

    With `after`, the seconds count from the moment the process writes that
    line to its error stream.
    """

    command: tuple
    limit: float
    after: str | None = None


@dataclasses.dataclass(frozen=True)
class Outcome:
    """What the harness saw of one process. A count it cannot read is None.

    `ended` holds when the harness ended the process at its limit, and
    `begun` when the limit had begun to count. `peak_kb` is read of a
    program that the harness ends. `elapsed` is the time of the process,
    and `greatest_kb` the greater peak of the program and of `perf`.
    """

    printed: str
    status: int
    instructions: int | None
    faults: int | None
    ended: bool = False
    begun: bool = True
    peak_kb: int | None = None
    complaint: str = ""
    elapsed: float | None = None
    greatest_kb: int | None = None


def _wait(finished, launch, errors):
    """Waits for a process: whether it passed its limit, and whether that
    limit had begun to count.

    `finished` waits for some seconds and says whether the process ended."""
    def written():
        size = os.fstat(errors).st_size
        return launch.after.encode() in os.pread(errors, size, 0)

    if launch.after is not None:
        end = time.monotonic() + LIMIT
        while not written():
            if finished(0.005):
                return False, written()
            if time.monotonic() > end:
                return True, False
    return not finished(launch.limit), True


def _end(process, finished):
    """Ends the program under `perf` and returns its peak resident size.

    Only the program is killed, so `perf` still writes its counts."""
    peak = None
    try:
        children = Path(
            f"/proc/{process.pid}/task/{process.pid}/children").read_text()
        for child in map(int, children.split()):
            peak = int(pilot.field(f"/proc/{child}/status", "VmHWM").split()[0])
            os.kill(child, signal.SIGKILL)
    except (OSError, ValueError, pilot.PilotError):
        # The process ended by itself. Its counts are read or are missing,
        # and the harness judges only that.
        pass
    if not finished(10):
        os.killpg(process.pid, signal.SIGKILL)
        finished(LIMIT)
    return peak


def launch_counted(launch):
    """Runs one process alone under `perf stat`."""
    with (tempfile.TemporaryDirectory() as directory,
          tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err):
        report = Path(directory) / "perf"
        command = ["perf", "stat", "-x,", "-e",
                   "instructions:u,major-faults", "-o", str(report),
                   "--", *launch.command]
        peak = usage = None
        started = time.monotonic()
        with subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=out,
                              stderr=err, start_new_session=True) as process:
            def finished(seconds):
                nonlocal usage
                end = time.monotonic() + seconds
                while True:
                    found, status, used = os.wait4(process.pid, os.WNOHANG)
                    if found:
                        process.returncode = os.waitstatus_to_exitcode(status)
                        usage = used
                        return True
                    left = end - time.monotonic()
                    if left <= 0:
                        return False
                    time.sleep(min(left, 0.005))

            try:
                ended, begun = _wait(finished, launch, err.fileno())
                if ended:
                    peak = _end(process, finished)
            except BaseException:
                if process.returncode is None:
                    os.killpg(process.pid, signal.SIGKILL)
                raise
        elapsed = time.monotonic() - started
        out.seek(0)
        err.seek(0)
        try:
            counts = pilot.counters(report.read_text(), COUNTED)
        except (OSError, pilot.PilotError):
            counts = {"instructions": None, "faults": None}
        return Outcome(
            printed=out.read().decode(errors="replace"),
            status=process.returncode, instructions=counts["instructions"],
            faults=None if counts["faults"] is None else int(counts["faults"]),
            ended=ended, begun=begun, peak_kb=peak,
            complaint=err.read().decode(errors="replace")[-2000:],
            elapsed=elapsed,
            greatest_kb=None if usage is None else usage.ru_maxrss)


# The record.

def restricted(case, sources):
    """The record with these sources alone. It fixes the same rules for
    them, and the tool checks it in the time that they take."""
    kept = set(sources)
    splits = case["splits"]
    return dict(case, splits={
        "tuning": [name for name in splits["tuning"] if name in kept],
        "evaluation": [name for name in splits["evaluation"] if name in kept],
        "strata": {name: members for name, members in splits["strata"].items()
                   if members and kept.issuperset(members)},
    }, judgments=[judgment for judgment in case["judgments"]
                  if judgment["source"] in kept])


def judgments(case, source):
    """The names of the judgments that a run on a source is asked."""
    return [judgment["id"] for judgment in case["judgments"]
            if judgment["source"] == source
            and judgment["contract"] in case["policies"][POLICY]]


def first_sources(case):
    """The sources of the first phase, in the order of `run_order`."""
    strata = case["splits"]["strata"]
    known = {*LAYERED, *(name + EXTENDED for name in LAYERED), ANSWERS, HELD}
    if set(strata) != known or strata[HELD]:
        raise EvaluationError("the harness knows other strata than the record")
    return [source for name in (*LAYERED, ANSWERS) for source in strata[name]]


def further_sources(case, names):
    """The sources that the extended strata of these strata add, in order."""
    strata = case["splits"]["strata"]
    made = set(first_sources(case))
    return [source for name in LAYERED if name in names
            for source in strata[name + EXTENDED] if source not in made]


def has_file(case, source):
    """Whether a source is a file. The others are stated in words."""
    return source in case["source_files"]["sha256"]


def systems(case, source):
    """The systems that run on a source, in the order of `run_order`. The
    outside method is run on no source that is stated in words."""
    return (score.ENGINE, OUTSIDE) if has_file(case, source) else (
        score.ENGINE,)


# The journal.

class Journal:
    """The results file and what stands by it."""

    def __init__(self, path, rehearsal=False, writable=False):
        self.rehearsal = rehearsal
        self.head = None
        self.lines = []
        # The number of the run that stands as each repeat.
        self.slots = {}
        self.runs = {}
        self.rejected = set()
        # The number of the next run, one that is discarded included.
        self.next = 0
        # The points of a source that a system completed or failed to.
        self.complete = set()
        self.unmeasured = set()
        # The source, the system and the point that is being run.
        self.open = None
        # The sources set aside, each with its system, in order.
        self.aside = []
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
        data = self.file.read()
        whole, _, fragment = data.rpartition(b"\n")
        if fragment and not writable:
            raise EvaluationError(f"{path} ends inside a line")
        for text in whole.splitlines():
            line = json.loads(text)
            if line.get("rehearsal", False) != self.rehearsal:
                raise EvaluationError(
                    f"{path} is not of this kind: a rehearsal is no part of "
                    "an evaluation")
            self.apply(line)
        if fragment:
            # A stop of the host can cut the last line. It is kept as text.
            self.file.truncate(len(data) - len(fragment))
            self.event("fragment", text=fragment.decode(errors="replace"))

    def close(self):
        """Closes the file and frees it for another process."""
        self.file.close()

    def write(self, line):
        """Appends one line, on the disk before anything else is run."""
        if self.rehearsal:
            line = {"rehearsal": True, **line}
        self.file.write(json.dumps(line).encode() + b"\n")
        self.file.flush()
        os.fsync(self.file.fileno())
        self.apply(line)

    def event(self, name, **fields):
        """Appends an event."""
        self.write({"schema": EVENT_SCHEMA, "event": name, **fields})

    def of(self, source, system):
        """The runs of a system on a source that a second round, or the
        round after a stop, replaces. A rejected run is never one."""
        return [number for slot, number in self.slots.items()
                if slot[:2] == (source, system)
                and number not in self.rejected]

    def forget(self, source, system):
        """Takes back what a system completed on a source."""
        for held in (self.complete, self.unmeasured):
            held -= {block for block in held if block[:2] == (source, system)}

    def apply(self, line):
        """Reads one line into the state."""
        self.lines.append(line)
        event = line.get("event")
        if "harness" in run_of(line):
            self.next = run_of(line)["harness"]["number"] + 1
        if event in (None, "uncounted-rejection"):
            run = run_of(line)
            number = run["harness"]["number"]
            self.slots[slot_of(run)] = number
            self.runs[number] = line
            if run["harness"]["rejected"]:
                self.rejected.add(number)
        for number in line.get("runs", ()):
            if number in self.rejected:
                raise EvaluationError(f"the rejected run {number} is discarded")
            slot = slot_of(run_of(self.runs[number]))
            if self.slots.get(slot) != number:
                raise EvaluationError(f"the run {number} does not stand")
            del self.slots[slot]
        block = (line.get("source"), line.get("system"), line.get("ceiling"))
        if event == "started":
            self.head = line
        elif event == "began":
            self.open = block
        elif event in ("complete", "not-measured"):
            self.open = None
            (self.complete if event == "complete" else self.unmeasured).add(
                block)
        elif event in ("set-aside", "stopped"):
            self.open = None
            self.forget(*block[:2])
            if event == "set-aside":
                self.aside.append(block[:2])

    def repeats(self, source, system, ceiling, state):
        """The runs that stand as the repeats of a state, by their pair."""
        found = {slot[3]: self.runs[number]
                 for slot, number in self.slots.items()
                 if (*slot[:3], slot[4]) == (source, system, ceiling, state)}
        return [found[pair] for pair in sorted(found)]


def run_of(line):
    """The run that a line holds, itself or as a member of its event."""
    return line.get("run", line)


def slot_of(run):
    """The repeat that a run is: source, system, ceiling, pair and state."""
    return (run["source"], run["system"], run["ceiling"],
            run["harness"]["pair"], run["techniques"]["maintain"])


def as_scored(line):
    """A run line in the schema of the tool, that of a rehearsal included."""
    return dict(line, schema=score.RUN_SCHEMA)


# A run.

def result_of(outcome, expected, shape):
    """The object of a line of result, or None when there is no such line.

    `expected` holds the members that name the run, and `shape` reads the
    others and fails on a line that lacks one."""
    try:
        line = json.loads(outcome.printed)
        if any(line[name] != value for name, value in expected.items()):
            return None
        for name in ("elapsed_ns", "peak_kb", "majflt"):
            if type(line[name]) is not int or line[name] < 0:
                return None
        return line, shape(line)
    except (ValueError, KeyError, TypeError, AttributeError):
        return None


def engine_shape(names, stated):
    """How a line of the engine is read: its spend and its responses."""
    def judged(found, refused):
        if refused:
            return "refusal", None, False
        if found["answer"] is None:
            return "unfinished", None, False
        return "decision", str(found["answer"]), bool(found["checked"])

    def shape(line):
        refused = line["refused"] is not None
        if stated:
            found = line["responses"]
            if not refused and sorted(found) != sorted(names):
                raise ValueError("other judgments than those asked")
        else:
            found = {name: line[name.rpartition(".")[2]] for name in names}
        if type(line["spent"]) is not int or line["spent"] < 0:
            raise ValueError("no spend")
        return line["spent"], {
            name: judged(found.get(name), refused) for name in names}
    return shape


def outside_shape(names):
    """How a line of the outside method is read. Its spend is its time, and
    no checker accepts its answers."""
    def shape(line):
        return line["elapsed_ns"] / 1e9, {
            name: ("decision", str(line[name.rpartition(".")[2]]), False)
            for name in names}
    return shape


class Harness:
    """Runs sources in the order and by the rules of the record."""

    def __init__(self, case, journal, runner, program, directory, swipl,
                 build, pairs=None, published=False):
        self.case = case
        self.journal = journal
        self.runner = runner
        self.program = str(program)
        self.directory = Path(directory)
        self.swipl = str(swipl)
        self.build = build
        self.pairs = case["replications"] if pairs is None else pairs
        self.published = published
        self.scratch = None
        # One source with what its runs need.
        self.held = (None, None, None)

    # Before a run.

    def text(self, source):
        """The text of a source whose digest is that of the record."""
        try:
            data = (self.directory / f"{source}.txt").read_bytes()
        except OSError as error:
            raise EvaluationError(f"{source}: {error}") from error
        found = hashlib.sha256(data).hexdigest()
        if found != self.case["source_files"]["sha256"][source]:
            raise EvaluationError(f"{source} has the digest {found}, which is "
                                  "not that of the record")
        return data.decode()

    def admit(self, sources):
        """Refuses sources that this harness may not run."""
        evaluated = set(self.case["splits"]["evaluation"]) & set(sources)
        known = evaluated | set(self.case["splits"]["tuning"])
        if set(sources) - known:
            raise EvaluationError(
                f"unknown sources: {sorted(set(sources) - known)}")
        if evaluated and self.journal.rehearsal:
            raise EvaluationError("a rehearsal runs no evaluation source")
        if evaluated and not self.published:
            raise EvaluationError(
                "an evaluation source is run only once the build is "
                "published, which --published states")
        for source in sources:
            if has_file(self.case, source):
                self.text(source)

    def prepare(self, source):
        """The restricted record of a source and its written programs."""
        if self.held[0] != source:
            programs = {}
            if has_file(self.case, source):
                parsed = pilot.parse(self.text(source))
                for state, form in FORM_OF.items():
                    programs[state] = Path(self.scratch) / f"{form}.pl"
                    programs[state].write_text(
                        outside_program(source, form, parsed),
                        encoding="utf-8")
            self.held = (source, restricted(self.case, [source]), programs)
        return self.held[1:]

    # One run with its load run.

    def launches(self, source, system, point, state):
        """The load run and the run of a state, and how its line is read."""
        _, programs = self.prepare(source)
        names = judgments(self.case, source)
        if system == OUTSIDE:
            command = pilot.swipl_command(self.swipl, programs[state])
            goal = command.index("-g")
            return (
                Launch(tuple(command[:goal] + command[goal + 2:]), LIMIT),
                Launch(tuple(command), point["outside_ceiling"], FIRST_GOAL),
                {"source": source, "form": FORM_OF[state]},
                outside_shape(names))
        ceiling = point["ceiling"]
        if has_file(self.case, source):
            path = self.directory / f"{source}.txt"
            head = (self.program, str(path), ARM_OF[state])
            expected = {"source": path.name, "arm": ARM_OF[state]}
        else:
            head = (self.program, ANSWERS, source)
            expected = {"source": source}
        return (Launch((*head, "load"), LIMIT),
                Launch((*head, str(ceiling)), LIMIT),
                {**expected, "ceiling": ceiling},
                engine_shape(names, not has_file(self.case, source)))

    def one(self, *run):
        """Makes one run, and stops after it is written if a stop is asked."""
        with deferred_stops():
            return self._one(*run)

    def _one(self, source, system, point, state, place):
        """Makes one run beside its load run, writes it and sorts it.

        Returns `stands`, `rejected` or `discarded`, and its number."""
        case, _ = self.prepare(source)
        before, launch, expected, shape = self.launches(
            source, system, point, state)
        # The load run comes first, so the run is written as soon as it ends.
        load = self.runner(before)
        outcome = self.runner(launch)
        ceiling = point["ceiling" if system == score.ENGINE
                        else "outside_ceiling"]
        result = result_of(outcome, expected, shape)
        held = (result is None and system == OUTSIDE and outcome.ended
                and outcome.begun)
        line, peak, faults = None, outcome.peak_kb, outcome.faults
        # Nothing is known of a run without a line, unless it was ended at
        # the ceiling that is then its spend.
        spent = elapsed = ceiling if held else None
        answers = {name: ("unfinished", None, False)
                   for name in judgments(self.case, source)} if held else {}
        if result is not None:
            line, (spent, answers) = result
            elapsed, peak = line["elapsed_ns"] / 1e9, line["peak_kb"]
            faults = None if faults is None else max(faults, line["majflt"])
        seen = []
        if result is None and not held:
            seen.append("no line of result")
        if faults:
            seen.append("a major page fault")
        if None in (outcome.instructions, faults, peak):
            seen.append("no readable count")
        unread = self.load_unread(load, outcome)
        load_run = costs_of_load(load)
        loaded = unread + (["a major page fault of the load run"]
                           if load_run["faults"] else [])
        run = {
            "schema": score.RUN_SCHEMA, "case": case["id"],
            "version": case["version"], "system": system, "build": self.build,
            "arm": "single" if system == score.ENGINE else score.OUTSIDE,
            "source": source, "policy": POLICY,
            "techniques": {"maintain": state}, "ceiling": ceiling,
            "deadline": point.get("deadline"), "spent": spent, "time": elapsed,
            "peak_bytes": None if peak is None else peak * 1024,
            "instructions": outcome.instructions, "load": load.instructions,
            "violations": [],
            "responses": [
                {"judgment": name, "kind": kind, "answer": answer,
                 "at": elapsed, "checked": checked}
                for name, (kind, answer, checked) in answers.items()],
            "harness": {
                "number": self.journal.next, **place, "rejected": False,
                "faults": faults, "load_run": load_run,
                "ended": outcome.ended, "status": outcome.status,
                "line": line},
        }
        # Whether a run is rejected does not depend on its counts.
        rejections = [] if result is None else score.score(case, dict(
            run, peak_bytes=0, instructions=0, load=0))["rejections"]
        if rejections:
            run["harness"]["rejected"] = True
            if unread or None in (outcome.instructions, peak):
                self.journal.event("uncounted-rejection", run=run,
                                   rejections=rejections)
            else:
                self.stand(case, run)
            return "rejected", run["harness"]["number"]
        if seen or loaded:
            self.journal.event(
                "discarded-run", seen=seen + loaded, run=run,
                printed=outcome.printed[-2000:], complaint=outcome.complaint,
                load_complaint=load.complaint)
            return "discarded", run["harness"]["number"]
        self.stand(case, run)
        return "stands", run["harness"]["number"]

    def load_unread(self, load, outcome):
        """What keeps the count of a load run from being read as a load."""
        if load.status != 0 or load.ended:
            return ["a load run that failed"]
        if load.instructions is None or load.faults is None:
            return ["no readable count of the load run"]
        if (outcome.instructions is not None
                and load.instructions > outcome.instructions):
            return ["a load above the instructions of its run"]
        return []

    def stand(self, case, run):
        """Writes a run that the tool accepts."""
        score.check_run(case, run)
        if self.journal.rehearsal:
            run = dict(run, schema=REHEARSED_SCHEMA)
        self.journal.write(run)

    # Pairs, points, sources and rounds.

    def pair(self, source, system, point, number, states, turn):
        """Makes one pair. Whether five attempts complete it."""
        order = states if number % 2 == 0 else states[::-1]
        ceiling = point["ceiling" if system == score.ENGINE
                        else "outside_ceiling"]

        def rejected(state):
            slot = (source, system, ceiling, number, state)
            return self.journal.slots.get(slot) in self.journal.rejected

        # A rejected run of an earlier round stands as its repeat.
        needed = [state for state in order if not rejected(state)]
        for attempt in range(ATTEMPTS):
            if not needed:
                return True
            sorts = {}
            for state in needed:
                sorts[state] = self.one(source, system, point, state, {
                    "round": turn, "pair": number, "attempt": attempt,
                    "position": order.index(state)})
            lost = [state for state in needed if sorts[state][0] == "discarded"]
            if any(rejected(state) for state in order):
                # The pair is not repeated, and a run it lacks is made alone.
                needed = lost
            elif lost:
                self.journal.event(
                    "discarded-pair", source=source, system=system,
                    ceiling=ceiling, pair=number, attempt=attempt,
                    runs=[made for sort, made in sorts.values()
                          if sort == "stands"])
            else:
                needed = []
        return not needed

    def source(self, source, chosen, turn):
        """Runs the systems on a source at every point that is not done."""
        journal = self.journal
        filed = has_file(self.case, source)
        # A source stated in words is run once at a point, with `maintain`
        # disabled. A run that is discarded is made again as a pair is.
        states, pairs = (STATES, self.pairs) if filed else (STATES[:1], 1)
        for point in self.case["grid"]:
            for system in chosen:
                block = (source, system, point[
                    "ceiling" if system == score.ENGINE else "outside_ceiling"])
                if turn == 1 and (source, system) in journal.aside:
                    continue
                if block in journal.complete | journal.unmeasured:
                    continue
                named = dict(zip(("source", "system", "ceiling"), block))
                journal.event("began", round=turn, **named)
                if all(self.pair(source, system, point, number, states, turn)
                       for number in range(pairs)):
                    journal.event("complete", round=turn, **named)
                elif turn == 1:
                    journal.event("set-aside", round=turn,
                                  runs=journal.of(source, system), **named)
                else:
                    # A failure at a point does not touch the other points.
                    journal.event("not-measured", round=turn, **named)

    def phase(self, sources):
        """Runs sources once each, and then those set aside once more."""
        self.admit(sources)
        journal = self.journal
        with tempfile.TemporaryDirectory() as self.scratch:
            self.held = (None, None, None)
            if journal.open is not None:
                # The system that was running is run again from its first pair.
                source, system, ceiling = journal.open
                journal.event("stopped", source=source, system=system,
                              ceiling=ceiling,
                              runs=journal.of(source, system))
            for source in sources:
                self.source(source, systems(self.case, source), 1)
            for source, system in journal.aside:
                if source in sources:
                    self.source(source, (system,), 2)


def outside_program(source, form, parsed):
    """The program of the pilot, which says when its first goal starts."""
    text = pilot.program(source, form, parsed)
    start = "run :-\n    get_time(Start),"
    if text.count(start) != 1:
        raise EvaluationError("the program of the pilot has another start")
    return text.replace(
        start, f"run :-\n    format(user_error, '{FIRST_GOAL}~n', []),\n"
               "    get_time(Start),")


def costs_of_load(load):
    """What a load run cost beside its instructions.

    The engine reads the costs of its own load run. The outside method
    runs no goal and reads none, so they are those that the harness saw."""
    elapsed, peak, faults = load.elapsed, load.greatest_kb, load.faults
    try:
        own = json.loads(load.printed)
        elapsed, peak = own["elapsed_ns"] / 1e9, own["peak_kb"]
        faults = max(faults or 0, own["majflt"])
    except (ValueError, KeyError, TypeError):
        pass
    return {"time": elapsed, "faults": faults, "status": load.status,
            "peak_bytes": None if peak is None else peak * 1024}


# The report.

def finished(case, journal, sources):
    """Whether each system completed each source or failed its second round."""
    done = journal.complete | journal.unmeasured
    return all(
        (source, system, point["ceiling" if system == score.ENGINE
                               else "outside_ceiling"]) in done
        for source in sources for system in systems(case, source)
        for point in case["grid"])


def verdict(case, journal, stratum):
    """What the record says of the technique on one stratum."""
    ceiling = case["operating_point"]
    members = case["splits"]["strata"][stratum]
    sides = [{source: journal.repeats(source, score.ENGINE, ceiling, state)
              for source in members} for state in STATES]
    rejected = [any(run_of(run)["harness"]["rejected"]
                    for repeats in side.values() for run in repeats)
                for side in sides]
    uncounted = any("event" in run for side in sides
                    for repeats in side.values() for run in repeats)
    lacking = [source for source in members
               if (source, score.ENGINE, ceiling) not in journal.complete]
    found = {"stratum": stratum, "not_measured": lacking,
             "work": None, "primary": None}

    def says(text, outcome=None, undecided=False):
        return dict(found, verdict=text, outcome=outcome, extend=undecided)

    if not lacking and not uncounted:
        fixed = restricted(case, members)
        runs = [{source: [as_scored(run) for run in repeats]
                 for source, repeats in side.items()} for side in sides]
        found["work"] = score.compare_time(fixed, *runs, stratum)
        found["primary"] = score.compare(fixed, *runs, stratum)
    # The verdict is read first. A rejection stands without a comparison.
    if rejected[1]:
        return says("rejected: the technique is dropped", "dropped")
    if rejected[0]:
        return says("void: the shape is not decided")
    if lacking:
        return says("not measured: the shape is not decided")
    if found["work"]["verdict"] == "unequal-coverage":
        if found["primary"]["verdict"] == "gain":
            return says("unequal coverage: kept on the primary endpoint",
                        "kept")
        return says("unequal coverage: dropped on the primary endpoint",
                    "dropped")
    if found["work"]["verdict"] == "no-coverage":
        return says("no coverage: the shape is not decided")
    bound = 1 - score.rational(case["endpoints"]["time_margin"], "the margin")
    if found["work"]["verdict"] == "gain":
        return says("kept: the verdict is a gain", "kept")
    if Fraction(found["work"]["exact"][0]) > bound:
        return says("dropped: the whole interval lies above one less the "
                    "margin", "dropped")
    return says("not decided: the interval contains one less the margin",
                undecided=True)


def form(outcomes):
    """The form of the result from the outcome of each share, rising."""
    kept = [place for place, found in enumerate(outcomes) if found == "kept"]
    dropped = [place for place, found in enumerate(outcomes)
               if found == "dropped"]
    if not kept:
        return "none kept"
    if len(kept) == len(outcomes):
        return "all kept"
    if not dropped:
        return ("kept without an upper end: the boundary is above "
                f"{LAYERED[kept[-1]]} or absent")
    if kept[-1] < dropped[0]:
        return (f"bracketed: the boundary is between {LAYERED[kept[-1]]} and "
                f"{LAYERED[dropped[0]]}")
    return "not ordered: no boundary is stated"


def called_for(case, journal):
    """The strata that are not decided on an interval, once all are run."""
    if not finished(case, journal, first_sources(case)):
        raise EvaluationError("no stratum is judged before every source is "
                              "measured or reported as not measured")
    return [name for name in LAYERED if verdict(case, journal, name)["extend"]]


def report(case, journal):
    """The published reading of a finished evaluation."""
    called = called_for(case, journal)
    strata, outcomes = {}, []
    for name in LAYERED:
        first = strata[name] = verdict(case, journal, name)
        if name in called:
            if finished(case, journal, further_sources(case, [name])):
                first = strata[name + EXTENDED] = dict(
                    verdict(case, journal, name + EXTENDED), second_look=True)
            else:
                first = {"outcome": "pending"}
        outcomes.append(first["outcome"])
    pending = [name for name, found in zip(LAYERED, outcomes)
               if found == "pending"]
    rejections = []
    for number in sorted(journal.rejected):
        line = journal.runs[number]
        run = run_of(line)
        reasons = line.get("rejections") or score.score(
            restricted(case, [run["source"]]), as_scored(run))["rejections"]
        rejections.append({
            **{name: run[name] for name in
               ("source", "system", "techniques", "ceiling")},
            "pair": run["harness"]["pair"], "rejections": reasons})
    return {
        "build": journal.head["build"],
        "strata": strata,
        "extended_strata_called_for": pending,
        "result": None if pending else form(outcomes),
        "rejections": rejections,
        "not_measured": sorted(journal.unmeasured),
        "answers": {
            source: {str(point["ceiling"]): [
                {response["judgment"]: response["answer"]
                 for response in run_of(run)["responses"]}
                for run in journal.repeats(source, score.ENGINE,
                                           point["ceiling"], False)]
                for point in case["grid"]}
            for source in case["splits"]["strata"][ANSWERS]},
        "lines": tally(journal),
    }


def tally(journal):
    """How many runs stand, were discarded and were rejected."""
    lost = sum(line.get("event") == "discarded-run" for line in journal.lines)
    taken = sum(len(line.get("runs", ())) for line in journal.lines)
    return {"stand": len(journal.slots), "rejected": len(journal.rejected),
            "discarded": lost + taken}


def validate(case, journal):
    """Checks each run line with the tool, and each against the journal."""
    if journal.head is None:
        raise EvaluationError("the file does not say how it was started")
    fixed = {}
    for line in journal.lines:
        if "event" in line:
            continue
        source = line["source"]
        if source not in fixed:
            fixed[source] = restricted(case, [source])
        scored = score.score(fixed[source], as_scored(line))
        if scored["rejected"] != line["harness"]["rejected"]:
            raise EvaluationError(
                f"the run {line['harness']['number']} is sorted wrongly")
        if line["build"] != journal.head["build"]:
            raise EvaluationError("the runs are of more than one build")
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
    changed = pilot.output(
        ["git", "-C", str(ROOT), "status", "--porcelain",
         "--untracked-files=all", "--", *paths])
    if changed:
        raise EvaluationError(
            f"the program or the harness has uncommitted changes:\n{changed}")
    build = pilot.output(["git", "rev-parse", "HEAD"])
    if expected is not None and expected != build:
        raise EvaluationError(f"the checkout is at {build}, not at {expected}")
    return build


def check_host(case, facts):
    """Refuses a host or an outside system that the record does not name."""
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
    release = re.search(r"\d+\.\d+\.\d+", facts["swipl"])
    pin = next(method["pin"] for method in case["outside_methods"]
               if method["system"] == OUTSIDE)
    if release is None or f" {release[0]}," not in pin:
        raise EvaluationError(f"the record pins {pin}")


def head_of(case, facts, program, build, pairs, sources):
    """What the first line states and what a continued file must share."""
    return {
        "case": case["id"], "version": case["version"],
        "case_sha256": hashlib.sha256(RECORD.read_bytes()).hexdigest(),
        "build": build, "pairs": pairs, "sources": sources,
        "program_sha256": hashlib.sha256(program.read_bytes()).hexdigest(),
        "host": facts,
    }


def begin(journal, head):
    """Starts a journal, or continues one of the same build and host."""
    if journal.head is None:
        if journal.lines:
            raise EvaluationError("the file holds something else")
        journal.event("started", **head)
        return
    differ = [name for name, value in head.items()
              if journal.head[name] != value]
    if differ:
        raise EvaluationError(
            f"the file was started with another {', '.join(differ)}")
    journal.event("continued")


def refuse_second(journal, directory, results):
    """Refuses a results file other than the one that the sources began."""
    marker = directory / MARKER
    if not marker.exists():
        return
    try:
        named = json.loads(marker.read_text(encoding="utf-8"))["results"]
    except (ValueError, KeyError, TypeError) as error:
        raise EvaluationError(f"{marker} names no results file") from error
    if journal.head is None or named != str(results.resolve()):
        raise EvaluationError(
            f"these sources began the evaluation {named}, as {marker} says, "
            "and the record admits one")


def mark(directory, results):
    """Says beside the sources which file is the evaluation of them.

    The marker is whole or absent, whenever the host stops."""
    marker = directory / MARKER
    if marker.exists():
        return
    written = directory / f"{MARKER}.new"
    with open(written, "w", encoding="utf-8") as file:
        file.write(json.dumps({"results": str(results.resolve())}) + "\n")
        file.flush()
        os.fsync(file.fileno())
    os.replace(written, marker)
    folder = os.open(directory, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(folder)
    finally:
        os.close(folder)


def execute(case, options):
    """Runs an evaluation, its extension or a rehearsal."""
    rehearsal = options.command == "rehearse"
    program = Path(options.program).resolve(strict=True)
    swipl = Path(options.swipl).resolve(strict=True)
    if rehearsal:
        build = pilot.output(["git", "rev-parse", "HEAD"]) + "-rehearsal"
        pairs, sources = options.pairs, options.names
        if pairs < 1:
            raise EvaluationError("a rehearsal makes one pair at least")
    else:
        build = committed(options.results, options.build)
        pairs, sources = case["replications"], None
    if options.command == "extend" and not Path(options.results).exists():
        raise EvaluationError("an evaluation that is not made is not extended")
    facts = pilot.host(swipl)
    facts.pop("phase")
    if not rehearsal:
        check_host(case, facts)
    path = Path(options.results)
    directory = Path(options.sources).resolve(strict=True)
    new = not path.exists()
    journal = Journal(path, rehearsal, writable=True)
    try:
        harness = Harness(
            case, journal, launch_counted, program,
            directory, swipl, build, pairs,
            published=not rehearsal and options.published)
        if options.command == "extend":
            called = called_for(case, journal)
            if sorted(options.names) != sorted(called):
                raise EvaluationError("the extended strata that the rule calls "
                                      f"for are: {', '.join(called) or 'none'}")
            chosen = further_sources(case, called)
        else:
            chosen = sources if rehearsal else first_sources(case)
        harness.admit(chosen)
        if not rehearsal:
            refuse_second(journal, directory, path)
        begin(journal, head_of(case, facts, program, build, pairs, sources))
        if not rehearsal:
            mark(directory, path)
        harness.phase(chosen)
        return tally(journal)
    finally:
        journal.close()
        if new and path.stat().st_size == 0:
            path.unlink()


def arguments_of(arguments):
    """The parsed command line."""
    parser = argparse.ArgumentParser(prog="evaluate.py", allow_abbrev=False)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("run", "extend", "rehearse", "validate", "report"):
        command = commands.add_parser(name, allow_abbrev=False)
        if name in ("run", "extend", "rehearse"):
            for option in ("--program", "--sources", "--swipl"):
                command.add_argument(option, required=True)
        if name in ("run", "extend"):
            command.add_argument("--build", metavar="COMMIT")
            command.add_argument("--published", action="store_true")
        if name == "rehearse":
            command.add_argument("--pairs", type=int, required=True)
        command.add_argument("results")
        if name in ("extend", "rehearse"):
            command.add_argument("names", nargs="+")
    return parser.parse_args(arguments)


def main(arguments):
    """Runs the command line and returns its status."""
    options = arguments_of(arguments)
    # Every stop is alike: the run at hand is written, and the same command
    # continues the journal. A signal that the caller has the harness ignore,
    # as `nohup` does with a hangup, is no stop.
    for name in STOPS:
        if signal.getsignal(name) != signal.SIG_IGN:
            signal.signal(name, signal.default_int_handler)
    try:
        case = json.loads(RECORD.read_text(encoding="utf-8"))
        score.check_case(case)
        if options.command in ("run", "extend", "rehearse"):
            found = execute(case, options)
        else:
            with open(options.results, encoding="utf-8") as results:
                rehearsal = '"rehearsal": true' in results.readline()
            if rehearsal and options.command == "report":
                raise EvaluationError("a rehearsal supports no report")
            journal = Journal(options.results, rehearsal)
            found = validate(case, journal)
            if options.command == "report":
                found = report(case, journal)
        print(json.dumps(found, indent=2))
    except (EvaluationError, pilot.PilotError, score.RecordError, OSError,
            subprocess.CalledProcessError) as error:
        print(f"evaluate: {error}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("evaluate: stopped. The same command continues the file",
              file=sys.stderr)
        return 130
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
