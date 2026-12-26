# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check the rules of the evaluation on a runner that starts no process.

    python3 -B -m unittest measurements/withdrawal-regimes/test_evaluate.py
"""

import contextlib
import dataclasses
import hashlib
import io
import json
from pathlib import Path
import re
import signal
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import evaluate  # noqa: E402
from evaluate import ANSWERS, EXTENDED, LAYERED, OUTSIDE, score  # noqa: E402

ENGINE = score.ENGINE
TEXT = "# {}\nclaim withdrawn p\nclaim kept q\nrule g p\nask g\n"
# Two sources a stratum, and one more in each extended stratum.
FIRST = [f"{name}-{seed}" for name in LAYERED for seed in (101, 102)]
TUNING = "layered-all-1"
POINTS = {ENGINE: (100, 200), OUTSIDE: (2, 4)}
OPERATING = 200


def record(pairs=2, further=(103,)):
    """A small record with the strata of the registered one."""
    added = [f"{name}-{seed}" for name in LAYERED for seed in further]
    files = [*FIRST, *added, TUNING]
    asked = [(f"{source}.{which}", source, answer) for source in files
             for which, answer in (("before", "supported"),
                                   ("after", "neither"))]
    asked.append(("diamond.both", "diamond", "supported"))
    strata = {name: [f"{name}-101", f"{name}-102"] for name in LAYERED}
    strata |= {name + EXTENDED: [
        *strata[name], *(f"{name}-{seed}" for seed in further)]
               for name in LAYERED}
    case = {field: "stated" for field in score.CASE_FIELDS}
    case.update(
        schema=score.CASE_SCHEMA, id="small", version=1,
        truth_contract={"signed-rules": "stated"},
        policies={"signed-rules": ["signed-rules"]}, arms=list(score.ARMS),
        techniques={"maintain": "stated"},
        splits={"tuning": [TUNING],
                "evaluation": ["diamond", *FIRST, *added],
                "strata": {**strata, ANSWERS: ["diamond"], "held": []}},
        answers=["supported", "opposed", "both", "neither"],
        judgments=[{"id": name, "source": source, "contract": "signed-rules",
                    "kind": "decision", "question": name, "answer": answer}
                   for name, source, answer in asked],
        missing_cells=[],
        outside_methods=[{**{field: "stated" for field in score.OUTSIDE_FIELDS},
                          "system": OUTSIDE,
                          "pin": "SWI-Prolog 11.0.4, built"}],
        host={"processor": "Chip with Radeon", "memory_kb": 64,
              "system": "Linux 7.3.8 on x86_64"},
        grid=[{"ceiling": steps, "outside_ceiling": seconds}
              for steps, seconds in zip(*POINTS.values())],
        operating_point=OPERATING,
        endpoints={"primary_margin": "0.05", "time_margin": "0.10",
                   "band": None},
        minimum_sources=2, replications=pairs, tolerated_regressions=0,
        open=[],
        source_files={"sha256": {
            source: hashlib.sha256(TEXT.format(source).encode()).hexdigest()
            for source in files}})
    return case


@dataclasses.dataclass(frozen=True)
class Call:
    """What a launch asks for."""

    system: str
    source: str
    state: bool
    ceiling: int
    load: bool


class Systems:
    """A runner that answers rightly, except as its rules say.

    A rule is the fields of the calls it meets, how many of them it
    changes, and the change: a function of the right outcome."""

    def __init__(self):
        self.calls = []
        self.launches = []
        self.rules = []

    def change(self, change, times=1, **fields):
        self.rules.append([fields, times, change])

    def read(self, launch):
        """The call of a command line."""
        command = launch.command
        if Path(command[0]).name == "swipl":
            text = Path(command[-1]).read_text(encoding="utf-8")
            source, form = re.search(
                r'"source":"([^"]+)","form":"([^"]+)"', text).groups()
            load = "-g" not in command
            return Call(OUTSIDE, source, form == "incremental",
                        None if load else launch.limit, load)
        _, first, second, last = command
        load = last == "load"
        source = second if first == ANSWERS else Path(first).stem
        return Call(ENGINE, source, second == "maintain",
                    None if load else int(last), load)

    def __call__(self, launch):
        call = self.read(launch)
        self.calls.append(call)
        self.launches.append((call, launch))
        outcome = evaluate.Outcome(
            printed=self.line(call), status=0, faults=0,
            instructions=1000 if call.load else 3000)
        for rule in self.rules:
            fields, times, change = rule
            if times and all(getattr(call, name) == value
                             for name, value in fields.items()):
                rule[1] -= 1
                return change(outcome)
        return outcome

    def line(self, call):
        costs = {"elapsed_ns": 10**9, "peak_kb": 8, "majflt": 0}
        if call.load:
            return "" if call.system == OUTSIDE else json.dumps(costs)
        if call.system == OUTSIDE:
            return json.dumps({
                "source": call.source,
                "form": "incremental" if call.state else "abolished",
                "before": "supported", "after": "neither", **costs})

        def judged(answer):
            return {"answer": answer, "checked": True, "stopped": False}
        head = {"ceiling": call.ceiling, "spent": 50, "refused": None, **costs}
        if call.source == "diamond":
            return json.dumps({
                **head, "source": "diamond",
                "responses": {"diamond.both": judged("supported")}})
        return json.dumps({
            **head, "source": f"{call.source}.txt",
            "arm": "maintain" if call.state else "rebuild",
            "before": judged("supported"), "after": judged("neither")})


def members(**fields):
    """A change of members of the line."""
    return lambda outcome: dataclasses.replace(
        outcome, printed=json.dumps({**json.loads(outcome.printed), **fields}))


def seen(**fields):
    """A change of what the harness sees."""
    return lambda outcome: dataclasses.replace(outcome, **fields)


def both(first, second):
    """Two changes."""
    return lambda outcome: second(first(outcome))


FALSE = members(after={"answer": "supported", "checked": True,
                       "stopped": False})
OVERRUN = members(spent=OPERATING + 1)
NO_LINE = seen(printed="", status=0)
FAULT = members(majflt=1)
UNCOUNTED = seen(instructions=None)
UNFINISHED = {"answer": None, "checked": False, "stopped": True}


def signalled(name):
    """A stop that arrives as the process ends."""
    def change(outcome):
        signal.raise_signal(name)
        return outcome
    return change


def stop(_outcome):
    """The harness is lost while a process runs, as in a stop of the host."""
    raise KeyboardInterrupt


class Fixture(unittest.TestCase):
    """A small record, its sources and a runner that starts no process."""

    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.directory = Path(scratch.name)
        # Nothing here outlives the test, so nothing waits for the disk.
        waits = mock.patch.object(evaluate.os, "fsync")
        waits.start()
        self.addCleanup(waits.stop)
        self.systems = Systems()
        self.use(record())
        self.path = self.directory / "results.jsonl"

    def use(self, case):
        """Takes a record and writes its sources."""
        self.case = case
        for source in self.case["source_files"]["sha256"]:
            (self.directory / f"{source}.txt").write_text(
                TEXT.format(source), encoding="utf-8")

    def run_all(self, sources=None, published=True, rehearsal=False):
        """Runs or continues the file and returns what stands by it."""
        journal = evaluate.Journal(self.path, rehearsal, writable=True)
        try:
            if journal.head is None:
                journal.event("started", build="commit")
            evaluate.Harness(
                self.case, journal, self.systems, "engine", self.directory,
                "swipl", "commit", published=published,
            ).phase(evaluate.first_sources(self.case)
                    if sources is None else sources)
        finally:
            journal.close()
        return self.read(rehearsal)

    def read(self, rehearsal=False):
        """The journal as a reader finds it, once the tool accepts it."""
        journal = evaluate.Journal(self.path, rehearsal)
        self.addCleanup(journal.close)
        evaluate.validate(self.case, journal)
        return journal

    def made(self, **fields):
        """The runs asked of the systems, without the load runs."""
        return [call for call in self.systems.calls if not call.load
                and all(getattr(call, name) == value
                        for name, value in fields.items())]

    def rejected(self, journal, slot):
        """Whether a rejected run stands as this repeat."""
        return journal.slots.get(slot) in journal.rejected


class Evaluation(Fixture):
    """The rules of `run_order` and of `endpoints`."""

    # A rejected run is never discarded.

    def test_a_rejected_run_stands_and_only_its_partner_is_made_again(self):
        """Neither a fault of the rejected run nor a partner that is lost
        discards it, in either order of the two."""
        source = FIRST[0]
        for state, change in ((False, FALSE), (True, OVERRUN)):
            with self.subTest(state=state):
                self.setUp()
                at = {"system": ENGINE, "source": source, "ceiling": 200}
                self.systems.change(both(change, FAULT), state=state, **at)
                self.systems.change(NO_LINE, state=not state, **at)
                journal = self.run_all([source])
                self.assertTrue(
                    self.rejected(journal, (source, ENGINE, 200, 0, state)))
                self.assertEqual(len(self.made(state=state, **at)), 2)
                self.assertEqual(len(self.made(state=not state, **at)), 3)
                self.assertIn((source, ENGINE, 200), journal.complete)

    def test_a_rejected_run_stands_when_its_load_run_fails(self):
        source = FIRST[0]
        at = {"system": ENGINE, "source": source, "state": True}
        self.systems.change(FALSE, ceiling=200, **at)
        # The first two load runs are those of the first point.
        loads = iter([False, False, True, False])
        self.systems.change(
            lambda outcome: dataclasses.replace(
                outcome, status=2 if next(loads) else 0),
            times=4, load=True, **at)
        journal = self.run_all([source])
        self.assertTrue(self.rejected(journal, (source, ENGINE, 200, 0, True)))
        self.assertEqual(len(self.made(ceiling=200, **at)), 2)

    def test_a_rejected_run_stands_in_the_second_round(self):
        source = FIRST[0]
        at = {"system": ENGINE, "source": source, "ceiling": 200}
        self.systems.change(FALSE, state=True, **at)
        # The next pair is lost five times, so the source is set aside.
        first = iter([False] + [True] * 5)
        self.systems.change(
            lambda outcome: NO_LINE(outcome) if next(first) else outcome,
            times=6, state=False, **at)
        journal = self.run_all([source])
        self.assertEqual(journal.aside, [(source, ENGINE)])
        self.assertTrue(self.rejected(journal, (source, ENGINE, 200, 0, True)))
        rounds = {
            (run["harness"]["pair"], run["techniques"]["maintain"]):
            run["harness"]["round"] for run in journal.runs.values()
            if journal.slots.get(evaluate.slot_of(run))
            == run["harness"]["number"] and run["ceiling"] == 200}
        self.assertEqual(rounds, {(0, True): 1, (0, False): 2,
                                  (1, True): 2, (1, False): 2})

    def test_a_rejected_run_stands_after_a_stop(self):
        source = FIRST[0]
        self.systems.change(OVERRUN, system=ENGINE, ceiling=100, state=False)
        self.systems.change(stop, system=ENGINE, ceiling=100, state=True)
        with self.assertRaises(KeyboardInterrupt):
            self.run_all([source])
        journal = self.run_all([source])
        self.assertTrue(
            self.rejected(journal, (source, ENGINE, 100, 0, False)))
        self.assertEqual(
            len(self.made(system=ENGINE, ceiling=100, state=False)), 2)

    def test_a_rejected_run_stands_when_the_stop_arrives_with_it(self):
        """The line is delivered, and the harness is told to stop before it
        has read it."""
        source = FIRST[0]
        for name in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP,
                     signal.SIGQUIT):
            with self.subTest(signal=name):
                self.setUp()
                self.addCleanup(signal.signal, name, signal.signal(
                    name, signal.default_int_handler))
                self.systems.change(
                    both(FALSE, signalled(name)), system=ENGINE, ceiling=100,
                    state=False)
                with self.assertRaises(KeyboardInterrupt):
                    self.run_all([source])
                # Nothing is started after the run that the stop met.
                self.assertEqual(len(self.systems.calls), 2)
                slot = (source, ENGINE, 100, 0, False)
                self.assertTrue(self.rejected(self.read(), slot))
                journal = self.run_all([source])
                self.assertTrue(self.rejected(journal, slot))
                # Two pairs, of which the rejected run is one repeat.
                self.assertEqual(len(self.made(
                    system=ENGINE, ceiling=100, state=False)), 2)

    def test_an_ignored_signal_stops_nothing(self):
        """A hangup reaches a harness that `nohup` started."""
        self.addCleanup(signal.signal, signal.SIGHUP,
                        signal.signal(signal.SIGHUP, signal.SIG_IGN))
        for name in set(evaluate.STOPS) - {signal.SIGHUP}:
            self.addCleanup(signal.signal, name, signal.getsignal(name))
        # There is no file yet, so the command ends once it is set up.
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(evaluate.main(["validate", str(self.path)]), 1)
        self.assertEqual(signal.getsignal(signal.SIGHUP), signal.SIG_IGN)
        self.systems.change(signalled(signal.SIGHUP), load=False)
        journal = self.run_all([FIRST[0]])
        self.assertTrue(evaluate.finished(self.case, journal, FIRST[:1]))

    def test_the_handlers_of_the_caller_are_back_after_a_run(self):
        """A stop between two runs is met at once, and not held back."""
        def own(*_):
            """The handler of the caller."""
        for name in evaluate.STOPS:
            self.addCleanup(signal.signal, name, signal.signal(name, own))
        self.run_all([FIRST[0]])
        for name in evaluate.STOPS:
            self.assertIs(signal.getsignal(name), own)

    def test_the_reader_refuses_a_rejected_run_listed_as_discarded(self):
        self.systems.change(FALSE, system=ENGINE, load=False)
        number, = self.run_all([FIRST[0]]).rejected
        with open(self.path, "a", encoding="utf-8") as results:
            results.write(json.dumps({
                "schema": evaluate.EVENT_SCHEMA, "event": "discarded-pair",
                "runs": [number]}) + "\n")
        with self.assertRaisesRegex(evaluate.EvaluationError, "rejected"):
            self.read()

    def test_a_rejection_without_a_count_gives_the_verdict_alone(self):
        for state, text in ((True, "rejected"), (False, "void")):
            with self.subTest(state=state):
                self.setUp()
                self.systems.change(
                    both(FALSE, UNCOUNTED), system=ENGINE, source=FIRST[0],
                    ceiling=OPERATING, state=state)
                journal = self.run_all()
                found = evaluate.verdict(self.case, journal, LAYERED[0])
                self.assertTrue(found["verdict"].startswith(text))
                self.assertIsNone(found["work"])
                self.assertEqual(len(self.made(
                    system=ENGINE, source=FIRST[0], ceiling=OPERATING)), 4)

    # A pair is discarded by what is seen of a run.

    def test_a_pair_is_discarded_whole_and_made_again_at_once(self):
        source = FIRST[0]
        for system, state in ((ENGINE, True), (OUTSIDE, False)):
            for change in (NO_LINE, seen(printed='{"source":'), FAULT,
                           seen(faults=1), UNCOUNTED, seen(faults=None)):
                with self.subTest(system=system, change=change):
                    self.setUp()
                    ceiling = POINTS[system][0]
                    self.systems.change(change, system=system, state=state,
                                        ceiling=ceiling)
                    journal = self.run_all([source])
                    states = [call.state for call in
                              self.made(system=system, ceiling=ceiling)]
                    self.assertEqual(
                        states, [False, True, False, True, True, False])
                    tries = [
                        journal.runs[journal.slots[
                            source, system, ceiling, 0, one]]
                        ["harness"]["attempt"] for one in (False, True)]
                    self.assertEqual(tries, [1, 1])
                    self.assertEqual(evaluate.tally(journal)["discarded"], 2)

    def test_a_line_of_another_run_is_no_line(self):
        for system, change in ((ENGINE, members(source="other.txt")),
                               (ENGINE, members(arm="rebuild")),
                               (ENGINE, members(ceiling=99)),
                               (OUTSIDE, members(form="abolished"))):
            with self.subTest(system=system):
                self.setUp()
                self.systems.change(change, system=system, state=True,
                                    load=False)
                journal = self.run_all([FIRST[0]])
                self.assertEqual(evaluate.tally(journal)["discarded"], 2)

    def test_a_figure_that_nothing_read_is_null(self):
        self.systems.change(NO_LINE, system=ENGINE, load=False)
        journal = self.run_all([FIRST[0]])
        run = next(line["run"] for line in journal.lines
                   if line.get("event") == "discarded-run")
        self.assertEqual(
            (run["spent"], run["time"], run["peak_bytes"], run["responses"]),
            (None, None, None, []))

    def test_an_answer_is_checked_only_when_the_engine_says_so(self):
        self.systems.change(members(after={
            "answer": "neither", "checked": False, "stopped": False}),
            system=ENGINE, load=False)
        journal = self.run_all([FIRST[0]])

        def checked(system, ceiling):
            run = journal.runs[journal.slots[
                FIRST[0], system, ceiling, 0, False]]
            return [answer["checked"] for answer in run["responses"]]
        self.assertEqual(checked(ENGINE, 100), [True, False])
        self.assertEqual(checked(OUTSIDE, 2), [False, False])

    def test_the_harness_judges_no_cause(self):
        """A run with its line stands whatever status it ends with."""
        self.systems.change(seen(status=139), times=100, load=False)
        journal = self.run_all([FIRST[0]])
        self.assertEqual(evaluate.tally(journal)["discarded"], 0)

    def test_an_outside_run_at_its_ceiling_is_unfinished_and_kept(self):
        held = seen(printed="", status=137, ended=True, peak_kb=8)
        self.systems.change(held, system=OUTSIDE, ceiling=2, state=True)
        # An engine run is ended after a limit that is no ceiling.
        self.systems.change(held, system=ENGINE, ceiling=100, state=True)
        journal = self.run_all([FIRST[0]])
        run = journal.runs[journal.slots[FIRST[0], OUTSIDE, 2, 0, True]]
        self.assertEqual((run["spent"], run["time"]), (2, 2))
        self.assertEqual({answer["kind"] for answer in run["responses"]},
                         {"unfinished"})
        self.assertEqual(len(self.made(system=OUTSIDE, ceiling=2)), 4)
        self.assertEqual(len(self.made(system=ENGINE, ceiling=100)), 6)

    def test_an_ended_outside_run_without_a_peak_is_discarded(self):
        self.systems.change(seen(printed="", ended=True, peak_kb=None),
                            system=OUTSIDE, state=True, load=False)
        journal = self.run_all([FIRST[0]])
        self.assertEqual(evaluate.tally(journal)["discarded"], 2)

    def test_each_process_has_the_limit_of_the_record(self):
        """The seconds of the outside method count from its first goal."""
        self.run_all([FIRST[0], "diamond"])
        for call, launch in self.systems.launches:
            goal = call.system == OUTSIDE and not call.load
            self.assertEqual(launch.limit, call.ceiling if goal else 600)
            self.assertEqual(launch.after, "first goal" if goal else None)

    def test_the_ceiling_counts_from_the_first_goal(self):
        """The start takes 1.5 seconds under a ceiling of 2."""
        launch = evaluate.Launch(("swipl",), 2, "first goal")
        for lasts, ended in ((1.9, False), (2.1, True)):
            with self.subTest(lasts=lasts), tempfile.TemporaryFile() as err:
                clock = [0.0]

                def finished(seconds, end=1.5 + lasts, err=err, clock=clock):
                    clock[0] = min(clock[0] + seconds, end)
                    if clock[0] >= 1.5 and not err.tell():
                        err.write(b"first goal\n")
                        err.flush()
                    return clock[0] >= end
                self.assertEqual(
                    evaluate._wait(finished, launch, err.fileno()),
                    (ended, True))

    # A load run.

    def test_a_load_run_without_a_line_is_no_loss(self):
        self.systems.change(seen(printed=""), times=1000, load=True)
        journal = self.run_all([FIRST[0]])
        self.assertEqual(evaluate.tally(journal)["discarded"], 0)
        self.assertEqual({run["load"] for run in journal.runs.values()},
                         {1000})

    def test_a_pair_is_discarded_with_its_load_run(self):
        for system, changes in (
                (ENGINE, (seen(status=2), FAULT, seen(faults=1), UNCOUNTED,
                          seen(ended=True))),
                (OUTSIDE, (seen(status=1), seen(faults=1), UNCOUNTED))):
            for change in changes:
                with self.subTest(system=system, change=change):
                    self.setUp()
                    self.systems.change(change, system=system, load=True,
                                        state=True)
                    journal = self.run_all([FIRST[0]])
                    self.assertEqual(evaluate.tally(journal)["discarded"], 2)
                    self.assertEqual(len(self.made(
                        system=system, ceiling=POINTS[system][0])), 6)

    def test_the_costs_of_a_load_run_are_published(self):
        self.systems.change(seen(elapsed=0.5, greatest_kb=3), times=100,
                            load=True)
        journal = self.run_all([FIRST[0]])
        costs = {run["system"]: run["harness"]["load_run"]
                 for run in journal.runs.values()}
        self.assertEqual({system: (cost["time"], cost["peak_bytes"])
                          for system, cost in costs.items()},
                         {ENGINE: (1, 8192), OUTSIDE: (0.5, 3072)})

    # The second round.

    def test_a_source_set_aside_is_run_again_once_for_that_system(self):
        source = FIRST[0]
        for broken in POINTS[OUTSIDE]:
            with self.subTest(broken=broken):
                self.setUp()
                self.systems.change(NO_LINE, times=5, system=OUTSIDE, source=source,
                                    ceiling=broken, state=True)
                journal = self.run_all()
                calls = [call for call in self.systems.calls if not call.load]
                last = max(place for place, call in enumerate(calls)
                           if call.source == "diamond")
                again = calls[last + 1:]
                self.assertEqual({(call.source, call.system) for call in again},
                                 {(source, OUTSIDE)})
                # From the first pair of the first point, and not where it broke.
                self.assertEqual([call.ceiling for call in again], [2] * 4 + [4] * 4)
                read = [run["harness"]["round"] for ceiling in POINTS[OUTSIDE]
                        for state in (False, True)
                        for run in journal.repeats(source, OUTSIDE, ceiling, state)]
                self.assertEqual(read, [2] * 8)
                # Every run of the first round is published as discarded.
                first = {number for number, run in journal.runs.items()
                         if run["system"] == OUTSIDE
                         and run["source"] == source
                         and run["harness"]["round"] == 1}
                taken = {number for line in journal.lines
                         for number in line.get("runs", ())}
                self.assertTrue(first)
                self.assertEqual(taken, first)
                # Nothing more is run in the first round once it is set aside.
                self.assertEqual(len(self.made(
                    source=source, system=OUTSIDE, ceiling=4)),
                    14 if broken == 4 else 4)
                # The other system ran once.
                self.assertEqual(len(self.made(source=source, system=ENGINE)), 8)
                self.assertEqual({run["harness"]["round"] for state in (False, True)
                                  for run in journal.repeats(source, ENGINE, 200,
                                                             state)}, {1})

    def test_a_second_round_that_fails_at_a_point_is_the_last(self):
        """The points beside the one that fails are measured."""
        source = FIRST[0]
        self.systems.change(NO_LINE, times=1000, system=ENGINE, source=source,
                            ceiling=100, state=False)
        journal = self.run_all()
        self.assertEqual(
            len(self.made(source=source, system=ENGINE, ceiling=100,
                          state=False)), 10)
        self.assertEqual(journal.unmeasured, {(source, ENGINE, 100)})
        self.assertIn((source, ENGINE, OPERATING), journal.complete)
        self.assertIsNotNone(
            evaluate.verdict(self.case, journal, LAYERED[0])["work"])

    def test_a_source_not_measured_leaves_its_stratum_undecided(self):
        self.systems.change(NO_LINE, times=1000, system=ENGINE,
                            source=FIRST[0], ceiling=OPERATING)
        journal = self.run_all()
        found = evaluate.verdict(self.case, journal, LAYERED[0])
        self.assertTrue(found["verdict"].startswith("not measured"))
        self.assertFalse(found["extend"])

    # The order, the refusals and a stop.

    def test_the_order_of_sources_points_systems_and_states(self):
        self.case = record(pairs=3)
        self.run_all()
        calls = self.systems.calls
        # Each run has its load run beside it.
        for load, run in zip(calls[::2], calls[1::2], strict=True):
            self.assertEqual(
                load, dataclasses.replace(run, ceiling=None, load=True))
        runs = calls[1::2]
        self.assertEqual(list(dict.fromkeys(call.source for call in runs)),
                         [*FIRST, "diamond"])
        alternating = [False, True, True, False, False, True]
        self.assertEqual(
            [(call.system, call.ceiling, call.state) for call in runs[:24]],
            [(system, POINTS[system][point], state) for point in (0, 1)
             for system in (ENGINE, OUTSIDE) for state in alternating])
        self.assertEqual(runs[-2:], [
            Call(ENGINE, "diamond", False, ceiling, False)
            for ceiling in POINTS[ENGINE]])

    def test_an_evaluation_source_needs_the_published_build(self):
        with self.assertRaisesRegex(evaluate.EvaluationError, "published"):
            self.run_all(published=False)
        self.assertEqual(self.systems.calls, [])

    def test_a_rehearsal_runs_no_evaluation_source(self):
        with self.assertRaisesRegex(evaluate.EvaluationError, "rehearsal"):
            self.run_all([TUNING, FIRST[0]], rehearsal=True)
        self.assertEqual(self.systems.calls, [])

    def test_a_rehearsal_is_no_part_of_an_evaluation(self):
        journal = self.run_all([TUNING], published=False, rehearsal=True)
        for line in journal.lines:
            self.assertTrue(line["rehearsal"])
            self.assertNotEqual(line["schema"], score.RUN_SCHEMA)
        with self.assertRaisesRegex(evaluate.EvaluationError, "rehearsal"):
            self.run_all()

    def test_every_digest_is_checked_before_the_first_run(self):
        (self.directory / f"{FIRST[-1]}.txt").write_text(
            TEXT.format("other"), encoding="utf-8")
        with self.assertRaisesRegex(evaluate.EvaluationError, "digest"):
            self.run_all()
        self.assertEqual(self.systems.calls, [])

    def test_a_stop_repeats_the_running_system_from_its_first_pair(self):
        source, other = FIRST[1], FIRST[0]
        self.systems.change(stop, system=OUTSIDE, source=source, ceiling=4,
                            state=True)
        with self.assertRaises(KeyboardInterrupt):
            self.run_all()
        before = len(self.systems.calls)
        # A stop of the host can cut the line that was being written.
        with open(self.path, "ab") as results:
            results.write(b'{"schema": "entailkit.ru')
        journal = self.run_all()
        again = [call for call in self.systems.calls[before:] if not call.load]
        self.assertEqual({call.system for call in again[:8]}, {OUTSIDE})
        self.assertEqual([call.ceiling for call in again
                          if call.source == source], [2] * 4 + [4] * 4)
        self.assertFalse([call for call in again if call.source == other])
        # The four runs of the first point and the one of the second.
        self.assertEqual(evaluate.tally(journal)["discarded"], 5)
        self.assertEqual(evaluate.tally(journal)["stand"],
                         len(FIRST) * 2 * 2 * 4 + 2)

    # The rule of the record for a stratum.

    def test_the_rule_of_the_record_reads_the_interval(self):
        """Work of 2000 in the baseline, and a margin of a tenth."""
        works = {LAYERED[0]: (1000, 1000), LAYERED[1]: (1700, 1700),
                 LAYERED[2]: (1600, 2000), LAYERED[3]: (1900, 1900),
                 LAYERED[4]: (2600, 2600)}
        for name, pair in works.items():
            for seed, work in zip((101, 102, 103), (*pair, 1000)):
                self.systems.change(
                    seen(instructions=1000 + work), times=1000, system=ENGINE,
                    source=f"{name}-{seed}", state=True, load=False)
        journal = self.run_all()
        found = evaluate.report(self.case, journal)
        self.assertEqual([found["strata"][name]["outcome"] for name in LAYERED],
                         ["kept", "kept", None, "dropped", "dropped"])
        self.assertEqual(found["extended_strata_called_for"], [LAYERED[2]])
        self.assertIsNone(found["result"])
        # The extended stratum adds its further source and no other.
        before = len(self.systems.calls)
        journal = self.run_all(
            evaluate.further_sources(self.case, [LAYERED[2]]))
        self.assertEqual({call.source for call in self.systems.calls[before:]},
                         {f"{LAYERED[2]}-103"})
        found = evaluate.report(self.case, journal)
        self.assertIn(LAYERED[2] + EXTENDED, found["strata"])
        self.assertTrue(found["result"].startswith("bracketed"))

    def judged(self, *changes):
        """The verdict of the first stratum when its engine runs at the
        operating point differ so. A change has a state, or None for both."""
        self.setUp()
        for state, change in changes:
            fields = {} if state is None else {"state": state}
            for source in FIRST[:2]:
                self.systems.change(change, times=1000, system=ENGINE,
                                    source=source, ceiling=OPERATING, **fields)
        return evaluate.verdict(self.case, self.run_all(), LAYERED[0])

    def test_each_verdict_of_the_tool_has_its_outcome(self):
        half = members(after=UNFINISHED)
        none = members(before=UNFINISHED, after=UNFINISHED)
        faster = seen(instructions=1100)
        for changes, text, outcome in (
                (((True, FALSE),), "rejected", "dropped"),
                (((False, FALSE),), "void", None),
                (((None, FALSE),), "rejected", "dropped"),
                # The candidate settles less, and its work is not read.
                (((True, both(half, faster)),),
                 "unequal coverage: dropped", "dropped"),
                (((False, half),), "unequal coverage: kept", "kept"),
                (((None, none),), "no coverage", None),
                # A bound equal to one less the margin decides nothing.
                (((True, seen(instructions=2800)),), "not decided", None)):
            with self.subTest(text=text):
                found = self.judged(*changes)
                self.assertTrue(found["verdict"].startswith(text), found)
                self.assertEqual(found["outcome"], outcome)
                self.assertEqual(found["extend"], text == "not decided")

    def test_a_rejection_is_read_before_a_source_not_measured(self):
        for state, text in ((True, "rejected"), (False, "void")):
            with self.subTest(state=state):
                self.setUp()
                self.systems.change(FALSE, system=ENGINE, source=FIRST[0],
                                    ceiling=OPERATING, state=state)
                self.systems.change(NO_LINE, times=1000, system=ENGINE,
                                    source=FIRST[1], ceiling=OPERATING)
                found = evaluate.verdict(
                    self.case, self.run_all(), LAYERED[0])
                self.assertTrue(found["verdict"].startswith(text))
                self.assertEqual(found["not_measured"], [FIRST[1]])

    def works(self, stratum, works):
        """Gives the candidate this work on each seed of a stratum. That of
        the baseline is 2000."""
        for seed, work in works.items():
            self.systems.change(
                seen(instructions=1000 + work), times=1000, system=ENGINE,
                source=f"{stratum}-{seed}", state=True, load=False)

    def test_the_lower_bound_is_read_against_the_margin(self):
        """The ratio is 0.925 and its interval starts at 0.85."""
        self.works(LAYERED[0], {101: 1700, 102: 2000})
        found = evaluate.verdict(self.case, self.run_all(), LAYERED[0])
        self.assertGreater(found["work"]["point"], 0.9)
        self.assertTrue(found["verdict"].startswith("not decided"))
        self.assertTrue(found["extend"])

    def test_the_second_look_is_read_in_the_result(self):
        """The first look decides nothing, and the extended one is a gain."""
        further = range(103, 113)
        self.use(record(further=further))
        self.works(LAYERED[0], {101: 1790, 102: 1810,
                                **dict.fromkeys(further, 1600)})
        self.run_all()
        journal = self.run_all(
            evaluate.further_sources(self.case, [LAYERED[0]]))
        found = evaluate.report(self.case, journal)
        self.assertIsNone(found["strata"][LAYERED[0]]["outcome"])
        self.assertEqual(
            found["strata"][LAYERED[0] + EXTENDED]["outcome"], "kept")
        self.assertTrue(found["result"].startswith("bracketed"))

    def test_no_stratum_is_judged_before_every_source_is_run(self):
        journal = self.run_all(FIRST)
        with self.assertRaisesRegex(evaluate.EvaluationError, "judged"):
            evaluate.report(self.case, journal)

    def test_the_result_has_one_of_five_forms(self):
        kept, dropped = "kept", "dropped"
        for outcomes, start in (
                ([None, dropped, dropped, None, dropped], "none kept"),
                ([kept] * 5, "all kept"),
                ([kept, None, kept, None, None], "kept without an upper end"),
                ([kept, kept, None, dropped, dropped], "bracketed"),
                ([kept, dropped, kept, None, dropped], "not ordered")):
            self.assertTrue(evaluate.form(outcomes).startswith(start))


class Command(Fixture):
    """What the commands refuse before a process is started."""

    def setUp(self):
        super().setUp()
        self.head = "commit"
        self.changed = ""
        self.facts = {
            "uname": "Linux 7.3.8-1 x86_64", "cpu": "CHIP w/ Radeon",
            "memory": "64 kB", "swipl": "SWI-Prolog version 11.0.4 for x"}
        for name in ("program", "swipl"):
            (self.directory / name).write_text("first", encoding="utf-8")
        for target, name, value in (
                (evaluate, "launch_counted", self.systems),
                (evaluate.pilot, "host",
                 lambda swipl: {"phase": "host", **self.facts}),
                (evaluate.pilot, "output", lambda command: (
                    self.changed if "status" in command else self.head))):
            patched = mock.patch.object(target, name, value)
            patched.start()
            self.addCleanup(patched.stop)

    def command(self, name, *more, results=None):
        """Runs a command on the small record."""
        results = self.path if results is None else results
        return evaluate.execute(self.case, evaluate.arguments_of([
            name, "--program", str(self.directory / "program"),
            "--sources", str(self.directory),
            "--swipl", str(self.directory / "swipl"), str(results), *more]))

    def refused(self, text, name, *more, **fields):
        """A command that ends with this message and starts no process."""
        before = len(self.systems.calls)
        with self.assertRaisesRegex(evaluate.EvaluationError, text):
            self.command(name, *more, **fields)
        self.assertEqual(len(self.systems.calls), before)

    def test_run_needs_the_statement_that_the_build_is_published(self):
        self.refused("published", "run")
        self.assertFalse(self.path.exists())
        self.assertFalse((self.directory / evaluate.MARKER).exists())
        self.command("run", "--published")
        self.assertEqual(self.read().head["build"], "commit")

    def test_run_refuses_a_build_that_is_not_the_commit(self):
        self.refused("not at other", "run", "--published", "--build", "other")
        self.changed = " M evaluate.py"
        self.refused("uncommitted", "run", "--published")

    def test_run_refuses_what_the_record_does_not_name(self):
        for name, value in (("cpu", "Other"), ("memory", "65 kB"),
                            ("uname", "Linux 7.3.9-1 x86_64"),
                            ("swipl", "SWI-Prolog version 11.0.5 for x")):
            with self.subTest(name=name), mock.patch.dict(
                    self.facts, {name: value}):
                self.refused("the record", "run", "--published")

    def test_a_file_is_continued_with_its_build_and_program_alone(self):
        self.systems.change(stop, system=OUTSIDE, load=False)
        with self.assertRaises(KeyboardInterrupt):
            self.command("run", "--published")
        self.head = "later"
        self.refused("another build", "run", "--published")
        self.head = "commit"
        (self.directory / "program").write_text("second", encoding="utf-8")
        self.refused("another program", "run", "--published")
        (self.directory / "program").write_text("first", encoding="utf-8")
        self.command("run", "--published")
        self.assertTrue(evaluate.finished(self.case, self.read(), FIRST))

    def test_the_sources_begin_one_results_file(self):
        self.command("run", "--published")
        self.refused("admits one", "run", "--published",
                     results=self.directory / "second.jsonl")
        self.assertFalse((self.directory / "second.jsonl").exists())

    def test_a_file_begun_elsewhere_is_not_continued(self):
        """The marker names one file, and another one was begun before."""
        self.command("run", "--published")
        other = self.directory / "other.jsonl"
        other.write_bytes(self.path.read_bytes())
        self.refused("admits one", "run", "--published", results=other)
        # The file that the marker names is no longer there.
        self.path.unlink()
        self.refused("admits one", "run", "--published")

    def test_a_results_file_is_known_by_its_resolved_path(self):
        """A path through a link names the file that the marker names."""
        link = self.directory / "link"
        link.symlink_to(self.directory, target_is_directory=True)
        self.command("run", "--published", results=link / self.path.name)
        before = len(self.systems.calls)
        for results in (link / self.path.name, self.path):
            self.command("run", "--published", results=results)
        self.assertEqual(len(self.systems.calls), before)

    def test_a_damaged_marker_is_refused(self):
        self.command("run", "--published")
        for text in ("", '{"results": "/', "{}", "[]"):
            with self.subTest(text=text):
                (self.directory / evaluate.MARKER).write_text(
                    text, encoding="utf-8")
                for results in (self.path, self.directory / "second.jsonl"):
                    self.refused("names no results file", "run",
                                 "--published", results=results)

    def test_extend_runs_the_strata_that_the_rule_calls_for(self):
        self.refused("not extended", "extend", LAYERED[0])
        # One stratum has an interval about the bound, and the others a loss.
        self.systems.change(seen(instructions=2600), times=1000, load=False,
                            system=ENGINE, source=FIRST[2], state=True)
        self.command("run", "--published")
        self.refused(LAYERED[1], "extend", LAYERED[0], "--published")
        self.refused("published", "extend", LAYERED[1])
        before = len(self.systems.calls)
        self.command("extend", LAYERED[1], "--published")
        self.assertEqual({call.source for call in self.systems.calls[before:]},
                         {f"{LAYERED[1]}-103"})

    def test_extend_waits_for_every_source(self):
        self.systems.change(stop, source="diamond", load=False)
        with self.assertRaises(KeyboardInterrupt):
            self.command("run", "--published")
        self.refused("judged", "extend", LAYERED[1], "--published")

    def test_rehearse_refuses_an_evaluation_source(self):
        self.refused("rehearsal", "rehearse", TUNING, FIRST[0], "--pairs", "1")


if __name__ == "__main__":
    unittest.main()
