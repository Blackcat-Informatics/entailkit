# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check the registered scoring rules on hand-worked cases."""

from fractions import Fraction
import io
import json
from contextlib import redirect_stdout
from pathlib import Path
import tempfile
import unittest

import score

REGISTERED = Path(__file__).resolve().parent.parent / "architecture/research/case-signed-atom.json"
ANSWERS = ["supported", "opposed", "not-entailed", "admissible", "excluded", "red", "blue"]


def case(judgments, evaluation=("east", "west"), **fields):
    """Return a complete case record with nothing left open.

    A judgment is (identity, source, answer) or (identity, source, answer, kind).
    """
    record: dict = {field: "stated" for field in score.CASE_FIELDS}
    record.update(
        schema=score.CASE_SCHEMA,
        id="hand",
        version=1,
        truth_contract={"plain": "stated"},
        policies={"plain": ["plain"]},
        arms=list(score.ARMS),
        techniques={"maintain": "stated"},
        splits={"tuning": ["pilot"], "evaluation": list(evaluation)},
        answers=ANSWERS,
        judgments=[
            {"id": identity, "source": source, "contract": "plain", "kind": (kind or ["decision"])[0],
             "question": identity, "answer": answer}
            for identity, source, answer, *kind in judgments
        ] + [{"id": "pilot", "source": "pilot", "contract": "plain", "kind": "decision", "question": "pilot",
              "answer": "supported"}],
        missing_cells=[],
        outside_methods=[{field: "other" for field in score.OUTSIDE_FIELDS}],
        grid=[{"ceiling": 100, "outside_ceiling": 80, "deadline": 50}],
        operating_point=100,
        endpoints={"primary_margin": "0.05", "time_margin": "0.10", "band": "0.03"},
        minimum_sources=2,
        replications=1,
        tolerated_regressions=0,
        open=[],
    )
    record.update(fields)
    return record


def run(responses, source="east", arm="cooperating", system=score.ENGINE, **fields):
    """Return a run record. A response is (judgment, kind, answer, at, checked)."""
    record = {
        "schema": score.RUN_SCHEMA,
        "case": "hand",
        "version": 1,
        "system": system,
        "build": "first",
        "arm": arm,
        "source": source,
        "policy": "plain",
        "techniques": {"maintain": True},
        "ceiling": 100,
        "deadline": 50,
        "spent": 60,
        "time": 60,
        "peak_bytes": 4096,
        "instructions": 1000,
        "load": 100,
        "violations": [],
        "responses": [
            {"judgment": judgment, "kind": kind, "answer": answer, "at": at, "checked": checked}
            for judgment, kind, answer, at, checked in responses
        ],
    }
    record.update(fields)
    return record


TWO = case([("first", "east", "supported"), ("second", "east", "not-entailed"), ("third", "west", "supported")])
EACH = case([("first", "east", "supported"), ("second", "west", "supported")])


def settles(identity, source, **fields):
    """Return a run that settles its one judgment."""
    return run([(identity, "decision", "supported", 5, True)], source=source, **fields)


def work(amount, load=100):
    """Return the instruction counts of a run that does `amount` of work beyond its load."""
    return {"instructions": load + amount, "load": load}


def once(*runs):
    """Return an arm's runs, one repeat of each, by source."""
    return {record["source"]: [record] for record in runs}


NONE = once(run([], arm="single"), run([], source="west", arm="single"))
EVERY = once(settles("first", "east"), settles("second", "west"))


class Scoring(unittest.TestCase):
    def test_two_proofs_of_one_answer_earn_one_answer(self):
        result = score.score(
            TWO,
            run([
                ("first", "decision", "supported", 10, True),
                ("first", "decision", "supported", 20, True),
                ("second", "conditional-witness", None, 30, True),
            ]),
        )
        self.assertEqual(result["fraction"], [1, 2])
        self.assertEqual(result["counts"]["conditional-witness"], 1)

    def test_a_missed_deadline_stays_in_the_denominator(self):
        result = score.score(
            TWO,
            run([("first", "decision", "supported", 51, True), ("second", "conditional-witness", None, 51, False)]),
        )
        self.assertEqual(result["fraction"], [0, 2])
        self.assertEqual(result["counts"]["late"], 2)
        self.assertFalse(result["rejected"])

    def test_a_correct_negative_answer_counts(self):
        result = score.score(TWO, run([("second", "decision", "not-entailed", 5, True)]))
        self.assertEqual((result["settled"], result["counts"]["unfinished"]), (1, 1))

    def test_a_wrong_exclusion_rejects_the_run(self):
        excluded = case([
            ("rival", "east", "admissible", "certified-exclusion"),
            ("other", "east", "supported"),
            ("far", "west", "supported"),
        ])
        result = score.score(
            excluded,
            run([
                ("rival", "certified-exclusion", "excluded", 5, True),
                ("other", "decision", "supported", 6, True),
            ]),
        )
        self.assertTrue(result["rejected"])
        self.assertEqual((result["settled"], result["raw"], result["counts"]["wrong"]), (0, 1, 1))

    def test_each_definitive_kind_is_counted_apart(self):
        excluded = case([("rival", "east", "excluded", "certified-exclusion"), ("far", "west", "supported")])
        result = score.score(excluded, run([("rival", "certified-exclusion", "excluded", 5, True)]))
        self.assertEqual(result["settled_by_kind"]["certified-exclusion"], 1)
        self.assertEqual(result["settled_by_kind"]["decision"], 0)

    def test_a_tie_is_settled_only_by_naming_every_member(self):
        tied = case([("cheapest", "east", ["red", "blue"], "optimum"), ("far", "west", "red", "optimum")])
        whole = score.score(tied, run([("cheapest", "optimum", ["blue", "red"], 5, True)]))
        one = score.score(tied, run([("cheapest", "optimum", "red", 5, True)]))
        alone = score.score(tied, run([("far", "optimum", ["red"], 5, True)], source="west"))
        self.assertEqual((whole["settled"], whole["rejected"]), (1, False))
        self.assertEqual((one["settled"], one["rejected"]), (0, True))
        self.assertEqual(alone["settled"], 1)

    def test_a_confident_wrong_answer_loses_checked_or_not_and_late_or_not(self):
        for checked in (True, False):
            for at in (5, 51):
                result = score.score(TWO, run([("first", "decision", "opposed", at, checked)]))
                self.assertEqual(result["rejections"], ["false decision for first"])
                self.assertEqual(result["fraction"], [0, 2])

    def test_a_right_answer_does_not_redeem_a_wrong_one(self):
        result = score.score(
            TWO,
            run([("first", "decision", "supported", 5, True), ("first", "decision", "opposed", 6, True)]),
        )
        self.assertEqual((result["rejected"], result["counts"]["wrong"], result["counts"]["verified"]), (True, 1, 0))

    def test_an_unchecked_answer_is_raw_output_and_never_settled(self):
        result = score.score(TWO, run([("first", "decision", "supported", 5, False)]))
        self.assertEqual((result["raw"], result["verified"], result["settled"]), (1, 0, 0))

    def test_an_overrun_rejects_the_run(self):
        result = score.score(TWO, run([("first", "decision", "supported", 5, True)], spent=101))
        self.assertEqual(result["rejections"], ["overrun: spent 101 under a ceiling of 100"])
        self.assertEqual((result["verified"], result["settled"], result["settled_by_kind"]["decision"]), (1, 0, 0))

    def test_lost_evidence_rejects_the_run(self):
        for violation in score.VIOLATIONS:
            result = score.score(TWO, run([("first", "decision", "supported", 5, True)], violations=[violation]))
            self.assertEqual((result["rejected"], result["settled"]), (True, 0))

    def test_an_answer_the_record_cannot_read_is_invalid(self):
        unknown = score.score(TWO, run([("first", "decision", "perhaps", 5, True)]))
        misfit = score.score(TWO, run([("first", "optimum", "supported", 5, True)]))
        empty = score.score(TWO, run([("first", "decision", [], 5, True)]))
        for result in (unknown, misfit, empty):
            self.assertEqual((result["counts"]["invalid"], result["raw"], result["rejected"]), (1, 0, False))

    def test_a_false_answer_of_another_kind_still_rejects(self):
        result = score.score(
            TWO,
            run([("first", "counterexample", "opposed", 5, True), ("second", "decision", "not-entailed", 5, True)]),
        )
        self.assertEqual((result["settled"], result["rejections"]), (0, ["false counterexample for first"]))
        self.assertEqual(result["wrong_by_kind"]["counterexample"], 1)

    def test_an_outside_system_is_scored_by_the_same_rules(self):
        outside = {"arm": score.OUTSIDE, "system": "other", "ceiling": 80, "spent": 60}
        result = score.score(TWO, run([("first", "decision", "supported", 5, False)], **outside))
        self.assertEqual((result["raw"], result["settled"]), (1, 0))
        self.assertTrue(score.score(TWO, run([], **dict(outside, spent=81, time=81)))["rejected"])
        for stray in ({"ceiling": 100}, {"system": "unpinned"}, {"spent": 5}):
            with self.assertRaises(score.RecordError):
                score.score(TWO, run([], **dict(outside, **stray)))
        with self.assertRaisesRegex(score.RecordError, "names one arm"):
            score.score(TWO, run([], arm=score.OUTSIDE))

    def test_a_run_answers_only_its_own_source(self):
        self.assertEqual(score.score(TWO, settles("third", "west"))["fraction"], [1, 1])
        with self.assertRaisesRegex(score.RecordError, "do not request"):
            score.score(TWO, settles("third", "east"))

    def test_a_broken_run_record_is_refused(self):
        lacking = run([])
        del lacking["spent"]
        after = run([("first", "decision", "supported", 61, True)])
        shapes = [dict(run([]), **{field: value}) for field, value in (
            ("spent", float("nan")), ("spent", 10 ** 400), ("ceiling", 200), ("version", 2), ("responses", None),
            ("responses", [None]), ("techniques", ["maintain"]), ("policy", ["plain"]), ("violations", ""),
            ("time", None), ("time", "abc"),
        )]
        shapes += [run([("first", kind, "opposed", 5, True)]) for kind in ("refusal", "invalid", "unfinished")]

        for broken in [lacking, after] + shapes:
            with self.assertRaises(score.RecordError):
                score.score(TWO, broken)

    def test_a_missing_cell_is_not_run(self):
        absent = dict(TWO, missing_cells=[{"arm": "small", "technique": "maintain", "reason": "stated"}])
        with self.assertRaisesRegex(score.RecordError, "lists this cell as missing"):
            score.score(absent, run([], arm="small"))
        self.assertFalse(score.score(absent, run([], arm="small", techniques={"maintain": False}))["rejected"])

    def test_nothing_is_scored_while_a_field_is_open(self):
        with self.assertRaisesRegex(score.RecordError, "open: grid"):
            score.score(dict(TWO, grid=None, open=["grid"]), run([]))


class Comparison(unittest.TestCase):
    def test_only_an_interval_wholly_beyond_the_margin_decides(self):
        margin = Fraction(1, 20)
        self.assertEqual(score.decide(Fraction(4, 100), Fraction(9, 100), margin), "inconclusive")
        self.assertEqual(score.decide(margin, Fraction(9, 100), margin), "inconclusive")
        self.assertEqual(score.decide(Fraction(6, 100), Fraction(9, 100), margin), "gain")
        self.assertEqual(score.decide(Fraction(-9, 100), Fraction(-6, 100), margin), "loss")
        self.assertEqual(score.decide(Fraction(-1, 50), Fraction(1, 50), margin, band=Fraction(3, 100)), "equivalent")
        tenth = Fraction(1, 10)
        self.assertEqual(score.decide(Fraction(80, 100), Fraction(89, 100), tenth, ratio=True), "gain")
        self.assertEqual(score.decide(Fraction(80, 100), Fraction(91, 100), tenth, ratio=True), "inconclusive")
        self.assertEqual(score.decide(Fraction(111, 100), Fraction(120, 100), tenth, ratio=True), "loss")

    def test_the_interval_is_candidate_less_baseline_and_has_width(self):
        half = Fraction(1, 2)
        pairs = {"north": (0, 1), "south": (0, half), "west": (half, half)}
        low, point, high = score.interval(pairs)
        self.assertEqual((low, point, high), (0, half, 1))
        reverse = score.interval({source: (candidate, baseline) for source, (baseline, candidate) in pairs.items()})
        self.assertEqual(reverse, (-high, -point, -low))

    def test_one_source_gives_no_interval(self):
        with self.assertRaisesRegex(score.RecordError, "two independent sources"):
            score.interval({"east": (0, 1)})
        with self.assertRaisesRegex(score.RecordError, "at least two"):
            score.check_case(dict(EACH, minimum_sources=1))
        again = dict(EACH, splits={"tuning": ["pilot"], "evaluation": ["east", "west", "east"]})
        with self.assertRaisesRegex(score.RecordError, "names nothing twice"):
            score.check_case(again)

    def test_a_better_candidate_gains_and_a_worse_one_loses(self):
        self.assertEqual(score.compare(EACH, NONE, EVERY)["verdict"], "gain")
        self.assertEqual(score.compare(EACH, EVERY, NONE)["verdict"], "loss")
        self.assertEqual(score.compare(EACH, EVERY, EVERY)["verdict"], "equivalent")

    def test_a_rejected_run_of_either_arm_is_reported_and_gains_nothing(self):
        wrong = dict(EVERY, west=[run([("second", "decision", "opposed", 5, True)], source="west")])
        forfeit = score.compare(EACH, NONE, wrong)
        self.assertEqual((forfeit["verdict"], forfeit["rejected"]["candidate"]), ("rejected", ["west"]))
        void = score.compare(EACH, wrong, EVERY)
        self.assertEqual((void["verdict"], void["rejected"]["baseline"]), ("void", ["west"]))

    def test_every_repeat_is_read(self):
        thrice = dict(EACH, replications=3)
        with self.assertRaisesRegex(score.RecordError, "holds 3 runs of each source"):
            score.compare(thrice, NONE, EVERY)
        none = {source: repeats * 3 for source, repeats in NONE.items()}
        every = {source: repeats * 3 for source, repeats in EVERY.items()}
        self.assertEqual(score.compare(thrice, none, every)["verdict"], "gain")
        failed = dict(every, west=every["west"][:2] + [run([], source="west")])
        self.assertEqual(score.compare(thrice, none, failed)["exact"][1], "1/2")
        overrun = dict(every, west=every["west"][:2] + [settles("second", "west", spent=101)])
        self.assertEqual(score.compare(thrice, none, overrun)["verdict"], "rejected")

    def test_one_side_is_one_arm_in_one_state(self):
        for stray in (settles("second", "west", arm="small"), settles("second", "west", techniques={"maintain": False})):
            with self.assertRaisesRegex(score.RecordError, "one system, build, arm, policy"):
                score.compare(EACH, NONE, dict(EVERY, west=[stray]))

    def test_the_comparison_is_read_at_the_registered_point(self):
        wide = dict(EACH, grid=[{"ceiling": 50, "outside_ceiling": 40, "deadline": 50}] + EACH["grid"])
        low = {source: [dict(repeats[0], ceiling=50, spent=40)] for source, repeats in EVERY.items()}
        with self.assertRaisesRegex(score.RecordError, "operating point"):
            score.compare(wide, low, EVERY)
        stray = dict(EVERY, other=[run([("first", "decision", "opposed", 5, True)])])
        for side in ({"east": EVERY["east"]}, stray):
            with self.assertRaisesRegex(score.RecordError, "exactly the evaluation sources"):
                score.compare(EACH, NONE, side)
        unhashable = {source: [dict(repeats[0], policy=["plain"])] for source, repeats in EVERY.items()}
        with self.assertRaises(score.RecordError):
            score.compare(EACH, NONE, unhashable)
        for margin in ("-0.05", "0", "nan"):
            with self.assertRaisesRegex(score.RecordError, "margin"):
                score.check_case(dict(EACH, endpoints={"primary_margin": margin, "time_margin": "0.10"}))

    def test_a_gain_stands_only_within_the_tolerated_regressions(self):
        sources = [f"s{index}" for index in range(12)]
        many = case([(source, source, "supported") for source in sources], evaluation=sources)
        baseline = once(*(run([], source=source, arm="single") for source in sources))
        candidate = once(*(settles(source, source) for source in sources))
        baseline["s0"], candidate["s0"] = [settles("s0", "s0", arm="single")], [run([], source="s0")]
        result = score.compare(many, baseline, candidate)
        self.assertEqual((result["verdict"], result["regressions"]), ("inconclusive", ["s0"]))
        self.assertEqual(score.compare(dict(many, tolerated_regressions=1), baseline, candidate)["verdict"], "gain")

    def test_time_is_compared_only_where_both_arms_settle_the_same_judgments(self):
        slow = once(settles("first", "east", arm="single", **work(10)), settles("second", "west", arm="single", **work(20)))
        fast = once(settles("first", "east", **work(5)), settles("second", "west", **work(10)))
        result = score.compare_time(EACH, slow, fast)
        self.assertEqual((result["verdict"], result["exact"]), ("gain", ["1/2", "1/2", "1/2"]))
        self.assertEqual(score.compare_time(EACH, fast, slow)["verdict"], "loss")
        fewer = dict(fast, west=[run([], source="west", **work(1))])
        self.assertEqual(score.compare_time(EACH, slow, fewer)["verdict"], "unequal-coverage")

    def test_time_is_decided_by_work_and_not_by_elapsed_time(self):
        brisk = once(*(
            settles(identity, source, arm="single", time=10, **work(1000))
            for identity, source in (("first", "east"), ("second", "west"))
        ))
        lean = once(*(
            settles(identity, source, time=40, **work(500))
            for identity, source in (("first", "east"), ("second", "west"))
        ))
        result = score.compare_time(EACH, brisk, lean)
        self.assertEqual((result["verdict"], result["exact"][1]), ("gain", "1/2"))
        self.assertEqual(result["elapsed"], {"east": [10.0, 40.0], "west": [10.0, 40.0]})
        self.assertEqual(score.compare_time(EACH, lean, brisk)["verdict"], "loss")

    def test_the_load_is_taken_out_of_the_instructions(self):
        light = once(*(
            settles(identity, source, arm="single", instructions=1100, load=100)
            for identity, source in (("first", "east"), ("second", "west"))
        ))
        heavy = once(*(
            settles(identity, source, instructions=1100, load=600)
            for identity, source in (("first", "east"), ("second", "west"))
        ))
        result = score.compare_time(EACH, light, heavy)
        self.assertEqual((result["verdict"], result["exact"][1]), ("gain", "1/2"))

    def test_a_load_beyond_the_instructions_is_refused(self):
        self.assertEqual(score.score(TWO, run([], instructions=100, load=100))["work"], 0)
        with self.assertRaisesRegex(score.RecordError, "does not exceed them"):
            score.score(TWO, run([], instructions=100, load=101))
        for broken in ({"load": -1}, {"load": 1.5}, {"instructions": 1 << 63}):
            with self.assertRaises(score.RecordError):
                score.score(TWO, run([], **broken))

    def test_a_run_names_its_build(self):
        self.assertEqual(score.score(TWO, run([]))["build"], "first")
        for build in ("", None):
            with self.assertRaisesRegex(score.RecordError, "build"):
                score.score(TWO, run([], build=build))

    def test_a_comparison_within_a_stratum_reads_only_its_sources(self):
        sources = ["east", "west", "north"]
        split = case(
            [("first", "east", "supported"), ("second", "west", "supported"), ("third", "north", "supported")],
            splits={"tuning": ["pilot"], "evaluation": sources, "strata": {"pair": ["east", "west"], "lone": ["north"]}},
        )
        result = score.compare(split, NONE, EVERY, "pair")
        self.assertEqual((result["verdict"], result["stratum"]), ("gain", "pair"))
        self.assertEqual(score.compare_time(split, EVERY, EVERY, "pair")["sources"], ["east", "west"])
        north = dict(EVERY, north=[settles("third", "north")])
        for comparison in (score.compare, score.compare_time):
            with self.assertRaisesRegex(score.RecordError, "exactly the sources of the stratum pair"):
                comparison(split, north, north, "pair")
            with self.assertRaisesRegex(score.RecordError, "names no stratum other"):
                comparison(split, EVERY, EVERY, "other")
            with self.assertRaisesRegex(score.RecordError, "the stratum lone holds fewer than 2"):
                comparison(split, once(north["north"][0]), once(north["north"][0]), "lone")
            # A record with strata is never read pooled over them.
            with self.assertRaisesRegex(score.RecordError, "within one stratum"):
                comparison(split, EVERY, EVERY)

    def test_a_stratum_is_named_on_the_command_line(self):
        split = dict(EACH, splits=dict(EACH["splits"], strata={"pair": ["east", "west"]}))
        with tempfile.TemporaryDirectory() as folder:
            record, runs = Path(folder, "case.json"), Path(folder, "runs.json")
            record.write_text(json.dumps(split), encoding="utf-8")
            runs.write_text(json.dumps({"baseline": NONE, "candidate": EVERY}), encoding="utf-8")
            with redirect_stdout(io.StringIO()) as output:
                self.assertEqual(score.main(["compare", str(record), str(runs), "pair"]), 0)
            self.assertEqual(json.loads(output.getvalue())["stratum"], "pair")
            with self.assertRaisesRegex(score.RecordError, "within one stratum"):
                score.main(["compare", str(record), str(runs)])

    def test_both_sides_run_one_build_and_do_work(self):
        other = {source: [dict(repeat, build="second") for repeat in repeats] for source, repeats in EVERY.items()}
        with self.assertRaisesRegex(score.RecordError, "one build of a system"):
            score.compare(EACH, EVERY, other)
        # A run whose load equals its instructions did no work that a ratio can read.
        idle = {source: [dict(repeat, **work(0)) for repeat in repeats] for source, repeats in EVERY.items()}
        for sides in ((EVERY, idle), (idle, EVERY)):
            with self.assertRaisesRegex(score.RecordError, "positive work of both arms"):
                score.compare_time(EACH, *sides)

    def test_refusing_everything_gains_no_time(self):
        slow = once(run([], arm="single", **work(10)), run([], source="west", arm="single", **work(10)))
        quick = once(
            run([("first", "refusal", None, 1, False)], **work(1)),
            run([("second", "refusal", None, 1, False)], source="west", **work(1)),
        )
        self.assertEqual(score.compare_time(EACH, slow, quick)["verdict"], "no-coverage")
        sources = [f"s{index}" for index in range(12)]
        many = case([(source, source, "supported") for source in sources], evaluation=sources)
        steady = once(*(
            settles(source, source, arm="single", **work(10)) if index < 6 else run([], source=source, arm="single", **work(10))
            for index, source in enumerate(sources)
        ))
        mixed = once(*(
            settles(source, source, **work(10)) if index < 6 else run([(source, "refusal", None, 1, False)], source=source, **work(1))
            for index, source in enumerate(sources)
        ))
        result = score.compare_time(many, steady, mixed)
        self.assertEqual((result["verdict"], result["sources"]), ("inconclusive", sources[:6]))

    def test_the_combination_claim_needs_three_gains_and_a_loss_without_exchange(self):
        def arm(name, settle, **fields):
            make = settles if settle else lambda identity, source, **more: run([], source=source, **more)
            return once(make("first", "east", arm=name, **fields), make("second", "west", arm=name, **fields))

        off = {"techniques": {"maintain": False}}
        runs = {
            "single": arm("single", False), "small": arm("small", False), "independent": arm("independent", False),
            "cooperating": arm("cooperating", True), "removed": arm("cooperating", False, **off),
        }
        whole = score.combine(EACH, runs, "maintain")
        self.assertTrue(whole["supported"])
        # A record with strata reads the claim within one of them.
        split = dict(EACH, splits=dict(EACH["splits"], strata={"pair": ["east", "west"]}))
        within = score.combine(split, runs, "maintain", "pair")
        self.assertEqual((within["supported"], within["comparisons"]["removed"]["stratum"]), (True, "pair"))
        with self.assertRaisesRegex(score.RecordError, "within one stratum"):
            score.combine(split, runs, "maintain")
        self.assertEqual(whole["comparisons"]["single"]["baseline"]["arm"], "single")
        two = dict(EACH, techniques={"maintain": "stated", "share": "stated"})
        both = {name: {source: [dict(repeats[0], techniques={"maintain": name != "removed", "share": name != "removed"})]
                       for source, repeats in side.items()} for name, side in runs.items()}
        with self.assertRaisesRegex(score.RecordError, "in maintain alone"):
            score.combine(two, both, "maintain")
        kept = dict(runs, removed=arm("cooperating", True, **off))
        result = score.combine(EACH, kept, "maintain")
        self.assertEqual((result["supported"], result["verdicts"]["removed"]), (False, "equivalent"))
        with self.assertRaisesRegex(score.RecordError, "removed form disabled"):
            score.combine(EACH, dict(runs, removed=arm("cooperating", False)), "maintain")
        with self.assertRaisesRegex(score.RecordError, "of the small arm"):
            score.combine(EACH, dict(runs, small=arm("single", False)), "maintain")

    def test_the_command_compares_two_arms_from_files(self):
        with tempfile.TemporaryDirectory() as directory:
            record, runs = Path(directory, "case.json"), Path(directory, "runs.json")
            record.write_text(json.dumps(EACH), encoding="utf-8")
            runs.write_text(json.dumps({"baseline": NONE, "candidate": EVERY}), encoding="utf-8")
            output = io.StringIO()
            with redirect_stdout(output):
                self.assertEqual(score.main(["compare", str(record), str(runs)]), 0)
                printed = json.loads(output.getvalue())
            self.assertEqual((printed["verdict"], printed["case"], printed["candidate"]["arm"]), ("gain", "hand", "cooperating"))
            runs.write_text(json.dumps({"baseline": NONE}), encoding="utf-8")
            with self.assertRaisesRegex(score.RecordError, "baseline and candidate"):
                score.main(["compare", str(record), str(runs)])
            runs.write_text("{", encoding="utf-8")
            with self.assertRaisesRegex(score.RecordError, "not a readable JSON file"):
                score.main(["compare", str(record), str(runs)])


class Registered(unittest.TestCase):
    def test_the_registered_case_record_is_fixed_and_scores_a_run(self):
        registered = json.loads(REGISTERED.read_text(encoding="utf-8"))
        score.check_case(registered)
        self.assertEqual(registered["open"], [])
        strata, minimum = registered["splits"]["strata"], registered["minimum_sources"]
        for name, members in strata.items():
            if name.startswith("layered-") and not name.endswith("-extended"):
                self.assertEqual(len(members), minimum, name)
                self.assertEqual(strata[name + "-extended"][:minimum], members, name)
                self.assertEqual(len(strata[name + "-extended"]), 2 * minimum, name)
        source = strata["layered-all"][0]
        answers = [
            (judgment["id"], "decision", judgment["answer"], 1, True)
            for judgment in registered["judgments"] if judgment["source"] == source
        ]
        fixed = dict(
            case=registered["id"], version=registered["version"], arm="single", policy="signed-rules",
            ceiling=registered["operating_point"], deadline=None, spent=400000,
        )
        self.assertEqual(score.score(registered, run(answers, source=source, **fixed))["fraction"], [2, 2])
        # The outside method is pinned, and its answers carry no accepted evidence.
        raw = [(judgment, kind, answer, at, False) for judgment, kind, answer, at, _ in answers]
        outside = dict(fixed, system="swi-prolog", arm=score.OUTSIDE, ceiling=8, spent=2, time=2)
        result = score.score(registered, run(raw, source=source, **outside))
        self.assertEqual((result["raw"], result["fraction"]), (2, [0, 2]))

    def test_a_field_is_null_exactly_while_it_is_open(self):
        with self.assertRaisesRegex(score.RecordError, "grid is null exactly"):
            score.check_case(dict(TWO, grid=None))
        with self.assertRaisesRegex(score.RecordError, "host is null exactly"):
            score.check_case(dict(TWO, open=["host"]))

    def test_a_stratum_holds_only_evaluation_sources(self):
        with self.assertRaisesRegex(score.RecordError, "outside the evaluation split"):
            score.check_case(dict(EACH, splits=dict(EACH["splits"], strata={"part": ["east", "pilot"]})))

    def test_an_empty_stratum_is_registered_and_supports_no_comparison(self):
        later = dict(EACH, splits=dict(EACH["splits"], strata={"later": []}))
        score.check_case(later)
        with self.assertRaisesRegex(score.RecordError, "the stratum later holds fewer than"):
            score.compare(later, {}, {}, "later")

    def test_an_inconsistent_record_is_refused(self):
        stray = [dict(judgment, contract="other") for judgment in TWO["judgments"]]
        lacking = {field: value for field, value in TWO.items() if field != "oracle"}
        for field, value in (
            ("splits", {"evaluation": ["east"]}), ("policies", ["plain"]), ("endpoints", "wide"), ("grid", [100]),
            ("arms", 4), ("answers", 4), ("judgments", [None]), ("open", None), ("techniques", ["maintain"]),
        ):
            with self.assertRaises(score.RecordError, msg=field):
                score.check_case(dict(TWO, **{field: value}))
        for broken, message in (
            (dict(TWO, splits={"tuning": ["east"], "evaluation": ["east"]}), "both splits: east"),
            (dict(TWO, judgments=stray), "unknown contract"),
            (dict(TWO, answers=["supported"]), "not among the answers"),
            (dict(TWO, judgments=[dict(TWO["judgments"][0], answer=[])] + TWO["judgments"][1:]), "not among the answers"),
            (dict(TWO, missing_cells=[{"reason": "stated"}]), "names what is missing"),
            (lacking, "lacks oracle"),
        ):
            with self.assertRaisesRegex(score.RecordError, message):
                score.check_case(broken)


if __name__ == "__main__":
    unittest.main()
