# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check the release identity, source and file rules on small stand-ins."""

import io
import json
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib
import unittest
from unittest import mock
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
    "CITATION.cff": 'cff-version: 1.2.0\nversion: "1.2.3"\n',
    "CHANGELOG.md": "# Changelog\n\n## 1.2.3\n\n## 1.2.2\n",
}
MEMBERS = ["entailkit", "entailkit-cli", "entailkit-core"]
ADMITTED = [*MEMBERS, "thin-rust-error", "thin-rust-sha2"]
ERROR = 'thin-rust-error = { version = "0.1", default-features = false }\n'
SHA2 = 'thin-rust-sha2 = { version = "=0.1.0", default-features = false }\n'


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
            ("CITATION.cff", "version in CITATION.cff"),
            ("CHANGELOG.md", "version in CHANGELOG.md"),
            ("Cargo.toml", "PyPI identity"),
        ):
            with self.subTest(name=name), self.assertRaisesRegex(SystemExit, reason):
                self.write(name, FILES[name].replace("1.2.3", "1.2.4"))
                try:
                    release.release(self.root)
                finally:
                    self.write(name, FILES[name])

    def test_the_first_changelog_heading_must_be_the_release_version(self):
        for heading in ("unreleased", "[Unreleased]", "[1.2.4]", "v1.2.4", "1.2.4"):
            self.write("CHANGELOG.md", f"# Changelog\n\n## {heading}\n\n## 1.2.3\n")
            with self.subTest(heading=heading), self.assertRaisesRegex(SystemExit, "CHANGELOG.md"):
                release.release(self.root)

    def test_unreleased_changes_stand_above_the_version_until_it_is_published(self):
        self.write("CHANGELOG.md", "# Changelog\n\n## Unreleased\n\n- A change.\n\n## 1.2.3\n")
        self.assertEqual(release.release(self.root), "1.2.3")
        with self.assertRaisesRegex(SystemExit, "## Unreleased"):
            release.release(self.root, publish=True)
        self.write("CHANGELOG.md", "# Changelog\n\n## 1.2.3\n")
        self.assertEqual(release.release(self.root, publish=True), "1.2.3")
        self.write("CHANGELOG.md", "# Changelog\n\n## 1.2.3\n\n## Unreleased\n")
        with self.assertRaisesRegex(SystemExit, "## Unreleased"):
            release.release(self.root, publish=True)

    def test_unreleased_changes_stand_directly_above_the_version_and_once(self):
        for headings in ("## Unreleased\n\n## 1.2.2", "## Unreleased\n\n## Unreleased\n\n## 1.2.3",
                         "## Unreleased"):
            self.write("CHANGELOG.md", f"# Changelog\n\n{headings}\n")
            with self.subTest(headings=headings), self.assertRaisesRegex(SystemExit, "CHANGELOG.md"):
                release.release(self.root)

    def test_the_publication_check_reads_the_changelog_as_one_that_is_published(self):
        with mock.patch.object(release, "release", side_effect=SystemExit("stop")) as check:
            for arguments, publish in ((["--publish"], True), ([], False)):
                with mock.patch("sys.argv", ["release.py", *arguments]):
                    self.assertRaisesRegex(SystemExit, "stop", release.main)
                self.assertEqual(check.call_args.kwargs, {"publish": publish})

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
            ("Cargo.toml", FILES["Cargo.toml"].replace('core", version',
                                                       'core", git = "https://example.org", version'),
             "only its workspace path and release version"),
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

    def test_foundation_packages_are_taken_without_default_features_and_not_published(self):
        cargo = FILES["Cargo.toml"] + ERROR + SHA2
        core = "crates/entailkit-core/Cargo.toml"
        self.write("Cargo.toml", cargo)
        self.write(core, FILES[core] + (
            "[dependencies]\n"
            "thin-rust-error = { workspace = true }\n"
            "thin-rust-sha2 = { workspace = true }\n"))
        # The workspace publishes neither foundation package.
        self.assertEqual(release.libraries(self.root), ["entailkit", "entailkit-core"])
        for text in (SHA2.replace(", default-features = false", ""),
                     SHA2.replace("default-features = false", "default-features = true"),
                     SHA2.replace("false }", 'false, git = "https://example.org" }'),
                     SHA2.replace("false }", 'false, registry = "other" }'),
                     SHA2.replace("false }", 'false, features = ["std"] }')):
            with self.subTest(text=text.splitlines()[-1]), \
                    self.assertRaisesRegex(SystemExit, "version without default features"):
                self.write("Cargo.toml", FILES["Cargo.toml"] + ERROR + text)
                release.libraries(self.root)

    def test_the_registry_package_cannot_be_redirected_or_gain_a_forwarded_feature(self):
        cargo = FILES["Cargo.toml"] + ERROR
        member = "crates/entailkit/Cargo.toml"
        library = FILES[member] + 'thin-rust-error = { workspace = true }\n'
        self.write(member, library)
        for override in ('[patch.crates-io]\nthin-rust-error = { path = "local" }\n',
                         '[replace]\n"thin-rust-error:0.1.0" = { path = "local" }\n'):
            self.write("Cargo.toml", cargo + override)
            with self.subTest(override=override), self.assertRaisesRegex(SystemExit, "override"):
                release.libraries(self.root)
        self.write("Cargo.toml", cargo)
        self.write(member, library + '[features]\ndefault = ["thin-rust-error/std"]\n')
        with self.assertRaisesRegex(SystemExit, "thin-rust-error/std"):
            release.libraries(self.root)

    def test_matching_tables_cannot_admit_a_third_party_package(self):
        self.write("Cargo.toml", FILES["Cargo.toml"] + (
            'outside = { version = "0.1", default-features = false }\n'))
        self.write("deny.toml", allowing([*MEMBERS, "outside"]))
        release.admitted(self.root)
        with self.assertRaisesRegex(SystemExit, "outside the thin-rust foundation"):
            release.libraries(self.root)

    def test_sources_are_restricted_to_the_default_registry(self):
        path = Path(__file__).resolve().parents[1] / "deny.toml"
        policy = tomllib.loads(path.read_text(encoding="utf-8"))
        sources = policy["sources"]
        self.assertEqual(sources["unknown-registry"], "deny")
        self.assertEqual(sources["unknown-git"], "deny")
        self.assertFalse(sources.get("allow-git"))
        self.assertFalse(sources.get("allow-org"))
        self.assertNotIn("allow-registry", sources)
        self.assertNotIn("thin-rust-alloc-probe", policy["bans"]["allow"])

    def admit(self, policy):
        """Write a workspace with both foundation packages and this `deny.toml`."""
        self.write("Cargo.toml", FILES["Cargo.toml"] + ERROR + SHA2)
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
            ("without one foundation package", allowing(ADMITTED[:-1]), ["thin-rust-sha2"]),
        ):
            with self.subTest(label), \
                    self.assertRaisesRegex(SystemExit, re.escape(f"missing {missing}")):
                self.admit(policy)
                release.admitted(self.root)

    def test_no_pending_crate_prints_no_line(self):
        # The workflow reads the lines into an array and publishes when it is not empty.
        self.assertEqual(release.listing([]), "")
        self.assertEqual(release.listing(["entailkit", "entailkit-core"]),
                         "entailkit\nentailkit-core\n")

    def test_only_a_missing_page_means_the_registry_lacks_a_package(self):
        def fail(code):
            def fetch(url, timeout):
                raise urllib.error.HTTPError(url, code, "", None, io.BytesIO())
            return fetch

        self.assertEqual(release.answer("https://registry.test/a", fail(404)), "")
        with self.assertRaisesRegex(SystemExit, "registry.test/a returned 503"):
            release.answer("https://registry.test/a", fail(503))

    def test_publication_needs_the_release_tag(self):
        env = {
            "GITHUB_REPOSITORY": release.REPOSITORY,
            "GITHUB_EVENT_NAME": "workflow_dispatch",
            "GITHUB_REF": "refs/heads/main",
        }
        for change in ({}, {"GITHUB_REF": "refs/tags/v1.2.4"}, {"GITHUB_EVENT_NAME": "push"}):
            with self.subTest(change=change), self.assertRaisesRegex(SystemExit, "v1.2.3 tag"):
                release.check_source("1.2.3", env | change)

    builds = (
        {"name": "Portable checks and release tests", "conclusion": "success"},
        {"name": "Build with the minimum supported Rust version", "conclusion": "success"},
    )

    def check_source(self, runs=(), ancestor=0, jobs=builds, **change):
        """Check a tagged commit against stand-ins for Git and for the CI runs of GitHub."""
        env = {
            "GITHUB_REPOSITORY": release.REPOSITORY,
            "GITHUB_EVENT_NAME": "workflow_dispatch",
            "GITHUB_REF": "refs/tags/v1.2.3",
            "GITHUB_SHA": "abc",
        }

        def git(command, *arguments):
            if command == "rev-parse":
                return subprocess.CompletedProcess(command, 0, "abc\n")
            self.assertEqual(arguments, ("--is-ancestor", "abc", "origin/main"))
            return subprocess.CompletedProcess(command, ancestor, "")

        def gh(*arguments):
            if arguments[:2] == ("run", "view"):
                self.assertEqual(arguments[2:], ("712", "--repo", release.REPOSITORY,
                                                 "--json", "jobs"))
                return json.dumps({"jobs": jobs})
            self.assertEqual(arguments[:2], ("run", "list"))
            options = dict(zip(arguments[2::2], arguments[3::2]))
            self.assertIn("databaseId", options["--json"].split(","))
            self.assertEqual(
                (options["--repo"], options["--workflow"], options["--commit"]),
                (release.REPOSITORY, "rust.yml", "abc"))
            return json.dumps(runs)

        release.check_source("1.2.3", env | change, git, gh)

    def test_publication_needs_the_dispatched_commit_of_this_repository_on_main(self):
        passed = [{"conclusion": "success", "event": "push", "headBranch": "main",
                   "number": 1, "databaseId": 712}]
        self.check_source(passed)
        for change, reason in (
            ({"GITHUB_REPOSITORY": "other/entailkit"}, "tag in " + release.REPOSITORY),
            ({"GITHUB_SHA": "def"}, "differs from the dispatched commit"),
            ({"ancestor": 1}, "Commit abc is not on main"),
        ):
            with self.subTest(reason=reason), self.assertRaisesRegex(SystemExit, reason):
                self.check_source(passed, **change)

    def test_publication_needs_a_successful_ci_run_of_the_push_to_main(self):
        def run(conclusion, event="push", branch="main", number=1):
            return {"conclusion": conclusion, "event": event, "headBranch": branch,
                    "number": number, "databaseId": 710 + number}

        self.check_source([run("failure", "pull_request", "topic", 3), run("failure"),
                           run("success", number=2)])
        for name, runs in (
            ("no run", []),
            ("failed", [run("failure")]),
            ("cancelled", [run("cancelled")]),
            ("unfinished", [run("")]),
            ("failed after an earlier success", [run("success"), run("failure", number=2)]),
            ("pull request", [run("success", "pull_request")]),
            ("other branch", [run("success", branch="topic")]),
        ):
            with self.subTest(name=name), self.assertRaisesRegex(SystemExit, "has not passed"):
                self.check_source(runs)

    def test_a_successful_summary_cannot_release_a_commit_without_both_builds(self):
        push = {"conclusion": "success", "event": "push", "headBranch": "main",
                "number": 2, "databaseId": 712}
        summary = {"name": "check", "conclusion": "success"}
        portable, minimum = self.builds
        skipped = {"conclusion": "skipped"}
        for builds in ([portable | skipped, minimum | skipped], [portable, minimum | skipped],
                       [portable | skipped, minimum], [minimum], [portable],
                       [portable, minimum, minimum]):
            with self.subTest(builds=builds), self.assertRaisesRegex(SystemExit, "Tag a commit"):
                self.check_source([push], jobs=[summary, *builds])


class GitHub:
    """Stand in for the GitHub CLI with one repository's releases."""

    def __init__(self):
        self.releases = {}
        self.uploads = []
        self.corrupt = None
        self.lost = None

    def store(self, command, tag, files):
        self.uploads.append((command, [Path(file).name for file in files]))
        for path in map(Path, files):
            contents = {self.corrupt: b"other", self.lost: None}
            self.releases[tag]["assets"][path.name] = contents.get(path.name, path.read_bytes())

    def __call__(self, _, command, *arguments):
        if command == "list":
            return json.dumps([{"tagName": tag, "isDraft": release["draft"]}
                               for tag, release in self.releases.items()])
        tag = arguments[0]
        if command == "create":
            self.releases[tag] = {"draft": "--draft" in arguments, "assets": {}}
            self.store(command, tag, arguments[1:arguments.index("--repo")])
            return ""
        assets = self.releases[tag]["assets"]
        if command == "view":
            # An asset without contents is one whose upload was interrupted.
            return json.dumps({"assets": [
                {"name": name, "state": "starter" if data is None else "uploaded"}
                for name, data in assets.items()]})
        if command == "upload":
            self.store(command, tag, arguments[arguments.index("--clobber") + 1:])
        elif command == "download":
            directory = Path(arguments[arguments.index("--dir") + 1])
            for argument in arguments:
                if argument.startswith("--pattern="):
                    name = argument.removeprefix("--pattern=")
                    (directory / name).write_bytes(assets[name])
        elif command == "edit":
            self.releases[tag]["draft"] = "--draft=false" not in arguments
        return ""


class ReleaseFiles(unittest.TestCase):
    """Follow one set of built files from the build jobs to each destination."""

    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.incoming = self.root / "incoming"
        self.built = self.root / "release"
        self.wanted = release.expected("1.2.3", ["entailkit", "entailkit-core"])
        for destination, names in self.wanted.items():
            (self.incoming / destination).mkdir(parents=True)
            for name in names:
                (self.incoming / destination / name).write_text(name, encoding="utf-8")

    def collect(self):
        release.collect(self.wanted, self.incoming, self.built)

    def registry(self, registry, names):
        """Return a registry that holds the named files as built, in its own format."""
        digests = {name: release.digest(self.built / name, registry) for name in names}

        def get(url):
            if registry == "rust":
                crate = url.rsplit("/", 1)[1]
                entries = [{"vers": "1.2.2", "cksum": "00"}]
                if f"{crate}-1.2.3.crate" in digests:
                    entries.append({"vers": "1.2.3", "cksum": digests[f"{crate}-1.2.3.crate"]})
                return "".join(json.dumps(entry) + "\n" for entry in entries)
            if not digests:
                return ""
            if registry == "npm":
                return json.dumps({"dist": {"integrity": digests["entailkit-1.2.3.tgz"]}})
            return json.dumps({"urls": [{"filename": name, "digests": {"sha256": value}}
                                        for name, value in digests.items()]})
        return get

    def pending(self, registry, get):
        return release.pending(registry, self.wanted[registry], "1.2.3", self.built, get)

    def test_a_missing_unexpected_or_repeated_file_stops_the_collection(self):
        missing = "entailkit-1.2.3-wasm32-wasip1.tar.gz"
        binary = self.incoming / "github" / missing
        binary.unlink()
        with self.assertRaisesRegex(SystemExit, "lacks .*" + missing):
            self.collect()
        binary.touch()
        for name in ("entailkit-1.2.2.tgz", "entailkit-1.2.3.tgz"):
            extra = self.incoming / "github" / name
            extra.touch()
            with self.subTest(name=name), \
                    self.assertRaisesRegex(SystemExit, "not expect .*" + name):
                self.collect()
            extra.unlink()
        self.collect()
        release.check_files(self.wanted, self.built)

    def test_a_file_that_differs_from_the_attested_list_is_not_uploaded(self):
        self.collect()
        (self.built / "entailkit-1.2.3.tgz").write_text("other", encoding="utf-8")
        with self.assertRaisesRegex(SystemExit, "not the ones that SHA256SUMS lists"):
            release.check_files(self.wanted, self.built)

    def test_a_consistent_list_of_other_files_is_not_uploaded(self):
        self.collect()
        wanted = self.wanted | {"npm": ["entailkit-1.2.4.tgz"]}
        with self.assertRaisesRegex(SystemExit, "not the ones that SHA256SUMS lists"):
            release.check_files(wanted, self.built)

    def test_a_repeated_upload_sends_only_the_files_a_registry_lacks(self):
        self.collect()
        for registry in release.REGISTRIES:
            names = list(self.wanted[registry])
            for count in range(len(names) + 1):
                with self.subTest(registry=registry, held=count):
                    get = self.registry(registry, names[:count])
                    self.assertEqual(self.pending(registry, get), names[count:])

    def test_a_registry_that_holds_other_contents_stops_the_run(self):
        self.collect()
        for registry in release.REGISTRIES:
            name = list(self.wanted[registry])[0]
            get = self.registry(registry, [name])
            (self.built / name).write_text("other", encoding="utf-8")
            with self.subTest(registry=registry), \
                    self.assertRaisesRegex(SystemExit, f"holds {name} with other contents"):
                self.pending(registry, get)

    def test_a_registry_that_holds_an_unknown_file_stops_the_run(self):
        self.collect()
        (self.built / "entailkit-1.2.3-cp311-abi3-any.whl").touch()
        get = self.registry("pypi", ["entailkit-1.2.3-cp311-abi3-any.whl"])
        with self.assertRaisesRegex(SystemExit, "abi3-any.whl with other contents"):
            self.pending("pypi", get)

    def test_the_read_back_waits_for_a_late_file_and_fails_without_it(self):
        self.collect()
        files = self.wanted["npm"]
        absent, present = self.registry("npm", []), self.registry("npm", files)
        answers = [absent, absent, present]
        pauses = []
        release.verify("npm", files, "1.2.3", self.built,
                       lambda url: answers.pop(0)(url), pauses.append)
        self.assertEqual((answers, len(pauses)), ([], 2))
        with self.assertRaisesRegex(SystemExit, "does not serve .*entailkit-1.2.3.tgz"):
            release.verify("npm", files, "1.2.3", self.built, absent, pauses.append)

    def github(self, draft, assets):
        github = GitHub()
        github.releases["v1.2.3"] = {"draft": draft, "assets": assets}
        return github

    def contents(self):
        return {path.name: path.read_bytes() for path in self.built.iterdir()}

    def compare(self, get, github):
        release.compare(self.wanted, "1.2.3", self.built, get, github)

    def test_a_registry_with_other_contents_refuses_every_run(self):
        self.collect()
        for registry, host in (("rust", "crates.io"), ("npm", "npmjs.org"), ("pypi", "pypi.org")):
            name = list(self.wanted[registry])[0]
            path = self.built / name
            built = path.read_bytes()
            path.write_bytes(b"other")
            stated = self.registry(registry, [name])
            path.write_bytes(built)
            with self.subTest(registry=registry), \
                    self.assertRaisesRegex(SystemExit, f"{registry} registry holds {name}"):
                self.compare(lambda url: stated(url) if host in url else "", GitHub())

    def test_a_published_github_release_with_other_packages_refuses_every_run(self):
        self.collect()
        built = self.contents()
        for registry in release.REGISTRIES:
            name = list(self.wanted[registry])[0]
            with self.subTest(name=name), \
                    self.assertRaisesRegex(SystemExit, f"contents for {name}; a published"):
                self.compare(lambda url: "", self.github(False, built | {name: b"other"}))
        # A draft and the command archives are left to the job that completes the release.
        archive = "entailkit-1.2.3-wasm32-wasip1.tar.gz"
        self.compare(lambda url: "", self.github(False, built | {archive: b"other"}))
        draft = self.github(True, built | {"entailkit-1.2.3.tgz": b"other"})
        self.compare(lambda url: "", draft)

    def test_two_github_releases_for_one_tag_stop_the_run(self):
        self.collect()
        releases = json.dumps([{"tagName": "v1.2.3", "isDraft": draft} for draft in (True, False)])
        with self.assertRaisesRegex(SystemExit, "holds 2 releases for v1.2.3"):
            release.publish_github("v1.2.3", self.built, lambda *arguments: releases)

    def test_a_github_draft_that_stays_incomplete_is_not_published(self):
        self.collect()
        github = GitHub()
        github.lost = "entailkit.spdx.json"
        with self.assertRaisesRegex(SystemExit, "still lacks .*entailkit.spdx.json"):
            release.publish_github("v1.2.3", self.built, github)
        self.assertTrue(github.releases["v1.2.3"]["draft"])

    def test_a_new_github_release_is_created_with_every_file(self):
        self.collect()
        github = GitHub()
        release.publish_github("v1.2.3", self.built, github)
        self.assertEqual(github.releases["v1.2.3"], {"draft": False, "assets": self.contents()})
        self.assertEqual(github.uploads, [("create", sorted(self.contents()))])

    def test_a_github_draft_is_completed_and_the_published_release_left_alone(self):
        self.collect()
        built = self.contents()
        name = "entailkit.spdx.json"
        # The upload of one file was interrupted.
        github = self.github(True, built | {name: None})
        for _ in range(2):
            release.publish_github("v1.2.3", self.built, github)
            self.assertEqual(github.releases["v1.2.3"], {"draft": False, "assets": built})
            self.assertEqual(github.uploads, [("upload", [name])])

    def test_a_github_draft_with_other_contents_is_not_published(self):
        self.collect()
        for name in ("entailkit.spdx.json", "unknown.tar.gz"):
            github = self.github(True, {name: b"other"})
            with self.subTest(name=name), \
                    self.assertRaisesRegex(SystemExit, name + ".*delete the draft"):
                release.publish_github("v1.2.3", self.built, github)
            self.assertEqual((github.uploads, github.releases["v1.2.3"]["draft"]), ([], True))

    def test_a_wrong_published_github_release_stops_without_an_upload(self):
        self.collect()
        built = self.contents()
        name = "entailkit.spdx.json"
        lacking = {key: value for key, value in built.items() if key != name}
        for assets in (lacking, built | {name: b"other"}, built | {"unknown.tar.gz": b""}):
            github = self.github(False, assets)
            with self.subTest(files=len(assets)), \
                    self.assertRaisesRegex(SystemExit, "a published release cannot change"):
                release.publish_github("v1.2.3", self.built, github)
            self.assertEqual(github.uploads, [])

    def test_a_github_file_that_is_served_differently_fails_the_read_back(self):
        self.collect()
        github = GitHub()
        github.corrupt = "entailkit.spdx.json"
        with self.assertRaisesRegex(SystemExit, "other contents for entailkit.spdx.json"):
            release.publish_github("v1.2.3", self.built, github)
        self.assertTrue(github.releases["v1.2.3"]["draft"])
