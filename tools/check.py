# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Check the Rust workspace and staged prose from the repository root."""

import argparse
from pathlib import Path
import subprocess
import tomllib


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
