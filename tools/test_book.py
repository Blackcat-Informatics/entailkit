# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check how the documentation site treats links and unlisted documents."""

from pathlib import Path
import tempfile
import unittest

import book


class Links(unittest.TestCase):
    def rewrite(self, text, path="docs/guide.md"):
        kinds = {"Makefile": "blob", "crates": "tree"}
        return book.rewrite(path, text, {"README.md", "docs/logo.svg"}, kinds.get)

    def test_links_inside_the_site_stay_relative(self):
        text = '[home](../README.md#use) <img src="logo.svg"> [web](https://example.org) [top](#top)'
        self.assertEqual(self.rewrite(text), text.replace("../README.md", "../index.md"))

    def test_other_repository_links_point_at_the_forge(self):
        self.assertEqual(
            self.rewrite("[gates](../Makefile#L3) and [packages](../crates)"),
            f"[gates]({book.REPOSITORY}/blob/main/Makefile#L3) and "
            f"[packages]({book.REPOSITORY}/tree/main/crates)",
        )

    def test_a_link_to_nothing_stops_the_build(self):
        with self.assertRaisesRegex(SystemExit, "missing.md, which does not exist"):
            self.rewrite("[gone](missing.md)")

    def test_fenced_examples_are_left_alone(self):
        text = "```sh\ncat [x](missing.md)\n```\n"
        self.assertEqual(self.rewrite(text), text)


class Listing(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name) / "repo"
        self.dest = Path(directory.name) / "site"
        names = [name for name, _ in book.FRONT] + list(book.PROJECT)
        names += [f"{book.ARCHITECTURE}/{name}" for name in ("README.md", *book.ARCHITECTURE_FIRST)]
        names += [f"{book.ARCHITECTURE}/{part}/page.md" for part, _ in book.ARCHITECTURE_PARTS]
        self.tracked = names + ["AGENTS.md", "crates/a/README.md"]
        for name in self.tracked:
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(f"# Title of {name}\n", encoding="utf-8")

    def test_every_listed_document_becomes_a_chapter(self):
        count = book.build(self.root, self.dest, self.tracked)
        summary = (self.dest / "src/SUMMARY.md").read_text(encoding="utf-8")
        self.assertEqual(count, len(self.tracked) - 2)
        self.assertIn("(architecture/calculi/page.md)", summary)
        self.assertNotIn("AGENTS.md", summary)

    def test_an_unlisted_document_stops_the_build(self):
        (self.root / "NOTES.md").write_text("# Notes\n", encoding="utf-8")
        with self.assertRaisesRegex(SystemExit, "NOTES.md"):
            book.build(self.root, self.dest, [*self.tracked, "NOTES.md"])

    def test_an_unlisted_architecture_part_stops_the_build(self):
        (self.root / book.ARCHITECTURE / "extras").mkdir()
        with self.assertRaisesRegex(SystemExit, "extras"):
            book.build(self.root, self.dest, self.tracked)
