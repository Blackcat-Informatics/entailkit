# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Focused checks for graph isolation, incomplete evidence and decision boundaries."""

from fractions import Fraction
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import cases
import certify
import qualify
import report
import study

TYPE, SUB = cases.TYPE, cases.SUB


class Experiment(unittest.TestCase):
    def run_graphs(self, layout, snapshots, ceiling=524288):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "source"
            path.write_text(cases.encode(snapshots))
            process = subprocess.run([PROGRAM, layout, "six", str(ceiling), path],
                                     text=True, check=True, capture_output=True)
        header, output = process.stdout.split("\n", 1)
        return json.loads(header), output

    def test_graphs_cannot_lend_each_other_a_premise(self):
        first = [("urn:a", TYPE, "urn:C")]
        second = [("urn:C", SUB, "urn:D")]
        both = [*first, *second]
        derived = ("urn:a", TYPE, "urn:D")
        for layout in cases.LAYOUTS:
            with self.subTest(layout=layout):
                stats, output = self.run_graphs(layout, [[first, second, both, both]])
                self.assertTrue(stats["complete"])
                cases.check(output, [set(first), set(second), {*both, derived}, {*both, derived}])

    def test_stop_during_second_snapshot_releases_no_prefix(self):
        graph = [("urn:a", TYPE, "urn:C"), ("urn:C", SUB, "urn:D")]
        for layout in cases.LAYOUTS:
            with self.subTest(layout=layout):
                first, _ = self.run_graphs(layout, [[graph]])
                limit = first["steps"] + 1
                stats, output = self.run_graphs(layout, [[graph], [graph]], limit)
                self.assertFalse(stats["complete"])
                self.assertLessEqual(stats["steps"], limit)
                self.assertFalse(output.strip())

    def test_parallel_paths_and_withdrawal(self):
        rows = [("a", SUB, "b"), ("a", SUB, "c"), ("c", SUB, "d"), ("b", SUB, "d")]
        self.assertIn(("a", SUB, "d"), cases.closure(rows[1:], "six"))
        self.assertNotIn(("a", SUB, "d"), cases.closure(rows[2:], "six"))
        with self.assertRaises(ValueError):
            cases.closure([("a", "owl:sameAs", "b")], "six")

    def test_refuse_duplicate_and_wrong_count(self):
        for output in ("0\na p b\na p b", "16\na p b"):
            with self.assertRaises(ValueError):
                cases.check(output, [{("a", "p", "b")}])

    def test_unregistered_term_cannot_alias_the_last_iri(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "member.csv"
            path.write_text("0,1\n")
            certify.check_ids(path, 2)
            for value in ("-1", "2"):
                path.write_text(f"0,{value}\n")
                with self.assertRaises(ValueError):
                    certify.check_ids(path, 2)

    def test_collection_keeps_the_registered_binary_when_the_source_changes(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = root / "source"
            source.write_bytes(b"registered")
            pin = study.digest(source)
            program = study.freeze(source, root, pin)
            source.write_bytes(b"replacement")
            self.assertEqual(study.digest(program), pin)
            with tempfile.TemporaryDirectory() as other, self.assertRaises(ValueError):
                study.freeze(source, Path(other), pin)

    def test_trace_requires_exactly_one_supported_format(self):
        with tempfile.TemporaryDirectory() as folder:
            log = Path(folder) / "alloc"
            with self.assertRaises(ValueError):
                qualify.trace_file(log)
            for suffix in (".gz", ".zst"):
                trace = log.with_suffix(suffix)
                trace.touch()
                self.assertEqual(qualify.trace_file(log), trace)
                trace.unlink()
            log.with_suffix(".gz").touch()
            log.with_suffix(".zst").touch()
            with self.assertRaises(ValueError):
                qualify.trace_file(log)

    def test_strict_equivalence_and_faster_path(self):
        margin = Fraction(3, 100)
        equal = (1, 1, 1)
        boundary = (1, 1, 1 + margin)
        faster = (0.8, 0.9, 0.95)
        self.assertEqual(report.classify([equal] * 3, False, margin), "equivalent")
        self.assertEqual(report.classify([equal] * 3, True, margin), "extra fields")
        self.assertEqual(report.classify([equal, equal, boundary], False, margin), "inconclusive")
        self.assertEqual(report.classify([faster, faster, equal], False, margin), "faster")
        self.assertEqual(report.classify([faster, faster, equal], True, margin), "extra fields")


if __name__ == "__main__":
    PROGRAM = sys.argv.pop(1)
    unittest.main()
