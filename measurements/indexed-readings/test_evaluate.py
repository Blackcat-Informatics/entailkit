# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check the rules of the evaluation on a runner that starts no process.

    python3 -B -m unittest measurements/indexed-readings/test_evaluate.py
"""

import collections
import contextlib
import dataclasses
from fractions import Fraction
import hashlib
import io
import json
import lzma
from pathlib import Path
import signal
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import evaluate  # noqa: E402
from evaluate import ARMS, ATTEMPTS, POLICIES, STRATA, score  # noqa: E402

TEXT = """== {}
reading r0 w0 s0 t0 h0
reading r1 w0 s1 t0 h0
claim r0 s0 +p
ask r0 p
"""
CEILINGS = (100, 200)
OPERATING = 200
TUNING = "accounts_2_0_0_1"
# The least and the greatest work that a rule of a test gives.
WORK = 20000
ANSWERS = {"least": "supported", "k3": "no-valuation"}


def members(stratum):
    """The two sources of a stratum of the small record."""
    share = stratum.split("-")[1]
    bridge = int(stratum.endswith("-bridge"))
    return [f"accounts_2_{share}_{bridge}_{seed}" for seed in (101, 102)]


FIRST = members(STRATA[0])


def record(repeats=4):
    """A small record with the strata and the techniques of the registered
    one. Each source asks one judgment under each policy."""
    evaluated = [source for name in STRATA for source in members(name)]
    files = [*evaluated, TUNING]
    case = {field: "stated" for field in score.CASE_FIELDS}
    case.update(
        schema=score.CASE_SCHEMA, id="small", version=2,
        truth_contract=dict.fromkeys(POLICIES, "stated"),
        policies={policy: [policy] for policy in POLICIES},
        arms=list(score.ARMS),
        techniques=dict.fromkeys(ARMS["separate"], "stated"),
        splits={"tuning": [TUNING], "evaluation": evaluated,
                "strata": {name: members(name) for name in STRATA}},
        answers=["supported", "opposed", "no-valuation"],
        judgments=[{"id": f"{source}.ask.1.{policy}", "source": source,
                    "contract": policy, "kind": "decision", "question": "p",
                    "answer": answer}
                   for source in files for policy, answer in ANSWERS.items()],
        missing_cells=[], outside_methods=[],
        host={"processor": "Chip with Radeon", "memory_kb": 64,
              "system": "Linux 7.3.8 on x86_64"},
        grid=[{"ceiling": ceiling} for ceiling in CEILINGS],
        operating_point=OPERATING,
        endpoints={"primary_margin": "0.05", "time_margin": "0.10",
                   "band": None},
        minimum_sources=2, replications=repeats, tolerated_regressions=0,
        open=[], source_files={"sha256": {
            source: hashlib.sha256(TEXT.format(source).encode()).hexdigest()
            for source in files}})
    return case


@dataclasses.dataclass(frozen=True)
class Call:
    """What a launch asks for."""

    source: str
    arm: str
    policy: str
    ceiling: int | None
    load: bool


class Program:
    """A runner that answers rightly, except as its rules say.

    A rule is the fields of the calls it meets, how many of them it
    changes, and the change: a function of the right outcome."""

    def __init__(self):
        self.calls = []
        self.limits = set()
        self.rules = []

    def change(self, change, times=1, load=False, **fields):
        self.rules.append([{"load": load, **fields}, times, change])

    def __call__(self, launch):
        _, path, arm, policy, last = launch.command
        load = last == "load"
        call = Call(Path(path).stem, arm, policy,
                    None if load else int(last), load)
        self.calls.append(call)
        self.limits.add(launch.limit)
        outcome = evaluate.regimes.Outcome(
            printed=self.lines(call), status=0, faults=0,
            instructions=1000 if load else 1000 + WORK)
        for rule in self.rules:
            fields, times, change = rule
            if times and all(getattr(call, name) == value
                             for name, value in fields.items()):
                rule[1] -= 1
                return change(outcome)
        return outcome

    def lines(self, call):
        named = {"arm": call.arm, "policy": call.policy}
        process = {"kind": "process", **named, "ceiling": call.ceiling or 0,
                   "elapsed_ns": 10**9, "peak_kb": 8, "majflt": 0}
        if call.load:
            return json.dumps(process)
        charges = dict.fromkeys(("admission", "output", "stop"))
        charges |= dict(zip(evaluate.study.CHARGES, (10, 0, 20, 5, 15)))
        return "\n".join(map(json.dumps, (
            {"theory": call.source, "id": "ask.1", "kind": "reading",
             "reading": "r0", **named, "status": ANSWERS[call.policy],
             "depends": [["r0", "s0", "+p"]], "bridges": []},
            {"theory": call.source, "kind": "spend", **named, "steps": 50,
             "charges": charges, "entries": 7, "requests": 1, "prepares": 1,
             "again": 0, "stopped": False},
            process)))


def line(place, **fields):
    """A change of members of one line: 0 the judgment, 1 the spend and 2
    the process."""
    def change(outcome):
        found = [json.loads(text) for text in outcome.printed.splitlines()]
        found[place] |= fields
        return dataclasses.replace(
            outcome, printed="\n".join(map(json.dumps, found)))
    return change


def seen(**fields):
    """A change of what the harness sees."""
    return lambda outcome: dataclasses.replace(outcome, **fields)


def both(first, second):
    """Two changes."""
    return lambda outcome: second(first(outcome))


def work(amount):
    """A change of the work of a run."""
    return seen(instructions=1000 + amount)


FALSE = line(0, status="opposed")
OPEN = line(0, status="undetermined")
OVERRUN = line(1, steps=OPERATING + 1, charges={
    **dict.fromkeys(("admission", "output", "stop")),
    **dict(zip(evaluate.study.CHARGES, (OPERATING + 1, 0, 0, 0, 0)))})
FOREIGN = line(0, depends=[["r1", "s1", "+p"]])
LOST = seen(printed="", status=2, complaint="Supported without its evidence "
            "or its stop")
NO_LINE = seen(printed="")
OTHER_ARM = line(0, arm="another")


def twice(outcome):
    """The judgment line is printed a second time."""
    first, *rest = outcome.printed.splitlines()
    return dataclasses.replace(outcome, printed="\n".join((first, first, *rest)))


FAULT = line(2, majflt=1)


def signalled(name):
    """A stop that arrives as the process ends."""
    def change(outcome):
        signal.raise_signal(name)
        return outcome
    return change


def stop(_outcome):
    """The harness is lost while a process runs, as in a stop of the host."""
    raise KeyboardInterrupt


# The digest of the small record, as the journal names it.
DIGEST = "digest"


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
        self.program = Program()
        self.case = record()
        for source in self.case["source_files"]["sha256"]:
            (self.directory / f"{source}.txt").write_text(
                TEXT.format(source), encoding="utf-8")
        self.path = self.directory / "results.jsonl"

    def run_all(self, sources=None, published=True, rehearsal=False):
        """Runs or continues the file and returns what stands by it."""
        sources = (evaluate.evaluation_sources(self.case)
                   if sources is None else sources)
        journal = evaluate.Journal(self.path, OPERATING, rehearsal,
                                   writable=True)
        try:
            if journal.head is None:
                journal.event(
                    "started", build="commit", case="small", version=2,
                    case_sha256=DIGEST,
                    sources=sources, repeats=self.case["replications"])
            evaluate.Harness(
                self.case, journal, self.program, "program", self.directory,
                "commit", published=published).phase(sources)
        finally:
            journal.close()
        return self.read(rehearsal)

    def read(self, rehearsal=False, path=None):
        """The journal as a reader finds it, once the tool accepts it."""
        path = self.path if path is None else path
        journal = evaluate.Journal(path, OPERATING, rehearsal)
        self.addCleanup(journal.close)
        evaluate.validate(self.case, DIGEST, path, journal)
        return journal

    def made(self, **fields):
        """The runs asked of the program, without the load runs."""
        return [call for call in self.program.calls if not call.load
                and all(getattr(call, name) == value
                        for name, value in fields.items())]

    def events(self, name):
        """The events of one name in the file."""
        lines = map(json.loads, self.path.read_text().splitlines())
        return [found for found in lines if found.get("event") == name]


CELL = {"source": FIRST[0], "arm": "column", "policy": "least",
        "ceiling": OPERATING}
SLOT = evaluate.Slot(FIRST[0], OPERATING, 0, "column", "least")


class Runs(Fixture):
    """The rules of `run_order`."""

    # The order.

    def test_the_order_of_sources_ceilings_repeats_and_cells(self):
        self.run_all()
        calls = self.program.calls
        # Each run has its own load run directly before it.
        for load, run in zip(calls[::2], calls[1::2], strict=True):
            self.assertEqual(
                load, dataclasses.replace(run, ceiling=None, load=True))
        runs = calls[1::2]
        self.assertEqual(
            list(dict.fromkeys(call.source for call in runs)),
            [source for name in STRATA for source in members(name)])
        first = [call for call in runs if call.source == FIRST[0]]
        self.assertEqual([call.ceiling for call in first],
                         [100] * 32 + [200] * 32)
        self.assertEqual(
            [(call.arm, call.policy) for call in first[:32]],
            [cell for repeat in range(4) for cell in evaluate.block(repeat)])

    def test_the_arms_form_a_latin_square_and_the_policies_alternate(self):
        blocks = [evaluate.block(repeat) for repeat in range(4)]
        for cells in blocks:
            self.assertEqual(set(cells), {(arm, policy) for arm in ARMS
                                          for policy in POLICIES})
        orders = [[arm for arm, _ in cells[::2]] for cells in blocks]
        for column in zip(*orders):
            self.assertEqual(set(column), set(ARMS))
        follows = collections.Counter(
            pair for order in orders for pair in zip(order, order[1:]))
        self.assertEqual(set(follows.values()), {1})
        self.assertEqual(len(follows), 12)
        self.assertEqual([cells[0][1] for cells in blocks],
                         [*POLICIES, *POLICIES])
        # Each cell is the first of its two in half of the repeats.
        firsts = collections.Counter(
            cell for cells in blocks for cell in cells[::2])
        self.assertEqual(set(firsts.values()), {2})
        self.assertEqual(len(firsts), 8)

    def test_the_blocks_are_those_that_the_record_states(self):
        stated = (
            ("separate partition encoded column", "least k3 least k3"),
            ("partition column separate encoded", "k3 least k3 least"),
            ("column encoded partition separate", "least k3 least k3"),
            ("encoded separate column partition", "k3 least k3 least"))
        for repeat, (arms, firsts) in enumerate(stated):
            other = {"least": "k3", "k3": "least"}
            self.assertEqual(list(evaluate.block(repeat)), [
                (arm, policy)
                for arm, first in zip(arms.split(), firsts.split())
                for policy in (first, other[first])])

    def test_a_run_out_of_the_registered_order_is_refused(self):
        self.run_all([FIRST[0]])
        text = self.path.read_text().splitlines()
        lines = list(map(json.loads, text))
        lines[1], lines[2] = lines[2], lines[1]
        for number, run in enumerate(lines[1:3]):
            run["harness"]["number"] = number
        self.path.write_text("\n".join(map(json.dumps, lines)) + "\n")
        with self.assertRaisesRegex(evaluate.EvaluationError, "order"):
            self.read()

    # What is discarded, and how often.

    def test_a_run_is_discarded_alone_and_made_again_at_once(self):
        """The unit is one run with its load run. No other run of the block
        is made again."""
        load = {**CELL, "ceiling": None, "load": True}
        # The lines of a run that is ended or fails are complete here.
        cases = [(CELL, change) for change in (
            seen(ended=True), seen(status=2), NO_LINE, seen(printed='{"theory":'), FAULT,
            seen(faults=1), seen(faults=None), seen(instructions=None), OTHER_ARM, twice)]
        cases += [(load, change) for change in (
            seen(status=2), seen(faults=1), seen(instructions=None),
            seen(instructions=10**6), seen(ended=True))]
        for at, change in cases:
            with self.subTest(at=at, change=change):
                self.setUp()
                self.program.change(change, **at)
                journal = self.run_all([FIRST[0]])
                self.assertEqual(journal.discarded, 1)
                runs = [call for call in self.program.calls if not call.load]
                self.assertEqual(len(runs), 65)
                self.assertEqual(sum(
                    first == second for first, second in zip(runs, runs[1:])),
                    1)
                self.assertEqual(len(self.events("discarded-run")), 1)
                self.assertEqual(journal.aside, [])

    def test_a_line_of_another_run_is_no_result(self):
        for change in (line(0, theory="other"), line(0, id="ask.2"),
                       line(1, arm="wide"), line(2, ceiling=99),
                       line(2, policy="fde"), line(1, steps=51),
                       line(1, steps=-1)):
            with self.subTest(change=change):
                self.setUp()
                self.program.change(change, **CELL)
                self.assertEqual(self.run_all([FIRST[0]]).discarded, 1)

    def test_an_uncounted_charge_is_never_read_as_a_count(self):
        """Admission, output and the stop are stated as null alone."""
        self.program.change(line(1, charges={
            "admission": 0, "output": None, "stop": None,
            **dict(zip(evaluate.study.CHARGES, (10, 0, 20, 5, 15)))}), **CELL)
        journal = self.run_all([FIRST[0]])
        self.assertEqual(journal.discarded, 1)
        for run in journal.runs.values():
            self.assertIsNone(run["harness"]["charges"]["output"])

    def test_every_process_is_ended_after_the_limit_of_the_record(self):
        self.program.change(seen(printed="", ended=True, status=137), **CELL)
        journal = self.run_all([FIRST[0]])
        self.assertEqual(self.program.limits, {600})
        self.assertEqual(journal.discarded, 1)

    def test_a_run_that_stops_at_its_ceiling_stands(self):
        """An open judgment is unfinished work, and no cause to run again."""
        self.program.change(OPEN, times=4, **CELL)
        journal = self.run_all([FIRST[0]])
        self.assertEqual(journal.discarded, 0)
        run = journal.runs[SLOT]
        self.assertEqual(run["responses"][0]["kind"], "unfinished")
        self.assertEqual(run["harness"]["settled"], 0)

    # The second round.

    def test_ten_attempts_set_a_repeat_aside_for_one_second_round(self):
        self.program.change(NO_LINE, times=ATTEMPTS, **CELL)
        journal = self.run_all()
        self.assertEqual(ATTEMPTS, 10)
        self.assertEqual(journal.aside, [SLOT])
        self.assertEqual(journal.unmeasured, set())
        # The run of the second round is the last of the evaluation.
        last = self.program.calls[-1]
        self.assertEqual((last.source, last.arm, last.policy, last.ceiling),
                         (SLOT.source, SLOT.arm, SLOT.policy, SLOT.ceiling))
        self.assertEqual(journal.runs[SLOT]["harness"]["round"], 2)
        # The other repeats of the cell stand from the first round.
        self.assertEqual(len(self.made(**CELL)), ATTEMPTS + 4)

    def test_a_second_round_that_fails_is_the_last(self):
        self.program.change(NO_LINE, times=1000, **CELL)
        journal = self.run_all()
        self.assertEqual(len(self.made(**CELL)), 4 * 2 * ATTEMPTS)
        self.assertEqual(journal.unmeasured, {
            SLOT._replace(repeat=repeat) for repeat in range(4)})
        self.assertTrue(evaluate.finished(
            self.case, journal, evaluate.evaluation_sources(self.case), 4))

    # A rejected run.

    def test_a_rejected_run_is_never_discarded_or_replaced(self):
        """A wrong answer, an overrun, a conclusion of another reading and
        an answer without its evidence stand whatever else is seen."""
        for change in (FALSE, OVERRUN, FOREIGN, LOST):
            for beside in (seen(), FAULT, seen(faults=1),
                           seen(instructions=None)):
                if change is LOST and beside is FAULT:
                    continue
                with self.subTest(change=change, beside=beside):
                    self.setUp()
                    self.program.change(both(change, beside), **CELL)
                    journal = self.run_all([FIRST[0]])
                    self.assertEqual(list(journal.rejected), [SLOT])
                    self.assertTrue(journal.rejected[SLOT])
                    self.assertEqual(len(self.made(**CELL)), 4)
                    self.assertEqual(journal.discarded, 0)

    def test_a_rejected_run_stands_when_its_load_run_fails(self):
        self.program.change(FALSE, **CELL)
        self.program.change(seen(status=2), times=2, load=True,
                            source=FIRST[0], arm="column", policy="least")
        journal = self.run_all([FIRST[0]])
        # The first failed load run is of a right run at the other ceiling.
        self.assertEqual(journal.discarded, 2)
        self.assertIn(SLOT, journal.rejected)

    def test_a_rejected_run_stands_in_the_second_round(self):
        self.program.change(NO_LINE, times=ATTEMPTS, **CELL)
        self.program.change(FALSE, **CELL, times=100)
        journal = self.run_all()
        self.assertEqual(len(journal.rejected), 4)
        self.assertEqual(len(self.made(**CELL)), ATTEMPTS + 4)

    def test_the_reader_refuses_a_run_that_replaces_another(self):
        self.program.change(FALSE, **CELL)
        self.run_all([FIRST[0]])
        for text in self.path.read_text().splitlines():
            found = json.loads(text)
            if found.get("harness", {}).get("rejected"):
                rejected = found
        rejected["harness"]["number"] = 64
        for wrong in (rejected, {
                "schema": evaluate.EVENT_SCHEMA, "event": "discarded-run",
                "seen": [], "run": rejected}):
            with self.subTest(event=wrong.get("event")):
                other = self.directory / "other.jsonl"
                other.write_text(self.path.read_text()
                                 + json.dumps(wrong) + "\n")
                with self.assertRaises(evaluate.EvaluationError):
                    self.read(path=other)

    # A stop.

    def test_a_stop_and_a_continuation_lose_nothing(self):
        """The runs made stand, and the attempts made count."""
        self.program.change(NO_LINE, times=3, **CELL)
        self.program.change(stop, **CELL)
        self.program.change(NO_LINE, times=ATTEMPTS - 3, **CELL)
        with self.assertRaises(KeyboardInterrupt):
            self.run_all()
        # A stop of the host can cut the line that was being written.
        with open(self.path, "ab") as results:
            results.write(b'{"schema":"entailkit.ru')
        before = len(self.made())
        journal = self.run_all()
        self.assertEqual(len(self.events("fragment")), 1)
        self.assertEqual(journal.aside, [SLOT])
        self.assertEqual(self.made()[before], self.made()[before - 1])
        # Every run is made once, but for the discarded and the lost one.
        self.assertEqual(len(self.made()), 12 * 64 + ATTEMPTS + 1)
        self.assertEqual(len(journal.runs), 12 * 64)
        before = len(self.program.calls)
        self.run_all()
        self.assertEqual(len(self.program.calls), before)

    def test_a_stop_after_a_repeat_is_set_aside_repeats_nothing(self):
        self.program.change(NO_LINE, times=ATTEMPTS, **CELL)
        self.program.change(stop, **{**CELL, "arm": "encoded"})
        with self.assertRaises(KeyboardInterrupt):
            self.run_all()
        journal = self.run_all()
        self.assertEqual(len(self.events("set-aside")), 1)
        self.assertEqual(journal.unmeasured, set())
        self.program.change(NO_LINE, times=1000, **CELL)
        self.path.unlink()
        journal = self.run_all()
        self.assertEqual(len(journal.unmeasured), 4)
        self.assertEqual(self.run_all().lines, journal.lines)

    def test_a_stop_waits_until_the_run_at_hand_is_written(self):
        for name in evaluate.regimes.STOPS:
            with self.subTest(signal=name):
                self.setUp()
                self.addCleanup(signal.signal, name, signal.signal(
                    name, signal.default_int_handler))
                self.program.change(both(FALSE, signalled(name)), **CELL)
                with self.assertRaises(KeyboardInterrupt):
                    self.run_all([FIRST[0]])
                self.assertIn(SLOT, self.read().rejected)
                journal = self.run_all([FIRST[0]])
                self.assertEqual(len(journal.runs), 64)
                self.assertEqual(len(self.made()), 64)

    # What is refused.

    def test_an_evaluation_source_needs_the_published_build(self):
        with self.assertRaisesRegex(evaluate.EvaluationError, "published"):
            self.run_all(published=False)
        self.assertEqual(self.program.calls, [])

    def test_a_rehearsal_runs_no_evaluation_source(self):
        with self.assertRaisesRegex(evaluate.EvaluationError, "rehearsal"):
            self.run_all([TUNING, FIRST[0]], rehearsal=True)
        self.assertEqual(self.program.calls, [])

    def test_a_rehearsal_is_no_part_of_an_evaluation(self):
        journal = self.run_all([TUNING], published=False, rehearsal=True)
        self.assertEqual(len(journal.runs), 64)
        for text in self.path.read_text().splitlines():
            found = json.loads(text)
            self.assertTrue(found["rehearsal"])
            self.assertNotEqual(found["schema"], score.RUN_SCHEMA)
        with self.assertRaisesRegex(evaluate.EvaluationError, "rehearsal"):
            self.run_all()

    def test_every_digest_is_checked_before_the_first_run(self):
        last = evaluate.evaluation_sources(self.case)[-1]
        (self.directory / f"{last}.txt").write_text("other")
        with self.assertRaisesRegex(evaluate.EvaluationError, "digest"):
            self.run_all()
        self.assertEqual(self.program.calls, [])

    def test_a_compressed_file_is_read_and_not_continued(self):
        whole = self.run_all([FIRST[0]])
        packed = self.directory / "results.jsonl.xz"
        packed.write_bytes(lzma.compress(self.path.read_bytes()))
        self.assertEqual(self.read(path=packed).runs, whole.runs)
        with self.assertRaisesRegex(evaluate.EvaluationError, "compressed"):
            evaluate.Journal(packed, OPERATING, writable=True)


class Verdicts(Fixture):
    """The rules of `endpoints`."""

    def setUp(self):
        super().setUp()
        # A verdict reads the operating point alone.
        self.case["grid"] = [{"ceiling": OPERATING}]

    def give(self, amounts, stratum=STRATA[0], **fields):
        """Gives the runs of the two sources of a stratum this work."""
        for source, amount in zip(members(stratum), amounts):
            self.program.change(work(amount), times=100, source=source,
                                **fields)

    def reading(self):
        return evaluate.Reading(self.case, self.run_all(
            [source for name in STRATA[:2] for source in members(name)]))

    def judged(self, *changes, technique="shared-operators"):
        """The verdict of a technique under `least`. A change has an arm."""
        self.setUp()
        for arm, change in changes:
            for source in FIRST:
                self.program.change(change, times=100, source=source, arm=arm,
                                    policy="least")
        return self.reading().technique(STRATA[0], technique, "least")

    def test_each_verdict_of_the_tool_has_its_outcome(self):
        base, candidate = "partition", "column"
        for changes, text, outcome in (
                (((candidate, work(WORK // 2)),), "kept", "kept"),
                (((candidate, work(WORK)),), "dropped", "dropped"),
                (((candidate, work(2 * WORK)),), "dropped", "dropped"),
                # A bound equal to one less the margin decides nothing.
                (((candidate, work(WORK * 9 // 10)),), "not decided", None),
                (((candidate, FALSE),), "rejected", "dropped"),
                (((base, FALSE),), "void", None),
                (((base, FALSE), (candidate, FALSE)), "rejected", "dropped"),
                (((candidate, OPEN),), "unequal coverage: dropped",
                 "dropped"),
                (((base, OPEN),), "unequal coverage: kept", "kept"),
                (((base, OPEN), (candidate, OPEN)), "no coverage", None)):
            with self.subTest(text=text, changes=len(changes)):
                found = self.judged(*changes)
                self.assertTrue(found["verdict"].startswith(text), found)
                self.assertEqual(found["outcome"], outcome)

    def test_an_interval_about_the_bound_is_not_decided(self):
        """The ratio is 0.95 and its interval starts at 0.85."""
        self.give((WORK * 85 // 100, WORK * 105 // 100), arm="column",
                  policy="least")
        found = self.reading().technique(
            STRATA[0], "shared-operators", "least")
        self.assertGreater(found["work"]["point"], 0.9)
        self.assertTrue(found["verdict"].startswith("not decided"))

    def test_a_cell_not_measured_leaves_its_comparisons_alone_unread(self):
        self.program.change(NO_LINE, times=1000, **CELL)
        reading = self.reading()
        for technique, read in (("one-theory", True),
                                ("shared-operators", False),
                                ("two-predicates", False)):
            found = reading.technique(STRATA[0], technique, "least")
            self.assertEqual(found["work"] is not None, read)
            self.assertEqual(found["not_measured"], [] if read else FIRST[:1])
            self.assertEqual("unread" not in reading.effect(
                STRATA[0], technique), read)
        self.assertIsNotNone(reading.technique(
            STRATA[0], "shared-operators", "k3")["work"])
        self.assertIsNotNone(reading.technique(
            STRATA[1], "shared-operators", "least")["work"])
        self.assertIn("not measured", reading.bridge(
            STRATA[1], "column", "least")["unread"])
        self.assertIn("ratio", reading.bridge(STRATA[1], "column", "k3"))

    def test_a_rejection_without_a_count_gives_the_verdict_alone(self):
        for arm, text in (("column", "rejected"), ("partition", "void")):
            with self.subTest(arm=arm):
                self.setUp()
                self.program.change(
                    both(FALSE, seen(instructions=None)),
                    **{**CELL, "arm": arm})
                found = self.reading().technique(
                    STRATA[0], "shared-operators", "least")
                self.assertTrue(found["verdict"].startswith(text))
                self.assertIsNone(found["work"])

    def test_a_rejection_is_read_before_a_source_not_measured(self):
        self.program.change(FALSE, **CELL)
        self.program.change(NO_LINE, times=1000,
                            **{**CELL, "source": FIRST[1]})
        found = self.reading().technique(
            STRATA[0], "shared-operators", "least")
        self.assertTrue(found["verdict"].startswith("rejected"))
        self.assertEqual(found["not_measured"], [FIRST[1]])

    # The policy.

    def test_the_effect_of_the_policy_is_a_paired_difference(self):
        """The ratio is 1 under `least` and 0.8 under `k3`."""
        self.give((WORK * 8 // 10,) * 2, arm="column", policy="k3")
        reading = self.reading()
        found = reading.effect(STRATA[0], "shared-operators")
        self.assertAlmostEqual(found["difference"], -0.2)
        self.assertIn("smaller", found["verdict"])
        self.assertEqual(reading.effect(STRATA[0], "one-theory")["verdict"],
                         "unchanged")
        # The same ratio varies over the sources alike under both policies.
        works = {"a": [[100, 100], [50, 60]], "b": [[100, 200], [50, 110]]}
        self.assertEqual(set(evaluate.difference(works)), {Fraction(1, 5)})

    def test_the_interval_of_the_effect_is_that_of_the_tool(self):
        """With a plain ratio of 3/2 on every source, the difference is the
        ratio under the richer policy less a constant."""
        richer = {f"s{n}": (100 + 7 * n, 90 + n * n) for n in range(12)}
        found = evaluate.difference({
            source: [[40 + n, Fraction(3 * (40 + n), 2)], list(pair)]
            for n, (source, pair) in enumerate(richer.items())})
        self.assertLess(found[0], found[2])
        self.assertEqual(found, tuple(
            bound - Fraction(3, 2)
            for bound in score.interval(richer, ratio=True)))

    def test_the_rule_of_the_policy_reads_the_whole_interval(self):
        margin = Fraction(1, 10)
        for low, high, text in (
                (-3, -2, "changed"), (2, 3, "changed"),
                (Fraction(-9, 100), Fraction(9, 100), "unchanged"),
                (-margin, 0, "not decided"), (0, margin, "not decided"),
                (-2, -margin, "not decided"), (-1, 1, "not decided")):
            self.assertTrue(evaluate.policy_verdict(
                low, high, margin).startswith(text), (low, high))

    # What is published and not judged.

    def test_the_cost_of_the_richer_policy_has_the_answers_that_differ(self):
        self.give((WORK * 3 // 2,) * 2, arm="column", policy="k3")
        found = self.reading().richer(STRATA[0], "column")
        self.assertEqual(found["ratio"], 1.5)
        self.assertEqual((found["judgments"], found["answers_that_differ"],
                          found["sources_of_equal_answers"]), (2, 2, 0))
        self.assertIsNone(found["at_equal_answers"])
        self.assertNotIn("verdict", found)

    def test_the_richer_policy_is_read_apart_at_equal_answers(self):
        """Both sources answer alike under the two policies."""
        for source in members(STRATA[0]):
            self.program.change(line(0, status="supported"), times=100,
                                source=source, policy="k3")
            for judgment in self.case["judgments"]:
                if judgment["id"] == f"{source}.ask.1.k3":
                    judgment["answer"] = "supported"
        found = self.reading().richer(STRATA[0], "column")
        self.assertEqual(found["answers_that_differ"], 0)
        self.assertEqual(found["at_equal_answers"], {
            "sources": 2, "low": 1.0, "ratio": 1.0, "high": 1.0})

    def test_fewer_sources_than_the_minimum_give_a_ratio_alone(self):
        """One of the two sources answers alike, and the minimum is two."""
        equal = members(STRATA[0])[0]
        self.program.change(
            both(line(0, status="supported"), work(WORK * 3 // 2)),
            times=100, source=equal, policy="k3")
        for judgment in self.case["judgments"]:
            if judgment["id"] == f"{equal}.ask.1.k3":
                judgment["answer"] = "supported"
        found = self.reading().richer(STRATA[0], "column")
        self.assertEqual(found["at_equal_answers"],
                         {"sources": 1, "ratio": 1.5})
        self.assertIn("low", found)

    def test_a_bridge_is_read_against_its_twin_without_a_verdict(self):
        self.give((WORK * 5 // 4,) * 2, stratum=STRATA[1], arm="column")
        found = self.reading().bridge(STRATA[1], "column", "least")
        self.assertEqual((found["ratio"], found["sources"]), (1.25, 2))
        self.assertNotIn("verdict", found)

    def test_a_report_waits_for_every_source_and_names_everything(self):
        journal = self.run_all(FIRST)
        with self.assertRaisesRegex(evaluate.EvaluationError, "judged"):
            evaluate.report(self.case, journal)
        self.setUp()
        self.case["grid"] = [{"ceiling": ceiling} for ceiling in CEILINGS]
        self.program.change(OPEN, times=1, **{**CELL, "ceiling": 100})
        self.program.change(FALSE, **{**CELL, "ceiling": 100, "arm": "encoded"})
        self.program.change(NO_LINE, times=1000,
                            **{**CELL, "ceiling": 100, "arm": "partition"})
        # Ten draws show the shape of the report as ten thousand do.
        with mock.patch.object(score, "RESAMPLES", 40):
            found = evaluate.report(self.case, self.run_all())
        self.assertEqual(len(found["techniques"]), 36)
        self.assertEqual(len(found["policy_effects"]), 18)
        self.assertEqual(found["verdicts"], 54)
        self.assertEqual(len(found["bridges"]), 24)
        self.assertEqual(len(found["costs"]), 48)
        least = found["least_ceilings"][FIRST[0]]
        self.assertEqual(least["separate.least"], 100)
        self.assertEqual(least["column.least"], 200)
        self.assertEqual(least["partition.least"],
                         {"at_most": 200, "not_measured": [100]})
        # A rejection at another ceiling is published and judges nothing.
        self.assertEqual([(slot["arm"], slot["ceiling"])
                          for slot in found["rejections"]], [("encoded", 100)])
        self.assertEqual({slot["arm"] for slot in found["not_measured"]},
                         {"partition"})
        self.assertFalse([item for item in found["techniques"]
                          if item["work"] is None])
        cost = found["costs"][0]
        self.assertEqual((cost["evidence"], cost["checking"], cost["entries"],
                          cost["peak_bytes"]), (5, 15, 7, 8192))
        self.assertEqual(cost["not_counted"], ["admission", "output", "stop"])


class Command(Fixture):
    """What the commands refuse before a process is started."""

    def setUp(self):
        super().setUp()
        self.case["grid"] = [{"ceiling": OPERATING}]
        self.head = "commit"
        self.changed = ""
        self.facts = {"uname": "Linux 7.3.8-1 x86_64",
                      "cpu": "CHIP w/ Radeon", "memory": "64 kB",
                      "rustc": "rustc"}
        self.binary = self.directory / "program"
        self.binary.write_text("first", encoding="utf-8")
        for target, name, value in (
                (evaluate, "launch_counted", self.program),
                (evaluate, "host", lambda: dict(self.facts)),
                (evaluate.regimes.pilot, "output", lambda command: (
                    self.changed if "status" in command else self.head))):
            patched = mock.patch.object(target, name, value)
            patched.start()
            self.addCleanup(patched.stop)

    def command(self, name, *more, results=None):
        """Runs a command on the small record."""
        results = self.path if results is None else results
        return evaluate.execute(self.case, DIGEST, evaluate.arguments_of([
            name, "--program", str(self.binary),
            "--sources", str(self.directory), str(results), *more]))

    def refused(self, text, name, *more, **fields):
        """A command that ends with this message and starts no process."""
        before = len(self.program.calls)
        with self.assertRaisesRegex(evaluate.EvaluationError, text):
            self.command(name, *more, **fields)
        self.assertEqual(len(self.program.calls), before)

    def test_run_needs_the_published_build_without_a_change(self):
        self.refused("published", "run")
        self.assertFalse(self.path.exists())
        self.refused("not at other", "run", "--published", "--build", "other")
        self.changed = " M evaluate.py"
        self.refused("uncommitted", "run", "--published")
        self.assertFalse(
            (self.directory / evaluate.regimes.MARKER).exists())

    def test_nothing_is_run_while_the_record_has_an_open_field(self):
        self.case.update(open=["minimum_sources"], minimum_sources=None)
        self.refused("open: minimum_sources", "run", "--published")
        self.refused("open: minimum_sources", "rehearse", TUNING,
                     "--repeats", "1")
        self.assertFalse(self.path.exists())

    def test_run_refuses_a_host_that_the_record_does_not_name(self):
        for name, value in (("cpu", "Other"), ("memory", "65 kB"),
                            ("uname", "Linux 7.3.9-1 x86_64")):
            with self.subTest(name=name), mock.patch.dict(
                    self.facts, {name: value}):
                self.refused("the record", "run", "--published")

    def test_a_file_is_continued_with_its_build_and_program_alone(self):
        self.program.change(stop, arm="column")
        with self.assertRaises(KeyboardInterrupt):
            self.command("run", "--published")
        self.head = "later"
        self.refused("another build", "run", "--published")
        self.head = "commit"
        self.binary.write_text("second", encoding="utf-8")
        self.refused("another program", "run", "--published")
        self.binary.write_text("first", encoding="utf-8")
        self.command("run", "--published")
        self.assertEqual(len(self.read().runs), 12 * 32)

    def test_the_sources_begin_one_results_file(self):
        """The marker beside the sources names it."""
        self.program.change(stop, arm="column")
        with self.assertRaises(KeyboardInterrupt):
            self.command("run", "--published")
        other = self.directory / "other.jsonl"
        self.refused("admits one", "run", "--published", results=other)
        self.assertFalse(other.exists())
        other.write_bytes(self.path.read_bytes())
        self.refused("admits one", "run", "--published", results=other)
        self.path.unlink()
        self.refused("admits one", "run", "--published")

    def test_a_rehearsal_leaves_no_marker_and_supports_no_report(self):
        self.refused("rehearsal", "rehearse", TUNING, FIRST[0],
                     "--repeats", "1")
        self.command("rehearse", TUNING, "--repeats", "1")
        self.assertFalse(
            (self.directory / evaluate.regimes.MARKER).exists())
        self.refused("rehearsal", "run", "--published")
        stated = self.directory / "record.json"
        stated.write_text(json.dumps(self.case), encoding="utf-8")
        for name in evaluate.regimes.STOPS:
            self.addCleanup(signal.signal, name, signal.getsignal(name))
        with (mock.patch.object(evaluate, "RECORD", stated),
              contextlib.redirect_stderr(io.StringIO()) as error):
            self.assertEqual(evaluate.main(["report", str(self.path)]), 1)
        self.assertIn("no report", error.getvalue())

    def test_a_file_is_read_with_the_record_that_began_it_alone(self):
        """The text of the record binds, with the same id and version."""
        for name in evaluate.regimes.STOPS:
            self.addCleanup(signal.signal, name, signal.getsignal(name))
        stated = self.directory / "record.json"
        stated.write_text(json.dumps(self.case), encoding="utf-8")
        shared = ["--program", str(self.binary),
                  "--sources", str(self.directory), str(self.path)]

        def main(*arguments):
            with (mock.patch.object(evaluate, "RECORD", stated),
                  mock.patch.object(score, "RESAMPLES", 40),
                  contextlib.redirect_stdout(io.StringIO()),
                  contextlib.redirect_stderr(io.StringIO()) as error):
                return evaluate.main(list(arguments)), error.getvalue()
        self.assertEqual(main("run", "--published", *shared), (0, ""))
        for name in ("validate", "report"):
            self.assertEqual(main(name, str(self.path)), (0, ""))
        self.case["endpoints"]["note"] = "changed"
        stated.write_text(json.dumps(self.case), encoding="utf-8")
        for name in ("validate", "report"):
            status, error = main(name, str(self.path))
            self.assertEqual(status, 1)
            self.assertIn("another text", error)


if __name__ == "__main__":
    unittest.main()
