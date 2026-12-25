<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Package releases

The [release workflow](../.github/workflows/release.yml) runs only on
manual dispatch. It ships one version to four destinations.

| Destination | Source | Contents |
| --- | --- | --- |
| crates.io | The library packages under `crates/` | The `entailkit` library and each package it depends on |
| npm | `bindings/js` | A module that exports `version` |
| PyPI | `bindings/python` | A module that exports `__version__` |
| GitHub release | `crates/entailkit-cli` | The `entailkit` command for each target, with every package, the bill of materials and `SHA256SUMS` |

The npm and Python packages register the names. They have no engine
behavior and no WebAssembly or native binding. The command reports its
version and its usage.

The crates are the workspace packages that inherit the registry.
`python3 -B tools/release.py --libraries` lists them. The `entailkit`
library depends on the others, so one release publishes them together at
one version.
They may take first-party foundation packages of `thin-rust` from
crates.io, so a rehearsal and a release need each version that the
workspace table states to be on the registry.

## Command targets

| Target | Runs on |
| --- | --- |
| `x86_64-unknown-linux-musl` | Linux on x86-64, statically linked |
| `aarch64-unknown-linux-musl` | Linux on 64-bit ARM, statically linked |
| `aarch64-apple-darwin` | macOS on Apple silicon |
| `x86_64-apple-darwin` | macOS on Intel |
| `wasm32-wasip1` | A WASI runtime such as Wasmtime |

Each archive is named `entailkit-<version>-<target>.tar.gz` and holds the
program, the three license texts and a README. The macOS programs are
unsigned.

## Configure trusted publishing

Create the GitHub environment `release`. Restrict deployments to tags
matching `v*` and require approval. Review the workflow at the selected
tag before approving a deployment. A dispatch uses the workflow
definition from that ref.

Register GitHub Actions as the publisher for each package using these
exact values.

| Field | Value |
| --- | --- |
| Owner or organization | `Blackcat-Informatics` |
| Repository | `entailkit` |
| Workflow filename | `release.yml` |
| Environment | `release` |

- On [PyPI](https://pypi.org/manage/account/publishing/), add a pending
  publisher for `entailkit` before the first release. For an existing
  project, use its Publishing settings.
- On [crates.io](https://crates.io/docs/trusted-publishing), open the
  Settings of each crate. A crate must exist before configuration, so the
  first version of each needs a separate authorized upload of the file
  the release attests.
- On [npm](https://docs.npmjs.com/trusted-publishers/), open the package's
  Settings. The package must exist before configuration, so its first
  version needs a separate authorized upload.

Only publication jobs request OpenID Connect tokens. Keep registry
credentials out of GitHub secrets.

## Rehearse

Set the same three-part version in the root workspace, each internal
entry of its dependency table, `bindings/js/package.json`,
`bindings/js/index.js`, `bindings/python/pyproject.toml` and the Python
module. `make policy` runs `python3 -B tools/release.py`, which fails
when they differ, when a crate does not inherit the version, when the
library depends on a package the registry would not receive, when the
workspace table states a foundation package by more than its version
without default features, or when the allow list of `deny.toml` differs
from the workspace packages and the foundation packages that the
workspace table states, whether it holds another name or lacks one, as an
emptied list does. Dispatch the rehearsal on the merged commit.

```sh
gh workflow run release.yml --ref main -f publish=false
```

The rehearsal verifies the crates with `cargo publish --dry-run`, builds
the npm archive and the Python distributions, installs both and compares
their versions, and rehearses both uploads. It builds the command for
every target and runs it where the runner can. It then attests and
verifies every file. A rehearsal never tests live publisher credentials.

## Bill of materials and attestations

The workflow describes the source tree in an SPDX 2.3 document,
`entailkit.spdx.json`. It records two GitHub attestations for every
release file: build provenance, and the bill of materials. The files are
the crate archives, the npm archive, the Python distributions, the command
archives and the bill of materials. `SHA256SUMS` lists their digests.
A rehearsal records attestations too, for the commit it ran on.

The crates.io job packages the crates again and publishes only when
every digest is in `SHA256SUMS`. It uploads the crates the registry lacks
at this version, each after the crates it depends on. A crate the
registry already holds at this version must be the attested file, or the
job stops. npm adds its own provenance statement and PyPI its own
attestations.

Verify a downloaded file with the GitHub CLI.

```sh
gh attestation verify entailkit-0.1.1-x86_64-unknown-linux-musl.tar.gz \
  --repo Blackcat-Informatics/entailkit \
  --signer-workflow Blackcat-Informatics/entailkit/.github/workflows/release.yml
```

Add `--predicate-type https://spdx.dev/Document/v2.3` to verify the bill
of materials attestation and `--format json` to read the document.

## Publish

After the rehearsal passes and the publishers are configured, obtain
release authorization. Tag the reviewed commit on `main` as `v<version>`.
Dispatch **Release** on that tag with `publish` enabled. Pushing a tag
alone has no effect.

```sh
gh workflow run release.yml --ref v0.1.1 -f publish=true -f target=pypi
```

Select `all`, `rust`, `npm`, `pypi` or `github` as the target. Each publication job
waits for approval in the `release` environment. If a job fails, fix the
cause and rerun that job on the same run. Never move a release tag or
replace a published version.
