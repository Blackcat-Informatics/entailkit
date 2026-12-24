# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check that the crate, command, npm and Python packages form one release."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tomllib

REPOSITORY = "Blackcat-Informatics/entailkit"
NAME = "entailkit"


def require(condition, message):
    if not condition:
        raise SystemExit(message)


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
    args = parser.parse_args()
    version = release()
    if args.publish:
        check_source(version, os.environ)
    print(f"v{version} for the {NAME} crate, npm package and Python package")


if __name__ == "__main__":
    main()
