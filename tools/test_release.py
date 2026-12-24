# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check the release identity and tag rules on a small checkout."""

from pathlib import Path
import tempfile
import unittest

import release

FILES = {
    "Cargo.toml": '[workspace.package]\nversion = "1.2.3"\npublish = ["crates-io"]\n',
    "crates/entailkit/Cargo.toml":
        '[package]\nname = "entailkit"\nversion.workspace = true\npublish.workspace = true\n',
    "crates/entailkit-cli/Cargo.toml":
        '[package]\nname = "entailkit-cli"\nversion.workspace = true\npublish = false\n',
    "bindings/python/pyproject.toml": '[project]\nname = "entailkit"\nversion = "1.2.3"\n',
    "bindings/python/src/entailkit/__init__.py": '__version__ = "1.2.3"\n',
    "bindings/js/package.json":
        '{"name": "entailkit", "version": "1.2.3", "repository": '
        '{"url": "git+https://github.com/Blackcat-Informatics/entailkit.git"}}',
    "bindings/js/index.js": 'export const version = "1.2.3";\n',
}


class ReleaseIdentity(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        for name, text in FILES.items():
            self.write(name, text)

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def test_agreeing_manifests_give_the_version(self):
        self.assertEqual(release.release(self.root), "1.2.3")

    def test_each_manifest_must_state_the_same_version(self):
        for name, reason in (
            ("bindings/python/pyproject.toml", "PyPI identity"),
            ("bindings/python/src/entailkit/__init__.py", "Python module"),
            ("bindings/js/package.json", "npm identity"),
            ("bindings/js/index.js", "JavaScript module"),
            ("Cargo.toml", "PyPI identity"),
        ):
            with self.subTest(name=name), self.assertRaisesRegex(SystemExit, reason):
                self.write(name, FILES[name].replace("1.2.3", "1.2.4"))
                try:
                    release.release(self.root)
                finally:
                    self.write(name, FILES[name])

    def test_the_command_must_follow_the_workspace_version(self):
        name = "crates/entailkit-cli/Cargo.toml"
        self.write(name, FILES[name].replace("version.workspace = true", 'version = "1.2.3"'))
        with self.assertRaisesRegex(SystemExit, "command must inherit"):
            release.release(self.root)

    def test_publication_needs_the_release_tag(self):
        env = {
            "GITHUB_REPOSITORY": release.REPOSITORY,
            "GITHUB_EVENT_NAME": "workflow_dispatch",
            "GITHUB_REF": "refs/heads/main",
        }
        for change in ({}, {"GITHUB_REF": "refs/tags/v1.2.4"}, {"GITHUB_EVENT_NAME": "push"}):
            with self.subTest(change=change), self.assertRaisesRegex(SystemExit, "v1.2.3 tag"):
                release.check_source("1.2.3", env | change)
