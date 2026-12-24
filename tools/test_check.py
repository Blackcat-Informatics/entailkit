# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Exercise the workspace policy gate on a small checkout."""

from pathlib import Path
import tempfile
import unittest

import check


class WorkspacePolicy(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.manifest = self.root / "Cargo.toml"
        self.member = self.root / "crates/a/Cargo.toml"
        self.source = self.root / "crates/a/src/lib.rs"
        self.source.parent.mkdir(parents=True)
        self.write("forbid", "[lints]\nworkspace = true\n", 4999)

    def write(self, level, lints, lines):
        self.manifest.write_text(
            '[workspace]\nmembers = ["crates/a"]\n'
            f'[workspace.lints.rust]\nunsafe_code = "{level}"\n',
            encoding="utf-8",
        )
        self.member.write_text('[package]\nname = "a"\n' + lints, encoding="utf-8")
        self.source.write_text("\n" * lines, encoding="utf-8")

    def test_inheriting_member_below_the_size_limit_passes(self):
        check.workspace(self.root)

    def test_each_rule_refuses_its_violation(self):
        inherit = "[lints]\nworkspace = true\n"
        for level, lints, lines, reason in (
            ("deny", inherit, 1, "forbid unsafe_code"),
            ("forbid", "", 1, "inherit workspace lints"),
            ("forbid", '[lints.rust]\nunsafe_code = "allow"\n', 1, "inherit workspace lints"),
            ("forbid", inherit, 5000, "fewer than 5000 lines"),
        ):
            with self.subTest(reason=reason), self.assertRaisesRegex(SystemExit, reason):
                self.write(level, lints, lines)
                check.workspace(self.root)
