<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Contributing to EntailKit

Read the [code of conduct](CODE_OF_CONDUCT.md). Send potential
vulnerabilities through the [private reporting process](SECURITY.md).

## Describe the change

Search [existing issues](https://github.com/Blackcat-Informatics/entailkit/issues)
for related work. For a wrong answer, give the smallest program and query,
the expected answers and the observed answers. For a failing check,
include the commit, command and tool versions.

## Work on a branch

Create a branch from `main`. Keep each change focused on one behavior.
Follow the [design constraints](README.md#design-constraints).

- **Dependencies** – Explain the need and the alternatives for each new
  dependency. State its version once in `[workspace.dependencies]`.
- **WebAssembly** – Keep operating system access out of library code.
- **Lints** – Every package inherits the workspace lint table. Suppress a
  lint with `#[expect(lint, reason = "...")]` on the smallest item.
- **Tests** – Cover the behavior, its boundaries and its failure paths.

## Check your work

Follow the [setup instructions](README.md#build-and-run-the-gates).

| Change | Check |
| --- | --- |
| One behavior | `cargo test --locked -p entailkit <name>` |
| Any commit | `make precommit`, which the hook runs |
| Before a pull request | `make check` and `make test` |

Run `text-check` and `prose-check` on changed prose, verify links and try
new commands.

## Open a pull request

Use a short commit subject describing the change. Link related issues
in the pull request. Explain the affected behavior, any compatibility
impact, and why a Census record changed. List the commands run and their
results, including any checks you could not run.

Contribute only material you have the right to share under the
[applicable licenses](LICENSING.md). Preserve attribution and record the
source and terms of imported material in [Provenance](PROVENANCE.md).

Contributors are responsible for the provenance and licensing of everything
they submit, regardless of the tools, methods or assistance used in its
creation.

## Contributor License Agreement

Contributions are accepted under the Blackcat Informatics® Inc. Individual
Contributor License Agreement:
https://gist.github.com/paudley/9dc0e45e79ad668b4c74b6c55a93e710

CLA Assistant asks for your signature on your first pull request. One
signature covers every Blackcat Informatics® repository that refers to it.
