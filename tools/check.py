# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check the Rust workspace and staged prose from the repository root."""

import argparse
from pathlib import Path
import subprocess
import tomllib

from release import dependencies

# Registry packages from our own projects. A name prefix cannot establish ownership.
FIRST_PARTY = {"thin-rust-error", "thin-rust-sha2", "thin-rust-alloc-probe"}
APPROVED_OUTSIDE: set[str] = set()
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"


def approved(path: Path, name: str) -> None:
    if name not in FIRST_PARTY and name not in APPROVED_OUTSIDE:
        raise SystemExit(f"{path} needs approval by name for crate {name}")


def crates(paths: list[Path]) -> None:
    """Check declarations even before resolution, and transitive packages in every lock."""
    files = {path: tomllib.loads(path.read_text(encoding="utf-8")) for path in paths}
    manifests = {path.resolve() for path in files if path.name == "Cargo.toml"}
    members = {
        (path.parent / member / "Cargo.toml").resolve()
        for path, data in files.items()
        for member in data.get("workspace", {}).get("members", [])
    }
    for path, data in files.items():
        if path.name == "Cargo.lock":
            for package in data["package"]:
                if "source" in package:
                    name = package["name"]
                    if package["source"] != CRATES_IO:
                        raise SystemExit(f"{path} must take {name} from crates.io")
                    approved(path, name)
            continue

        if data.get("patch") or data.get("replace"):
            raise SystemExit(f"{path} must not override dependency sources")
        root = "workspace" in data or path.resolve() not in members
        if root and path.with_name("Cargo.lock") not in files:
            raise SystemExit(f"{path} needs a Cargo.lock to check transitive dependencies")
        for table in (data, data.get("workspace", {})):
            for key, source in dependencies(table):
                spec = source if isinstance(source, dict) else {}
                name = spec.get("package", key)
                if spec.get("workspace") is True:
                    continue  # The workspace table names the actual package.
                if "git" in spec or "registry" in spec:
                    raise SystemExit(f"{path} must take {name} from the default registry")
                if "path" in spec:
                    target = path.parent / spec["path"] / "Cargo.toml"
                    if target.resolve() not in manifests:
                        raise SystemExit(f"{path} needs a repository manifest for {name}")
                else:
                    approved(path, name)


def repository_crates() -> None:
    """Include standalone studies and tools without building them or entering other checkouts."""
    names = subprocess.check_output([
        "git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--",
        ":(glob)**/Cargo.toml", ":(glob)**/Cargo.lock",
    ])
    crates([Path(name) for name in names.decode().split("\0") if name])


def documents() -> None:
    """Check changed prose against the exact staged files."""
    output = subprocess.check_output(
        ["git", "diff", "--cached", "--name-only", "--diff-filter=ACMR", "-z"]
    )
    suffixes = (".md", ".rs", ".py", ".rst", ".txt")
    files = [name for name in output.decode().split("\0") if name.endswith(suffixes)]
    if files:
        subprocess.run(["git", "diff", "--exit-code", "--", *files], check=True)
        subprocess.run(["prose-check", "--", *files], check=True)
    markdown = [name for name in files if name.endswith(".md")]
    if markdown:
        subprocess.run(["text-check", "--", *markdown], check=True)


def workspace(root: Path = Path(".")) -> None:
    """Check workspace lint inheritance and source size."""
    manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    if manifest["workspace"]["lints"]["rust"].get("unsafe_code") != "forbid":
        raise SystemExit("Library packages must forbid unsafe_code")
    for member in manifest["workspace"]["members"]:
        path = root / member / "Cargo.toml"
        package = tomllib.loads(path.read_text(encoding="utf-8"))
        if package.get("lints") != {"workspace": True}:
            raise SystemExit(f"{path} must inherit workspace lints")
        for source in path.parent.rglob("*.rs"):
            if len(source.read_bytes().splitlines()) >= 5000:
                raise SystemExit(f"{source} must contain fewer than 5000 lines")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("check", choices=["documents", "workspace"])
    if parser.parse_args().check == "documents":
        documents()
    else:
        workspace()
        repository_crates()
