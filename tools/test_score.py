# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check the registered scoring rules on hand-worked cases."""

import json
from pathlib import Path
import unittest

import score

REGISTERED = Path(__file__).resolve().parent.parent / "architecture/research/case-signed-atom.json"


def case(judgments, evaluation=("east", "west")):
    """Return a complete case record with nothing left open."""
    record: dict = {field: None for field in score.CASE_FIELDS}
    record.update(
        schema=score.CASE_SCHEMA,
        id="hand",
        arms=list(score.ARMS),
        splits={"tuning": ["pilot"], "evaluation": list(evaluation)},
        judgments=[
            {"id": identity, "source": source, "question": identity, "answer": answer}
            for identity, source, answer in judgments
        ],
        open=[],
    )
    return record


def run(responses, arm="cooperating", ceiling=100, spent=100):
    """Return a run record. A response is (judgment, kind, answer, at, checked)."""
    return {
        "schema": score.RUN_SCHEMA,
        "case": "hand",
        "arm": arm,
        "ceiling": ceiling,
        "spent": spent,
        "responses": [
            {"judgment": judgment, "kind": kind, "answer": answer, "at": at, "checked": checked}
            for judgment, kind, answer, at, checked in responses
        ],
    }


TWO = case([("first", "east", "supported"), ("second", "east", "not-entailed")])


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
        self.assertEqual((result["settled"], result["requested"]), (1, 2))
        self.assertEqual(result["counts"]["conditional-witness"], 1)

    def test_a_missed_deadline_stays_in_the_denominator(self):
        result = score.score(TWO, run([("first", "decision", "supported", 101, True)], spent=100))
        self.assertEqual((result["settled"], result["fraction"]), (0, 0.0))
        self.assertEqual((result["counts"]["late"], result["counts"]["unfinished"]), (1, 1))
        self.assertFalse(result["rejected"])

    def test_a_correct_negative_answer_counts(self):
        result = score.score(TWO, run([("second", "decision", "not-entailed", 5, True)]))
        self.assertEqual(result["settled"], 1)

    def test_a_wrong_exclusion_rejects_the_run(self):
        excluded = case([("rival", "east", "admissible"), ("other", "east", "supported")])
        result = score.score(
            excluded,
            run([
                ("rival", "certified-exclusion", "excluded", 5, True),
                ("other", "decision", "supported", 6, True),
            ]),
        )
        self.assertTrue(result["rejected"])
        self.assertEqual((result["settled"], result["raw"]), (0, 1))

    def test_a_tie_is_settled_only_by_naming_every_member(self):
        tied = case([("cheapest", "east", ["red", "blue"])])
        whole = score.score(tied, run([("cheapest", "optimum", ["blue", "red"], 5, True)]))
        one = score.score(tied, run([("cheapest", "optimum", "red", 5, True)]))
        self.assertEqual((whole["settled"], whole["rejected"]), (1, False))
        self.assertEqual((one["settled"], one["rejected"]), (0, True))

    def test_a_confident_wrong_answer_loses_whether_or_not_it_was_checked(self):
        for checked in (True, False):
            result = score.score(TWO, run([("first", "decision", "opposed", 5, checked)]))
            self.assertEqual(result["rejections"], ["false definitive answer to first"])
            self.assertEqual(result["fraction"], 0.0)

    def test_an_unchecked_answer_is_raw_output_and_never_settled(self):
        result = score.score(TWO, run([("first", "decision", "supported", 5, False)]))
        self.assertEqual((result["raw"], result["verified"], result["settled"]), (1, 0, 0))

    def test_an_overrun_rejects_the_run(self):
        result = score.score(TWO, run([("first", "decision", "supported", 5, True)], spent=101))
        self.assertEqual(result["rejections"], ["overrun: spent 101 under a ceiling of 100"])
        self.assertEqual(result["settled"], 0)

    def test_nothing_is_scored_while_a_field_is_open(self):
        with self.assertRaisesRegex(score.RecordError, "open: grid"):
            score.score(dict(TWO, open=["grid"]), run([]))


class Comparison(unittest.TestCase):
    def test_an_interval_that_spans_the_margin_keeps_the_baseline(self):
        self.assertEqual(score.decide(0.04, 0.09, 0.05), "inconclusive")
        self.assertEqual(score.decide(0.06, 0.09, 0.05), "gain")
        self.assertEqual(score.decide(-0.02, 0.02, 0.05, band=0.03), "equivalent")
        self.assertEqual(score.decide(0.80, 0.89, 0.10, ratio=True), "gain")
        self.assertEqual(score.decide(0.80, 0.91, 0.10, ratio=True), "inconclusive")

    def test_equal_arms_have_a_zero_interval(self):
        low, point, high = score.interval({"east": (0.5, 0.5), "west": (1.0, 1.0)})
        self.assertEqual((low, point, high), (0.0, 0.0, 0.0))

    def test_a_rejected_candidate_forfeits_the_comparison(self):
        both = case([("first", "east", "supported"), ("second", "west", "supported")])
        right = {
            "east": run([("first", "decision", "supported", 5, True)], arm="independent"),
            "west": run([], arm="independent"),
        }
        wrong = {
            "east": run([("first", "decision", "supported", 5, True)]),
            "west": run([("second", "decision", "opposed", 5, True)]),
        }
        result = score.compare(both, right, wrong, 0.05)
        self.assertEqual((result["verdict"], result["rejected"]), ("rejected", ["west"]))


class Registered(unittest.TestCase):
    def test_the_registered_case_record_is_complete(self):
        score.check_case(json.loads(REGISTERED.read_text(encoding="utf-8")))

    def test_a_source_in_both_splits_is_refused(self):
        with self.assertRaisesRegex(score.RecordError, "both splits: east"):
            score.check_case(dict(TWO, splits={"tuning": ["east"], "evaluation": ["east"]}))


if __name__ == "__main__":
    unittest.main()
