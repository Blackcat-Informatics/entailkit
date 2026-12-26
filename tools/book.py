# SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
# SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

"""Assemble the documentation site's source from the tracked documents."""

import argparse
from pathlib import Path, PurePosixPath
import posixpath
import re
import shutil
import subprocess

REPOSITORY = "https://github.com/Blackcat-Informatics/entailkit"
FRONT = (("README.md", "EntailKit"), ("GOALS.md", None))
ARCHITECTURE = "architecture"
ARCHITECTURE_FIRST = ("architecture.md", "glossary.md", "dependency-graph.md")
RESEARCH_ORDER = (
    "research-programme.md", "foundations.md", "experiments.md", "logic-families.md",
    "experimental-admission.md", "protocol.md", "comparators.md", "engineering-comparisons.md", "algorithm-comparisons.md",
    "bibliography.md",
)
ARCHITECTURE_PARTS = (
    ("contracts", "Contracts"),
    ("representation", "Representation"),
    ("calculi", "Calculi"),
    ("domains", "Evaluation domains"),
    ("execution", "Execution"),
    ("interfaces", "Public interfaces"),
    ("qualification", "Qualification"),
    ("research", "Research"),
    ("migration", "Migration"),
    ("extraction", "Extraction and governance"),
)
PROJECT = (
    "docs/releases.md", "docs/BRAND.md", "CONTRIBUTING.md", "SECURITY.md",
    "CODE_OF_CONDUCT.md", "LICENSING.md", "PROVENANCE.md", "CHANGELOG.md",
)
# Documents that address a different reader and stay out of the site.
OUTSIDE = ("AGENTS.md", ".github/", "crates/", "bindings/", "measurements/")
STATIC = (".json", ".svg", ".png")
LINK = re.compile(r'(\]\(|(?:src|href)=")([^)"\s]+)')
BOOK = """[book]
title = "EntailKit"
authors = ["Blackcat Informatics® Inc."]
language = "en"
src = "src"

[build]
create-missing = false

[output.html]
git-repository-url = "{repository}"

[output.html.search]
enable = true
"""


def title(path, text):
    """Return the document's first top-level heading."""
    for line in text.splitlines():
        if line.startswith("# "):
            return line[2:].strip()
    raise SystemExit(f"{path} needs a top-level heading")


def chapters(root):
    """Return the summary text and the ordered document paths."""
    def entry(path, name=None, indent=""):
        name = name or title(path, (root / path).read_text(encoding="utf-8"))
        pages.append(path)
        return f"{indent}- [{name}]({path})\n"

    pages = []
    lines = ["# Summary\n\n"]
    for path, name in FRONT:
        lines.append(entry(path, name)[2:] if name else entry(path))
    base = root / ARCHITECTURE
    lines.append("\n# Architecture\n\n" + entry(f"{ARCHITECTURE}/README.md"))
    lines.extend(entry(f"{ARCHITECTURE}/{name}") for name in ARCHITECTURE_FIRST)
    known = {name for name, _ in ARCHITECTURE_PARTS}
    found = {child.name for child in base.iterdir() if child.is_dir()}
    if found != known:
        raise SystemExit(f"List these architecture parts in tools/book.py: {sorted(found ^ known)}")
    for part, name in ARCHITECTURE_PARTS:
        lines.append(f"- [{name}]()\n")
        pages_in_part = sorted((base / part).glob("*.md"))
        if part == "research":
            order = {name: i for i, name in enumerate(RESEARCH_ORDER)}
            pages_in_part.sort(key=lambda page: order.get(page.name, len(order)))
        for page in pages_in_part:
            lines.append(entry(page.relative_to(root).as_posix(), indent="  "))
    lines.append("\n# Project\n\n")
    lines.extend(entry(path) for path in PROJECT)
    return "".join(lines), pages


def rewrite(path, text, included, exists):
    """Keep links inside the site and point every other repository link at GitHub."""
    def target(match):
        prefix, link = match.groups()
        if re.match(r"[a-z][a-z0-9+.-]*:|#", link):
            return match.group(0)
        file, mark, anchor = link.partition("#")
        resolved = posixpath.normpath(posixpath.join(posixpath.dirname(path), file))
        if resolved in included:
            # mdBook publishes README chapters as index.html.
            if posixpath.basename(resolved) == "README.md":
                index = posixpath.join(posixpath.dirname(file), "index.md")
                return f"{prefix}{index}{mark}{anchor}"
            return match.group(0)
        kind = exists(resolved)
        if kind is None:
            raise SystemExit(f"{path} links to {link}, which does not exist")
        return f"{prefix}{REPOSITORY}/{kind}/main/{resolved}{mark}{anchor}"

    fenced = False
    lines = []
    for line in text.splitlines(keepends=True):
        if line.lstrip().startswith("```"):
            fenced = not fenced
        lines.append(line if fenced else LINK.sub(target, line))
    return "".join(lines)


def build(root, dest, tracked):
    """Write the site source and its configuration below the destination."""
    summary, pages = chapters(root)
    documents = {name for name in tracked if name.endswith(".md")}
    unlisted = sorted(name for name in documents - set(pages) if not name.startswith(OUTSIDE))
    if unlisted:
        raise SystemExit(f"Add these documents to tools/book.py: {unlisted}")
    static = {
        name for name in tracked
        if name.endswith(STATIC) and PurePosixPath(name).parts[0] in (ARCHITECTURE, "docs")
    }
    included = set(pages) | static

    def exists(name):
        path = root / name
        return "tree" if path.is_dir() else "blob" if path.is_file() else None

    source = dest / "src"
    shutil.rmtree(dest, ignore_errors=True)
    source.mkdir(parents=True)
    (dest / "book.toml").write_text(BOOK.format(repository=REPOSITORY), encoding="utf-8")
    (source / "SUMMARY.md").write_text(summary, encoding="utf-8")
    for name in pages:
        text = (root / name).read_text(encoding="utf-8")
        (source / name).parent.mkdir(parents=True, exist_ok=True)
        (source / name).write_text(rewrite(name, text, included, exists), encoding="utf-8")
    for name in static:
        (source / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(root / name, source / name)
    return len(pages)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=Path("site"), help="site directory")
    args = parser.parse_args()
    tracked = subprocess.check_output(["git", "ls-files", "-z"], text=True).split("\0")
    count = build(Path("."), args.out, [name for name in tracked if name])
    print(f"Wrote {count} documents to {args.out}/src")


if __name__ == "__main__":
    main()
