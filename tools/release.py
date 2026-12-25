# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check that the crates, command, npm and Python packages form one release."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tomllib
import urllib.error
import urllib.request

REPOSITORY = "Blackcat-Informatics/entailkit"
NAME = "entailkit"
INDEX = "https://index.crates.io"
TABLES = ("dependencies", "build-dependencies", "dev-dependencies")


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def local(source):
    """Tell whether an entry of a dependency table names a path, as a workspace package does."""
    return isinstance(source, dict) and "path" in source


def release(root=Path(".")):
    """Return the one version that every package manifest states."""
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

    workspace = manifest("Cargo.toml")["workspace"]
    version = workspace["package"]["version"]
    paths = {}
    for member in workspace["members"]:
        package = manifest(f"{member}/Cargo.toml")
        crate = package["package"]
        require(crate["version"] == {"workspace": True},
                f"{crate['name']} must inherit the release version")
        if crate["publish"] is False:
            continue
        require(crate["publish"] == {"workspace": True},
                f"{crate['name']} must inherit the registry")
        for name, source in dependencies(package):
            require(source == {"workspace": True},
                    f"{crate['name']} must take {name} from the workspace table")
        paths[member] = crate["name"]
    require(NAME in paths.values(), f"The workspace must publish {NAME}")
    for name, source in workspace.get("dependencies", {}).items():
        if not local(source):
            # A registry package comes from crates.io, and the release publishes none of it.
            # A library is `no_std`, so the table states the package by its version without
            # default features, and no library enables a feature of it.
            require(set(source) == {"version", "default-features"}
                    and source["default-features"] is False,
                    f"{name} must state a registry version without default features")
            continue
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
    registry = {name for name, source in workspace.get("dependencies", {}).items()
                if not local(source)}
    allowed = manifest("deny.toml").get("bans", {}).get("allow", [])
    require(all(isinstance(name, str) for name in allowed),
            "deny.toml must allow each package by its name alone")
    expected = members | registry
    missing, unexpected = sorted(expected - set(allowed)), sorted(set(allowed) - expected)
    require(not missing and not unexpected,
            "deny.toml must allow the workspace packages and the registry packages of the "
            f"workspace table only: missing {missing}, unexpected {unexpected}")


def held(name, fetch=urllib.request.urlopen):
    """Return the registry's index entries for a crate, or no text for an unknown crate.

    Any answer other than the entries or a 404 stops the run, so an index failure is never
    read as an absent crate.
    """
    try:
        with fetch(f"{INDEX}/{name[:2]}/{name[2:4]}/{name}", timeout=30) as response:
            return response.read().decode()
    except urllib.error.HTTPError as error:
        require(error.code == 404, f"The registry index returned {error.code} for {name}")
        return ""


def pending(names, version, sums, index=held):
    """Return the crates the registry lacks at this version.

    A crate the registry holds must be the attested file, so a repeated run uploads only
    what is missing and never accepts other contents under a released version.
    """
    attested = dict(reversed(line.split("  ", 1)) for line in sums.splitlines())
    waiting = []
    for name in names:
        entries = map(json.loads, index(name).splitlines())
        digests = {entry["vers"]: entry["cksum"] for entry in entries}
        if version not in digests:
            waiting.append(name)
            continue
        require(digests[version] == attested.get(f"{name}-{version}.crate"),
                f"{name} {version} on the registry is not the attested crate")
    return waiting


def listing(names):
    """Return names one to a line, and no text at all for no names.

    The workflow reads the lines into an array, where a blank line would be an empty name.
    """
    return "".join(f"{name}\n" for name in names)


def check_source(version, env):
    """Allow publication only from the release tag of a commit on main."""
    tag = f"v{version}"
    require(env.get("GITHUB_REPOSITORY") == REPOSITORY
            and env.get("GITHUB_EVENT_NAME") == "workflow_dispatch"
            and env.get("GITHUB_REF") == f"refs/tags/{tag}",
            f"Dispatch publication from the {tag} tag in {REPOSITORY}")
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    require(sha == env.get("GITHUB_SHA"), "Checkout differs from the dispatched commit")
    subprocess.run(["git", "merge-base", "--is-ancestor", sha, "origin/main"], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish", action="store_true", help="also check the release tag")
    parser.add_argument("--libraries", action="store_true",
                        help="print only the crates that crates.io receives, one per line")
    parser.add_argument("--pending", metavar="SHA256SUMS", type=Path,
                        help="print only the crates the registry lacks at this version")
    args = parser.parse_args()
    version = release()
    crates = libraries()
    admitted()
    if args.publish:
        check_source(version, os.environ)
    if args.pending:
        crates = pending(crates, version, args.pending.read_text(encoding="utf-8"))
    if args.libraries or args.pending:
        print(listing(crates), end="")
    else:
        print(f"v{version} for the {NAME} crates, npm package and Python package")


if __name__ == "__main__":
    main()
