# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check the release identity and tag rules on a small checkout."""

import io
from pathlib import Path
import re
import tempfile
import unittest
import urllib.error

import release

FILES = {
    "Cargo.toml":
        '[workspace]\n'
        'members = ["crates/entailkit", "crates/entailkit-cli", "crates/entailkit-core"]\n'
        '[workspace.package]\nversion = "1.2.3"\npublish = ["crates-io"]\n'
        '[workspace.dependencies]\n'
        'entailkit-core = { path = "crates/entailkit-core", version = "1.2.3" }\n',
    "crates/entailkit/Cargo.toml":
        '[package]\nname = "entailkit"\nversion.workspace = true\npublish.workspace = true\n'
        '[dependencies]\nentailkit-core = { workspace = true }\n',
    "crates/entailkit-core/Cargo.toml":
        '[package]\nname = "entailkit-core"\nversion.workspace = true\n'
        'publish.workspace = true\n',
    "crates/entailkit-cli/Cargo.toml":
        '[package]\nname = "entailkit-cli"\nversion.workspace = true\npublish = false\n',
    "bindings/python/pyproject.toml": '[project]\nname = "entailkit"\nversion = "1.2.3"\n',
    "bindings/python/src/entailkit/__init__.py": '__version__ = "1.2.3"\n',
    "bindings/js/package.json":
        '{"name": "entailkit", "version": "1.2.3", "repository": '
        '{"url": "git+https://github.com/Blackcat-Informatics/entailkit.git"}}',
    "bindings/js/index.js": 'export const version = "1.2.3";\n',
}
# The workspace packages of `FILES` and the registry package that `admit` adds to them.
ADMITTED = ["entailkit", "entailkit-cli", "entailkit-core", "thin-rust-error"]


def allowing(names):
    """Return the text of a `deny.toml` that allows these packages and no other."""
    return "[bans]\nallow = [" + ", ".join(f'"{name}"' for name in names) + "]\n"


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

    def test_the_registry_receives_the_library_and_the_packages_it_needs(self):
        self.assertEqual(release.libraries(self.root), ["entailkit", "entailkit-core"])

    def test_a_package_the_library_needs_must_be_publishable_at_the_release_version(self):
        core = "crates/entailkit-core/Cargo.toml"
        for name, text, reason in (
            ("Cargo.toml", FILES["Cargo.toml"].replace('core", version = "1.2.3"',
                                                       'core", version = "1.2.2"'),
             "state the release version 1.2.3"),
            (core, FILES[core].replace("publish.workspace = true", "publish = false"),
             "published package of this workspace"),
            (core, FILES[core].replace("version.workspace = true", 'version = "1.2.3"'),
             "inherit the release version"),
            ("crates/entailkit/Cargo.toml",
             FILES["crates/entailkit/Cargo.toml"].replace("{ workspace = true }", '"1.2.3"'),
             "from the workspace table"),
            (core, FILES[core] + '[build-dependencies]\ncc = "1"\n', "take cc from the workspace"),
            (core, FILES[core] + "[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n",
             "take libc from the workspace"),
        ):
            with self.subTest(reason=reason), self.assertRaisesRegex(SystemExit, reason):
                self.write(name, text)
                try:
                    release.libraries(self.root)
                finally:
                    self.write(name, FILES[name])

    def test_a_registry_package_is_taken_without_default_features_and_not_published(self):
        cargo = FILES["Cargo.toml"] + (
            'thin-rust-error = { version = "0.1", default-features = false }\n')
        library = FILES["crates/entailkit/Cargo.toml"] + "thin-rust-error = { workspace = true }\n"
        self.write("Cargo.toml", cargo)
        self.write("crates/entailkit/Cargo.toml", library)
        # The registry receives none of it from this workspace.
        self.assertEqual(release.libraries(self.root), ["entailkit", "entailkit-core"])
        for text in (cargo.replace(", default-features = false", ""),
                     cargo.replace("default-features = false", "default-features = true"),
                     cargo.replace("false }", 'false, features = ["std"] }')):
            with self.subTest(text=text.splitlines()[-1]), \
                    self.assertRaisesRegex(SystemExit, "version without default features"):
                self.write("Cargo.toml", text)
                release.libraries(self.root)

    def admit(self, policy):
        """Write a workspace that takes one registry package, with this `deny.toml`."""
        self.write("Cargo.toml", FILES["Cargo.toml"] + (
            'thin-rust-error = { version = "0.1", default-features = false }\n'))
        self.write("deny.toml", policy)

    def test_deny_toml_allows_no_name_that_the_workspace_does_not_take(self):
        self.admit(allowing(ADMITTED))
        release.admitted(self.root)
        # `cargo deny` passes a name that nothing takes, so a name allowed in advance admits it.
        self.admit(allowing([*ADMITTED, "thin-rust-args"]))
        with self.assertRaisesRegex(SystemExit, r"unexpected \['thin-rust-args'\]"):
            release.admitted(self.root)

    def test_deny_toml_allows_every_name_that_the_workspace_takes(self):
        # `cargo deny` denies a package outside the list only when the list has entries, so an
        # emptied or a removed list turns the admission off.
        for label, policy, missing in (
            ("emptied", allowing([]), ADMITTED),
            ("removed", "[bans]\n", ADMITTED),
            ("without the registry package", allowing(ADMITTED[:-1]), ["thin-rust-error"]),
        ):
            with self.subTest(label), \
                    self.assertRaisesRegex(SystemExit, re.escape(f"missing {missing}")):
                self.admit(policy)
                release.admitted(self.root)

    def test_a_repeated_upload_sends_only_the_crates_the_registry_lacks(self):
        names = ["entailkit", "entailkit-core"]
        sums = "aa  entailkit-1.2.3.crate\nbb  entailkit-core-1.2.3.crate\n"
        earlier = '{"vers": "1.2.2", "cksum": "00"}\n'
        index = {"entailkit": earlier, "entailkit-core": ""}
        self.assertEqual(release.pending(names, "1.2.3", sums, index.get), names)
        index["entailkit-core"] = '{"vers": "1.2.3", "cksum": "bb"}\n'
        self.assertEqual(release.pending(names, "1.2.3", sums, index.get), ["entailkit"])
        index["entailkit-core"] = '{"vers": "1.2.3", "cksum": "cc"}\n'
        with self.assertRaisesRegex(SystemExit, "entailkit-core 1.2.3 .* not the attested crate"):
            release.pending(names, "1.2.3", sums, index.get)

    def test_no_pending_crate_prints_no_line(self):
        # The workflow reads the lines into an array and publishes when it is not empty.
        self.assertEqual(release.listing([]), "")
        self.assertEqual(release.listing(["entailkit", "entailkit-core"]),
                         "entailkit\nentailkit-core\n")

    def test_only_a_missing_index_entry_means_the_registry_lacks_a_crate(self):
        def answer(code):
            def fetch(url, timeout):
                raise urllib.error.HTTPError(url, code, "", None, io.BytesIO())
            return fetch

        self.assertEqual(release.held("entailkit-core", answer(404)), "")
        with self.assertRaisesRegex(SystemExit, "returned 503 for entailkit-core"):
            release.held("entailkit-core", answer(503))

    def test_publication_needs_the_release_tag(self):
        env = {
            "GITHUB_REPOSITORY": release.REPOSITORY,
            "GITHUB_EVENT_NAME": "workflow_dispatch",
            "GITHUB_REF": "refs/heads/main",
        }
        for change in ({}, {"GITHUB_REF": "refs/tags/v1.2.4"}, {"GITHUB_EVENT_NAME": "push"}):
            with self.subTest(change=change), self.assertRaisesRegex(SystemExit, "v1.2.3 tag"):
                release.check_source("1.2.3", env | change)
