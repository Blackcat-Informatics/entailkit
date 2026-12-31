# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check that the packages form one release, and compare it with what is published."""

import argparse
import base64
from collections import Counter
import hashlib
from itertools import chain
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time
import tomllib
import urllib.error
import urllib.request

REPOSITORY = "Blackcat-Informatics/entailkit"
NAME = "entailkit"
INDEX = "https://index.crates.io"
# The workflow that checks every push to main.
CI = "rust.yml"
# The targets that the release workflow builds the command for.
TARGETS = (
    "x86_64-unknown-linux-musl",
    "aarch64-unknown-linux-musl",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "wasm32-wasip1",
)
SUMS = "SHA256SUMS"
FIXED = ("a published release cannot change: keep it if an earlier run completed it, "
         "and otherwise release a new version")
REGISTRIES = ("rust", "npm", "pypi")
UNRELEASED = "Unreleased"
TABLES = ("dependencies", "build-dependencies", "dev-dependencies")


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def local(source):
    """Tell whether an entry of a dependency table names a path, as a workspace package does."""
    return isinstance(source, dict) and "path" in source


def registry_packages(workspace):
    """Return the names the workspace takes from crates.io."""
    return {name for name, source in workspace.get("dependencies", {}).items()
            if not local(source)}


def release(root=Path("."), publish=False):
    """Return the one version that every package manifest states.

    The changelog can hold changes for a later version under `## Unreleased`, above the
    heading of the version. A source that is published has no such heading.
    """
    def manifest(path):
        return tomllib.loads((root / path).read_text(encoding="utf-8"))

    workspace = manifest("Cargo.toml")["workspace"]["package"]
    version = workspace["version"]
    require(re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", version),
            "Use a three-part release version")
    require(workspace["publish"] == ["crates-io"], "Expected crates.io only")
    crate = manifest(f"crates/{NAME}/Cargo.toml")["package"]
    require(crate["name"] == NAME and crate["version"] == crate["publish"] == {"workspace": True},
            "The crate must inherit the release version and registry")
    command = manifest(f"crates/{NAME}-cli/Cargo.toml")["package"]
    require(command["version"] == {"workspace": True} and command["publish"] is False,
            "The command must inherit the release version and stay off the registry")
    python = manifest("bindings/python/pyproject.toml")["project"]
    require((python["name"], python["version"]) == (NAME, version), "Check the PyPI identity")
    module = (root / f"bindings/python/src/{NAME}/__init__.py").read_text(encoding="utf-8")
    require(f'__version__ = "{version}"' in module, "Check the Python module version")
    package = json.loads((root / "bindings/js/package.json").read_bytes())
    require((package["name"], package["version"]) == (NAME, version), "Check the npm identity")
    require(package["repository"]["url"] == f"git+https://github.com/{REPOSITORY}.git",
            "Check the npm provenance repository")
    script = (root / "bindings/js/index.js").read_text(encoding="utf-8")
    require(f'version = "{version}"' in script, "Check the JavaScript module version")
    citation = (root / "CITATION.cff").read_text(encoding="utf-8")
    cited = re.search(r'^version: "?([^"\s]+)', citation, re.MULTILINE)
    require(cited and cited[1] == version, "Check the version in CITATION.cff")
    changelog = (root / "CHANGELOG.md").read_text(encoding="utf-8")
    headings = re.findall(r"^## (.*)", changelog, re.MULTILINE)
    require(not publish or UNRELEASED not in headings,
            f"Move the entries of `## {UNRELEASED}` in CHANGELOG.md under the released version")
    if headings[:1] == [UNRELEASED]:
        del headings[0]
    require(headings[:1] == [version], "Check the version in CHANGELOG.md")
    return version


def dependencies(package):
    """Yield each dependency of a manifest from every table that can hold one."""
    for scope in (package, *package.get("target", {}).values()):
        for table in TABLES:
            yield from scope.get(table, {}).items()


def libraries(root=Path(".")):
    """Return the crates that crates.io receives: the library and the packages it needs."""
    def manifest(path):
        return tomllib.loads((root / path).read_text(encoding="utf-8"))

    cargo = manifest("Cargo.toml")
    require(not cargo.get("patch") and not cargo.get("replace"),
            "The workspace must not override package sources with patch or replace")
    workspace = cargo["workspace"]
    version = workspace["package"]["version"]
    external = registry_packages(workspace)
    paths = {}
    for member in workspace["members"]:
        package = manifest(f"{member}/Cargo.toml")
        crate = package["package"]
        require(crate["version"] == {"workspace": True},
                f"{crate['name']} must inherit the release version")
        for name, source in dependencies(package):
            require(source == {"workspace": True},
                    f"{crate['name']} must take {name} from the workspace table")
        for features in package.get("features", {}).values():
            for feature in features:
                dependency, slash, _ = feature.partition("/")
                require(not slash or dependency.removesuffix("?") not in external,
                        f"{crate['name']} must not enable the foundation feature {feature}")
        if crate["publish"] is False:
            continue
        require(crate["publish"] == {"workspace": True},
                f"{crate['name']} must inherit the registry")
        paths[member] = crate["name"]
    require(NAME in paths.values(), f"The workspace must publish {NAME}")
    for name, source in workspace.get("dependencies", {}).items():
        if not local(source):
            # A registry package comes from crates.io, and the release publishes none of it.
            # A library is `no_std`, so the table states the package by its version without
            # default features, and no library enables a feature of it.
            require(name.startswith("thin-rust-"),
                    f"{name} is outside the thin-rust foundation packages")
            require(isinstance(source, dict)
                    and set(source) == {"version", "default-features"}
                    and isinstance(source["version"], str) and source["version"]
                    and source["default-features"] is False,
                    f"{name} must state a registry version without default features")
            continue
        require(set(source) == {"path", "version"},
                f"{name} must state only its workspace path and release version")
        require(paths.get(source.get("path")) == name,
                f"{name} must be a published package of this workspace")
        require(source.get("version") == version,
                f"{name} must state the release version {version}")
    return sorted(paths.values())


def admitted(root=Path(".")):
    """Require the allow list of `deny.toml` to equal the workspace packages joined with the
    registry packages of the workspace table.

    An unexpected name is an admission that nothing uses, which `cargo deny` passes. A
    missing name includes the case of an emptied or removed list. `cargo deny` denies a
    package outside the list only when the list has entries, so such a list turns the
    admission off.
    """
    def manifest(path):
        return tomllib.loads((root / path).read_text(encoding="utf-8"))

    workspace = manifest("Cargo.toml")["workspace"]
    members = {manifest(f"{member}/Cargo.toml")["package"]["name"]
               for member in workspace["members"]}
    allowed = manifest("deny.toml").get("bans", {}).get("allow", [])
    require(all(isinstance(name, str) for name in allowed),
            "deny.toml must allow each package by its name alone")
    expected = members | registry_packages(workspace)
    missing, unexpected = sorted(expected - set(allowed)), sorted(set(allowed) - expected)
    require(not missing and not unexpected,
            "deny.toml must allow the workspace packages and the registry packages of the "
            f"workspace table only: missing {missing}, unexpected {unexpected}")


def expected(version, crates):
    """Return the exact file names of a release for each destination.

    A crate archive maps to its crate, which is what Cargo uploads by name.
    """
    return {
        "rust": {f"{crate}-{version}.crate": crate for crate in crates},
        "npm": [f"{NAME}-{version}.tgz"],
        "pypi": [f"{NAME}-{version}-py3-none-any.whl", f"{NAME}-{version}.tar.gz"],
        "github": [f"{NAME}.spdx.json",
                   *(f"{NAME}-{version}-{target}.tar.gz" for target in TARGETS)],
    }


def digest(path, registry=None):
    """Return a file's digest in the form the registry states: an integrity string for npm,
    and hexadecimal SHA-256 everywhere else."""
    data = path.read_bytes()
    if registry == "npm":
        return "sha512-" + base64.b64encode(hashlib.sha512(data).digest()).decode()
    return hashlib.sha256(data).hexdigest()


def collect(wanted, incoming, directory):
    """Gather exactly the expected files from the build jobs and list their digests."""
    paths = [path for path in incoming.rglob("*") if path.is_file()]
    found = Counter(path.name for path in paths)
    names = Counter(chain.from_iterable(wanted.values()))
    require(found == names, f"The release lacks {sorted(names - found)} "
                            f"and does not expect {sorted(found - names)}")
    directory.mkdir()
    for path in paths:
        shutil.copyfile(path, directory / path.name)
    (directory / SUMS).write_text(
        "".join(f"{digest(directory / name)}  {name}\n" for name in sorted(names)),
        encoding="utf-8")


def check_files(wanted, directory):
    """Require that a directory holds exactly the expected files, each as SHA256SUMS lists it."""
    lines = (directory / SUMS).read_text(encoding="utf-8").splitlines()
    listed = dict(reversed(line.split("  ", 1)) for line in lines)
    present = {path.name: digest(path) for path in directory.iterdir() if path.name != SUMS}
    require(present == listed and set(listed) == set(chain.from_iterable(wanted.values())),
            f"The files in {directory} are not the ones that {SUMS} lists for this release")


def answer(url, fetch=urllib.request.urlopen):
    """Return what a registry answers, or no text where it does not know the package.

    Any answer other than the text or a 404 stops the run, so a registry failure is never
    read as an absent package.
    """
    try:
        with fetch(url, timeout=30) as response:
            return response.read().decode()
    except urllib.error.HTTPError as error:
        require(error.code == 404, f"{url} returned {error.code}")
        return ""


def held(registry, files, version, get=answer):
    """Return the digest that a registry states for each file it holds at a version."""
    if registry == "rust":
        entries = ((file, json.loads(line)) for file, crate in files.items()
                   for line in get(f"{INDEX}/{crate[:2]}/{crate[2:4]}/{crate}").splitlines())
        return {file: entry["cksum"] for file, entry in entries if entry["vers"] == version}
    if registry == "npm":
        text = get(f"https://registry.npmjs.org/{NAME}/{version}")
        return {files[0]: json.loads(text)["dist"]["integrity"]} if text else {}
    text = get(f"https://pypi.org/pypi/{NAME}/{version}/json")
    return {file["filename"]: file["digests"]["sha256"]
            for file in json.loads(text)["urls"]} if text else {}


def pending(registry, files, version, directory, get=answer):
    """Return the files that a registry lacks at this version.

    A file the registry holds must be the built one, so a repeated run uploads only what is
    missing and never accepts other contents under a released version.
    """
    served = held(registry, files, version, get)
    for name, value in served.items():
        require(name in files and value == digest(directory / name, registry),
                f"The {registry} registry holds {name} with other contents than the built file")
    return [name for name in files if name not in served]


def verify(registry, files, version, directory, get=answer, sleep=time.sleep):
    """Wait until a registry serves every built file with the digest that was built.

    A registry can list an accepted upload late, so an absent file is asked for again for
    ten minutes. Other contents stop the run at once.
    """
    for _ in range(40):
        missing = pending(registry, files, version, directory, get)
        if not missing:
            return
        sleep(15)
    raise SystemExit(f"The {registry} registry does not serve {missing}")


def gh(*arguments):
    """Return the output of the GitHub CLI. A failed command stops the run."""
    return subprocess.check_output(["gh", *arguments], text=True)


def git(*arguments):
    """Return the finished Git command, whose exit status the caller reads."""
    return subprocess.run(["git", *arguments], stdout=subprocess.PIPE, text=True)


def drafts(tag, gh):
    """Return whether the GitHub release of a tag is a draft, or nothing without a release."""
    releases = json.loads(gh("release", "list", "--repo", REPOSITORY, "--limit", "1000",
                             "--json", "tagName,isDraft"))
    found = [release["isDraft"] for release in releases if release["tagName"] == tag]
    require(len(found) <= 1, f"GitHub holds {len(found)} releases for {tag}")
    return found


def uploaded(tag, gh):
    """Return each file name of a GitHub release and whether its upload is complete."""
    listed = gh("release", "view", tag, "--repo", REPOSITORY, "--json", "assets")
    return {asset["name"]: asset["state"] == "uploaded" for asset in json.loads(listed)["assets"]}


def check_served(tag, names, directory, advice, gh):
    """Download files of the GitHub release and require the contents of the built ones."""
    if not names:
        return
    with tempfile.TemporaryDirectory() as served:
        gh("release", "download", tag, "--repo", REPOSITORY, "--dir", served,
           *(f"--pattern={name}" for name in names))
        for name in names:
            require(digest(Path(served, name)) == digest(directory / name),
                    f"The GitHub release {tag} serves other contents for {name}; {advice}")


def compare(wanted, version, directory, get=answer, gh=gh):
    """Require that every destination that holds the version holds the built packages.

    A GitHub draft can still change, so only the job that completes it reads it. That job
    also compares the command archives, which no other destination receives.
    """
    for registry in REGISTRIES:
        pending(registry, wanted[registry], version, directory, get)
    tag = f"v{version}"
    if drafts(tag, gh) == [False]:
        packages = chain.from_iterable(wanted[registry] for registry in REGISTRIES)
        present = uploaded(tag, gh)
        check_served(tag, [name for name in packages if present.get(name)], directory, FIXED, gh)


def publish_github(tag, directory, gh=gh):
    """Create the GitHub release, or complete the draft that an interrupted run left.

    GitHub allows no change to a published release or its files. The release therefore stays
    a draft until it serves every built file, and a wrong published release stops the run.
    """
    repo = ("--repo", REPOSITORY)
    files = sorted(path.name for path in directory.iterdir())

    def missing(advice):
        """Require that the release serves only built files, and return those it lacks."""
        present = uploaded(tag, gh)
        unknown = sorted(set(present) - set(files))
        require(not unknown, f"The GitHub release {tag} holds unexpected files {unknown}; {advice}")
        complete = [name for name in files if present.get(name)]
        check_served(tag, complete, directory, advice, gh)
        return [name for name in files if name not in complete]

    def check_published():
        lacking = missing(FIXED)
        require(not lacking, f"The GitHub release {tag} lacks {lacking}; {FIXED}")

    draft = drafts(tag, gh)
    if draft == [False]:
        check_published()
        return
    if not draft:
        gh("release", "create", tag, *(str(directory / name) for name in files), *repo,
           "--draft", "--verify-tag", "--title", f"EntailKit {tag.removeprefix('v')}",
           "--generate-notes")
    advice = "rerun the run that made this draft, or delete the draft and run again"
    lacking = missing(advice)
    if lacking:
        # An interrupted upload leaves an incomplete asset under its name, which only
        # --clobber replaces. A complete asset is never in this list.
        gh("release", "upload", tag, *repo, "--clobber",
           *(str(directory / name) for name in lacking))
        lacking = missing(advice)
        require(not lacking, f"The draft GitHub release {tag} still lacks {lacking}; {advice}")
    gh("release", "edit", tag, *repo, "--draft=false")
    check_published()


def listing(names):
    """Return names one to a line, and no text at all for no names.

    The workflow reads the lines into an array, where a blank line would be an empty name.
    """
    return "".join(f"{name}\n" for name in names)


def check_source(version, env, git=git, gh=gh):
    """Require a release tag on main whose latest push passed CI and both Rust builds."""
    tag = f"v{version}"
    require(env.get("GITHUB_REPOSITORY") == REPOSITORY
            and env.get("GITHUB_EVENT_NAME") == "workflow_dispatch"
            and env.get("GITHUB_REF") == f"refs/tags/{tag}",
            f"Dispatch publication from the {tag} tag in {REPOSITORY}")
    sha = git("rev-parse", "HEAD").stdout.strip()
    require(sha == env.get("GITHUB_SHA"), "Checkout differs from the dispatched commit")
    require(git("merge-base", "--is-ancestor", sha, "origin/main").returncode == 0,
            f"Commit {sha} is not on main; a release tag must name a commit on main")
    # A pull request can change the workflow that checks it, so only a push to main counts.
    runs = json.loads(gh("run", "list", "--repo", REPOSITORY, "--workflow", CI, "--commit", sha,
                         "--limit", "100", "--json", "conclusion,databaseId,event,headBranch,number"))
    pushes = [run for run in runs if (run["event"], run["headBranch"]) == ("push", "main")]
    latest = max(pushes, key=lambda run: run["number"], default={"conclusion": "absent"})
    require(latest["conclusion"] == "success", f"{CI} has not passed on main for {sha}")
    # A document change can pass the required summary without building either target.
    jobs = json.loads(gh("run", "view", str(latest["databaseId"]), "--repo", REPOSITORY,
                         "--json", "jobs"))["jobs"]
    for name in ("Portable checks and release tests", "Build with the minimum supported Rust version"):
        results = [job["conclusion"] for job in jobs if job["name"] == name]
        require(results == ["success"],
                f"{name} did not pass exactly once for {sha} on main. "
                "Tag a commit whose push to main ran and passed both Rust builds.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", action="store_true",
                        help="also check the release tag, main and CI")
    parser.add_argument("--libraries", action="store_true",
                        help="print only the crates that crates.io receives, one per line")
    parser.add_argument("--collect", metavar="DIRECTORY", type=Path,
                        help="gather exactly the expected files into release/ with SHA256SUMS")
    parser.add_argument("--compare", action="store_true",
                        help="require that no destination holds the version with other packages")
    parser.add_argument("--pending", choices=REGISTRIES,
                        help="print only the crates or files of release/ that a registry lacks")
    parser.add_argument("--verify", choices=REGISTRIES,
                        help="wait until the registry serves the files of release/")
    parser.add_argument("--github", action="store_true",
                        help="create or complete the GitHub release from release/")
    args = parser.parse_args()
    version = release(publish=args.publish)
    crates = libraries()
    admitted()
    if args.publish:
        check_source(version, os.environ)
    wanted = expected(version, crates)
    directory = Path("release")
    if args.collect:
        collect(wanted, args.collect, directory)
    if args.collect or args.compare or args.pending or args.verify or args.github:
        check_files(wanted, directory)
    if args.compare:
        compare(wanted, version, directory)
        print(f"No destination holds v{version} with other packages")
    elif args.pending:
        missing = pending(args.pending, wanted[args.pending], version, directory)
        print(listing(wanted["rust"].get(name, name) for name in missing), end="")
    elif args.verify:
        verify(args.verify, wanted[args.verify], version, directory)
        print(f"The {args.verify} registry serves the built files of v{version}")
    elif args.github:
        publish_github(f"v{version}", directory)
        print(f"The GitHub release v{version} serves the built files")
    elif args.libraries:
        print(listing(crates), end="")
    else:
        print(f"v{version} for the {NAME} crates, npm package and Python package")


if __name__ == "__main__":
    main()
